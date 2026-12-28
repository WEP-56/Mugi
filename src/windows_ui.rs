//! One session writer for ordinary windows. Private windows never join that session.
use super::*;
use crate::i18n::tr;
use gpui::{Global, WeakEntity, WindowHandle, WindowId};
use std::rc::{Rc, Weak};
use tempfile::TempDir;

#[derive(Default)]
pub(crate) struct Windows {
    normal: Vec<(WindowId, WeakEntity<MugiApp>)>,
    private: Weak<TempDir>,
    private_views: Vec<(WindowId, WeakEntity<MugiApp>)>,
    display: DisplayPrefs,
    writer: Option<session::Worker>,
    cleanup: Vec<std::thread::JoinHandle<()>>,
}
impl Global for Windows {}

// Private windows have no settings editor and never join session sync.
#[derive(Default, Clone, PartialEq)]
struct DisplayPrefs {
    web_color_mode: crate::workspace::WebColorMode,
    engine: crate::workspace::Engine,
    disable_ai: bool,
    ask_all: bool,
    ask_targets: Vec<String>,
    custom_sites: Vec<crate::search::Custom>,
    custom_default: String,
    frosted_frame: bool,
    hide_media_strip: bool,
    hide_download_strip: bool,
}
impl DisplayPrefs {
    fn from_workspace(w: &Workspace) -> Self {
        let p = &w.preferences;
        Self {
            web_color_mode: p.web_color_mode,
            engine: p.engine,
            disable_ai: p.disable_ai,
            ask_all: p.ask_all,
            ask_targets: p.ask_targets.clone(),
            custom_sites: p.custom_sites.clone(),
            custom_default: p.custom_default.clone(),
            frosted_frame: p.frosted_frame,
            hide_media_strip: p.hide_media_strip,
            hide_download_strip: p.hide_download_strip,
        }
    }
    fn apply(&self, w: &mut Workspace) {
        w.preferences.web_color_mode = self.web_color_mode;
        w.preferences.engine = self.engine;
        w.preferences.disable_ai = self.disable_ai;
        w.preferences.ask_all = self.ask_all;
        w.preferences.ask_targets.clone_from(&self.ask_targets);
        w.preferences.custom_sites.clone_from(&self.custom_sites);
        w.preferences
            .custom_default
            .clone_from(&self.custom_default);
        w.preferences.frosted_frame = self.frosted_frame;
        w.preferences.hide_media_strip = self.hide_media_strip;
        w.preferences.hide_download_strip = self.hide_download_strip;
    }
}

fn open(
    app: &mut App,
    private: Option<Rc<TempDir>>,
    first: bool,
) -> gpui::Task<Result<WindowHandle<MugiApp>>> {
    let small = first && storage::needs_setup();
    let mut bounds = Bounds::centered(
        None,
        if small {
            size(px(820.), px(540.))
        } else {
            size(px(1260.), px(800.))
        },
        app,
    );
    if let Some(display) = app.primary_display() {
        let shift = px((app.windows().len() % 5) as f32 * 22.);
        let available = display.visible_bounds();
        bounds.origin.x += shift.min(available.right() - bounds.right());
        bounds.origin.y += shift.min(available.bottom() - bounds.bottom());
    }
    let title = if private.is_some() {
        tr("Mugi · 无痕浏览")
    } else {
        "Mugi"
    };
    app.open_window(
        WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                appears_transparent: true,
                ..Default::default()
            }),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(560.), px(480.))),
            ..Default::default()
        },
        move |window, cx| cx.new(|cx| MugiApp::new(window, cx, private, first)),
    )
}

pub fn start(app: &mut App, launches: async_channel::Receiver<String>) {
    wordmarks::start(app);
    app.set_global(Windows::default());
    app.set_global(updates::State::default());
    // GPUI fires on_window_closed before it releases the root entity. Let
    // release_session close controllers and enqueue cleanup before quitting.
    app.set_quit_mode(gpui::QuitMode::Explicit);
    app.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.spawn(async move |cx| {
                let jobs =
                    cx.update(|app| std::mem::take(&mut app.global_mut::<Windows>().cleanup));
                cx.background_executor()
                    .spawn(async move {
                        for job in jobs {
                            let _ = job.join();
                        }
                    })
                    .await;
                cx.update(|app| {
                    if app.windows().is_empty() {
                        app.quit();
                    }
                });
            })
            .detach();
        }
    })
    .detach();
    let first = open(app, None, true);
    app.spawn(async move |cx| {
        let initial = first.await.inspect_err(|_| cx.update(|app| app.quit()))?;
        // Only the first window of the process starts an automatic check.
        cx.update(|app| {
            if initial
                .read(app)
                .is_ok_and(|a| !a.workspace.preferences.disable_update_check)
            {
                updates::check(app);
            }
        });
        // A forwarded link always belongs to an ordinary window, even if the
        // last ordinary window was closed while a private window stayed open.
        while let Ok(url) = launches.recv().await {
            let target = cx.update(|app| {
                let id = app.global::<Windows>().normal.last()?.0;
                app.windows()
                    .into_iter()
                    .find(|w| w.window_id() == id)?
                    .downcast::<MugiApp>()
            });
            let target = match target {
                Some(h) => h,
                None => cx.update(|app| open(app, None, true)).await?,
            };
            let _ = target.update(cx, |this, w, cx| {
                w.activate_window();
                if crate::system_browser::notebook::valid_launch(&url) {
                    this.open_local(&url, false, w, cx);
                } else if !url.is_empty() {
                    this.go(&url, CommandMode::New, None, None, cx);
                }
            });
        }
        Ok::<_, anyhow::Error>(())
    })
    .detach_and_log_err(app);
    app.activate(true);
}

impl MugiApp {
    pub fn delete_space(&mut self, cx: &mut Context<Self>) {
        if self.private.is_some() || self.workspace.spaces.len() < 2 {
            return;
        }
        if self.writer_missing(cx) || self.save_failed {
            self.show_notice(tr("无法保存空间列表，请稍后再试"), None, cx);
            return;
        }
        let space = self.workspace.current.clone();
        let peers = self.normal_peers(cx);
        for app in std::iter::once(&*self).chain(peers.iter().map(|p| p.read(cx))) {
            if app.activity.choosing.as_ref() == Some(&space)
                || app
                    .workspace
                    .data
                    .get(&space)
                    .is_some_and(|d| d.downloads.iter().any(|d| d.active()))
            {
                self.show_notice(tr("请先完成或取消此空间的下载"), None, cx);
                return;
            }
            if app.extensions.busy.is_some() || app.clearing_data(&space) {
                self.show_notice(tr("正在处理空间数据，请稍后再试"), None, cx);
                return;
            }
        }
        self.release_space(&space, cx);
        self.workspace.remove_current_space();
        for peer in peers {
            peer.update(cx, |app, cx| {
                app.release_space(&space, cx);
                app.workspace.sync_shared(&self.workspace);
                cx.notify();
            });
        }
        self.save_session(cx);
    }
    fn release_space(&mut self, space: &str, cx: &mut Context<Self>) {
        if self.workspace.current == space {
            self.close_panel(cx);
            self.clear_password_clipboard();
        }
        if let Some(data) = self.workspace.data.get(space) {
            for d in &data.downloads {
                self.activity.transfers.remove(&d.id);
            }
        }
        self.live.retain(|_, page| {
            if page.space != space {
                return true;
            }
            let _ = page.host.close();
            false
        });
    }
    pub fn new_window(&mut self, private: bool, cx: &mut Context<Self>) {
        self.close_panel(cx);
        let dir = if private {
            let windows = cx.global_mut::<Windows>();
            let dir = match windows.private.upgrade() {
                Some(dir) => dir,
                None => match tempfile::Builder::new().prefix("Mugi-InPrivate-").tempdir() {
                    Ok(dir) => Rc::new(dir),
                    Err(_) => {
                        self.show_notice(tr("无法创建无痕窗口，请检查临时目录权限"), None, cx);
                        return;
                    }
                },
            };
            windows.private = Rc::downgrade(&dir);
            Some(dir)
        } else {
            None
        };
        let task = open(cx, dir, false);
        cx.spawn(async move |weak, cx| {
            if let Err(e) = task.await {
                tracing::error!(%e,"open browser window");
                let _ = weak.update(cx, |app, cx| app.show_notice(tr("无法创建窗口"), None, cx));
            }
        })
        .detach();
    }

    pub fn normal_peers(&self, cx: &App) -> Vec<Entity<Self>> {
        if self.private.is_some() {
            return Vec::new();
        }
        cx.global::<Windows>()
            .normal
            .iter()
            .filter(|(id, _)| *id != self.window_id)
            .filter_map(|(_, weak)| weak.upgrade())
            .collect()
    }
    pub fn activated(&self, cx: &mut Context<Self>) {
        let list = &mut cx.global_mut::<Windows>().normal;
        if let Some(i) = list.iter().position(|(id, _)| *id == self.window_id) {
            let entry = list.remove(i);
            list.push(entry);
        }
    }
    pub fn init_session(
        window_id: WindowId,
        private: bool,
        first: bool,
        cx: &mut Context<Self>,
    ) -> (Option<storage::Store>, Workspace, extensions::Manager) {
        if private {
            let mut workspace = Workspace::private();
            let weak = cx.weak_entity();
            let windows = cx.global_mut::<Windows>();
            windows.display.apply(&mut workspace);
            windows.private_views.push((window_id, weak));
            return (None, workspace, Default::default());
        }
        let source = cx
            .global::<Windows>()
            .normal
            .last()
            .and_then(|(_, weak)| weak.upgrade());
        let weak = cx.weak_entity();
        cx.global_mut::<Windows>().normal.push((window_id, weak));
        if let Some(source) = source {
            let source = source.read(cx);
            return (
                None,
                source.workspace.new_window(),
                source.extensions.for_window(),
            );
        }
        let (store, mut workspace) = match storage::root().and_then(storage::Store::open) {
            Ok((db, w)) => (Some(db), w),
            Err(error) => {
                tracing::error!(%error,"cannot open session");
                (None, Workspace::initial())
            }
        };
        if !first || workspace.preferences.start_empty {
            workspace.layout_mut().active.clear();
        }
        Self::sync_display(&workspace, cx);
        (store, workspace, extensions::Manager::new())
    }
    pub fn install_writer(mut db: storage::Store, cx: &mut Context<Self>) {
        let (status, rx) = async_channel::unbounded();
        cx.global_mut::<Windows>().writer = session::Worker::start(move |w| db.save(w), status)
            .map_err(|error| tracing::error!(%error,"start session writer"))
            .ok();
        cx.spawn(async move |_, cx| {
            while let Ok(failed) = rx.recv().await {
                cx.update(|app| {
                    for (_, weak) in app.global::<Windows>().normal.clone() {
                        let _ = weak.update(app, |a, cx| {
                            a.save_failed = failed;
                            cx.notify();
                        });
                    }
                });
            }
        })
        .detach();
    }
    pub fn writer_missing(&self, cx: &App) -> bool {
        self.private.is_none() && cx.global::<Windows>().writer.is_none()
    }
    pub fn save_session(&self, cx: &App) {
        if self.private.is_some() {
            return;
        }
        let windows = cx.global::<Windows>();
        if let Some(writer) = &windows.writer {
            // Keep the most recently active window first regardless of which
            // window triggered this write. Only the saved snapshot combines tabs.
            let peers = self.normal_peers(cx);
            let active = peers
                .iter()
                .map(|p| p.read(cx))
                .find(|p| {
                    windows
                        .normal
                        .last()
                        .is_some_and(|(id, _)| *id == p.window_id)
                })
                .unwrap_or(self);
            let mut snapshot = active.workspace.clone();
            if active.window_id != self.window_id {
                snapshot.include_tabs(&self.workspace, false);
            }
            for peer in peers.iter().map(|p| p.read(cx)) {
                if peer.window_id != active.window_id {
                    snapshot.include_tabs(&peer.workspace, false);
                }
            }
            writer.save(snapshot);
        }
    }
    fn sync_display(workspace: &Workspace, cx: &mut Context<Self>) {
        let display = DisplayPrefs::from_workspace(workspace);
        let windows = cx.global_mut::<Windows>();
        if windows.display == display {
            return;
        }
        windows.display = display.clone();
        for (_, view) in windows.private_views.clone() {
            let _ = view.update(cx, |app, cx| {
                display.apply(&mut app.workspace);
                app.sync_web_colors();
                cx.notify();
            });
        }
    }

    pub fn observe_session(&mut self, cx: &mut Context<Self>) {
        Self::sync_display(&self.workspace, cx);
        for peer in self.normal_peers(cx) {
            peer.update(cx, |other, cx| {
                let theme_changed = other.workspace.theme != self.workspace.theme;
                let zoom_changed = other.workspace.data.iter().any(|(id, data)| {
                    self.workspace
                        .data
                        .get(id)
                        .is_some_and(|s| s.site_zoom != data.site_zoom)
                });
                let refresh = other.workspace.sync_shared(&self.workspace);
                let extensions = other.extensions.sync_shared(&self.extensions);
                if refresh || extensions {
                    if theme_changed {
                        other.sync_input_themes(cx);
                    }
                    other.sync_web_colors();
                    if zoom_changed {
                        other.sync_zoom();
                    }
                    cx.notify();
                }
            });
        }
        self.pending_save = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(350))
                .await;
            let _ = weak.update(cx, |app, cx| app.save_session(cx));
        }));
    }
    pub fn release_session(&mut self, cx: &mut App) {
        self.notes.flush(cx);
        self.clear_password_clipboard();
        self.pending_save = None;
        // Only the closing window owns these WebView2 operations.
        let transfers = std::mem::take(&mut self.activity.transfers);
        let interrupted: Vec<_> = transfers.keys().cloned().collect();
        drop(transfers);
        for (_, page) in self.live.drain() {
            let _ = page.host.close();
        }
        if let Some(private) = self.private.take() {
            cx.global_mut::<Windows>()
                .private_views
                .retain(|(id, _)| *id != self.window_id);
            if let Ok(dir) = Rc::try_unwrap(private) {
                // WebView2 releases file handles after the controllers close.
                let jobs = &mut cx.global_mut::<Windows>().cleanup;
                jobs.retain(|j| !j.is_finished());
                jobs.push(std::thread::spawn(move || {
                    for _ in 0..80 {
                        std::thread::sleep(Duration::from_millis(75));
                        if std::fs::remove_dir_all(dir.path()).is_ok() || !dir.path().exists() {
                            return;
                        }
                    }
                    tracing::warn!("WebView2 still holds temporary files");
                }));
            }
            return;
        }
        cx.global_mut::<Windows>()
            .normal
            .retain(|(id, _)| *id != self.window_id);
        if let Some(peer) = self.normal_peers(cx).last() {
            peer.update(cx, |app, cx| {
                for item in app
                    .workspace
                    .data
                    .values_mut()
                    .flat_map(|d| &mut d.downloads)
                {
                    if item.active() && interrupted.contains(&item.id) {
                        item.status = crate::activity::Status::Interrupted;
                    }
                }
                app.workspace.include_tabs(&self.workspace, true);
                app.save_session(cx);
                cx.notify();
            });
        } else {
            self.save_session(cx);
            if let Some(writer) = cx.global_mut::<Windows>().writer.take() {
                writer.finish();
            }
        }
    }
}

impl MugiApp {
    pub fn drop_outside(
        &mut self,
        item: drag::Item,
        pos: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        use windows::Win32::{
            Foundation::POINT,
            Graphics::Gdi::ClientToScreen,
            UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, WindowFromPoint},
        };
        let Some(source) = self.native_window else {
            return;
        };
        if item.whole
            || item.url.is_some()
            || item.space != self.workspace.current
            || self.closing.is_some()
        {
            return;
        }
        let bookmark = self.workspace.find_bookmark_link(&item.id);
        if bookmark.is_none() && !self.workspace.tabs.contains_key(&item.id) {
            return;
        }
        let scale = window.scale_factor();
        let mut pt = POINT {
            x: (f32::from(pos.x) * scale).round() as i32,
            y: (f32::from(pos.y) * scale).round() as i32,
        };
        if !unsafe { ClientToScreen(source, &mut pt) }.as_bool() {
            return;
        }
        let root = unsafe { GetAncestor(WindowFromPoint(pt), GA_ROOT) };
        if root == source || root.0.is_null() {
            return;
        }
        let target = cx
            .windows()
            .into_iter()
            .filter(|h| h.window_id() != self.window_id)
            .filter_map(|h| h.downcast::<Self>())
            .find(|h| h.read(cx).is_ok_and(|a| a.native_window == Some(root)));
        // A bookmark opens in the destination profile. It never moves the
        // source item or creates a window when dropped on the desktop.
        if let Some(bookmark) = bookmark {
            let (Some(handle), Some(url)) = (target, drag::link(&bookmark.url)) else {
                return;
            };
            cx.defer(move |cx| {
                let _ = handle.update(cx, |dest, window, cx| {
                    if dest.closing.is_some()
                        || dest.in_setup()
                        || dest.activity.fullscreen.active()
                    {
                        return;
                    }
                    dest.close_panel(cx);
                    dest.editing = None;
                    dest.open_bookmark(&url, Some(&bookmark.title), BookmarkOpenTarget::New, cx);
                    window.activate_window();
                });
            });
            return;
        }
        // Never silently turn a missed hit on one of our own controls into a tear-off.
        let mut process = 0;
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
                root,
                Some(&mut process),
            );
        }
        if target.is_none() && process == std::process::id() {
            return;
        }
        let private = self.private.clone();
        cx.spawn(async move |weak, cx| {
            let handle = match target {
                Some(existing) => Ok(existing),
                None => cx.update(|app| open(app, private, false)).await,
            };
            let result = handle.and_then(|h| {
                h.update(cx, |dest, w, cx| -> Result<()> {
                    anyhow::ensure!(
                        dest.closing.is_none()
                            && !dest.in_setup()
                            && !dest.activity.fullscreen.active(),
                        tr("目标窗口暂时无法接收标签")
                    );
                    let parent = hwnd(w)?;
                    let id = item.id;
                    let (page, pending) = weak.update(cx, |src, cx| -> Result<_> {
                        anyhow::ensure!(
                            src.private.is_some() == dest.private.is_some(),
                            tr("普通窗口和无痕窗口之间不能移动标签")
                        );
                        anyhow::ensure!(
                            src.closing.is_none()
                                && src.workspace.current == item.space
                                && src.workspace.can_transfer(&id, &dest.workspace),
                            tr("标签或空间已改变")
                        );
                        if let Some(page) = src.live.get(&id) {
                            page.host.reparent(parent)?;
                        }
                        src.workspace.transfer_tab(&id, &mut dest.workspace);
                        src.notice = None;
                        cx.notify();
                        Ok((src.live.remove(&id), src.shell_gets.remove(&id)))
                    })??;
                    dest.close_panel(cx);
                    dest.editing = None;
                    dest.notice = None;
                    if let Some(view) = dest.inactive_views.get_mut(&item.space) {
                        view.undo = None;
                    }
                    if let Some(page) = page {
                        dest.live.insert(id.clone(), page);
                        dest.listen_page(id.clone(), w, cx);
                    }
                    if let Some(url) = pending {
                        dest.shell_gets.insert(id.clone(), url);
                    }
                    dest.select_tab(&id, false, cx);
                    w.activate_window();
                    Ok(())
                })?
            });
            if let Err(error) = result {
                let _ = weak.update(cx, |src, cx| {
                    src.show_notice(&trf!("无法移动标签 · {error}", error = error), None, cx)
                });
            }
        })
        .detach();
    }
}
