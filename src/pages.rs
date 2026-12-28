use crate::i18n::tr;
use gpui::{
    AnyElement, ClickEvent, Context, CursorStyle, FontWeight, Hsla, MouseButton, MouseDownEvent,
    ObjectFit, SharedString, Window, div, img, linear_color_stop, linear_gradient, prelude::*, px,
    relative, rgb,
};
use url::Url;

use crate::MugiApp;
use crate::components::{mugi_mark, site_mark, tool_button, ui_icon};
use crate::sites::{
    PHOTOGRAPHS, PROJECTS, Site, SiteIcon, domain, icon_for, matching_sites, photo_path, search_url,
};
use crate::theme::{FONT_DISPLAY, FONT_SERIF, LayoutMetrics, Theme};
use crate::workspace::ToolbarMode;
use crate::{CommandMode, ResizeDrag};

const COLLECTIONS: &[(Site, &str, &[&str])] = &[
    (
        Site::Unsplash,
        "Editorial",
        &[
            "mountain", "lamp", "court", "lake", "vault", "books", "sora", "shore",
        ],
    ),
    (
        Site::Arena,
        "Material Studies",
        &["books", "court", "lamp", "lake", "vault", "shore"],
    ),
    (
        Site::Pinterest,
        "灵感精选",
        &[
            "lamp", "sora", "books", "mountain", "lake", "court", "vault", "shore",
        ],
    ),
    (
        Site::Awwwards,
        "Sites of the Day",
        &["sora", "books", "lamp", "court"],
    ),
    (
        Site::Framer,
        "Portfolio templates",
        &["vault", "lake", "lamp", "books"],
    ),
    (
        Site::Dribbble,
        "Discover",
        &["books", "lamp", "court", "vault", "mountain", "sora"],
    ),
    (
        Site::Figma,
        "最近打开",
        &["sora", "books", "mountain", "lamp"],
    ),
];

const MAIL_MESSAGES: &[(&str, &str, &str, &str)] = &[
    (
        "Mika Sato",
        "Sora House 现场摄影",
        "附件里是周末在镰仓拍摄的照片。上午的光线比预想中柔和，松树的轮廓在远山前特别清晰。你可以先从这张外景开始挑选。",
        "sora",
    ),
    (
        "Forma Studio",
        "材料样本已寄出",
        "浅灰混凝土、白橡木和拉丝不锈钢的样本都已寄出。收到后请在房间的自然光下试试搭配。",
        "lamp",
    ),
    (
        "陈一",
        "关于作品集的装帧",
        "我把这次讨论的几本样书拍了下来。封面可以试一款有细微纹理的纸，内页保留充足的页边距。",
        "books",
    ),
    (
        "Noa",
        "Lake Pavilion",
        "The final image is ready. The mist cleared a few minutes after sunrise, just enough to catch the reflection in the water.",
        "lake",
    ),
];

const GITHUB_REPOS: &[(&str, &str, &str, &str, Site)] = &[
    (
        "mugi",
        "Minimal vertical-sidebar browser for Windows",
        "42",
        "A calm desktop browser experiment built around bookmarks, pinned tabs, spaces and a movable toolbar.",
        Site::Forma,
    ),
    (
        "forma-studio",
        "Architecture portfolio",
        "24",
        "A collection of selected architectural work from Tokyo, Kamakura and beyond.",
        Site::Unsplash,
    ),
    (
        "lightroom",
        "Image viewer for the web",
        "18",
        "A lightweight image viewer built with TypeScript and React.",
        Site::Arena,
    ),
];

const LINEAR_TASKS: &[&str] = &[
    "整理项目图片",
    "补充工作室介绍",
    "核对项目地点与年份",
    "测试窄屏布局",
    "发布作品集",
];

fn query_param(raw_url: &str, key: &str) -> Option<String> {
    Url::parse(raw_url).ok().and_then(|u| {
        u.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    })
}

fn collection_for(site: Site) -> Option<(&'static str, &'static [&'static str])> {
    COLLECTIONS
        .iter()
        .find(|(s, _, _)| *s == site)
        .map(|(_, title, photos)| (*title, *photos))
}

impl MugiApp {
    pub(crate) fn render_pages_area(
        &mut self,
        theme: &Theme,
        m: &LayoutMetrics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let sidebar_toolbar = self.workspace.toolbar_mode == ToolbarMode::Sidebar;
        let top = if sidebar_toolbar { m.page_top() } else { m.bar };
        let left = m.rail;
        let right = m.edge
            + if self.notes.split() {
                self.note_width(m) + m.edge
            } else {
                0.
            };
        let bottom = m.edge;

        let space = self.workspace.layout().clone();
        if self.activity.fullscreen.active() {
            if let Some(tab) = self.workspace.active_tab().cloned() {
                if self.live.contains_key(&tab.id) || tab.url().starts_with("http") {
                    return div()
                        .id("pages-area")
                        .absolute()
                        .inset_0()
                        .child(self.web_surface(&tab.id, tab.url(), 0., window, cx));
                }
            }
        }
        let split = space.current_group().filter(|g| !g.solo);
        let active_id = space.active.clone();
        let area_w = (m.width - left - right).max(1.0);
        let area_h = (m.height - top - bottom).max(1.0);

        let mut container = div()
            .id("pages-area")
            .absolute()
            .top(px(top))
            .left(px(left))
            .right(px(right))
            .bottom(px(bottom))
            .flex();

        if self.notes.full() {
            return container;
        }
        if self.gumi_new() {
            return container;
        }
        if let Some(group) = split {
            let plan = group
                .tree
                .plan(crate::split::Rect::size(area_w, area_h), m.edge);
            for (id, r) in plan.pages {
                let well = self.render_page_well(
                    id,
                    true,
                    id == active_id,
                    r.w,
                    r.h,
                    m,
                    theme,
                    window,
                    cx,
                );
                container = container.child(
                    div()
                        .absolute()
                        .left(px(r.x))
                        .top(px(r.y))
                        .w(px(r.w))
                        .h(px(r.h))
                        .child(well),
                );
            }
            let mut bars = plan
                .handles
                .iter()
                .map(|h| (*h, h.bar, false))
                .collect::<Vec<_>>();
            if let [root, a, b] = plan.handles.as_slice()
                && a.key == 2
                && b.key == 3
                && a.vertical != root.vertical
                && a.vertical == b.vertical
                && (if a.vertical {
                    a.bar.x - b.bar.x
                } else {
                    a.bar.y - b.bar.y
                })
                .abs()
                    < 1.
            {
                let mut center = root.bar;
                if a.vertical {
                    center.x = a.bar.x;
                    center.w = a.bar.w;
                } else {
                    center.y = a.bar.y;
                    center.h = a.bar.h;
                }
                bars.push((*root, center, true));
            }
            for (handle, r, cross) in bars {
                let key = handle.key;
                let hover = theme.hover;
                let mut grip = div()
                    .id(("split-grip", if cross { 0 } else { key as usize }))
                    .absolute()
                    .left(px(r.x))
                    .top(px(r.y))
                    .w(px(r.w))
                    .h(px(r.h))
                    .rounded_full()
                    .cursor(if cross {
                        CursorStyle::Crosshair
                    } else if handle.vertical {
                        CursorStyle::ResizeLeftRight
                    } else {
                        CursorStyle::ResizeUpDown
                    })
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(hover))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            this.open_menu(crate::MenuKind::Divider(key), ev.position, None, cx);
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            if ev.click_count >= 2 {
                                if let Some(g) = this.workspace.layout_mut().current_mut() {
                                    if cross {
                                        g.tree.equalize()
                                    } else {
                                        g.tree.set_ratio(key, 0.5);
                                    }
                                }
                                this.resizing = None;
                            } else {
                                this.resizing = Some(ResizeDrag::Split(handle, cross));
                            }
                            cx.notify();
                        }),
                    );
                if let Some(ResizeDrag::Split(h, c)) = self.resizing
                    && h.key == key
                    && c == cross
                {
                    let t = handle.fraction(r.x + r.w / 2., r.y + r.h / 2.);
                    let label = if cross {
                        format!(
                            "{:.0}% × {:.0}%",
                            t * 100.,
                            100. * if handle.vertical {
                                (r.y + r.h / 2.) / area_h
                            } else {
                                (r.x + r.w / 2.) / area_w
                            }
                        )
                    } else {
                        format!("{:.0}% · {:.0}%", t * 100., 100. - 100. * t)
                    };
                    grip = grip.flex().items_center().justify_center().child(
                        div()
                            .flex_none()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(theme.surface)
                            .text_color(theme.ink)
                            .text_xs()
                            .child(self.overlay_marker(6., theme.surface))
                            .child(label),
                    );
                }
                container = container.child(grip);
            }
        } else {
            let well = self.render_page_well(
                &active_id, false, true, area_w, area_h, m, theme, window, cx,
            );
            container = container.child(div().size_full().child(well));
        }

        // Sidebar edge resizer (desktop with visible sidebar)
        if !m.narrow && self.sidebar_open {
            container = container.child(
                div()
                    .id("sidebar-resizer")
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(3.0 - m.edge))
                    .w(px(m.edge))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _w, cx| {
                            if ev.click_count >= 2 {
                                this.saved_sidebar_width = None;
                                this.resizing = None;
                            } else {
                                this.resizing = Some(ResizeDrag::Sidebar);
                            }
                            cx.notify();
                        }),
                    ),
            );
        }

        container
    }

    #[allow(clippy::too_many_arguments)]
    fn render_page_well(
        &mut self,
        tab_id: &str,
        split: bool,
        focused: bool,
        pane_w: f32,
        pane_h: f32,
        m: &LayoutMetrics,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tab = self.workspace.tabs.get(tab_id).cloned();
        let radius = if m.compact_610 { 9.0 } else { 11.0 };
        let tab_id_owned = tab_id.to_string();

        let content = match tab {
            None => self.render_blank_page(theme, cx),
            Some(t)
                if self.extension_url(t.url())
                    || t.url() == "about:blank"
                    || t.url().starts_with("file://")
                    || t.url().starts_with("http://")
                    || t.url().starts_with("https://") =>
            {
                self.web_surface(&t.id, t.url(), radius, window, cx)
            }
            Some(t) => {
                let url = t.url().to_string();
                match icon_for(&url) {
                    SiteIcon::Site(Site::Forma) => {
                        self.render_forma(&t.id, &url, pane_w, pane_h, theme, cx)
                    }
                    SiteIcon::Site(site) => {
                        self.render_preview(&t.id, site, &url, pane_w, pane_h, theme, window, cx)
                    }
                    SiteIcon::Web => self.render_external_page(&url, theme, cx),
                }
            }
        };

        // WebView2 paints its own opaque surface. Leave its overlay cutouts
        // clear so the floating sidebar can show the same glass as the frame.
        let glass_underlay = self.frosted_frame && self.live.get(tab_id).is_some_and(|p| p.visible);
        let mut well = div()
            .id(SharedString::from(format!("page-well-{tab_id_owned}")))
            .child(
                self.drop_zone(crate::drag::Zone::Pane(
                    tab_id.to_owned(),
                    crate::split::Edge::Center,
                    self.workspace
                        .layout()
                        .group(tab_id)
                        .is_some_and(|g| g.tree.ids().len() == 4),
                )),
            )
            .relative()
            .size_full()
            .rounded(px(radius))
            // Keep the outer shadow independent of content clipping, including
            // when the content is an opaque WebView2 child window.
            .shadow(theme.page_shadow(split, focused && !self.notes.split_focused()))
            .when(
                split
                    && !self.notes.split_focused()
                    && (focused || self.pane_hover.as_deref() == Some(tab_id)),
                |d| {
                    let hot = self.pane_hover.as_deref() == Some(tab_id);
                    let tint: Hsla = rgb(if theme.is_dark() { 0x92b5ff } else { 0x2456cc }).into();
                    d.child(div().absolute().inset(px(-2.)).rounded(px(radius + 2.)).bg(
                        tint.opacity(if hot {
                            0.95
                        } else {
                            0.55 * self.motion.selection()
                        }),
                    ))
                },
            )
            .child(
                div()
                    .relative()
                    .size_full()
                    .rounded(px(radius))
                    .overflow_hidden()
                    .when(!glass_underlay, |d| d.bg(theme.surface))
                    .child(content),
            );

        if split && (!focused || self.notes.split_focused()) {
            let focus_id = tab_id_owned.clone();
            well = well.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _w, cx| {
                    this.activate_pane(&focus_id, cx);
                }),
            );
        }

        well.into_any_element()
    }

    fn render_blank_page(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let ink = theme.ink;
        let surface = theme.surface;
        let muted = theme.muted;
        let frame = theme.frame;

        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(24.0))
            .relative()
            .when(
                self.workspace.preferences.gumi && !self.gumi_preview(),
                |d| {
                    d.child(
                        div()
                            .absolute()
                            .inset_0()
                            .child(self.gumi_scene(crate::gumi_view::Home::Page)),
                    )
                },
            )
            .when(!self.workspace.is_private(), |d| d.child(mugi_mark(48.0, ink)))
            .when(self.workspace.is_private(), |d| {
                let accent = rgb(if theme.is_dark() { 0xc1b3ff } else { 0x5d42a0 }).into();
                d.child(
                    div().size(px(74.)).rounded_full().bg(frame)
                        .flex().items_center().justify_center()
                        .child(ui_icon("icons/ui/private.svg", 38., accent)),
                )
                .child(
                    div().text_size(px(23.)).font_weight(FontWeight::SEMIBOLD)
                        .child(tr("无痕浏览")),
                )
            })
            .child(
                div()
                    .id("blank-search-btn")
                    .w(px(360.0))
                    .max_w(relative(0.82))
                    .p(px(15.0))
                    .rounded(px(10.0))
                    .bg(frame)
                    .text_color(muted)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .hover(move |s| s.bg(ink).text_color(surface))
                    .child(ui_icon("icons/ui/search.svg", 18.0, muted))
                    .child(tr("搜索或输入网址"))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_command(CommandMode::New, None, window, cx);
                    })),
            )
            .when(self.workspace.is_private(), |d| {
                d.child(
                    div().max_w(relative(0.85)).text_center().text_size(px(13.))
                        .text_color(muted).line_height(px(23.))
                        .child(tr("关闭所有无痕窗口后，登录状态和网站数据会清除。\n浏览记录不会保存，下载的文件会保留。")),
                )
            })
            .into_any_element()
    }

    fn render_external_page(&self, url: &str, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let host = domain(url);
        let open_url = url.to_string();
        let ink = theme.ink;
        let surface = theme.surface;
        let muted = theme.muted;

        div()
            .size_full()
            .px(px(28.0))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .text_color(ink)
            .child(ui_icon("icons/ui/globe-2.svg", 32.0, ink))
            .child(
                div()
                    .mt(px(24.0))
                    .mb(px(10.0))
                    .text_size(px(30.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(host),
            )
            .child(
                div()
                    .text_color(muted)
                    .text_size(px(14.0))
                    .child(tr("此网页不在本地预览中。")),
            )
            .child(
                div()
                    .id("external-open-btn")
                    .mt(px(24.0))
                    .px(px(18.0))
                    .py(px(11.0))
                    .rounded(px(8.0))
                    .bg(ink)
                    .text_color(surface)
                    .text_size(px(14.0))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .hover(move |s| s.bg(muted))
                    .child(tr("在外部浏览器中打开"))
                    .child(ui_icon("icons/ui/arrow-up-right.svg", 17.0, surface))
                    .on_click(cx.listener(move |_this, _: &ClickEvent, _w, cx| {
                        cx.open_url(&open_url);
                    })),
            )
            .into_any_element()
    }

    fn render_forma(
        &mut self,
        tab_id: &str,
        url: &str,
        pane_w: f32,
        pane_h: f32,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = Url::parse(url)
            .ok()
            .map(|u| u.path().trim_matches('/').to_string())
            .unwrap_or_default();
        let info = match path.as_str() {
            "projects" | "studio" | "contact" => Some(path.as_str()),
            _ => None,
        };
        let index = PROJECTS.iter().position(|p| p.id == path).unwrap_or(0);
        if info.is_none() {
            self.forma_last_project = index;
        }
        let project = PROJECTS[index];
        let inverted = project.id == "vault";
        let aspect = pane_w / pane_h.max(1.0);

        let gutter = if pane_w <= 700.0 {
            (pane_w * 0.05).max(16.0)
        } else {
            (pane_w * 0.0445).clamp(26.0, 84.0)
        };
        let vertical = if pane_h <= 480.0 {
            (pane_h * 0.05).max(14.0)
        } else {
            (pane_h * 0.0435).clamp(22.0, 65.0)
        };

        let on_light: Hsla = rgb(0x191919).into();
        let on_dark: Hsla = rgb(0xffffff).into();
        let header_color = if info.is_some() {
            theme.ink
        } else if inverted {
            on_dark
        } else {
            on_light
        };

        let base = Site::Forma.url();
        let tid_logo = tab_id.to_string();
        let tid_proj = tab_id.to_string();
        let tid_studio = tab_id.to_string();
        let tid_contact = tab_id.to_string();
        let tid_close = tab_id.to_string();
        let last_idx = self.forma_last_project;

        let wordmark_sz = if pane_w <= 317.0 {
            21.0
        } else if pane_w <= 510.0 {
            24.0
        } else {
            (pane_w * 0.0312).clamp(28.0, 52.0)
        };
        let nav_sz = if pane_w <= 317.0 {
            11.0
        } else if pane_w <= 510.0 {
            12.0
        } else if pane_w <= 700.0 {
            13.0
        } else {
            (pane_w * 0.0127).clamp(14.0, 19.0)
        };
        let nav_gap = if pane_w <= 317.0 {
            (pane_w * 0.025).max(8.0)
        } else if pane_w <= 700.0 {
            (pane_w * 0.035).max(12.0)
        } else {
            (pane_w * 0.0324).clamp(25.0, 58.0)
        };

        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .bg(if info.is_some() {
                theme.surface
            } else {
                theme.frame
            })
            .text_color(if info.is_some() { theme.ink } else { on_light });

        // Full-bleed hero photograph + contrast scrim when gallery view is active
        if info.is_none() {
            let photo_src = if project.id == "sora" && aspect <= 0.8 {
                "photos/sora-vertical.webp".to_string()
            } else {
                photo_path(project.id)
            };

            let scrim = if project.id == "lake" {
                linear_gradient(
                    180.0,
                    linear_color_stop(gpui::hsla(0.0, 0.0, 1.0, 0.52), 0.0),
                    linear_color_stop(gpui::hsla(0.0, 0.0, 0.0, 0.0), 0.25),
                )
            } else if inverted {
                linear_gradient(
                    180.0,
                    linear_color_stop(gpui::hsla(0.0, 0.0, 0.0, 0.26), 0.0),
                    linear_color_stop(gpui::hsla(0.0, 0.0, 0.0, 0.0), 0.22),
                )
            } else {
                linear_gradient(
                    180.0,
                    linear_color_stop(gpui::hsla(0.0, 0.0, 1.0, 0.14), 0.0),
                    linear_color_stop(gpui::hsla(0.0, 0.0, 0.0, 0.0), 0.18),
                )
            };
            let bottom_scrim = linear_gradient(
                0.0,
                linear_color_stop(
                    gpui::hsla(0.0, 0.0, 0.0, if inverted { 0.62 } else { 0.56 }),
                    0.0,
                ),
                linear_color_stop(gpui::hsla(0.0, 0.0, 0.0, 0.0), 0.34),
            );

            root = root
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .child(img(photo_src).size_full().object_fit(ObjectFit::Cover)),
                )
                .child(div().absolute().inset_0().bg(scrim))
                .child(div().absolute().inset_0().bg(bottom_scrim));
        }

        // Header bar
        let header = div()
            .relative()
            .flex_none()
            .pt(px(vertical))
            .px(px(gutter))
            .flex()
            .items_center()
            .justify_between()
            .text_color(header_color)
            .child(
                div()
                    .id("forma-wordmark")
                    .flex()
                    .items_start()
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.64))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.navigate_tab(&tid_logo, base, cx);
                    }))
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(wordmark_sz))
                            .line_height(px(wordmark_sz))
                            .child("Forma"),
                    )
                    .child(
                        div()
                            .mt(px(wordmark_sz * 0.12))
                            .ml(px(2.0))
                            .text_size(px((wordmark_sz * 0.38).max(11.0)))
                            .font_weight(FontWeight::MEDIUM)
                            .child("®"),
                    ),
            )
            .when(info.is_none(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(nav_gap))
                        .text_size(px(nav_sz))
                        .font_weight(FontWeight::MEDIUM)
                        .child(
                            div()
                                .id("forma-nav-projects")
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.64))
                                .child("Projects")
                                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.navigate_tab(&tid_proj, &format!("{base}projects"), cx);
                                })),
                        )
                        .child(
                            div()
                                .id("forma-nav-studio")
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.64))
                                .child("Studio")
                                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.navigate_tab(&tid_studio, &format!("{base}studio"), cx);
                                })),
                        )
                        .child(
                            div()
                                .id("forma-nav-contact")
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.64))
                                .child("Contact")
                                .when(pane_w > 510.0, |c| {
                                    c.child(ui_icon(
                                        "icons/ui/arrow-up-right.svg",
                                        16.0,
                                        header_color,
                                    ))
                                })
                                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.navigate_tab(&tid_contact, &format!("{base}contact"), cx);
                                })),
                        ),
                )
            })
            .when(info.is_some(), |d| {
                let close_url = if last_idx == 0 {
                    base.to_string()
                } else {
                    format!("{base}{}", PROJECTS[last_idx].id)
                };
                d.child(
                    tool_button(
                        "forma-info-close",
                        34.0,
                        7.0,
                        theme.ink,
                        theme.ink,
                        theme.hover,
                        false,
                        false,
                    )
                    .child(ui_icon("icons/ui/x.svg", 22.0, theme.ink))
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _w, cx| {
                            this.navigate_tab(&tid_close, &close_url, cx);
                        },
                    )),
                )
            });

        root = root.child(header);

        if let Some(section) = info {
            let scroll_handle = self.scroll_for_page(tab_id);
            let mut info_body = div()
                .w_full()
                .pt(px((pane_h * 0.045).max(16.0)))
                .px(px(gutter))
                .pb(px((pane_h * 0.07).max(28.0)));

            match section {
                "projects" => {
                    let compact_list = pane_w <= 700.0;
                    let mut list = div().flex().flex_col().gap(px((pane_h * 0.027).max(14.0)));
                    for (i, p) in PROJECTS.iter().enumerate() {
                        let tid_item = tab_id.to_string();
                        let target_url = if i == 0 {
                            base.to_string()
                        } else {
                            format!("{base}{}", p.id)
                        };
                        let thumb_w = if compact_list {
                            (pane_w * 0.25).max(76.0)
                        } else {
                            (pane_w * 0.20).min(pane_h * 0.24).max(100.0)
                        };
                        let thumb_h = (thumb_w / 1.7).max(52.0);
                        let title_sz = (pane_w * 0.030).clamp(20.0, 48.0);
                        let meta_sz = (pane_w * 0.014).clamp(13.0, 19.0);

                        list = list.child(
                            div()
                                .id(SharedString::from(format!("forma-proj-{}", p.id)))
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(px((pane_w * 0.03).clamp(12.0, 32.0)))
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.65))
                                .child(
                                    div()
                                        .w(px(thumb_w))
                                        .h(px(thumb_h))
                                        .flex_none()
                                        .overflow_hidden()
                                        .child(
                                            img(photo_path(p.id))
                                                .size_full()
                                                .object_fit(ObjectFit::Cover),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(title_sz))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(p.title),
                                )
                                .when(!compact_list, |d| {
                                    d.child(
                                        div()
                                            .w(px((pane_w * 0.18).max(110.0)))
                                            .text_size(px(meta_sz))
                                            .text_color(theme.muted)
                                            .child(p.location),
                                    )
                                    .child(
                                        div()
                                            .w(px(56.0))
                                            .text_size(px(meta_sz))
                                            .text_color(theme.muted)
                                            .child(p.year),
                                    )
                                })
                                .child(ui_icon("icons/ui/arrow-up-right.svg", 20.0, theme.ink))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.navigate_tab(&tid_item, &target_url, cx);
                                })),
                        );
                    }
                    info_body = info_body.child(list);
                }
                "studio" => {
                    let tid_btn = tab_id.to_string();
                    let heading_sz = (pane_w * 0.042).clamp(26.0, 66.0);
                    let img_h = (pane_h * 0.44).clamp(180.0, 420.0);
                    info_body = info_body.child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .max_w(px(900.0))
                                    .text_size(px(heading_sz))
                                    .line_height(px(heading_sz * 1.1))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child("Forma is an architecture studio in Tokyo working with landscape, light and the passage of time."),
                            )
                            .child(
                                div()
                                    .mt(px((pane_h * 0.055).max(20.0)))
                                    .w_full()
                                    .h(px(img_h))
                                    .overflow_hidden()
                                    .child(img("photos/shore.webp").size_full().object_fit(ObjectFit::Cover)),
                            )
                            .child(
                                div()
                                    .id("forma-studio-projects")
                                    .mt(px(28.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .text_size(px(18.0))
                                    .cursor_pointer()
                                    .hover(|s| s.opacity(0.6))
                                    .child("Selected projects")
                                    .child(ui_icon("icons/ui/arrow-right.svg", 18.0, theme.ink))
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                        this.navigate_tab(&tid_btn, &format!("{base}projects"), cx);
                                    })),
                            ),
                    );
                }
                _ => {
                    // contact
                    let tid_back = tab_id.to_string();
                    let heading_sz = (pane_w * 0.042).clamp(28.0, 66.0);
                    let email_sz = (pane_w * 0.032).clamp(21.0, 42.0);
                    info_body = info_body.child(
                        div()
                            .mt(px((pane_h * 0.08).max(24.0)))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(heading_sz))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child("Contact"),
                            )
                            .child(
                                div()
                                    .id("forma-copy-email")
                                    .mt(px(28.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .text_size(px(email_sz))
                                    .cursor_pointer()
                                    .hover(|s| s.opacity(0.6))
                                    .child("studio@forma.studio")
                                    .child(ui_icon(
                                        if self.copied.as_ref().is_some_and(|(value, _)| {
                                            value == "studio@forma.studio"
                                        }) {
                                            "icons/ui/check.svg"
                                        } else {
                                            "icons/ui/copy.svg"
                                        },
                                        20.0,
                                        theme.ink,
                                    ))
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.copy_text("studio@forma.studio", cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("forma-back-work")
                                    .mt(px(28.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .text_size(px(18.0))
                                    .cursor_pointer()
                                    .hover(|s| s.opacity(0.6))
                                    .child(ui_icon("icons/ui/arrow-left.svg", 18.0, theme.ink))
                                    .child("Back to work")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                        this.navigate_tab(&tid_back, base, cx);
                                    })),
                            ),
                    );
                }
            }

            root = root.child(
                div()
                    .id(SharedString::from(format!("forma-info-scroll-{tab_id}")))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&scroll_handle)
                    .child(info_body),
            );
        } else {
            // Gallery footer: title + location/year + counter + prev/next arrows
            let title_sz = if pane_h <= 480.0 {
                31.0
            } else if pane_w <= 510.0 {
                (pane_w * 0.092).clamp(30.0, 42.0)
            } else {
                (pane_w * 0.0465).clamp(38.0, 82.0)
            };
            let sub_sz = (pane_w * 0.0126).clamp(13.0, 19.0);
            let counter_sz = (pane_w * 0.012).clamp(13.0, 18.0);
            let stack_footer = pane_w <= 510.0;

            let prev_idx = (index + PROJECTS.len() - 1) % PROJECTS.len();
            let next_idx = (index + 1) % PROJECTS.len();
            let prev_url = if prev_idx == 0 {
                base.to_string()
            } else {
                format!("{base}{}", PROJECTS[prev_idx].id)
            };
            let next_url = if next_idx == 0 {
                base.to_string()
            } else {
                format!("{base}{}", PROJECTS[next_idx].id)
            };
            let tid_counter = tab_id.to_string();
            let tid_prev = tab_id.to_string();
            let tid_next = tab_id.to_string();

            let footer = div()
                .relative()
                .flex_none()
                .px(px(gutter))
                .pb(px(vertical * 1.23))
                .text_color(on_dark)
                .flex()
                .when(stack_footer, |d| d.flex_col().items_start().gap(px(20.0)))
                .when(!stack_footer, |d| d.items_end().justify_between())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(title_sz))
                                .line_height(px(title_sz * 1.09))
                                .font_weight(FontWeight::MEDIUM)
                                .child(project.title),
                        )
                        .child(
                            div()
                                .mt(px(if pane_h <= 480.0 {
                                    4.0
                                } else {
                                    (pane_h * 0.015).clamp(10.0, 18.0)
                                }))
                                .flex()
                                .items_center()
                                .gap(px(sub_sz * 1.45))
                                .text_size(px(sub_sz))
                                .child(project.location)
                                .child(project.year),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .when(stack_footer, |d| d.w_full())
                        .gap(px((pane_w * 0.0124).clamp(10.0, 22.0)))
                        .child(
                            div()
                                .id("forma-counter")
                                .when(stack_footer, |d| d.mr_auto())
                                .when(!stack_footer, |d| {
                                    d.mr(px(if pane_w <= 700.0 { 4.0 } else { 22.0 }))
                                })
                                .h(px(38.0))
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .text_size(px(counter_sz))
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.64))
                                .child(format!("{:02}", index + 1))
                                .child(div().opacity(0.6).child("/"))
                                .child(format!("{:02}", PROJECTS.len()))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.navigate_tab(&tid_counter, &format!("{base}projects"), cx);
                                })),
                        )
                        .child(
                            div()
                                .id("forma-slide-prev")
                                .w(px(41.0))
                                .h(px(38.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.7))
                                .child(ui_icon("icons/ui/slide-left.svg", 28.0, on_dark))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.navigate_tab(&tid_prev, &prev_url, cx);
                                })),
                        )
                        .child(
                            div()
                                .id("forma-slide-next")
                                .w(px(41.0))
                                .h(px(38.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.7))
                                .child(ui_icon("icons/ui/slide-right.svg", 28.0, on_dark))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.navigate_tab(&tid_next, &next_url, cx);
                                })),
                        ),
                );

            root = root.child(footer);
        }

        root.into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_preview(
        &mut self,
        tab_id: &str,
        site: Site,
        url: &str,
        pane_w: f32,
        pane_h: f32,
        theme: &Theme,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scroll_handle = self.scroll_for_page(tab_id);
        let inset = (pane_w * 0.04).clamp(20.0, 66.0);
        let head_py = (pane_h * 0.033).clamp(18.0, 52.0);
        let home_url = site.url();
        let header_title = match site {
            Site::Wikipedia => tr("维基百科"),
            Site::Medium => "Medium",
            _ => site.title(),
        };
        let show_back = url != home_url;
        let tid_home = tab_id.to_string();
        let open_ext_url = url.to_string();
        let ink = theme.ink;
        let hover_bg = theme.hover;

        let header = div()
            .w_full()
            .py(px(head_py))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .id(SharedString::from(format!("preview-home-{tab_id}")))
                    .flex()
                    .items_center()
                    .gap(px(11.0))
                    .cursor_pointer()
                    .text_size(px(20.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .hover(|s| s.opacity(0.65))
                    .when(show_back, |d| {
                        d.child(ui_icon("icons/ui/arrow-left.svg", 19.0, ink))
                    })
                    .child(site_mark(SiteIcon::Site(site), 23.0, ink))
                    .child(header_title)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.navigate_tab(&tid_home, home_url, cx);
                    })),
            )
            .child(
                tool_button(
                    SharedString::from(format!("preview-ext-{tab_id}")),
                    32.0,
                    7.0,
                    ink,
                    ink,
                    hover_bg,
                    false,
                    false,
                )
                .child(ui_icon("icons/ui/arrow-up-right.svg", 19.0, ink))
                .on_click(cx.listener(move |_this, _: &ClickEvent, _w, cx| {
                    cx.open_url(&open_ext_url);
                })),
            );

        let body = if let Some((col_title, photos)) = collection_for(site) {
            self.render_collection(
                tab_id, site, url, col_title, photos, pane_w, pane_h, theme, cx,
            )
        } else {
            match site {
                Site::Wikipedia | Site::Medium => self.render_article(site, pane_w, pane_h, theme),
                Site::Gmail | Site::Github => {
                    self.render_documents(tab_id, site, url, pane_w, pane_h, theme, cx)
                }
                Site::Linear => self.render_issues(pane_w, pane_h, theme, cx),
                Site::Notion => self.render_notes(pane_w, pane_h, theme),
                Site::Openai => self.render_chat(pane_w, pane_h, theme, cx),
                Site::Google => self.render_search_results(tab_id, url, pane_w, pane_h, theme, cx),
                _ => div().into_any_element(),
            }
        };

        div()
            .id(SharedString::from(format!("preview-scroll-{tab_id}")))
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&scroll_handle)
            .text_color(theme.ink)
            .child(
                div()
                    .w_full()
                    .px(px(inset))
                    .pb(px((pane_h * 0.06).max(28.0)))
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(body),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_collection(
        &self,
        tab_id: &str,
        site: Site,
        url: &str,
        title: &'static str,
        photos: &'static [&'static str],
        pane_w: f32,
        pane_h: f32,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = query_param(url, "photo");
        if let Some(sel_id) = selected.as_deref() {
            if let Some(photo_item) = PHOTOGRAPHS.iter().find(|p| p.id == sel_id) {
                let current_idx = photos.iter().position(|p| *p == sel_id).unwrap_or(0);
                let prev_photo = photos[(current_idx + photos.len() - 1) % photos.len()];
                let next_photo = photos[(current_idx + 1) % photos.len()];
                let prev_url = format!("{}?photo={prev_photo}", site.url());
                let next_url = format!("{}?photo={next_photo}", site.url());
                let tid_prev = tab_id.to_string();
                let tid_next = tab_id.to_string();
                let viewer_h = (pane_h * 0.80 - 110.0).max(220.0);
                let ink = theme.ink;
                let hover_bg = theme.hover;

                return div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .h(px(viewer_h))
                            .bg(theme.frame)
                            .rounded(px(6.0))
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                img(photo_path(photo_item.id))
                                    .size_full()
                                    .object_fit(ObjectFit::Contain),
                            ),
                    )
                    .child(
                        div()
                            .py(px(14.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(photo_item.title),
                            )
                            .child(
                                tool_button(
                                    "viewer-prev",
                                    32.0,
                                    7.0,
                                    ink,
                                    ink,
                                    hover_bg,
                                    false,
                                    false,
                                )
                                .child(ui_icon("icons/ui/arrow-left.svg", 19.0, ink))
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _w, cx| {
                                        this.navigate_tab(&tid_prev, &prev_url, cx);
                                    },
                                )),
                            )
                            .child(
                                tool_button(
                                    "viewer-next",
                                    32.0,
                                    7.0,
                                    ink,
                                    ink,
                                    hover_bg,
                                    false,
                                    false,
                                )
                                .child(ui_icon("icons/ui/arrow-right.svg", 19.0, ink))
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _w, cx| {
                                        this.navigate_tab(&tid_next, &next_url, cx);
                                    },
                                )),
                            ),
                    )
                    .into_any_element();
            }
        }

        let has_search = matches!(site, Site::Unsplash | Site::Pinterest);
        let query = if has_search {
            self.collection_query.trim().to_lowercase()
        } else {
            String::new()
        };
        let filtered: Vec<&'static str> = photos
            .iter()
            .copied()
            .filter(|id| {
                if query.is_empty() {
                    return true;
                }
                PHOTOGRAPHS
                    .iter()
                    .find(|p| p.id == *id)
                    .map(|p| {
                        format!("{} {}", p.title, p.tags)
                            .to_lowercase()
                            .contains(&query)
                    })
                    .unwrap_or(false)
            })
            .collect();

        let h1_sz = (pane_w * 0.042).clamp(30.0, 58.0);
        let two_col_wide = matches!(site, Site::Figma | Site::Awwwards | Site::Framer);
        let cols = if pane_w <= 420.0 {
            1
        } else if two_col_wide || pane_w <= 740.0 {
            2
        } else {
            3
        };
        let gap = if pane_w <= 740.0 {
            10.0
        } else {
            (pane_w * 0.0165).clamp(12.0, 22.0)
        };

        let mut root = div().flex().flex_col().child(
            div()
                .my(px((pane_h * 0.035).clamp(14.0, 32.0)))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(16.0))
                .child(
                    div()
                        .text_size(px(h1_sz))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(h1_sz * 1.14))
                        .child(title),
                )
                .when(has_search, |d| {
                    d.child(
                        div()
                            .h(px(44.0))
                            .w(px(340.0_f32.min((pane_w - 60.0).max(180.0))))
                            .px(px(15.0))
                            .rounded(px(9.0))
                            .bg(theme.frame)
                            .flex()
                            .items_center()
                            .gap(px(11.0))
                            .child(ui_icon("icons/ui/search.svg", 18.0, theme.muted))
                            .child(self.collection_search_input.clone()),
                    )
                }),
        );

        if filtered.is_empty() {
            root = root.child(
                div()
                    .my(px((pane_h * 0.1).max(32.0)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .text_color(theme.muted)
                    .child(tr("未找到匹配的图片。"))
                    .child(
                        div()
                            .id("clear-collection-search")
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .cursor_pointer()
                            .child(tr("清除搜索"))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.collection_query.clear();
                                this.collection_search_input
                                    .update(cx, |input, cx| input.clear(window, cx));
                                cx.notify();
                            })),
                    ),
            );
        } else {
            let card_h = if two_col_wide {
                ((pane_w / cols as f32) * 0.54).clamp(150.0, 290.0)
            } else {
                ((pane_w / cols as f32) * 0.68).clamp(150.0, 260.0)
            };
            let mut rows_el = div().flex().flex_col().gap(px(gap));
            for chunk in filtered.chunks(cols) {
                let mut row = div().w_full().flex().gap(px(gap));
                for &photo_id in chunk {
                    let name = PHOTOGRAPHS
                        .iter()
                        .find(|p| p.id == photo_id)
                        .map(|p| p.title)
                        .unwrap_or(photo_id);
                    let label = if site == Site::Awwwards && photo_id == "sora" {
                        "Forma® Studio"
                    } else {
                        name
                    };
                    let target_url = if site == Site::Awwwards && photo_id == "sora" {
                        Site::Forma.url().to_string()
                    } else {
                        format!("{}?photo={photo_id}", site.url())
                    };
                    let tid_card = tab_id.to_string();
                    row = row.child(
                        div()
                            .id(SharedString::from(format!("col-{tab_id}-{photo_id}")))
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.92))
                            .child(
                                div()
                                    .w_full()
                                    .h(px(card_h))
                                    .rounded(px(4.0))
                                    .overflow_hidden()
                                    .bg(theme.frame)
                                    .child(
                                        img(photo_path(photo_id))
                                            .size_full()
                                            .object_fit(ObjectFit::Cover),
                                    ),
                            )
                            .when(!has_search, |d| {
                                d.child(
                                    div()
                                        .py(px(10.0))
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(label),
                                )
                            })
                            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                this.navigate_tab(&tid_card, &target_url, cx);
                            })),
                    );
                }
                for _ in chunk.len()..cols {
                    row = row.child(div().flex_1().min_w_0());
                }
                rows_el = rows_el.child(row);
            }
            root = root.child(rows_el);
        }

        root.into_any_element()
    }

    fn render_article(&self, site: Site, pane_w: f32, pane_h: f32, theme: &Theme) -> AnyElement {
        let mt = (pane_h * 0.06).clamp(18.0, 48.0);
        if site == Site::Wikipedia {
            let h1_sz = (pane_w * 0.042).clamp(30.0, 56.0);
            let body_sz = (pane_w * 0.016).clamp(15.0, 19.0);
            return div()
                .w_full()
                .flex()
                .justify_center()
                .child(
                    div()
                        .w_full()
                        .max_w(px(710.0))
                        .mt(px(mt))
                        .flex()
                        .flex_col()
                        .gap(px(16.0))
                        .text_size(px(body_sz))
                        .line_height(px(body_sz * 1.75))
                        .child(
                            div()
                                .text_size(px(h1_sz))
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(px(h1_sz * 1.15))
                                .mb(px(12.0))
                                .child("安藤忠雄"),
                        )
                        .child("安藤忠雄（Tadao Ando，1941 年 9 月 13 日生）是日本建筑师，出生于大阪府大阪市。其建筑以清水混凝土、几何形体以及对自然光线的运用著称。1995 年，他获得普利兹克建筑奖。")
                        .child(
                            div()
                                .mt(px(12.0))
                                .text_size(px(body_sz * 1.25))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("生平"),
                        )
                        .child("安藤没有接受过正规的建筑学教育。青年时期，他前往日本各地，随后游历欧洲、美国和非洲，通过实地考察和绘制草图自学建筑。1969 年，他在大阪成立了安藤忠雄建筑研究所。")
                        .child(
                            div()
                                .mt(px(12.0))
                                .text_size(px(body_sz * 1.25))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("建筑作品"),
                        )
                        .child("1976 年落成的住吉的长屋位于大阪一处狭窄的住宅区。安藤把纵深的基地分成三段，中央为露天庭院。居住者在前后房间之间行走时，必须经过这个直接接触自然的空间。")
                        .child("其他代表作品包括光之教堂、六甲集合住宅、地中美术馆和上海保利大剧院。"),
                )
                .into_any_element();
        }

        // Medium editorial
        let h1_sz = (pane_w * 0.05).clamp(38.0, 68.0);
        let body_sz = (pane_w * 0.02).clamp(18.0, 23.0);
        div()
            .w_full()
            .flex()
            .justify_center()
            .child(
                div()
                    .w_full()
                    .max_w(px(710.0))
                    .mt(px(mt))
                    .font_family(FONT_SERIF)
                    .flex()
                    .flex_col()
                    .gap(px(18.0))
                    .text_size(px(body_sz))
                    .line_height(px(body_sz * 1.55))
                    .child(
                        div()
                            .text_size(px(h1_sz))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(h1_sz * 1.12))
                            .mb(px(10.0))
                            .child("Architecture & Light"),
                    )
                    .child("The first thing I noticed was the sound of water. A few steps further into the courtyard, a narrow strip of sky opened above a long concrete wall.")
                    .child(
                        div()
                            .my(px(16.0))
                            .w_full()
                            .h(px((pane_h * 0.42).clamp(200.0, 380.0)))
                            .bg(theme.frame)
                            .overflow_hidden()
                            .child(img("photos/court.webp").size_full().object_fit(ObjectFit::Cover)),
                    )
                    .child("At noon the tree draws a second, darker tree onto the plaster. The shadow stretches across the steps, breaks into fine lines in the pool, and disappears under the entrance.")
                    .child("I came back just before closing. With the sun behind the wall, the room had changed shape again."),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_documents(
        &self,
        tab_id: &str,
        site: Site,
        url: &str,
        pane_w: f32,
        pane_h: f32,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_mail = site == Site::Gmail;
        let mt = (pane_h * 0.06).clamp(18.0, 48.0);
        let h1_sz = (pane_w * 0.042).clamp(28.0, 56.0);
        let body_sz = (pane_w * 0.016).clamp(15.0, 19.0);
        let selected_idx = query_param(url, "id").and_then(|s| s.parse::<usize>().ok());

        if let Some(idx) = selected_idx {
            if is_mail {
                if let Some((sender, subject, body, attach)) = MAIL_MESSAGES.get(idx) {
                    return div()
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .w_full()
                                .max_w(px(710.0))
                                .mt(px(mt))
                                .flex()
                                .flex_col()
                                .gap(px(14.0))
                                .child(
                                    div()
                                        .text_size(px(h1_sz))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .line_height(px(h1_sz * 1.15))
                                        .child(*subject),
                                )
                                .child(
                                    div()
                                        .text_size(px(body_sz * 1.15))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.muted)
                                        .child(*sender),
                                )
                                .child(
                                    div()
                                        .text_size(px(body_sz))
                                        .line_height(px(body_sz * 1.75))
                                        .child(*body),
                                )
                                .child(
                                    div()
                                        .mt(px(16.0))
                                        .w_full()
                                        .h(px((pane_h * 0.42).clamp(200.0, 380.0)))
                                        .overflow_hidden()
                                        .bg(theme.frame)
                                        .child(
                                            img(photo_path(attach))
                                                .size_full()
                                                .object_fit(ObjectFit::Cover),
                                        ),
                                ),
                        )
                        .into_any_element();
                }
            } else if let Some((repo, _sub, _stars, readme, target_site)) = GITHUB_REPOS.get(idx) {
                let tid_link = tab_id.to_string();
                let target_url = target_site.url().to_string();
                let ink = theme.ink;
                let surface = theme.surface;
                let muted = theme.muted;
                return div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(710.0))
                            .mt(px(mt))
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .child(
                                div()
                                    .text_size(px(h1_sz))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(*repo),
                            )
                            .child(
                                div()
                                    .text_size(px(body_sz * 1.15))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(muted)
                                    .child("README.md"),
                            )
                            .child(
                                div()
                                    .text_size(px(body_sz))
                                    .line_height(px(body_sz * 1.75))
                                    .child(*readme),
                            )
                            .child(
                                div()
                                    .id("repo-view-project")
                                    .mt(px(16.0))
                                    .w(px(150.0))
                                    .px(px(18.0))
                                    .py(px(11.0))
                                    .rounded(px(8.0))
                                    .bg(ink)
                                    .text_color(surface)
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(7.0))
                                    .hover(move |s| s.bg(muted))
                                    .child("View project")
                                    .child(ui_icon("icons/ui/arrow-up-right.svg", 16.0, surface))
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                        this.navigate_tab(&tid_link, &target_url, cx);
                                    })),
                            ),
                    )
                    .into_any_element();
            }
        }

        // List view
        let frame = theme.frame;
        let muted = theme.muted;
        let ink = theme.ink;
        let mut list = div()
            .w_full()
            .max_w(px(850.0))
            .mt(px(mt))
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(h1_sz))
                    .font_weight(FontWeight::SEMIBOLD)
                    .mb(px(24.0))
                    .child(if is_mail {
                        tr("收件箱")
                    } else {
                        "Repositories"
                    }),
            );

        if is_mail {
            for (i, (sender, subject, _, _)) in MAIL_MESSAGES.iter().enumerate() {
                let tid_row = tab_id.to_string();
                let row_url = format!("{}?id={i}", site.url());
                list = list.child(
                    div()
                        .id(SharedString::from(format!("mail-row-{tab_id}-{i}")))
                        .w_full()
                        .p(px(14.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .gap(px(18.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(frame))
                        .child(ui_icon("icons/ui/star.svg", 16.0, ink))
                        .child(
                            div()
                                .min_w(px(if pane_w <= 740.0 { 90.0 } else { 135.0 }))
                                .flex_none()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(15.0))
                                .child(*sender),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(14.0))
                                .text_color(muted)
                                .child(*subject),
                        )
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.navigate_tab(&tid_row, &row_url, cx);
                        })),
                );
            }
        } else {
            for (i, (name, desc, stars, _, _)) in GITHUB_REPOS.iter().enumerate() {
                let tid_row = tab_id.to_string();
                let row_url = format!("{}?id={i}", site.url());
                list = list.child(
                    div()
                        .id(SharedString::from(format!("repo-row-{tab_id}-{i}")))
                        .w_full()
                        .p(px(14.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .gap(px(18.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(frame))
                        .child(ui_icon("icons/ui/git-fork.svg", 16.0, ink))
                        .child(
                            div()
                                .min_w(px(if pane_w <= 740.0 { 90.0 } else { 135.0 }))
                                .flex_none()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(15.0))
                                .child(*name),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(14.0))
                                .text_color(muted)
                                .child(*desc),
                        )
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(14.0))
                                .child(ui_icon("icons/ui/star.svg", 15.0, muted))
                                .child(*stars),
                        )
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.navigate_tab(&tid_row, &row_url, cx);
                        })),
                );
            }
        }

        div()
            .w_full()
            .flex()
            .justify_center()
            .child(list)
            .into_any_element()
    }

    fn render_issues(
        &self,
        pane_w: f32,
        pane_h: f32,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mt = (pane_h * 0.06).clamp(18.0, 48.0);
        let h1_sz = (pane_w * 0.042).clamp(28.0, 56.0);
        let frame = theme.frame;
        let muted = theme.muted;
        let ink = theme.ink;

        let mut list = div()
            .w_full()
            .max_w(px(850.0))
            .mt(px(mt))
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(h1_sz))
                    .font_weight(FontWeight::SEMIBOLD)
                    .mb(px(24.0))
                    .child("Forma Studio"),
            );

        for (i, task) in LINEAR_TASKS.iter().enumerate() {
            let done = self.linear_tasks[i];
            let row_color = if done { muted } else { ink };
            let icon_path = if done {
                "icons/ui/check.svg"
            } else {
                "icons/ui/circle.svg"
            };
            list = list.child(
                div()
                    .id(SharedString::from(format!("linear-issue-{i}")))
                    .w_full()
                    .p(px(14.0))
                    .rounded(px(8.0))
                    .flex()
                    .items_center()
                    .gap(px(18.0))
                    .cursor_pointer()
                    .text_color(row_color)
                    .hover(move |s| s.bg(frame))
                    .child(ui_icon(icon_path, 17.0, row_color))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(muted)
                            .child(format!("FS-{}", 23 + i)),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(px(15.0))
                            .child(*task),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.linear_tasks[i] = !this.linear_tasks[i];
                        cx.notify();
                    })),
            );
        }

        div()
            .w_full()
            .flex()
            .justify_center()
            .child(list)
            .into_any_element()
    }

    fn render_notes(&self, pane_w: f32, pane_h: f32, theme: &Theme) -> AnyElement {
        let h1_sz = (pane_w * 0.042).clamp(28.0, 54.0);
        let banner_h = (pane_h * 0.24).clamp(110.0, 220.0);
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .h(px(banner_h))
                    .rounded(px(6.0))
                    .overflow_hidden()
                    .bg(theme.frame)
                    .child(
                        img("photos/mountain.webp")
                            .size_full()
                            .object_fit(ObjectFit::Cover),
                    ),
            )
            .child(
                div().w_full().flex().justify_center().child(
                    div()
                        .w_full()
                        .max_w(px(710.0))
                        .mt(px((pane_h * 0.05).clamp(18.0, 42.0)))
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .child(
                            div()
                                .text_size(px(h1_sz))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(tr("工作笔记")),
                        )
                        .child(
                            div()
                                .text_size(px(16.0))
                                .line_height(px(28.0))
                                .child("Sora House"),
                        )
                        .child(
                            div()
                                .text_size(px(16.0))
                                .line_height(px(28.0))
                                .child("山间的雾散去后，海面和天空几乎是同一种灰色。"),
                        )
                        .child(
                            div()
                                .mt(px(8.0))
                                .text_size(px(16.0))
                                .font_weight(FontWeight::MEDIUM)
                                .child("下次拍摄"),
                        )
                        .child(
                            div()
                                .text_size(px(16.0))
                                .line_height(px(28.0))
                                .text_color(theme.muted)
                                .child("清晨的露台、檐下的阴影、松树在玻璃上的倒影。"),
                        )
                        .child(
                            div()
                                .mt(px(14.0))
                                .p(px(12.0))
                                .rounded(px(9.0))
                                .bg(theme.frame)
                                .child(self.notion_note_input.clone()),
                        ),
                ),
            )
            .into_any_element()
    }

    fn render_chat(
        &self,
        pane_w: f32,
        pane_h: f32,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mt = (pane_h * 0.06).clamp(18.0, 48.0);
        let body_sz = (pane_w * 0.016).clamp(15.0, 18.0);
        let has_prompt = !self.chat_input.read(cx).value().trim().is_empty();
        let ink = theme.ink;
        let surface = theme.surface;
        let muted = theme.muted;

        div()
            .w_full()
            .flex()
            .justify_center()
            .child(
                div()
                    .w_full()
                    .max_w(px(710.0))
                    .mt(px(mt))
                    .flex()
                    .flex_col()
                    .gap(px(18.0))
                    .child(
                        div().w_full().flex().justify_end().child(
                            div()
                                .max_w(relative(0.80))
                                .px(px(18.0))
                                .py(px(10.0))
                                .rounded(px(12.0))
                                .bg(theme.frame)
                                .text_size(px(16.0))
                                .child("拍摄海边的建筑，适合选在什么时候？"),
                        ),
                    )
                    .child(site_mark(SiteIcon::Site(Site::Openai), 24.0, ink))
                    .child(
                        div()
                            .text_size(px(body_sz))
                            .line_height(px(body_sz * 1.75))
                            .child("如果想同时保留天空和建筑表面的细节，可以选在日出后一小时。海雾还没散尽时，远处的山会淡成几层灰色，建筑的轮廓也会更清晰。"),
                    )
                    .child(
                        div()
                            .text_size(px(body_sz))
                            .line_height(px(body_sz * 1.75))
                            .child("傍晚则适合拍室内亮灯的场景。日落后等十几分钟，让天光和室内的亮度接近，再从露台外侧取景。"),
                    )
                    .child(
                        div()
                            .mt(px((pane_h * 0.05).max(20.0)))
                            .h(px(56.0))
                            .px(px(15.0))
                            .rounded(px(9.0))
                            .bg(theme.frame)
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(self.chat_input.clone())
                            .child({
                                let mut send_btn = div()
                                    .id("chat-send-btn")
                                    .flex_none()
                                    .w(px(34.0))
                                    .h(px(34.0))
                                    .rounded(px(7.0))
                                    .bg(ink)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(ui_icon("icons/ui/arrow-up-right.svg", 18.0, surface));
                                if has_prompt {
                                    send_btn = send_btn
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(muted))
                                        .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                            let prompt = this.chat_input.read(cx).value().trim().to_string();
                                            if !prompt.is_empty() {
                                                let mut target = Url::parse("https://chatgpt.com/").expect("static url");
                                                target.query_pairs_mut().append_pair("q", &prompt);
                                                cx.open_url(target.as_str());
                                            }
                                        }));
                                } else {
                                    send_btn = send_btn.opacity(0.28);
                                }
                                send_btn
                            }),
                    ),
            )
            .into_any_element()
    }

    fn render_search_results(
        &self,
        tab_id: &str,
        url: &str,
        pane_w: f32,
        pane_h: f32,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let query = query_param(url, "q").unwrap_or_default();
        let matches: Vec<Site> = matching_sites(&query)
            .into_iter()
            .filter(|s| *s != Site::Google)
            .collect();
        let q_lower = query.to_lowercase();
        let photos: Vec<_> = if query.is_empty() {
            Vec::new()
        } else {
            PHOTOGRAPHS
                .iter()
                .filter(|p| {
                    format!("{} {}", p.title, p.tags)
                        .to_lowercase()
                        .contains(&q_lower)
                })
                .collect()
        };

        let mt = (pane_h * 0.05).clamp(18.0, 42.0);
        let frame = theme.frame;
        let muted = theme.muted;
        let ink = theme.ink;
        let surface = theme.surface;
        let tid_form = tab_id.to_string();
        let ext_url = url.to_string();

        let mut body = div()
            .w_full()
            .max_w(px(710.0))
            .mt(px(mt))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(56.0))
                    .px(px(15.0))
                    .rounded(px(9.0))
                    .bg(frame)
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(self.google_search_input.clone())
                    .child(
                        tool_button(
                            "google-submit-btn",
                            34.0,
                            7.0,
                            muted,
                            ink,
                            theme.hover,
                            false,
                            false,
                        )
                        .child(ui_icon("icons/ui/search.svg", 18.0, muted))
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _w, cx| {
                                let term =
                                    this.google_search_input.read(cx).value().trim().to_string();
                                if !term.is_empty() {
                                    this.navigate_tab(&tid_form, &search_url(&term), cx);
                                }
                            },
                        )),
                    ),
            )
            .child(
                div()
                    .mt(px(25.0))
                    .mb(px(10.0))
                    .text_size(px(14.0))
                    .text_color(muted)
                    .child(if matches.is_empty() && photos.is_empty() {
                        tr("本地预览中没有匹配项")
                    } else {
                        tr("本地预览")
                    }),
            );

        for site in matches {
            let tid_s = tab_id.to_string();
            body = body.child(
                div()
                    .id(SharedString::from(format!("search-site-{tab_id}-{site:?}")))
                    .w_full()
                    .p(px(10.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .gap(px(11.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(frame))
                    .child(site_mark(SiteIcon::Site(site), 21.0, ink))
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(FontWeight::MEDIUM)
                            .child(site.title()),
                    )
                    .when(pane_w > 420.0, |d| {
                        d.child(
                            div()
                                .text_size(px(12.0))
                                .text_color(muted)
                                .child(domain(site.url())),
                        )
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.navigate_tab(&tid_s, site.url(), cx);
                    })),
            );
        }

        for p in photos {
            let tid_p = tab_id.to_string();
            let photo_url = format!("{}?photo={}", Site::Unsplash.url(), p.id);
            body = body.child(
                div()
                    .id(SharedString::from(format!(
                        "search-photo-{tab_id}-{}",
                        p.id
                    )))
                    .w_full()
                    .p(px(10.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .gap(px(11.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(frame))
                    .child(
                        div()
                            .w(px(72.0))
                            .h(px(52.0))
                            .flex_none()
                            .rounded(px(4.0))
                            .overflow_hidden()
                            .child(
                                img(photo_path(p.id))
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(FontWeight::MEDIUM)
                            .child(p.title),
                    )
                    .when(pane_w > 420.0, |d| {
                        d.child(
                            div()
                                .text_size(px(12.0))
                                .text_color(muted)
                                .child("Unsplash"),
                        )
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.navigate_tab(&tid_p, &photo_url, cx);
                    })),
            );
        }

        if !query.is_empty() {
            body = body.child(
                div()
                    .id("google-ext-link")
                    .mt(px(24.0))
                    .px(px(18.0))
                    .py(px(11.0))
                    .rounded(px(8.0))
                    .bg(ink)
                    .text_color(surface)
                    .text_size(px(14.0))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .w(px(260.0))
                    .hover(move |s| s.bg(muted))
                    .child(
                        div()
                            .truncate()
                            .child(trf!("使用 Google 搜索“{query}”", query = query)),
                    )
                    .child(ui_icon("icons/ui/arrow-up-right.svg", 17.0, surface))
                    .on_click(cx.listener(move |_this, _: &ClickEvent, _w, cx| {
                        cx.open_url(&ext_url);
                    })),
            );
        }

        div()
            .w_full()
            .flex()
            .justify_center()
            .child(body)
            .into_any_element()
    }
}
