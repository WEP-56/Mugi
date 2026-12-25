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

impl MugiApp {
    pub(crate) fn render_sidebar(
        &mut self,
        theme: &Theme,
        m: &LayoutMetrics,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let drawer = (m.narrow || !self.sidebar_open) && self.peek;
        let compact = m.narrow && !self.peek;
        let sidebar_toolbar = self.workspace.toolbar_mode == ToolbarMode::Sidebar;
        let hidden_desktop = !m.narrow && !self.sidebar_open && !self.peek;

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

        let space = self.workspace.current_space().clone();
        let active_id = space.active.clone();
        let split_pair = space.split.clone();
        let favorites = self.workspace.favorites.clone();
        let bookmarks = self.workspace.bookmarks.clone();
        let bookmarks_expanded = self.workspace.bookmarks_expanded;
        let spaces = self.workspace.spaces.clone();
        let current_space_id = self.workspace.current.clone();
        let pinned_ids = space.pinned.clone();
        let today_ids = space.today.clone();
        let has_active = self.workspace.active_tab().is_some();

        let mut container = div()
            .id("mugi-sidebar")
            .absolute()
            .top(px(top_offset))
            .left(px(if drawer { 6.0 } else { 0.0 }))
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
                .occlude();
        } else if sidebar_toolbar {
            container = container.pt(px(0.0));
        }

        // Integrated sidebar toolbar (when toolbar_mode == Sidebar)
        if sidebar_toolbar {
            let split_on = split_pair.is_some();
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
                        let split_color = if split_on { ink } else { muted };
                        let mut split_btn = tool_button(
                            "side-split-btn",
                            28.0,
                            7.0,
                            split_color,
                            ink,
                            hover_bg,
                            split_on,
                            !has_active,
                        )
                        .child(ui_icon(
                            "icons/ui/columns-2.svg",
                            16.5,
                            split_color,
                        ));
                        if has_active {
                            split_btn = split_btn.on_click(cx.listener(
                                |this, _: &ClickEvent, window, cx| {
                                    this.toggle_split_view(window, cx);
                                },
                            ));
                        }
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
                                .child(split_btn),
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
                    .child(self.drop_zone(Zone::Bookmark(id.clone())))
                    .on_drag(self.drag_item(&id, &item.title), |item, _, _, cx| {
                        cx.new(|_| item.clone())
                    })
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
                    .hover(move |s| s.bg(fav_hover_bg))
                    .child(site_mark_for_favorite(icon, theme.ink, compact))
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

        // Scrollable body: Bookmarks Tree + Pinned Tabs + Temporary (Today) Tabs
        let mut scroll_body = div()
            .flex()
            .flex_col()
            .w_full()
            .pt(px(sections_pt))
            .px(px(pad))
            .pb(px(8.0));

        // Section 1: Space Bookmarks Directory Tree (hidden in compact rail)
        if !compact {
            let muted = theme.muted;
            let ink = theme.ink;
            let hover_bg = theme.hover;
            let chev = if bookmarks_expanded {
                "icons/ui/chevron-down.svg"
            } else {
                "icons/ui/chevron-right.svg"
            };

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
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(muted)
                            .hover(move |s| s.text_color(ink).bg(hover_bg))
                            .child("收藏夹")
                            .child(ui_icon(chev, 13.0, muted))
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.workspace.bookmarks_expanded =
                                    !this.workspace.bookmarks_expanded;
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
                            .child("固定标签页"),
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
                pinned_section = pinned_section.child(self.render_pinned_folder(
                    &folder,
                    &active_id,
                    &split_pair,
                    compact,
                    m,
                    theme,
                    cx,
                ));
            } else if let Some(tab) = self.workspace.tabs.get(id).cloned() {
                pinned_section = pinned_section.child(self.render_tab_row(
                    &tab,
                    "pinned",
                    &active_id,
                    &split_pair,
                    compact,
                    false,
                    m,
                    theme,
                    cx,
                ));
            }
        }
        scroll_body = scroll_body.child(pinned_section);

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
                    .text_color(muted)
                    .hover(move |s| s.bg(hover_bg))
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
                        d.child(div().flex_1().truncate().child("新建标签页"))
                            .child(kbd_badge("Ctrl T", muted))
                    })
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_command(CommandMode::New, None, window, cx);
                    })),
            );
        }
        for id in &today_ids {
            if let Some(tab) = self.workspace.tabs.get(id).cloned() {
                today_section = today_section.child(self.render_tab_row(
                    &tab,
                    "today",
                    &active_id,
                    &split_pair,
                    compact,
                    false,
                    m,
                    theme,
                    cx,
                ));
            }
        }
        scroll_body = scroll_body.child(today_section);

        container = container.child(
            div()
                .id("sidebar-scroll-area")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.sidebar_scroll)
                .child(scroll_body),
        );

        // Bottom dock: Archive | Space Switcher Icons | Add (no SidebarCat)
        let muted = theme.muted;
        let ink = theme.ink;
        let hover_bg = theme.hover;
        let surface = theme.surface;
        let space_shadow = theme.shadow();
        let archive_open = matches!(self.panel, Some(Panel::Archive));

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
                tool_button(
                    "bottom-archive-btn",
                    32.0,
                    7.0,
                    if archive_open { ink } else { muted },
                    ink,
                    hover_bg,
                    archive_open,
                    false,
                )
                .child(ui_icon(
                    "icons/ui/archive.svg",
                    18.0,
                    if archive_open { ink } else { muted },
                ))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_archive(window, cx);
                })),
            )
            .when(!compact, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .px(px(5.0))
                        .mx(px(3.0))
                        .children(spaces.iter().map(|s| {
                            let sid = s.id.clone();
                            let sid_ctx = s.id.clone();
                            let is_current = sid == current_space_id;
                            let icon_color = if is_current { ink } else { muted };
                            let mut btn = div()
                                .id(SharedString::from(format!("space-btn-{sid}")))
                                .w(px(32.0))
                                .h(px(30.0))
                                .rounded(px(8.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .child(space_mark(s.icon, 17.0, icon_color));
                            if is_current {
                                btn = btn.bg(surface).shadow(space_shadow.clone());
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
                        })),
                )
            })
            .child(
                tool_button(
                    "bottom-add-btn",
                    32.0,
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

        container.child(bottom_dock).into_any_element()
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
        let icon = icon_for(&item.url);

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
                                .child(site_mark(icon, 15.0, theme.ink)),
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
                    .on_drag(self.drag_item(&id, &item.title), |item, _, _, cx| {
                        cx.new(|_| item.clone())
                    })
                    .h(px(row_h))
                    .pl(px(pad_left))
                    .pr(px(10.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .text_color(theme.ink)
                    .hover(move |s| s.bg(hover_bg))
                    .child(
                        div()
                            .w(px(18.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(site_mark(icon, 15.0, theme.ink)),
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
        let is_editing = self.editing.as_deref() == Some(folder.id.as_str());
        let pad_left = (depth.min(4) as f32) * 14.0 + 10.0;
        let row_h = (m.row - 5.0).max(26.0);
        let hover_bg = theme.hover;
        let muted = theme.muted;
        let id = folder.id.clone();
        let id_ctx = id.clone();
        let chev = if folder.expanded {
            "icons/ui/chevron-down.svg"
        } else {
            "icons/ui/chevron-right.svg"
        };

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
            div()
                .py(px(1.0))
                .child(
                    div()
                        .id(SharedString::from(format!("bm-folder-{id}")))
                        .child(self.drop_zone(Zone::Bookmarks(id.clone())))
                        .on_drag(self.drag_item(&id, &folder.name), |item, _, _, cx| {
                            cx.new(|_| item.clone())
                        })
                        .h(px(row_h))
                        .pl(px(pad_left))
                        .pr(px(10.0))
                        .rounded(px(7.0))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .cursor_pointer()
                        .text_color(theme.ink)
                        .hover(move |s| s.bg(hover_bg))
                        .child(ui_icon(chev, 13.0, muted))
                        .child(
                            div()
                                .w(px(18.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(folder_mark(folder.expanded, muted)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(folder.name.clone()),
                        )
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.workspace.toggle_bookmark_folder(&id_toggle);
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
        if folder.expanded {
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
                        .text_size(px(12.5))
                        .text_color(muted)
                        .hover(move |s| s.bg(hover_bg))
                        .child(ui_icon("icons/ui/plus.svg", 14.0, muted))
                        .child("添加收藏")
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
        split_pair: &Option<(String, String)>,
        compact: bool,
        m: &LayoutMetrics,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_editing = self.editing.as_deref() == Some(folder.id.as_str());
        let selected = !folder.expanded && folder.items.iter().any(|x| x == active_id);
        let row_h = (m.row - 3.0).max(28.0);
        let hover_bg = theme.hover;
        let muted = theme.muted;
        let id = folder.id.clone();
        let id_ctx = id.clone();
        let chev = if folder.expanded {
            "icons/ui/chevron-down.svg"
        } else {
            "icons/ui/chevron-right.svg"
        };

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
                .child(self.drop_zone(Zone::Folder(id.clone())))
                .on_drag(self.drag_item(&id, &folder.name), |item, _, _, cx| {
                    cx.new(|_| item.clone())
                })
                .h(px(row_h))
                .rounded(px(8.0))
                .flex()
                .items_center()
                .when(compact, |d| d.justify_center())
                .when(!compact, |d| d.pl(px(10.0)).pr(px(10.0)).gap(px(10.0)))
                .cursor_pointer()
                .text_color(theme.ink)
                .child(
                    div()
                        .w(px(18.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(folder_mark(folder.expanded, muted)),
                )
                .when(!compact, |d| {
                    d.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(folder.name.clone()),
                    )
                    .child(ui_icon(chev, 15.0, muted))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    if compact {
                        this.peek = true;
                        if let Some(f) = this.workspace.folders.get_mut(&id_toggle) {
                            f.expanded = true;
                        }
                    } else if let Some(f) = this.workspace.folders.get_mut(&id_toggle) {
                        f.expanded = !f.expanded;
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
                row = row.hover(move |s| s.bg(hover_bg));
            }
            div().py(px(1.0)).child(row).into_any_element()
        };

        let mut wrap = div().flex().flex_col().child(header);
        let show_children =
            folder.expanded && (!compact || folder.items.iter().any(|x| x == active_id));
        if show_children {
            if folder.items.is_empty() {
                let fid = folder.id.clone();
                wrap = wrap.child(
                    div()
                        .id(SharedString::from(format!("pinned-empty-{fid}")))
                        .child(self.drop_zone(Zone::Folder(fid.clone())))
                        .ml(px(10.0))
                        .h(px((m.row - 6.0).max(26.0)))
                        .px(px(10.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .cursor_pointer()
                        .text_size(px(12.5))
                        .text_color(muted)
                        .hover(move |s| s.bg(hover_bg))
                        .child(ui_icon("icons/ui/plus.svg", 15.0, muted))
                        .child("添加标签页")
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.open_command(CommandMode::New, Some(fid.clone()), window, cx);
                        })),
                );
            } else {
                for tid in &folder.items {
                    if let Some(tab) = self.workspace.tabs.get(tid).cloned() {
                        wrap = wrap.child(self.render_tab_row(
                            &tab, &folder.id, active_id, split_pair, compact, true, m, theme, cx,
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
        split_pair: &Option<(String, String)>,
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
        let is_partner = split_pair
            .as_ref()
            .map(|(a, b)| (a == &id || b == &id) && !is_active)
            .unwrap_or(false);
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

        let mut icon_el = div()
            .id(SharedString::from(format!("tab-icon-{id}")))
            .w(px(18.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(site_mark(icon, icon_sz, ink));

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
            .child(self.drop_zone(Zone::Tab(id.clone())))
            .on_drag(self.drag_item(&id, &label), |item, _, _, cx| {
                cx.new(|_| item.clone())
            })
            .group(group_name.clone())
            .relative()
            .h(px(row_h))
            .rounded(px(8.0))
            .flex()
            .items_center()
            .cursor_pointer()
            .text_color(if tab.sleeping { muted } else { ink })
            .when(compact, |d| d.justify_center())
            .when(!compact, |d| {
                d.pl(px(pl))
                    .pr(px(if !tab.sleeping { 32.0 } else { 10.0 }))
                    .gap(px(10.0))
            })
            .child(icon_el)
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
                .bg(theme.surface)
                .shadow(theme.shadow())
                .font_weight(FontWeight::MEDIUM);
        } else if is_partner {
            row = row.bg(hover_bg);
        } else {
            row = row.hover(move |s| s.bg(hover_bg));
        }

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
