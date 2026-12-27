use crate::i18n::tr;
use gpui::{
    App, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, Point, SharedString, Window,
    WindowControlArea, div, prelude::*, px,
};

use crate::MugiApp;
use crate::components::{mugi_mark, tool_button, ui_icon};
use crate::sites::domain;
use crate::theme::{LayoutMetrics, Theme};
use crate::workspace::ToolbarMode;
use crate::{CommandMode, MenuKind, Panel};

// GPUI maps Drag to HTCAPTION for the entire hitbox, including any children.
// Only empty space may participate in native non-client hit testing.
pub(crate) fn drag_spacer() -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .window_control_area(WindowControlArea::Drag)
}

impl MugiApp {
    pub(crate) fn split_button(
        &self,
        sidebar: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (id, size, icon_size) = if sidebar {
            ("side-split-btn", 28., 16.5)
        } else {
            ("top-split-view", 32., 18.5)
        };
        let active = self.workspace.active_tab();
        let split = self.workspace.layout().current_group().is_some();
        let offered = self.motion.split_offered();
        let over = offered && self.drag.over_split_button();
        let accent = gpui::rgb(if theme.is_dark() { 0x92b5ff } else { 0x2456cc });
        let color = if over {
            gpui::rgb(0xffffff).into()
        } else if offered {
            accent.into()
        } else if split {
            theme.ink
        } else {
            theme.muted
        };
        let mut btn = tool_button(
            id,
            size,
            7.,
            color,
            theme.ink,
            theme.hover,
            split || offered,
            active.is_none(),
        )
        .relative()
        .border_1()
        .border_color(theme.ink.opacity(0.))
        .child(if let Some(g) = self.workspace.layout().current_group() {
            layout_icon(
                &g.tree,
                icon_size,
                color.opacity(0.4 + 0.6 * self.motion.composition()),
            )
        } else {
            ui_icon(
                "icons/ui/columns-2.svg",
                icon_size,
                color.opacity(0.4 + 0.6 * self.motion.composition()),
            )
            .into_any_element()
        });
        if let Some(tab) = active {
            btn = btn
                .child(self.drop_zone(crate::drag::Zone::SplitButton(tab.id.clone())))
                .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.toggle_split_view(w, cx)));
        }
        if offered {
            let tint: gpui::Hsla = accent.into();
            btn = btn
                .bg(if over {
                    gpui::rgb(0x315bc2).into()
                } else {
                    tint.opacity(0.16)
                })
                .border_color(tint.opacity(0.85))
                .child(
                    div()
                        .absolute()
                        .top(px(-4. - self.motion.split_lift))
                        .right(px(-4.))
                        .size(px(14.))
                        .rounded_full()
                        .bg(gpui::rgb(if over { 0x148356 } else { 0xffc858 }))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(over, |d| {
                            d.child(ui_icon(
                                "icons/ui/check.svg",
                                10.,
                                gpui::rgb(0xffffff).into(),
                            ))
                        })
                        .when(!over, |d| {
                            d.text_size(px(11.))
                                .line_height(px(14.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(gpui::rgb(0x322100))
                                .child("!")
                        }),
                );
        }
        btn
    }

    pub(crate) fn render_toolbar(
        &mut self,
        theme: &Theme,
        m: &LayoutMetrics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        if self.workspace.toolbar_mode == ToolbarMode::Sidebar {
            return self
                .render_caption_corner(theme, m, window, cx)
                .into_any_element();
        }

        let sidebar_visible = if m.narrow {
            self.peek
        } else {
            self.sidebar_open
        };
        let show_mugi_name = !m.narrow && self.sidebar_open;
        let active = self.workspace.active_tab().cloned();
        let active_id = active.as_ref().map(|t| t.id.clone());

        let bar_start_w = if m.compact_440 {
            78.0
        } else if m.narrow {
            90.0
        } else {
            m.rail.max(93.0)
        };

        let menu_open = matches!(
            self.panel,
            Some(Panel::Menu {
                kind: MenuKind::App,
                ..
            })
        );

        let end_gap = if m.compact_980 { 1.0 } else { 4.0 };
        let end_mr = if m.compact_440 {
            8.0
        } else if m.narrow {
            4.0
        } else if m.compact_980 {
            6.0
        } else {
            14.0
        };

        let address_w = if m.narrow {
            240.0_f32.min((m.width - 210.0).max(120.0))
        } else {
            m.address_width()
        };

        div()
            .id("top-titlebar")
            .h(px(m.bar))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, _w, cx| {
                    cx.stop_propagation();
                    this.open_menu(MenuKind::Toolbar, ev.position, None, cx);
                }),
            )
            // Left section aligned with sidebar rail
            .child(
                div()
                    .w(px(bar_start_w))
                    .h_full()
                    .flex_none()
                    .px(px(m.pad))
                    .when(m.compact_440, |d| d.pr(px(1.0)))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(self.render_mugi_button(
                        "titlebar-mugi",
                        25.0,
                        show_mugi_name,
                        menu_open,
                        theme,
                        cx,
                    ))
                    .child(drag_spacer())
                    .child(self.render_sidebar_toggle_btn(
                        "titlebar-sidebar-toggle",
                        19.0,
                        32.0,
                        sidebar_visible,
                        theme,
                        cx,
                    )),
            )
            // Center grid: Nav | Address | End tools
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .when(m.narrow, |d| {
                        d.gap(px(if m.compact_610 { 5.0 } else { 6.0 }))
                    })
                    // Left nav + drag spacer
                    .child(
                        div()
                            .when(!m.narrow, |d| d.flex_1().min_w_0())
                            .h_full()
                            .flex()
                            .items_center()
                            .child(self.render_nav_buttons(false, m, theme, cx))
                            .when(!m.narrow, |d| d.child(drag_spacer())),
                    )
                    // Center address pill
                    .child(
                        div()
                            .when(m.narrow, |d| {
                                d.flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .child(drag_spacer().min_w(px(12.)))
                            })
                            .child(
                                div()
                                    .w(px(address_w))
                                    .max_w_full()
                                    .child(self.render_address_bar(true, false, m, theme, cx)),
                            )
                            .when(m.narrow, |d| d.child(drag_spacer().min_w(px(12.)))),
                    )
                    // Right end-tools + drag spacer
                    .child(
                        div()
                            .when(!m.narrow, |d| d.flex_1().min_w_0())
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(end_gap))
                            .mr(px(end_mr))
                            .when(!m.narrow, |d| d.child(drag_spacer()))
                            .when(!m.compact_980, |d| d.child(self.activity_button(theme, cx)))
                            .when(!m.compact_440, |d| {
                                let hover_bg = theme.hover;
                                let ink = theme.ink;
                                let muted = theme.muted;
                                d.child(
                                    tool_button(
                                        "top-toolbar-mode",
                                        32.0,
                                        7.0,
                                        muted,
                                        ink,
                                        hover_bg,
                                        false,
                                        false,
                                    )
                                    .child(ui_icon("icons/ui/panel-top-close.svg", 18.0, muted))
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _w, cx| {
                                            this.toggle_toolbar_mode(cx);
                                        },
                                    )),
                                )
                            })
                            .child(self.split_button(false, theme, cx))
                            .child({
                                let active_id_for_menu = active_id.clone();
                                let muted = theme.muted;
                                tool_button(
                                    "top-more-options",
                                    32.0,
                                    7.0,
                                    muted,
                                    theme.ink,
                                    theme.hover,
                                    false,
                                    false,
                                )
                                .child(ui_icon("icons/ui/ellipsis.svg", 19.0, muted))
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, window, cx| {
                                        let pos = window.mouse_position();
                                        if let Some(id) = active_id_for_menu.clone() {
                                            this.open_menu(MenuKind::Tab, pos, Some(id), cx);
                                        } else {
                                            this.open_menu(MenuKind::App, pos, None, cx);
                                        }
                                    },
                                ))
                            }),
                    ),
            )
            // Windows caption buttons
            .when(!m.compact_610, |d| {
                d.child(self.render_caption_buttons(false, m, theme, window, cx))
            })
            .into_any_element()
    }

    pub(crate) fn render_mugi_button(
        &self,
        id: &'static str,
        icon_size: f32,
        show_name: bool,
        pressed: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ink = theme.ink;
        let hover_bg = theme.hover;
        let base = div()
            .id(id)
            .flex_none()
            .h(px(if icon_size <= 20.0 { 28.0 } else { 32.0 }))
            .when(!show_name, |d| {
                d.w(px(if icon_size <= 20.0 { 28.0 } else { 32.0 }))
            })
            .when(show_name, |d| d.px(px(7.0)))
            .rounded(px(7.0))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .active(|s| s.opacity(0.75))
            .text_color(ink)
            .when(pressed, |d| d.bg(hover_bg))
            .hover(move |s| s.bg(hover_bg))
            .when(self.workspace.is_private(), |d| {
                let color = gpui::rgb(if theme.is_dark() { 0xc1b3ff } else { 0x5d42a0 }).into();
                d.gap(px(7.))
                    .text_color(color)
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(ui_icon("icons/ui/private.svg", icon_size.min(21.), color))
                    .when(show_name, |d| d.child(tr("无痕浏览")))
            })
            .when(show_name && !self.workspace.is_private(), |d| {
                d.child(crate::wordmarks::render(ink, cx))
            })
            .when(!show_name && !self.workspace.is_private(), |d| {
                d.child(mugi_mark(icon_size, ink))
            });
        base.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            let pos = window.mouse_position();
            this.open_menu(
                MenuKind::App,
                Point::new(pos.x.min(px(28.0)), pos.y + px(14.0)),
                None,
                cx,
            );
        }))
    }

    pub(crate) fn render_sidebar_toggle_btn(
        &self,
        id: &'static str,
        icon_size: f32,
        btn_size: f32,
        expanded: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let muted = theme.muted;
        let ink = theme.ink;
        let hover_bg = theme.hover;
        tool_button(id, btn_size, 7.0, muted, ink, hover_bg, false, false)
            .child(ui_icon(
                "icons/ui/panel-left.svg",
                icon_size,
                if expanded { ink } else { muted },
            ))
            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                this.toggle_sidebar(cx);
            }))
    }

    pub(crate) fn render_nav_buttons(
        &self,
        compact: bool,
        m: &LayoutMetrics,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.workspace.active_tab();
        let can_back = self
            .active_host()
            .and_then(|h| h.can_go_back().ok())
            .unwrap_or(false);
        let can_forward = self
            .active_host()
            .and_then(|h| h.can_go_forward().ok())
            .unwrap_or(false);
        let has_active = active.is_some();
        let btn_size = if compact { 28.0 } else { 32.0 };
        let icon_size = if compact { 16.0 } else { 18.0 };
        let reload_size = if compact { 15.0 } else { 16.5 };
        let gap = if compact {
            0.0
        } else if m.compact_980 {
            1.0
        } else {
            4.0
        };

        let muted = theme.muted;
        let ink = theme.ink;
        let hover_bg = theme.hover;

        let back_id: SharedString = if compact {
            "side-nav-back"
        } else {
            "top-nav-back"
        }
        .into();
        let fwd_id: SharedString = if compact {
            "side-nav-fwd"
        } else {
            "top-nav-fwd"
        }
        .into();
        let reload_id: SharedString = if compact {
            "side-nav-reload"
        } else {
            "top-nav-reload"
        }
        .into();

        let mut back_btn = tool_button(
            back_id, btn_size, 7.0, muted, ink, hover_bg, false, !can_back,
        )
        .child(ui_icon("icons/ui/arrow-left.svg", icon_size, muted));
        if can_back {
            back_btn = back_btn
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| this.walk_history(-1, cx)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, ev: &MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        this.open_menu(MenuKind::Back, ev.position, None, cx);
                    }),
                );
        }

        let mut fwd_btn = tool_button(
            fwd_id,
            btn_size,
            7.0,
            muted,
            ink,
            hover_bg,
            false,
            !can_forward,
        )
        .child(ui_icon("icons/ui/arrow-right.svg", icon_size, muted));
        if can_forward {
            fwd_btn = fwd_btn
                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| this.walk_history(1, cx)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, ev: &MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        this.open_menu(MenuKind::Forward, ev.position, None, cx);
                    }),
                );
        }

        let loading = active
            .and_then(|t| self.live.get(&t.id))
            .is_some_and(|p| p.loading);
        let mut reload_btn = tool_button(
            reload_id,
            btn_size,
            7.0,
            muted,
            ink,
            hover_bg,
            false,
            !has_active,
        )
        .child(
            gpui::svg()
                .path(if loading {
                    "icons/ui/x.svg"
                } else {
                    "icons/ui/rotate-cw.svg"
                })
                .size(px(reload_size))
                .flex_none()
                .text_color(muted)
                .when(!loading, |icon| {
                    icon.with_transformation(gpui::Transformation::rotate(
                        self.motion.refresh_rotation(),
                    ))
                }),
        );
        if has_active {
            reload_btn = reload_btn.on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                if loading {
                    if let Some(host) = this.active_host() {
                        let _ = host.stop();
                    }
                    return;
                }
                this.refresh_active(cx);
            }));
        }

        div()
            .flex()
            .items_center()
            .gap(px(gap))
            .child(back_btn)
            .when(compact || !m.compact_610, |d| d.child(fwd_btn))
            .when(compact || !m.compact_440, |d| d.child(reload_btn))
    }

    pub(crate) fn render_address_bar(
        &self,
        show_star: bool,
        in_sidebar: bool,
        m: &LayoutMetrics,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.workspace.active_tab();
        let url = active.map(|t| t.url().to_string());
        let active_id = active.map(|t| t.id.clone());
        let bookmarked = url
            .as_deref()
            .and_then(|u| self.workspace.find_bookmark_by_url(u))
            .is_some();
        let copied = self
            .copied
            .as_ref()
            .is_some_and(|(value, _)| url.as_ref() == Some(value));

        let tool_w = if in_sidebar || m.narrow { 26.0 } else { 29.0 };
        let text_size = if in_sidebar {
            12.5
        } else if m.narrow {
            12.0
        } else {
            13.0
        };
        let display_label = url
            .as_deref()
            .map(domain)
            .unwrap_or_else(|| tr("搜索或输入网址").to_string());
        let text_color = if url.is_some() {
            theme.ink
        } else {
            theme.muted
        };

        let muted = theme.muted;
        let ink = theme.ink;
        let hover_bg = theme.hover;
        let hover_pill = theme.address_hover_bg;
        let prefix = if in_sidebar { "side" } else { "top" };

        div()
            .id(SharedString::from(format!("{prefix}-address-pill")))
            .child(self.drop_zone(crate::drag::Zone::Address))
            .h(px(32.0))
            .w_full()
            .px(px(2.0))
            .rounded(px(8.0))
            .bg(theme.address_bg)
            .hover(move |s| s.bg(hover_pill))
            .flex()
            .items_center()
            .when_some(active_id.clone(), |d, id| {
                d.child(
                    div()
                        .id(SharedString::from(format!("{prefix}-addr-site")))
                        .flex_none()
                        .w(px(tool_w))
                        .h(px(28.0))
                        .rounded(px(6.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .active(|s| s.opacity(0.75))
                        .hover(move |s| s.bg(hover_bg))
                        .child(ui_icon("icons/ui/sliders-horizontal.svg", 15.0, muted))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            let pos = window.mouse_position();
                            this.open_menu(MenuKind::Site, pos, Some(id.clone()), cx);
                        })),
                )
            })
            .child(
                div()
                    .id(SharedString::from(format!("{prefix}-addr-text")))
                    .when_some(
                        active.filter(|t| crate::drag::link(t.url()).is_some()),
                        |d, t| {
                            let mut link = self.drag_item("", &t.title());
                            link.url = Some(t.url().into());
                            d.on_drag(link, crate::drag::preview)
                        },
                    )
                    .flex_1()
                    .min_w_0()
                    .h(px(28.0))
                    .px(px(4.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .active(|s| s.opacity(0.75))
                    .text_size(px(text_size))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(text_color)
                    .overflow_hidden()
                    .child(div().truncate().max_w_full().child(display_label))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_command(CommandMode::Address, None, window, cx);
                    })),
            )
            .when(
                active.is_some() && !self.workspace.is_private() && show_star && !m.compact_440,
                |d| {
                    let star_color = if bookmarked { ink } else { muted };
                    let star_path = if bookmarked {
                        "icons/ui/star-filled.svg"
                    } else {
                        "icons/ui/star.svg"
                    };
                    d.child(
                        div()
                            .id(SharedString::from(format!("{prefix}-addr-star")))
                            .flex_none()
                            .w(px(tool_w))
                            .h(px(28.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .active(|s| s.opacity(0.75))
                            .hover(move |s| s.bg(hover_bg))
                            .child(ui_icon(star_path, 15.5, star_color))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.bookmark_current_tab(window, cx);
                            })),
                    )
                },
            )
            .when_some(url.filter(|_| !m.compact_350), |d, copy_url| {
                let icon = if copied {
                    "icons/ui/check.svg"
                } else {
                    "icons/ui/link-2.svg"
                };
                let icon_color = if copied { ink } else { muted };
                d.child(
                    div()
                        .id(SharedString::from(format!("{prefix}-addr-copy")))
                        .flex_none()
                        .w(px(tool_w))
                        .h(px(28.0))
                        .rounded(px(6.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .active(|s| s.opacity(0.75))
                        .hover(move |s| s.bg(hover_bg))
                        .child(ui_icon(icon, 16.0, icon_color))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.copy_text(&copy_url, cx);
                        })),
                )
            })
    }

    pub(crate) fn render_caption_buttons(
        &self,
        floating: bool,
        m: &LayoutMetrics,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let maximized = window.is_maximized();
        let btn_w = if floating {
            36.0
        } else if m.narrow {
            33.0
        } else if m.compact_980 {
            38.0
        } else {
            46.0
        };
        let icon_sz = if floating { 13.0 } else { 15.0 };
        let radius = if floating { 8.0 } else { 0.0 };
        let ink = theme.ink;
        let surface = theme.surface;
        let hover_bg = theme.hover;

        let max_icon = if maximized {
            "icons/ui/win-restore.svg"
        } else {
            "icons/ui/win-max.svg"
        };

        let make_btn = |id: &'static str,
                        icon: &'static str,
                        area: WindowControlArea,
                        is_close: bool,
                        on_click: Option<
            Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
        >| {
            let mut el = div()
                .id(id)
                .w(px(btn_w))
                .h_full()
                .rounded(px(radius))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .active(|s| s.opacity(0.75))
                .text_color(ink)
                .group(id)
                .child(
                    gpui::svg()
                        .path(icon)
                        .size(px(icon_sz))
                        .flex_none()
                        .text_color(ink)
                        .when(is_close, |svg| {
                            svg.group_hover(id, move |style| style.text_color(surface))
                        }),
                );
            if is_close {
                el = el.hover(move |s| s.bg(ink).text_color(surface));
            } else {
                el = el.hover(move |s| s.bg(hover_bg));
            }
            if let Some(cb) = on_click {
                el = el.on_click(cb);
            } else {
                el = el.window_control_area(area);
            }
            el
        };

        if floating {
            div()
                .h(px(32.0))
                .child(self.overlay_marker(10., theme.caption_corner_bg))
                .p(px(2.0))
                .rounded(px(10.0))
                .bg(theme.caption_corner_bg)
                .shadow(theme.shadow())
                .flex()
                .items_center()
                .child(make_btn(
                    "float-caption-min",
                    "icons/ui/win-min.svg",
                    WindowControlArea::Min,
                    false,
                    Some(Box::new(|_, window, _| window.minimize_window())),
                ))
                .child(make_btn(
                    "float-caption-max",
                    max_icon,
                    WindowControlArea::Max,
                    false,
                    Some(Box::new(|_, window, _| window.zoom_window())),
                ))
                .child(make_btn(
                    "float-caption-close",
                    "icons/ui/win-close.svg",
                    WindowControlArea::Close,
                    true,
                    Some(Box::new(cx.listener(|a, _, window, cx| {
                        if a.can_close_notes(cx) {
                            window.remove_window();
                        }
                    }))),
                ))
        } else {
            let _ = cx;
            div()
                .h_full()
                .flex_none()
                .flex()
                .items_stretch()
                .child(make_btn(
                    "caption-min",
                    "icons/ui/win-min.svg",
                    WindowControlArea::Min,
                    false,
                    None,
                ))
                .child(make_btn(
                    "caption-max",
                    max_icon,
                    WindowControlArea::Max,
                    false,
                    None,
                ))
                .child(make_btn(
                    "caption-close",
                    "icons/ui/win-close.svg",
                    WindowControlArea::Close,
                    true,
                    None,
                ))
        }
    }

    fn render_caption_corner(
        &mut self,
        theme: &Theme,
        m: &LayoutMetrics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let reveal = self.motion.corner();
        let pad = m.edge + 8.0;
        div()
            .id("caption-corner-zone")
            .absolute()
            .top_0()
            .right_0()
            .pt(px(pad - 5. * (1. - reveal)))
            .opacity(reveal)
            .pr(px(pad))
            .pl(px(12.0))
            .pb(px(8.0))
            .min_w(px(140.0))
            .min_h(px(m.edge + 36.0))
            .flex()
            .justify_end()
            .items_start()
            .when(reveal > 0., |d| {
                d.child(self.render_caption_buttons(true, m, theme, window, cx))
            })
    }
}

pub(crate) fn layout_icon(
    tree: &crate::split::Tree,
    size: f32,
    ink: gpui::Hsla,
) -> gpui::AnyElement {
    let mut icon = div().relative().w(px(size)).h(px(size * 0.82)).flex_none();
    let mut t = tree.clone();
    t.equalize();
    for (_, r) in t
        .plan(crate::split::Rect::size(size, size * 0.82), 1.5)
        .pages
    {
        icon = icon.child(
            div()
                .absolute()
                .left(px(r.x))
                .top(px(r.y))
                .w(px(r.w))
                .h(px(r.h))
                .rounded(px(1.5))
                .border_1()
                .border_color(ink),
        );
    }
    icon.into_any_element()
}
