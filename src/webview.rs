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
        Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, HGDIOBJ, SetWindowRgn},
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

const TEST_HTML: &str = r#"<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Mugi / real WebView2</title>
<style>
*{box-sizing:border-box}body{margin:0;background:#ffefda;color:#1b1d21;font:16px/1.5 system-ui,sans-serif;min-height:150vh}
header{display:flex;align-items:center;justify-content:space-between;padding:16px 24px;color:#fff;background:#324e6f}
main{padding:24px;max-width:860px;margin:auto} h1{font-size:32px;line-height:1.15;margin:8px 0}
input,textarea{display:block;width:100%;background:white;color:#17191d;border:2px solid #aeb5bf;border-radius:5px;padding:12px;margin:9px 0;font:inherit}
textarea{min-height:90px}input:focus,textarea:focus{border-color:#324e6f;outline:none}
small{font-size:13px}.bar{border-radius:5px;background:#fff;padding:12px;margin:16px 0}
.ruler{display:grid;grid-template-columns:repeat(auto-fit,minmax(60px,1fr));gap:5px}
.ruler b{height:50px;display:grid;place-items:center;background:#425b78;color:white}
.ruler b:nth-child(2n){background:#a45a20}
pre{white-space:pre-wrap;font-size:12px;color:#40536a}
</style></head><body>
<header><b>Mugi WebView2 Lab / 网页层</b><small>REAL CHROMIUM DOM</small></header>
<main><h1>网页输入与连续缩放</h1>
<p>点击下方输入框，用真实系统中文输入法输入“你好，Mugi”。再回到 GPUI 地址栏，来回切换。不要输入密码或账号。</p>
<input id="ime" placeholder="在网页输入中文 / Chinese IME">
<textarea placeholder="多行输入、选择与粘贴"></textarea>
<div class="bar" id="metrics">...</div>
<div class="ruler"><b>1</b><b>2</b><b>3</b><b>4</b><b>5</b><b>6</b><b>7</b><b>8</b></div>
<pre id="events">Input events appear here. No raw text is sent to Rust.</pre>
<p>滚动验证：网页内容真实超出窗口高度。</p>
<div style="height:400px;background:linear-gradient(#ffefda,#de9271);margin-top:24px;border-radius:8px"></div>
</main><script>
function metrics(){document.getElementById('metrics').textContent=
'Viewport '+innerWidth+' × '+innerHeight+' CSS px · devicePixelRatio '+devicePixelRatio.toFixed(3);
try{window.chrome.webview.postMessage('MUGI_QA viewport '+innerWidth+'x'+innerHeight+' dpr='+devicePixelRatio.toFixed(3));}catch{}
}
addEventListener('resize',metrics);metrics();
const log=document.getElementById('events');
function eventline(e){
 const n=Array.from(e.target.value||'').length;
 const cjk=Array.from(e.target.value||'').filter(ch=>/[\u3400-\u9FFF]/.test(ch)).length;
 const msg=e.type+' characters='+n+' CJK='+cjk;
 log.textContent=msg+'\n'+log.textContent.slice(0,500);
 try{window.chrome.webview.postMessage('MUGI_QA '+msg);}catch{}
}
for(const field of document.querySelectorAll('input,textarea'))
 for(const type of ['focus','blur','compositionstart','compositionupdate','compositionend','input'])
 field.addEventListener(type,eventline);
</script></body></html>"#;

#[derive(Clone)]
enum Navigation {
    Url(String),
    Test,
    Html(String),
}

struct Inner {
    id: u64,
    parent: HWND,
    child: HWND,
    env: Option<ICoreWebView2Environment>,
    controller: Option<ICoreWebView2Controller>,
    webview: Option<ICoreWebView2>,
    bounds: (i32, i32, i32, i32),
    parent_screen: Option<(i32, i32, i32, i32)>,
    radius: i32,
    zoom: f64,
    visible: bool,
    closed: bool,
    pending: Navigation,
    status: String,
}
impl Drop for Inner {
    fn drop(&mut self) {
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
    /// Create a real windowed WebView2 controller on a dedicated GPUI child HWND.
    /// No nested message loop: the COM callbacks run on GPUI's STA dispatcher.
    pub fn new(parent: HWND, profile_dir: PathBuf) -> Result<Self> {
        Self::new_with_navigation(parent, profile_dir, Navigation::Test)
    }

    /// Create a WebView2 controller and load its first page from a persistent profile.
    pub fn new_at(parent: HWND, profile_dir: PathBuf, url: &str) -> Result<Self> {
        Self::new_with_navigation(parent, profile_dir, Navigation::Url(url.into()))
    }

    fn new_with_navigation(parent: HWND, profile_dir: PathBuf, pending: Navigation) -> Result<Self> {
        ensure_sta()?;
        std::fs::create_dir_all(&profile_dir)
            .with_context(|| format!("create isolated QA profile {profile_dir:?}"))?;
        let profile_dir = std::path::absolute(profile_dir)?;
        let host = Self::container(parent, pending)?;
        let weak = Rc::downgrade(&host.inner);
        let opts = CoreWebView2EnvironmentOptions::default();
        // Extensions must be enabled at environment creation.
        unsafe {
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

    /// Shares an already-created QA environment, but owns a separate controller & child HWND.
    pub fn new_with_environment(
        parent: HWND,
        env: ICoreWebView2Environment,
        url: &str,
    ) -> Result<Self> {
        ensure_sta()?;
        let host = Self::container(parent, Navigation::Url(url.into()))?;
        Self::begin_controller(&host.inner, env)?;
        Ok(host)
    }

    fn container(parent: HWND, pending: Navigation) -> Result<Self> {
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
                env: None,
                controller: None,
                webview: None,
                bounds: (0, 0, 1, 1),
                parent_screen: None,
                radius: 12,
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

        // Only our offline QA document receives a one-way diagnostic bridge.
        // Do not trust or execute arbitrary messages from sites.
        let weak = Rc::downgrade(inner);
        unsafe {
            webview.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else {
                        return Ok(());
                    };
                    let Some(inner) = weak.upgrade() else {
                        return Ok(());
                    };
                    if !inner
                        .try_borrow()
                        .is_ok_and(|s| matches!(s.pending, Navigation::Test) && !s.closed)
                    {
                        return Ok(());
                    }
                    let mut source = PWSTR::null();
                    args.Source(&mut source)?;
                    let source = CoTaskMemPWSTR::from(source).to_string();
                    if !source.starts_with("about:blank") {
                        return Ok(());
                    }
                    let mut msg = PWSTR::null();
                    if args.TryGetWebMessageAsString(&mut msg).is_ok() {
                        let msg = CoTaskMemPWSTR::from(msg).to_string();
                        if msg.starts_with("MUGI_QA ")
                            && msg.len() < 160
                            && !msg.chars().any(|c| c.is_control())
                        {
                            eprintln!("[mugi-web] DOM id={id} {msg}");
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
        }
        // Block new popups (test browser does not implement them); never show
        // permission or download dialogs for arbitrary webpage content.
        unsafe {
            webview.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        args.SetHandled(true)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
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
        }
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

    pub fn set_rounded(&self, radius: i32) -> Result<()> {
        let radius = radius.max(0);
        let changed = {
            let mut state = self.inner.borrow_mut();
            let changed = state.radius != radius;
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
        unsafe {
            if radius == 0 {
                if SetWindowRgn(child, None, true) == 0 {
                    return Err(anyhow!("clear child window region failed"));
                }
            } else {
                // Region ownership transfers to Windows only on success.
                let region = CreateRoundRectRgn(0, 0, w + 1, h + 1, radius * 2, radius * 2);
                if region.0.is_null() {
                    bail!("CreateRoundRectRgn failed");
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
        // This is a local test harness, not a general browser URL parser.
        let url = url.trim();
        if !(url.starts_with("https://") || url.starts_with("http://") || url == "about:blank") {
            bail!("QA only accepts explicit HTTP(S) URLs");
        }
        self.load(Navigation::Url(url.to_owned()))
    }

    pub fn navigate_test_page(&self) -> Result<()> {
        self.load(Navigation::Test)
    }

    /// Render application-owned offline content in the current tab.
    pub fn navigate_html(&self, html: &str) -> Result<()> {
        self.load(Navigation::Html(html.into()))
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
            unsafe { view.GoBack()?; }
        }
        Ok(())
    }

    pub fn go_forward(&self) -> Result<()> {
        let view = self.webview().context("WebView2 is not ready")?;
        if self.can_go_forward()? {
            unsafe { view.GoForward()?; }
        }
        Ok(())
    }

    pub fn reload(&self) -> Result<()> {
        let view = self.webview().context("WebView2 is not ready")?;
        unsafe { view.Reload()?; }
        Ok(())
    }

    fn load(&self, target: Navigation) -> Result<()> {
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
                match target {
                    Navigation::Url(url) => w.Navigate(&HSTRING::from(url))?,
                    Navigation::Test => w.NavigateToString(&HSTRING::from(TEST_HTML))?,
                    Navigation::Html(html) => w.NavigateToString(&HSTRING::from(html))?,
                }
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

