use super::*;
use crate::i18n::tr;
use crate::{
    components::{mugi_mark, ui_icon},
    migration::{Preview, Profile},
    workspace::ALL_SPACE_ICONS,
};
use gpui::{AnyElement, Div, FontWeight, img, rgb, svg};
use std::time::Instant;
mod about;
mod custom_search;
mod data;
mod extensions;
mod notebook;
mod passwords;
mod performance;

#[derive(Default)]
pub struct Setup {
    search_editor: Option<custom_search::Editor>,
    passwords: Option<passwords::PasswordPage>,
    replay: bool,
    step: usize,
    tab: usize,
    transition: Option<Instant>,
    pub default: String,
    profiles: Vec<Profile>,
    source: usize,
    bookmarks: bool,
    history: bool,
    preview: Option<Preview>,
    busy: bool,
    counts: Option<[Option<usize>; 2]>,
    waving: bool,
    drawer: Option<Instant>,
    paw: Option<Instant>,
    registration_failed: bool,
    notes_registered: bool,
    notes_failed: bool,
    message: String,
    result: String,
    token: u64,
    data: data::DataPage,
}
impl Setup {
    fn step_name(&self, n: usize) -> &'static str {
        if self.replay && n == 1 {
            tr("当前空间")
        } else {
            tr(STEPS[n])
        }
    }
    pub fn celebrate(&mut self) {
        self.drawer = Some(Instant::now());
        self.paw = None;
    }
    fn reset(&mut self) {
        self.token += 1;
        self.busy = false;
        self.preview = None;
        self.message.clear();
    }
    fn scan(&mut self) {
        self.reset();
        self.default = system_browser::current();
        self.profiles = Profile::detect(&self.default);
        self.source = 0;
        self.bookmarks = true;
        self.history = false;
    }
}
// Render the supplied 50px sprite with nearest-neighbour sampling at display scale.
fn mascot() -> std::sync::Arc<gpui::RenderImage> {
    static CAT: std::sync::OnceLock<std::sync::Arc<gpui::RenderImage>> = std::sync::OnceLock::new();
    CAT.get_or_init(|| {
        let mut pixels = image::load_from_memory(include_bytes!("../assets/gumi.png"))
            .expect("mascot asset")
            .resize_exact(400, 400, image::imageops::FilterType::Nearest)
            .into_rgba8();
        for pixel in pixels.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        std::sync::Arc::new(gpui::RenderImage::new(vec![image::Frame::new(pixels)]))
    })
    .clone()
}
fn expand_window(w: &Window, cx: &App) {
    use windows::Win32::{
        Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        },
        UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos},
    };
    if w.is_maximized() {
        return;
    }
    let Ok(h) = hwnd(w) else { return };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            let area = info.rcWork;
            let width = area.right - area.left;
            let height = area.bottom - area.top;
            let mut outer = windows::Win32::Foundation::RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(h, &mut outer);
            let sz = w.viewport_size();
            let scale = w.scale_factor();
            let x = (outer.right - outer.left
                + ((1260. - f32::from(sz.width)) * scale).round() as i32)
                .min(width);
            let y = (outer.bottom - outer.top
                + ((800. - f32::from(sz.height)) * scale).round() as i32)
                .min(height);
            // Dispatch outside the current GPUI window update so WM_SIZE can re-enter it.
            cx.foreground_executor()
                .spawn(async move {
                    let _ = SetWindowPos(
                        h,
                        None,
                        area.left + (width - x) / 2,
                        area.top + (height - y) / 2,
                        x,
                        y,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                })
                .detach();
        }
    }
}
fn spring(t: f32) -> f32 {
    if t <= 0. {
        return 0.;
    }
    let omega = (455f32 - 10.5 * 10.5).sqrt();
    1. - (-10.5 * t).exp() * ((omega * t).cos() + 10.5 / omega * (omega * t).sin())
}
fn grouped(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',')
        }
        out.push(c)
    }
    out
}
fn browser_icon(name: &str, sz: f32, fg: gpui::Hsla) -> AnyElement {
    match name {
        "Edge" | "Chrome" | "Firefox" => img(format!("browsers/{}.svg", name.to_lowercase()))
            .size(px(sz))
            .into_any_element(),
        "Mugi" | system_browser::OTHER_COPY => img("icon.png").size(px(sz)).into_any_element(),
        "Brave" | "Vivaldi" => row()
            .rounded(px(sz * 0.29))
            .size(px(sz))
            .justify_center()
            .font_weight(FontWeight::BOLD)
            .text_size(px(sz * 0.68))
            .bg(rgb(if name == "Brave" { 0xf45b26 } else { 0xe8384a }))
            .text_color(rgb(0xffffff))
            .child(name[..1].to_string())
            .into_any_element(),
        _ => ui_icon("icons/ui/globe-2.svg", sz, fg).into_any_element(),
    }
}
pub(crate) fn row() -> Div {
    div().flex().items_center().gap(px(8.))
}
pub(crate) fn column() -> Div {
    div().flex().flex_col().gap(px(12.))
}
fn title(s: impl Into<String>) -> Div {
    div()
        .font_weight(FontWeight::BOLD)
        .text_size(px(25.))
        .child(s.into())
}
pub(crate) fn note(s: impl Into<String>, t: &Theme) -> Div {
    div().text_size(px(13.)).text_color(t.muted).child(s.into())
}
pub(crate) fn button(
    label: impl Into<String>,
    selected: bool,
    t: &Theme,
    cx: &mut Context<MugiApp>,
    action: impl Fn(&mut MugiApp, &mut Window, &mut Context<MugiApp>) + 'static,
) -> AnyElement {
    let label = label.into();
    let ink = t.ink;
    let hover = t.hover;
    row()
        .id(gpui::SharedString::from(label.clone()))
        .h(px(35.))
        .px(px(13.))
        .justify_center()
        .rounded(px(9.))
        .cursor_pointer()
        .font_weight(FontWeight::MEDIUM)
        .active(|s| s.opacity(0.75))
        .bg(if selected { t.ink } else { t.hover })
        .text_color(if selected { t.frame } else { t.ink })
        .hover(move |s| {
            s.bg(if selected {
                ink.opacity(0.85)
            } else {
                hover.opacity(0.15)
            })
        })
        .child(label)
        .on_click(cx.listener(move |this, _, w, cx| {
            action(this, w, cx);
            cx.notify()
        }))
        .into_any_element()
}
fn line(s: &'static str) -> Div {
    row().w_full().child(div().flex_1().child(s))
}
const STEPS: [&str; 7] = [
    "欢迎",
    "创建空间",
    "迁移数据",
    "浏览偏好",
    "默认浏览器",
    "Gumi",
    "准备就绪",
];
impl MugiApp {
    pub fn in_setup(&self) -> bool {
        self.setup.replay || self.workspace.preferences.onboarding
    }
    fn replay_setup(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.close_panel(cx);
        self.peek = false;
        // Keep replay local to this window and invalidate pending import callbacks.
        self.setup = Setup {
            replay: true,
            token: self.setup.token + 1,
            ..Setup::default()
        };
        self.prepare_pages();
        self.jump(0, w, cx);
    }
    pub fn settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.workspace.is_private() {
            self.show_notice(tr("请在普通窗口中打开设置"), None, cx);
            return;
        }
        if let Some(h) = self.active_host() {
            let _ = h.focus_parent();
        }
        w.focus(&self.focus_handle, cx);
        self.setup.reset();
        self.setup.default = system_browser::current();
        self.setup.drawer = None;
        self.setup.tab = 0;
        self.setup.search_editor = None;
        self.setup.passwords = None;
        self.setup.data.reset();
        self.panel = Some(Panel::Settings);
        cx.notify();
    }
    fn preview_source(&mut self, cx: &mut Context<Self>) {
        let s = &mut self.setup;
        let Some(p) = s.profiles.get(s.source).cloned() else {
            return;
        };
        let (b, h) = (s.bookmarks, s.history);
        if !b && !h {
            return;
        }
        s.reset();
        s.busy = true;
        let token = s.token;
        let space = self.workspace.current.clone();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { p.read(b, h) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                let s = &mut this.setup;
                if s.token != token || space != this.workspace.current {
                    return;
                }
                s.busy = false;
                match result {
                    Ok(mut preview) => {
                        preview.filter(&this.workspace);
                        s.message = preview.summary();
                        s.preview = Some(preview)
                    }
                    Err(_) => {
                        s.message =
                            tr("读取失败，请关闭源浏览器，或仅选择有数据的项目重试。").into()
                    }
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn scan_sources(&mut self, cx: &mut Context<Self>) {
        self.setup.scan();
        self.count_source(0, cx);
    }
    fn count_source(&mut self, i: usize, cx: &mut Context<Self>) {
        let s = &mut self.setup;
        s.reset();
        s.source = i;
        s.counts = None;
        let Some(p) = s.profiles.get(i).cloned() else {
            return;
        };
        let token = s.token;
        cx.spawn(async move |weak, cx| {
            let counts = cx
                .background_executor()
                .spawn(async move { p.counts() })
                .await;
            let _ = weak.update(cx, |a, cx| {
                let s = &mut a.setup;
                if token == s.token {
                    s.counts = Some(counts);
                    s.bookmarks = counts[0].unwrap_or(0) > 0;
                    s.history = counts[1].unwrap_or(0) > 0;
                    cx.notify()
                }
            });
        })
        .detach();
    }
    fn import_view(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let s = &self.setup;
        let profile = s.profiles.get(s.source);
        let compact = !self.in_setup() || self.metrics().width < 720.;
        let mut header = line(tr("来源浏览器"));
        if let Some(p) = profile {
            let choices: Vec<_> = s
                .profiles
                .iter()
                .enumerate()
                .filter(|(_, v)| v.browser == p.browser)
                .map(|(i, _)| i)
                .collect();
            header = header.child(
                div()
                    .truncate()
                    .max_w(px(252.))
                    .text_color(t.muted)
                    .child(p.name.clone()),
            );
            if choices.len() > 1 {
                let n = choices.iter().position(|i| *i == s.source).unwrap_or(0);
                let next = choices[(n + 1) % choices.len()];
                header = header.child(button(
                    format!("{} / {}  ›", n + 1, choices.len()),
                    false,
                    t,
                    cx,
                    move |a, _, cx| a.count_source(next, cx),
                ));
            }
        }
        let mut browsers = row().w_full().gap(px(if compact { 7. } else { 12. }));
        for name in ["Edge", "Chrome", "Firefox", "Brave", "Vivaldi"] {
            let index = s.profiles.iter().position(|p| p.browser == name);
            let selected = profile.is_some_and(|p| p.browser == name);
            let fg = if selected { t.frame } else { t.ink };
            let hover = t.ink.opacity(0.13);
            let mut card = column()
                .relative()
                .id(name)
                .flex_1()
                .h(px(if compact { 75. } else { 88. }))
                .justify_center()
                .items_center()
                .gap(px(4.))
                .rounded(px(11.))
                .bg(if selected { t.ink } else { t.hover })
                .text_color(fg)
                .child(browser_icon(name, if compact { 25. } else { 32. }, fg))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                );
            if let Some(idx) = index {
                if selected {
                    card = card.child(div().absolute().top(px(8.)).right(px(9.)).child(ui_icon(
                        "icons/ui/check.svg",
                        14.,
                        fg,
                    )));
                } else {
                    card = card
                        .cursor_pointer()
                        .hover(move |d| d.bg(hover))
                        .on_click(cx.listener(move |a, _, _, cx| {
                            a.count_source(idx, cx);
                            cx.notify()
                        }));
                }
            } else {
                card = card.child(
                    div()
                        .text_size(px(10.))
                        .text_color(t.muted)
                        .child(tr("未检测到")),
                )
            }
            browsers = browsers.child(card);
        }
        let mut items = row().w_full();
        let mut selected = 0;
        for (i, label) in [tr("书签与文件夹"), tr("历史记录")].into_iter().enumerate() {
            let count = s.counts.and_then(|c| c[i]);
            let enabled = count.unwrap_or(0) > 0;
            let checked = enabled && if i == 0 { s.bookmarks } else { s.history };
            selected += usize::from(checked);
            let text = match count {
                Some(v) => trf!(
                    "{} 条{}",
                    grouped(v),
                    if i == 1 && v > 500 {
                        tr(" · 最近 500 条")
                    } else {
                        ""
                    }
                ),
                None if profile.is_none() => tr("无可用配置").into(),
                None if s.counts.is_none() => tr("统计中…").into(),
                _ => tr("读取失败").into(),
            };
            let mut card = row()
                .id(label)
                .flex_1()
                .h(px(64.))
                .px(px(17.))
                .gap(px(12.))
                .rounded(px(10.))
                .bg(t.hover)
                .child(
                    row()
                        .justify_center()
                        .size(px(19.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(if checked { t.ink } else { t.muted })
                        .when(checked, |d| {
                            d.bg(t.ink)
                                .child(ui_icon("icons/ui/check.svg", 14., t.frame))
                        }),
                )
                .child(
                    column()
                        .gap(px(2.))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(label))
                        .child(note(text, t)),
                );
            if enabled {
                let hover = t.ink.opacity(0.13);
                card = card
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .on_click(cx.listener(move |a, _, _, cx| {
                        a.setup.reset();
                        if i == 0 {
                            a.setup.bookmarks ^= true
                        } else {
                            a.setup.history ^= true
                        }
                        cx.notify()
                    }));
            }
            items = items.child(card);
        }
        let mut actions = row().h(px(36.));
        if s.preview.is_some() {
            actions = actions.child(button(tr("确认导入"), true, t, cx, |a, _, cx| {
                let s = &mut a.setup;
                if let Some(p) = s.preview.take() {
                    let name = s.profiles[s.source].name.clone();
                    s.message = trf!("已导入  ·  {}", p.apply(&mut a.workspace, name.clone()));
                    s.result = name;
                    a.save_session(cx);
                }
            }))
        } else if s.busy {
            actions = actions.child(tr("正在读取…"))
        } else if selected > 0 {
            actions = actions.child(button(tr("预览导入"), true, t, cx, |a, _, cx| {
                a.preview_source(cx)
            }))
        }
        actions = actions
            .child(div().flex_1().child(note(
                if !s.message.is_empty() {
                    &s.message
                } else if profile.is_none() {
                    tr("没有检测到可用配置")
                } else if selected == 0 {
                    tr("选择要导入的数据")
                } else {
                    tr("仅导入一次，自动跳过重复项")
                },
                t,
            )))
            .child(button(tr("刷新"), false, t, cx, |a, _, cx| {
                a.scan_sources(cx)
            }));
        column()
            .gap(px(if compact { 9. } else { 13. }))
            .child(header)
            .child(browsers)
            .child(line(tr("同步项目")).child(note(format!("{selected}  /  2"), t)))
            .child(items)
            .child(actions)
    }
    pub fn gumi_preview(&self) -> bool {
        if self.in_setup() {
            self.setup.step == 5
        } else {
            matches!(self.panel, Some(Panel::Settings)) && matches!(self.setup.tab, 6 | 8)
        }
    }

    fn adoption(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let prefs = &self.workspace.preferences;
        let coat = prefs.gumi_coat.min(6);
        let mut coats = row().justify_center().gap(px(12.));
        for (i, color) in [
            0x26232e, 0xff9d49, 0xfffdf8, 0xffe3ae, 0xc8cfd8, 0xb28462, 0xf3d3b3,
        ]
        .into_iter()
        .enumerate()
        {
            coats = coats.child(
                div()
                    .id(("gumi-coat", i))
                    .size(px(30.))
                    .rounded_full()
                    .border_2()
                    .border_color(if coat == i {
                        t.ink
                    } else {
                        t.muted.opacity(0.2)
                    })
                    .p(px(3.))
                    .cursor_pointer()
                    .child(div().size_full().rounded_full().bg(rgb(color)))
                    .on_click(cx.listener(move |a, _, _, cx| {
                        a.workspace.preferences.gumi_coat = i;
                        a.gumi.borrow_mut().play("meow");
                        cx.notify();
                    })),
            );
        }
        column()
            .w(px(if self.in_setup() { 430. } else { 464. }))
            .max_w(gpui::relative(1.))
            .items_center()
            .child(
                div()
                    .w_full()
                    .h(px(166.))
                    .rounded(px(16.))
                    .bg(t.frame)
                    .child(self.gumi_scene(crate::gumi_view::Home::Box)),
            )
            .child(coats)
            .child(note(
                [
                    tr("黑猫"),
                    tr("橘猫"),
                    tr("白猫 · 灰色爱心"),
                    tr("三花"),
                    tr("美短 · 银虎斑"),
                    tr("狸花"),
                    tr("暹罗猫"),
                ][coat],
                t,
            ))
            .child(
                row()
                    .justify_center()
                    .child(button(
                        if prefs.gumi {
                            tr("已领养")
                        } else {
                            tr("领养 Gumi")
                        },
                        prefs.gumi,
                        t,
                        cx,
                        |a, _, _| {
                            a.workspace.preferences.gumi = true;
                            a.gumi.borrow_mut().play("pounce");
                        },
                    ))
                    .child(button(
                        if self.in_setup() {
                            tr("以后再说")
                        } else {
                            tr("关闭 Gumi")
                        },
                        false,
                        t,
                        cx,
                        |a, w, cx| {
                            a.workspace.preferences.gumi = false;
                            if a.in_setup() {
                                a.jump(6, w, cx)
                            } else {
                                a.setup.tab = 0;
                            }
                        },
                    )),
            )
    }
    fn ask_settings(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        use crate::search::{PROVIDERS, Target, trio_names};
        let p = &self.workspace.preferences;
        let mut body = column()
            .gap(px(6.))
            .child(note(
                tr("输入 @ 选择引擎，按 Tab 确认。输入框为空时按退格取消。"),
                t,
            ))
            .child(
                line(tr("地址栏 AI 提问"))
                    .id("ai-ask")
                    .h(px(35.))
                    .cursor_pointer()
                    .child(crate::components::menu_switch(!p.disable_ai, t))
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.workspace.preferences.disable_ai ^= true;
                        cx.notify();
                    })),
            );
        if p.disable_ai {
            return body;
        }
        body = body
            .child(note(
                tr("问题会写入网址，可能保留在历史记录中。部分网站需要登录或确认发送。"),
                t,
            ))
            .child(
                line(tr("@all 三屏提问"))
                    .id("ai-all")
                    .h(px(35.))
                    .cursor_pointer()
                    .child(crate::components::menu_switch(p.ask_all, t))
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.workspace.preferences.ask_all ^= true;
                        cx.notify();
                    })),
            );
        if !p.ask_all {
            return body;
        }
        let mut choices = row().flex_wrap().gap(px(6.));
        for &item in PROVIDERS
            .iter()
            .filter(|i| matches!(i.target, Target::Chat(..)))
        {
            let index = p.ask_targets.iter().position(|k| k == item.key);
            let color = if index.is_some() { t.frame } else { t.ink };
            let selected = index.is_some();
            choices = choices.child(
                row()
                    .id(item.key)
                    .h(px(32.))
                    .rounded(px(9.))
                    .px(px(10.))
                    .bg(if selected { t.ink } else { t.hover })
                    .text_color(color)
                    .cursor_pointer()
                    .child(item.logo(color))
                    .child(tr(item.name))
                    .when_some(index, |row, i| {
                        row.child(
                            div().text_size(px(12.)).child(
                                [tr("左"), tr("中"), tr("右")]
                                    .get(i)
                                    .copied()
                                    .unwrap_or("×"),
                            ),
                        )
                    })
                    .on_click(cx.listener(move |app, _, _, cx| {
                        let keys = &mut app.workspace.preferences.ask_targets;
                        if keys.iter().any(|k| k == item.key) {
                            keys.retain(|k| k != item.key);
                        } else if keys.len() < 3 {
                            keys.push(item.key.into());
                        } else {
                            app.show_notice(tr("请先取消一个已选助手"), None, cx);
                        }
                        cx.notify();
                    })),
            );
        }
        let names = trio_names(p);
        body.child(note(
            tr("按从左到右的顺序选择三家助手，点击已选项可取消。"),
            t,
        ))
        .child(choices)
        .child(
            row()
                .child(div().flex_1().child(note(
                    if names.is_empty() {
                        trf!("已选 {}/3，选满后可使用 @all", p.ask_targets.len())
                    } else {
                        names
                    },
                    t,
                )))
                .child(button(tr("清空选择"), false, t, cx, |app, _, _| {
                    app.workspace.preferences.ask_targets.clear()
                })),
        )
    }

    fn language_picker(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let mut picker = row().flex_wrap().gap(px(4.));
        for (i, &(code, name)) in crate::i18n::LANGUAGES.iter().enumerate() {
            picker = picker.child(button(
                name,
                i == crate::i18n::current(),
                t,
                cx,
                move |app, _, cx| {
                    app.workspace.preferences.ui_language = code.to_owned();
                    crate::i18n::select(code);
                    app.setup.default = system_browser::current();
                    cx.refresh_windows();
                },
            ));
        }
        picker
    }

    fn preferences(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let p = &self.workspace.preferences;
        let dark = t.mode == ThemeMode::Dark;
        let side = self.workspace.toolbar_mode == ToolbarMode::Sidebar;
        let mut engines = line(tr("搜索与提问")).flex_wrap();
        for &item in crate::search::PROVIDERS {
            let crate::search::Target::Search(engine) = item.target else {
                continue;
            };
            let selected = p.default_site().is_none() && p.engine == engine;
            engines = engines.child(
                row()
                    .id(item.key)
                    .h(px(34.))
                    .px(px(9.))
                    .rounded(px(9.))
                    .cursor_pointer()
                    .bg(if selected { t.ink } else { t.hover })
                    .text_color(if selected { t.frame } else { t.ink })
                    .child(item.logo(if selected { t.frame } else { t.ink }))
                    .child(tr(item.name))
                    .on_click(cx.listener(move |a, _, _, cx| {
                        a.workspace.preferences.engine = engine;
                        a.workspace.preferences.custom_default.clear();
                        cx.notify();
                    })),
            );
        }
        column()
            .when(!self.in_setup(), |d| {
                d.child(
                    line(tr("mugi界面语言"))
                        .flex_wrap()
                        .child(self.language_picker(t, cx)),
                )
                .child(note(tr("仅更改 Mugi 界面，不影响网页语言。"), t))
            })
            .child(
                line(tr("外观"))
                    .child(button(tr("浅色"), !dark, t, cx, |a, _, cx| {
                        if a.workspace.theme == ThemeMode::Dark {
                            a.toggle_theme(cx)
                        }
                    }))
                    .child(button(tr("深色"), dark, t, cx, |a, _, cx| {
                        if a.workspace.theme == ThemeMode::Light {
                            a.toggle_theme(cx)
                        }
                    }))
                    .when(!self.in_setup(), |d| {
                        d.child(button(tr("减弱动效"), p.reduced, t, cx, |a, _, _| {
                            a.workspace.preferences.reduced ^= true
                        }))
                    }),
            )
            .child(
                line(tr("工具栏位置"))
                    .child(button(tr("顶部"), !side, t, cx, |a, _, _| {
                        a.workspace.toolbar_mode = ToolbarMode::Top
                    }))
                    .child(button(tr("左侧栏内"), side, t, cx, |a, _, _| {
                        a.workspace.toolbar_mode = ToolbarMode::Sidebar;
                        a.sidebar_open = true;
                    })),
            )
            .when(!self.in_setup(), |d| {
                let label = tr("透明边框");
                d.child(
                    row()
                        .id(label)
                        .cursor_pointer()
                        .h(px(35.))
                        .child(div().flex_1().child(label))
                        .child(crate::components::menu_switch(p.frosted_frame, t))
                        .on_click(cx.listener(|a, _, _, cx| {
                            a.workspace.preferences.frosted_frame ^= true;
                            cx.notify();
                        })),
                )
                .when(
                    p.frosted_frame && !*crate::storage::FRAME_COMPOSITION,
                    |d| d.child(note(tr("重启 Mugi 后生效。"), t)),
                )
            })
            .child(engines)
            .when(!self.in_setup(), |d| {
                d.child(self.custom_search(t, cx))
                    .child(self.ask_settings(t, cx))
            })
            .child(
                line(tr("启动时"))
                    .child(button(
                        tr("恢复上次页面"),
                        !p.start_empty,
                        t,
                        cx,
                        |a, _, _| a.workspace.preferences.start_empty = false,
                    ))
                    .child(button(
                        tr("打开空白页"),
                        p.start_empty,
                        t,
                        cx,
                        |a, _, _| a.workspace.preferences.start_empty = true,
                    )),
            )
    }
    fn choose_default(&mut self, cx: &mut Context<Self>) {
        self.setup.drawer = Some(Instant::now());
        self.setup.paw = None;
        self.setup.registration_failed = false;
        if self.setup.default == "Mugi" {
            cx.open_url("ms-settings:defaultapps");
            return;
        }
        if system_browser::register().is_err() {
            self.setup.registration_failed = true;
            return;
        }
        // Give the paw time to reach the tail before Settings covers the window.
        let delay = if self.workspace.preferences.reduced || crate::motion::system_reduced() {
            0
        } else {
            850
        };
        let started = self.setup.drawer;
        cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(delay))
                .await;
            let _ = weak.update(cx, |a, cx| {
                if a.setup.drawer == started && a.default_visible() {
                    cx.open_url("ms-settings:defaultapps?registeredAppUser=Mugi");
                }
            });
        })
        .detach();
    }
    pub fn default_visible(&self) -> bool {
        (self.in_setup() && self.setup.step == 4)
            || (matches!(self.panel, Some(Panel::Settings)) && self.setup.tab == 2)
    }
    fn default_view(&self, t: &Theme, w: &Window, cx: &mut Context<Self>) -> Div {
        let s = &self.setup;
        let done = s.default == "Mugi";
        let reduced = self.workspace.preferences.reduced || crate::motion::system_reduced();
        let small = !self.in_setup() || self.metrics().width < 710.;
        let name = match s.default.as_str() {
            "Edge" => "Microsoft Edge",
            "Chrome" => "Google Chrome",
            system_browser::OTHER_COPY => tr(system_browser::OTHER_COPY),
            v => v,
        };
        let front = row()
            .gap(px(if small { 12. } else { 20. }))
            .child(browser_icon(
                &s.default,
                if small { 40. } else { 54. },
                t.ink,
            ))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.))
                    .child(note(tr("当前默认浏览器"), t))
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(if small { 19. } else { 28. }))
                            .child(name.to_owned()),
                    ),
            )
            .child(button(
                if done {
                    tr("更改默认应用")
                } else {
                    tr("设为默认")
                },
                !done,
                t,
                cx,
                |a, _, cx| a.choose_default(cx),
            ));
        let mut card = column()
            .gap_0()
            .p(px(if small { 16. } else { 26. }))
            .rounded(px(14.))
            .bg(if t.mode == ThemeMode::Dark {
                t.surface
            } else {
                rgb(0xffffff).into()
            })
            .shadow(t.shadow())
            .child(front);
        if done || s.drawer.is_some() {
            let elapsed = s.drawer.map_or(2., |i| i.elapsed().as_secs_f32());
            let play = s.paw.map_or(elapsed - 0.30, |i| i.elapsed().as_secs_f32());
            if !reduced && play < 1.2 {
                w.request_animation_frame()
            }
            let progress = if reduced {
                1.
            } else {
                1. - (1. - (elapsed / 0.28).min(1.)).powi(4)
            };
            let bat = !reduced && (0.0..0.52).contains(&play);
            let unit = if small { 8. } else { 12. };
            let line = unit * 2.;
            let mut cat = div()
                .relative()
                .id("default-paw")
                .cursor_pointer()
                .w(px(unit * 27.))
                .h(px(line * 4.))
                .font_family("Consolas")
                .text_size(px(unit * 1.82))
                .line_height(px(line))
                .on_click(cx.listener(|a, _, _, cx| {
                    a.setup.paw = Some(Instant::now());
                    cx.notify()
                }));
            for (i, text) in [
                r"  /\___/\",
                if bat { " ( ^   ^ )" } else { " ( o   o )" },
                r"  \  w  /",
                if bat { "  |     |---" } else { "  |     |" },
            ]
            .into_iter()
            .enumerate()
            {
                cat = cat.child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(line * i as f32))
                        .child(text),
                );
            }
            // Animate adjacent gaps so delayed letters cannot overtake one another.
            let mut x = 13.;
            for (i, c) in "default".chars().enumerate() {
                let u = play - i as f32 * 0.019;
                let force = if reduced {
                    0.
                } else {
                    spring(u) - spring(u - 0.52)
                };
                cat = cat.child(
                    div()
                        .absolute()
                        .left(px(unit * x))
                        .top(px(
                            line * 3. - if i % 2 == 1 { unit * 0.7 * force } else { 0. }
                        ))
                        .font_weight(FontWeight::BOLD)
                        .child(c.to_string()),
                );
                x += 1. + 1.12 * force.max(0.);
            }
            let state = if done {
                tr("✓  已设为默认浏览器")
            } else if s.registration_failed {
                tr("注册失败，请重试")
            } else {
                tr("请在 Windows 中确认")
            };
            let tray = row()
                .justify_between()
                .rounded(px(10.))
                .px(px(13.))
                .bg(t.hover)
                .h(px(line * 4. + 24.))
                .flex_none()
                .child(cat)
                .child(note(state, t));
            card = card.child(
                column()
                    .overflow_hidden()
                    .h(px((line * 4. + 44.) * progress))
                    .child(div().mt(px(20.)).child(tray)),
            );
        }
        card
    }
    pub fn settings_popup(&self, t: &Theme, w: &Window, cx: &mut Context<Self>) -> AnyElement {
        let width = (f32::from(w.viewport_size().width) - 24.).clamp(320., 744.);
        let height = (f32::from(w.viewport_size().height) - 24.).clamp(280., 610.);
        let compact = width < 670.;
        let mut tabs = column().gap(px(4.)).w_full();
        let sections = [
            (tr("常规"), "icons/ui/sliders-horizontal.svg"),
            (tr("导入"), "icons/ui/folder-open.svg"),
            (tr("默认浏览器"), "icons/ui/globe-2.svg"),
            (tr("数据与下载"), "icons/ui/download.svg"),
            (tr("密码"), "icons/ui/key.svg"),
            (tr("扩展"), "icons/ui/box.svg"),
            ("Gumi", "icons/ui/orbit.svg"),
            (tr("性能"), "icons/ui/moon.svg"),
            (tr("关于"), "icons/ui/circle.svg"),
            (tr("记事本"), "icons/ui/book-open.svg"),
        ];
        for i in [0, 7, 3, 4, 5, 9, 1, 2, 6, 8] {
            let (name, icon) = sections[i];
            let selected = self.setup.tab == i;
            let color = if selected { t.ink } else { t.muted };
            let hover = t.hover;
            tabs = tabs.child(
                row()
                    .id(name)
                    .w_full()
                    .h(px(39.))
                    .flex_none()
                    .gap(px(10.))
                    .px(px(if compact { 6. } else { 12. }))
                    .rounded(px(9.))
                    .cursor_pointer()
                    .when(selected, |d| {
                        d.bg(t.surface).font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!selected, |d| d.hover(move |s| s.bg(hover)))
                    .when(compact, |d| d.justify_center())
                    .when(!compact, |d| {
                        if i == 8 {
                            d.child(mugi_mark(17., color))
                        } else {
                            d.child(ui_icon(icon, 17., color))
                        }
                    })
                    .text_size(px(if compact { 12. } else { 14. }))
                    .text_color(color)
                    .child(div().when(!compact, |d| d.truncate()).child(name))
                    .when(i == 8 && updates::available(cx), |d| {
                        d.child(div().size(px(7.)).rounded_full().bg(rgb(0x45b985)))
                    })
                    .on_click(cx.listener(move |a, _, w, cx| {
                        if a.setup.tab == i {
                            return;
                        }
                        a.setup.passwords = None;
                        w.focus(&a.focus_handle, cx);
                        if i == 4 {
                            a.open_passwords(w, cx);
                            return;
                        }
                        if i == 1 {
                            a.scan_sources(cx);
                        }
                        if i == 5 {
                            a.other_extensions(crate::extensions::OtherAction::Refresh, w, cx);
                        }
                        if i == 9 {
                            a.setup.notes_registered = system_browser::notebook::registered();
                            a.setup.notes_failed = false;
                        }
                        a.setup.tab = i;
                        a.setup.data.reset();
                        if i == 3 {
                            a.download_folder(None, cx);
                        }
                        cx.notify();
                    })),
            )
        }
        let content = match self.setup.tab {
            0 => self
                .preferences(t, cx)
                .child({
                    use crate::workspace::WebColorMode::*;
                    let mut colors = line(tr("网页配色"));
                    for (label, mode) in [
                        (tr("原生"), Native),
                        (tr("跟随 Mugi"), Follow),
                        (tr("强制深色"), ForceDark),
                    ] {
                        colors = colors.child(button(
                            label,
                            self.workspace.preferences.web_color_mode == mode,
                            t,
                            cx,
                            move |a, _, cx| {
                                a.workspace.preferences.web_color_mode = mode;
                                a.sync_web_colors();
                                cx.notify();
                            },
                        ));
                    }
                    colors
                })
                .child(note(
                    tr("原生跟随系统。强制深色始终向网站请求深色主题，可在网站菜单中单独关闭自动调暗。"),
                    t,
                ))
                .children(
                    [(tr("侧栏显示媒体播放栏"), true), (tr("侧栏显示下载进度栏"), false)]
                        .into_iter()
                        .map(|(label, media)| {
                            let prefs = &self.workspace.preferences;
                            let hidden = if media {
                                prefs.hide_media_strip
                            } else {
                                prefs.hide_download_strip
                            };
                            row()
                                .id(label)
                                .cursor_pointer()
                                .h(px(35.))
                                .child(div().flex_1().child(label))
                                .child(crate::components::menu_switch(!hidden, t))
                                .on_click(cx.listener(move |a, _, _, cx| {
                                    let prefs = &mut a.workspace.preferences;
                                    if media {
                                        prefs.hide_media_strip ^= true;
                                    } else {
                                        prefs.hide_download_strip ^= true;
                                    }
                                    cx.notify();
                                }))
                        }),
                )
                .child(line(tr("首次设置")).child(button(
                    tr("重新运行首次引导"),
                    false,
                    t,
                    cx,
                    Self::replay_setup,
                ))),
            6 => {
                let mut tricks = row().flex_wrap().justify_center();
                for (label, action) in [
                    (tr("踩奶"), "knead"),
                    (tr("洗脸"), "wash"),
                    (tr("挠耳"), "earScratch"),
                    (tr("扑虫"), "peekBug"),
                    (tr("打滚"), "roll"),
                ] {
                    tricks = tricks.child(button(label, false, t, cx, move |a, _, _| {
                        a.gumi.borrow_mut().play(action)
                    }));
                }
                self.adoption(t, cx)
                    .when(
                        !self.workspace.preferences.reduced && !crate::motion::system_reduced(),
                        |d| d.child(tricks),
                    )
                    .child(note(
                        tr("在新标签页移动鼠标、按住拖动毛线球，或滚动滚轮逗它玩。"),
                        t,
                    ))
            }
            7 => self.performance_view(t, cx),
            9 => self.notebook_view(t,cx),
            8 => self.about_view(t, cx),
            1 => self.import_view(t, cx),
            2 => self.default_view(t, w, cx),
            4 => self.passwords_view(t, cx),
            5 => self.extension_settings(t, cx),
            _ => self.data_view(t, cx),
        };
        let pad = if compact { 12. } else { 24. };
        div()
            .flex()
            .id("settings-popup")
            .child(self.overlay_marker(18., t.surface))
            .w(px(width))
            .h(px(height))
            .rounded(px(18.))
            .overflow_hidden()
            .bg(t.surface)
            .shadow(t.float_shadow())
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                column()
                    .flex_none()
                    .h_full()
                    .w(px(if compact { 104. } else { 188. }))
                    .bg(t.frame)
                    .px(px(if compact { 6. } else { 12. }))
                    .py(px(16.))
                    .child(
                        row()
                            .pl(px(if compact { 5. } else { 12. }))
                            .h(px(36.))
                            .flex_none()
                            .child(mugi_mark(20., t.ink))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(16.))
                                    .child(tr("设置")),
                            ),
                    )
                    .child(
                        div()
                            .id("settings-nav")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(tabs),
                    ),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap(px(14.))
                    .px(px(pad))
                    .py(px(16.))
                    .child(
                        row()
                            .h(px(36.))
                            .flex_none()
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(19.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(sections[self.setup.tab].0),
                            )
                            .child(button(tr("完成"), false, t, cx, |a, _, cx| {
                                a.close_panel(cx)
                            })),
                    )
                    .child(
                        div()
                            .id(("settings-body", self.setup.tab))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(content.w_full().pb(px(8.))),
                    ),
            )
            .into_any_element()
    }
    fn jump(&mut self, n: usize, w: &mut Window, cx: &mut Context<Self>) {
        self.setup.step = n;
        self.setup.drawer = None;
        self.setup.paw = None;
        w.focus(&self.focus_handle, cx);
        if n == 1 {
            let space = self.workspace.current_space();
            let name = if !self.setup.replay
                && space.name == "个人"
                && space.icon == crate::workspace::SpaceIcon::Home
            {
                tr("个人").to_owned()
            } else {
                space.name.clone()
            };
            self.space_icon_draft = space.icon;
            self.space_name_input.update(cx, |i, cx| {
                i.set_value(name, w, cx);
                i.focus_and_select_all(w, cx)
            });
        }
        if n == 2 && self.setup.profiles.is_empty() {
            self.scan_sources(cx);
        }
        if n == 4 || n == 6 {
            self.setup.default = system_browser::current();
        }
        cx.notify();
    }
    pub fn advance_space(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let name = self.space_name_input.read(cx).value().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let space = self.workspace.current_space_mut();
        space.name = name;
        space.icon = self.space_icon_draft;
        self.jump(2, w, cx);
    }
    fn finish_setup(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.workspace.preferences.reduced || crate::motion::system_reduced() {
            self.enter_browser(w, cx)
        } else {
            self.setup.transition = Some(Instant::now());
        }
    }
    fn enter_browser(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.setup.replay {
            expand_window(w, cx);
        }
        self.workspace.preferences.onboarding = false;
        self.setup.replay = false;
        self.setup.preview = None;
        self.setup.token += 1;
        self.save_session(cx);
        w.focus(&self.focus_handle, cx);
        cx.notify();
    }
    pub fn curtain(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let elapsed = self.setup.transition?.elapsed().as_secs_f32() * 1000.;
        if elapsed >= 330. && self.in_setup() {
            self.enter_browser(w, cx);
        }
        if elapsed >= 690. {
            self.setup.transition = None;
            return None;
        }
        w.request_animation_frame();
        let width = f32::from(w.viewport_size().width) / 5.;
        let color = rgb(0x161615).into();
        let mut layer = div().id("shutter").absolute().inset_0().occlude();
        for i in 0..5 {
            let (offset, portion) = slat(elapsed, i);
            layer = layer.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px((i as f32 + offset) * width))
                    .w(px(portion * (width + 1.)))
                    .bg(color)
                    .child(self.overlay_marker(0., color)),
            );
        }
        Some(layer.into_any_element())
    }

    pub fn welcome(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let t = &Theme::for_mode(self.workspace.theme);
        let m = self.metrics();
        let n = self.setup.step;
        let compact = m.width < 720.;
        let reduced = self.workspace.preferences.reduced;
        let header = row()
            .w_full()
            .h(px(42.))
            .pl(px(18.))
            .child(mugi_mark(19., t.ink))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Mugi 浏览器")),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(gpui::WindowControlArea::Drag),
            )
            .child(self.render_caption_buttons(false, &m, t, w, cx));
        let mut dots = row().gap(px(9.));
        for i in 0..7 {
            dots = dots.child(
                div()
                    .w(px(if i == n { 23. } else { 7. }))
                    .h(px(7.))
                    .rounded_full()
                    .bg(if i == n { t.ink } else { t.ink.opacity(0.2) }),
            );
        }
        let mut footer = row()
            .w_full()
            .px(px(22.))
            .h(px(72.))
            .child(button(
                if t.mode == ThemeMode::Dark {
                    tr("浅色模式")
                } else {
                    tr("深色模式")
                },
                false,
                t,
                cx,
                |a, _, cx| a.toggle_theme(cx),
            ))
            .child(button(
                if reduced {
                    tr("开启动效")
                } else {
                    tr("减弱动效")
                },
                false,
                t,
                cx,
                |a, _, _| a.workspace.preferences.reduced ^= true,
            ))
            .child(div().flex_1());
        if !compact {
            footer = footer.child(dots).child(div().flex_1())
        }
        if n == 0 {
            footer = footer.child(button(
                if self.setup.replay {
                    tr("返回浏览器  »")
                } else {
                    tr("使用默认空间并跳过  »")
                },
                false,
                t,
                cx,
                |a, w, cx| a.finish_setup(w, cx),
            ))
        } else {
            footer = footer.child(button(tr("上一步"), false, t, cx, move |a, w, cx| {
                a.jump(n - 1, w, cx)
            }));
            if n != 1 || !self.space_name_input.read(cx).value().trim().is_empty() {
                footer = footer.child(button(
                    match n {
                        1 if self.setup.replay => tr("继续  →"),
                        1 => tr("创建空间  →"),
                        2 if self.setup.result.is_empty() => tr("稍后导入  →"),
                        6 => tr("进入 Mugi  →"),
                        _ => tr("继续  →"),
                    },
                    true,
                    t,
                    cx,
                    move |a, w, cx| match n {
                        1 => a.advance_space(w, cx),
                        6 => a.finish_setup(w, cx),
                        _ => a.jump(n + 1, w, cx),
                    },
                ));
            }
        }
        let cat = |sz: f32, cx: &mut Context<Self>| {
            div()
                .relative()
                .size(px(sz))
                .id("mascot")
                .cursor_pointer()
                .on_click(cx.listener(|a, _, _, cx| {
                    if a.setup.waving || a.workspace.preferences.reduced {
                        return;
                    }
                    a.setup.waving = true;
                    cx.notify();
                    cx.spawn(async move |weak, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(1100))
                            .await;
                        let _ = weak.update(cx, |a, cx| {
                            a.setup.waving = false;
                            cx.notify()
                        });
                    })
                    .detach();
                }))
                .child(img(mascot()).size_full())
                .children([15., 28.].into_iter().map(|x| {
                    let unit = sz / 50.;
                    let dark = rgb(0x1b1b1d);
                    if self.setup.waving {
                        div()
                            .absolute()
                            .left(px((x - 1.) * unit))
                            .top(px(18. * unit))
                            .w(px(4. * unit))
                            .h(px(3. * unit))
                            .children([(0., 1.), (1., 0.), (2., 0.), (3., 1.)].into_iter().map(
                                |(u, v)| {
                                    div()
                                        .absolute()
                                        .left(px(u * unit))
                                        .top(px(v * unit))
                                        .w(px(unit))
                                        .h(px(2. * unit))
                                        .bg(dark)
                                },
                            ))
                    } else {
                        div()
                            .absolute()
                            .left(px(x * unit))
                            .top(px(18. * unit))
                            .w(px(2. * unit))
                            .h(px(4. * unit))
                            .bg(dark)
                    }
                }))
                .child(
                    div()
                        .absolute()
                        .left(px(-6.))
                        .top(px(-27.))
                        .text_color(rgb(0xff9083))
                        .text_size(px(32.))
                        .child("♥"),
                )
                .child(
                    div()
                        .absolute()
                        .right(px(-18.))
                        .top(px(12.))
                        .text_size(px(23.))
                        .child("✦"),
                )
        };
        let content = if n == 0 {
            let width = if compact { 215. } else { 285. };
            row()
                .gap(px(if compact { 45. } else { 102. }))
                .child(
                    column()
                        .items_start()
                        .gap(px(21.))
                        .child(
                            svg()
                                .path("icons/mugi-wordmark.svg")
                                .w(px(width))
                                .h(px(width * 28. / 72.))
                                .text_color(t.ink),
                        )
                        .child(
                            column()
                                .gap(px(6.))
                                .child(note(tr("mugi界面语言"), t))
                                .child(self.language_picker(t, cx)),
                        )
                        .child(button(
                            tr("开始设置      →"),
                            true,
                            t,
                            cx,
                            |a, w, cx| a.jump(1, w, cx),
                        )),
                )
                .child(cat(if compact { 145. } else { 200. }, cx))
        } else {
            let mut body = column().w(px(446.)).child(note(
                format!("0{n}   /   06     ·     {}", self.setup.step_name(n)),
                t,
            ));
            match n {
                1 => {
                    let mut icons = row();
                    for &icon in ALL_SPACE_ICONS {
                        let selected = icon == self.space_icon_draft;
                        let hover = t.hover;
                        icons = icons.child(
                            row()
                                .id(icon.icon_path())
                                .justify_center()
                                .size(px(44.))
                                .rounded(px(12.))
                                .bg(if selected { t.ink } else { hover })
                                .cursor_pointer()
                                .hover(move |s| {
                                    s.bg(if selected {
                                        hover.opacity(0.4)
                                    } else {
                                        hover.opacity(0.16)
                                    })
                                })
                                .child(ui_icon(
                                    icon.icon_path(),
                                    21.,
                                    if selected { t.frame } else { t.ink },
                                ))
                                .on_click(cx.listener(move |a, _, _, cx| {
                                    a.space_icon_draft = icon;
                                    cx.notify()
                                })),
                        );
                    }
                    body = body
                        .child(title(if self.setup.replay {
                            tr("设置当前 Space")
                        } else {
                            tr("创建你的第一个 Space")
                        }))
                        .child(note(
                            tr("每个空间都有独立的标签、收藏和登录状态。以后可以再添加。"),
                            t,
                        ))
                        .child(self.space_name_input.clone())
                        .child(icons)
                        .child(note(tr("给空间取个名字，再选一个图标。"), t));
                }
                2 => {
                    body = column()
                        .w(px((m.width - 76.).min(720.)))
                        .gap(px(19.))
                        .child(
                            row()
                                .child(
                                    row()
                                        .size(px(39.))
                                        .rounded(px(8.))
                                        .justify_center()
                                        .bg(t.ink)
                                        .text_color(t.frame)
                                        .font_weight(FontWeight::BOLD)
                                        .child("02"),
                                )
                                .child(title(tr("同步配置")))
                                .child(div().flex_1())
                                .child(note(
                                    trf!("导入到「{}」", self.workspace.current_space().name),
                                    t,
                                )),
                        )
                        .child(self.import_view(t, cx))
                }
                3 => {
                    body = body
                        .child(title(tr("按你的习惯浏览")))
                        .child(self.preferences(t, cx))
                }
                4 => {
                    body = column()
                        .w(px((m.width - 76.).min(720.)))
                        .h(px((m.height - 152.).min(392.)))
                        .child(
                            row()
                                .child(
                                    row()
                                        .size(px(39.))
                                        .rounded(px(8.))
                                        .justify_center()
                                        .bg(t.ink)
                                        .text_color(t.frame)
                                        .font_weight(FontWeight::BOLD)
                                        .child("04"),
                                )
                                .child(title(tr("默认浏览器"))),
                        )
                        .child(
                            column()
                                .flex_1()
                                .justify_center()
                                .child(self.default_view(t, w, cx)),
                        )
                }
                5 => {
                    body = body
                        .items_center()
                        .child(title(tr("领养你的 Gumi")))
                        .child(self.adoption(t, cx))
                }
                _ => {
                    body = body.child(title(tr("一切就绪。")));
                    for (i, value) in [
                        (1, self.workspace.current_space().name.clone()),
                        (
                            2,
                            if self.setup.result.is_empty() {
                                tr("稍后导入").into()
                            } else {
                                self.setup.result.clone()
                            },
                        ),
                        (
                            3,
                            format!(
                                "{}  ·  {}",
                                if self.workspace.toolbar_mode == ToolbarMode::Top {
                                    tr("顶部工具栏")
                                } else {
                                    tr("侧栏工具栏")
                                },
                                self.workspace
                                    .preferences
                                    .default_site()
                                    .map_or(self.workspace.preferences.engine.label(), |s| s
                                        .name
                                        .as_str())
                            ),
                        ),
                        (
                            4,
                            if self.setup.default == system_browser::OTHER_COPY {
                                tr(system_browser::OTHER_COPY).into()
                            } else {
                                self.setup.default.clone()
                            },
                        ),
                        (
                            5,
                            if self.workspace.preferences.gumi {
                                tr("已领养")
                            } else {
                                tr("以后再说")
                            }
                            .into(),
                        ),
                    ] {
                        body = body.child(line(self.setup.step_name(i)).child(button(
                            format!("{value}   ›"),
                            false,
                            t,
                            cx,
                            move |a, w, cx| a.jump(i, w, cx),
                        )))
                    }
                }
            }
            body
        };
        div()
            .size_full()
            .font_family(FONT_UI)
            .text_size(px(14.))
            .text_color(t.ink)
            .bg(if t.mode == ThemeMode::Dark {
                rgb(0x212124).into()
            } else {
                t.surface
            })
            .flex()
            .flex_col()
            .child(header)
            .child(row().flex_1().w_full().justify_center().child(content))
            .child(footer)
    }
}
// Match the reference's cubic-bezier(.7,0,.3,1) and staggered shutter origins.
fn slat(ms: f32, i: usize) -> (f32, f32) {
    let opening = ms >= 330.;
    let x = ((ms - if opening { 330. } else { 0. } - 20. * i as f32)
        / if opening { 260. } else { 230. })
    .clamp(0., 1.);
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..14 {
        let u = (lo + hi) * 0.5;
        if u * (2.1 + u * (-3.3 + 2.2 * u)) < x {
            lo = u
        } else {
            hi = u
        }
    }
    let v = lo * lo * (3. - 2. * lo);
    if opening { (v, 1. - v) } else { (0., v) }
}
#[test]
fn shutter_covers_swap() {
    for i in 0..5 {
        assert!(slat(329., i).1 > 0.999);
        assert_eq!(slat(330., i), (0., 1.));
        assert!(slat(689., i).1 < 0.001);
    }
    assert!(slat(120., 0).1 > slat(120., 4).1);
}
