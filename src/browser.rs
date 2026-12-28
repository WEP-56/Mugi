use crate::i18n::tr;
use crate::{
    CommandMode, MugiApp, hwnd,
    webview::{Event, WebViewHost},
};
use gpui::{AnyElement, Bounds, Context, Pixels, Window, canvas, div, prelude::*};
use std::{cell::RefCell, rc::Rc};

pub struct Page {
    pub host: WebViewHost,
    pub history: crate::webview::History,
    pub space: String,
    pub visible: bool,
    pub failed: bool,
    pub loading: bool,
    pub playing: bool,
    pub media: Option<crate::activity::Media>,
    pub favicon: Option<(String, std::sync::Arc<gpui::Image>)>,
    pub generation: u64,
    pub idle: crate::performance::Idle,
    opener: Option<String>,
    incoming: Option<crate::webview::NewWindow>,
    events: async_channel::Receiver<Event>,
    listener: Option<gpui::Task<()>>,
    notifications: Vec<crate::notifications::Pending>,
}

pub type Markers = Rc<RefCell<Vec<(Bounds<Pixels>, f32, [u8; 3])>>>;

// Match the steps used by Chromium's keyboard and wheel controls.
fn next_zoom(current: u16, step: i8) -> u16 {
    const LEVELS: [u16; 17] = [
        25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500,
    ];
    match step {
        0 => 100,
        1.. => LEVELS.into_iter().find(|&n| n > current).unwrap_or(500),
        _ => LEVELS
            .into_iter()
            .rev()
            .find(|&n| n < current)
            .unwrap_or(25),
    }
}

// OpenArc c62d694b, Desktop/openarc-shell/src/platform.rs, MIT (docs/LICENSE-OpenArc.txt).
// Round the original popup before clipping each row against a pane so the
// split divider never becomes a pair of extra rounded corners.
fn rounded_hole(
    rect: (i32, i32, i32, i32),
    radius: i32,
    clip: (i32, i32, i32, i32),
) -> Vec<(i32, i32, i32, i32)> {
    let (left, top, right, bottom) = rect;
    let radius = radius
        .min((right - left) / 2)
        .min((bottom - top) / 2)
        .max(0);
    let (clip_right, clip_bottom) = (clip.0 + clip.2, clip.1 + clip.3);
    let mut rows = Vec::new();
    let mut push = |x0: i32, y0: i32, x1: i32, y1: i32| {
        let (x0, y0, x1, y1) = (
            x0.max(clip.0),
            y0.max(clip.1),
            x1.min(clip_right),
            y1.min(clip_bottom),
        );
        if x1 > x0 && y1 > y0 {
            rows.push((x0, y0, x1 - x0, y1 - y0));
        }
    };
    let r = radius as f32;
    for row in 0..radius {
        // Only cut fully covered pixels. The layered mask blends the fringe.
        let above = r - row as f32;
        let inset = (r - (r * r - above * above).sqrt()).ceil() as i32;
        push(left + inset, top + row, right - inset, top + row + 1);
        push(left + inset, bottom - row - 1, right - inset, bottom - row);
    }
    push(left, top + radius, right, bottom - radius);
    rows
}

fn holes(
    page: Bounds<Pixels>,
    overlay: Bounds<Pixels>,
    radius: f32,
    scale: f32,
    rgb: [u8; 3],
    masks: &mut Vec<crate::corners::Mask>,
) -> Vec<[i32; 4]> {
    let physical = |v: Pixels| (f32::from(v) * scale).round() as i32;
    let x = physical(page.origin.x);
    let y = physical(page.origin.y);
    let rect = (
        physical(overlay.origin.x) - x,
        physical(overlay.origin.y) - y,
        physical(overlay.right()) - x,
        physical(overlay.bottom()) - y,
    );
    let radius = (radius * scale).round() as i32;
    if rect.2 <= 0
        || rect.3 <= 0
        || rect.0 >= physical(page.size.width)
        || rect.1 >= physical(page.size.height)
    {
        return Vec::new();
    }
    masks.push(crate::corners::Mask {
        rect: rect.into(),
        radius,
        rgb,
        inside: true,
    });
    rounded_hole(
        rect,
        radius,
        (0, 0, physical(page.size.width), physical(page.size.height)),
    )
    .into_iter()
    .map(|(x, y, w, h)| [x, y, x + w, y + h])
    .collect()
}

impl MugiApp {
    // Measure all GPUI overlays before any web surface paints (OpenArc over_pages).
    pub fn overlay_marker(&self, radius: f32, color: gpui::Hsla) -> AnyElement {
        Self::mark_overlay(self.markers.clone(), radius, color)
    }
    pub(crate) fn mark_overlay(markers: Markers, radius: f32, color: gpui::Hsla) -> AnyElement {
        let c = color.to_rgb();
        let rgb = [c.r, c.g, c.b].map(|v| (v * 255.).round() as u8);
        canvas(
            move |bounds, _, _| markers.borrow_mut().push((bounds, radius, rgb)),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }
    pub fn toggle_mute(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(tab) = self.workspace.tabs.get_mut(id) else {
            return;
        };
        if let Some(page) = self.live.get(id).filter(|p| !p.failed) {
            if page.host.set_muted(!tab.muted).is_err() {
                self.show_notice(tr("暂时无法更改此标签页的声音"), None, cx);
                return;
            }
        }
        tab.muted = !tab.muted;
        cx.notify();
    }

    pub fn active_host(&self) -> Option<&WebViewHost> {
        self.live
            .get(&self.workspace.layout().active)
            .map(|p| &p.host)
    }
    // Ternlet chrome/close.rs: process the batch in reverse, wait for each
    // controller's own decision and stop on a cancelled or obsolete request.
    pub fn request_close(
        &mut self,
        mut ids: Vec<String>,
        archive: bool,
        batch: bool,
        cx: &mut Context<Self>,
    ) {
        if self.closing.is_some() {
            return;
        }
        self.closing = Some(String::new());
        self.panel = None;
        let space = self.workspace.current.clone();
        let snapshot = batch.then(|| self.workspace.clone());
        let count = ids.len();
        let whole = ids
            .first()
            .and_then(|id| self.workspace.layout().group(id))
            .filter(|g| archive && g.tree.ids() == ids)
            .cloned();
        cx.spawn(async move |weak, cx| {
            let mut closed = 0;
            while let Some(id) = ids.pop() {
                let Ok(Ok(request)) = weak.update(cx, |app, _| -> anyhow::Result<_> {
                    anyhow::ensure!(
                        app.workspace.current == space && app.workspace.tabs.contains_key(&id),
                        "stale close"
                    );
                    let Some(page) = app.live.get(&id).filter(|p| !p.failed) else {
                        return Ok(None);
                    };
                    let Some(view) = page.host.webview() else {
                        return Ok(None);
                    };
                    let generation = page.generation;
                    app.closing = Some(id.clone());
                    let reveal = page.host.event_sender();
                    let request = crate::closing::CloseRequest::new(view, move || {
                        if let Some(tx) = &reveal {
                            let _ = tx.try_send(Event::Reveal);
                        }
                    })?;
                    Ok(Some((generation, request)))
                }) else {
                    break;
                };
                let mut expected = None;
                if let Some((generation, request)) = request {
                    use gpui::FutureExt;
                    let decision = request
                        .wait()
                        .with_timeout(std::time::Duration::from_secs(90), cx.background_executor())
                        .await;
                    if !matches!(decision, Ok(crate::closing::CloseDecision::Allow)) {
                        break;
                    }
                    expected = Some(generation);
                }
                if weak
                    .update(cx, |app, cx| {
                        if !app.workspace.data.contains_key(&space) {
                            return false;
                        }
                        if expected
                            .is_some_and(|g| !app.live.get(&id).is_some_and(|p| p.generation == g))
                        {
                            return false;
                        }
                        // A tab can be closed while the user is looking at another space.
                        let current = std::mem::replace(&mut app.workspace.current, space.clone());
                        if archive {
                            app.workspace.close_tabs(std::slice::from_ref(&id));
                        } else {
                            app.workspace.close_page(&id);
                        }
                        app.workspace.current = current;
                        if let Some(page) = app.live.remove(&id) {
                            let _ = page.host.close();
                        }
                        cx.notify();
                        true
                    })
                    .ok()
                    != Some(true)
                {
                    break;
                }
                closed += 1;
            }
            let _ = weak.update(cx, |app, cx| {
                if closed == count
                    && let Some(g) = whole
                {
                    app.workspace.finish_group_close(&space, g);
                }
                app.closing = None;
                if app.workspace.current == space {
                    if closed < count {
                        app.show_notice(tr("已保留未关闭的标签页"), None, cx);
                    } else if batch {
                        app.show_notice(
                            trf!("已归档 {count} 个标签页", count = count),
                            snapshot,
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn sync_web_colors(&self) {
        for (id, page) in &self.live {
            if let Some(data) = self.workspace.data.get(&page.space)
                && let Some(tab) = data.tabs.get(id)
            {
                page.host
                    .set_colors(self.workspace.web_colors(data, tab.url()));
            }
        }
    }

    pub fn adjust_zoom(&mut self, step: i8, cx: &mut Context<Self>) {
        let id = self.workspace.layout().active.clone();
        let Some(host) = self.active_host() else {
            return;
        };
        let Some(current) = host.zoom_percent() else {
            return;
        };
        let percent = next_zoom(current, step);
        if host.set_zoom(percent as f64 / 100.).is_ok() {
            // Setting ZoomFactor from the host need not produce ZoomFactorChanged.
            self.record_zoom(&id);
            cx.notify();
        }
    }

    fn record_zoom(&mut self, id: &str) {
        if let Some(page) = self.live.get(id)
            && let Some(percent) = page.host.zoom_percent()
            && let Ok((url, _)) = page.host.address_title()
            && let Some(space) = self.workspace.data.get_mut(&page.space)
            && space.remember_zoom(&url, percent)
        {
            self.sync_zoom();
        }
    }

    pub fn sync_zoom(&self) {
        for (id, page) in &self.live {
            if !page.loading
                && !page.failed
                && !page.idle.suspended
                && let Some(data) = self.workspace.data.get(&page.space)
                && let Some(tab) = data.tabs.get(id)
                && crate::sites::web_host(tab.url()).is_some()
            {
                let _ = page.host.set_zoom(data.zoom_for(tab.url()));
            }
        }
    }

    pub fn prepare_pages(&mut self) {
        self.markers.borrow_mut().clear();
        self.restored.retain(|id, _| {
            self.workspace
                .data
                .values()
                .any(|s| s.tabs.contains_key(id))
        });
        self.shell_gets.retain(|id, url| {
            self.workspace
                .data
                .values()
                .any(|data| data.tabs.get(id).is_some_and(|t| t.url() == url))
        });
        self.startup_errors.retain(|id| {
            self.workspace
                .data
                .values()
                .any(|space| space.tabs.contains_key(id))
        });
        let in_setup = self.in_setup() || self.notes.full();
        let gumi_new = self.gumi_new();
        let space = self.workspace.layout();
        self.live.retain(|id, p| {
            if !self
                .workspace
                .data
                .get(&p.space)
                .and_then(|data| data.tabs.get(id))
                .is_some_and(|t| !t.sleeping)
            {
                let _ = p.host.close();
                return false;
            }
            if let Some(tab) = self
                .workspace
                .data
                .get(&p.space)
                .and_then(|d| d.tabs.get(id))
                && let Some(product) = crate::extensions::options_product(tab.url())
                && !self.extensions.enabled(product)
            {
                let _ = p.host.close();
                return false;
            }
            let visible = !in_setup
                && !gumi_new
                && p.space == self.workspace.current
                && (&space.active == id
                    || !self.activity.fullscreen.active()
                        && space
                            .current_group()
                            .is_some_and(|g| !g.solo && g.tree.contains(id)));
            if p.idle.suspended
                && self.workspace.data[&p.space].tabs[id]
                    .suspended_at
                    .is_none()
            {
                p.wake();
            }
            if p.visible && !visible {
                let _ = p.host.set_visible(false);
                p.visible = false;
                p.idle = Default::default();
            }
            true
        });
    }
    fn create_page(
        &mut self,
        id: String,
        url: &str,
        popup: Option<(String, crate::webview::NewWindow)>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let space = self.workspace.current.clone();
        let parent = hwnd(window)?;
        let env = if let Some((source, _)) = &popup {
            Some(
                self.live
                    .get(source)
                    .filter(|p| p.space == space && !p.failed)
                    .and_then(|p| p.host.environment())
                    .ok_or_else(|| anyhow::anyhow!("opener unavailable"))?,
            )
        } else {
            self.live
                .values()
                .filter(|p| p.space == space && !p.failed)
                .find_map(|p| p.host.environment())
        };
        let host = if let Some(env) = env {
            WebViewHost::with_environment(parent, env, url, self.workspace.is_private())?
        } else if let Some(dir) = &self.private {
            WebViewHost::new_private(parent, dir, url)?
        } else {
            let root = crate::storage::root()?;
            WebViewHost::new_at(
                parent,
                crate::storage::space_dir(&root, &space)?.join("webview"),
                url,
            )?
        };
        host.set_web_passwords(!self.workspace.disable_web_passwords);
        let _ = host.set_zoom(self.workspace.zoom_for(url));
        host.set_colors(self.workspace.web_colors(&self.workspace, url));
        if self.shell_gets.remove(&id).as_deref() == Some(url) {
            host.arm_get(url);
        }
        if self.workspace.tabs.get(&id).is_some_and(|t| t.muted) {
            host.set_muted(true)?;
        }
        let events = host.subscribe();
        let (opener, incoming) = popup.unzip();

        self.live.insert(
            id.clone(),
            Page {
                host,
                history: Default::default(),
                space,
                visible: true,
                loading: false,
                playing: false,
                media: None,
                favicon: None,
                failed: false,
                generation: 0,
                idle: Default::default(),
                opener,
                incoming,
                events,
                listener: None,
                notifications: Vec::new(),
            },
        );
        self.listen_page(id, window, cx);
        Ok(())
    }

    // Keep the WebView callbacks and their queue alive when changing windows.
    pub fn listen_page(&mut self, id: String, window: &Window, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        let page = self.live.get_mut(&id).unwrap();
        page.generation = generation;
        let events = page.events.clone();
        page.listener = Some(cx.spawn_in(window, async move |weak, cx| {
            while let Ok(event) = events.recv().await {
                if weak
                    .update_in(cx, |this, window, cx| {
                        let Some(page) = this
                            .live
                            .get_mut(&id)
                            .filter(|p| p.generation == generation && !p.failed)
                        else {
                            return;
                        };
                        let active = page.visible && page.space == this.workspace.current;
                        match event {
                            Event::ProcessLost(Some(url))
                                if active
                                    && this
                                        .workspace
                                        .tabs
                                        .get(&id)
                                        .is_some_and(|tab| tab.url() == url) =>
                            {
                                // The new controller has no shell_gets entry: a second loss stays manual.
                                this.live.remove(&id);
                                eprintln!("[mugi-web] retry uncommitted GET");
                            }
                            Event::Failed | Event::ProcessLost(_) => {
                                page.incoming.take();
                                page.failed = true;
                                let _ = page.host.set_visible(false);
                            }
                            Event::Toast(toast) => {
                                if let Some(tx) = page.host.event_sender() {
                                    page.notifications.retain(|n| n.active());
                                    if page.notifications.len() >= 16 {
                                        page.notifications.remove(0);
                                    }
                                    page.notifications.push(crate::notifications::Pending::start(toast, tx, cx));
                                }
                            }
                            Event::ToastClicked(toast) => {
                                // The receiver follows the live page across window transfers.
                                let space = page.space.clone();
                                if !this.workspace.data.get(&space).is_some_and(|d| d.tabs.contains_key(&id))
                                    || !page.host.address_title().is_ok_and(|(url, _)| {
                                        crate::webview::site::origin(&url).as_ref() == Some(&toast.origin)
                                    })
                                {
                                    return;
                                }
                                page.wake();
                                if this.activity.fullscreen.active() {
                                    this.exit_fullscreen(window, cx);
                                }
                                this.close_panel(cx);
                                this.editing = None;
                                this.switch_space(&space, cx);
                                if this.workspace.current == space {
                                    this.select_tab(&id, false, cx);
                                    window.activate_window();
                                    toast.clicked();
                                }
                            }
                            Event::Download(pending) => {
                                let space = page.space.clone();
                                let source = page.host.address_title().ok().map(|pair| pair.0);
                                let blank = source
                                    .as_deref()
                                    .is_some_and(|url| url.is_empty() || url == "about:blank");
                                let owner = if active
                                    && blank
                                    && this.workspace.layout().today.contains(&id)
                                {
                                    let _ = page.host.set_visible(false);
                                    this.workspace.discard_attachment_tab(&id);
                                    this.live.remove(&id).map(|p| p.host)
                                } else {
                                    if let Some(url) = source.filter(|url| {
                                        url.starts_with("http://") || url.starts_with("https://")
                                    }) {
                                        if let Some(tab) = this
                                            .workspace
                                            .data
                                            .get_mut(&space)
                                            .and_then(|d| d.tabs.get_mut(&id))
                                        {
                                            tab.history = vec![url];
                                            tab.index = 0;
                                        }
                                    }
                                    None
                                };
                                this.begin_download(space, pending, owner, active && window.is_window_active(), cx);
                            }
                            Event::Ready if page.incoming.is_some() => {
                                let request = page.incoming.take().unwrap();
                                let host = page.host.clone();
                                let space = page.space.clone();
                                if this.workspace.data.get(&space).and_then(|d| d.tabs.get(&id))
                                    .is_some_and(|t| t.url() != request.url) {
                                    host.start_pending();
                                } else if let Err(e) = host.accept_window(request) {
                                    eprintln!("[mugi-web] attach new window: {e}");
                                    page.failed = true;
                                    let _ = host.set_visible(false);
                                }
                            }
                            Event::Ready if this.private.is_some() => page.host.start_pending(),
                            Event::Ready => {
                                let host = page.host.clone();
                                let space = page.space.clone();
                                this.sync_extensions(space, host, cx);
                            }
                            Event::Extension(i, command) if active => {
                                this.activate_pane(&id, cx);
                                this.open_extension(i, command, window, cx);
                            }
                            event @ (Event::SleepChecked(..) | Event::Suspended(..)) => {
                                this.sleep_event(&id, event, cx);
                                return;
                            }
                            Event::Media(media) => {
                                page.media = media.present.then_some(media);
                            }
                            Event::Fullscreen(on) if active || !on => {
                                this.page_fullscreen(&id, on, window, cx)
                            }
                            Event::LinkDrag(on) if active => this.page_drag_hint(on, cx),
                            Event::Playing(playing) => page.playing = playing,
                            Event::Favicon(url, bytes) => {
                                if page
                                    .host
                                    .address_title()
                                    .is_ok_and(|(current, _)| current == url)
                                {
                                    let image = std::sync::Arc::new(gpui::Image::from_bytes(
                                        gpui::ImageFormat::Png,
                                        bytes,
                                    ));
                                    if let Some(data) = this.workspace.data.get_mut(&page.space) {
                                        data.remember_icon(&url, image.clone());
                                    }
                                    page.favicon = Some((url, image));
                                    eprintln!("[mugi-web] favicon ready");
                                }
                            }
                            Event::Loading(loading) => {
                                page.loading = loading;
                                if loading {
                                    if matches!(&this.panel,Some(crate::Panel::SiteInfo(info)) if info.tab == id) {
                                        this.panel=None;
                                    }
                                    page.wake();
                                    if let Some(tab) = this
                                        .workspace
                                        .data
                                        .get_mut(&page.space)
                                        .and_then(|d| d.tabs.get_mut(&id))
                                    {
                                        tab.suspended_at = None;
                                    }
                                    this.dismiss_for_page(&id, cx);
                                }
                            }
                            Event::History(history) => page.history = history,
                            Event::ExtensionChanged(source) => {
                                if let Some(p) = crate::extensions::options_product(&source) {
                                    let space = page.space.clone();
                                    this.extension_changed(p, space, cx);
                                }
                            }
                            Event::Zoom if active && !page.loading => this.record_zoom(&id),
                            Event::Visited(url, title) => {
                                if let Some(data)=this.workspace.data.get(&page.space){
                                    let _=page.host.set_zoom(data.zoom_for(&url));
                                }
                                if this.private.is_some(){return;}
                                this.extensions.run_scripts(&page.host, &url);
                                if crate::extensions::options_product(&url).is_some() {
                                    let _ = page
                                        .host
                                        .execute_script(include_str!("extensions/watch.js"));
                                }
                                if this.restored.remove(&id).as_deref() != Some(&url)
                                    && let Some(space) = this.workspace.data.get_mut(&page.space) {
                                    space.record_visit(url, title);
                                }
                            }
                            Event::Changed => {
                                if let Ok((url, title)) = page.host.address_title() {
                                    if let Some(data) = this.workspace.data.get(&page.space) {
                                        if page.loading {
                                            let _ = page.host.set_zoom(data.zoom_for(&url));
                                        }
                                        page.host.set_colors(this.workspace.web_colors(data, &url));
                                    }
                                    if url.starts_with("file://")
                                        || url.starts_with("http://")
                                        || url.starts_with("https://")
                                        || crate::extensions::options_product(&url).is_some()
                                    {
                                        if let Some(tab) = this
                                            .workspace
                                            .data
                                            .get_mut(&page.space)
                                            .and_then(|d| d.tabs.get_mut(&id))
                                        {
                                            tab.history = vec![url.clone()];
                                            tab.index = 0;
                                            tab.page_title = title;
                                        }
                                        this.dismiss_if_navigated(&id, &url, cx);
                                    }
                                }
                            }
                            Event::Reveal if page.space == this.workspace.current => {
                                this.select_tab(&id, false, cx)
                            }
                            Event::Focus if active => {
                                this.panel = None;
                                if this.drag.pointer.is_none() && !cx.has_active_drag() {
                                    this.peek = false;
                                }
                                this.activate_pane(&id, cx);
                            }
                            Event::Window(request) if active => {
                                let url = request.url.clone();
                                let child = this.workspace.open_tab(url.clone(), "today", false, None);
                                if let Err(e) = this.create_page(child.clone(), &url, Some((id.clone(), request)), window, cx) {
                                    eprintln!("[mugi-web] new window: {e}");
                                    this.workspace.discard_attachment_tab(&child);
                                    this.workspace.activate(&id, false);
                                    this.show_notice(tr("无法打开新页面"), None, cx);
                                }
                                this.panel = None;
                                this.peek = false;
                            }
                            Event::WindowClosed if page.opener.is_some() && this.closing.as_deref() != Some(id.as_str()) => {
                                let opener = page.opener.clone().unwrap();
                                let space = page.space.clone();
                                if !this.workspace.data.contains_key(&space) { return; }
                                let current = std::mem::replace(&mut this.workspace.current, space);
                                let restore = this.workspace.layout().active == id;
                                this.workspace.close_script_window(&id);
                                if restore && this.workspace.tabs.get(&opener).is_some_and(|t| !t.sleeping) {
                                    this.workspace.activate(&opener, false);
                                }
                                this.workspace.current = current;
                                if let Some(page) = this.live.remove(&id) { let _ = page.host.close(); }
                            }
                            Event::Key(key) if active => match key {
                                0x4e | 0x14e => this.new_window(key == 0x14e, cx),
                                0xbc => this.settings(window, cx),
                                0x4a => this.open_activity(false, window, cx),
                                0x7a => this.f11(window, cx),
                                0x4c => this.open_command(CommandMode::Address, None, window, cx),
                                0x54 => this.open_command(CommandMode::New, None, window, cx),
                                0x57 => this.close_tab(&id, false, cx),
                                0x52 => this.refresh_active(cx),
                                0x44 => this.toggle_pin(&id, cx),
                                0x142 => this.toggle_toolbar_mode(cx),
                                0x153 => this.toggle_sidebar(cx),
                                0x48 => this.open_history(window, cx),
                                0x148 => this.open_archive(window, cx),
                                0x12e => this.open_clear_data(window, cx),
                                0x4b => this.open_command(CommandMode::New, None, window, cx),
                                0x4f => this.open_file(window,cx),
                                0x14d => this.new_note(window,cx),
                                0x53 if this.workspace.layout().active==id => this.page_command(crate::commands::PageCommand::Save,cx),
                                0x143 => this.on_copy_current(&crate::CopyCurrentUrl, window, cx),
                                0x14c => this.toggle_theme(cx),
                                0x1bb => this.toggle_split_view(window, cx),
                                0x246 => this.on_open_app_menu(&crate::OpenAppMenu, window, cx),
                                0x31..=0x39 => this.switch_tab_index((key-0x31) as usize, cx),
                                0x231..=0x239 => this.switch_space_index((key-0x231) as usize, cx),
                                0x475=>this.jump_pane(None,cx),
                                0x425=>this.jump_pane(Some(crate::split::Edge::Left),cx),
                                0x426=>this.jump_pane(Some(crate::split::Edge::Top),cx),
                                0x427=>this.jump_pane(Some(crate::split::Edge::Right),cx),
                                0x428=>this.jump_pane(Some(crate::split::Edge::Bottom),cx),
                                0x325 => this.cycle_space(-1, cx),
                                0x327 => this.cycle_space(1, cx),
                                0x154 => this.restore_tab(None, cx),
                                0x109 => this.cycle_tab(-1, cx),
                                0x30 => this.adjust_zoom(0, cx),
                                0x144 => {
                                    let _ = page.host.focus_parent();
                                    this.bookmark_current_tab(window, cx);
                                }
                                9 => this.cycle_tab(1, cx),
                                _ => {}
                            },
                            _ => return,
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    pub fn web_surface(
        &mut self,
        id: &str,
        url: &str,
        radius: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.live.contains_key(id) && !self.startup_errors.contains(id) {
            if let Err(error) = self.create_page(id.to_owned(), url, None, window, cx) {
                self.startup_errors.insert(id.to_owned());
                eprintln!("[mugi-web] startup failed: {error:#}");
            }
        }
        let Some(page) = self.live.get_mut(id).filter(|p| !p.failed) else {
            let id = id.to_owned();
            let theme = crate::theme::Theme::for_mode(self.workspace.theme);
            let crashed = self
                .live
                .get(&id)
                .is_some_and(|p| p.host.webview().is_some());
            let retry = div()
                .id("web-retry")
                .cursor_pointer()
                .px_4()
                .py_2()
                .rounded_md()
                .bg(theme.ink)
                .text_color(theme.surface)
                .child(tr("重新加载"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.startup_errors.remove(&id);
                    this.live.remove(&id);
                    cx.notify();
                }));
            let repair = div()
                .id("web-runtime")
                .cursor_pointer()
                .text_sm()
                .underline()
                .child(tr("前往微软官网下载 WebView2 运行时"))
                .on_click(cx.listener(|_, _, _, cx| {
                    cx.open_url(
                        "https://developer.microsoft.com/microsoft-edge/webview2/#download-section",
                    )
                }));

            let hint = if crashed {
                tr("重新加载会打开当前网址，未保存的页面内容可能丢失。")
            } else {
                tr("请先重试。若仍无法启动，请安装或修复 WebView2 后重启 Mugi。")
            };
            return div()
                .size_full()
                .flex()
                .flex_col()
                .gap(gpui::px(12.))
                .items_center()
                .justify_center()
                .text_color(theme.ink)
                .child(if crashed {
                    tr("网页进程已退出")
                } else {
                    tr("网页引擎暂时不可用")
                })
                .child(div().text_color(theme.muted).text_sm().child(hint))
                .child(retry)
                .when(!crashed, |d| d.child(repair))
                .into_any_element();
        };
        if !page.visible {
            page.wake();
            let _ = page.host.set_visible(true);
            page.visible = true;
        }
        let frame = crate::theme::Theme::for_mode(self.workspace.theme)
            .frame
            .to_rgb();
        let rgb = [frame.r, frame.g, frame.b].map(|v| (v * 255.).round() as u8);
        let frosted = self.frosted_frame;
        let host = page.host.clone();
        let markers = self.markers.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let scale = window.scale_factor();
                let physical = |v: Pixels| (f32::from(v) * scale).round() as i32;
                let mut masks = Vec::new();
                let holes = markers
                    .borrow()
                    .iter()
                    .flat_map(|(b, r, rgb)| holes(bounds, *b, *r, scale, *rgb, &mut masks))
                    .collect();
                if let Err(error) = host
                    .resize(
                        physical(bounds.origin.x),
                        physical(bounds.origin.y),
                        physical(bounds.size.width),
                        physical(bounds.size.height),
                    )
                    .and_then(|_| host.set_rounded((radius * scale).round() as i32, rgb, frosted))
                    .and_then(|_| host.set_holes(holes, masks))
                {
                    tracing::warn!(%error,"page layout");
                }
            },
        )
        .size_full()
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};
    #[test]
    fn zoom_stays_with_host_in_one_space_and_reset_removes_it() {
        use crate::workspace::SpaceData;
        assert_eq!(next_zoom(110, 1), 125);
        assert_eq!(next_zoom(125, -1), 110);
        assert_eq!(next_zoom(25, -1), 25);
        assert_eq!(next_zoom(500, 1), 500);
        let original = serde_json::to_value(SpaceData::default()).unwrap();
        assert!(original.get("site_zoom").is_none());
        let mut a: SpaceData = serde_json::from_value(original).unwrap();
        let url = "https://example.org/doc";
        assert!(a.remember_zoom(url, 125));
        assert!(!a.remember_zoom(url, 125));
        assert!(!a.remember_zoom("file:///C:/test.pdf", 125));
        assert!(!a.remember_zoom(url, 0));
        assert_eq!(a.zoom_for("http://EXAMPLE.org:8080/other"), 1.25);
        assert_eq!(a.zoom_for("https://foo.example.org"), 1.);
        assert_eq!(SpaceData::default().zoom_for(url), 1.);
        assert!(a.remember_zoom(url, next_zoom(125, 0)));
        assert!(a.site_zoom.is_empty());
    }
    #[test]
    fn split_clips_are_relative_to_each_controller() {
        let rect = |x, w| Bounds::new(point(px(x), px(10.)), size(px(w), px(100.)));
        let popup = rect(85., 40.);
        let left = holes(rect(0., 100.), popup, 12., 1.5, [0; 3], &mut vec![]);
        let right = holes(rect(110., 100.), popup, 12., 1.5, [0; 3], &mut vec![]);
        assert_eq!(left.last(), Some(&[128, 18, 150, 132]));
        assert_eq!(right.last(), Some(&[0, 18, 23, 132]));
        assert!(left.iter().all(|r| r[2] == 150 && r[0] >= 128));
        assert!(right.iter().all(|r| r[0] == 0 && r[2] <= 23));
        assert!(holes(rect(140., 100.), popup, 12., 1.5, [0; 3], &mut vec![]).is_empty());
    }
    #[test]
    fn popup_cutout_has_no_extra_border() {
        let page = Bounds::new(point(px(0.), px(0.)), size(px(900.), px(500.)));
        let popup = Bounds::new(point(px(100.), px(50.)), size(px(564.), px(111.)));
        let rows = holes(page, popup, 12., 1., [0; 3], &mut vec![]);
        assert_eq!(rows.last(), Some(&[100, 62, 664, 149]));
        assert_eq!(rows.first(), Some(&[112, 50, 652, 51]));
        assert!(
            rows.iter()
                .all(|r| r[0] >= 100 && r[1] >= 50 && r[2] <= 664 && r[3] <= 161)
        );
    }
}
