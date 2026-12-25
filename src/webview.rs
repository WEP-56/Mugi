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

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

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

#[derive(Clone, Debug)]
pub enum Event {
    Changed,
    History(History),
    Reveal,
    Focus,
    New(String),
    Key(u32),
    Loading(bool),
    Failed,
}

struct Inner {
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
    corners: crate::corners::Corners,
    popup_masks: Vec<crate::corners::Mask>,
    popup_corners: Vec<crate::corners::Corners>,
    zoom: f64,
    visible: bool,
    closed: bool,
    pending: String,
    status: String,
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

impl WebViewHost {
    /// Create a WebView2 controller and load its first page from a persistent profile.
    pub fn new_at(parent: HWND, profile_dir: PathBuf, url: &str) -> Result<Self> {
        Self::new_with_navigation(parent, profile_dir, url.into())
    }

    fn new_with_navigation(parent: HWND, profile_dir: PathBuf, pending: String) -> Result<Self> {
        ensure_sta()?;
        std::fs::create_dir_all(&profile_dir)
            .with_context(|| format!("create space profile {profile_dir:?}"))?;
        let profile_dir = std::path::absolute(profile_dir)?;
        let host = Self::container(parent, pending)?;
        let weak = Rc::downgrade(&host.inner);
        let opts = CoreWebView2EnvironmentOptions::default();
        // Extensions must be enabled at environment creation.
        unsafe {
            opts.set_scroll_bar_style(COREWEBVIEW2_SCROLLBAR_STYLE_FLUENT_OVERLAY);
            opts.set_are_browser_extensions_enabled(true);
            opts.set_allow_single_sign_on_using_os_primary_account(false);
        }
        let opts: ICoreWebView2EnvironmentOptions = opts.into();
        let dir = HSTRING::from(profile_dir.as_os_str());
        let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |result, environment| {
                let Some(inner) = weak.upgrade() else {
                    return Ok(());
                };
                match result.and_then(|_| {
                    environment.ok_or_else(|| {
                        windows::core::Error::from(windows::Win32::Foundation::E_POINTER)
                    })
                }) {
                    Ok(env) => {
                        if let Err(err) = Self::begin_controller(&inner, env) {
                            Self::record_error(&inner, err);
                        }
                    }
                    Err(err) => Self::record_error(&inner, err),
                }
                Ok(())
            },
        ));
        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &dir, &opts, &handler)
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
        ensure_sta()?;
        let host = Self::container(parent, url.into())?;
        Self::begin_controller(&host.inner, env)?;
        Ok(host)
    }

    fn container(parent: HWND, pending: String) -> Result<Self> {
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
                corners: Default::default(),
                popup_masks: Vec::new(),
                popup_corners: Vec::new(),
                zoom: 1.0,
                visible: true,
                closed: false,
                pending,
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
        if let Ok(c2) = controller.cast::<ICoreWebView2Controller2>() {
            unsafe {
                c2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                    A: 255,
                    R: 255,
                    G: 255,
                    B: 255,
                })?;
            }
        }
        let weak = Rc::downgrade(inner);
        let mut token = 0;
        unsafe {
            webview.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |_sender, args| {
                    if let Some(args) = args {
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
        if let Some(tx) = inner.borrow().events.clone() {
            let start = tx.clone();
            let failure = tx.clone();
            let change = tx.clone();
            let title = tx.clone();
            let history = tx.clone();
            let focus = tx.clone();
            let new_window = tx.clone();
            unsafe {
                webview.add_NavigationStarting(
                    &NavigationStartingEventHandler::create(Box::new(move |_, _| {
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
                                let _ = failure.try_send(Event::Failed);
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
                webview.add_SourceChanged(
                    &SourceChangedEventHandler::create(Box::new(move |_, _| {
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
                webview.add_NewWindowRequested(
                    &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                        if let Some(args) = args {
                            args.SetHandled(true)?;
                            let mut user = BOOL(0);
                            args.IsUserInitiated(&mut user)?;
                            if user.as_bool() {
                                let mut url = PWSTR::null();
                                args.Uri(&mut url)?;
                                let url = CoTaskMemPWSTR::from(url).to_string();
                                if let Some(url) = crate::sites::parse_address(&url) {
                                    let _ = new_window.try_send(Event::New(url));
                                }
                            }
                        }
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
                                && GetKeyState(VK_CONTROL.0 as i32) < 0
                                && GetKeyState(VK_MENU.0 as i32) >= 0
                            {
                                let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                                if shift {
                                    if !matches!(key, 0x44 | 0x42 | 0x54 | 9) {
                                        return Ok(());
                                    }
                                    key += 0x100;
                                } else if !matches!(
                                    key,
                                    0x4c | 0x54
                                        | 0x57
                                        | 0x52
                                        | 0x44
                                        | 9
                                        | 0xbb
                                        | 0xbd
                                        | 0x30
                                        | 0x6b
                                        | 0x6d
                                ) {
                                    return Ok(());
                                }
                                args.SetHandled(true)?;
                                let _ = tx.try_send(Event::Key(key));
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
            }
        }
        unsafe {
            webview.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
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
        host.set_zoom(zoom)?;
        host.set_visible(visible)?;
        let mut pid = 0;
        unsafe {
            webview.BrowserProcessId(&mut pid)?;
        }
        eprintln!(
            "[mugi-web] ready id={id} child={:?} pid={pid}",
            host.child_hwnd().0
        );
        host.load(pending)?;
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

    pub fn set_rounded(&self, radius: i32, rgb: [u8; 3]) -> Result<()> {
        let radius = radius.max(0);
        let changed = {
            let mut state = self.inner.borrow_mut();
            let changed = state.radius != radius || state.frame_rgb != rgb;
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
                    radius / 2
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

    pub fn stop(&self) -> Result<()> {
        let view = self.webview().context("not ready")?;
        unsafe {
            view.Stop()?;
        }
        Ok(())
    }

    pub fn zoom_step(&self, step: i32) -> Result<()> {
        let mut factor = 1.;
        if let Some(c) = self.controller() {
            unsafe {
                c.ZoomFactor(&mut factor)?;
            }
        }
        self.set_zoom(if step == 0 {
            1.
        } else {
            (factor + step as f64 * 0.1).clamp(0.25, 3.)
        })
    }

    pub fn set_zoom(&self, factor: f64) -> Result<()> {
        if !factor.is_finite() || !(0.25..=3.0).contains(&factor) {
            bail!("invalid test zoom factor");
        }
        let (id, controller) = {
            let mut s = self.inner.borrow_mut();
            s.zoom = factor;
            (s.id, s.controller.clone())
        };
        if let Some(c) = controller {
            let mut actual = 0.0;
            unsafe {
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

    pub fn navigate(&self, url: &str) -> Result<()> {
        let url = url.trim();
        if !(url.starts_with("https://") || url.starts_with("http://") || url == "about:blank") {
            bail!("WebView accepts explicit HTTP(S) URLs");
        }
        self.load(url.to_owned())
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
        let view = self.webview().context("WebView2 is not ready")?;
        if self.can_go_back()? {
            unsafe {
                view.GoBack()?;
            }
        }
        Ok(())
    }

    pub fn go_forward(&self) -> Result<()> {
        let view = self.webview().context("WebView2 is not ready")?;
        if self.can_go_forward()? {
            unsafe {
                view.GoForward()?;
            }
        }
        Ok(())
    }

    pub fn reload(&self) -> Result<()> {
        let view = self.webview().context("WebView2 is not ready")?;
        unsafe {
            view.Reload()?;
        }
        Ok(())
    }

    fn load(&self, target: String) -> Result<()> {
        let webview = {
            let mut s = self.inner.borrow_mut();
            if s.closed {
                bail!("WebView closed");
            }
            s.pending = target.clone();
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
    pub fn webview(&self) -> Option<ICoreWebView2> {
        self.inner.borrow().webview.clone()
    }
    pub fn child_hwnd(&self) -> HWND {
        self.inner.borrow().child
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
