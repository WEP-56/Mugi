use anyhow::{Context, Result, anyhow, bail};
use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::{
            CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, HGDIOBJ, RGN_DIFF,
            SetWindowRgn,
        },
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{GetFocus, SetFocus},
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, w},
};

mod new_window;
pub mod site;
pub use new_window::NewWindow;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Colors {
    pub scheme: Option<crate::theme::ThemeMode>,
    pub adaptive: bool,
}

impl Colors {
    fn apply(self, controller: &ICoreWebView2Controller, view: &ICoreWebView2) {
        // PreferredColorScheme is shared by a profile. Only the auto-dark override
        // is scoped to a single page, so two panes can have different exceptions.
        unsafe {
            use crate::theme::ThemeMode;
            let scheme = match self.scheme {
                None => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
                Some(ThemeMode::Dark) => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
                Some(ThemeMode::Light) => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
            };
            if let Ok(profile) = view.cast::<ICoreWebView2_13>().and_then(|v| v.Profile()) {
                let _ = profile.SetPreferredColorScheme(scheme);
            }
            if let Ok(c) = controller.cast::<ICoreWebView2Controller2>() {
                let shade = if self.adaptive { 28 } else { 255 };
                let _ = c.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                    A: 255,
                    R: shade,
                    G: shade,
                    B: shade,
                });
            }
            let params = if self.adaptive {
                w!(r#"{"enabled":true}"#)
            } else {
                w!("{}")
            };
            let _ = view.CallDevToolsProtocolMethod(
                w!("Emulation.setAutoDarkModeOverride"),
                params,
                &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|result, _| {
                    if result.is_err() {
                        tracing::warn!("adaptive dark mode unavailable");
                    }
                    Ok(())
                })),
            );
        }
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

thread_local! {
    static COM_APARTMENT: RefCell<Option<Apartment>> = const { RefCell::new(None) };
}
fn ensure_sta() -> Result<()> {
    COM_APARTMENT.with(|apartment| {
        if apartment.borrow().is_none() {
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
                .ok()
                .context("WebView2 requires an STA UI thread")?;
            *apartment.borrow_mut() = Some(Apartment);
        }
        Ok(())
    })
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct History {
    #[serde(rename = "currentIndex")]
    pub current: usize,
    pub entries: Vec<Entry>,
}
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Entry {
    pub id: i64,
    pub url: String,
    pub title: String,
}

pub enum Event {
    Toast(Box<crate::notifications::Toast>),
    ToastClicked(Box<crate::notifications::Toast>),
    Ready,
    Extension(usize, &'static str),
    Dismiss,
    PopupHeight(u32),
    ExtensionChanged(String),
    Changed,
    Favicon(String, Vec<u8>),
    Playing(bool),
    SleepChecked(std::time::Instant, bool),
    Suspended(std::time::Instant, bool),
    LinkDrag(bool),
    Media(crate::activity::Media),
    Fullscreen(bool),
    Download(crate::activity::PendingDownload),
    History(History),
    Reveal,
    Focus,
    New(String),
    Window(NewWindow),
    WindowClosed,
    Key(u32),
    Zoom,
    Loading(bool),
    Visited(String, String),
    Failed,
    ProcessLost(Option<String>),
}

struct Inner {
    private: bool,
    navigation_error: Option<COREWEBVIEW2_WEB_ERROR_STATUS>,
    web_passwords: Option<bool>,
    web_passwords_failed: bool,
    colors: Option<Colors>,
    recovery: Rc<RefCell<crate::recovery::Recovery>>,
    events: Option<async_channel::Sender<Event>>,
    holes: Vec<[i32; 4]>,
    id: u64,
    parent: HWND,
    child: HWND,
    env: Option<ICoreWebView2Environment>,
    controller: Option<ICoreWebView2Controller>,
    webview: Option<ICoreWebView2>,
    bounds: (i32, i32, i32, i32),
    parent_screen: Option<(i32, i32, i32, i32)>,
    radius: i32,
    frame_rgb: [u8; 3],
    frosted_frame: bool,
    corners: crate::corners::Corners,
    popup_masks: Vec<crate::corners::Mask>,
    popup_corners: Vec<crate::corners::Corners>,
    zoom: f64,
    visible: bool,
    closed: bool,
    pending: String,
    awaiting_ready: bool,
    muted: bool,
    status: String,
}
fn visible(owner: &std::rc::Weak<RefCell<Inner>>) -> bool {
    owner
        .upgrade()
        .is_some_and(|owner| owner.try_borrow().is_ok_and(|s| s.visible && !s.closed))
}
impl Drop for Inner {
    fn drop(&mut self) {
        self.popup_corners.clear();
        self.corners = Default::default();
        // Close only our controller and child. WebView2 owns its own processes.
        if let Some(controller) = self.controller.take() {
            let _ = unsafe { controller.Close() };
        }
        self.webview.take();
        self.env.take();
        if unsafe { IsWindow(Some(self.child)).as_bool() } {
            let _ = unsafe { DestroyWindow(self.child) };
        }
    }
}

#[derive(Clone)]
pub struct WebViewHost {
    inner: Rc<RefCell<Inner>>,
}

// Ternlet webview-host: one environment, independent controllers.
// STA-local waiters do not keep closed tabs alive.
type Waiters = Vec<std::rc::Weak<RefCell<Inner>>>;
thread_local! {
 static STARTING: RefCell<std::collections::HashMap<PathBuf, Waiters>> = RefCell::default();
}

// Ternlet 3ca7e96, webview-host/src/lib.rs (MIT, docs/LICENSE-ternlet.txt).
// Read only the controller's PNG, never fetch an icon across profiles.
fn favicon_png(stream: &windows::Win32::System::Com::IStream) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let mut n = 0;
        unsafe {
            stream
                .Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut n))
                .ok()
                .ok()?;
        }
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n as usize]);
        if bytes.len() > 256 * 1024 {
            return None;
        }
    }
    crate::favicons::valid_png(&bytes).then_some(bytes)
}

// Ternlet 3ca7e96 webview-host, sections 10 and fullscreen (MIT).
type SaveKey = Rc<std::cell::Cell<Option<std::time::Instant>>>;
fn observe_activity(view: &ICoreWebView2, tx: async_channel::Sender<Event>, save_key: SaveKey) {
    let mut token = 0;
    if let Ok(v) = view.cast::<ICoreWebView2_4>() {
        let downloads = tx.clone();
        let handler = DownloadStartingEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let pending = crate::activity::PendingDownload::new(args)?;
                let _ = downloads.try_send(Event::Download(pending));
            }
            Ok(())
        }));
        unsafe {
            let _ = v.add_DownloadStarting(&handler, &mut token);
        }
    }
    let fs = tx.clone();
    let handler = ContainsFullScreenElementChangedEventHandler::create(Box::new(move |view, _| {
        if let Some(view) = view {
            let mut active = BOOL(0);
            unsafe {
                view.ContainsFullScreenElement(&mut active)?;
            }
            let _ = fs.try_send(Event::Fullscreen(active.as_bool()));
        }
        Ok(())
    }));
    unsafe {
        let _ = view.add_ContainsFullScreenElementChanged(&handler, &mut token);
    }
    let ready = tx.clone();
    let closed = tx.clone();
    let handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
        if let Some(args) = args {
            let mut raw = PWSTR::null();
            if unsafe { args.TryGetWebMessageAsString(&mut raw) }.is_ok() {
                let text = CoTaskMemPWSTR::from(raw).to_string();
                if text == "mugi:save" {
                    // A web message alone can never open a system dialog.
                    if save_key
                        .take()
                        .is_some_and(|key| key.elapsed().as_secs() < 2)
                    {
                        let _ = tx.try_send(Event::Key(0x53));
                    }
                } else if text == "mugi:extension-change" {
                    let mut source = PWSTR::null();
                    unsafe {
                        args.Source(&mut source)?;
                    }
                    let _ = tx.try_send(Event::ExtensionChanged(
                        CoTaskMemPWSTR::from(source).to_string(),
                    ));
                } else if text == "mugi:drag:link" || text == "mugi:drag:end" {
                    let _ = tx.try_send(Event::LinkDrag(text == "mugi:drag:link"));
                } else if text.len() < 4096 && text.starts_with("{\"mugiMedia\":true,") {
                    if let Ok(media) = serde_json::from_str(&text) {
                        let _ = tx.try_send(Event::Media(media));
                    }
                }
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = view.add_WebMessageReceived(&handler, &mut token);
        let _ = view.add_WindowCloseRequested(
            &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                let _ = closed.try_send(Event::WindowClosed);
                Ok(())
            })),
            &mut token,
        );
        // The target must finish installing document scripts before SetNewWindow.
        let installed = ready.clone();
        let handler =
            AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, _| {
                let _ = installed.try_send(Event::Ready);
                Ok(())
            }));
        if view
            .AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(concat!(
                    include_str!("idle.js"),
                    "\n",
                    include_str!("media.js"),
                    "\n",
                    include_str!("link_drag.js"),
                    "\n",
                    include_str!("save_key.js")
                )),
                &handler,
            )
            .is_err()
        {
            let _ = ready.try_send(Event::Ready);
        }
    }
}

fn observe_tab(view: &ICoreWebView2, tx: async_channel::Sender<Event>) {
    let mut token = 0;
    if let Ok(audio) = view.cast::<ICoreWebView2_8>() {
        let events = tx.clone();
        let handler =
            IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(view) = sender {
                    let mut playing = BOOL(0);
                    unsafe {
                        view.cast::<ICoreWebView2_8>()?
                            .IsDocumentPlayingAudio(&mut playing)?;
                    }
                    let _ = events.try_send(Event::Playing(playing.as_bool()));
                }
                Ok(())
            }));
        unsafe {
            let _ = audio.add_IsDocumentPlayingAudioChanged(&handler, &mut token);
        }
    }
    if let Ok(icons) = view.cast::<ICoreWebView2_15>() {
        let handler = FaviconChangedEventHandler::create(Box::new(move |sender, _| {
            let Some(view) = sender else { return Ok(()) };
            let mut raw = PWSTR::null();
            unsafe {
                view.Source(&mut raw)?;
            }
            let url = CoTaskMemPWSTR::from(raw).to_string();
            let events = tx.clone();
            let get = GetFaviconCompletedHandler::create(Box::new(move |result, stream| {
                if result.is_ok() {
                    if let Some(bytes) = stream.as_ref().and_then(favicon_png) {
                        let _ = events.try_send(Event::Favicon(url.clone(), bytes));
                    }
                }
                Ok(())
            }));
            unsafe {
                let _ = view
                    .cast::<ICoreWebView2_15>()?
                    .GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, &get);
            }
            Ok(())
        }));
        unsafe {
            let _ = icons.add_FaviconChanged(&handler, &mut token);
        }
    }
}

impl WebViewHost {
    /// Create a WebView2 controller and load its first page from a persistent profile.
    pub fn new_at(parent: HWND, profile_dir: PathBuf, url: &str) -> Result<Self> {
        Self::new_with_navigation(parent, profile_dir, url.into(), false)
    }

    pub fn new_private(parent: HWND, dir: &tempfile::TempDir, url: &str) -> Result<Self> {
        Self::new_with_navigation(parent, dir.path().to_path_buf(), url.into(), true)
    }
    fn new_with_navigation(
        parent: HWND,
        profile_dir: PathBuf,
        pending: String,
        private: bool,
    ) -> Result<Self> {
        ensure_sta()?;
        std::fs::create_dir_all(&profile_dir)
            .with_context(|| format!("create space profile {profile_dir:?}"))?;
        let profile_dir = std::path::absolute(profile_dir)?;
        let host = Self::container(parent, pending, private)?;
        let first = STARTING.with_borrow_mut(|profiles| {
            let waiting = profiles.entry(profile_dir.clone()).or_default();
            waiting.push(Rc::downgrade(&host.inner));
            waiting.len() == 1
        });
        if !first {
            return Ok(host);
        }
        eprintln!("[mugi-web] starting environment");
        let key = profile_dir.clone();
        let opts = CoreWebView2EnvironmentOptions::default();
        unsafe {
            opts.set_are_browser_extensions_enabled(!private);
            opts.set_scroll_bar_style(COREWEBVIEW2_SCROLLBAR_STYLE_FLUENT_OVERLAY);
            opts.set_allow_single_sign_on_using_os_primary_account(false);
        }
        let opts: ICoreWebView2EnvironmentOptions = opts.into();
        let dir = HSTRING::from(profile_dir.as_os_str());
        let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |result, environment| {
                let waiting = STARTING
                    .with_borrow_mut(|profiles| profiles.remove(&key))
                    .unwrap_or_default();
                let ready = result.and_then(|_| {
                    environment.ok_or_else(|| {
                        windows::core::Error::from(windows::Win32::Foundation::E_POINTER)
                    })
                });
                for inner in waiting.into_iter().filter_map(|weak| weak.upgrade()) {
                    match &ready {
                        Ok(env) => {
                            if let Err(err) = Self::begin_controller(&inner, env.clone()) {
                                Self::record_error(&inner, err);
                            }
                        }
                        Err(err) => Self::record_error(&inner, err),
                    }
                }
                Ok(())
            },
        ));
        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &dir, &opts, &handler)
                .inspect_err(|_| {
                    STARTING.with_borrow_mut(|profiles| profiles.remove(&profile_dir));
                })
                .context("create isolated WebView2 environment")?;
        }
        Ok(host)
    }

    /// Shares an already-created space environment, but owns a separate controller & child HWND.
    pub fn new_with_environment(
        parent: HWND,
        env: ICoreWebView2Environment,
        url: &str,
    ) -> Result<Self> {
        Self::with_environment(parent, env, url, false)
    }
    pub fn with_environment(
        parent: HWND,
        env: ICoreWebView2Environment,
        url: &str,
        private: bool,
    ) -> Result<Self> {
        ensure_sta()?;
        let host = Self::container(parent, url.into(), private)?;
        Self::begin_controller(&host.inner, env)?;
        Ok(host)
    }

    fn container(parent: HWND, pending: String, private: bool) -> Result<Self> {
        if !unsafe { IsWindow(Some(parent)).as_bool() } {
            bail!("invalid GPUI HWND");
        }
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let child = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Mugi WebView2 Host"),
                WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
                0,
                0,
                1,
                1,
                Some(parent),
                None,
                None,
                None,
            )
        }
        .context("create WebView child HWND")?;
        eprintln!(
            "[mugi-web] create id={id} parent={:?} child={:?}",
            parent.0, child.0
        );
        Ok(Self {
            inner: Rc::new(RefCell::new(Inner {
                private,
                navigation_error: None,
                web_passwords: None,
                web_passwords_failed: false,
                colors: None,
                recovery: Default::default(),
                id,
                parent,
                child,
                events: None,
                holes: Vec::new(),
                env: None,
                controller: None,
                webview: None,
                bounds: (0, 0, 1, 1),
                parent_screen: None,
                radius: 12,
                frame_rgb: [0; 3],
                frosted_frame: false,
                corners: Default::default(),
                popup_masks: Vec::new(),
                popup_corners: Vec::new(),
                zoom: 1.0,
                visible: true,
                closed: false,
                pending,
                awaiting_ready: true,
                muted: false,
                status: "Creating WebView2 environment…".into(),
            })),
        })
    }

    fn begin_controller(inner: &Rc<RefCell<Inner>>, env: ICoreWebView2Environment) -> Result<()> {
        let (id, child) = {
            let mut s = inner.borrow_mut();
            if s.closed {
                return Ok(());
            }
            s.status = "Creating WebView2 controller…".into();
            s.env = Some(env.clone());
            (s.id, s.child)
        };
        let mut runtime = PWSTR::null();
        if unsafe { env.BrowserVersionString(&mut runtime) }.is_ok() {
            eprintln!(
                "[mugi-web] environment id={id} runtime={}",
                CoTaskMemPWSTR::from(runtime)
            );
        }
        let weak = Rc::downgrade(inner);
        let handler =
            CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |result, ctrl| {
                let Some(inner) = weak.upgrade() else {
                    if let Some(c) = ctrl {
                        let _ = unsafe { c.Close() };
                    }
                    return Ok(());
                };
                let ctrl = match result.and_then(|_| {
                    ctrl.ok_or_else(|| {
                        windows::core::Error::from(windows::Win32::Foundation::E_POINTER)
                    })
                }) {
                    Ok(c) => c,
                    Err(err) => {
                        Self::record_error(&inner, err);
                        return Ok(());
                    }
                };
                if inner.borrow().closed {
                    let _ = unsafe { ctrl.Close() };
                    return Ok(());
                }
                if let Err(err) = Self::finish_controller(&inner, ctrl) {
                    Self::record_error(&inner, err);
                }
                Ok(())
            }));
        if inner.borrow().private {
            let env = env.cast::<ICoreWebView2Environment10>()?;
            unsafe {
                let options = env.CreateCoreWebView2ControllerOptions()?;
                options.SetProfileName(w!("MugiPrivate"))?;
                options.SetIsInPrivateModeEnabled(true)?;
                env.CreateCoreWebView2ControllerWithOptions(child, &options, &handler)?;
            }
            return Ok(());
        }
        unsafe { env.CreateCoreWebView2Controller(child, &handler) }
            .context("create WebView2 controller on child HWND")?;
        Ok(())
    }

    fn finish_controller(
        inner: &Rc<RefCell<Inner>>,
        controller: ICoreWebView2Controller,
    ) -> Result<()> {
        let webview = unsafe { controller.CoreWebView2()? };
        let id = inner.borrow().id;
        let private = inner.borrow().private;
        if private {
            let mut enabled = BOOL::default();
            unsafe {
                webview
                    .cast::<ICoreWebView2_13>()?
                    .Profile()?
                    .IsInPrivateModeEnabled(&mut enabled)?;
            }
            anyhow::ensure!(
                enabled.as_bool(),
                "WebView2 did not enable InPrivate browsing"
            );
            eprintln!("[mugi-web] InPrivate verified id={id}");
        }
        {
            let mut s = inner.borrow_mut();
            s.controller = Some(controller.clone());
            s.webview = Some(webview.clone());
            s.status = "WebView2 ready; loading…".into();
        }
        // Use device px for the child and controller geometry. The browser
        // tracks monitor rasterization scale independently of page zoom.
        if let Ok(c3) = controller.cast::<ICoreWebView2Controller3>() {
            unsafe {
                c3.SetBoundsMode(COREWEBVIEW2_BOUNDS_MODE_USE_RAW_PIXELS)?;
                c3.SetShouldDetectMonitorScaleChanges(true)?;
            }
            let mut token = 0;
            let handler =
                RasterizationScaleChangedEventHandler::create(Box::new(move |sender, _| {
                    if let Some(sender) = sender {
                        if let Ok(c3) = sender.cast::<ICoreWebView2Controller3>() {
                            let mut scale = 0.0;
                            if unsafe { c3.RasterizationScale(&mut scale) }.is_ok() {
                                eprintln!("[mugi-web] raster-scale-changed id={id} scale={scale}");
                            }
                        }
                    }
                    Ok(())
                }));
            unsafe {
                c3.add_RasterizationScaleChanged(&handler, &mut token)?;
            }
        }
        Self::apply_web_passwords(inner, &webview);
        if let Some(colors) = inner.borrow().colors {
            colors.apply(&controller, &webview);
        }
        let recovery = inner.borrow().recovery.clone();
        let completed = recovery.clone();
        let weak = Rc::downgrade(inner);
        let mut token = 0;
        unsafe {
            webview.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                    if let Some(args) = args {
                        completed.borrow_mut().committed();
                        let mut success = BOOL(0);
                        let mut error = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                        args.IsSuccess(&mut success)?;
                        args.WebErrorStatus(&mut error)?;
                        eprintln!(
                            "[mugi-web] navigation id={id} success={} error={:?}",
                            success.as_bool(),
                            error
                        );
                        if let Some(s) = weak.upgrade() {
                            if let Ok(mut s) = s.try_borrow_mut() {
                                if !s.closed {
                                    if let Some(tx) = &s.events {
                                        let _ = tx.try_send(Event::Loading(false));
                                        if success.as_bool() {
                                            if let Some(view) = sender {
                                                if let Ok((url, title)) =
                                                    Self::read_address_title(&view)
                                                {
                                                    let _ = tx.try_send(Event::Visited(url, title));
                                                }
                                            }
                                        }
                                    }
                                    if error != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                                        s.navigation_error = (!success.as_bool()).then_some(error);
                                    }
                                    s.status = if success.as_bool() {
                                        "WebView2 loaded".into()
                                    } else {
                                        format!("Navigation failed: {:?}", error)
                                    };
                                }
                            }
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
        }
        let mut token = 0;
        unsafe {
            controller.add_GotFocus(
                &FocusChangedEventHandler::create(Box::new(move |_, _| {
                    eprintln!("[mugi-web] focus id={id} got");
                    Ok(())
                })),
                &mut token,
            )?;
            controller.add_LostFocus(
                &FocusChangedEventHandler::create(Box::new(move |_, _| {
                    eprintln!("[mugi-web] focus id={id} lost");
                    Ok(())
                })),
                &mut token,
            )?;
        }

        // Follow Ternlet's accelerator routing. Do not call into GPUI during a COM callback.
        let tab = inner.borrow().web_passwords.is_some();
        if let Some(tx) = inner.borrow().events.clone() {
            // Extension helpers don't own downloads, media, or website history.
            let save_key = SaveKey::default();
            if tab {
                if !inner.borrow().private {
                    crate::notifications::observe(&webview, tx.clone());
                }
                observe_tab(&webview, tx.clone());
                observe_activity(&webview, tx.clone(), save_key.clone());
                let zoom = tx.clone();
                unsafe {
                    controller.add_ZoomFactorChanged(
                        &ZoomFactorChangedEventHandler::create(Box::new(move |_, _| {
                            let _ = zoom.try_send(Event::Zoom);
                            Ok(())
                        })),
                        &mut token,
                    )?;
                }
            }
            let starting = recovery.clone();
            let source = recovery.clone();
            let content = recovery.clone();
            let start = tx.clone();
            let failure = tx.clone();
            let change = tx.clone();
            let title = tx.clone();
            let history = tx.clone();
            let focus = tx.clone();
            new_window::observe(&webview, tab, tx.clone())?;
            let dismiss = tx.clone();
            let popup = inner.borrow().pending.starts_with("chrome-extension://")
                && inner.borrow().pending.contains("/mugi-action.html#");
            unsafe {
                if popup {
                    let size = tx.clone();
                    webview.add_WebMessageReceived(
                        &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                            if let Some(args) = args {
                                let mut raw = PWSTR::null();
                                if args.TryGetWebMessageAsString(&mut raw).is_ok() {
                                    let msg = CoTaskMemPWSTR::from(raw).to_string();
                                    if msg == "mugi:extension-change" {
                                        let mut source = PWSTR::null();
                                        args.Source(&mut source)?;
                                        let _ = size.try_send(Event::ExtensionChanged(
                                            CoTaskMemPWSTR::from(source).to_string(),
                                        ));
                                    }
                                    if let Some(h) = msg
                                        .strip_prefix("mugi:popup-height:")
                                        .and_then(|v| v.parse().ok())
                                    {
                                        let _ = size.try_send(Event::PopupHeight(h));
                                    }
                                }
                            }
                            Ok(())
                        })),
                        &mut token,
                    )?;
                    webview.add_WindowCloseRequested(
                        &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                            let _ = dismiss.try_send(Event::Dismiss);
                            Ok(())
                        })),
                        &mut token,
                    )?;
                }
                webview.add_ContentLoading(
                    &ContentLoadingEventHandler::create(Box::new(move |_, _| {
                        content.borrow_mut().committed();
                        Ok(())
                    })),
                    &mut token,
                )?;
                webview.add_NavigationStarting(
                    &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                        let mut raw = PWSTR::null();
                        let mut redirect = BOOL(0);
                        let uri = if let Some(args) = args {
                            if args.IsRedirected(&mut redirect).is_ok()
                                && !redirect.as_bool()
                                && args.Uri(&mut raw).is_ok()
                            {
                                CoTaskMemPWSTR::from(raw).to_string()
                            } else {
                                String::new()
                            }
                        } else {
                            String::new()
                        };
                        starting.borrow_mut().starting(&uri);
                        let _ = start.try_send(Event::Loading(true));
                        Ok(())
                    })),
                    &mut token,
                )?;
                webview.add_ProcessFailed(
                    &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                        if let Some(args) = args {
                            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                            args.ProcessFailedKind(&mut kind)?;
                            if matches!(
                                kind,
                                COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                                    | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                            ) {
                                let _ = failure
                                    .try_send(Event::ProcessLost(recovery.borrow_mut().lost()));
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
                webview.add_SourceChanged(
                    &SourceChangedEventHandler::create(Box::new(move |_, _| {
                        source.borrow_mut().committed();
                        let _ = change.try_send(Event::Changed);
                        Ok(())
                    })),
                    &mut token,
                )?;
                webview.add_DocumentTitleChanged(
                    &DocumentTitleChangedEventHandler::create(Box::new(move |_, _| {
                        let _ = title.try_send(Event::Changed);
                        Ok(())
                    })),
                    &mut token,
                )?;
                webview.add_HistoryChanged(
                    &HistoryChangedEventHandler::create(Box::new(move |_, _| {
                        let _ = history.try_send(Event::Changed);
                        Ok(())
                    })),
                    &mut token,
                )?;
                controller.add_GotFocus(
                    &FocusChangedEventHandler::create(Box::new(move |_, _| {
                        let _ = focus.try_send(Event::Focus);
                        Ok(())
                    })),
                    &mut token,
                )?;
                controller.add_AcceleratorKeyPressed(
                    &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                        use windows::Win32::UI::Input::KeyboardAndMouse::*;
                        if let Some(args) = args {
                            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                            let mut key = 0;
                            args.KeyEventKind(&mut kind)?;
                            args.VirtualKey(&mut key)?;
                            if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                                || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                            {
                                let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                                let alt = GetKeyState(VK_MENU.0 as i32) < 0;
                                let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                                if tab && ctrl && !alt && !shift && key == 0x53 {
                                    save_key.set(Some(std::time::Instant::now()));
                                    return Ok(());
                                }
                                if popup && key == 27 {
                                    args.SetHandled(true)?;
                                    let _ = tx.try_send(Event::Dismiss);
                                    return Ok(());
                                }
                                if let Some((i, cmd)) =
                                    crate::extensions::shortcut(key, ctrl, alt, shift)
                                {
                                    if !private && crate::extensions::shortcut_enabled(i) {
                                        args.SetHandled(true)?;
                                        let _ = tx.try_send(Event::Extension(i, cmd));
                                        return Ok(());
                                    }
                                }
                                if let Some(key) =
                                    crate::commands::accelerator(key, ctrl, alt, shift)
                                    && (tab || matches!(key, 0x4e | 0x14e))
                                    && (key != 0x14d || (!private && crate::notes::SHORTCUT.get()))
                                {
                                    args.SetHandled(true)?;
                                    let _ = tx.try_send(Event::Key(key));
                                }
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
            }
        }
        // Let the runtime display its origin-labelled permission prompt and
        // persist decisions in this profile. Hidden helpers have no such UI.
        let owner = Rc::downgrade(inner);
        let external = owner.clone();
        unsafe {
            webview.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args
                        && (!tab || !visible(&owner))
                    {
                        if let Ok(v3) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                            v3.SetSavesInProfile(false)?;
                        }
                        args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            if let Ok(v) = webview.cast::<ICoreWebView2_18>() {
                v.add_LaunchingExternalUriScheme(
                    &LaunchingExternalUriSchemeEventHandler::create(Box::new(move |_, args| {
                        if let Some(args) = args {
                            let mut user = BOOL(0);
                            args.IsUserInitiated(&mut user)?;
                            if !tab || !visible(&external) || !user.as_bool() {
                                args.SetCancel(true)?;
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
            }
        }
        // Apply the latest queued layout, visibility, zoom and navigation.
        let host = Self {
            inner: inner.clone(),
        };
        let (bounds, zoom, visible, pending) = {
            let s = inner.borrow();
            (s.bounds, s.zoom, s.visible, s.pending.clone())
        };
        host.apply_bounds(bounds)?;
        if zoom != 1. {
            host.set_zoom(zoom)?;
        }
        host.set_visible(visible)?;
        let mut pid = 0;
        unsafe {
            webview.BrowserProcessId(&mut pid)?;
        }
        eprintln!(
            "[mugi-web] ready id={id} child={:?} pid={pid}",
            host.child_hwnd().0
        );
        let muted = inner.borrow().muted;
        if muted {
            host.set_muted(true)?;
        }
        if let Some(tx) = host.event_sender() {
            if !tab {
                let _ = tx.try_send(Event::Ready);
            }
        } else {
            inner.borrow_mut().awaiting_ready = false;
            host.load(pending)?;
        }
        Ok(())
    }

    fn record_error(inner: &Rc<RefCell<Inner>>, err: impl std::fmt::Display) {
        if let Ok(mut s) = inner.try_borrow_mut() {
            eprintln!("[mugi-web] FAILED id={} {err}", s.id);
            s.status = format!("WebView2 failed: {err}");
            if let Some(tx) = &s.events {
                let _ = tx.try_send(Event::Failed);
            }
        }
    }

    pub fn event_sender(&self) -> Option<async_channel::Sender<Event>> {
        self.inner.borrow().events.clone()
    }

    pub fn subscribe(&self) -> async_channel::Receiver<Event> {
        let (tx, rx) = async_channel::unbounded();
        self.inner.borrow_mut().events = Some(tx);
        rx
    }

    pub fn address_title(&self) -> Result<(String, String)> {
        let view = self.webview().context("not ready")?;
        Self::read_address_title(&view)
    }
    fn read_address_title(view: &ICoreWebView2) -> Result<(String, String)> {
        unsafe {
            let mut url = PWSTR::null();
            view.Source(&mut url)?;
            let url = CoTaskMemPWSTR::from(url).to_string();
            let mut title = PWSTR::null();
            view.DocumentTitle(&mut title)?;
            Ok((url, CoTaskMemPWSTR::from(title).to_string()))
        }
    }

    pub fn set_holes(&self, holes: Vec<[i32; 4]>, masks: Vec<crate::corners::Mask>) -> Result<()> {
        let radius = {
            let mut s = self.inner.borrow_mut();
            if s.holes == holes && s.popup_masks == masks {
                return Ok(());
            }
            s.holes = holes;
            s.popup_masks = masks;
            s.radius
        };
        self.apply_clip(radius)
    }

    pub fn resize(&self, x: i32, y: i32, width: i32, height: i32) -> Result<()> {
        let b = (x, y, width.max(1), height.max(1));
        let mut parent_rect = RECT::default();
        let parent = self.parent_hwnd();
        unsafe {
            GetWindowRect(parent, &mut parent_rect)?;
        }
        let screen = (
            parent_rect.left,
            parent_rect.top,
            parent_rect.right,
            parent_rect.bottom,
        );
        let (changed, moved) = {
            let mut s = self.inner.borrow_mut();
            if s.closed {
                return Ok(());
            }
            let changed = s.bounds != b;
            let moved = s.parent_screen != Some(screen);
            s.bounds = b;
            s.parent_screen = Some(screen);
            (changed, moved)
        };
        if changed {
            self.apply_bounds(b)?;
        }
        if moved {
            if let Some(c) = self.controller() {
                unsafe {
                    c.NotifyParentWindowPositionChanged()?;
                }
            }
        }
        Ok(())
    }

    fn apply_bounds(&self, b: (i32, i32, i32, i32)) -> Result<()> {
        let (child, id, radius, controller, parent) = {
            let s = self.inner.borrow();
            if s.closed {
                return Ok(());
            }
            (s.child, s.id, s.radius, s.controller.clone(), s.parent)
        };
        unsafe {
            SetWindowPos(
                child,
                None,
                b.0,
                b.1,
                b.2,
                b.3,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )?;
        }
        self.apply_clip(radius)?;
        let mut scale = 0.0;
        let mut actual = RECT::default();
        unsafe {
            GetClientRect(child, &mut actual)?;
        }
        if let Some(c) = controller {
            let rect = RECT {
                left: 0,
                top: 0,
                right: b.2,
                bottom: b.3,
            };
            unsafe {
                c.SetBounds(rect)?;
                c.NotifyParentWindowPositionChanged()?;
            }
            if let Ok(c3) = c.cast::<ICoreWebView2Controller3>() {
                let _ = unsafe { c3.RasterizationScale(&mut scale) };
            }
        }
        eprintln!(
            "[mugi-web] bounds id={id} x={} y={} size={}x{} actual={}x{} radius={} dpi={} raster={:.3}",
            b.0,
            b.1,
            b.2,
            b.3,
            actual.right,
            actual.bottom,
            radius,
            unsafe { GetDpiForWindow(parent) },
            scale
        );
        Ok(())
    }

    pub fn set_rounded(&self, radius: i32, rgb: [u8; 3], frosted: bool) -> Result<()> {
        let radius = radius.max(0);
        let changed = {
            let mut state = self.inner.borrow_mut();
            let changed =
                state.radius != radius || state.frame_rgb != rgb || state.frosted_frame != frosted;
            state.frosted_frame = frosted;
            state.frame_rgb = rgb;
            state.radius = radius;
            changed
        };
        if changed {
            self.apply_clip(radius)?;
        }
        Ok(())
    }

    fn apply_clip(&self, radius: i32) -> Result<()> {
        let (id, child, w, h) = {
            let s = self.inner.borrow();
            if s.closed {
                return Ok(());
            }
            (s.id, s.child, s.bounds.2, s.bounds.3)
        };
        let radius = radius.min(w / 2).min(h / 2);
        let radius = if self.controller().is_some() {
            let mut corners = std::mem::take(&mut self.inner.borrow_mut().corners);
            let rgb = self.inner.borrow().frame_rgb;
            let masks = self.inner.borrow().popup_masks.clone();
            let mut popups = std::mem::take(&mut self.inner.borrow_mut().popup_corners);
            popups.resize_with(masks.len(), Default::default);
            for (popup, mask) in popups.iter_mut().zip(masks) {
                if let Err(error) = popup.arrange(child, mask) {
                    *popup = Default::default();
                    tracing::warn!(%error,"popup mask unavailable");
                }
            }
            self.inner.borrow_mut().popup_corners = popups;
            match corners.arrange(
                child,
                crate::corners::Mask {
                    rect: [0, 0, w, h],
                    radius,
                    rgb,
                    inside: false,
                },
            ) {
                Ok(()) => {
                    self.inner.borrow_mut().corners = corners;
                    // Leave the entire antialiasing fringe inside the binary clip.
                    // On glass, expose the real backdrop outside the antialiasing
                    // fringe instead of filling the entire corner with solid frame RGB.
                    if self.inner.borrow().frosted_frame {
                        (radius - 2).max(0)
                    } else {
                        radius / 2
                    }
                }
                Err(error) => {
                    tracing::warn!(%error,"native corner mask unavailable");
                    radius
                }
            }
        } else {
            radius
        };
        unsafe {
            if radius == 0 && self.inner.borrow().holes.is_empty() {
                if SetWindowRgn(child, None, true) == 0 {
                    return Err(anyhow!("clear child window region failed"));
                }
            } else {
                // Region ownership transfers to Windows only on success.
                let region = CreateRoundRectRgn(0, 0, w + 1, h + 1, radius * 2, radius * 2);
                if region.0.is_null() {
                    bail!("CreateRoundRectRgn failed");
                }
                // Adapted from Ternlet crates/webview-host/src/viewport.rs (MIT,
                // docs/LICENSE-ternlet.txt). Keep disjoint popups independent.
                for &[x, y, right, bottom] in &self.inner.borrow().holes {
                    let hole = CreateRectRgn(x, y, right, bottom);
                    let ok = !hole.0.is_null()
                        && CombineRgn(Some(region), Some(region), Some(hole), RGN_DIFF).0 != 0;
                    if !hole.0.is_null() {
                        let _ = DeleteObject(HGDIOBJ(hole.0));
                    }
                    if !ok {
                        let _ = DeleteObject(HGDIOBJ(region.0));
                        bail!("popup region failed");
                    }
                }
                if SetWindowRgn(child, Some(region), true) == 0 {
                    let _ = DeleteObject(HGDIOBJ(region.0));
                    bail!("SetWindowRgn failed");
                }
            }
        }
        eprintln!("[mugi-web] clip id={id} radius={radius}");
        Ok(())
    }

    // OpenArc page_extras.rs uses stable engine entry IDs, not a second URL stack.
    pub fn read_history(&self) -> Result<()> {
        let tx = self
            .inner
            .borrow()
            .events
            .clone()
            .context("missing receiver")?;
        let view = self.webview().context("not ready")?;
        unsafe {
            view.CallDevToolsProtocolMethod(
                w!("Page.getNavigationHistory"),
                w!("{}"),
                &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                    move |result, json| {
                        if result.is_ok() {
                            if let Ok(history) = serde_json::from_str(&json) {
                                let _ = tx.try_send(Event::History(history));
                            }
                        }
                        Ok(())
                    },
                )),
            )?;
        }
        Ok(())
    }

    pub fn jump(&self, id: i64) -> Result<()> {
        self.inner.borrow().recovery.borrow_mut().committed();
        let view = self.webview().context("not ready")?;
        let params = serde_json::json!({"entryId":id}).to_string();
        unsafe {
            view.CallDevToolsProtocolMethod(
                w!("Page.navigateToHistoryEntry"),
                &HSTRING::from(params),
                &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
            )?;
        }
        Ok(())
    }

    pub fn media_command(&self, action: &str) -> Result<()> {
        let script = match action {
            "toggle" => "window.__mugiPlayback?.('toggle')",
            "rate" => "window.__mugiPlayback?.('rate')",
            "back" => "window.__mugiPlayback?.('back')",
            "ahead" => "window.__mugiPlayback?.('ahead')",
            "exit" => "document.fullscreenElement && document.exitFullscreen()",
            _ => bail!("unknown media control"),
        };
        self.execute_script(script)
    }
    pub fn media_level(&self, seek: bool, level: f32) -> Result<()> {
        let action = if seek { "seek" } else { "volume" };
        anyhow::ensure!(level.is_finite(), "invalid level");
        self.execute_script(&format!(
            "window.__mugiPlayback?.('{action}',{})",
            level.clamp(0., 1.)
        ))
    }
    pub fn execute_script(&self, script: &str) -> Result<()> {
        let view = self.webview().context("not ready")?;
        unsafe {
            view.ExecuteScript(
                &HSTRING::from(script),
                &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
            )?;
        }
        Ok(())
    }

    // WebView2 owns both the save prompt and the matching/filling of sign-ins.
    // Never pass form values through the page message bridge or Mugi session.
    fn apply_web_passwords(inner: &RefCell<Inner>, view: &ICoreWebView2) {
        let Some(enabled) = inner.borrow().web_passwords else {
            return;
        };
        let configure = || -> windows::core::Result<bool> {
            let mut actual = BOOL::default();
            unsafe {
                if let Ok(profile) = view
                    .cast::<ICoreWebView2_13>()
                    .and_then(|v| v.Profile())
                    .and_then(|p| p.cast::<ICoreWebView2Profile6>())
                {
                    profile.SetIsPasswordAutosaveEnabled(enabled)?;
                    profile.IsPasswordAutosaveEnabled(&mut actual)?;
                } else {
                    let settings = view.Settings()?.cast::<ICoreWebView2Settings4>()?;
                    settings.SetIsPasswordAutosaveEnabled(enabled)?;
                    settings.IsPasswordAutosaveEnabled(&mut actual)?;
                }
            }
            Ok(actual.as_bool())
        };
        let failed = !configure().is_ok_and(|actual| actual == enabled);
        inner.borrow_mut().web_passwords_failed = failed;
        if failed {
            tracing::warn!("WebView2 could not apply password preferences");
        }
    }

    pub fn set_web_passwords(&self, enabled: bool) {
        self.inner.borrow_mut().web_passwords = Some(enabled);
        if let Some(view) = self.webview() {
            Self::apply_web_passwords(&self.inner, &view);
        }
    }

    pub fn web_passwords_failed(&self) -> bool {
        self.inner.borrow().web_passwords_failed
    }

    // Limit deletion to this profile's saved sign-ins. Cookies, history and
    // other form data have separate flags and must remain intact.
    pub fn clear_web_passwords(&self) -> Result<async_channel::Receiver<bool>> {
        let view = self.webview().context("WebView2 not ready")?;
        let (tx, rx) = async_channel::bounded(1);
        let done = ClearBrowsingDataCompletedHandler::create(Box::new(move |result| {
            let _ = tx.try_send(result.is_ok());
            Ok(())
        }));
        unsafe {
            let profile = view
                .cast::<ICoreWebView2_13>()?
                .Profile()?
                .cast::<ICoreWebView2Profile2>()?;
            profile.ClearBrowsingData(COREWEBVIEW2_BROWSING_DATA_KINDS_PASSWORD_AUTOSAVE, &done)?;
        }
        Ok(rx)
    }

    pub fn set_colors(&self, colors: Colors) {
        if self.inner.borrow_mut().colors.replace(colors) != Some(colors)
            && let (Some(controller), Some(view)) = (self.controller(), self.webview())
        {
            colors.apply(&controller, &view);
        }
    }

    pub fn set_muted(&self, muted: bool) -> Result<()> {
        if let Some(view) = self.webview() {
            let audio = view.cast::<ICoreWebView2_8>()?;
            unsafe {
                audio.SetIsMuted(muted)?;
                let mut actual = BOOL(0);
                audio.IsMuted(&mut actual)?;
                anyhow::ensure!(actual.as_bool() == muted, "mute state mismatch");
            }
            eprintln!("[mugi-web] muted={muted}");
        }
        self.inner.borrow_mut().muted = muted;
        Ok(())
    }

    pub fn stop(&self) -> Result<()> {
        self.inner.borrow().recovery.borrow_mut().committed();
        let view = self.webview().context("not ready")?;
        unsafe {
            view.Stop()?;
        }
        Ok(())
    }

    pub fn zoom_percent(&self) -> Option<u16> {
        let mut factor = 1.;
        unsafe {
            self.controller()?.ZoomFactor(&mut factor).ok()?;
        }
        Some((factor * 100.).round() as u16)
    }

    pub fn set_zoom(&self, factor: f64) -> Result<()> {
        if !factor.is_finite() || !(0.25..=5.0).contains(&factor) {
            bail!("invalid zoom factor");
        }
        let (id, controller) = {
            let mut s = self.inner.borrow_mut();
            s.zoom = factor;
            (s.id, s.controller.clone())
        };
        if let Some(c) = controller {
            let mut actual = 0.0;
            unsafe {
                c.ZoomFactor(&mut actual)?;
                if (actual - factor).abs() < 0.001 {
                    return Ok(());
                }
                c.SetZoomFactor(factor)?;
                c.ZoomFactor(&mut actual)?;
            }
            eprintln!("[mugi-web] zoom id={id} requested={factor:.2} actual={actual:.2}");
        }
        Ok(())
    }

    pub fn set_visible(&self, visible: bool) -> Result<()> {
        let (id, child, controller, changed) = {
            let mut s = self.inner.borrow_mut();
            if s.closed {
                return Ok(());
            }
            let changed = s.visible != visible;
            s.visible = visible;
            (s.id, s.child, s.controller.clone(), changed)
        };
        if let Some(c) = controller {
            unsafe {
                c.SetIsVisible(visible)?;
                let _ = ShowWindow(child, if visible { SW_SHOWNA } else { SW_HIDE });
            }
        }
        if changed {
            eprintln!("[mugi-web] visible id={id} {visible}");
        }
        Ok(())
    }

    pub fn focus(&self) -> Result<()> {
        if let Some(c) = self.controller() {
            unsafe {
                c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)?;
            }
            eprintln!(
                "[mugi-web] MoveFocus focus-HWND={:?}",
                unsafe { GetFocus() }.0
            );
        } else {
            bail!("WebView2 is not ready");
        }
        Ok(())
    }

    pub fn focus_parent(&self) -> Result<()> {
        let parent = self.parent_hwnd();
        let _ = unsafe { SetFocus(Some(parent)) }; // prev-focus HWND can be NULL
        let active = unsafe { GetFocus() };
        eprintln!(
            "[mugi-web] focus parent={:?} actual={:?}",
            parent.0, active.0
        );
        if active != parent {
            bail!("parent did not receive keyboard focus");
        }
        Ok(())
    }

    pub fn arm_get(&self, url: &str) {
        self.inner.borrow().recovery.borrow_mut().request(url);
    }
    pub fn navigate(&self, url: &str) -> Result<()> {
        let url = url.trim();
        if !(url.starts_with("https://") || url.starts_with("http://") || url == "about:blank") {
            bail!("WebView accepts explicit HTTP(S) URLs");
        }
        self.arm_get(url);
        self.load(url.to_owned())
            .inspect_err(|_| self.inner.borrow().recovery.borrow_mut().committed())
    }

    pub fn can_go_back(&self) -> Result<bool> {
        let view = self.webview().context("WebView2 is not ready")?;
        let mut can = BOOL::default();
        unsafe { view.CanGoBack(&mut can)? };
        Ok(can.as_bool())
    }

    pub fn can_go_forward(&self) -> Result<bool> {
        let view = self.webview().context("WebView2 is not ready")?;
        let mut can = BOOL::default();
        unsafe { view.CanGoForward(&mut can)? };
        Ok(can.as_bool())
    }

    pub fn go_back(&self) -> Result<()> {
        self.inner.borrow().recovery.borrow_mut().committed();
        let view = self.webview().context("WebView2 is not ready")?;
        if self.can_go_back()? {
            unsafe {
                view.GoBack()?;
            }
        }
        Ok(())
    }

    pub fn go_forward(&self) -> Result<()> {
        self.inner.borrow().recovery.borrow_mut().committed();
        let view = self.webview().context("WebView2 is not ready")?;
        if self.can_go_forward()? {
            unsafe {
                view.GoForward()?;
            }
        }
        Ok(())
    }

    pub fn reload(&self) -> Result<()> {
        self.inner.borrow().recovery.borrow_mut().committed();
        let view = self.webview().context("WebView2 is not ready")?;
        unsafe {
            view.Reload()?;
        }
        Ok(())
    }

    pub fn find_text(&self, query: &str) -> Result<()> {
        let encoded = serde_json::to_string(query)?;
        self.execute_script(&format!("window.find({encoded})"))
    }

    pub fn start_pending(&self) {
        self.inner.borrow_mut().awaiting_ready = false;
        let pending = self.inner.borrow().pending.clone();
        if let Err(e) = self.load(pending) {
            Self::record_error(&self.inner, e);
        }
    }
    fn load(&self, target: String) -> Result<()> {
        let webview = {
            let mut s = self.inner.borrow_mut();
            if s.closed {
                bail!("WebView closed");
            }
            s.pending = target.clone();
            if s.awaiting_ready {
                return Ok(());
            }
            if s.webview.is_some() {
                s.status = "Loading…".into();
            }
            s.webview.clone()
        };
        if let Some(w) = webview {
            unsafe {
                w.Navigate(&HSTRING::from(target))?;
            }
        }
        Ok(())
    }

    pub fn status(&self) -> String {
        self.inner.borrow().status.clone()
    }
    pub fn environment(&self) -> Option<ICoreWebView2Environment> {
        self.inner.borrow().env.clone()
    }
    pub fn controller(&self) -> Option<ICoreWebView2Controller> {
        self.inner.borrow().controller.clone()
    }
    pub fn browser_pid(&self) -> Option<usize> {
        let mut pid = 0;
        unsafe {
            self.webview()?.BrowserProcessId(&mut pid).ok()?;
        }
        Some(pid as usize)
    }
    pub fn webview(&self) -> Option<ICoreWebView2> {
        self.inner.borrow().webview.clone()
    }
    pub fn child_hwnd(&self) -> HWND {
        self.inner.borrow().child
    }
    pub fn reparent(&self, parent: HWND) -> Result<()> {
        // The controller stays attached to its original container HWND.
        unsafe {
            SetParent(self.child_hwnd(), Some(parent))?;
        }
        let mut state = self.inner.borrow_mut();
        state.parent = parent;
        state.parent_screen = None;
        Ok(())
    }

    pub fn parent_hwnd(&self) -> HWND {
        self.inner.borrow().parent
    }

    pub fn close(&self) -> Result<()> {
        let (id, child, controller, webview, env) = {
            let mut s = self.inner.borrow_mut();
            if s.closed {
                return Ok(());
            }
            s.closed = true;
            s.status = "Closed".into();
            s.popup_corners.clear();
            s.corners = Default::default();
            (
                s.id,
                s.child,
                s.controller.take(),
                s.webview.take(),
                s.env.take(),
            )
        };
        if let Some(c) = controller {
            unsafe {
                c.Close()?;
            }
        }
        drop(webview);
        drop(env);
        if unsafe { IsWindow(Some(child)).as_bool() } {
            unsafe {
                DestroyWindow(child)?;
            }
        }
        eprintln!("[mugi-web] close id={id} child={:?}", child.0);
        Ok(())
    }
}
