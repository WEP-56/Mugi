mod address_input;
mod assets;
mod homepage;

use address_input::TextInput;
use anyhow::Result;
use gpui::{actions, canvas, div, img, px, rgb, size, App, Bounds, ClickEvent,
    Context as GpuiContext, Entity, Focusable, KeyBinding, SharedString, TitlebarOptions,
    Window, WindowBounds, WindowControlArea, WindowOptions, prelude::*};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{cell::Cell, path::PathBuf, rc::Rc, time::Duration};
use tracing::{info, warn};
use webview::WebViewHost;
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForWindow, Shell::SetCurrentProcessExplicitAppUserModelID,
        WindowsAndMessaging::{IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, ICON_BIG, ICON_SMALL, LoadImageW, SendMessageW, WM_SETICON}},
};

mod webview;

fn hwnd(window: &Window) -> Result<HWND> {
    match HasWindowHandle::window_handle(window).map_err(|e| anyhow::anyhow!("Win32 window handle: {e:?}"))?.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(HWND(handle.hwnd.get() as *mut _)),
        _ => anyhow::bail!("Mugi requires a Win32 window"),
    }
}

fn install_window_icon(window: &Window) {
    let Ok(window_handle) = hwnd(window) else { return };
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        // Resource ID 1 is compiled from icon.ico into the application executable.
        let resource = windows::core::PCWSTR(1usize as *const u16);
        let Ok(icon) = LoadImageW(Some(module.into()), resource, IMAGE_ICON, 0, 0, LR_DEFAULTSIZE | LR_SHARED) else { return };
        let handle = LPARAM(icon.0 as isize);
        let _ = SendMessageW(window_handle, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(handle));
        let _ = SendMessageW(window_handle, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(handle));
    }
}

fn application_directory() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir).join("Mugi")
}

fn tool(label: impl Into<String>, callback: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    let label = label.into();
    div().id(SharedString::from(format!("tool-{label}"))).w(px(34.)).h(px(34.))
        .flex().justify_center().items_center().rounded_lg().cursor_pointer()
        .text_color(rgb(0x99999d)).hover(|s| s.bg(rgb(0x49494c)).text_color(rgb(0xf4f4f5)))
        .child(label).on_click(callback)
}

fn caption(label: impl Into<String>, area: WindowControlArea) -> impl IntoElement {
    div().id(SharedString::from(format!("caption-{}", "window"))).w(px(42.)).h(px(48.))
        .flex().justify_center().items_center().window_control_area(area)
        .text_color(rgb(0xaaaaad)).hover(|s| s.bg(rgb(0x414145)).text_color(rgb(0xffffff)))
        .child(label.into())
}

actions!(mugi, [FocusAddress, Navigate, GoBack, GoForward, Reload, NewTab, ToggleSidebar, ToggleTheme]);

struct MugiWindow {
    parent: HWND,
    address: Entity<TextInput>,
    webview: Option<WebViewHost>,
    data_dir: PathBuf,
    url: String,
    tab_title: String,
    dark: bool,
    sidebar: bool,
    saved: bool,
    status: String,
    viewport: Rc<Cell<(i32, i32, i32, i32)>>,
}

impl MugiWindow {
    fn new(window: &mut Window, cx: &mut GpuiContext<Self>) -> Self {
        let parent = hwnd(window).expect("GPUI creates a Win32 HWND");
        install_window_icon(window);
        let data_dir = application_directory();
        let profile = data_dir.join("WebView2");
        let (webview, status) = match WebViewHost::new_at(parent, profile, "about:blank") {
            Ok(host) => {
                if let Err(error) = host.navigate_html(&homepage::render("dark")) {
                    warn!(%error, "could not load Mugi new tab");
                }
                (Some(host), "Mugi 已就绪 · WebView2 正在启动".to_owned())
            }
            Err(error) => {
                warn!(%error, "WebView2 startup failed");
                (None, format!("网页内核启动失败：{error}"))
            }
        };

        info!(parent = ?parent, dpi = unsafe { GetDpiForWindow(parent) }, data = %data_dir.display(), "Mugi preview window started");
        let address = cx.new(TextInput::new);
        let root_id = Window::window_handle(window).window_id();
        cx.on_window_closed(move |app, id| {
            if id == root_id { app.quit(); }
        }).detach();

        cx.spawn_in(window, async move |weak, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(400)).await;
                let result = weak.update_in(cx, |mugi, _, cx| {
                    if let Some(host) = &mugi.webview {
                        mugi.status = host.status();
                        cx.notify();
                    }
                });
                if result.is_err() { break; }
            }
        }).detach();

        Self { parent, address, webview, data_dir, url: "mugi://newtab/".into(),
            tab_title: "新建标签页".into(), dark: true, sidebar: true, saved: false,
            status, viewport: Rc::new(Cell::new((0, 0, 1, 1))) }
    }

    fn address_text(&self) -> String {
        if self.url.starts_with("mugi://") { String::new() }
        else { url::Url::parse(&self.url).map(|url| url.host_str().unwrap_or_default().replace("www.", "")).unwrap_or_default() }
    }

    fn focus_address(&mut self, _: &FocusAddress, window: &mut Window, cx: &mut GpuiContext<Self>) {
        window.focus(&self.address.focus_handle(cx), cx);
        self.address.update(cx, |input, cx| input.set_value(&self.url, window, cx));
        self.address.update(cx, |input, cx| {
            input.set_dark(self.dark, cx);
        });
        info!("address bar focused");
    }

    fn navigate(&mut self, _: &Navigate, window: &mut Window, cx: &mut GpuiContext<Self>) {
        if self.address.read(cx).is_composing() { return; }
        let text = self.address.read(cx).value().trim().to_owned();
        self.navigate_to(&text, window, cx);
    }

    fn navigate_to(&mut self, text: &str, window: &mut Window, cx: &mut GpuiContext<Self>) {
        if text.is_empty() || text == "mugi://newtab" || text == "mugi://newtab/" {
            self.url = "mugi://newtab/".into();
            self.tab_title = "新建标签页".into();
            if let Some(host) = &self.webview { let _ = host.navigate_html(&homepage::render(if self.dark { "dark" } else { "light" })); }
            self.status = "已打开新的标签页".into();
            self.address.update(cx, |input, cx| input.set_value("", window, cx));
        } else {
            let target: String = if text.contains(char::is_whitespace) {
                let mut query = url::Url::parse("https://www.google.com/search").expect("static search URL");
                query.query_pairs_mut().append_pair("q", text);
                query.into()
            } else {
                let candidate = if text.starts_with("http://") || text.starts_with("https://") { text.to_owned() }
                    else { format!("https://{text}") };
                match url::Url::parse(&candidate) {
                    Ok(url) if matches!(url.scheme(), "http" | "https") && url.host_str().is_some() && url.username().is_empty() && url.password().is_none() => url.into(),
                    _ => {
                        let mut query = url::Url::parse("https://www.google.com/search").expect("static search URL");
                        query.query_pairs_mut().append_pair("q", text);
                        query.into()
                    }
                }
            };
            if let Some(host) = &self.webview {
                match host.navigate(&target) {
                    Ok(()) => {
                        self.url = target.clone();
                        self.tab_title = url::Url::parse(&target).ok().and_then(|url| url.host_str().map(ToOwned::to_owned)).unwrap_or_else(|| "网页".into());
                        self.status = format!("正在打开 {}", self.tab_title);
                    }
                    Err(error) => self.status = format!("无法打开页面：{error}"),
                }
            } else { self.status = "WebView2 尚未就绪".into(); }
            self.address.update(cx, |input, cx| input.set_value(&self.address_text(), window, cx));
        }
        cx.notify();
    }

    fn back(&mut self, _: &GoBack, _: &mut Window, cx: &mut GpuiContext<Self>) {
        if let Some(host) = &self.webview { if let Err(error) = host.go_back() { self.status = error.to_string(); } }
        cx.notify();
    }

    fn forward(&mut self, _: &GoForward, _: &mut Window, cx: &mut GpuiContext<Self>) {
        if let Some(host) = &self.webview { if let Err(error) = host.go_forward() { self.status = error.to_string(); } }
        cx.notify();
    }

    fn refresh(&mut self, _: &Reload, _: &mut Window, cx: &mut GpuiContext<Self>) {
        if self.url.starts_with("mugi://") {
            if let Some(host) = &self.webview { let _ = host.navigate_html(&homepage::render(if self.dark { "dark" } else { "light" })); }
        } else if let Some(host) = &self.webview {
            if let Err(error) = host.reload() { self.status = error.to_string(); }
        }
        cx.notify();
    }

    fn new_tab(&mut self, _: &NewTab, window: &mut Window, cx: &mut GpuiContext<Self>) {
        self.navigate_to("mugi://newtab/", window, cx);
    }

    fn toggle_sidebar(&mut self, _: &ToggleSidebar, _: &mut Window, cx: &mut GpuiContext<Self>) {
        self.sidebar = !self.sidebar;
        cx.notify();
    }

    fn toggle_theme(&mut self, _: &ToggleTheme, window: &mut Window, cx: &mut GpuiContext<Self>) {
        self.dark = !self.dark;
        self.address.update(cx, |input, cx| input.set_dark(self.dark, cx));
        if self.url.starts_with("mugi://") {
            if let Some(host) = &self.webview { let _ = host.navigate_html(&homepage::render(if self.dark { "dark" } else { "light" })); }
        }
        self.status = if self.dark { "已切换至深色模式" } else { "已切换至浅色模式" }.into();
        window.refresh();
        cx.notify();
    }
}

impl Render for MugiWindow {
    fn render(&mut self, window: &mut Window, cx: &mut GpuiContext<Self>) -> impl IntoElement {
        let colors = if self.dark {
            (0x1b1b1d, 0x252527, 0x373739, 0xf0f0f1, 0xa4a4a8, 0x38383b, 0x46464a)
        } else {
            (0xefefef, 0xefefef, 0xffffff, 0x191919, 0x686868, 0xffffff, 0xe2e2e2)
        };
        let (frame, sidebar_color, surface, ink, muted, selected, hover) = colors;
        let sidebar_on = self.sidebar;
        let viewport = self.viewport.clone();
        let webview = self.webview.clone();
        let dark = self.dark;
        let device_scale = window.scale_factor();
        let zoom = canvas(move |bounds, _, _| bounds, move |_, bounds, _, _| {
            let scale = device_scale;
            let left = (f32::from(bounds.left()) * scale).round() as i32;
            let top = (f32::from(bounds.top()) * scale).round() as i32;
            let right = (f32::from(bounds.right()) * scale).round() as i32;
            let bottom = (f32::from(bounds.bottom()) * scale).round() as i32;
            let next = (left, top, (right-left).max(1), (bottom-top).max(1));
            if viewport.get() != next { viewport.set(next); if let Some(host) = &webview { let _ = host.resize(next.0, next.1, next.2, next.3); } }
            let _ = dark;
        }).size_full();
        let can_go_back = self.webview.as_ref().and_then(|host| host.can_go_back().ok()).unwrap_or(false);
        let can_go_forward = self.webview.as_ref().and_then(|host| host.can_go_forward().ok()).unwrap_or(false);
        let active_label = self.tab_title.clone();
        let active_url = self.address_text();

        div().size_full().flex().flex_col().bg(rgb(frame)).text_color(rgb(ink)).text_size(px(13.))
            .on_action(cx.listener(Self::focus_address)).on_action(cx.listener(Self::navigate))
            .on_action(cx.listener(Self::back)).on_action(cx.listener(Self::forward))
            .on_action(cx.listener(Self::refresh)).on_action(cx.listener(Self::new_tab))
            .on_action(cx.listener(Self::toggle_sidebar)).on_action(cx.listener(Self::toggle_theme))
            .child(
                div().h(px(50.)).flex_none().flex().items_center().bg(rgb(sidebar_color))
                    .child(div().w(px(255.)).h_full().flex_none().flex().items_center().gap_3().px_4()
                        .window_control_area(WindowControlArea::Drag)
                        .child(img("icon.png").size(px(27.)).rounded_md())
                        .child(div().font_weight(gpui::FontWeight::SEMIBOLD).text_size(px(17.)).child("Mugi"))
                        .child(div().flex_1().window_control_area(WindowControlArea::Drag))
                        .child(tool("◧", cx.listener(|m,_,_,cx| {m.sidebar=!m.sidebar;cx.notify()}))))
                    .child(div().flex_1().min_w_0().h_full().flex().items_center().gap_1().px_2()
                        .child(tool("←", cx.listener(|m,_,w,cx|m.back(&GoBack,w,cx))))
                        .child(tool("→", cx.listener(|m,_,w,cx|m.forward(&GoForward,w,cx))))
                        .child(tool("↻", cx.listener(|m,_,w,cx|m.refresh(&Reload,w,cx))))
                        .child(div().ml_3().mr_3().h(px(34.)).flex_1().max_w(px(410.)).flex().items_center().gap_2().px_2()
                            .rounded_lg().bg(rgb(surface))
                            .child(tool("☷", cx.listener(|m,_,w,cx|m.focus_address(&FocusAddress,w,cx))))
                            .child(self.address.clone())
                            .child(div().id("address-domain").flex_none().max_w(px(180.)).overflow_hidden().text_ellipsis().text_color(rgb(muted)).child(if active_url.is_empty(){"".to_owned()}else{active_url}))
                            .child(tool(if self.saved { "★" } else { "☆" }, cx.listener(|m,_,_,cx| {m.saved=!m.saved;m.status=if m.saved {"已收藏当前页面（本次预览）".into()} else {"已取消收藏".into()};cx.notify()}))))
                        .child(div().flex_1().min_w_0())
                        .child(tool("▧", cx.listener(|m,_,_,cx| {m.status="工具栏布局将在后续迭代开放".into();cx.notify()})))
                        .child(tool("▣", cx.listener(|m,_,w,cx|m.new_tab(&NewTab,w,cx))))
                        .child(tool("···", cx.listener(|m,_,_,cx| {m.status="Mugi 预览版".into();cx.notify()})))
                        .child(caption("—",WindowControlArea::Min))
                        .child(caption(if window.is_maximized(){"❐"}else{"□"},WindowControlArea::Max))
                        .child(div().id("caption-close").w(px(44.)).h(px(50.)).flex().justify_center().items_center().window_control_area(WindowControlArea::Close).text_color(rgb(muted)).hover(|s|s.bg(rgb(0xc42b1c)).text_color(rgb(0xffffff))).child("×")))
            )
            .child(div().flex_1().min_h_0().flex().gap(px(10.)).p(px(10.)).pt_0()
                .when(sidebar_on, |el| el.child(
                    div().id("browser-sidebar").w(px(245.)).flex_none().h_full().rounded_xl().flex().flex_col().bg(rgb(sidebar_color)).overflow_hidden()
                        .child(div().px_3().pt_3().pb_1().flex().gap_2()
                            .child(favorite("github","GitHub",cx.listener(|m,_,w,cx|m.navigate_to("https://github.com/",w,cx))))
                            .child(favorite("openai","OpenAI",cx.listener(|m,_,w,cx|m.navigate_to("https://chatgpt.com/",w,cx))))
                            .child(favorite("figma","Figma",cx.listener(|m,_,w,cx|m.navigate_to("https://www.figma.com/",w,cx))))
                            .child(favorite("gmail","Gmail",cx.listener(|m,_,w,cx|m.navigate_to("https://mail.google.com/",w,cx)))))
                        .child(section_heading("收藏夹", muted))
                        .children([("设计灵感","⌄"),("开发工具","›"),("日常阅读","›")].into_iter().map(|(name,arrow)| sidebar_row(name,arrow,ink,hover,|_,_,_|{})))
                        .child(div().h(px(8.)).flex_none())
                        .child(section_heading("固定标签页", muted))
                        .child(sidebar_link("github","GitHub · Mugi","GitHub",ink,selected,hover,cx.listener(|m,_,w,cx|m.navigate_to("https://github.com/",w,cx))))
                        .child(sidebar_link("linear","Linear","Linear",ink,selected,hover,cx.listener(|m,_,w,cx|m.navigate_to("https://linear.app/",w,cx))))
                        .child(div().h(px(9.)).flex_none())
                        .child(div().px_3().py_2().flex().items_center().justify_between().text_color(rgb(muted))
                            .child("今日")
                            .child(div().id("new-tab-inline").px_2().py_1().rounded_md().cursor_pointer().hover(|s|s.bg(rgb(hover)))
                                .child("＋  新建标签页")
                                .on_click(cx.listener(|m,_,w,cx|m.new_tab(&NewTab,w,cx)))))
                        .child(sidebar_link("awwwards","Awwwards","awwwards",ink,selected,hover,cx.listener(|m,_,w,cx|m.navigate_to("https://www.awwwards.com/",w,cx))))
                        .child(sidebar_link("forma","Forma® Studio","forma",ink,selected,hover,cx.listener(|m,_,w,cx|m.navigate_to("https://forma.studio/",w,cx))))
                        .child(sidebar_link("unsplash","Unsplash","unsplash",ink,selected,hover,cx.listener(|m,_,w,cx|m.navigate_to("https://unsplash.com/",w,cx))))
                        .child(sidebar_link("wikipedia","安藤忠雄 · 维基百科","wikipedia",ink,selected,hover,cx.listener(|m,_,w,cx|m.navigate_to("https://zh.wikipedia.org/wiki/安藤忠雄",w,cx))))
                        .child(div().flex_1().min_h_6())
                        .child(div().h(px(110.)).flex_none().flex().justify_center().items_center().text_color(rgb(if self.dark {0x7592ad}else{0x587b96})).child(div().text_size(px(19.)).line_height(px(22.)).child(" /\\_/\\\n( o.o )\n > ^ <")))
                        .child(div().h(px(48.)).flex_none().px_3().flex().items_center().justify_between()
                            .child(tool("⌂",cx.listener(|m,_,_,cx|{m.status="个人空间".into();cx.notify()})))
                            .child(tool("▣",cx.listener(|m,_,_,cx|{m.status="已切换至工作空间".into();cx.notify()})))
                            .child(tool("◉",cx.listener(|m,_,_,cx|{m.status="探索空间".into();cx.notify()})))
                            .child(tool(if self.dark{"☼"}else{"☾"},cx.listener(|m,_,w,cx|m.toggle_theme(&ToggleTheme,w,cx))))
                            .child(tool("＋",cx.listener(|m,_,w,cx|m.new_tab(&NewTab,w,cx))))))
                )
                .child(div().id("browser-page").flex_1().min_w_0().min_h_0().rounded_xl().overflow_hidden().bg(rgb(surface)).child(zoom)))
            .child(div().h(px(20.)).flex_none().px_3().flex().items_center().justify_end().text_size(px(11.)).text_color(rgb(muted))
                .child(format!("{}  ·  {}",active_label,self.status)))
    }
}

fn favorite(id: &'static str, title: &'static str,
    action: impl Fn(&ClickEvent,&mut Window,&mut App)+'static) -> impl IntoElement {
    div().id(SharedString::from(format!("favorite-{id}"))).flex_1().h(px(44.)).flex().justify_center().items_center().rounded_lg().cursor_pointer()
        .bg(rgb(0x343437)).hover(|s|s.bg(rgb(0x454548))).child(img(SharedString::from(format!("icons/{id}.svg"))).size(px(21.)))
        
        .on_click(action)
}

fn section_heading(title: &'static str, muted: u32) -> impl IntoElement {
    div().px_4().pt_3().pb_1().text_size(px(12.)).text_color(rgb(muted)).child(title)
}

fn sidebar_row(title: &'static str, marker: &'static str, ink: u32, hover: u32,
    action: impl Fn(&ClickEvent,&mut Window,&mut App)+'static) -> impl IntoElement {
    div().id(SharedString::from(format!("folder-{title}"))).mx_2().px_2().h(px(33.)).flex().items_center().gap_2().rounded_md().cursor_pointer()
        .text_color(rgb(ink)).hover(move |s|s.bg(rgb(hover))).child(div().w(px(12.)).text_color(rgb(0x858589)).child(marker))
        .child("▰").child(title).on_click(action)
}

fn sidebar_link(id: &'static str, title: &'static str, _key: &'static str, ink: u32, selected: u32, hover: u32,
    action: impl Fn(&ClickEvent,&mut Window,&mut App)+'static) -> impl IntoElement {
    div().id(SharedString::from(format!("tab-{id}"))).mx_2().px_2().h(px(34.)).flex().items_center().gap_2().rounded_md().cursor_pointer()
        .text_color(rgb(ink)).hover(move |s|s.bg(rgb(hover))).child(img(SharedString::from(format!("icons/{id}.svg"))).size(px(17.)))
        .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().child(title))
        .on_click(action)
}

fn main() {
    tracing_subscriber::fmt().with_env_filter("mugi=info").with_target(false).init();
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(windows::core::w!("Mugi.Browser"));
        std::env::set_var("GPUI_DISABLE_DIRECT_COMPOSITION", "true");
    }
    gpui_platform::application().with_assets(assets::MugiAssets).run(|app: &mut App| {
        TextInput::bind(app);
        app.bind_keys([
            KeyBinding::new("ctrl-l",FocusAddress,None),
            KeyBinding::new("alt-d",FocusAddress,None),
            KeyBinding::new("enter",Navigate,Some("TextInput")),
            KeyBinding::new("ctrl-r",Reload,None),
            KeyBinding::new("f5",Reload,None),
            KeyBinding::new("alt-left",GoBack,None),
            KeyBinding::new("alt-right",GoForward,None),
            KeyBinding::new("ctrl-t",NewTab,None),
            KeyBinding::new("ctrl-s",ToggleSidebar,None),
            KeyBinding::new("ctrl-shift-l",ToggleTheme,None),
        ]);
        let bounds=Bounds::centered(None,size(px(1260.),px(800.)),app);
        app.open_window(WindowOptions {
            titlebar:Some(TitlebarOptions { title:Some("Mugi".into()), appears_transparent:true,..Default::default() }),
            window_bounds:Some(WindowBounds::Windowed(bounds)),
            window_min_size:Some(size(px(890.),px(590.))),
            ..Default::default()
        },|window,cx|cx.new(|cx|MugiWindow::new(window,cx))).detach_and_log_err(app);
        app.activate(true);
    });
}


