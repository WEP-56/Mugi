use crate::webview::Event;
use anyhow::{Context, Result};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::TypedEventHandler,
    UI::Notifications::*,
    core::{BOOL, HSTRING, Interface, PWSTR},
};

fn escaped(text: &str, limit: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .take(limit)
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn markup(origin: &str, title: &str, body: &str, silent: bool) -> String {
    let audio = if silent {
        r#"<audio silent="true"/>"#
    } else {
        ""
    };
    format!(
        r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text><text placement="attribution">{}</text></binding></visual>{audio}</toast>"#,
        escaped(title, 160),
        escaped(body, 600),
        escaped(origin, 320)
    )
}

// WinRT may call back on any thread. Only the signal crosses threads, never
// the WebView2 notification or GPUI state.
pub struct Toast {
    notifier: ToastNotifier,
    toast: ToastNotification,
    web: ICoreWebView2Notification,
    token: i64,
    result: async_channel::Receiver<bool>,
    pub origin: String,
}
impl Drop for Toast {
    fn drop(&mut self) {
        unsafe {
            let _ = self.web.remove_CloseRequested(self.token);
        }
        let _ = self.notifier.Hide(&self.toast);
        unsafe {
            let _ = self.web.ReportClosed();
        }
    }
}

fn show(args: &ICoreWebView2NotificationReceivedEventArgs) -> Result<Toast> {
    let mut raw = PWSTR::null();
    let mut silent = BOOL::default();
    let (origin, web, title, body) = unsafe {
        args.SenderOrigin(&mut raw)?;
        let origin = take_pwstr(raw);
        let web = args.Notification()?;
        web.Title(&mut raw)?;
        let title = take_pwstr(raw);
        web.Body(&mut raw)?;
        let body = take_pwstr(raw);
        web.IsSilent(&mut silent)?;
        (origin, web, title, body)
    };
    let origin = crate::webview::site::origin(&origin)
        .ok_or_else(|| anyhow::anyhow!("invalid notification origin"))?;
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(markup(
        &origin,
        &title,
        &body,
        silent.as_bool(),
    )))?;
    // Portable builds have no installer-created Start menu shortcut.
    let (key, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .create_subkey(r"Software\Classes\AppUserModelId\Mugi.Browser")?;
    if key.get_value::<String, _>("DisplayName").is_err() {
        key.set_value("DisplayName", &"Mugi")?;
    }
    // Setting() may return ERROR_NOT_FOUND before the first successful Show().
    let notifier =
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from("Mugi.Browser"))
            .context("create notifier")?;
    let toast = ToastNotification::CreateToastNotification(&xml)?;
    let (tx, result) = async_channel::bounded(1);
    let clicked = tx.clone();
    toast.Activated(&TypedEventHandler::new(move |_, _| {
        let _ = clicked.try_send(true);
        Ok(())
    }))?;
    let failed = tx.clone();
    toast.Failed(&TypedEventHandler::new(move |_, _| {
        let _ = failed.try_send(false);
        Ok(())
    }))?;
    let dismissed = tx.clone();
    toast.Dismissed(&TypedEventHandler::<
        ToastNotification,
        ToastDismissedEventArgs,
    >::new(move |_, args| {
        // A timed-out banner is still clickable in Notification Center.
        if args.as_ref().and_then(|v| v.Reason().ok()) != Some(ToastDismissalReason::TimedOut) {
            let _ = dismissed.try_send(false);
        }
        Ok(())
    }))?;
    let mut token = 0;
    unsafe {
        args.SetHandled(true)?;
        web.add_CloseRequested(
            &NotificationCloseRequestedEventHandler::create(Box::new(move |_, _| {
                let _ = tx.try_send(false);
                Ok(())
            })),
            &mut token,
        )?;
    }
    let shown = Toast {
        notifier,
        toast,
        web,
        token,
        result,
        origin,
    };
    shown.notifier.Show(&shown.toast).context("show toast")?;
    unsafe {
        shown.web.ReportShown()?;
    }
    Ok(shown)
}

pub fn observe(view: &ICoreWebView2, events: async_channel::Sender<Event>) {
    let Ok(view) = view.cast::<ICoreWebView2_24>() else {
        return;
    };
    let mut token = 0;
    let result = unsafe {
        view.add_NotificationReceived(
            &NotificationReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    match show(&args) {
                        Ok(toast) => {
                            let _ = events.try_send(Event::Toast(Box::new(toast)));
                        }
                        Err(e) => tracing::warn!(error=?e,"Windows notification failed"),
                    }
                }
                Ok(())
            })),
            &mut token,
        )
    };
    if let Err(e) = result {
        tracing::warn!(%e,"notification handler unavailable");
    }
}

pub struct Pending {
    result: async_channel::Receiver<bool>,
    _task: gpui::Task<()>,
}
impl Pending {
    pub fn active(&self) -> bool {
        !self.result.is_closed()
    }
    pub fn start(
        toast: Box<Toast>,
        events: async_channel::Sender<Event>,
        cx: &mut gpui::Context<crate::MugiApp>,
    ) -> Self {
        let result = toast.result.clone();
        let timer = cx
            .background_executor()
            .timer(std::time::Duration::from_secs(3600));
        let task = cx.spawn(async move |_, _| {
            let clicked = futures_lite::future::or(
                async { toast.result.recv().await.unwrap_or(false) },
                async {
                    timer.await;
                    false
                },
            )
            .await;
            toast.result.close();
            if clicked {
                let _ = events.try_send(Event::ToastClicked(toast));
            }
        });
        Self {
            result,
            _task: task,
        }
    }
}

impl Toast {
    pub fn clicked(&self) {
        unsafe {
            let _ = self.web.ReportClicked();
        }
    }
}

#[test]
fn web_text_is_not_toast_markup() {
    let xml = markup("https://example.org", "<image/>", "a&b\0", true);
    assert!(xml.contains("&lt;image/&gt;"));
    assert!(xml.contains("a&amp;b</text>"));
    assert!(xml.contains("silent=\"true\""));
}

#[cfg(test)]
mod tests;
