#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
mod i18n;
mod activity;
mod activity_ui;
mod address_input;
mod assets;
mod browser;
mod closing;
mod commands;
mod components;
mod corners;
mod desktop;
mod drag;
mod drag_ghost;
mod extensions;
mod favicons;
mod gumi_view;
mod history;
mod migration;
mod motion;
mod notes;
mod notifications;
mod ole;
mod pages;
mod panels;
mod performance;
mod recovery;
mod search;
mod session;
mod setup;
mod sidebar;
mod site_info;
mod sites;
mod split;
mod storage;
mod system_browser;
mod theme;
mod toolbar;
mod updates;
mod vault;
mod vault_windows;
mod webview;
mod windows_ui;
mod wordmarks;
mod workspace;

use crate::i18n::tr;
use std::collections::HashMap;
use std::time::Duration;

use address_input::{InputEvent, InputStyle, TextInput};
use anyhow::Result;
use gpui::{
    App, Bounds, ClipboardItem, Context, Entity, FocusHandle, Focusable, KeyBinding, MouseButton,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollHandle, Size, TitlebarOptions, Window,
    WindowBounds, WindowOptions, actions, div, prelude::*, px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use sites::{domain, parse_address, search_url};
use theme::{FONT_UI, LayoutMetrics, Theme, ThemeMode};
use tracing::info;
use url::Url;
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::GetDpiForWindow,
        Shell::SetCurrentProcessExplicitAppUserModelID,
        WindowsAndMessaging::{
            ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, LoadImageW, SendMessageW,
            WM_SETICON,
        },
    },
};
use workspace::{Placement, SpaceIcon, ToolbarMode, Workspace};

actions!(
    mugi,
    [
        NewWindow,
        NewPrivateWindow,
        TranslationPopup,
        AdBlockPopup,
        UserscriptPopup,
        TranslatePage,
        TranslateWholePage,
        TranslateInput,
        OpenSettings,
        Dismiss,
        ToggleSidebar,
        ToggleToolbarMode,
        RestoreClosedTab,
        OpenCommandNew,
        OpenCommandAddress,
        BookmarkCurrent,
        TogglePinActive,
        CloseActiveTab,
        CopyCurrentUrl,
        ToggleSplit,
        OpenArchive,
        NewNote,
        OpenHistory,
        ClearData,
        OpenFile,
        SavePage,
        PrintPage,
        HardReload,
        DeveloperTools,
        OpenDownloads,
        FindPage,
        BrowserFullscreen,
        RenameActive,
        ReloadActive,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        ToggleTheme,
        OpenAppMenu,
        HistoryBack,
        HistoryForward,
        PrevSpace,
        NextSpace,
        NextPane,
        PaneLeft,
        PaneRight,
        PaneUp,
        PaneDown,
        NextTab,
        PrevTab,
        Space1,
        Space2,
        Space3,
        Space4,
        Space5,
        Space6,
        Space7,
        Space8,
        Space9,
        Tab1,
        Tab2,
        Tab3,
        Tab4,
        Tab5,
        Tab6,
        Tab7,
        Tab8,
        Tab9,
    ]
);

pub const SHORTCUTS: &[(&str, &str)] = &[
    ("新建网站笔记", "Ctrl Shift M"),
    ("打开命令栏", "Ctrl K"),
    ("下载管理", "Ctrl J"),
    ("浏览器全屏", "F11"),
    ("新建标签页", "Ctrl T"),
    ("新建窗口", "Ctrl N"),
    ("新建无痕窗口", "Ctrl Shift N"),
    ("编辑网址", "Alt D"),
    ("显示或隐藏侧边栏", "Ctrl Shift S"),
    ("浏览历史", "Ctrl H"),
    ("归档与休眠", "Ctrl Shift H"),
    ("清除浏览数据", "Ctrl Shift Delete"),
    ("打开本地文件", "Ctrl O"),
    ("网页另存为", "Ctrl S"),
    ("打印", "Ctrl P"),
    ("忽略缓存刷新", "Ctrl Shift R"),
    ("开发者工具", "F12"),
    ("切换工具栏位置", "Ctrl Shift B"),
    ("收藏当前标签页", "Ctrl Shift D"),
    ("固定或取消固定", "Ctrl D"),
    ("切换空间", "Alt 1-9"),
    ("重命名标签或收藏", "F2"),
    ("复制当前链接", "Ctrl Shift C"),
    ("下一分屏", "Alt F6"),
    ("按方向切换分屏", "Ctrl Alt Shift ↑ ↓ ← →"),
    ("分屏浏览", "Ctrl Shift +"),
    ("恢复标签页", "Ctrl Shift T"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
    Split,
    Swap,
    Divider(u8),
    App,
    Add,
    Site,
    Tab,
    Folder,
    Space,
    Spaces,
    Move,
    Back,
    Forward,
    BmRoot,
    BmLink,
    BmFolder,
    BmMove,
    Toolbar,
    Note,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandMode {
    New,
    Address,
    Replace,
    Split,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookmarkOpenTarget {
    New,
    Current,
    Split,
    Pinned,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResizeDrag {
    Notes,
    Sidebar,
    Split(crate::split::Handle, bool),
}

#[derive(Debug, Clone)]
pub enum Panel {
    Notes,
    Menu {
        kind: MenuKind,
        point: Point<Pixels>,
        id: Option<String>,
    },
    Command {
        mode: CommandMode,
        folder: Option<String>,
    },
    BookmarkEditor {
        item_id: Option<String>,
        parent_id: String,
    },
    Archive,
    History,
    SiteInfo(site_info::SiteInfo),
    Activity(bool),
    Settings,
    Extension,
    Find,
    SpaceEditor {
        id: Option<String>,
    },
    Shortcuts,
    DeleteSpace,
    ClearArchive,
}

#[derive(Debug, Clone)]
pub struct Notice {
    seq: u64,
    pub text: String,
    pub undo_snapshot: Option<Workspace>,
}

#[derive(Default)]
struct SpaceView {
    sidebar: ScrollHandle,
    archive: ScrollHandle,
    undo: Option<Notice>,
}

impl SpaceView {
    fn activate(
        self,
        sidebar: &mut ScrollHandle,
        archive: &mut ScrollHandle,
        notice: &mut Option<Notice>,
    ) -> Self {
        Self {
            sidebar: std::mem::replace(sidebar, self.sidebar),
            archive: std::mem::replace(archive, self.archive),
            undo: std::mem::replace(notice, self.undo).filter(|n| n.undo_snapshot.is_some()),
        }
    }
}

#[test]
fn space_scroll_and_undo_round_trip() {
    let mut sidebar = ScrollHandle::new();
    let mut archive = ScrollHandle::new();
    sidebar.set_offset(gpui::point(px(0.), px(-137.)));
    archive.set_offset(gpui::point(px(0.), px(-24.)));
    let mut notice = Some(Notice {
        seq: 1,
        text: "A".into(),
        undo_snapshot: Some(Workspace::initial()),
    });
    let a = SpaceView::default().activate(&mut sidebar, &mut archive, &mut notice);
    assert!(notice.is_none());
    assert_eq!(sidebar.offset().y, px(0.));
    notice = Some(Notice {
        seq: 2,
        text: "B".into(),
        undo_snapshot: None,
    });
    let b = a.activate(&mut sidebar, &mut archive, &mut notice);
    assert!(b.undo.is_none());
    assert_eq!(notice.unwrap().text, "A");
    assert_eq!(sidebar.offset().y, px(-137.));
    assert_eq!(archive.offset().y, px(-24.));
}

pub struct MugiApp {
    password_clipboard: Option<u32>,
    gumi: gumi_view::Resident,
    notes: notes::Notes,
    setup: setup::Setup,
    extensions: extensions::Manager,
    activity: activity::Activity,
    inactive_views: HashMap<String, SpaceView>,
    drag: drag::DragState,
    live: HashMap<String, browser::Page>,
    startup_errors: std::collections::HashSet<String>,
    provider: Option<search::Choice>,
    shell_gets: HashMap<String, String>,
    restored: HashMap<String, String>,
    markers: browser::Markers,
    generation: u64,
    closing: Option<String>,
    displayed_space: String,
    window_id: gpui::WindowId,
    native_window: Option<HWND>,
    frosted_frame: bool,
    private: Option<std::rc::Rc<tempfile::TempDir>>,
    save_failed: bool,
    pending_save: Option<gpui::Task<()>>,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) workspace: Workspace,
    pub(crate) panel: Option<Panel>,
    pub(crate) editing: Option<String>,
    pub(crate) notice: Option<Notice>,
    pub(crate) notice_seq: u64,
    copied: Option<(String, gpui::Task<()>)>,
    pub(crate) sidebar_open: bool,
    pub(crate) peek: bool,
    pub(crate) saved_sidebar_width: Option<f32>,
    pub(crate) pane_hover: Option<String>,
    pub(crate) resizing: Option<ResizeDrag>,
    motion: motion::Motion,
    pub(crate) last_viewport: Size<Pixels>,
    // Page-level interactive state
    pub(crate) forma_last_project: usize,
    pub(crate) collection_query: String,
    pub(crate) linear_tasks: [bool; 5],
    // Scroll handles
    pub(crate) sidebar_scroll: ScrollHandle,
    pub(crate) command_scroll: ScrollHandle,
    space_scroll: ScrollHandle,
    pub(crate) archive_scroll: ScrollHandle,
    archive_sleep: bool,
    history: history::HistoryPanel,
    pub(crate) page_scrolls: HashMap<String, ScrollHandle>,
    // Shared text inputs (IME-enabled)
    pub(crate) inline_input: Entity<TextInput>,
    pub(crate) command_input: Entity<TextInput>,
    pub(crate) command_index: usize,
    pub(crate) bm_title_input: Entity<TextInput>,
    pub(crate) bm_url_input: Entity<TextInput>,
    pub(crate) bm_parent_draft: String,
    pub(crate) bm_error: Option<String>,
    pub(crate) bm_folder_picker_open: bool,
    pub(crate) archive_search_input: Entity<TextInput>,
    pub(crate) space_name_input: Entity<TextInput>,
    pub(crate) space_icon_draft: SpaceIcon,
    space_color_draft: Option<u32>,
    pub(crate) collection_search_input: Entity<TextInput>,
    pub(crate) notion_note_input: Entity<TextInput>,
    pub(crate) chat_input: Entity<TextInput>,
    pub(crate) google_search_input: Entity<TextInput>,
    pub(crate) find_input: Entity<TextInput>,
}

fn hwnd(window: &Window) -> Result<HWND> {
    match HasWindowHandle::window_handle(window)
        .map_err(|e| anyhow::anyhow!("Win32 window handle: {e:?}"))?
        .as_raw()
    {
        RawWindowHandle::Win32(handle) => Ok(HWND(handle.hwnd.get() as *mut _)),
        _ => anyhow::bail!("Mugi requires a Win32 window"),
    }
}

fn install_window_icon(window: &Window) {
    let Ok(window_handle) = hwnd(window) else {
        return;
    };
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else {
            return;
        };
        let resource = windows::core::PCWSTR(1usize as *const u16);
        let Ok(icon) = LoadImageW(
            Some(module.into()),
            resource,
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        ) else {
            return;
        };
        let handle = LPARAM(icon.0 as isize);
        let _ = SendMessageW(
            window_handle,
            WM_SETICON,
            Some(WPARAM(ICON_BIG as usize)),
            Some(handle),
        );
        let _ = SendMessageW(
            window_handle,
            WM_SETICON,
            Some(WPARAM(ICON_SMALL as usize)),
            Some(handle),
        );
    }
}

impl MugiApp {
    fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        private: Option<std::rc::Rc<tempfile::TempDir>>,
        first: bool,
    ) -> Self {
        install_window_icon(window);
        if let Ok(parent) = hwnd(window) {
            info!(
                parent = ?parent,
                dpi = unsafe { GetDpiForWindow(parent) },
                "Mugi native GPUI frontend started"
            );
        }

        let window_id = Window::window_handle(window).window_id();
        let (store, workspace, extensions) =
            Self::init_session(window_id, private.is_some(), first, cx);
        if first {
            i18n::select(&workspace.preferences.ui_language);
        }
        cx.observe_window_activation(window, |this, w, cx| {
            if !w.is_window_active() {
                this.gumi.borrow_mut().release();
                this.lock_passwords(cx);
            }
            if w.is_window_active() && this.private.is_none() {
                this.activated(cx);
                let current = system_browser::current();
                if this.default_visible() && current == "Mugi" && this.setup.default != "Mugi" {
                    this.setup.celebrate();
                }
                this.setup.default = current;
                cx.notify();
            }
        })
        .detach();
        if let Some(db) = &store {
            let jobs = db.icon_backfill_jobs(&workspace);
            cx.spawn(async move |weak, cx| {
                for (id, path, hosts) in jobs {
                    let result = cx
                        .background_executor()
                        .spawn(async move { favicons::backfill(hosts, &path) })
                        .await;
                    if let Ok(found) = result {
                        if weak
                            .update(cx, |this, cx| {
                                if let Some(data) = this.workspace.data.get_mut(&id) {
                                    if data.icons.merge_missing(found) {
                                        cx.notify();
                                    }
                                }
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                }
            })
            .detach();
        }
        if let Some(db) = store {
            Self::install_writer(db, cx);
        }
        if private.is_none() {
            Self::start_idle_timer(cx);
            cx.observe_self(Self::observe_session).detach();
        }
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            weak.update(cx, |a, cx| a.can_close_notes(cx))
                .unwrap_or(true)
        });
        cx.on_release(Self::release_session).detach();
        let theme = Theme::for_mode(workspace.theme);
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);

        let inline_input = cx.new(|cx| {
            let mut input = TextInput::with_blur_tracking(
                "名称",
                InputStyle::inline_rename(&theme),
                window,
                cx,
            );
            input.set_max_len(Some(80));
            input
        });
        let command_input =
            cx.new(|cx| TextInput::new("搜索或输入网址", InputStyle::command(&theme), cx));
        let bm_title_input = cx.new(|cx| {
            let mut input = TextInput::new("名称", InputStyle::dialog(&theme), cx);
            input.set_max_len(Some(80));
            input
        });
        let bm_url_input =
            cx.new(|cx| TextInput::new("https://example.com", InputStyle::dialog(&theme), cx));
        let archive_search_input =
            cx.new(|cx| TextInput::new("搜索归档", InputStyle::search(&theme), cx));
        let space_name_input = cx.new(|cx| {
            let mut input = TextInput::new("空间名称", InputStyle::dialog(&theme), cx);
            input.set_max_len(Some(28));
            input
        });
        let collection_search_input = cx
            .new(|cx| TextInput::new("搜索图片", InputStyle::page_search(&theme, 36.0, 14.0), cx));
        let notion_note_input = cx.new(|cx| {
            TextInput::new(
                "继续记录想法…",
                InputStyle::page_search(&theme, 34.0, 15.0),
                cx,
            )
        });
        let chat_input = cx.new(|cx| {
            TextInput::new(
                "在 ChatGPT 中提问",
                InputStyle::page_search(&theme, 40.0, 15.0),
                cx,
            )
        });
        let google_search_input =
            cx.new(|cx| TextInput::new("搜索", InputStyle::page_search(&theme, 40.0, 15.0), cx));
        let find_input =
            cx.new(|cx| TextInput::new("在页面中查找", InputStyle::search(&theme), cx));

        // Subscribe to inline rename input
        cx.subscribe_in(
            &inline_input,
            window,
            |this, _ent, ev: &InputEvent, window, cx| match ev {
                InputEvent::Submit(text) => {
                    if let Some(id) = this.editing.take() {
                        this.workspace.rename_any(&id, text);
                    }
                    window.focus(&this.focus_handle, cx);
                    cx.notify();
                }
                InputEvent::Escape => {
                    this.editing = None;
                    window.focus(&this.focus_handle, cx);
                    cx.notify();
                }
                InputEvent::Blur => {
                    if let Some(id) = this.editing.take() {
                        let text = this.inline_input.read(cx).value().to_string();
                        this.workspace.rename_any(&id, &text);
                        cx.notify();
                    }
                }
                _ => {}
            },
        )
        .detach();

        // Subscribe to command palette input
        cx.subscribe_in(
            &command_input,
            window,
            |this, _ent, ev: &InputEvent, window, cx| {
                let Some(Panel::Command { mode, folder }) = this.panel.clone() else {
                    return;
                };
                let query = this.command_input.read(cx).value().to_string();
                match ev {
                    InputEvent::Changed(_) => {
                        this.command_index = 0;
                        this.command_scroll.scroll_to_item(this.command_index);
                        cx.notify();
                    }
                    InputEvent::ArrowDown => {
                        let len = this.command_result_count(mode, folder.as_deref(), &query);
                        if len > 0 {
                            this.command_index = (this.command_index + 1) % len;
                            this.command_scroll.scroll_to_item(this.command_index);
                            cx.notify();
                        }
                    }
                    InputEvent::ArrowUp => {
                        let len = this.command_result_count(mode, folder.as_deref(), &query);
                        if len > 0 {
                            this.command_index = (this.command_index + len - 1) % len;
                            this.command_scroll.scroll_to_item(this.command_index);
                            cx.notify();
                        }
                    }
                    InputEvent::Submit(_) => {
                        let idx = this.command_index;
                        this.run_command_result(mode, folder.as_deref(), &query, idx, window, cx);
                    }
                    InputEvent::Escape => {
                        this.close_panel(cx);
                        window.focus(&this.focus_handle, cx);
                        if let Some(host) = this.active_host() {
                            let _ = host.focus();
                        }
                    }
                    InputEvent::EmptyBackspace if this.provider.is_some() => {
                        this.select_provider(None, "", window, cx);
                    }
                    InputEvent::EmptyBackspace | InputEvent::Blur => {}
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &find_input,
            window,
            |this, _ent, ev: &InputEvent, window, cx| {
                let query = this.find_input.read(cx).value().to_string();
                match ev {
                    InputEvent::Changed(_) | InputEvent::Submit(_) => {
                        if let Some(host) = this.active_host() {
                            let _ = host.find_text(&query);
                        }
                        cx.notify();
                    }
                    InputEvent::Escape => {
                        this.close_panel(cx);
                        window.focus(&this.focus_handle, cx);
                        if let Some(host) = this.active_host() {
                            let _ = host.focus();
                        }
                    }
                    _ => {}
                }
            },
        )
        .detach();

        // Subscribe to bookmark editor inputs
        cx.subscribe_in(
            &bm_title_input,
            window,
            |this, _ent, ev: &InputEvent, window, cx| match ev {
                InputEvent::Submit(_) => {
                    if let Some(Panel::BookmarkEditor { item_id, .. }) = this.panel.clone() {
                        this.save_bookmark_editor(item_id.as_deref(), window, cx);
                    }
                }
                InputEvent::Escape => {
                    this.close_panel(cx);
                    window.focus(&this.focus_handle, cx);
                }
                _ => cx.notify(),
            },
        )
        .detach();
        cx.subscribe_in(
            &bm_url_input,
            window,
            |this, _ent, ev: &InputEvent, window, cx| match ev {
                InputEvent::Changed(_) => {
                    if this.bm_error.is_some() {
                        this.bm_error = None;
                    }
                    cx.notify();
                }
                InputEvent::Submit(_) => {
                    if let Some(Panel::BookmarkEditor { item_id, .. }) = this.panel.clone() {
                        this.save_bookmark_editor(item_id.as_deref(), window, cx);
                    }
                }
                InputEvent::Escape => {
                    this.close_panel(cx);
                    window.focus(&this.focus_handle, cx);
                }
                _ => {}
            },
        )
        .detach();

        // Archive and history share the search field, never their data.
        cx.subscribe_in(
            &archive_search_input,
            window,
            |this, _ent, ev: &InputEvent, window, cx| match ev {
                InputEvent::Changed(_) => {
                    if matches!(this.panel, Some(Panel::History)) {
                        this.history.reset_results();
                    }
                    cx.notify();
                }
                InputEvent::Escape => {
                    this.close_panel(cx);
                    window.focus(&this.focus_handle, cx);
                }
                _ => {}
            },
        )
        .detach();

        // Subscribe to space editor input
        cx.subscribe_in(
            &space_name_input,
            window,
            |this, _ent, ev: &InputEvent, window, cx| match ev {
                InputEvent::Changed(_) => cx.notify(),
                InputEvent::Submit(_) => {
                    if this.in_setup() {
                        this.advance_space(window, cx);
                        return;
                    }
                    if let Some(Panel::SpaceEditor { id }) = this.panel.clone() {
                        this.save_space_editor(id.as_deref(), cx);
                        window.focus(&this.focus_handle, cx);
                    }
                }
                InputEvent::Escape => {
                    this.close_panel(cx);
                    window.focus(&this.focus_handle, cx);
                }
                _ => {}
            },
        )
        .detach();

        // Subscribe to page inputs
        cx.subscribe_in(
            &collection_search_input,
            window,
            |this, _ent, ev: &InputEvent, _w, cx| {
                if let InputEvent::Changed(text) = ev {
                    this.collection_query = text.clone();
                    cx.notify();
                }
            },
        )
        .detach();
        cx.subscribe_in(
            &chat_input,
            window,
            |_this, _ent, ev: &InputEvent, _w, cx| match ev {
                InputEvent::Changed(_) => cx.notify(),
                InputEvent::Submit(prompt) => {
                    let trimmed = prompt.trim();
                    if !trimmed.is_empty() {
                        let mut target = Url::parse("https://chatgpt.com/").expect("static url");
                        target.query_pairs_mut().append_pair("q", trimmed);
                        cx.open_url(target.as_str());
                    }
                }
                _ => {}
            },
        )
        .detach();
        cx.subscribe_in(
            &google_search_input,
            window,
            |this, _ent, ev: &InputEvent, _w, cx| {
                if let InputEvent::Submit(term) = ev {
                    let trimmed = term.trim();
                    if !trimmed.is_empty() {
                        if let Some(aid) = this.workspace.active_tab().map(|t| t.id.clone()) {
                            this.navigate_tab(&aid, &search_url(trimmed), cx);
                        }
                    }
                }
            },
        )
        .detach();

        Self {
            gumi: Default::default(),
            notes: Default::default(),
            setup: setup::Setup::default(),
            extensions,
            password_clipboard: None,
            focus_handle,
            restored: workspace
                .data
                .values()
                .flat_map(|s| {
                    s.tabs
                        .iter()
                        .map(|(id, t)| (id.clone(), t.url().to_string()))
                })
                .collect(),
            workspace,
            private,
            window_id,
            native_window: hwnd(window).ok(),
            frosted_frame: false,
            save_failed: false,
            pending_save: None,
            drag: Self::init_drop(window, cx),
            live: Default::default(),
            activity: Default::default(),
            startup_errors: Default::default(),
            provider: None,
            shell_gets: Default::default(),
            markers: Default::default(),
            generation: 0,
            closing: None,
            displayed_space: String::new(),
            inactive_views: HashMap::new(),
            panel: None,
            editing: None,
            notice: None,
            notice_seq: 0,
            copied: None,
            sidebar_open: true,
            peek: false,
            saved_sidebar_width: None,
            pane_hover: None,
            resizing: None,
            motion: Default::default(),
            last_viewport: window.viewport_size(),
            forma_last_project: 0,
            collection_query: String::new(),
            linear_tasks: [true, true, false, false, false],
            sidebar_scroll: ScrollHandle::new(),
            command_scroll: ScrollHandle::new(),
            space_scroll: ScrollHandle::new(),
            archive_scroll: ScrollHandle::new(),
            archive_sleep: false,
            history: Default::default(),
            page_scrolls: HashMap::new(),
            inline_input,
            command_input,
            command_index: 0,
            bm_title_input,
            bm_url_input,
            bm_parent_draft: "bm-root".to_string(),
            bm_error: None,
            bm_folder_picker_open: false,
            archive_search_input,
            space_name_input,
            space_icon_draft: SpaceIcon::Box,
            space_color_draft: None,
            collection_search_input,
            notion_note_input,
            chat_input,
            google_search_input,
            find_input,
        }
    }

    fn sync_input_themes(&self, cx: &mut Context<Self>) {
        let theme = Theme::for_mode(self.workspace.theme);
        self.sync_password_theme(&theme, cx);
        for input in [
            &self.inline_input,
            &self.command_input,
            &self.bm_title_input,
            &self.bm_url_input,
            &self.archive_search_input,
            &self.space_name_input,
            &self.collection_search_input,
            &self.notion_note_input,
            &self.chat_input,
            &self.google_search_input,
        ] {
            input.update(cx, |inp, cx| inp.update_theme(&theme, cx));
        }
    }

    fn set_frosted_frame(&mut self, enabled: bool, window: &Window) {
        if self.frosted_frame != enabled {
            self.frosted_frame = enabled;
            window.set_background_appearance(if enabled {
                gpui::WindowBackgroundAppearance::Blurred
            } else {
                gpui::WindowBackgroundAppearance::Opaque
            });
        }
    }

    fn metrics(&self) -> LayoutMetrics {
        LayoutMetrics::compute(
            f32::from(self.last_viewport.width),
            f32::from(self.last_viewport.height),
            self.workspace.toolbar_mode == ToolbarMode::Sidebar,
            self.sidebar_open,
            self.saved_sidebar_width,
        )
    }

    pub(crate) fn scroll_for_page(&mut self, tab_id: &str) -> ScrollHandle {
        self.page_scrolls
            .entry(tab_id.to_string())
            .or_insert_with(ScrollHandle::new)
            .clone()
    }

    pub(crate) fn show_notice(
        &mut self,
        text: impl Into<String>,
        undo_snapshot: Option<Workspace>,
        cx: &mut Context<Self>,
    ) {
        let has_undo = undo_snapshot.is_some();
        self.notice_seq += 1;
        let seq = self.notice_seq;
        self.notice = Some(Notice {
            seq,
            text: text.into(),
            undo_snapshot,
        });
        let dur = Duration::from_millis(if has_undo { 4600 } else { 1700 });
        cx.spawn(async move |weak, cx| {
            let exit = Duration::from_millis(150);
            cx.background_executor().timer(dur - exit).await;
            let _ = weak.update(cx, |this, cx| {
                if this.notice.as_ref().is_some_and(|n| n.seq == seq) {
                    this.motion.toast_leaving = true;
                    cx.notify();
                }
            });
            cx.background_executor().timer(exit).await;
            let _ = weak.update(cx, |this, cx| {
                if this.notice.as_ref().is_some_and(|n| n.seq == seq) {
                    this.notice = None;
                    cx.notify();
                } else {
                    for view in this.inactive_views.values_mut() {
                        if view.undo.as_ref().is_some_and(|n| n.seq == seq) {
                            view.undo = None;
                        }
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn undo_notice(&mut self, cx: &mut Context<Self>) {
        if let Some(notice) = self.notice.take() {
            if let Some(snapshot) = notice.undo_snapshot {
                if snapshot.current != self.workspace.current {
                    return;
                }
                // Undo belongs to this space. Background navigation must survive it.
                let current = snapshot.current.clone();
                *self.workspace.layout_mut() = snapshot.layout().clone();
                let mut restored = (*snapshot).clone();
                restored.downloads = std::mem::take(&mut self.workspace.downloads);
                restored.icons = std::mem::take(&mut self.workspace.icons);
                restored.visits = std::mem::take(&mut self.workspace.visits);
                restored.keep_awake = std::mem::take(&mut self.workspace.keep_awake);
                restored.dark_exceptions = std::mem::take(&mut self.workspace.dark_exceptions);
                restored.disable_web_passwords = self.workspace.disable_web_passwords;
                restored.ask_download = self.workspace.ask_download;
                restored.site_zoom = std::mem::take(&mut self.workspace.site_zoom);
                self.workspace.data.insert(current, restored);
                self.sync_input_themes(cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn close_panel(&mut self, cx: &mut Context<Self>) {
        self.leave_passwords();
        self.dismiss_popup();
        self.panel = None;
        self.bm_folder_picker_open = false;
        self.bm_error = None;
        cx.notify();
    }

    pub(crate) fn open_menu(
        &mut self,
        kind: MenuKind,
        point: Point<Pixels>,
        id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if kind == MenuKind::Spaces {
            self.space_scroll = ScrollHandle::new();
            if let Some(index) = self
                .workspace
                .spaces
                .iter()
                .position(|s| s.id == self.workspace.current)
            {
                self.space_scroll.scroll_to_item(index);
            }
        }
        if matches!(kind, MenuKind::Back | MenuKind::Forward) {
            if let Some(host) = self.active_host() {
                let _ = host.read_history();
            }
        }
        self.panel = Some(Panel::Menu { kind, point, id });
        cx.notify();
    }

    pub(crate) fn open_command(
        &mut self,
        mode: CommandMode,
        folder: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(host) = self.active_host() {
            let _ = host.focus_parent();
        }
        let effective_mode = if self.workspace.active_tab().is_some() {
            mode
        } else {
            CommandMode::New
        };
        let placeholder = if effective_mode == CommandMode::Replace {
            "选择替换页面或输入网址"
        } else if effective_mode == CommandMode::Split {
            "选择分屏标签页或输入网址"
        } else {
            "搜索或输入网址"
        };
        let initial_val = if effective_mode == CommandMode::Address {
            self.workspace
                .active_tab()
                .map(|t| t.url().to_string())
                .unwrap_or_default()
        } else {
            String::new()
        };
        self.provider = None;
        self.command_index = 0;
        self.command_scroll.scroll_to_item(0);
        self.panel = Some(Panel::Command {
            mode: effective_mode,
            folder,
        });
        self.command_input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, cx);
            input.set_value(initial_val, window, cx);
            input.focus_and_select_all(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn open_archive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.workspace.is_private() {
            return;
        }
        self.panel = Some(Panel::Archive);
        self.archive_section(false, window, cx);
    }

    fn archive_section(&mut self, sleep: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.archive_sleep = sleep;
        self.archive_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.archive_search_input.update(cx, |input, cx| {
            input.clear(window, cx);
            input.set_placeholder(
                if sleep {
                    "搜索休眠标签"
                } else {
                    "搜索归档"
                },
                cx,
            );
            let has_items = if sleep {
                self.workspace
                    .tabs
                    .values()
                    .any(|t| t.suspended_at.is_some())
            } else {
                !self.workspace.archive.is_empty()
            };
            if has_items {
                input.focus(window, cx);
            }
        });
        cx.notify();
    }

    pub(crate) fn open_shortcuts(&mut self, cx: &mut Context<Self>) {
        self.panel = Some(Panel::Shortcuts);
        cx.notify();
    }

    pub(crate) fn open_space_editor(
        &mut self,
        id: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.workspace.is_private() {
            return;
        }
        let existing = id.and_then(|sid| self.workspace.space_by_id(sid)).cloned();
        let name = existing
            .as_ref()
            .map(|s| s.name.clone())
            .unwrap_or_default();
        self.space_color_draft = existing.as_ref().and_then(|s| s.color);
        self.space_icon_draft = existing.as_ref().map(|s| s.icon).unwrap_or(SpaceIcon::Box);
        self.panel = Some(Panel::SpaceEditor {
            id: id.map(ToString::to_string),
        });
        self.space_name_input.update(cx, |input, cx| {
            input.set_value(name, window, cx);
            input.focus_and_select_all(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn save_space_editor(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        let name = self.space_name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            return;
        }
        if let Some(sid) = id {
            self.workspace
                .update_space(sid, name, self.space_icon_draft);
        } else {
            self.workspace.create_space(name, self.space_icon_draft);
        }
        let sid = id.unwrap_or(&self.workspace.current);
        if let Some(space) = self.workspace.spaces.iter_mut().find(|s| s.id == sid) {
            space.color = self.space_color_draft;
        }
        self.close_panel(cx);
    }

    pub(crate) fn open_bookmark_editor(
        &mut self,
        item_id: Option<&str>,
        parent_id: &str,
        title: Option<&str>,
        url: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.workspace.is_private() {
            return;
        }
        let existing = item_id.and_then(|id| self.workspace.find_bookmark_link(id));
        let existing_parent = item_id
            .and_then(|id| self.workspace.find_bookmark_parent(id))
            .map(|(p, _)| p);
        let init_title = title
            .map(ToString::to_string)
            .or_else(|| existing.as_ref().map(|e| e.title.clone()))
            .unwrap_or_default();
        let init_url = url
            .map(ToString::to_string)
            .or_else(|| existing.as_ref().map(|e| e.url.clone()))
            .unwrap_or_default();
        self.bm_parent_draft = existing_parent.unwrap_or_else(|| parent_id.to_string());
        self.bm_error = None;
        self.bm_folder_picker_open = false;
        self.panel = Some(Panel::BookmarkEditor {
            item_id: item_id.map(ToString::to_string),
            parent_id: self.bm_parent_draft.clone(),
        });
        self.bm_title_input.update(cx, |input, cx| {
            input.set_value(init_title, window, cx);
            input.focus_and_select_all(window, cx);
        });
        self.bm_url_input.update(cx, |input, cx| {
            input.set_value(init_url, window, cx);
        });
        cx.notify();
    }

    pub(crate) fn save_bookmark_editor(
        &mut self,
        item_id: Option<&str>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw_url = self.bm_url_input.read(cx).value().to_string();
        let Some(resolved) = parse_address(&raw_url) else {
            self.bm_error = Some(tr("请输入有效网址").to_string());
            cx.notify();
            return;
        };
        let raw_title = self.bm_title_input.read(cx).value().trim().to_string();
        let final_title = if raw_title.is_empty() {
            domain(&resolved)
        } else {
            raw_title
        };
        let parent_id = self.bm_parent_draft.clone();
        if let Some(id) = item_id {
            self.workspace
                .update_bookmark_item(id, final_title, resolved, &parent_id);
        } else {
            if parent_id == "bm-favorites" && self.workspace.favorites.len() >= 8 {
                self.show_notice(tr("高频收藏最多保留 8 个"), None, cx);
                return;
            }
            self.workspace
                .add_bookmark_item(final_title, resolved, &parent_id);
        }
        self.close_panel(cx);
    }

    pub(crate) fn bookmark_current_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.workspace.is_private() {
            return;
        }
        let Some(active) = self.workspace.active_tab().cloned() else {
            return;
        };
        let url = active.url().to_string();
        let existing = self.workspace.find_bookmark_by_url(&url);
        let title = existing
            .as_ref()
            .map(|b| b.title.clone())
            .unwrap_or_else(|| active.title());
        self.open_bookmark_editor(
            existing.as_ref().map(|b| b.id.as_str()),
            "bm-root",
            Some(&title),
            Some(&url),
            window,
            cx,
        );
    }

    pub(crate) fn delete_bookmark(&mut self, id: &str, cx: &mut Context<Self>) {
        self.workspace.remove_bookmark_node(id);
        self.close_panel(cx);
    }

    pub(crate) fn move_bookmark(&mut self, id: &str, parent_id: &str, cx: &mut Context<Self>) {
        let already_fav = self.workspace.favorites.iter().any(|f| f.id == id);
        if parent_id == "bm-favorites" && !already_fav && self.workspace.favorites.len() >= 8 {
            self.show_notice(tr("高频收藏最多保留 8 个"), None, cx);
            return;
        }
        self.workspace.move_bookmark(id, parent_id, None);
        self.close_panel(cx);
    }

    pub(crate) fn new_bookmark_folder(
        &mut self,
        parent_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = self
            .workspace
            .create_bookmark_folder(tr("新建文件夹").to_string(), parent_id);
        self.close_panel(cx);
        let m = self.metrics();
        if m.narrow || !self.sidebar_open {
            self.peek = true;
        }
        self.begin_rename(&id, tr("新建文件夹"), window, cx);
    }

    pub(crate) fn new_pinned_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self
            .workspace
            .create_folder(tr("新建文件夹").to_string(), Vec::new());
        self.close_panel(cx);
        let m = self.metrics();
        if m.narrow || !self.sidebar_open {
            self.peek = true;
        }
        self.begin_rename(&id, tr("新建文件夹"), window, cx);
    }

    pub(crate) fn begin_rename(
        &mut self,
        id: &str,
        current_name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let m = self.metrics();
        if m.narrow || !self.sidebar_open {
            self.peek = true;
        }
        self.editing = Some(id.to_string());
        self.inline_input.update(cx, |input, cx| {
            input.set_value(current_name.to_string(), window, cx);
            input.focus_and_select_all(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.panel = None;
        self.motion.drag_drawer = false;
        if self.metrics().narrow {
            self.peek = !self.peek;
        } else {
            self.sidebar_open = !self.sidebar_open;
            self.peek = false;
        }
        cx.notify();
    }

    pub(crate) fn toggle_toolbar_mode(&mut self, cx: &mut Context<Self>) {
        self.panel = None;
        let next = match self.workspace.toolbar_mode {
            ToolbarMode::Top => ToolbarMode::Sidebar,
            ToolbarMode::Sidebar => ToolbarMode::Top,
        };
        self.workspace.toolbar_mode = next;
        if next == ToolbarMode::Sidebar && !self.metrics().narrow && !self.sidebar_open {
            self.sidebar_open = true;
        }
        cx.notify();
    }

    pub(crate) fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.workspace.theme = match self.workspace.theme {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        };
        self.sync_web_colors();
        self.sync_input_themes(cx);
        cx.notify();
    }

    pub(crate) fn select_tab(&mut self, id: &str, split: bool, cx: &mut Context<Self>) {
        self.workspace.activate(id, split);
        self.panel = None;
        self.peek = false;
        cx.notify();
    }

    pub(crate) fn activate_pane(&mut self, id: &str, cx: &mut Context<Self>) {
        self.notes.split_focus = false;
        self.workspace.activate(id, false);
        cx.notify();
    }

    pub(crate) fn navigate_tab(&mut self, tab_id: &str, url: &str, cx: &mut Context<Self>) {
        if let Some(p) = self.live.get(tab_id) {
            let _ = p.host.navigate(url);
        }
        self.workspace.visit(tab_id, url.to_string());
        cx.notify();
    }

    pub(crate) fn go(
        &mut self,
        url: &str,
        mode: CommandMode,
        folder: Option<&str>,
        name: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let active = self.workspace.active_tab().map(|t| t.id.clone());
        if let (CommandMode::Address, Some(active_id)) = (mode, &active) {
            self.navigate_tab(&active_id, url, cx);
        } else {
            let id = self.workspace.open_tab(
                url.to_owned(),
                folder.unwrap_or("today"),
                mode == CommandMode::Split,
                name.map(ToString::to_string),
            );
            if mode == CommandMode::Replace
                && let Some(old) = active
            {
                self.replace_split(&old, &id);
            }
            self.shell_gets.insert(id, url.to_owned());
        }
        self.panel = None;
        self.peek = false;
        cx.notify();
    }

    fn reopen_group(&mut self, id: &str, cx: &mut Context<Self>) {
        self.shell_gets.extend(self.workspace.open_group(id));
        self.panel = None;
        self.peek = false;
        cx.notify();
    }
    pub(crate) fn open_bookmark(
        &mut self,
        url: &str,
        title: Option<&str>,
        target: BookmarkOpenTarget,
        cx: &mut Context<Self>,
    ) {
        match target {
            BookmarkOpenTarget::Current => {
                if let Some(aid) = self.workspace.active_tab().map(|t| t.id.clone()) {
                    self.navigate_tab(&aid, url, cx);
                    self.panel = None;
                    self.peek = false;
                    cx.notify();
                } else {
                    self.go(url, CommandMode::New, Some("today"), title, cx);
                }
            }
            BookmarkOpenTarget::Split => {
                self.go(url, CommandMode::Split, Some("today"), title, cx);
            }
            BookmarkOpenTarget::Pinned => {
                self.go(url, CommandMode::New, Some("pinned"), title, cx);
            }
            BookmarkOpenTarget::New => {
                self.go(url, CommandMode::New, Some("today"), title, cx);
            }
        }
    }

    pub(crate) fn walk_history(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(aid) = self.workspace.active_tab().map(|t| t.id.clone()) {
            if let Some(p) = self.live.get(&aid) {
                let _ = if delta < 0 {
                    p.host.go_back()
                } else {
                    p.host.go_forward()
                };
            }
        }
        self.panel = None;
        cx.notify();
    }

    pub(crate) fn refresh_active(&mut self, cx: &mut Context<Self>) {
        if self.workspace.active_tab().is_some() {
            if let Some(host) = self.active_host() {
                let _ = host.reload();
            }
            self.motion.refresh();
            cx.notify();
        }
    }

    fn replace_split(&mut self, old: &str, id: &str) {
        if self
            .workspace
            .layout_mut()
            .join(old, id, split::Edge::Center)
        {
            self.workspace.activate(id, false);
        }
    }
    fn jump_pane(&mut self, dir: Option<split::Edge>, cx: &mut Context<Self>) {
        if self.panel.is_some() || self.editing.is_some() || self.activity.fullscreen.active() {
            return;
        }
        let l = self.workspace.layout();
        if let Some(id) = l
            .current_group()
            .and_then(|g| g.tree.neighbor(&l.active, dir))
        {
            self.activate_pane(&id, cx);
            if let Some(page) = self.live.get(&id) {
                let _ = page.host.focus();
            }
        }
    }
    pub(crate) fn toggle_split_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.notes.split() {
            self.show_notice(tr("请先收起笔记"), None, cx);
            return;
        }
        if self.workspace.layout().current_group().is_some() {
            if let Some(host) = self.active_host() {
                let _ = host.focus_parent();
            }
            self.open_menu(MenuKind::Split, window.mouse_position(), None, cx);
        } else if self.workspace.active_tab().is_some() {
            self.open_command(CommandMode::Split, None, window, cx);
        }
    }

    pub(crate) fn close_tab(&mut self, id: &str, archive: bool, cx: &mut Context<Self>) {
        self.request_close(vec![id.to_string()], archive, false, cx);
    }

    pub(crate) fn restore_tab(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        if self.workspace.is_private() {
            return;
        }
        self.workspace.restore_tab(id);
        self.panel = None;
        self.peek = false;
        cx.notify();
    }

    pub(crate) fn clear_today(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let ids = self.workspace.awake_today();
        if ids.is_empty() {
            return;
        }
        self.request_close(ids, true, true, cx);
    }

    pub(crate) fn move_tab_item(
        &mut self,
        id: &str,
        to: Placement,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.workspace.move_group(id, to);
        self.panel = None;
        cx.notify();
    }

    pub(crate) fn toggle_pin(&mut self, id: &str, cx: &mut Context<Self>) {
        let pinned = self.workspace.locate(id).as_deref() != Some("today");
        let to = if pinned {
            Placement {
                list: "today".to_string(),
                index: Some(0),
                space_id: None,
            }
        } else {
            Placement {
                list: "pinned".to_string(),
                index: None,
                space_id: None,
            }
        };
        self.workspace.move_group(id, to);
        self.panel = None;
        cx.notify();
    }

    pub(crate) fn switch_space(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.drag.pointer.is_some() || cx.has_active_drag() {
            return;
        }
        if self.workspace.spaces.iter().any(|s| s.id == id) {
            self.workspace.current = id.to_string();
        }
        self.panel = None;
        self.editing = None;
        cx.notify();
    }

    pub(crate) fn cycle_space(&mut self, dir: isize, cx: &mut Context<Self>) {
        let len = self.workspace.spaces.len();
        if len < 2 {
            return;
        }
        let cur = self
            .workspace
            .spaces
            .iter()
            .position(|s| s.id == self.workspace.current)
            .unwrap_or(0);
        let next = ((cur as isize + dir).rem_euclid(len as isize)) as usize;
        let next_id = self.workspace.spaces[next].id.clone();
        self.switch_space(&next_id, cx);
    }

    pub(crate) fn copy_text(&mut self, value: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(value.to_string()));
        let reset = cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1200))
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            });
        });
        self.copied = Some((value.to_string(), reset));
        cx.notify();
    }

    // Action handlers
    fn on_dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        if cx.stop_active_drag(window) {
            self.drag.clear();
            cx.notify();
            return;
        }
        if self.panel.is_some() {
            self.close_panel(cx);
            window.focus(&self.focus_handle, cx);
        } else if self.editing.is_some() {
            self.editing = None;
            window.focus(&self.focus_handle, cx);
            cx.notify();
        } else if self.activity.fullscreen.active() {
            self.exit_fullscreen(window, cx);
        } else if self.peek {
            self.peek = false;
            cx.notify();
        } else if let Some(g) = self.workspace.layout_mut().current_mut()
            && g.solo
        {
            g.solo = false;
            cx.notify();
        }
    }

    fn on_toggle_sidebar(&mut self, _: &ToggleSidebar, _w: &mut Window, cx: &mut Context<Self>) {
        self.toggle_sidebar(cx);
    }

    fn on_toggle_toolbar(
        &mut self,
        _: &ToggleToolbarMode,
        _w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_toolbar_mode(cx);
    }

    fn on_restore_tab(&mut self, _: &RestoreClosedTab, _w: &mut Window, cx: &mut Context<Self>) {
        self.restore_tab(None, cx);
    }

    fn on_open_command_new(
        &mut self,
        _: &OpenCommandNew,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_command(CommandMode::New, None, window, cx);
    }

    fn on_open_command_address(
        &mut self,
        _: &OpenCommandAddress,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_command(CommandMode::Address, None, window, cx);
    }

    fn on_find_page(&mut self, _: &FindPage, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.is_some() {
            return;
        }
        if self.notes.focused(window, cx) {
            return self.find_note(window, cx);
        }
        self.panel = Some(Panel::Find);
        self.find_input
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    fn on_bookmark_current(
        &mut self,
        _: &BookmarkCurrent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.panel.is_none() && self.editing.is_none() {
            self.bookmark_current_tab(window, cx);
        }
    }

    fn on_toggle_pin_active(
        &mut self,
        _: &TogglePinActive,
        _w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.panel.is_none() && self.editing.is_none() {
            if let Some(id) = self.workspace.active_tab().map(|t| t.id.clone()) {
                self.toggle_pin(&id, cx);
            }
        }
    }

    fn on_close_active(&mut self, _: &CloseActiveTab, w: &mut Window, cx: &mut Context<Self>) {
        if self.panel.is_none() && self.notes.focused(w, cx) {
            return self.close_note(w, cx);
        }
        if self.panel.is_none() && self.editing.is_none() {
            if let Some(id) = self.workspace.active_tab().map(|t| t.id.clone()) {
                self.close_tab(&id, false, cx);
            }
        }
    }

    fn on_copy_current(
        &mut self,
        _: &CopyCurrentUrl,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.panel.is_none() && self.editing.is_none() {
            if let Some(url) = self.workspace.active_tab().map(|t| t.url().to_string()) {
                self.copy_text(&url, cx);
            }
        }
    }

    fn on_toggle_split(&mut self, _: &ToggleSplit, window: &mut Window, cx: &mut Context<Self>) {
        if self.panel.is_none() && self.editing.is_none() {
            self.toggle_split_view(window, cx);
        }
    }

    fn on_open_archive(&mut self, _: &OpenArchive, window: &mut Window, cx: &mut Context<Self>) {
        if self.panel.is_none() && self.editing.is_none() {
            self.open_archive(window, cx);
        }
    }

    fn on_rename_active(&mut self, _: &RenameActive, window: &mut Window, cx: &mut Context<Self>) {
        if self.workspace.layout().current_group().is_some() {
            return;
        }
        if self.panel.is_none() && self.editing.is_none() {
            if let Some(tab) = self.workspace.active_tab().cloned() {
                let title = tab.title();
                self.workspace.activate(&tab.id, false);
                self.begin_rename(&tab.id, &title, window, cx);
            }
        }
    }

    fn on_reload_active(&mut self, _: &ReloadActive, _w: &mut Window, cx: &mut Context<Self>) {
        if self.panel.is_none() && self.editing.is_none() {
            self.refresh_active(cx);
        }
    }

    fn on_toggle_theme(&mut self, _: &ToggleTheme, _w: &mut Window, cx: &mut Context<Self>) {
        self.toggle_theme(cx);
    }

    fn on_open_app_menu(&mut self, _: &OpenAppMenu, _w: &mut Window, cx: &mut Context<Self>) {
        if self.panel.is_none() && self.editing.is_none() {
            self.open_menu(MenuKind::App, Point::new(px(10.0), px(44.0)), None, cx);
        }
    }

    fn on_history_back(&mut self, _: &HistoryBack, _w: &mut Window, cx: &mut Context<Self>) {
        if self.panel.is_none() && self.editing.is_none() {
            self.walk_history(-1, cx);
        }
    }

    fn on_history_forward(&mut self, _: &HistoryForward, _w: &mut Window, cx: &mut Context<Self>) {
        if self.panel.is_none() && self.editing.is_none() {
            self.walk_history(1, cx);
        }
    }

    fn on_prev_space(&mut self, _: &PrevSpace, _w: &mut Window, cx: &mut Context<Self>) {
        if self.panel.is_none() && self.editing.is_none() {
            self.cycle_space(-1, cx);
        }
    }

    fn on_next_space(&mut self, _: &NextSpace, _w: &mut Window, cx: &mut Context<Self>) {
        if self.panel.is_none() && self.editing.is_none() {
            self.cycle_space(1, cx);
        }
    }

    fn switch_space_index(&mut self, idx: usize, cx: &mut Context<Self>) {
        if self.panel.is_none() && self.editing.is_none() {
            if let Some(sid) = self.workspace.spaces.get(idx).map(|s| s.id.clone()) {
                self.switch_space(&sid, cx);
            }
        }
    }

    fn switch_tab_index(&mut self, idx: usize, cx: &mut Context<Self>) {
        if self.panel.is_none() && self.editing.is_none() {
            let ids = self.workspace.tab_stops();
            if let Some(tid) = ids.get(idx) {
                self.select_tab(tid, false, cx);
            }
        }
    }

    fn cycle_tab(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.panel.is_none() && self.editing.is_none() {
            let ids = self.workspace.tab_stops();
            if ids.is_empty() {
                return;
            }
            let cur = ids
                .iter()
                .position(|id| id == &self.workspace.layout().active)
                .unwrap_or(0);
            let next = ((cur as isize + delta).rem_euclid(ids.len() as isize)) as usize;
            self.select_tab(&ids[next], false, cx);
        }
    }

    fn on_mouse_move(&mut self, ev: &MouseMoveEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let m = self.metrics();
        match self.resizing {
            Some(ResizeDrag::Notes) => {
                self.notes.width = Some(m.width - f32::from(ev.position.x) - m.edge);
                cx.notify();
            }
            Some(ResizeDrag::Sidebar) => {
                let next_w = m.clamp_sidebar_width(f32::from(ev.position.x) + 2.0);
                self.saved_sidebar_width = Some(next_w);
                cx.notify();
                return;
            }
            Some(ResizeDrag::Split(handle, cross)) => {
                self.resize_split(handle, cross, ev.position);
                cx.notify();
                return;
            }
            None => {}
        }
    }

    fn resize_split(&mut self, handle: split::Handle, cross: bool, pos: Point<Pixels>) {
        let m = self.metrics();
        let x = f32::from(pos.x) - m.rail;
        let y = f32::from(pos.y)
            - if self.workspace.toolbar_mode == ToolbarMode::Sidebar {
                m.page_top()
            } else {
                m.bar
            };
        if let Some(g) = self.workspace.layout_mut().current_mut() {
            g.tree.set_ratio(handle.key, handle.fraction(x, y));
            if cross {
                let other = crate::split::Handle {
                    vertical: !handle.vertical,
                    bar: crate::split::Rect::size(m.edge, m.edge),
                    ..handle
                };
                let t = other.fraction(x, y);
                g.tree.set_ratio(2, t);
                g.tree.set_ratio(3, t);
            }
        }
    }

    fn on_mouse_up(&mut self, ev: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if cx.has_active_drag()
            && !Bounds::new(gpui::point(px(0.), px(0.)), window.viewport_size())
                .contains(&ev.position)
            && let Some(item) = self.drag.item.clone()
        {
            self.drag.clear();
            self.drop_outside(item, ev.position, window, cx);
            cx.notify();
        }
        if self.drag.pointer.is_some() && !cx.has_active_drag() {
            self.drag.clear();
            cx.notify();
        }
        if let Some(resize) = self.resizing.take() {
            if let ResizeDrag::Split(handle, cross) = resize {
                self.resize_split(handle, cross, ev.position);
            }
            cx.notify();
        }
    }
}

impl Focusable for MugiApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for MugiApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.last_viewport = window.viewport_size();
        self.check_popup();
        if !self.workspace.is_private() {
            self.extensions.update_keys();
        }
        self.check_password_scope();
        if !self.workspace.preferences.gumi && !self.gumi_preview() {
            self.gumi.borrow_mut().clear(window);
        }
        let curtain = self.curtain(window, cx);
        if self.in_setup() {
            self.set_frosted_frame(false, window);
            self.drag.layout.borrow_mut().blocked = true;
            self.drag.clear();
            return self
                .welcome(window, cx)
                .children(curtain)
                .into_any_element();
        }
        let switched = self.displayed_space != self.workspace.current;
        if switched {
            self.clear_password_clipboard();
            self.copied = None;
            self.drag.clear();
            cx.stop_active_drag(window);
            for input in [
                &self.command_input,
                &self.inline_input,
                &self.bm_title_input,
                &self.bm_url_input,
                &self.archive_search_input,
                &self.space_name_input,
            ] {
                input.update(cx, |field, cx| field.clear(window, cx));
            }
            let next = self
                .inactive_views
                .remove(&self.workspace.current)
                .unwrap_or_default();
            let previous = next.activate(
                &mut self.sidebar_scroll,
                &mut self.archive_scroll,
                &mut self.notice,
            );
            let old = std::mem::replace(&mut self.displayed_space, self.workspace.current.clone());
            self.inactive_views.insert(old, previous);
            self.inactive_views
                .retain(|id, _| self.workspace.data.contains_key(id));
            self.panel = None;
            self.peek = false;
            self.editing = None;
            self.command_scroll = ScrollHandle::new();
            self.command_index = 0;
            self.bm_error = None;
            self.bm_folder_picker_open = false;
            window.focus(&self.focus_handle, cx);
        }
        {
            let mut layout = self.drag.layout.borrow_mut();
            layout.space = self.workspace.current.clone();
            layout.scale = window.scale_factor();
            layout.rows.clear();
            layout.note_drop = self.notes_enabled() && self.workspace.preferences.notes.drop_files;
            layout.blocked =
                self.panel.is_some() || self.editing.is_some() || self.activity.fullscreen.active();
            layout.favorites_full = self.workspace.favorites.len() >= 8;
            layout.compact = self.metrics().narrow && !self.peek;
        }
        self.reconcile_notes(cx);
        self.sync_fullscreen(window, cx);
        self.prepare_pages();
        self.last_viewport = window.viewport_size();
        let theme = Theme::for_mode(self.workspace.theme);
        let sidebar_toolbar = self.workspace.toolbar_mode == ToolbarMode::Sidebar;
        let mut m = LayoutMetrics::compute(
            f32::from(self.last_viewport.width),
            f32::from(self.last_viewport.height),
            sidebar_toolbar,
            self.sidebar_open,
            self.saved_sidebar_width,
        );

        let full = self.activity.fullscreen.active();
        let frosted =
            !full && self.workspace.preferences.frosted_frame && *storage::FRAME_COMPOSITION;
        self.set_frosted_frame(frosted, window);
        self.update_motion(&mut m, switched, window, cx);
        let drawer = !full && self.peek;

        let top_bar = if !full && !sidebar_toolbar {
            Some(self.render_toolbar(&theme, &m, window, cx))
        } else {
            None
        };
        let pages_area = self.render_pages_area(&theme, &m, window, cx);
        let corner_captions = if !full && sidebar_toolbar {
            Some(self.render_toolbar(&theme, &m, window, cx))
        } else {
            None
        };
        let sidebar_el = self.render_sidebar(&theme, &m, window, cx);
        let note_view = if full {
            None
        } else {
            self.note_view(&theme, &m, cx)
        };
        let overlays = self.render_overlays(&theme, &m, window, cx);

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(if frosted {
                theme
                    .frame
                    .opacity(if theme.is_dark() { 0.66 } else { 0.72 })
            } else {
                theme.frame
            })
            .text_color(theme.ink)
            .font_family(FONT_UI)
            .text_size(px(14.0))
            .id("mugi-window")
            .on_drag_move(
                cx.listener(|this, e: &gpui::DragMoveEvent<drag::Item>, _, cx| {
                    let item = e.drag(cx).clone();
                    this.track_drag(e.event.position, Some(&item), cx);
                }),
            )
            .on_drop(cx.listener(Self::drop_internal))
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &OpenSettings, w, cx| this.settings(w, cx)))
            .on_action(cx.listener(|a, _: &NewWindow, _, cx| a.new_window(false, cx)))
            .on_action(cx.listener(|a, _: &NewPrivateWindow, _, cx| a.new_window(true, cx)))
            .on_action(cx.listener(|a, _: &TranslationPopup, w, cx| a.open_extension(0, "", w, cx)))
            .on_action(cx.listener(|a, _: &AdBlockPopup, w, cx| a.open_extension(1, "", w, cx)))
            .on_action(cx.listener(|a, _: &UserscriptPopup, w, cx| a.open_extension(2, "", w, cx)))
            .on_action(cx.listener(|a, _: &TranslatePage, w, cx| {
                a.open_extension(0, "toggleTranslatePage", w, cx)
            }))
            .on_action(cx.listener(|a, _: &TranslateWholePage, w, cx| {
                a.open_extension(0, "toggleTranslateTheWholePage", w, cx)
            }))
            .on_action(cx.listener(|a, _: &TranslateInput, w, cx| {
                a.open_extension(0, "translateInputBox", w, cx)
            }))
            .on_action(cx.listener(Self::on_dismiss))
            .on_action(cx.listener(Self::on_toggle_sidebar))
            .on_action(cx.listener(Self::on_toggle_toolbar))
            .on_action(cx.listener(Self::on_restore_tab))
            .on_action(cx.listener(Self::on_open_command_new))
            .on_action(cx.listener(Self::on_open_command_address))
            .on_action(cx.listener(Self::on_bookmark_current))
            .on_action(cx.listener(Self::on_toggle_pin_active))
            .on_action(cx.listener(Self::on_close_active))
            .on_action(cx.listener(Self::on_copy_current))
            .on_action(cx.listener(Self::on_toggle_split))
            .on_action(cx.listener(|a, _: &NewNote, w, cx| a.new_note(w, cx)))
            .on_action(cx.listener(Self::on_open_archive))
            .on_action(cx.listener(|a, _: &OpenHistory, w, cx| a.open_history(w, cx)))
            .on_action(cx.listener(|a, _: &ClearData, w, cx| a.open_clear_data(w, cx)))
            .on_action(cx.listener(|a, _: &OpenFile, w, cx| a.open_file(w, cx)))
            .on_action(cx.listener(|a, _: &SavePage, w, cx| {
                if a.notes.focused(w, cx) {
                    a.notes.flush(cx);
                    cx.notify();
                    return;
                }
                a.page_command(commands::PageCommand::Save, cx)
            }))
            .on_action(cx.listener(|a, _: &PrintPage, _, cx| {
                a.page_command(commands::PageCommand::Print, cx)
            }))
            .on_action(cx.listener(|a, _: &HardReload, _, cx| {
                a.page_command(commands::PageCommand::HardReload, cx)
            }))
            .on_action(cx.listener(|a, _: &DeveloperTools, _, cx| {
                a.page_command(commands::PageCommand::DevTools, cx)
            }))
            .on_mouse_down(
                MouseButton::Navigate(gpui::NavigationDirection::Back),
                cx.listener(|a, _, _, cx| a.walk_history(-1, cx)),
            )
            .on_mouse_down(
                MouseButton::Navigate(gpui::NavigationDirection::Forward),
                cx.listener(|a, _, _, cx| a.walk_history(1, cx)),
            )
            .on_action(cx.listener(|this, _: &OpenDownloads, window, cx| {
                this.open_activity(false, window, cx)
            }))
            .on_action(cx.listener(Self::on_find_page))
            .on_action(cx.listener(|this, _: &BrowserFullscreen, window, cx| this.f11(window, cx)))
            .on_action(cx.listener(Self::on_rename_active))
            .on_action(cx.listener(Self::on_reload_active))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.adjust_zoom(1, cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.adjust_zoom(-1, cx)))
            .on_action(cx.listener(|this, _: &ZoomReset, _, cx| this.adjust_zoom(0, cx)))
            .on_action(cx.listener(Self::on_toggle_theme))
            .on_action(cx.listener(Self::on_open_app_menu))
            .on_action(cx.listener(Self::on_history_back))
            .on_action(cx.listener(Self::on_history_forward))
            .on_action(cx.listener(Self::on_prev_space))
            .on_action(cx.listener(Self::on_next_space))
            .on_action(cx.listener(|this, _: &NextPane, _, cx| this.jump_pane(None, cx)))
            .on_action(
                cx.listener(|this, _: &PaneLeft, _, cx| {
                    this.jump_pane(Some(split::Edge::Left), cx)
                }),
            )
            .on_action(cx.listener(|this, _: &PaneRight, _, cx| {
                this.jump_pane(Some(split::Edge::Right), cx)
            }))
            .on_action(
                cx.listener(|this, _: &PaneUp, _, cx| this.jump_pane(Some(split::Edge::Top), cx)),
            )
            .on_action(cx.listener(|this, _: &PaneDown, _, cx| {
                this.jump_pane(Some(split::Edge::Bottom), cx)
            }))
            .on_action(cx.listener(|this, _: &NextTab, _w, cx| this.cycle_tab(1, cx)))
            .on_action(cx.listener(|this, _: &PrevTab, _w, cx| this.cycle_tab(-1, cx)))
            .on_action(cx.listener(|this, _: &Space1, _w, cx| this.switch_space_index(0, cx)))
            .on_action(cx.listener(|this, _: &Space2, _w, cx| this.switch_space_index(1, cx)))
            .on_action(cx.listener(|this, _: &Space3, _w, cx| this.switch_space_index(2, cx)))
            .on_action(cx.listener(|this, _: &Space4, _w, cx| this.switch_space_index(3, cx)))
            .on_action(cx.listener(|this, _: &Space5, _w, cx| this.switch_space_index(4, cx)))
            .on_action(cx.listener(|this, _: &Space6, _w, cx| this.switch_space_index(5, cx)))
            .on_action(cx.listener(|this, _: &Space7, _w, cx| this.switch_space_index(6, cx)))
            .on_action(cx.listener(|this, _: &Space8, _w, cx| this.switch_space_index(7, cx)))
            .on_action(cx.listener(|this, _: &Space9, _w, cx| this.switch_space_index(8, cx)))
            .on_action(cx.listener(|this, _: &Tab1, _w, cx| this.switch_tab_index(0, cx)))
            .on_action(cx.listener(|this, _: &Tab2, _w, cx| this.switch_tab_index(1, cx)))
            .on_action(cx.listener(|this, _: &Tab3, _w, cx| this.switch_tab_index(2, cx)))
            .on_action(cx.listener(|this, _: &Tab4, _w, cx| this.switch_tab_index(3, cx)))
            .on_action(cx.listener(|this, _: &Tab5, _w, cx| this.switch_tab_index(4, cx)))
            .on_action(cx.listener(|this, _: &Tab6, _w, cx| this.switch_tab_index(5, cx)))
            .on_action(cx.listener(|this, _: &Tab7, _w, cx| this.switch_tab_index(6, cx)))
            .on_action(cx.listener(|this, _: &Tab8, _w, cx| this.switch_tab_index(7, cx)))
            .on_action(cx.listener(|this, _: &Tab9, _w, cx| this.switch_tab_index(8, cx)))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .when_some(top_bar, |d, el| d.child(el))
            .when(sidebar_toolbar && !full, |d| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w(px(m.rail))
                        .h(px(LayoutMetrics::SIDEBAR_TOOLBAR_TOP))
                        .window_control_area(gpui::WindowControlArea::Drag),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left(px(m.rail))
                        .right_0()
                        .h(px(m.page_top()))
                        .window_control_area(gpui::WindowControlArea::Drag),
                )
            })
            .child(pages_area)
            .children(note_view)
            .when_some(corner_captions, |d, el| d.child(el))
            .when(drawer, |d| {
                d.child(
                    div()
                        .id("drawer-underlay")
                        .absolute()
                        .top(px(m.bar))
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .occlude()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _w, cx| {
                                this.peek = false;
                                cx.notify();
                            }),
                        ),
                )
            })
            .when(!full, |d| d.child(sidebar_el))
            .children(self.landing_line())
            .children(overlays)
            .when(self.writer_missing(cx) || self.save_failed, |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .child(tr("无法保存空间，请检查磁盘空间和目录权限")),
                )
            })
            .children(curtain)
            .into_any_element()
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter("mugi=info")
        .with_target(false)
        .init();
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(windows::core::w!("Mugi.Browser"));
        std::env::set_var(
            "GPUI_DISABLE_DIRECT_COMPOSITION",
            if *storage::FRAME_COMPOSITION {
                "false"
            } else {
                "true"
            },
        );
    }

    let launches = match system_browser::launches() {
        Ok(Some(rx)) => rx,
        Ok(None) => return,
        Err(e) => {
            tracing::error!(%e);
            return;
        }
    };
    gpui_platform::application()
        .with_assets(assets::MugiAssets)
        .run(move |app: &mut App| {
            TextInput::bind(app);
            // Windows reports Shift+number as the symbol for the current layout
            // when the shell, rather than a WebView, has keyboard focus.
            let popup_key = |keys: &str, action: Box<dyn gpui::Action>| {
                KeyBinding::load(keys, action, None, false, None, app).unwrap()
            };
            app.bind_keys([
                popup_key("ctrl-shift-1", Box::new(TranslationPopup)),
                popup_key("ctrl-shift-2", Box::new(AdBlockPopup)),
                popup_key("ctrl-shift-3", Box::new(UserscriptPopup)),
                KeyBinding::new("alt-a", TranslatePage, None),
                KeyBinding::new("alt-w", TranslateWholePage, None),
                KeyBinding::new("alt-i", TranslateInput, None),
                KeyBinding::new("ctrl-n", NewWindow, None),
                KeyBinding::new("ctrl-shift-n", NewPrivateWindow, None),
                KeyBinding::new("ctrl-,", OpenSettings, None),
                KeyBinding::new("escape", Dismiss, None),
                KeyBinding::new("ctrl-shift-s", ToggleSidebar, None),
                KeyBinding::new("ctrl-o", OpenFile, None),
                KeyBinding::new("ctrl-s", SavePage, None),
                KeyBinding::new("ctrl-p", PrintPage, None),
                KeyBinding::new("ctrl-shift-r", HardReload, None),
                KeyBinding::new("ctrl-f5", HardReload, None),
                KeyBinding::new("f12", DeveloperTools, None),
                KeyBinding::new("ctrl-shift-b", ToggleToolbarMode, None),
                KeyBinding::new("ctrl-shift-t", RestoreClosedTab, None),
                KeyBinding::new("ctrl-t", OpenCommandNew, None),
                KeyBinding::new("ctrl-k", OpenCommandNew, None),
                KeyBinding::new("ctrl-l", OpenCommandAddress, None),
                KeyBinding::new("alt-d", OpenCommandAddress, None),
                KeyBinding::new("ctrl-shift-d", BookmarkCurrent, None),
                KeyBinding::new("ctrl-d", TogglePinActive, None),
                KeyBinding::new("ctrl-w", CloseActiveTab, None),
                KeyBinding::new("ctrl-shift-c", CopyCurrentUrl, None),
                KeyBinding::new("ctrl-shift-=", ToggleSplit, None),
                KeyBinding::new("ctrl-shift-+", ToggleSplit, None),
                KeyBinding::new("ctrl-j", OpenDownloads, None),
                KeyBinding::new("ctrl-f", FindPage, None),
                KeyBinding::new("f11", BrowserFullscreen, None),
                KeyBinding::new("ctrl-h", OpenHistory, None),
                KeyBinding::new("ctrl-shift-h", OpenArchive, None),
                KeyBinding::new("ctrl-shift-m", NewNote, None),
                KeyBinding::new("ctrl-shift-delete", ClearData, None),
                KeyBinding::new("f2", RenameActive, None),
                KeyBinding::new("ctrl-r", ReloadActive, None),
                KeyBinding::new("ctrl-=", ZoomIn, None),
                KeyBinding::new("ctrl--", ZoomOut, None),
                KeyBinding::new("ctrl-0", ZoomReset, None),
                KeyBinding::new("f5", ReloadActive, None),
                KeyBinding::new("ctrl-shift-l", ToggleTheme, None),
                KeyBinding::new("alt-f", OpenAppMenu, None),
                KeyBinding::new("alt-left", HistoryBack, None),
                KeyBinding::new("alt-right", HistoryForward, None),
                KeyBinding::new("ctrl-alt-left", PrevSpace, None),
                KeyBinding::new("ctrl-alt-right", NextSpace, None),
                KeyBinding::new("alt-f6", NextPane, None),
                KeyBinding::new("ctrl-shift-alt-left", PaneLeft, None),
                KeyBinding::new("ctrl-shift-alt-right", PaneRight, None),
                KeyBinding::new("ctrl-shift-alt-up", PaneUp, None),
                KeyBinding::new("ctrl-shift-alt-down", PaneDown, None),
                KeyBinding::new("ctrl-tab", NextTab, None),
                KeyBinding::new("ctrl-shift-tab", PrevTab, None),
                KeyBinding::new("alt-1", Space1, None),
                KeyBinding::new("alt-2", Space2, None),
                KeyBinding::new("alt-3", Space3, None),
                KeyBinding::new("alt-4", Space4, None),
                KeyBinding::new("alt-5", Space5, None),
                KeyBinding::new("alt-6", Space6, None),
                KeyBinding::new("alt-7", Space7, None),
                KeyBinding::new("alt-8", Space8, None),
                KeyBinding::new("alt-9", Space9, None),
                KeyBinding::new("ctrl-1", Tab1, None),
                KeyBinding::new("ctrl-2", Tab2, None),
                KeyBinding::new("ctrl-3", Tab3, None),
                KeyBinding::new("ctrl-4", Tab4, None),
                KeyBinding::new("ctrl-5", Tab5, None),
                KeyBinding::new("ctrl-6", Tab6, None),
                KeyBinding::new("ctrl-7", Tab7, None),
                KeyBinding::new("ctrl-8", Tab8, None),
                KeyBinding::new("ctrl-9", Tab9, None),
            ]);

            windows_ui::start(app, launches);
        });
}
