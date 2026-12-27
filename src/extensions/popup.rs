use super::{CATALOG, Product};
use crate::i18n::tr;
use crate::{
    MugiApp, Panel, Theme,
    webview::{Event, WebViewHost},
};
use gpui::{AnyElement, Context, Window, canvas, div, prelude::*, px};
use ring::rand::{SecureRandom, SystemRandom};

pub(super) struct Popup {
    host: WebViewHost,
    owner: String,
    source: String,
    generation: u64,
    size: (f32, f32),
    id: usize,
    space: String,
}
impl Drop for Popup {
    fn drop(&mut self) {
        let _ = self.host.close();
    }
}

impl Product {
    pub(super) fn origin(self) -> String {
        format!("chrome-extension://{}/", self.id)
    }
}
impl MugiApp {
    pub fn extension_url(&self, url: &str) -> bool {
        super::options_product(url).is_some_and(|p| self.extensions.enabled(p))
    }
    pub fn extension_options(&mut self, i: usize, cx: &mut Context<Self>) {
        self.close_panel(cx);
        self.workspace.open_tab(
            format!("{}options.html", CATALOG[i].origin()),
            "today",
            false,
            None,
        );
    }
    pub fn dismiss_popup(&mut self) {
        if self.extensions.popup.take().is_some() {
            if let Some(host) = self.active_host() {
                let _ = host.focus();
            }
        }
    }
    pub fn check_popup(&mut self) {
        if let Some(popup) = &self.extensions.popup {
            if !matches!(self.panel, Some(Panel::Extension))
                || self.workspace.current != popup.space
                || self.workspace.layout().active != popup.owner
                || self
                    .live
                    .get(&popup.owner)
                    .is_none_or(|page| page.failed || page.generation != popup.generation)
                || !self.extensions.enabled(CATALOG[popup.id])
            {
                self.extensions.popup = None;
                if matches!(self.panel, Some(Panel::Extension)) {
                    self.panel = None;
                }
            }
        }
    }
    pub fn dismiss_for_page(&mut self, id: &str, cx: &mut Context<Self>) {
        if self
            .extensions
            .popup
            .as_ref()
            .is_some_and(|p| p.owner == id)
        {
            self.close_panel(cx);
        }
    }
    pub fn dismiss_if_navigated(&mut self, id: &str, url: &str, cx: &mut Context<Self>) {
        if self
            .extensions
            .popup
            .as_ref()
            .is_some_and(|p| p.owner == id && p.source != url)
        {
            self.close_panel(cx);
        }
    }
    pub fn open_extension(
        &mut self,
        i: usize,
        command: &'static str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let p = CATALOG[i];
        if !self.extensions.enabled(p) {
            return;
        }
        // Drop any previous command helper before dispatching another action.
        self.extensions.command = None;
        if self.extensions.popup.as_ref().is_some_and(|a| a.id == i) && command.is_empty() {
            self.close_panel(cx);
            return;
        }
        let result = (|| -> anyhow::Result<(WebViewHost, String)> {
            let host = self
                .active_host()
                .ok_or_else(|| anyhow::anyhow!(tr("请先打开网页")))?;
            let (url, _) = host.address_title()?;
            anyhow::ensure!(
                url.starts_with("http://") || url.starts_with("https://"),
                tr("请先打开网页")
            );
            let mut bytes = [0; 16];
            SystemRandom::new()
                .fill(&mut bytes)
                .map_err(|_| anyhow::anyhow!(tr("无法生成标签标识")))?;
            let token = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
            host.execute_script(&format!(
                "window.dispatchEvent(new CustomEvent('mugi-target-{}',{{detail:'{token}'}}))",
                p.id
            ))?;
            let action = format!("{}mugi-action.html#{token}/{command}", p.origin());
            let env = host
                .environment()
                .ok_or_else(|| anyhow::anyhow!(tr("网页引擎未就绪")))?;
            let helper = WebViewHost::new_with_environment(host.parent_hwnd(), env, &action)?;
            if !command.is_empty() {
                helper.set_visible(false)?;
            }
            Ok((helper, url))
        })();
        let (host, source) = match result {
            Ok(h) => h,
            Err(e) => {
                self.show_notice(&e.to_string(), None, cx);
                return;
            }
        };
        let events = host.subscribe();
        let hwnd = host.child_hwnd();
        let owner = self.workspace.layout().active.clone();
        let generation = self.live[&owner].generation;
        if !command.is_empty() {
            // The action page closes itself after the worker finishes dispatch.
            // Never mount a panel, cut a hole in the page, or move keyboard focus.
            if self.extensions.popup.is_some() {
                self.close_panel(cx);
            }
            let space = self.workspace.current.clone();
            self.extensions.command = Some(cx.spawn(async move |weak, cx| {
                let current = |app: &MugiApp| {
                    app.extensions.enabled(p)
                        && app.workspace.current == space
                        && app.workspace.layout().active == owner
                        && app.live.get(&owner).is_some_and(|page| {
                            page.generation == generation
                                && !page.failed
                                && page
                                    .host
                                    .address_title()
                                    .is_ok_and(|(url, _)| url == source)
                        })
                };
                let timeout = cx
                    .background_executor()
                    .timer(std::time::Duration::from_secs(6));
                let done = futures_lite::future::or(
                    async {
                        while let Ok(event) = events.recv().await {
                            match event {
                                Event::Ready => {
                                    if !weak.read_with(cx, |app, _| current(app)).unwrap_or(false) {
                                        return true;
                                    }
                                    host.start_pending();
                                }
                                Event::Dismiss => return true,
                                Event::Failed | Event::ProcessLost(_) => break,
                                _ => {}
                            }
                        }
                        false
                    },
                    async {
                        timeout.await;
                        false
                    },
                )
                .await;
                let _ = host.close();
                if !done {
                    let _ = weak.update(cx, |app, cx| {
                        if current(app) {
                            app.show_notice(tr("扩展命令未完成，请刷新网页后重试"), None, cx);
                        }
                    });
                }
            }));
            return;
        }
        let size = [(316., 474.), (320., 550.), (390., 410.)][i];
        self.leave_passwords();
        self.extensions.popup = Some(Popup {
            host,
            source,
            generation,
            size,
            owner,
            space: self.workspace.current.clone(),
            id: i,
        });
        self.panel = Some(Panel::Extension);
        self.peek = false;
        cx.notify();
        cx.spawn_in(w, async move |weak, cx| {
            while let Ok(ev) = events.recv().await {
                if !weak
                    .update_in(cx, |app, w, cx| {
                        let Some(popup) = app
                            .extensions
                            .popup
                            .as_mut()
                            .filter(|a| a.host.child_hwnd() == hwnd)
                        else {
                            return false;
                        };
                        match ev {
                            Event::Ready => popup.host.start_pending(),
                            Event::PopupHeight(h) => {
                                popup.size.1 = h.clamp(90, 700) as f32;
                                cx.notify();
                            }
                            Event::Visited(url, _)
                                if super::options_product(&url)
                                    .is_some_and(|product| product.id == p.id) =>
                            {
                                app.close_panel(cx);
                                app.workspace.open_tab(url, "today", false, None);
                            }
                            Event::Visited(url, _) => {
                                if url.starts_with(&format!("{}{}", p.origin(), p.popup)) {
                                    let _ = popup.host.execute_script(include_str!("watch.js"));
                                }
                                let _ = popup.host.focus();
                            }
                            Event::ExtensionChanged(source)
                                if source.starts_with(&format!("{}{}", p.origin(), p.popup)) =>
                            {
                                let space = popup.space.clone();
                                app.extension_changed(p, space, cx);
                            }
                            Event::Extension(i, cmd) => app.open_extension(i, cmd, w, cx),
                            Event::Key(key @ (0x4e | 0x14e)) => app.new_window(key == 0x14e, cx),
                            Event::Dismiss => app.close_panel(cx),
                            Event::New(url) => {
                                app.close_panel(cx);
                                app.workspace.open_tab(url, "today", false, None);
                            }
                            Event::Failed | Event::ProcessLost(_) => {
                                app.close_panel(cx);
                                app.show_notice(tr("扩展弹窗启动失败"), None, cx);
                            }
                            _ => {}
                        }
                        true
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach()
    }
    pub fn extension_popup(&self, t: &Theme, w: &Window, _cx: &mut Context<Self>) -> AnyElement {
        let Some(popup) = &self.extensions.popup else {
            return div().into_any_element();
        };
        let host = popup.host.clone();
        div()
            .w(px(
                (popup.size.0 + 12.).min(f32::from(w.viewport_size().width) - 24.)
            ))
            .h(px(
                (popup.size.1 + 12.).min(f32::from(w.viewport_size().height) - 24.)
            ))
            .bg(t.surface)
            .rounded(px(12.))
            .p(px(6.))
            .shadow(t.float_shadow())
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.overlay_marker(12., t.surface))
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, _, w, _| {
                        let s = w.scale_factor();
                        let physical = |p: gpui::Pixels| (f32::from(p) * s).round() as i32;
                        let _ = host.resize(
                            physical(b.origin.x),
                            physical(b.origin.y),
                            physical(b.size.width),
                            physical(b.size.height),
                        );
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }
}
