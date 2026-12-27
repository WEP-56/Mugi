#![recursion_limit = "512"]
#![allow(dead_code,unused_imports)]
pub(crate) const APP_ID: &str = "com.s1dashu.quietmd";
mod app;
mod shared_store;
mod agent_connect;
mod agent_context;
mod agent_panel;
#[cfg(unix)]
mod big_alloc;
#[cfg(not(target_family = "wasm"))]
mod render;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
mod window_control;
mod bidi;
mod board;
mod quick_note;
pub mod assets;
mod mugi;
pub use mugi::*;
mod changelog;
mod releases;
mod guides;
mod clipboard;
mod hotpatch;
mod cloud;
#[cfg(feature = "devtools")]
mod devtools;
/// Without the `devtools` feature (release builds) nothing reads FDL_SCRIPT;
/// only the built-in release self-test (`selftest.rs`) runs unattended.
#[cfg(not(feature = "devtools"))]
mod devtools {
    pub static RENDER_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    pub fn scripted() -> bool { selftest_phase().is_some() }
    pub const SELFTEST_PHASE_ENV: &str = "QUIET_MD_SELF_TEST";
    pub fn selftest_phase() -> Option<u8> {
        static PHASE: std::sync::OnceLock<Option<u8>> = std::sync::OnceLock::new();
        *PHASE.get_or_init(|| std::env::var(SELFTEST_PHASE_ENV).ok().and_then(|p| p.parse().ok()).filter(|p| (1..=2).contains(p)))
    }
    pub fn mark(_: &str) {}
    pub fn set_driver(_: fn(&mut gpui::Window, &mut gpui::App)) {}
    pub fn start(_: &mut gpui::Window, _: &mut gpui::App) {}
    pub fn parked(options: gpui::WindowOptions, _: &gpui::App) -> gpui::WindowOptions { options }
    pub fn take_pick() -> Option<Vec<std::path::PathBuf>> { None }
    pub fn file_drag() -> bool { false }
    pub fn rows_begin(_: &gpui::Window) {}
    pub fn row_probe(_: impl Into<gpui::SharedString>) -> Option<gpui::AnyElement> { None }
    pub fn anchor_probe(_: impl Into<gpui::SharedString>) -> Option<gpui::AnyElement> { None }
    pub fn frame_begin() {}
    pub fn span(_: &'static str) -> Option<()> { None }
    pub fn parks() -> bool { false }
    pub fn hide_cursor(cx: &mut gpui::App) { cx.hide_cursor_until_mouse_moves(); }
    pub fn before_windows() {}
}
mod design;
mod disk_watch;
mod disk_poll;
mod docinfo;
mod copy_path;
mod docmenu;
mod editor;
mod rich_text;
mod emoji_style;
mod highlight;
mod history;
#[cfg(not(target_family = "wasm"))]
mod history_folder;
#[cfg(not(any(target_family = "wasm", target_os = "ios", target_os = "android")))]
mod mirror_settings;
mod folder_page;
mod folder_table;
mod masonry;
mod html;
mod input;
mod logging;
mod crash;
mod modes;
mod spelling;
mod typewriter;
mod zoom;
mod import_sources;
mod nav_history;
#[cfg(target_os = "macos")]
mod native_header;
#[cfg(not(target_os = "macos"))]
#[path = "native_header_fallback.rs"]
mod native_header;
mod mermaid;
#[cfg(test)]
mod installer_tests;
mod on_top;
mod focus;
mod regions;
mod reminders;
mod tree_keys;
mod page_keys;
mod printing;
mod reduce_motion;
mod search;
mod comments_page;
mod assets_page;
mod phone;
mod platform;
mod curl;
mod phone_nav;
mod siyuan;
#[cfg(not(target_family = "wasm"))]
mod selftest;
#[cfg(target_family = "wasm")]
mod selftest {
    pub fn start(_: &mut gpui::Window, _: &mut gpui::App) {}
}
mod sidebar;
mod sidebar_batch;
mod sidebar_slide;
mod local_files;
mod show_aside;
mod loading;
mod local_folders;
mod folder_zip;
mod lock_ui;
mod external_link;
#[cfg(any(windows, target_os = "linux", test))]
mod single_instance;
mod tray;
#[cfg(windows)]
mod toast;
mod autostart;
mod sidebar_drag;
mod sidebar_tree;
mod sidebar_drop;
mod folder_card;
mod card_wall;
mod folders;
mod folder_tops;
mod file_history;
mod pin_drag;
mod profile;
mod profile_ui;
mod settings;
mod shell;
mod prefs;
mod table;
mod tabs;
mod restore;
mod templates;
mod l10n;
mod themes;
mod fonts;
mod font_classes;
mod font_downloads;
#[cfg(target_os = "ios")]
mod url_session;
#[cfg(target_os = "ios")]
mod ios_auth;
#[cfg(target_os = "ios")]
mod ios_apple;
#[cfg(target_os = "android")]
mod android;
#[cfg(not(target_family = "wasm"))]
mod gallery;
mod home_shortcuts;
mod shortcuts;
#[allow(dead_code, unused_imports)]
mod feishu_theme;
#[allow(dead_code, unused_imports)]
mod editor_theme;
#[allow(dead_code, unused_imports)]
mod editor_ui;
mod theme;
mod transfer;
mod export;
mod import_apps;
mod move_dialog;
mod trash;
mod tree;
mod entries;
mod tree_writes;
mod ui;
mod update;
mod page_order;
mod pictures;
mod urls;
mod usage;
#[cfg(target_family = "wasm")]
mod web;
#[cfg(target_family = "wasm")]
mod web_boot;
#[cfg(target_family = "wasm")]
mod web_parts;
#[cfg(target_family = "wasm")]
mod web_state;
#[cfg(target_family = "wasm")]
mod web_panel;

use fdl_core::{device, doc_kind, docxml, lang, markdown, model, palette, paste, store, time, whiteboard};

use gpui::*;

#[cfg(target_os = "macos")]
fn set_app_icon() {
    use objc::{class, msg_send, sel, sel_impl};
    use objc::runtime::Object;
    // scripts/hot.sh's instance: dx bundles no icon file (its Info.plist names one all the same), so it
    // takes the preview's, with the dev ribbon, from the binary; only a hot build carries it.
    #[cfg(feature = "hotpatch")]
    let png: &[u8] = include_bytes!("../assets/branding/app-icon-dev.png");
    #[cfg(not(feature = "hotpatch"))]
    let Some(png) = crate::assets::get("branding/app-icon-352.png") else { return };
    unsafe {
        // A bundle with its own icon keeps it (the preview's has a dev ribbon);
        // only a bare binary (`cargo run`) borrows the app icon.
        #[cfg(not(feature = "hotpatch"))]
        {
            let bundle: *mut Object = msg_send![class!(NSBundle), mainBundle];
            let key: *mut Object = msg_send![class!(NSString), stringWithUTF8String: c"CFBundleIconFile".as_ptr()];
            let own: *mut Object = msg_send![bundle, objectForInfoDictionaryKey: key];
            if !own.is_null() { return }
        }
        let data: *mut Object = msg_send![class!(NSData), dataWithBytes:png.as_ptr() length:png.len()];
        let image: *mut Object = msg_send![class!(NSImage), alloc];
        let image: *mut Object = msg_send![image, initWithData:data];
        if !image.is_null() {
            // AppKit draws the icon into a bitmap at the image's size in points
            // and keeps it: the 1024 px PNG reads as 1024 pt, 2048² px (32 MB)
            // on a Retina screen. The Dock shows at most 256 pt.
            let _: () = msg_send![image, setSize: core_graphics::geometry::CGSize::new(256., 256.)];
            let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
            let _: () = msg_send![app, setApplicationIconImage:image];
            let _: () = msg_send![image, release];
        }
    }
}

/// The main window's options: at `at`, else at the remembered spot on its own
/// display, clamped into the work area.
pub(crate) fn main_window_options(scripted: bool, at: Option<Bounds<Pixels>>, cx: &mut App) -> WindowOptions {
    // Scripted dev runs must not steal keyboard focus from whatever the
    // user is typing into.
    let (display_id, mut bounds) = match at { Some(at) => (None, at), None => quick_note::main_window_bounds(cx) };
    let maximized = at.is_none() && quick_note::main_window_maximized(cx);
    // A half-point origin (an odd leftover height) makes AppKit grow the
    // window by a point when it aligns the frame to pixels.
    bounds.origin = bounds.origin.map(|v| v.round());
    WindowOptions {
        window_bounds: Some(if maximized { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) }),
        // The frame is measured from that display's own top-left corner, so the
        // window has to be opened on it: anywhere else that number means
        // somewhere on another screen (#253).
        display_id,
        window_background: crate::theme::window_background(),
        app_id: Some(crate::APP_ID.into()),
        window_decorations: if cfg!(target_os = "linux") { Some(WindowDecorations::Client) } else { None },
        titlebar: Some(TitlebarOptions {
            title: Some("Quiet".into()),
            appears_transparent: cfg!(any(target_os = "macos", target_os = "windows")),
            traffic_light_position: Some(crate::focus::lights_at()),
        }),
        window_min_size: Some(size(px(crate::design::DOC_MIN_W), px(480.))),
        // AppKit does not drag from the transparent title bar: the app marks its
        // own drag areas (ui::TitleBarExt) and moves the window itself.
        app_owns_titlebar_drag: true,
        // GPUI caps a window at 30 frames a second in Low Power Mode by default, and scrolling
        // stutters (#655). Frames are drawn only when something changes, so this costs nothing
        // while idle; the cap for inactive windows and the one under thermal pressure stay.
        low_power_frame_interval: None,
        focus: !scripted,
        ..Default::default()
    }
}

/// The main window, at `at` or else the remembered spot.
pub(crate) fn open_main_window(scripted: bool, at: Option<Bounds<Pixels>>, cx: &mut App) {
    let mut options = main_window_options(scripted, at, cx);
    // Opened for a link that asks to stay behind (`quiet open`): no keyboard, not in front on Windows.
    if local_files::opening_behind() { options.focus = false }
    let options = devtools::parked(options, cx);
    let open = app::open_workspace(options, |window, cx| {
        devtools::start(window, cx);
        selftest::start(window, cx);
        cx.new(|cx| app::Workspace::new(window, cx))
    }, cx);
    cx.spawn(async move |_| { open.await.expect("open window"); }).detach();
}

/// Everything that needs the library, then the main window.
pub(crate) fn init_app(cx: &mut App) {
    // The editor and fields hide the pointer themselves while typing
    // (`pointer_hidden`); GPUI would also hide it for shortcuts.

    // GPUI Kit's globals and keys before ours (theirs live in their own key contexts)
    use fdl_core::perf;
    perf::timed("kit", || design::kit::init(cx));
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    editor::emoji::load_font(cx);
    perf::timed("fonts.math", || rich_text::math::load_fonts(cx));

    perf::timed("fonts.board", || board::fonts::load(cx));
    editor::image::init_pictures(cx);
    let keys = perf::span("keys");
    input::bind_keys(cx);
    editor::keymap::bind_keys(cx);
    editor::image::bind_keys(cx);

    // after the window's keys, which have no context (they match as deep as anything; the later
    // binding wins a tie): on a board ⌘[ ⌘] are its layers, not 后退 / 前进, ⌘↑ a flowchart node,
    // not 上层文件夹, ⌘+ ⌘− ⌘0 its zoom, and off the Mac Alt+arrows walk its nodes, not the history
    board::bind_keys(cx);
    board::bind_late_keys(cx);
    regions::bind_keys(cx);
    drop(keys);

    settings::apply_appearance(&crate::prefs::prefs().appearance);
    settings::sync_dark(cx);
    perf::timed("theme", || themes::load(&crate::prefs::prefs().theme_id(), false, || cx.text_system().all_font_names()));
    perf::timed("emoji_style", || emoji_style::init(cx));
    perf::timed("check_fonts", || settings::check_fonts(cx));


    shell::set_asker(|h, ask, cx| if let Some(h) = crate::app::Win::of(h, cx) { let _ = h.update(cx, |w, window, cx| w.ask(&ask, window, cx)); });
}

fn platform_application()->Application {gpui_platform::application()}
