use crate::i18n::tr;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, SharedString, Window,
    div, prelude::*, px,
};

use crate::MugiApp;
use crate::components::{
    folder_mark, kbd_badge, site_mark, site_mark_for_favorite, space_mark, tool_button, ui_icon,
};
use crate::drag::Zone;
use crate::sites::icon_for;
use crate::theme::{LayoutMetrics, Theme};
use crate::workspace::{BookmarkFolder, BookmarkItem, BookmarkNode, Folder, Tab, ToolbarMode};
use crate::{BookmarkOpenTarget, CommandMode, MenuKind, Panel};

// Two 28px dock tools and 30px Spaces with 2px gaps.
const DOCK_TOOL: f32 = 28.;
const SPACE_WIDTH: f32 = 30.;
const SPACE_GAP: f32 = 2.;
const SWITCH_MARGIN: f32 = 4.;
fn dock_range(inner: f32, count: usize, current: usize) -> std::ops::Range<usize> {
    let room = inner - 3. * DOCK_TOOL - 2. * SWITCH_MARGIN;
    let slots = (((room + SPACE_GAP) / (SPACE_WIDTH + SPACE_GAP)).floor() as usize).max(1);
    if count <= slots {
        return 0..count;
    }
    let visible = slots - 1;
    let start = current.saturating_sub(visible / 2).min(count - visible);
    start..start + visible
}

#[test]
fn dock_keeps_current_and_reserves_more() {
    assert_eq!(dock_range(220., 4, 3), 0..4);
    assert_eq!(dock_range(220., 10, 9), 7..10);
    assert_eq!(dock_range(220., 10, 4), 3..6);
    for width in 180..390 {
        for current in 0..32 {
            let range = dock_range(width as f32, 32, current);
            assert!(range.contains(&current));
            assert!(92 + (range.len() + 1) * 32 - 2 <= width);
        }
    }
}

impl MugiApp {
    pub(crate) fn render_sidebar(
        &mut self,
        theme: &Theme,
        m: &LayoutMetrics,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let reveal = self.motion.drawer();
        let drawer = (m.narrow || !self.sidebar_open) && (self.peek || reveal > 0.);
        let compact = m.narrow && !drawer;
        let sidebar_toolbar = self.workspace.toolbar_mode == ToolbarMode::Sidebar;
        let hidden_desktop = !m.narrow && !self.sidebar_open && !drawer && m.rail <= m.edge;

        if hidden_desktop {
            return div()
                .id("sidebar-hidden-placeholder")
                .w_0()
                .h_0()
                .into_any_element();
        }

        let pad = if compact { 9.0 } else { m.pad };
        let top_offset = if sidebar_toolbar { m.page_top() } else { m.bar };
        let width = if compact { m.rail } else { m.side_size };

        let sections_pt = if compact {
            10.0
        } else if m.short_710 {
            8.0
        } else if m.short_755 {
            12.0
        } else {
            15.0
        };

        let bm_mb = if m.short_710 {
            8.0
        } else if m.short_755 {
            12.0
        } else {
            16.0
        };

        let pinned_mb = if compact || m.short_710 {
            8.0
        } else if m.short_755 {
            10.0
        } else {
            14.0
        };

        let bottom_h = if compact {
            0.0
        } else if m.short_710 {
            42.0
        } else {
            48.0
        };

        let space = self.workspace.layout().clone();
        let active_id = space.active.clone();

        let favorites = self.workspace.favorites.clone();
        let bookmarks = self.workspace.bookmarks.clone();
        let bookmarks_expanded =
            self.workspace.bookmarks_expanded || self.drag.expanded.contains("bm-root");
        let spaces = &self.workspace.spaces;
        let selected = spaces
            .iter()
            .position(|s| s.id == self.workspace.current)
            .unwrap_or_default();
        let visible = dock_range(
            width - 2. * pad + if self.notes_enabled() { 0. } else { DOCK_TOOL },
            spaces.len(),
            selected,
        );
        let overflow = visible.len() < spaces.len();
        let current_space_id = self.workspace.current.clone();
        let pinned_ids = space.pinned.clone();
        let today_ids: Vec<_> = space
            .today
            .iter()
            .filter(|id| {
                space.group(id).map_or_else(
                    || {
                        self.workspace
                            .tabs
                            .get(*id)
                            .is_some_and(|t| t.suspended_at.is_none())
                    },
                    |g| g.anchor == **id,
                )
            })
            .cloned()
            .collect();

        let mut container = div()
            .id("mugi-sidebar")
            .on_scroll(cx.listener(Self::sidebar_wheel))
            .absolute()
            .top(px(top_offset))
            .left(px(if drawer {
                6. - (1. - reveal) * (width + 6.)
            } else {
                m.rail - width
            }))
            .opacity(0.65 + 0.35 * self.motion.space())
            .bottom(px(if drawer { m.edge } else { 0.0 }))
            .w(px(width))
            .flex()
            .flex_col()
            .text_size(px(13.5))
            .text_color(theme.ink)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, _w, cx| {
                    cx.stop_propagation();
                    this.open_menu(MenuKind::Add, ev.position, None, cx);
                }),
            );

        if drawer {
            container = container
                .child(self.overlay_marker(12., theme.frame))
                .bg(theme.frame)
                .rounded(px(12.0))
                .pt(px(m.pad))
                .shadow(theme.float_shadow())
                .on_drop(cx.listener(Self::drop_internal))
                .occlude();
        } else if sidebar_toolbar {
            container = container.pt(px(0.0));
        }

        // Integrated sidebar toolbar (when toolbar_mode == Sidebar)
        if sidebar_toolbar {
            let sidebar_expanded = if m.narrow {
                self.peek
            } else {
                self.sidebar_open
            };
            let muted = theme.muted;
            let ink = theme.ink;
            let hover_bg = theme.hover;

            container = container.child(
                div()
                    .flex_none()
                    .px(px(if compact { 7.0 } else { pad }))
                    .pb(px(if compact { 8.0 } else { 10.0 }))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .when(!compact, |d| d.h(px(32.0)).justify_between())
                            .when(compact, |d| d.flex_col().gap(px(3.0)))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(1.0))
                                    .child(self.render_mugi_button(
                                        "side-mugi-btn",
                                        20.0,
                                        false,
                                        false,
                                        theme,
                                        cx,
                                    ))
                                    .when(!compact, |d| {
                                        d.child(
                                            div()
                                                .ml(px(2.0))
                                                .child(self.render_nav_buttons(true, m, theme, cx)),
                                        )
                                    }),
                            )
                            .when(!compact, |d| d.child(crate::toolbar::drag_spacer()))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .when(compact, |d| d.flex_col().gap(px(2.0)))
                                    .when(!compact, |d| d.gap(px(1.0)))
                                    .child(
                                        tool_button(
                                            "side-toolbar-top",
                                            28.0,
                                            7.0,
                                            muted,
                                            ink,
                                            hover_bg,
                                            false,
                                            false,
                                        )
                                        .child(ui_icon("icons/ui/panel-top-open.svg", 17.0, muted))
                                        .on_click(
                                            cx.listener(|this, _: &ClickEvent, _w, cx| {
                                                this.toggle_toolbar_mode(cx);
                                            }),
                                        ),
                                    )
                                    .child(self.render_sidebar_toggle_btn(
                                        "side-toggle-btn",
                                        17.0,
                                        28.0,
                                        sidebar_expanded,
                                        theme,
                                        cx,
                                    )),
                            ),
                    )
                    .when(!compact, |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(self.render_address_bar(false, true, m, theme, cx)),
                                )
                                .child(self.split_button(true, theme, cx)),
                        )
                    }),
            );
        }

        // Top High-Frequency Bookmarks grid (4 cols desktop, 1 col compact)
        if !favorites.is_empty() {
            let fav_bg = if m.narrow || m.short_490 {
                theme.surface
            } else {
                theme.favorite_bg
            };
            let fav_hover_bg = theme.surface;
            let fav_h = if compact { 37.0 } else { m.fav_h };
            let fav_radius = if compact { 8.0 } else { 10.0 };

            let make_tile = |item: &BookmarkItem, cx: &mut Context<Self>| {
                let id = item.id.clone();
                let url = item.url.clone();
                let title = item.title.clone();
                let url_mid = url.clone();
                let title_mid = title.clone();
                let id_ctx = id.clone();
                let icon = icon_for(&url);

                div()
                    .id(SharedString::from(format!("fav-{id}")))
                    .child(self.drop_zone(Zone::Favorite(id.clone())))
                    .on_drag(self.drag_item(&id, &item.title), crate::drag::preview)
                    .flex_1()
                    .min_w_0()
                    .h(px(fav_h))
                    .rounded(px(fav_radius))
                    .bg(fav_bg)
                    .shadow(theme.favorite_shadow())
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .active(|s| s.opacity(0.76))
                    .child(crate::motion::hover_fill(fav_radius, fav_hover_bg))
                    .hover(|s| s)
                    .child(match self.workspace.icons.get(&url) {
                        Some(image) => gpui::img(image)
                            .size(px(if compact { 18. } else { 20. }))
                            .into_any_element(),
                        None => site_mark_for_favorite(icon, theme.ink, compact).into_any_element(),
                    })
                    .on_click(cx.listener(move |this, ev: &ClickEvent, _w, cx| {
                        let target = if ev.modifiers().shift {
                            BookmarkOpenTarget::Split
                        } else {
                            BookmarkOpenTarget::New
                        };
                        this.open_bookmark(&url, Some(&title), target, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(move |this, _: &MouseDownEvent, _w, cx| {
                            cx.stop_propagation();
                            this.open_bookmark(
                                &url_mid,
                                Some(&title_mid),
                                BookmarkOpenTarget::New,
                                cx,
                            );
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                            cx.stop_propagation();
                            this.open_menu(MenuKind::BmLink, ev.position, Some(id_ctx.clone()), cx);
                        }),
                    )
            };

            if compact {
                let mut col = div().flex_none().mx(px(pad)).flex().flex_col().gap(px(5.0));
                for item in &favorites {
                    col = col.child(make_tile(item, cx));
                }
                container = container.child(col);
            } else {
                let mut grid = div().flex_none().mx(px(pad)).flex().flex_col().gap(px(8.0));
                for chunk in favorites.chunks(4) {
                    let mut row = div().flex().gap(px(8.0));
                    for item in chunk {
                        row = row.child(make_tile(item, cx));
                    }
                    grid = grid.child(row);
                }
                container = container.child(grid);
            }
        }

        if !self.workspace.is_private()
            && favorites.is_empty()
            && self.drag.pointer.is_some()
            && !compact
        {
            container = container.child(
                div()
                    .mx(px(pad))
                    .flex_none()
                    .h(px(m.fav_h))
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.hover)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(theme.muted)
                    .text_xs()
                    .child(tr("拖到这里添加高频收藏"))
                    .child(self.drop_zone(Zone::Bookmarks("bm-favorites".into()))),
            );
        }
        // Scrollable body: Bookmarks Tree + Pinned Tabs + Temporary (Today) Tabs
        let mut scroll_body = div()
            .flex()
            .flex_col()
            .w_full()
            .pt(px(sections_pt))
            .px(px(pad))
            .pb(px(8.0));

        // Section 1: Space Bookmarks Directory Tree (hidden in compact rail)
        if !compact && !self.workspace.is_private() {
            let muted = theme.muted;
            let ink = theme.ink;
            let hover_bg = theme.hover;

            let mut bm_section = div().flex().flex_col().mb(px(bm_mb)).child(
                div()
                    .id("bm-section-head")
                    .child(self.drop_zone(Zone::Bookmarks("bm-root".into())))
                    .group("bm-head")
                    .h(px(26.0))
                    .mb(px(3.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, ev: &MouseDownEvent, _w, cx| {
                            cx.stop_propagation();
                            this.open_menu(MenuKind::BmRoot, ev.position, None, cx);
                        }),
                    )
                    .child(
                        div()
                            .id("bm-section-toggle")
                            .h_full()
                            .pl(px(10.0))
                            .pr(px(8.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .cursor_pointer()
                            .active(|s| s.opacity(0.76))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(muted)
                            .hover(move |s| s.text_color(ink).bg(hover_bg))
                            .child(tr("收藏夹"))
                            .child(
                                self.motion
                                    .chevron("bm-root", bookmarks_expanded, 13., muted),
                            )
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.workspace.bookmarks_expanded =
                                    !this.workspace.bookmarks_expanded;
                                this.motion
                                    .fold("bm-root", this.workspace.bookmarks_expanded);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(1.0))
                            .opacity(0.0)
                            .group_hover("bm-head", |s| s.opacity(1.0))
                            .child(
                                tool_button(
                                    "bm-new-folder-btn",
                                    23.0,
                                    5.0,
                                    muted,
                                    ink,
                                    hover_bg,
                                    false,
                                    false,
                                )
                                .child(ui_icon("icons/ui/folder-plus.svg", 14.0, muted))
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, window, cx| {
                                        this.new_bookmark_folder("bm-root", window, cx);
                                    },
                                )),
                            )
                            .child(
                                tool_button(
                                    "bm-add-item-btn",
                                    23.0,
                                    5.0,
                                    muted,
                                    ink,
                                    hover_bg,
                                    false,
                                    false,
                                )
                                .child(ui_icon("icons/ui/plus.svg", 15.0, muted))
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, window, cx| {
                                        this.open_bookmark_editor(
                                            None, "bm-root", None, None, window, cx,
                                        );
                                    },
                                )),
                            ),
                    ),
            );

            if bookmarks_expanded {
                for node in &bookmarks {
                    bm_section = bm_section.child(self.render_bookmark_node(node, 0, m, theme, cx));
                }
            }
            scroll_body = scroll_body.child(bm_section);
        }

        // Section 2: Per-Space Pinned Tabs (zero divider lines, whitespace separation)
        let mut pinned_section = div().flex().flex_col().mb(px(pinned_mb));
        if !compact {
            let muted = theme.muted;
            let ink = theme.ink;
            let hover_bg = theme.hover;
            pinned_section = pinned_section.child(
                div()
                    .id("pinned-section-head")
                    .child(self.drop_zone(Zone::List("pinned".into())))
                    .group("pinned-head")
                    .h(px(26.0))
                    .mb(px(3.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .pl(px(10.0))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(muted)
                            .child(tr("固定标签页")),
                    )
                    .when_some(
                        self.workspace.active_tab().map(|t| t.id.clone()),
                        |d, aid| {
                            d.child(
                                div()
                                    .opacity(0.0)
                                    .group_hover("pinned-head", |s| s.opacity(1.0))
                                    .child(
                                        tool_button(
                                            "pinned-pin-current",
                                            23.0,
                                            5.0,
                                            muted,
                                            ink,
                                            hover_bg,
                                            false,
                                            false,
                                        )
                                        .child(ui_icon("icons/ui/pin.svg", 13.0, muted))
                                        .on_click(
                                            cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                                this.toggle_pin(&aid, cx);
                                            }),
                                        ),
                                    ),
                            )
                        },
                    ),
            );
        }
        for id in &pinned_ids {
            if let Some(folder) = self.workspace.folders.get(id).cloned() {
                pinned_section = pinned_section
                    .child(self.render_pinned_folder(&folder, &active_id, compact, m, theme, cx));
            } else if let Some(tab) = self.workspace.tabs.get(id).cloned() {
                pinned_section = pinned_section.child(
                    self.render_tab_row(&tab, "pinned", &active_id, compact, false, m, theme, cx),
                );
            }
        }
        if !self.workspace.is_private() || !pinned_ids.is_empty() {
            scroll_body = scroll_body.child(pinned_section);
        }

        // Section 3: Temporary (Today) Tabs + New Tab button
        let mut today_section = div().flex().flex_col();
        {
            let row_h = (m.row - 3.0).max(28.0);
            let hover_bg = theme.hover;
            let muted = theme.muted;
            today_section = today_section.child(
                div()
                    .id("sidebar-new-tab")
                    .child(self.drop_zone(Zone::List("today".into())))
                    .w_full()
                    .h(px(row_h))
                    .mb(px(3.0))
                    .rounded(px(8.0))
                    .flex()
                    .items_center()
                    .when(compact, |d| d.justify_center())
                    .when(!compact, |d| d.pl(px(10.0)).pr(px(10.0)).gap(px(10.0)))
                    .cursor_pointer()
                    .active(|s| s.opacity(0.76))
                    .text_color(muted)
                    .child(crate::motion::hover_fill(8., hover_bg))
                    .hover(|s| s)
                    .child(
                        div()
                            .w(px(18.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(ui_icon("icons/ui/plus.svg", 18.0, muted)),
                    )
                    .when(!compact, |d| {
                        d.child(div().flex_1().truncate().child(tr("新建标签页")))
                            .child(kbd_badge("Ctrl T", muted))
                    })
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_command(CommandMode::New, None, window, cx);
                    })),
            );
        }
        for id in &today_ids {
            if let Some(tab) = self.workspace.tabs.get(id).cloned() {
                today_section = today_section.child(
                    self.render_tab_row(&tab, "today", &active_id, compact, false, m, theme, cx),
                );
            }
        }
        scroll_body = scroll_body.child(today_section);

        container = container.child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(self.drop_zone(Zone::Tail))
                .child(
                    div()
                        .id("sidebar-scroll-area")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.sidebar_scroll)
                        .child(scroll_body),
                ),
        );

        if self.workspace.is_private() {
            return container
                .when_some(self.activity_strip(compact, theme, cx), |d, strip| {
                    d.child(strip)
                })
                .into_any_element();
        }
        // Bottom dock: Archive | Notes | Space Switcher Icons | Add
        let muted = theme.muted;
        let ink = theme.ink;
        let hover_bg = theme.hover;
        let surface = theme.surface;
        let space_shadow = theme.shadow();
        let archive_open = matches!(self.panel, Some(Panel::Archive));

        let more = tool_button(
            "all-spaces",
            SPACE_WIDTH,
            7.,
            muted,
            ink,
            hover_bg,
            false,
            false,
        )
        .child(ui_icon("icons/ui/ellipsis.svg", 17., muted))
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            this.open_menu(MenuKind::Spaces, window.mouse_position(), None, cx);
        }));
        let bottom_dock = div()
            .flex_none()
            .px(px(pad))
            .when(!compact, |d| {
                d.h(px(bottom_h))
                    .pb(px(if m.short_710 { 2.0 } else { 6.0 }))
                    .flex()
                    .items_center()
                    .justify_between()
            })
            .when(compact, |d| {
                d.mt(px(7.0))
                    .pb(px(8.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.0))
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .when(compact, |d| d.flex_col().gap(px(2.)))
                    .child(
                        div()
                            .id("bottom-dock-actions")
                            .flex_none()
                            .flex()
                            .items_center()
                            .h(px(DOCK_TOOL))
                            .rounded(px(8.))
                            .when(self.notes_enabled(), |d| {
                                let note_open = matches!(self.panel, Some(Panel::Notes));
                                let archive_button = tool_button(
                                    "bottom-archive-btn",
                                    DOCK_TOOL - 2.,
                                    7.,
                                    if archive_open { ink } else { muted },
                                    ink,
                                    hover_bg,
                                    archive_open,
                                    false,
                                )
                                .child(ui_icon(
                                    "icons/ui/archive.svg",
                                    16.,
                                    if archive_open { ink } else { muted },
                                ))
                                .on_click(
                                    cx.listener(|a, _: &ClickEvent, w, cx| a.open_archive(w, cx)),
                                );
                                let notes_button =
                                    tool_button(
                                        "bottom-notes-btn",
                                        DOCK_TOOL - 2.,
                                        7.,
                                        if note_open { ink } else { muted },
                                        ink,
                                        hover_bg,
                                        note_open,
                                        false,
                                    )
                                    .child(ui_icon(
                                        "icons/ui/book-open.svg",
                                        16.,
                                        if note_open { ink } else { muted },
                                    ))
                                    .on_click(cx.listener(
                                        |a, _: &ClickEvent, w, cx| a.open_notes(None, w, cx),
                                    ));
                                d.child(archive_button)
                                    .child(
                                        div()
                                            .w(px(4.))
                                            .flex_none()
                                            .h(px(12.))
                                            .flex()
                                            .justify_center()
                                            .child(div().w(px(1.)).h_full().bg(muted.opacity(0.35))),
                                    )
                                    .child(notes_button)
                            })
                            .when(!self.notes_enabled(), |d| {
                                d.child(
                                    tool_button(
                                        "bottom-archive-btn",
                                        DOCK_TOOL,
                                        7.,
                                        if archive_open { ink } else { muted },
                                        ink,
                                        hover_bg,
                                        archive_open,
                                        false,
                                    )
                                    .child(ui_icon(
                                        "icons/ui/archive.svg",
                                        17.,
                                        if archive_open { ink } else { muted },
                                    ))
                                    .on_click(
                                        cx.listener(|a, _: &ClickEvent, w, cx| {
                                            a.open_archive(w, cx)
                                        }),
                                    ),
                                )
                            }),
                    ),
            )
            .child(if compact {
                more.into_any_element()
            } else {
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_GAP))
                    .mx(px(SWITCH_MARGIN))
                    .children(spaces[visible].iter().map(|s| {
                        let sid = s.id.clone();
                        let sid_ctx = s.id.clone();
                        let is_current = sid == current_space_id;
                        let icon_color = s
                            .color
                            .map(|rgb| gpui::rgb(rgb).into())
                            .unwrap_or(if is_current { ink } else { muted });
                        let mut btn = div()
                            .id(SharedString::from(format!("space-btn-{sid}")))
                            .w(px(SPACE_WIDTH))
                            .h(px(30.0))
                            .rounded(px(8.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .active(|s| s.opacity(0.76))
                            .child(space_mark(s.icon, 17.0, icon_color));
                        if is_current {
                            btn = btn
                                .bg(surface.opacity(self.motion.space()))
                                .shadow(space_shadow.clone());
                        } else {
                            btn = btn.hover(move |st| st.bg(hover_bg));
                        }
                        btn.on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.switch_space(&sid, cx);
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                                cx.stop_propagation();
                                this.open_menu(
                                    MenuKind::Space,
                                    ev.position,
                                    Some(sid_ctx.clone()),
                                    cx,
                                );
                            }),
                        )
                    }))
                    .when(overflow, |d| d.child(more))
                    .into_any_element()
            })
            .child(
                tool_button(
                    "bottom-add-btn",
                    DOCK_TOOL,
                    7.0,
                    muted,
                    ink,
                    hover_bg,
                    false,
                    false,
                )
                .child(ui_icon("icons/ui/plus.svg", 20.0, muted))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    let pos = window.mouse_position();
                    this.open_menu(MenuKind::Add, pos, None, cx);
                })),
            );

        container
            .when_some(self.activity_strip(compact, theme, cx), |d, strip| {
                d.child(strip)
            })
            .when(
                self.workspace.preferences.gumi
                    && !self.gumi_new()
                    && !self.gumi_preview()
                    && self.workspace.active_tab().is_some()
                    && !self.activity.fullscreen.active(),
                |d| {
                    let h = if compact {
                        52.
                    } else {
                        (m.height * 0.14).clamp(64., 116.)
                    };
                    d.child(
                        div()
                            .w_full()
                            .flex_none()
                            .h(px(h))
                            .child(self.gumi_scene(crate::gumi_view::Home::Rail)),
                    )
                },
            )
            .child(bottom_dock)
            .into_any_element()
    }

    fn render_bookmark_node(
        &self,
        node: &BookmarkNode,
        depth: usize,
        m: &LayoutMetrics,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match node {
            BookmarkNode::Link(item) => self.render_bookmark_link(item, depth, m, theme, cx),
            BookmarkNode::Folder(folder) => {
                self.render_bookmark_folder(folder, depth, m, theme, cx)
            }
        }
    }

    fn render_bookmark_link(
        &self,
        item: &BookmarkItem,
        depth: usize,
        m: &LayoutMetrics,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_editing = self.editing.as_deref() == Some(item.id.as_str());
        let pad_left = (depth.min(4) as f32) * 14.0 + 29.0;
        let row_h = (m.row - 5.0).max(26.0);
        let hover_bg = theme.hover;
        let mark = match self.workspace.icons.get(&item.url) {
            Some(image) => gpui::img(image).size(px(15.)).into_any_element(),
            None => site_mark(icon_for(&item.url), 15., theme.ink).into_any_element(),
        };

        if is_editing {
            return div()
                .py(px(1.0))
                .child(
                    div()
                        .h(px(row_h))
                        .pl(px(pad_left))
                        .pr(px(8.0))
                        .rounded(px(7.0))
                        .bg(theme.surface)
                        .shadow(theme.shadow())
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(18.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(mark),
                        )
                        .child(self.inline_input.clone()),
                )
                .into_any_element();
        }

        let id = item.id.clone();
        let url = item.url.clone();
        let title = item.title.clone();
        let url_mid = url.clone();
        let title_mid = title.clone();
        let id_ctx = id.clone();

        div()
            .py(px(1.0))
            .child(
                div()
                    .id(SharedString::from(format!("bm-link-{id}")))
                    .child(self.drop_zone(Zone::Bookmark(id.clone())))
                    .on_drag(self.drag_item(&id, &item.title), crate::drag::preview)
                    .h(px(row_h))
                    .pl(px(pad_left))
                    .pr(px(10.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .active(|s| s.opacity(0.76))
                    .text_color(theme.ink)
                    .child(crate::motion::hover_fill(7., hover_bg))
                    .hover(|s| s)
                    .child(
                        div()
                            .w(px(18.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(mark),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(title.clone()))
                    .on_click(cx.listener(move |this, ev: &ClickEvent, _w, cx| {
                        let target = if ev.modifiers().shift {
                            BookmarkOpenTarget::Split
                        } else {
                            BookmarkOpenTarget::New
                        };
                        this.open_bookmark(&url, Some(&title), target, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(move |this, _: &MouseDownEvent, _w, cx| {
                            cx.stop_propagation();
                            this.open_bookmark(
                                &url_mid,
                                Some(&title_mid),
                                BookmarkOpenTarget::New,
                                cx,
                            );
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                            cx.stop_propagation();
                            this.open_menu(MenuKind::BmLink, ev.position, Some(id_ctx.clone()), cx);
                        }),
                    ),
            )
            .into_any_element()
    }

    fn render_bookmark_folder(
        &self,
        folder: &BookmarkFolder,
        depth: usize,
        m: &LayoutMetrics,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let expanded = folder.expanded || self.drag.expanded.contains(&folder.id);
        let is_editing = self.editing.as_deref() == Some(folder.id.as_str());
        let pad_left = (depth.min(4) as f32) * 14.0 + 10.0;
        let row_h = (m.row - 5.0).max(26.0);
        let hover_bg = theme.hover;
        let muted = theme.muted;
        let id = folder.id.clone();
        let id_ctx = id.clone();

        let header = if is_editing {
            div()
                .py(px(1.0))
                .child(
                    div()
                        .h(px(row_h))
                        .pl(px(pad_left))
                        .pr(px(8.0))
                        .rounded(px(7.0))
                        .bg(theme.surface)
                        .shadow(theme.shadow())
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(18.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(folder_mark(false, muted)),
                        )
                        .child(self.inline_input.clone()),
                )
                .into_any_element()
        } else {
            let id_toggle = id.clone();
            let saved = folder.intact();
            let fold = id.clone();
            div()
                .py(px(1.0))
                .child(
                    div()
                        .id(SharedString::from(format!("bm-folder-{id}")))
                        .child(self.drop_zone(Zone::BookmarkFolder(id.clone())))
                        .on_drag(self.drag_item(&id, &folder.name), crate::drag::preview)
                        .h(px(row_h))
                        .pl(px(pad_left))
                        .pr(px(10.0))
                        .rounded(px(7.0))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .cursor_pointer()
                        .active(|s| s.opacity(0.76))
                        .text_color(theme.ink)
                        .child(crate::motion::hover_fill(7., hover_bg))
                        .hover(|s| s)
                        .child(
                            div()
                                .id(SharedString::from(format!("bm-fold-{id}")))
                                .child(self.motion.chevron(&id, expanded, 13., muted))
                                .on_click(cx.listener(move |a, _, _, cx| {
                                    cx.stop_propagation();
                                    a.workspace.toggle_bookmark_folder(&fold);
                                    a.motion.fold(&fold, !expanded);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .w(px(18.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    if let Some(g) =
                                        folder.saved.as_ref().filter(|_| folder.intact())
                                    {
                                        crate::toolbar::layout_icon(&g.tree, 17., muted)
                                    } else {
                                        folder_mark(expanded, muted).into_any_element()
                                    },
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(folder.name.clone()),
                        )
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            if saved {
                                this.reopen_group(&id_toggle, cx);
                                return;
                            }
                            this.workspace.toggle_bookmark_folder(&id_toggle);
                            this.motion.fold(&id_toggle, !expanded);
                            cx.notify();
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                                cx.stop_propagation();
                                this.open_menu(
                                    MenuKind::BmFolder,
                                    ev.position,
                                    Some(id_ctx.clone()),
                                    cx,
                                );
                            }),
                        ),
                )
                .into_any_element()
        };

        let mut wrap = div().flex().flex_col().child(header);
        if expanded {
            if folder.children.is_empty() {
                let parent_id = folder.id.clone();
                let empty_ml = ((depth + 1).min(4) as f32) * 14.0 + 10.0;
                wrap = wrap.child(
                    div()
                        .id(SharedString::from(format!("bm-empty-{parent_id}")))
                        .child(self.drop_zone(Zone::Bookmarks(parent_id.clone())))
                        .ml(px(empty_ml))
                        .h(px((m.row - 6.0).max(26.0)))
                        .px(px(10.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .cursor_pointer()
                        .active(|s| s.opacity(0.76))
                        .text_size(px(12.5))
                        .text_color(muted)
                        .child(crate::motion::hover_fill(8., hover_bg))
                        .hover(|s| s)
                        .child(ui_icon("icons/ui/plus.svg", 14.0, muted))
                        .child(tr("添加收藏"))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.open_bookmark_editor(None, &parent_id, None, None, window, cx);
                        })),
                );
            } else {
                for child in &folder.children {
                    wrap = wrap.child(self.render_bookmark_node(child, depth + 1, m, theme, cx));
                }
            }
        }
        wrap.into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_pinned_folder(
        &self,
        folder: &Folder,
        active_id: &str,
        compact: bool,
        m: &LayoutMetrics,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let expanded = folder.expanded || self.drag.expanded.contains(&folder.id);
        let is_editing = self.editing.as_deref() == Some(folder.id.as_str());
        let contains_active = folder.items.iter().any(|x| {
            x == active_id
                || self
                    .workspace
                    .layout()
                    .group(x)
                    .is_some_and(|g| g.anchor == *x && g.tree.contains(active_id))
        });
        let selected = !expanded && contains_active;
        let row_h = (m.row - 3.0).max(28.0);
        let hover_bg = theme.hover;
        let muted = theme.muted;
        let id = folder.id.clone();
        let id_ctx = id.clone();

        let header = if is_editing {
            div()
                .py(px(1.0))
                .child(
                    div()
                        .h(px(row_h))
                        .pl(px(10.0))
                        .pr(px(8.0))
                        .rounded(px(8.0))
                        .bg(theme.surface)
                        .shadow(theme.shadow())
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .w(px(18.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(folder_mark(false, muted)),
                        )
                        .child(self.inline_input.clone()),
                )
                .into_any_element()
        } else {
            let id_toggle = id.clone();
            let mut row = div()
                .id(SharedString::from(format!("pinned-folder-{id}")))
                .when(!selected, |d| {
                    d.child(crate::motion::hover_fill(8., hover_bg))
                })
                .child(self.drop_zone(Zone::Folder(id.clone())))
                .on_drag(self.drag_item(&id, &folder.name), crate::drag::preview)
                .h(px(row_h))
                .rounded(px(8.0))
                .flex()
                .items_center()
                .when(compact, |d| d.justify_center())
                .when(!compact, |d| d.pl(px(10.0)).pr(px(10.0)).gap(px(10.0)))
                .cursor_pointer()
                .active(|s| s.opacity(0.76))
                .text_color(theme.ink)
                .child(
                    div()
                        .w(px(18.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(folder_mark(expanded, muted)),
                )
                .when(!compact, |d| {
                    d.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(folder.name.clone()),
                    )
                    .child(self.motion.chevron(&id, expanded, 15., muted))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    if compact {
                        this.peek = true;
                        if let Some(f) = this.workspace.folders.get_mut(&id_toggle) {
                            f.expanded = true;
                        }
                    } else if let Some(f) = this.workspace.folders.get_mut(&id_toggle) {
                        f.expanded = !f.expanded;
                        this.motion.fold(&id_toggle, f.expanded);
                    }
                    cx.notify();
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        this.open_menu(MenuKind::Folder, ev.position, Some(id_ctx.clone()), cx);
                    }),
                );
            if selected {
                row = row
                    .bg(theme.surface)
                    .shadow(theme.shadow())
                    .font_weight(FontWeight::MEDIUM);
            } else {
                row = row.hover(|s| s);
            }
            div().py(px(1.0)).child(row).into_any_element()
        };

        let mut wrap = div().flex().flex_col().child(header);
        let show_children = expanded && (!compact || contains_active);
        if show_children {
            if folder.items.is_empty() {
                let fid = folder.id.clone();
                wrap = wrap.child(
                    div()
                        .id(SharedString::from(format!("pinned-empty-{fid}")))
                        .child(self.drop_zone(Zone::List(fid.clone())))
                        .ml(px(10.0))
                        .h(px((m.row - 6.0).max(26.0)))
                        .px(px(10.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .cursor_pointer()
                        .active(|s| s.opacity(0.76))
                        .text_size(px(12.5))
                        .text_color(muted)
                        .child(crate::motion::hover_fill(8., hover_bg))
                        .hover(|s| s)
                        .child(ui_icon("icons/ui/plus.svg", 15.0, muted))
                        .child(tr("添加标签页"))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.open_command(CommandMode::New, Some(fid.clone()), window, cx);
                        })),
                );
            } else {
                for tid in &folder.items {
                    if let Some(tab) = self.workspace.tabs.get(tid).cloned() {
                        wrap = wrap.child(self.render_tab_row(
                            &tab, &folder.id, active_id, compact, true, m, theme, cx,
                        ));
                    }
                }
            }
        }
        wrap.into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_tab_row(
        &self,
        tab: &Tab,
        group: &str,
        active_id: &str,
        compact: bool,
        in_folder: bool,
        m: &LayoutMetrics,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = tab.id.clone();
        let label = tab.title();
        let is_active = id == active_id;
        let is_editing = self.editing.as_deref() == Some(id.as_str());
        let is_pinned = group != "today";
        if let Some(g) = self.workspace.layout().group(&id) {
            if g.anchor != id {
                return div().into_any_element();
            }
            return self.compound(g, compact, in_folder, m, theme, cx);
        }
        let home_return = tab
            .home
            .as_ref()
            .filter(|h| h.as_str() != tab.url())
            .cloned();

        let row_h = (m.row - 3.0).max(28.0);
        let pl = if compact {
            0.0
        } else if in_folder {
            34.0
        } else {
            10.0
        };
        let icon_sz = if in_folder { 15.0 } else { 17.0 };
        let icon = icon_for(tab.home.as_deref().unwrap_or_else(|| tab.url()));
        let hover_bg = theme.hover;
        let muted = theme.muted;
        let ink = theme.ink;

        if is_editing {
            return div()
                .py(px(1.0))
                .child(
                    div()
                        .h(px(row_h))
                        .pl(px(pl))
                        .pr(px(8.0))
                        .rounded(px(8.0))
                        .bg(theme.surface)
                        .shadow(theme.shadow())
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .w(px(18.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(site_mark(icon, icon_sz, ink)),
                        )
                        .child(self.inline_input.clone()),
                )
                .into_any_element();
        }

        let group_name = SharedString::from(format!("tab-row-{id}"));
        let id_select = id.clone();
        let id_dbl = id.clone();
        let id_mid = id.clone();
        let id_ctx = id.clone();
        let id_close = id.clone();
        let id_home = id.clone();
        let label_for_dbl = label.clone();

        let page = self.live.get(&id);
        let audio = (tab.muted || page.is_some_and(|p| p.playing)).then_some(tab.muted);
        let favicon = page
            .and_then(|p| p.favicon.as_ref())
            .filter(|(url, _)| url == tab.url() && home_return.is_none());
        let mark = match favicon.map(|(_, image)| image.clone()).or_else(|| {
            self.workspace
                .icons
                .get(tab.home.as_deref().unwrap_or_else(|| tab.url()))
        }) {
            Some(image) => gpui::img(image).size(px(icon_sz)).into_any_element(),
            None => site_mark(icon, icon_sz, ink).into_any_element(),
        };
        let audio_id = id.clone();
        let mut icon_el = div()
            .id(SharedString::from(format!("tab-icon-{id}")))
            .w(px(18.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(mark);

        if let Some(home_url) = home_return {
            icon_el = icon_el.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _w, cx| {
                    cx.stop_propagation();
                    this.navigate_tab(&id_home, &home_url, cx);
                    this.select_tab(&id_home, false, cx);
                }),
            );
        }

        let mut row = div()
            .id(SharedString::from(format!("tab-row-el-{id}")))
            .when(is_active, |d| {
                d.opacity(0.65 + 0.35 * self.motion.composition())
            })
            .when(!is_active, |d| {
                d.child(crate::motion::hover_fill(8., hover_bg))
            })
            .child(self.drop_zone(Zone::Tab(id.clone())))
            .on_drag(self.drag_item(&id, &label), crate::drag::preview)
            .group(group_name.clone())
            .relative()
            .h(px(row_h))
            .rounded(px(8.0))
            .flex()
            .items_center()
            .cursor_pointer()
            .active(|s| s.opacity(0.76))
            .text_color(if tab.sleeping { muted } else { ink })
            .when(compact, |d| d.justify_center())
            .when(!compact, |d| {
                d.pl(px(pl))
                    .pr(px(if !tab.sleeping { 32.0 } else { 10.0 }))
                    .gap(px(10.0))
            })
            .child(icon_el)
            .when_some(audio.filter(|_| !compact), |row, muted| {
                row.child(
                    div()
                        .id(SharedString::from(format!("sound-{id}")))
                        .flex_none()
                        .rounded_md()
                        .hover(move |s| s.bg(hover_bg))
                        .child(ui_icon(
                            if muted {
                                "icons/ui/mute.svg"
                            } else {
                                "icons/ui/volume.svg"
                            },
                            16.,
                            ink,
                        ))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_mute(&audio_id, cx);
                        })),
                )
            })
            .when(!compact, |d| {
                d.child(div().flex_1().min_w_0().truncate().child(label))
            })
            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                if !compact && ev.click_count() >= 2 {
                    this.begin_rename(&id_dbl, &label_for_dbl, window, cx);
                } else {
                    this.select_tab(&id_select, ev.modifiers().shift, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseDownEvent, _w, cx| {
                    cx.stop_propagation();
                    this.close_tab(&id_mid, false, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                    cx.stop_propagation();
                    this.open_menu(MenuKind::Tab, ev.position, Some(id_ctx.clone()), cx);
                }),
            );

        if is_active {
            row = row
                .bg(theme.surface.opacity(0.4 + 0.6 * self.motion.selection()))
                .shadow(theme.shadow())
                .font_weight(FontWeight::MEDIUM);
        } else {
            row = row.hover(move |s| s.text_color(ink));
        }

        row = row.children(self.note_badge(&tab.id, tab.url(), theme, cx));
        if !compact && !tab.sleeping {
            let close_icon = if is_pinned {
                "icons/ui/minus.svg"
            } else {
                "icons/ui/x.svg"
            };
            let close_btn = div()
                .id(SharedString::from(format!("tab-close-{id}")))
                .absolute()
                .right(px(6.0))
                .w(px(23.0))
                .h(px(23.0))
                .rounded(px(5.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .active(|s| s.opacity(0.76))
                .when(!is_active, |d| {
                    d.opacity(0.0).group_hover(group_name, |s| s.opacity(1.0))
                })
                .hover(move |s| s.bg(hover_bg))
                .child(ui_icon(close_icon, 15.0, muted))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.close_tab(&id_close, false, cx);
                }));
            row = row.child(close_btn);
        }

        div().py(px(1.0)).child(row).into_any_element()
    }
}

#[derive(Clone)]
pub(crate) struct PaneTip(
    pub String,
    pub gpui::Hsla,
    pub gpui::Hsla,
    pub crate::browser::Markers,
);
impl gpui::Render for PaneTip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .child(MugiApp::mark_overlay(self.3.clone(), 6., self.1))
            .max_w(px(400.))
            .bg(self.1)
            .text_color(self.2)
            .rounded_md()
            .p_2()
            .text_xs()
            .child(self.0.clone())
    }
}
impl MugiApp {
    fn compound(
        &self,
        g: &crate::split::Group,
        compact: bool,
        nested: bool,
        m: &LayoutMetrics,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use gpui::relative;
        let mut tree = g.tree.clone();
        tree.equalize();
        let selected = tree.contains(&self.workspace.layout().active);
        let rows = tree.span(false);
        let height = rows as f32 * (m.row - 4.).max(27.);
        let ink = theme.ink;
        let hover = theme.hover;
        let inset = if nested && !compact { 24. } else { 0. };
        let grip = if compact { 7. } else { 15. };
        let grid_width = m.side_size - 2. * m.pad - inset - grip - 4.;
        let mut grid = div().relative().flex_1().min_w_0().h(px(height));
        let plan = tree.plan(crate::split::Rect::size(1., 1.), 0.);
        for (id, r) in plan.pages {
            let Some(t) = self.workspace.tabs.get(id) else {
                continue;
            };
            let page = self.live.get(id);
            let label = t.title();
            let active = selected && id == g.focus;
            let audio = t.muted || page.is_some_and(|p| p.playing);
            // Reserve the right edge for closing even in a four-column group.
            let width = grid_width * r.w - 2.;
            let narrow = compact || width < if audio { 78. } else { 62. };
            let sz = if compact {
                (m.rail * r.w - 5.).clamp(6., 12.)
            } else if narrow {
                (width - 20.).clamp(10., 15.)
            } else {
                15.
            };
            let mark = page
                .and_then(|p| p.favicon.as_ref())
                .filter(|(u, _)| u == t.url())
                .map(|(_, img)| img.clone())
                .or_else(|| self.workspace.icons.get(t.url()));
            let icon = if let Some(img) = mark {
                gpui::img(img).size(px(sz)).into_any_element()
            } else {
                site_mark(icon_for(t.url()), sz, ink).into_any_element()
            };
            let busy = page.is_some_and(|p| p.loading);
            let mid = id.to_owned();
            let close = mid.clone();
            let ctx = mid.clone();
            let sel = mid.clone();
            let hi = mid.clone();
            let mute = mid.clone();
            let tip = PaneTip(
                format!("{}\n{}", label, t.url()),
                theme.surface,
                ink,
                self.markers.clone(),
            );
            let cell = div()
                .id(SharedString::from(format!("pane-{id}")))
                .relative()
                .size_full()
                .overflow_hidden()
                .rounded(px(6.))
                .flex()
                .items_center()
                .when(compact, |d| d.justify_center())
                .when(!compact && narrow, |d| d.pl(px(2.)))
                .when(!narrow, |d| d.pl(px(5.)).pr(px(2.)).gap(px(3.)))
                .cursor_pointer()
                .text_color(if active { ink } else { theme.muted })
                .text_xs()
                .when(active, |d| {
                    d.bg(theme.surface.opacity(0.5 + 0.5 * self.motion.selection()))
                        .shadow(theme.shadow())
                        .font_weight(FontWeight::MEDIUM)
                })
                .when(!active, |d| d.hover(move |s| s.bg(hover)))
                .when(!selected && id == g.focus, |d| {
                    d.bg(theme.surface.opacity(0.28))
                })
                .child(self.drop_zone(Zone::Member(id.into())))
                .on_drag(self.drag_item(id, &label), crate::drag::preview)
                .child(div().flex_none().child(icon))
                .when(!compact, |d| {
                    d.child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .when(!narrow, |d| d.child(label)),
                    )
                })
                .children(self.note_badge(id, t.url(), theme, cx))
                .when(busy, |d| {
                    d.child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .w_full()
                            .h(px(2.))
                            .bg(gpui::rgb(0x659aff)),
                    )
                })
                .when(audio, |d| {
                    d.child(
                        div()
                            .id(SharedString::from(format!("pane-sound-{id}")))
                            .flex_none()
                            .rounded_md()
                            .bg(theme.surface)
                            .when(compact, |d| d.absolute().bottom_0().right_0())
                            .when(narrow && !compact, |d| {
                                d.absolute().bottom_0().left(px(sz - 5.))
                            })
                            .child(ui_icon(
                                if t.muted {
                                    "icons/ui/mute.svg"
                                } else {
                                    "icons/ui/volume.svg"
                                },
                                if narrow { 10. } else { 13. },
                                ink,
                            ))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |a, _, _, cx| {
                                cx.stop_propagation();
                                a.toggle_mute(&mute, cx);
                            })),
                    )
                })
                .when(!compact, |d| {
                    d.child(
                        div()
                            .id(SharedString::from(format!("pane-close-{id}")))
                            .flex_none()
                            .w(px(if narrow { 16. } else { 19. }))
                            .h(px(19.))
                            .rounded(px(5.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .hover(move |s| s.bg(hover))
                            .active(|s| s.opacity(0.76))
                            .child(ui_icon("icons/ui/x.svg", 13., theme.muted))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |a, _, _, cx| {
                                cx.stop_propagation();
                                a.close_tab(&close, false, cx);
                            })),
                    )
                })
                .tooltip(move |_, cx| cx.new(|_| tip.clone()).into())
                .on_hover(cx.listener(move |a, on: &bool, _, cx| {
                    if *on {
                        a.pane_hover = Some(hi.clone());
                    } else if a.pane_hover.as_ref() == Some(&hi) {
                        a.pane_hover = None;
                    }
                    cx.notify();
                }))
                .on_click(cx.listener(move |a, _, _, cx| {
                    a.select_tab(&sel, false, cx);
                    if let Some(p) = a.live.get(&sel) {
                        let _ = p.host.focus();
                    }
                }))
                .on_mouse_down(
                    MouseButton::Middle,
                    cx.listener(move |a, _, _, cx| {
                        cx.stop_propagation();
                        a.close_tab(&mid, true, cx);
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |a, e: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        a.open_menu(MenuKind::Tab, e.position, Some(ctx.clone()), cx);
                    }),
                );
            grid = grid.child(
                div()
                    .absolute()
                    .left(relative(r.x))
                    .top(relative(r.y))
                    .w(relative(r.w))
                    .h(relative(r.h))
                    .p(px(1.))
                    .child(cell),
            );
        }
        let mut drag = self.drag_item(&g.anchor, tr("分屏组合"));
        drag.whole = true;
        let focus = g.focus.clone();
        div()
            .pl(px(inset))
            .py(px(1.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .rounded(px(9.))
                    .p(px(2.))
                    .bg(theme.hover)
                    .when(selected, |d| {
                        d.opacity(0.6 + 0.4 * self.motion.composition())
                    })
                    .child(
                        div()
                            .id(SharedString::from(format!("split-grip-{}", g.anchor)))
                            .relative()
                            .child(self.drop_zone(Zone::Tab(g.anchor.clone())))
                            .w(px(grip))
                            .flex_none()
                            .h(px(height))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(crate::toolbar::layout_icon(
                                &g.tree,
                                if compact { 6. } else { 12. },
                                theme.muted,
                            ))
                            .on_drag(drag, crate::drag::preview)
                            .on_click(
                                cx.listener(move |a, _, _, cx| a.select_tab(&focus, false, cx)),
                            ),
                    )
                    .child(grid),
            )
            .into_any_element()
    }
}
