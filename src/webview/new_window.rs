//! A new target is a real WebView2 browsing context, even when displayed as a tab.
use super::*;

pub struct NewWindow {
    pub url: String,
    args: ICoreWebView2NewWindowRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl Drop for NewWindow {
    fn drop(&mut self) {
        // Handled was set before deferring. Dropping an inactive or failed request
        // must unblock the opener without letting a separate Edge window escape.
        unsafe {
            let _ = self.deferral.Complete();
        }
    }
}

fn target(raw: &str) -> Option<String> {
    match raw {
        "" | "about:blank" => Some("about:blank".into()),
        _ => crate::drag::link(raw),
    }
}

pub(super) fn observe(
    view: &ICoreWebView2,
    tab: bool,
    tx: async_channel::Sender<Event>,
) -> Result<()> {
    let mut token = 0;
    let handler = NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        unsafe {
            args.SetHandled(true)?;
            let mut user = BOOL(0);
            args.IsUserInitiated(&mut user)?;
            if !user.as_bool() {
                return Ok(());
            }
            let mut raw = PWSTR::null();
            args.Uri(&mut raw)?;
            let raw = take_pwstr(raw);
            if tab {
                if let Some(url) = target(&raw) {
                    let deferral = args.GetDeferral()?;
                    let _ = tx.try_send(Event::Window(NewWindow {
                        url,
                        args,
                        deferral,
                    }));
                }
            } else if let Some(url) = crate::drag::link(&raw) {
                let _ = tx.try_send(Event::New(url));
            }
        }
        Ok(())
    }));
    unsafe {
        view.add_NewWindowRequested(&handler, &mut token)?;
    }
    Ok(())
}

impl WebViewHost {
    pub fn accept_window(&self, request: NewWindow) -> Result<()> {
        let view = self.webview().context("new tab unavailable")?;
        // SetNewWindow requires an unnavigated controller from the same environment.
        // WebView2 now owns the navigation, including POST bodies and about:blank.
        self.inner.borrow_mut().awaiting_ready = false;
        unsafe {
            request.args.SetNewWindow(&view)?;
        }
        Ok(())
    }
}

#[test]
fn popup_targets_are_web_or_initial_blank() {
    assert_eq!(target("").as_deref(), Some("about:blank"));
    assert_eq!(target("about:blank").as_deref(), Some("about:blank"));
    assert!(target("https://example.org/login").is_some());
    for s in [
        "example.org",
        "javascript:void(0)",
        "file:///C:/local",
        "mugi://open",
    ] {
        assert_eq!(target(s), None);
    }
}
