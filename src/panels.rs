use crate::i18n::tr;
use std::rc::Rc;

use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, Pixels, Point,
    SharedString, Window, deferred, div, prelude::*, px,
};

use crate::MugiApp;
use crate::components::{kbd_badge, menu_switch, site_mark, space_mark, tool_button, ui_icon};
use crate::sites::{SiteIcon, domain, icon_for, parse_address};
use crate::theme::{LayoutMetrics, Theme, ThemeMode};
use crate::workspace::{ALL_SPACE_ICONS, Placement, SpaceIcon, ToolbarMode, relative_time};
use crate::{BookmarkOpenTarget, CommandMode, MenuKind, Panel, SHORTCUTS};

type MenuCallback = Rc<dyn Fn(&mut MugiApp, &mut Window, &mut Context<MugiApp>)>;

#[derive(Clone)]
enum MenuIcon {
    Provider(crate::search::Provider),
    Ui(&'static str),
    Site(SiteIcon),
    Image(std::sync::Arc<gpui::Image>),
    Space(SpaceIcon),
}

struct MenuAction {
    icon: MenuIcon,
    label: String,
    key_hint: Option<&'static str>,
    next: bool,
    checked: Option<bool>,
    run: MenuCallback,
}

impl MenuAction {
    fn ui(
        icon: &'static str,
        label: impl Into<String>,
        run: impl Fn(&mut MugiApp, &mut Window, &mut Context<MugiApp>) + 'static,
    ) -> Self {
        Self {
            icon: MenuIcon::Ui(icon),
            label: label.into(),
            key_hint: None,
            next: false,
            checked: None,
            run: Rc::new(run),
        }
    }

    fn key(mut self, hint: &'static str) -> Self {
        self.key_hint = Some(hint);
        self
    }

    fn with_next(mut self) -> Self {
        self.next = true;
        self
    }

    fn with_checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }
}

fn render_menu_icon(icon: &MenuIcon, color: gpui::Hsla) -> AnyElement {
    match icon {
        MenuIcon::Provider(item) => item.logo(color),
        MenuIcon::Ui(path) => ui_icon(path, 16.0, color).into_any_element(),
        MenuIcon::Image(image) => gpui::img(image.clone()).size(px(16.)).into_any_element(),
        MenuIcon::Site(site) => site_mark(*site, 16.0, color).into_any_element(),
        MenuIcon::Space(space) => space_mark(*space, 16.0, color).into_any_element(),
    }
}

// Keep browser panels above Quiet's floating editor controls (design/layer.rs).
const SHELL_PANEL: usize = 31;

impl MugiApp {
    fn render_find_panel(
        &self,
        theme: &Theme,
        _m: &LayoutMetrics,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id("find-page-panel")
            .w(px(360.))
            .p(px(14.))
            .gap(px(10.))
            .flex()
            .flex_col()
            .rounded(px(12.))
            .bg(theme.surface)
            .shadow(theme.shadow())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(tr("在页面中查找"))
                    .child(tr("Esc 关闭")),
            )
            .child(self.find_input.clone())
            .into_any_element()
    }
    fn site_menu_icon(&self, url: &str) -> MenuIcon {
        self.workspace
            .icons
            .get(url)
            .map(MenuIcon::Image)
            .unwrap_or_else(|| MenuIcon::Site(icon_for(url)))
    }

    pub(crate) fn render_overlays(
        &mut self,
        theme: &Theme,
        m: &LayoutMetrics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut layers = Vec::new();

        if let Some(panel) = self.panel.clone() {
            let backdrop = match &panel {
                Panel::Menu { .. } | Panel::Notes | Panel::Archive | Panel::Activity(_) => {
                    gpui::hsla(0.0, 0.0, 0.0, 0.0)
                }
                _ => theme.backdrop,
            };
            let is_menu = matches!(panel, Panel::Menu { .. } | Panel::Activity(_));
            let is_command = matches!(panel, Panel::Command { .. });
            let is_archive = matches!(panel, Panel::Archive | Panel::Notes);

            let content: AnyElement = match panel {
                Panel::Menu { kind, point, id } => {
                    self.render_action_menu(kind, point, id.as_deref(), theme, m, window, cx)
                }
                Panel::Command { mode, folder } => {
                    self.render_command_panel(mode, folder.as_deref(), theme, m, cx)
                }
                Panel::BookmarkEditor { item_id, parent_id } => {
                    self.render_bookmark_editor(item_id.as_deref(), &parent_id, theme, m, cx)
                }
                Panel::Activity(media) => self.activity_panel(media, theme, m, cx),
                Panel::Extension => self.extension_popup(theme, window, cx),
                Panel::Settings => self.settings_popup(theme, window, cx),
                Panel::Find => self.render_find_panel(theme, m, cx),
                Panel::Notes => self.notes_panel(theme, m, cx),
                Panel::Archive => self.render_archive_panel(theme, m, cx),
                Panel::History => self.history_panel(theme, m, cx),
                Panel::SiteInfo(info) => self.site_info_panel(info, theme, m, cx),
                Panel::SpaceEditor { id } => self.render_space_editor(id.as_deref(), theme, m, cx),
                Panel::Shortcuts => self.render_shortcuts_dialog(theme, m, cx),
                Panel::DeleteSpace => self.render_confirm_dialog(true, theme, m, cx),
                Panel::ClearArchive => self.render_confirm_dialog(false, theme, m, cx),
            };

            let mut layer = div()
                .id("panel-overlay-layer")
                .opacity(0.4 + 0.6 * self.motion.panel())
                .absolute()
                .inset_0()
                .bg(backdrop)
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _w, cx| {
                        this.close_panel(cx);
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _: &MouseDownEvent, _w, cx| {
                        this.close_panel(cx);
                    }),
                );

            if is_menu {
                layer = layer.child(content);
            } else if is_command {
                if self.gumi_new() {
                    layer = layer
                        .top(px(m.bar))
                        .bg(theme.surface)
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .child(self.gumi_scene(crate::gumi_view::Home::Search)),
                        )
                        .child(
                            div()
                                .absolute()
                                .right(px(22.))
                                .bottom(px(18.))
                                .text_color(theme.muted)
                                .id("gumi-return")
                                .text_size(px(13.))
                                .cursor_pointer()
                                .child(tr("Esc  ·  返回"))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|app, _, w, cx| {
                                        cx.stop_propagation();
                                        app.close_panel(cx);
                                        w.focus(&app.focus_handle, cx);
                                    }),
                                ),
                        );
                }
                let top_pad = (m.height * 0.22).min(240.0).max(48.0);
                layer = layer
                    .flex()
                    .justify_center()
                    .items_start()
                    .pt(px(top_pad - 10. * (1. - self.motion.panel())))
                    .px(px(12.0))
                    .child(content);
            } else if is_archive {
                let bottom_pad = (m.height * 0.07).min(58.0).max(16.0);
                layer = layer
                    .flex()
                    .justify_start()
                    .items_end()
                    .pl(px(12.0))
                    .pb(px(bottom_pad - 8. * (1. - self.motion.panel())))
                    .child(content);
            } else {
                layer = layer
                    .flex()
                    .justify_center()
                    .items_center()
                    .p(px(12.0))
                    .child(content);
            }

            layers.push(
                deferred(layer)
                    .with_priority(SHELL_PANEL)
                    .into_any_element(),
            );
        }

        if let Some(notice) = self.notice.clone() {
            let ink = theme.ink;
            let surface = theme.surface;
            let frame = theme.frame;
            let toast = div()
                .id("toast-layer")
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(16. + 10. * self.motion.toast()))
                .opacity(self.motion.toast())
                .flex()
                .justify_center()
                .child(
                    div()
                        .id("toast-pill")
                        .child(self.overlay_marker(9., ink))
                        .px(px(18.0))
                        .py(px(10.0))
                        .rounded(px(9.0))
                        .bg(ink)
                        .text_color(surface)
                        .text_size(px(13.0))
                        .shadow(theme.float_shadow())
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .occlude()
                        .child(notice.text.clone())
                        .when(notice.undo_snapshot.is_some(), |d| {
                            d.child(
                                div()
                                    .id("toast-undo-btn")
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(5.0))
                                    .bg(surface)
                                    .text_color(ink)
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .hover(move |s| s.bg(frame))
                                    .child(tr("撤销"))
                                    .child(ui_icon("icons/ui/rotate-ccw.svg", 14.0, ink))
                                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                        this.undo_notice(cx);
                                    })),
                            )
                        }),
                );
            layers.push(
                deferred(toast)
                    .with_priority(SHELL_PANEL + 1)
                    .into_any_element(),
            );
        }

        layers
    }

    fn zoom_row(&self, percent: u16, theme: &Theme, cx: &Context<Self>) -> AnyElement {
        let control = |id: &'static str, step: i8, disabled: bool| {
            tool_button(
                id,
                28.,
                6.,
                theme.ink,
                theme.ink,
                theme.frame,
                false,
                disabled,
            )
            .when(!disabled, |d| {
                d.on_click(cx.listener(move |app, _: &ClickEvent, _, cx| {
                    app.adjust_zoom(step, cx);
                }))
            })
        };
        div()
            .w_full()
            .h(px(36.))
            .flex_none()
            .pl(px(11.))
            .pr(px(5.))
            .flex()
            .items_center()
            .text_size(px(13.5))
            .child(ui_icon("icons/ui/zoom-in.svg", 16., theme.ink))
            .child(div().ml(px(11.)).flex_1().child(tr("缩放")))
            .child(control("site-zoom-out", -1, percent <= 25).child(ui_icon(
                "icons/ui/minus.svg",
                16.,
                theme.ink,
            )))
            .child(
                control("site-zoom-reset", 0, false)
                    .w(px(52.))
                    .child(format!("{percent}%")),
            )
            .child(control("site-zoom-in", 1, percent >= 500).child(ui_icon(
                "icons/ui/plus.svg",
                16.,
                theme.ink,
            )))
            .into_any_element()
    }

    fn render_action_menu(
        &self,
        kind: MenuKind,
        point: Point<Pixels>,
        target_id: Option<&str>,
        theme: &Theme,
        m: &LayoutMetrics,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let actions = self.build_menu_actions(kind, point, target_id, m, window, cx);
        let menu_w: f32 = (if kind == MenuKind::App {
            266.0_f32
        } else {
            246.0_f32
        })
        .min((m.width - 20.0).max(180.0));
        let picker = kind == MenuKind::Spaces;
        let max_h = if picker {
            (m.height - 76.).clamp(84., 372.)
        } else {
            (m.height - 20.).max(120.)
        };
        let zoom = if kind == MenuKind::Site
            && target_id == Some(self.workspace.layout().active.as_str())
        {
            self.active_host().and_then(|host| host.zoom_percent())
        } else {
            None
        };
        let row_count =
            actions.len() + usize::from(zoom.is_some()) + usize::from(kind == MenuKind::Split);
        let est_h = (row_count as f32 * 36. + 12.).min(max_h);
        let left = f32::from(point.x).clamp(10.0, (m.width - menu_w - 10.0).max(10.0));
        let top = if picker {
            (m.height - est_h - 56.).max(10.)
        } else {
            f32::from(point.y).clamp(10.0, (m.height - est_h - 10.).max(10.))
        };

        let frame = theme.frame;
        let ink = theme.ink;
        let muted = theme.muted;

        let popup = div()
            .id("action-menu-popup")
            .child(self.overlay_marker(12., theme.surface))
            .absolute()
            .left(px(left))
            .top(px(top - 5. * (1. - self.motion.panel())))
            .w(px(menu_w))
            .max_h(px(max_h))
            .p(px(6.0))
            .rounded(px(12.0))
            .bg(theme.surface)
            .text_color(ink)
            .shadow(theme.float_shadow())
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

        let mut rows = Vec::with_capacity(row_count);
        if kind == MenuKind::Split
            && let Some(g) = self.workspace.layout().current_group()
        {
            let ids = g.tree.ids();
            let kinds = match ids.len() {
                2 => 2,
                3 => 4,
                _ => 5,
            };
            let mut strip = div()
                .flex()
                .flex_none()
                .items_center()
                .h(px(36.))
                .gap(px(4.));
            for k in 0..kinds {
                let mut tree = crate::split::Tree::template(&ids, k);
                let selected = tree.same_layout(&g.tree);
                if selected {
                    tree = g.tree.clone();
                    tree.equalize();
                }
                let before = g.tree.clone();
                let icon = crate::toolbar::layout_icon(&tree, 24., ink);
                let hover = theme.hover;
                strip = strip.child(
                    div()
                        .id(("split-template", k as usize))
                        .flex_1()
                        .h(px(32.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_md()
                        .cursor_pointer()
                        .when(selected, |d| d.bg(hover))
                        .hover(move |s| s.bg(hover))
                        .child(icon)
                        .on_click(cx.listener(move |a, _, _, cx| {
                            if let Some(g) = a.workspace.layout_mut().current_mut()
                                && g.tree == before
                            {
                                g.tree = tree.clone();
                                g.solo = false;
                            }
                            a.close_panel(cx);
                        })),
                );
            }
            rows.push(strip.into_any_element());
        }
        for (idx, item) in actions.into_iter().enumerate() {
            let space = if picker {
                self.workspace.spaces.get(idx)
            } else {
                None
            };
            let current = space.is_some_and(|s| s.id == self.workspace.current);
            let color = space
                .and_then(|s| s.color)
                .map(|rgb| gpui::rgb(rgb).into())
                .unwrap_or(ink);
            let run = item.run;
            let next_arrow = item.next;
            let checked = item.checked;
            let key_hint = item.key_hint;
            rows.push(
                div()
                    .id(SharedString::from(format!("menu-item-{idx}")))
                    .active(|s| s.opacity(0.72))
                    .w_full()
                    .h(px(36.0))
                    .px(px(11.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .gap(px(11.0))
                    .text_size(px(13.5))
                    .cursor_pointer()
                    .child(crate::motion::hover_fill(7., frame))
                    .hover(move |s| s.text_color(ink))
                    .flex_none()
                    .when(current, |d| d.bg(frame))
                    .when_some(space, |d, space| {
                        let sid = space.id.clone();
                        d.on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.open_menu(MenuKind::Space, ev.position, Some(sid.clone()), cx);
                            }),
                        )
                    })
                    .child(render_menu_icon(&item.icon, color))
                    .child(div().flex_1().min_w_0().truncate().child(item.label))
                    .when(current, |d| {
                        d.child(ui_icon("icons/ui/check.svg", 16., ink))
                    })
                    .when_some(key_hint, |d, hint| d.child(kbd_badge(hint, muted)))
                    .when(next_arrow, |d| {
                        d.child(ui_icon("icons/ui/chevron-right.svg", 15.0, muted))
                    })
                    .when_some(checked, |d, state| d.child(menu_switch(state, theme)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.close_panel(cx);
                        run(this, window, cx);
                    }))
                    .into_any_element(),
            );
        }
        if let Some(percent) = zoom {
            rows.push(self.zoom_row(percent, theme, cx));
        }

        if picker || est_h >= max_h {
            popup
                .child(
                    div()
                        .id("space-picker-list")
                        .flex()
                        .flex_col()
                        .w_full()
                        .max_h(px(max_h - 12.))
                        .overflow_y_scroll()
                        .when(picker, |list| list.track_scroll(&self.space_scroll))
                        .children(rows),
                )
                .into_any_element()
        } else {
            popup.children(rows).into_any_element()
        }
    }

    fn build_menu_actions(
        &self,
        kind: MenuKind,
        point: Point<Pixels>,
        target_id: Option<&str>,
        m: &LayoutMetrics,
        window: &Window,
        cx: &gpui::App,
    ) -> Vec<MenuAction> {
        let space = self.workspace.layout();
        let active = self.workspace.active_tab();
        let sidebar_visible = if m.narrow {
            self.peek
        } else {
            self.sidebar_open
        };
        let sidebar_toolbar = self.workspace.toolbar_mode == ToolbarMode::Sidebar;
        let split_on = space.current_group().is_some();

        let private = self.workspace.is_private();
        let new_tab = || {
            MenuAction::ui("icons/ui/plus.svg", tr("新建标签页"), |this, w, cx| {
                this.open_command(CommandMode::New, None, w, cx);
            })
            .key("Ctrl T")
        };
        let new_bookmark = || {
            MenuAction::ui("icons/ui/star.svg", tr("添加收藏"), |this, w, cx| {
                this.open_bookmark_editor(None, "bm-root", None, None, w, cx);
            })
        };
        let new_bm_folder = || {
            MenuAction::ui(
                "icons/ui/folder-plus.svg",
                tr("新建收藏文件夹"),
                |this, w, cx| {
                    this.new_bookmark_folder("bm-root", w, cx);
                },
            )
        };
        let new_folder = || {
            MenuAction::ui(
                "icons/ui/folder-plus.svg",
                tr("新建固定文件夹"),
                |this, w, cx| {
                    this.new_pinned_folder(w, cx);
                },
            )
        };
        let new_space = || {
            MenuAction::ui(
                "icons/ui/circle-plus.svg",
                tr("新建空间"),
                |this, w, cx| {
                    this.open_space_editor(None, w, cx);
                },
            )
        };
        let toolbar_toggle = || {
            MenuAction::ui(
                if sidebar_toolbar {
                    "icons/ui/panel-top-open.svg"
                } else {
                    "icons/ui/panel-top-close.svg"
                },
                if sidebar_toolbar {
                    tr("将工具栏移至顶部")
                } else {
                    tr("将工具栏移至左侧栏")
                },
                |this, _w, cx| this.toggle_toolbar_mode(cx),
            )
            .key("Ctrl Shift B")
        };
        let sidebar_toggle = || {
            MenuAction::ui(
                "icons/ui/panel-left.svg",
                if sidebar_visible {
                    tr("收起侧边栏")
                } else {
                    tr("展开侧边栏")
                },
                |this, _w, cx| this.toggle_sidebar(cx),
            )
            .key("Ctrl Shift S")
        };
        let history_item = || {
            MenuAction::ui("icons/ui/rotate-ccw.svg", tr("浏览历史"), |a, w, cx| {
                a.open_history(w, cx)
            })
            .key("Ctrl H")
        };
        let split_item = |tab_id: Option<String>| {
            let target = tab_id.as_deref().unwrap_or(&space.active);
            let grouped = space.group(target).is_some();
            let add = target != space.active && !grouped;
            let full = space
                .current_group()
                .is_some_and(|g| g.tree.ids().len() == 4);
            let label = if grouped {
                tr("管理分屏")
            } else if add && full {
                tr("替换当前分屏页面")
            } else if add && split_on {
                tr("加入当前分屏")
            } else {
                tr("分屏浏览")
            };
            MenuAction::ui("icons/ui/columns-2.svg", label, move |this, w, cx| {
                if let Some(id) = &tab_id {
                    if add {
                        this.select_tab(id, true, cx);
                        return;
                    }
                    if grouped {
                        this.select_tab(id, false, cx);
                    }
                }
                this.toggle_split_view(w, cx);
            })
        };

        match kind {
            MenuKind::Note => {
                let Some(path) = target_id.map(std::path::PathBuf::from) else {
                    return Vec::new();
                };
                if !cx.global::<crate::notes::Library>().has(&path) {
                    return Vec::new();
                }
                let export = path.clone();
                let save_as = path.clone();
                let delete = path.clone();
                vec![
                    MenuAction::ui(
                        "icons/ui/download.svg",
                        tr("导出笔记…"),
                        move |a, w, cx| a.export_note(export.clone(), false, w, cx),
                    ),
                    MenuAction::ui("icons/ui/copy.svg", tr("另存为…"), move |a, w, cx| {
                        a.export_note(save_as.clone(), true, w, cx)
                    }),
                    MenuAction::ui(
                        "icons/ui/trash.svg",
                        tr("删除笔记"),
                        move |a, _w, cx| a.delete_note(delete.clone(), cx),
                    ),
                ]
            }
            MenuKind::Split | MenuKind::Swap | MenuKind::Divider(_) => {
                self.split_actions(kind, point)
            }
            MenuKind::Toolbar => vec![toolbar_toggle(), sidebar_toggle(), new_tab()],
            MenuKind::App => {
                let dark = self.workspace.theme == ThemeMode::Dark;
                let mut items = vec![
                    new_tab(),
                    MenuAction::ui("icons/ui/window.svg", tr("新建窗口"), |a, _, cx| {
                        a.new_window(false, cx)
                    })
                    .key("Ctrl N"),
                    MenuAction::ui(
                        "icons/ui/private.svg",
                        tr("新建无痕窗口"),
                        |a, _, cx| a.new_window(true, cx),
                    )
                    .key("Ctrl Shift N"),
                ];
                if !private {
                    items.extend([
                        new_bookmark(),
                        new_bm_folder(),
                        new_space(),
                        MenuAction::ui(
                            "icons/ui/sliders-horizontal.svg",
                            if crate::updates::available(cx) {
                                tr("设置 · 有新版本")
                            } else {
                                tr("设置")
                            },
                            |this, w, cx| this.settings(w, cx),
                        )
                        .key("Ctrl ,"),
                    ]);
                }
                items.extend([
                    MenuAction::ui("icons/ui/moon.svg", tr("深色模式"), |this, _w, cx| {
                        this.toggle_theme(cx);
                    })
                    .with_checked(dark),
                    toolbar_toggle(),
                    sidebar_toggle(),
                ]);
                if active.is_some() {
                    for (i, p) in crate::extensions::CATALOG.into_iter().enumerate() {
                        if self.extensions.enabled(p) {
                            items.push(
                                MenuAction::ui(
                                    [
                                        "icons/ui/globe-2.svg",
                                        "icons/ui/minus.svg",
                                        "icons/ui/code-xml.svg",
                                    ][i],
                                    tr(p.name),
                                    move |a, w, cx| a.open_extension(i, "", w, cx),
                                )
                                .key(p.shortcut),
                            );
                        }
                    }
                    items.push(split_item(None));
                }
                if !private {
                    items.push(history_item());
                }
                items.push(
                    MenuAction::ui(
                        "icons/ui/download.svg",
                        tr("下载管理"),
                        |this, w, cx| this.open_activity(false, w, cx),
                    )
                    .key("Ctrl J"),
                );
                items.push(MenuAction::ui(
                    "icons/ui/volume.svg",
                    tr("媒体控制"),
                    |this, w, cx| this.open_activity(true, w, cx),
                ));
                items.push(
                    MenuAction::ui(
                        "icons/ui/search.svg",
                        tr("在页面中查找"),
                        |this, w, cx| {
                            this.on_find_page(&crate::FindPage, w, cx);
                        },
                    )
                    .key("Ctrl F"),
                );
                items.push(MenuAction::ui(
                    "icons/ui/keyboard.svg",
                    tr("键盘快捷键"),
                    |this, _w, cx| this.open_shortcuts(cx),
                ));
                if sidebar_toolbar {
                    let maximized = window.is_maximized();
                    items.push(MenuAction::ui(
                        if maximized {
                            "icons/ui/minimize-2.svg"
                        } else {
                            "icons/ui/maximize-2.svg"
                        },
                        if maximized {
                            tr("还原窗口")
                        } else {
                            tr("最大化窗口")
                        },
                        |_this, w, _cx| w.zoom_window(),
                    ));
                    items.push(MenuAction::ui(
                        "icons/ui/minus.svg",
                        tr("最小化"),
                        |_this, w, _cx| w.minimize_window(),
                    ));
                    items.push(MenuAction::ui(
                        "icons/ui/x.svg",
                        tr("关闭窗口"),
                        |this, w, cx| {
                            if this.can_close_notes(cx) {
                                w.remove_window();
                            }
                        },
                    ));
                }
                items
            }
            MenuKind::Add if private => vec![new_tab(), new_folder(), toolbar_toggle()],
            MenuKind::Add => {
                let mut items = vec![
                    new_tab(),
                    new_bookmark(),
                    new_bm_folder(),
                    new_folder(),
                    new_space(),
                ];
                if active.is_some() {
                    items.push(split_item(None));
                }
                items.push(toolbar_toggle());
                items
            }
            MenuKind::BmRoot => vec![
                new_bookmark(),
                new_bm_folder(),
                MenuAction::ui(
                    "icons/ui/folder-open-outline.svg",
                    tr("展开全部文件夹"),
                    |this, _w, cx| {
                        this.workspace.set_all_bookmark_folders_expanded(true);
                        cx.notify();
                    },
                ),
                MenuAction::ui(
                    "icons/ui/folder.svg",
                    tr("折叠全部文件夹"),
                    |this, _w, cx| {
                        this.workspace.set_all_bookmark_folders_expanded(false);
                        cx.notify();
                    },
                ),
            ],
            MenuKind::BmFolder => {
                let Some(id) = target_id else {
                    return Vec::new();
                };
                let Some(folder) = self.workspace.find_bookmark_folder(id) else {
                    return Vec::new();
                };
                let fid = folder.id.clone();
                let fname = folder.name.clone();
                let fid_add = fid.clone();
                let fid_sub = fid.clone();
                let fid_ren = fid.clone();
                let fid_ung = fid.clone();
                let fid_del = fid.clone();
                let mut actions = vec![
                    MenuAction::ui(
                        "icons/ui/plus.svg",
                        tr("添加收藏"),
                        move |this, w, cx| {
                            this.open_bookmark_editor(None, &fid_add, None, None, w, cx);
                        },
                    ),
                    MenuAction::ui(
                        "icons/ui/folder-plus.svg",
                        tr("新建子文件夹"),
                        move |this, w, cx| {
                            this.new_bookmark_folder(&fid_sub, w, cx);
                        },
                    ),
                    MenuAction::ui(
                        "icons/ui/pencil.svg",
                        tr("重命名"),
                        move |this, w, cx| {
                            this.begin_rename(&fid_ren, &fname, w, cx);
                        },
                    )
                    .key("F2"),
                    MenuAction::ui(
                        "icons/ui/folder-open-outline.svg",
                        tr("解散文件夹，保留收藏"),
                        move |this, _w, cx| {
                            this.workspace.ungroup_bookmark_folder(&fid_ung);
                            cx.notify();
                        },
                    ),
                    MenuAction::ui(
                        "icons/ui/trash-2.svg",
                        tr("删除文件夹"),
                        move |this, _w, cx| {
                            this.delete_bookmark(&fid_del, cx);
                        },
                    ),
                ];
                let n = folder
                    .children
                    .iter()
                    .filter(|n| matches!(n, crate::workspace::BookmarkNode::Link(_)))
                    .count();
                if n >= 2 {
                    let open = fid.clone();
                    actions.insert(
                        0,
                        MenuAction::ui(
                            "icons/ui/columns-2.svg",
                            if n > 4 {
                                tr("分屏打开前四页")
                            } else {
                                tr("分屏打开")
                            },
                            move |a, _, cx| a.reopen_group(&open, cx),
                        ),
                    );
                }
                if folder.intact() && split_on && !private {
                    actions.insert(
                        1,
                        MenuAction::ui(
                            "icons/ui/star.svg",
                            tr("用当前分屏更新组合"),
                            move |a, _, cx| {
                                if a.workspace.save_group(Some(&fid)).is_some() {
                                    a.show_notice(tr("已更新分屏组合"), None, cx);
                                }
                            },
                        ),
                    );
                }
                actions
            }
            MenuKind::BmLink => {
                let Some(id) = target_id else {
                    return Vec::new();
                };
                let Some(item) = self.workspace.find_bookmark_link(id) else {
                    return Vec::new();
                };
                let parent = self
                    .workspace
                    .find_bookmark_parent(id)
                    .map(|(p, _)| p)
                    .unwrap_or_else(|| "bm-root".to_string());
                let is_fav = parent == "bm-favorites";
                let url_new = item.url.clone();
                let title_new = item.title.clone();
                let url_cur = item.url.clone();
                let title_cur = item.title.clone();
                let url_split = item.url.clone();
                let title_split = item.title.clone();
                let url_pin = item.url.clone();
                let title_pin = item.title.clone();
                let id_move = item.id.clone();
                let id_edit = item.id.clone();
                let title_edit = item.title.clone();
                let url_edit = item.url.clone();
                let parent_edit = parent.clone();
                let url_copy = item.url.clone();
                let url_ext = item.url.clone();
                let id_del = item.id.clone();

                let mut items = vec![MenuAction::ui(
                    "icons/ui/plus.svg",
                    tr("在新标签页打开"),
                    move |this, _w, cx| {
                        this.open_bookmark(&url_new, Some(&title_new), BookmarkOpenTarget::New, cx);
                    },
                )];
                if active.is_some() {
                    items.push(MenuAction::ui(
                        "icons/ui/globe-2.svg",
                        tr("在当前标签页打开"),
                        move |this, _w, cx| {
                            this.open_bookmark(
                                &url_cur,
                                Some(&title_cur),
                                BookmarkOpenTarget::Current,
                                cx,
                            );
                        },
                    ));
                    items.push(MenuAction::ui(
                        "icons/ui/columns-2.svg",
                        tr("在分屏中打开"),
                        move |this, _w, cx| {
                            this.open_bookmark(
                                &url_split,
                                Some(&title_split),
                                BookmarkOpenTarget::Split,
                                cx,
                            );
                        },
                    ));
                }
                items.push(MenuAction::ui(
                    "icons/ui/pin.svg",
                    tr("作为固定标签页打开"),
                    move |this, _w, cx| {
                        this.open_bookmark(
                            &url_pin,
                            Some(&title_pin),
                            BookmarkOpenTarget::Pinned,
                            cx,
                        );
                    },
                ));
                items.push(
                    MenuAction::ui(
                        "icons/ui/square-stack.svg",
                        tr("移动到"),
                        move |this, _w, cx| {
                            this.open_menu(MenuKind::BmMove, point, Some(id_move.clone()), cx);
                        },
                    )
                    .with_next(),
                );
                items.push(MenuAction::ui(
                    "icons/ui/pencil.svg",
                    tr("编辑收藏"),
                    move |this, w, cx| {
                        this.open_bookmark_editor(
                            Some(&id_edit),
                            &parent_edit,
                            Some(&title_edit),
                            Some(&url_edit),
                            w,
                            cx,
                        );
                    },
                ));
                items.push(MenuAction::ui(
                    "icons/ui/link-2.svg",
                    tr("复制链接"),
                    move |this, _, cx| this.copy_text(&url_copy, cx),
                ));
                items.push(MenuAction::ui(
                    "icons/ui/external-link.svg",
                    tr("在外部浏览器中打开"),
                    move |_this, _w, cx| cx.open_url(&url_ext),
                ));
                items.push(MenuAction::ui(
                    "icons/ui/trash-2.svg",
                    if is_fav {
                        tr("移出高频收藏并删除")
                    } else {
                        tr("删除收藏")
                    },
                    move |this, _w, cx| this.delete_bookmark(&id_del, cx),
                ));
                items
            }
            MenuKind::BmMove => {
                let Some(id) = target_id else {
                    return Vec::new();
                };
                let Some((cur_parent, _)) = self.workspace.find_bookmark_parent(id) else {
                    return Vec::new();
                };
                let is_link = self.workspace.find_bookmark_link(id).is_some();
                let mut items = Vec::new();
                if is_link && cur_parent != "bm-favorites" && self.workspace.favorites.len() < 8 {
                    let id_fav = id.to_string();
                    items.push(MenuAction::ui(
                        "icons/ui/star.svg",
                        tr("高频收藏"),
                        move |this, _w, cx| this.move_bookmark(&id_fav, "bm-favorites", cx),
                    ));
                }
                if cur_parent != "bm-root" {
                    let id_root = id.to_string();
                    items.push(MenuAction::ui(
                        "icons/ui/folder.svg",
                        tr("收藏夹根目录"),
                        move |this, _w, cx| this.move_bookmark(&id_root, "bm-root", cx),
                    ));
                }
                for (fid, fname, depth) in self.workspace.list_bookmark_folders() {
                    if fid == id
                        || fid == cur_parent
                        || self.workspace.is_bookmark_descendant(id, &fid)
                    {
                        continue;
                    }
                    let id_mv = id.to_string();
                    let dest = fid.clone();
                    let prefix = "　".repeat(depth.min(3));
                    items.push(MenuAction::ui(
                        "icons/ui/folder.svg",
                        format!("{prefix}{fname}"),
                        move |this, _w, cx| this.move_bookmark(&id_mv, &dest, cx),
                    ));
                }
                items
            }
            MenuKind::Spaces => self
                .workspace
                .spaces
                .iter()
                .map(|space| {
                    let sid = space.id.clone();
                    MenuAction {
                        icon: MenuIcon::Space(space.icon),
                        label: space.name.clone(),
                        key_hint: None,
                        next: false,
                        checked: None,
                        run: Rc::new(move |this, _, cx| this.switch_space(&sid, cx)),
                    }
                })
                .collect(),
            MenuKind::Space => {
                let target = target_id
                    .and_then(|id| self.workspace.space_by_id(id))
                    .unwrap_or_else(|| self.workspace.current_space());
                let is_current = target.id == self.workspace.current;
                let sid_edit = target.id.clone();
                let sid_switch = target.id.clone();
                let mut items = vec![MenuAction::ui(
                    "icons/ui/pencil.svg",
                    tr("编辑空间"),
                    move |this, w, cx| this.open_space_editor(Some(&sid_edit), w, cx),
                )];
                if is_current {
                    items.push(new_folder());
                } else {
                    items.push(MenuAction {
                        icon: MenuIcon::Space(target.icon),
                        label: trf!("切换到{}", target.name),
                        key_hint: None,
                        next: false,
                        checked: None,
                        run: Rc::new(move |this, _w, cx| this.switch_space(&sid_switch, cx)),
                    });
                }
                if let Some(index) = self.workspace.spaces.iter().position(|s| s.id == target.id) {
                    for (delta, icon, label) in [
                        (-1isize, "icons/ui/arrow-left.svg", tr("向左移动")),
                        (1, "icons/ui/arrow-right.svg", tr("向右移动")),
                    ] {
                        if index
                            .checked_add_signed(delta)
                            .is_some_and(|to| to < self.workspace.spaces.len())
                        {
                            let sid = target.id.clone();
                            items.push(MenuAction::ui(icon, label, move |this, _, cx| {
                                this.workspace.move_space(&sid, delta);
                                cx.notify();
                            }));
                        }
                    }
                }
                items.push(new_space());
                if is_current && !self.workspace.awake_today().is_empty() {
                    items.push(MenuAction::ui(
                        "icons/ui/archive.svg",
                        tr("归档所有临时标签页"),
                        |this, w, cx| this.clear_today(w, cx),
                    ));
                }
                if is_current && self.workspace.spaces.len() > 1 {
                    items.push(MenuAction::ui(
                        "icons/ui/trash-2.svg",
                        tr("删除空间"),
                        |this, _w, cx| {
                            this.panel = Some(Panel::DeleteSpace);
                            cx.notify();
                        },
                    ));
                }
                items
            }
            MenuKind::Folder => {
                let Some(id) = target_id else {
                    return Vec::new();
                };
                let Some(folder) = self.workspace.folders.get(id) else {
                    return Vec::new();
                };
                let fid_add = folder.id.clone();
                let fid_ren = folder.id.clone();
                let fname = folder.name.clone();
                let fid_ung = folder.id.clone();
                vec![
                    MenuAction::ui(
                        "icons/ui/plus.svg",
                        tr("添加固定标签页"),
                        move |this, w, cx| {
                            this.open_command(CommandMode::New, Some(fid_add.clone()), w, cx);
                        },
                    ),
                    MenuAction::ui(
                        "icons/ui/pencil.svg",
                        tr("重命名"),
                        move |this, w, cx| {
                            this.begin_rename(&fid_ren, &fname, w, cx);
                        },
                    )
                    .key("F2"),
                    MenuAction::ui(
                        "icons/ui/folder-open-outline.svg",
                        tr("解散文件夹，保留标签页"),
                        move |this, _w, cx| {
                            this.workspace.ungroup_folder(&fid_ung);
                            cx.notify();
                        },
                    ),
                ]
            }
            MenuKind::Move => {
                let Some(id) = target_id else {
                    return Vec::new();
                };
                let location = self.workspace.locate(id);
                let mut items = Vec::new();
                if location.as_deref() != Some("today") {
                    let id_t = id.to_string();
                    items.push(MenuAction::ui(
                        "icons/ui/square-stack.svg",
                        tr("临时标签页"),
                        move |this, w, cx| {
                            this.move_tab_item(
                                &id_t,
                                Placement {
                                    list: "today".to_string(),
                                    index: Some(0),
                                    space_id: None,
                                },
                                w,
                                cx,
                            );
                        },
                    ));
                }
                if location.as_deref() != Some("pinned") {
                    let id_p = id.to_string();
                    items.push(MenuAction::ui(
                        "icons/ui/pin.svg",
                        tr("固定标签页"),
                        move |this, w, cx| {
                            this.move_tab_item(
                                &id_p,
                                Placement {
                                    list: "pinned".to_string(),
                                    index: None,
                                    space_id: None,
                                },
                                w,
                                cx,
                            );
                        },
                    ));
                }
                for fid in &space.pinned {
                    if location.as_deref() == Some(fid.as_str()) {
                        continue;
                    }
                    if let Some(folder) = self.workspace.folders.get(fid) {
                        let id_f = id.to_string();
                        let dest = fid.clone();
                        items.push(MenuAction::ui(
                            "icons/ui/folder.svg",
                            folder.name.clone(),
                            move |this, w, cx| {
                                this.move_tab_item(
                                    &id_f,
                                    Placement {
                                        list: dest.clone(),
                                        index: None,
                                        space_id: None,
                                    },
                                    w,
                                    cx,
                                );
                            },
                        ));
                    }
                }
                items
            }
            MenuKind::Site | MenuKind::Tab => {
                let tab = target_id
                    .and_then(|id| self.workspace.tabs.get(id))
                    .or(active);
                let Some(tab) = tab else { return Vec::new() };
                let url = tab.url().to_string();
                let tab_id = tab.id.clone();
                let tab_title = tab.title();
                let location = self.workspace.locate(&tab_id);
                let pinned = location.as_deref() != Some("today");
                let existing_bm = self.workspace.find_bookmark_by_url(&url);

                let url_copy = url.clone();
                let copy_act = MenuAction::ui(
                    "icons/ui/link-2.svg",
                    tr("复制链接"),
                    move |this, _, cx| {
                        this.copy_text(&url_copy, cx);
                    },
                );

                let id_pin = tab_id.clone();
                let pin_act = MenuAction::ui(
                    if pinned {
                        "icons/ui/pin-off.svg"
                    } else {
                        "icons/ui/pin.svg"
                    },
                    if pinned {
                        tr("取消固定")
                    } else {
                        tr("固定标签页")
                    },
                    move |this, _w, cx| this.toggle_pin(&id_pin, cx),
                )
                .key("Ctrl D");

                let bm_id = existing_bm.as_ref().map(|b| b.id.clone());
                let bm_title = existing_bm
                    .as_ref()
                    .map(|b| b.title.clone())
                    .unwrap_or_else(|| tab_title.clone());
                let bm_url = url.clone();
                let bm_act = MenuAction::ui(
                    "icons/ui/star.svg",
                    if existing_bm.is_some() {
                        tr("编辑收藏")
                    } else {
                        tr("添加到收藏")
                    },
                    move |this, w, cx| {
                        this.open_bookmark_editor(
                            bm_id.as_deref(),
                            "bm-root",
                            Some(&bm_title),
                            Some(&bm_url),
                            w,
                            cx,
                        );
                    },
                )
                .key("Ctrl Shift D");

                if kind == MenuKind::Site {
                    let id = tab_id.clone();
                    let info = MenuAction::ui(
                        "icons/ui/globe-2.svg",
                        tr("网站信息与权限"),
                        move |a, w, cx| a.open_site_info(&id, w, cx),
                    );
                    let web = crate::sites::web_host(&url).is_some();
                    if private {
                        let mut items = vec![copy_act, pin_act];
                        if web {
                            items.push(info);
                        }
                        return items;
                    }
                    let url_ext = url.clone();
                    let mut items = vec![copy_act, bm_act, pin_act];
                    if web {
                        items.push(info);
                        let target = url.clone();
                        let title = tab_title.clone();
                        items.push(MenuAction::ui(
                            "icons/ui/arrow-up-right.svg",
                            tr("创建桌面快捷方式"),
                            move |a, _, cx| {
                                let icon = a.workspace.icons.get(&target);
                                let msg = match crate::desktop::shortcut(
                                    &title,
                                    &target,
                                    icon.as_ref().map(|i| i.bytes.as_slice()),
                                ) {
                                    Ok(()) => tr("已创建桌面快捷方式"),
                                    Err(e) => {
                                        tracing::warn!(%e,"shortcut failed");
                                        tr("无法创建桌面快捷方式")
                                    }
                                };
                                a.show_notice(msg, None, cx);
                            },
                        ));
                        items.push(MenuAction::ui(
                            "icons/ui/external-link.svg",
                            tr("在外部浏览器中打开"),
                            move |_this, _w, cx| cx.open_url(&url_ext),
                        ));
                    }
                    if self.workspace.preferences.web_color_mode
                        == crate::workspace::WebColorMode::ForceDark
                        && let Some(host) = crate::sites::web_host(&url)
                    {
                        let enabled = !self.workspace.dark_exceptions.contains(&host);
                        items.insert(
                            3,
                            MenuAction::ui(
                                "icons/ui/moon.svg",
                                tr("本站自动调暗"),
                                move |a, _, _| {
                                    if enabled {
                                        a.workspace.dark_exceptions.insert(host.clone());
                                    } else {
                                        a.workspace.dark_exceptions.remove(&host);
                                    }
                                    a.sync_web_colors();
                                },
                            )
                            .with_checked(enabled),
                        );
                    }
                    items.push(MenuAction::ui(
                        "icons/ui/key.svg",
                        tr("密码管理器"),
                        |a, w, cx| a.open_passwords(w, cx),
                    ));
                    return items;
                }

                let id_ren = tab_id.clone();
                let title_ren = tab_title.clone();
                let id_mv = tab_id.clone();
                let url_dup = url.clone();
                let home_opt = tab.home.clone().filter(|h| h != &url);
                let mut items = vec![
                    pin_act,
                    MenuAction::ui(
                        "icons/ui/pencil.svg",
                        tr("重命名"),
                        move |this, w, cx| {
                            this.select_tab(&id_ren, false, cx);
                            this.begin_rename(&id_ren, &title_ren, w, cx);
                        },
                    )
                    .key("F2"),
                    MenuAction::ui(
                        "icons/ui/square-stack.svg",
                        tr("移动到"),
                        move |this, _w, cx| {
                            this.open_menu(MenuKind::Move, point, Some(id_mv.clone()), cx);
                        },
                    )
                    .with_next(),
                ];
                if space.group(&tab_id).is_some() {
                    let id = tab_id.clone();
                    items[1] = MenuAction::ui(
                        "icons/ui/external-link.svg",
                        tr("移出分屏"),
                        move |a, _, cx| {
                            a.workspace.layout_mut().prune(|x| x != id);
                            a.select_tab(&id, false, cx);
                        },
                    );
                }
                if !private {
                    items.insert(2, bm_act);
                }
                {
                    let id = tab_id.clone();
                    items.insert(
                        1,
                        MenuAction::ui(
                            if tab.muted {
                                "icons/ui/volume.svg"
                            } else {
                                "icons/ui/mute.svg"
                            },
                            if tab.muted {
                                tr("取消静音")
                            } else {
                                tr("静音标签页")
                            },
                            move |this, _, cx| this.toggle_mute(&id, cx),
                        ),
                    );
                }
                if active.is_some() {
                    items.push(split_item(Some(tab_id.clone())));
                }
                items.push(MenuAction::ui(
                    "icons/ui/copy.svg",
                    tr("复制标签页"),
                    move |this, _w, cx| this.go(&url_dup, CommandMode::New, None, None, cx),
                ));
                items.push(copy_act);
                if let Some(home_url) = home_opt {
                    let id_home = tab_id.clone();
                    items.push(MenuAction::ui(
                        "icons/ui/rotate-ccw.svg",
                        tr("返回固定网址"),
                        move |this, _w, cx| this.navigate_tab(&id_home, &home_url, cx),
                    ));
                }
                if !private {
                    let id = tab_id.clone();
                    items.push(MenuAction::ui(
                        "icons/ui/archive.svg",
                        tr("归档标签页"),
                        move |this, _, cx| this.close_tab(&id, true, cx),
                    ));
                }
                if private || !tab.sleeping {
                    // A sleeping private pin has no archive action to remove it.
                    let remove_pin = tab.sleeping;
                    items.push(
                        MenuAction::ui(
                            "icons/ui/x.svg",
                            tr("关闭标签页"),
                            move |this, _, cx| {
                                this.close_tab(&tab_id, remove_pin, cx);
                            },
                        )
                        .key("Ctrl W"),
                    );
                }
                items
            }
            MenuKind::Back | MenuKind::Forward => {
                let Some(page) = self.live.get(&space.active) else {
                    return Vec::new();
                };
                let generation = page.generation;
                let history = &page.history;
                let back = kind == MenuKind::Back;
                let mut items: Vec<_> = history
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| {
                        if back {
                            *i < history.current
                        } else {
                            *i > history.current
                        }
                    })
                    .map(|(_, entry)| {
                        let entry_id = entry.id;
                        MenuAction {
                            icon: self.site_menu_icon(&entry.url),
                            label: if entry.title.is_empty() {
                                entry.url.clone()
                            } else {
                                entry.title.clone()
                            },
                            key_hint: None,
                            next: false,
                            checked: None,
                            run: Rc::new(move |this, _, _| {
                                if let Some(p) = this
                                    .live
                                    .get(&this.workspace.layout().active)
                                    .filter(|p| p.generation == generation)
                                {
                                    let _ = p.host.jump(entry_id);
                                }
                            }),
                        }
                    })
                    .collect();
                if back {
                    items.reverse();
                }
                items.truncate(((m.height - 32.) / 36.) as usize);
                items
            }
        }
    }

    fn provider_icon(&self, item: &crate::search::Choice) -> MenuIcon {
        match item {
            crate::search::Choice::Builtin(p) => MenuIcon::Provider(*p),
            crate::search::Choice::Site(s) => self.site_menu_icon(&s.template),
        }
    }

    pub(crate) fn select_provider(
        &mut self,
        item: Option<crate::search::Choice>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ai = item.as_ref().map(|v| v.ai());
        self.provider = item;
        self.command_index = 0;
        self.command_scroll.scroll_to_item(0);
        self.command_input.update(cx, |input, cx| {
            input.set_placeholder(
                match ai {
                    Some(false) => "输入搜索内容",
                    Some(_) => "输入问题",
                    None => "搜索或输入网址",
                },
                cx,
            );
            input.set_value(text.to_string(), window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    fn build_command_results(
        &self,
        mode: CommandMode,
        folder: Option<&str>,
        query_raw: &str,
    ) -> Vec<(MenuIcon, String, Option<String>, MenuCallback)> {
        let query = query_raw.trim().to_lowercase();
        let mut results: Vec<(MenuIcon, String, Option<String>, MenuCallback)> = Vec::new();
        let folder_owned = folder.map(ToString::to_string);

        use crate::search::{self, Input};
        if let Some(input) = search::parse(
            query_raw,
            self.provider.as_ref(),
            &self.workspace.preferences,
        ) {
            match input {
                Input::Pick(items) => {
                    for item in items {
                        let folder = folder_owned.clone();
                        let label = if item.all() {
                            search::trio_names(&self.workspace.preferences)
                        } else {
                            item.name().to_owned()
                        };
                        results.push((
                            self.provider_icon(&item),
                            label,
                            Some(format!("@{}    Tab", item.key())),
                            Rc::new(move |app, w, cx| {
                                app.panel = Some(Panel::Command {
                                    mode,
                                    folder: folder.clone(),
                                });
                                app.select_provider(Some(item.clone()), "", w, cx);
                            }),
                        ));
                    }
                }
                Input::Ready(item, text) if !text.is_empty() => {
                    let prompt = text.to_owned();
                    let label = if item.all() {
                        trf!(
                            "同时提问 · {}",
                            search::trio_names(&self.workspace.preferences)
                        )
                    } else if item.ai() {
                        trf!("向 {} 提问“{}”", item.name(), text)
                    } else {
                        trf!("用 {} 搜索“{}”", item.name(), text)
                    };
                    results.push((
                        self.provider_icon(&item),
                        label,
                        None,
                        Rc::new(move |app, _, cx| {
                            app.submit_provider(&item, &prompt, mode, folder_owned.as_deref(), cx);
                        }),
                    ));
                }
                _ => {}
            }
            return results;
        }

        let direct = parse_address(query_raw);
        let mut seen = std::collections::HashSet::new();
        if let Some(parsed_url) = direct.clone() {
            let label = query_raw.trim().to_string();
            let f = folder_owned.clone();
            results.push((
                MenuIcon::Ui("icons/ui/globe-2.svg"),
                label,
                None,
                Rc::new(move |this, _w, cx| this.go(&parsed_url, mode, f.as_deref(), None, cx)),
            ));
        }

        let space = self.workspace.layout();
        let ids: Vec<String> = self
            .workspace
            .current_tab_ids()
            .into_iter()
            .filter(|id| {
                (!matches!(mode, CommandMode::Split | CommandMode::Replace)
                    || space.group(id).is_none())
                    && (id != &space.active || folder.is_some())
                    && folder
                        .map(|f| self.workspace.locate(id).as_deref() != Some(f))
                        .unwrap_or(true)
            })
            .collect();

        let matched_tabs: Vec<_> = ids
            .iter()
            .filter_map(|id| self.workspace.tabs.get(id))
            .filter(|tab| {
                if query.is_empty() {
                    return true;
                }
                format!("{} {}", tab.title(), tab.url())
                    .to_lowercase()
                    .contains(&query)
            })
            .collect();

        let tab_limit = if query.is_empty() { 5 } else { 4 };
        for tab in matched_tabs
            .iter()
            .filter(|tab| seen.insert(crate::sites::suggestion_key(tab.url())))
            .take(tab_limit)
        {
            let tid = tab.id.clone();
            let turl = tab.url().to_string();
            let f = folder_owned.clone();
            let icon = self.site_menu_icon(tab.home.as_deref().unwrap_or_else(|| tab.url()));
            results.push((
                icon,
                tab.title(),
                Some(domain(tab.url())),
                Rc::new(move |this, _w, cx| {
                    if f.is_some() {
                        this.go(&turl, mode, f.as_deref(), None, cx);
                    } else {
                        if mode == CommandMode::Replace {
                            let old = this.workspace.layout().active.clone();
                            this.replace_split(&old, &tid);
                            this.close_panel(cx);
                        } else {
                            this.select_tab(&tid, mode == CommandMode::Split, cx);
                        }
                    }
                }),
            ));
        }

        if !query.is_empty() {
            for (item, group) in self
                .workspace
                .all_bookmarks()
                .into_iter()
                .filter(|(item, group)| {
                    format!("{} {} {}", item.title, item.url, group)
                        .to_lowercase()
                        .contains(&query)
                })
                .filter(|(item, _)| seen.insert(crate::sites::suggestion_key(&item.url)))
                .take(3)
            {
                let url = item.url.clone();
                let title = item.title.clone();
                let f = folder_owned.clone();
                let icon = self.site_menu_icon(&item.url);
                results.push((
                    icon,
                    item.title,
                    Some(group),
                    Rc::new(move |this, _w, cx| {
                        if f.is_some() || mode == CommandMode::Replace {
                            this.go(&url, mode, f.as_deref(), None, cx);
                        } else {
                            let target = if mode == CommandMode::Split {
                                BookmarkOpenTarget::Split
                            } else {
                                BookmarkOpenTarget::New
                            };
                            this.open_bookmark(&url, Some(&title), target, cx);
                        }
                    }),
                ));
            }

            for visit in self
                .workspace
                .visits
                .iter()
                .take(500)
                .filter(|v| {
                    format!("{} {}", v.title, v.url)
                        .to_lowercase()
                        .contains(&query)
                })
                .filter(|v| {
                    direct.as_ref() != Some(&v.url)
                        && seen.insert(crate::sites::suggestion_key(&v.url))
                })
                .take(4)
            {
                let url = visit.url.clone();
                let f = folder_owned.clone();
                results.push((
                    MenuIcon::Ui("icons/ui/rotate-ccw.svg"),
                    if visit.title.is_empty() {
                        url.clone()
                    } else {
                        visit.title.clone()
                    },
                    Some(trf!("历史 · {}", url)),
                    Rc::new(move |this, _w, cx| this.go(&url, mode, f.as_deref(), None, cx)),
                ));
            }
            if direct.is_some() {
                return results;
            }
            if mode == CommandMode::New && folder.is_none() {
                let top_mode = self.workspace.toolbar_mode == ToolbarMode::Top;
                let mut commands: Vec<(MenuIcon, String, MenuCallback)> = vec![
                    (
                        MenuIcon::Ui(if top_mode {
                            "icons/ui/panel-top-close.svg"
                        } else {
                            "icons/ui/panel-top-open.svg"
                        }),
                        if top_mode {
                            tr("将工具栏移至左侧栏").to_string()
                        } else {
                            tr("将工具栏移至顶部").to_string()
                        },
                        Rc::new(|this, _w, cx| this.toggle_toolbar_mode(cx)),
                    ),
                    (
                        MenuIcon::Ui("icons/ui/panel-left.svg"),
                        tr("切换侧边栏").to_string(),
                        Rc::new(|this, _w, cx| this.toggle_sidebar(cx)),
                    ),
                ];
                if !self.workspace.is_private() {
                    let ordinary: Vec<(MenuIcon, String, MenuCallback)> = vec![
                        (
                            MenuIcon::Ui("icons/ui/star.svg"),
                            tr("添加收藏").to_string(),
                            Rc::new(|this, w, cx| {
                                this.open_bookmark_editor(None, "bm-root", None, None, w, cx);
                            }),
                        ),
                        (
                            MenuIcon::Ui("icons/ui/folder-plus.svg"),
                            tr("新建收藏文件夹").to_string(),
                            Rc::new(|this, w, cx| this.new_bookmark_folder("bm-root", w, cx)),
                        ),
                        (
                            MenuIcon::Ui("icons/ui/folder-plus.svg"),
                            tr("新建固定文件夹").to_string(),
                            Rc::new(|this, w, cx| this.new_pinned_folder(w, cx)),
                        ),
                        (
                            MenuIcon::Ui("icons/ui/circle-plus.svg"),
                            tr("新建空间").to_string(),
                            Rc::new(|this, w, cx| this.open_space_editor(None, w, cx)),
                        ),
                        (
                            MenuIcon::Ui("icons/ui/archive.svg"),
                            tr("已归档的标签页").to_string(),
                            Rc::new(|this, w, cx| this.open_archive(w, cx)),
                        ),
                    ];
                    commands.extend(ordinary);
                }
                for s in &self.workspace.spaces {
                    if s.id != self.workspace.current {
                        let sid = s.id.clone();
                        commands.push((
                            MenuIcon::Space(s.icon),
                            trf!("切换到{}", s.name),
                            Rc::new(move |this, _w, cx| this.switch_space(&sid, cx)),
                        ));
                    }
                }
                for (icon, label, cb) in commands {
                    if label.to_lowercase().contains(&query) {
                        results.push((icon, label, None, cb));
                    }
                }
            }

            let search_target = self.workspace.preferences.search(query_raw);
            let f = folder_owned;
            results.push((
                MenuIcon::Ui("icons/ui/search.svg"),
                trf!("搜索“{}”", query_raw.trim()),
                None,
                Rc::new(move |this, _w, cx| {
                    this.go(&search_target, mode, f.as_deref(), None, cx);
                }),
            ));
        }

        results
    }

    pub(crate) fn command_result_count(
        &self,
        mode: CommandMode,
        folder: Option<&str>,
        query_raw: &str,
    ) -> usize {
        self.build_command_results(mode, folder, query_raw).len()
    }

    pub(crate) fn run_command_result(
        &mut self,
        mode: CommandMode,
        folder: Option<&str>,
        query_raw: &str,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let results = self.build_command_results(mode, folder, query_raw);
        if let Some((_, _, _, run)) = results.into_iter().nth(index) {
            self.close_panel(cx);
            run(self, window, cx);
        }
    }

    fn render_command_panel(
        &self,
        mode: CommandMode,
        folder: Option<&str>,
        theme: &Theme,
        m: &LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let query_raw = self.command_input.read(cx).value().to_string();
        let results = self.build_command_results(mode, folder, &query_raw);
        let selected = if results.is_empty() {
            0
        } else {
            self.command_index.min(results.len() - 1)
        };
        let panel_w = 564.0_f32.min((m.width - 24.0).max(260.0));
        let max_list_h = (m.height * 0.72 - 74.0).max(120.0);
        let lead_icon = if mode == CommandMode::Split {
            "icons/ui/columns-2.svg"
        } else {
            "icons/ui/search.svg"
        };
        let ink = theme.ink;
        let muted = theme.muted;
        let frame = theme.frame;

        let mut list = div()
            .id("command-suggestions-scroll")
            .flex()
            .flex_col()
            .w_full()
            .max_h(px(max_list_h))
            .overflow_y_scroll()
            .track_scroll(&self.command_scroll);
        for (i, (icon, label, detail, run)) in results.into_iter().enumerate() {
            let is_sel = i == selected;
            let mut row = div()
                .id(SharedString::from(format!("cmd-result-{i}")))
                .active(|s| s.opacity(0.7))
                .w_full()
                .h(px(43.0))
                .flex_none()
                .px(px(11.0))
                .rounded(px(7.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .cursor_pointer()
                .text_size(px(14.0))
                .child(
                    div()
                        .w(px(18.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(render_menu_icon(&icon, ink)),
                )
                .child(div().flex_1().min_w_0().truncate().child(label))
                .when_some(detail, |d, det| {
                    d.child(
                        div()
                            .max_w(px(panel_w * 0.38))
                            .truncate()
                            .text_size(px(12.0))
                            .text_color(muted)
                            .child(det),
                    )
                })
                .when(is_sel, |d| {
                    d.child(ui_icon("icons/ui/corner-down-left.svg", 16.0, muted))
                })
                .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                    if *hovered && this.command_index != i {
                        this.command_index = i;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.close_panel(cx);
                    run(this, window, cx);
                }));
            if is_sel {
                row = row.bg(frame);
            } else {
                row = row.hover(move |s| s.bg(frame));
            }
            list = list.child(row);
        }

        if matches!(
            crate::search::parse(
                &query_raw,
                self.provider.as_ref(),
                &self.workspace.preferences
            ),
            Some(crate::search::Input::Unavailable)
        ) {
            list = list.child(
                div()
                    .p(px(12.))
                    .text_color(muted)
                    .text_size(px(13.))
                    .child(tr("指令不可用，请检查拼写或「搜索与提问」设置")),
            );
        }
        let leading = if let Some(item) = &self.provider {
            div()
                .flex()
                .items_center()
                .flex_none()
                .rounded_full()
                .gap(px(6.))
                .px(px(10.))
                .h(px(29.))
                .bg(theme.hover)
                .child(render_menu_icon(&self.provider_icon(item), ink))
                .child(
                    div()
                        .max_w(px(panel_w * 0.30))
                        .truncate()
                        .text_size(px(13.))
                        .child(item.name().to_owned()),
                )
                .into_any_element()
        } else {
            ui_icon(lead_icon, 20., muted).into_any_element()
        };

        div()
            .id("command-panel-popup")
            .capture_key_down(cx.listener(|app, event: &gpui::KeyDownEvent, w, cx| {
                let key = &event.keystroke;
                let mods = &key.modifiers;
                let input = app.command_input.read(cx);
                if input.is_composing() || mods.control || mods.alt || mods.platform || mods.shift {
                    return;
                }
                let value = input.value();
                if key.key == "tab" && app.provider.is_none() {
                    use crate::search::{self, Input};
                    let (provider, text) =
                        match search::parse(value, None, &app.workspace.preferences) {
                            Some(Input::Pick(items)) => (
                                items[app.command_index.min(items.len() - 1)].clone(),
                                String::new(),
                            ),
                            Some(Input::Ready(item, text)) => (item, text.to_owned()),
                            _ => return,
                        };
                    app.select_provider(Some(provider), &text, w, cx);
                } else {
                    return;
                }
                cx.stop_propagation();
                w.prevent_default();
            }))
            .child(self.overlay_marker(12., theme.surface))
            .w(px(panel_w))
            .p(px(7.0))
            .rounded(px(12.0))
            .bg(theme.surface)
            .text_color(ink)
            .shadow(theme.float_shadow())
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .h(px(54.0))
                    .pl(px(12.0))
                    .pr(px(5.0))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(leading)
                    .child(self.command_input.clone())
                    .child(
                        tool_button(
                            "cmd-close-btn",
                            32.0,
                            7.0,
                            muted,
                            ink,
                            theme.hover,
                            false,
                            false,
                        )
                        .child(ui_icon("icons/ui/x.svg", 17.0, muted))
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _w, cx| {
                                this.close_panel(cx);
                            },
                        )),
                    ),
            )
            .child(list)
            .into_any_element()
    }

    fn render_bookmark_editor(
        &self,
        item_id: Option<&str>,
        _parent_id: &str,
        theme: &Theme,
        m: &LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let existing = item_id.and_then(|id| self.workspace.find_bookmark_link(id));
        let existing_parent = item_id
            .and_then(|id| self.workspace.find_bookmark_parent(id))
            .map(|(p, _)| p);
        let can_favorite = existing_parent.as_deref() == Some("bm-favorites")
            || self.workspace.favorites.len() < 8;
        let heading = if existing.is_some() {
            tr("编辑收藏")
        } else {
            tr("添加收藏")
        };
        let dialog_w = 370.0_f32.min((m.width - 24.0).max(260.0));
        let raw_url_non_empty = !self.bm_url_input.read(cx).value().trim().is_empty();

        let mut dest_options: Vec<(String, String)> = Vec::new();
        if can_favorite {
            dest_options.push(("bm-favorites".to_string(), tr("高频收藏").to_string()));
        }
        dest_options.push(("bm-root".to_string(), tr("收藏夹根目录").to_string()));
        for (fid, fname, depth) in self.workspace.list_bookmark_folders() {
            let prefix = "　".repeat(depth.min(3));
            dest_options.push((fid, format!("{prefix}{fname}")));
        }
        let current_dest_label = dest_options
            .iter()
            .find(|(id, _)| id == &self.bm_parent_draft)
            .map(|(_, label)| label.clone())
            .unwrap_or_else(|| tr("收藏夹根目录").to_string());

        let ink = theme.ink;
        let muted = theme.muted;
        let surface = theme.surface;
        let frame = theme.frame;
        let item_id_save = item_id.map(ToString::to_string);

        let mut save_btn = div()
            .id("bm-save-btn")
            .px(px(17.0))
            .py(px(9.0))
            .rounded(px(7.0))
            .bg(ink)
            .text_color(surface)
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .child(tr("保存"));
        if raw_url_non_empty {
            save_btn = save_btn
                .cursor_pointer()
                .hover(move |s| s.bg(muted))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.save_bookmark_editor(item_id_save.as_deref(), window, cx);
                }));
        } else {
            save_btn = save_btn.opacity(0.28);
        }

        div()
            .id("bookmark-editor-dialog")
            .child(self.overlay_marker(12., theme.surface))
            .w(px(dialog_w))
            .p(px(23.0))
            .rounded(px(12.0))
            .bg(surface)
            .text_color(ink)
            .shadow(theme.float_shadow())
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(heading),
            )
            .child(div().mt(px(19.0)).child(self.bm_title_input.clone()))
            .child(div().mt(px(10.0)).child(self.bm_url_input.clone()))
            .when_some(self.bm_error.clone(), |d, err| {
                d.child(
                    div()
                        .mt(px(6.0))
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.danger)
                        .child(err),
                )
            })
            .child(
                div()
                    .id("bm-folder-picker-btn")
                    .mt(px(10.0))
                    .h(px(38.0))
                    .px(px(12.0))
                    .rounded(px(7.0))
                    .bg(frame)
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .text_size(px(13.5))
                    .child(div().truncate().child(current_dest_label))
                    .child(ui_icon("icons/ui/chevron-down.svg", 15.0, muted))
                    .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                        this.bm_folder_picker_open = !this.bm_folder_picker_open;
                        cx.notify();
                    })),
            )
            .when(self.bm_folder_picker_open, |d| {
                let mut opts = div()
                    .id("bm-folder-picker-list")
                    .mt(px(6.0))
                    .p(px(4.0))
                    .rounded(px(8.0))
                    .bg(frame)
                    .max_h(px(150.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.0));
                for (idx, (oid, olabel)) in dest_options.into_iter().enumerate() {
                    let active_opt = oid == self.bm_parent_draft;
                    let oid_sel = oid.clone();
                    opts = opts.child(
                        div()
                            .id(SharedString::from(format!("bm-dest-opt-{idx}")))
                            .h(px(30.0))
                            .px(px(10.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .text_size(px(13.0))
                            .when(active_opt, |el| {
                                el.bg(surface).font_weight(FontWeight::MEDIUM)
                            })
                            .when(!active_opt, |el| el.hover(move |s| s.bg(surface)))
                            .child(olabel)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                this.bm_parent_draft = oid_sel.clone();
                                this.bm_folder_picker_open = false;
                                cx.notify();
                            })),
                    );
                }
                d.child(opts)
            })
            .child(
                div()
                    .mt(px(24.0))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(10.0))
                    .when_some(existing.map(|b| b.id), |d, del_id| {
                        d.child(
                            div()
                                .id("bm-delete-btn")
                                .px(px(14.0))
                                .py(px(9.0))
                                .rounded(px(7.0))
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .cursor_pointer()
                                .hover(move |s| s.bg(frame))
                                .child(tr("删除"))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.delete_bookmark(&del_id, cx);
                                })),
                        )
                        .child(div().flex_1())
                    })
                    .child(
                        div()
                            .id("bm-cancel-btn")
                            .px(px(17.0))
                            .py(px(9.0))
                            .rounded(px(7.0))
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .cursor_pointer()
                            .hover(move |s| s.bg(frame))
                            .child(tr("取消"))
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.close_panel(cx);
                            })),
                    )
                    .child(save_btn),
            )
            .into_any_element()
    }

    fn render_archive_panel(
        &self,
        theme: &Theme,
        m: &LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let query = self
            .archive_search_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let sleeping = self.archive_sleep;
        let mut asleep: Vec<_> = self
            .workspace
            .layout()
            .today
            .iter()
            .filter_map(|id| {
                let tab = self.workspace.tabs.get(id)?;
                Some((tab, tab.suspended_at?))
            })
            .collect();
        let counts = [self.workspace.archive.len(), asleep.len()];
        let has_archive = counts[usize::from(sleeping)] != 0;
        let mut filtered = if sleeping {
            asleep.sort_by_key(|(_, time)| std::cmp::Reverse(*time));
            asleep
        } else {
            self.workspace
                .archive
                .iter()
                .map(|entry| (&entry.tab, entry.time_ms))
                .collect()
        };
        if !query.is_empty() {
            filtered.retain(|(tab, _)| {
                format!("{} {}", tab.title(), tab.url())
                    .to_lowercase()
                    .contains(&query)
            });
        }
        let panel_w = 350.0_f32.min((m.width - 24.0).max(260.0));
        let max_h = (m.height * 0.86).min(550.0).max(200.0);
        let ink = theme.ink;
        let muted = theme.muted;
        let frame = theme.frame;

        let mut list = div().flex().flex_col().w_full();
        if filtered.is_empty() {
            list = list.child(
                div()
                    .py(px(36.0))
                    .flex()
                    .justify_center()
                    .text_size(px(13.0))
                    .text_color(muted)
                    .child(if query.is_empty() {
                        if sleeping {
                            tr("暂无休眠标签页")
                        } else {
                            tr("暂无已归档的标签页")
                        }
                    } else {
                        tr("没有找到匹配的标签页")
                    }),
            );
        } else {
            for (tab, time) in filtered {
                let tid = tab.id.clone();
                let mut title = tab.title();
                if !sleeping
                    && let Some(entry) = self
                        .workspace
                        .archive
                        .iter()
                        .find(|e| e.tab.id == tid && e.whole)
                    && let Some(g) = &entry.group
                {
                    title = trf!("分屏组合 · {} 页 · {}", g.tree.ids().len(), title);
                }
                let icon = icon_for(tab.home.as_deref().unwrap_or_else(|| tab.url()));
                let ts = relative_time(time);
                list = list.child(
                    div()
                        .id(SharedString::from(format!("archive-item-{tid}")))
                        .w_full()
                        .h(px(39.0))
                        .px(px(11.0))
                        .rounded(px(7.0))
                        .flex()
                        .items_center()
                        .gap(px(11.0))
                        .cursor_pointer()
                        .text_size(px(13.5))
                        .hover(move |s| s.bg(frame))
                        .child(site_mark(icon, 16.0, ink))
                        .child(div().flex_1().min_w_0().truncate().child(title))
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(11.0))
                                .text_color(muted)
                                .child(ts),
                        )
                        .child(ui_icon("icons/ui/rotate-ccw.svg", 15.0, muted))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            if sleeping {
                                this.select_tab(&tid, false, cx);
                            } else {
                                this.restore_tab(Some(&tid), cx);
                            }
                        })),
                );
            }
        }

        div()
            .id("archive-panel-popup")
            .child(self.overlay_marker(12., theme.surface))
            .w(px(panel_w))
            .max_h(px(max_h))
            .pt(px(16.0))
            .px(px(9.0))
            .pb(px(9.0))
            .rounded(px(12.0))
            .bg(theme.surface)
            .text_color(ink)
            .shadow(theme.float_shadow())
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .pl(px(10.0))
                    .pr(px(4.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div().flex().gap(px(4.)).children(
                            [tr("归档"), tr("休眠")]
                                .into_iter()
                                .enumerate()
                                .map(|(i, label)| {
                                    let selected = sleeping == (i == 1);
                                    div()
                                        .id(label)
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .px(px(12.))
                                        .h(px(32.))
                                        .rounded(px(8.))
                                        .bg(if selected {
                                            frame
                                        } else {
                                            gpui::transparent_black()
                                        })
                                        .text_color(if selected { ink } else { muted })
                                        .text_size(px(14.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(frame))
                                        .child(label)
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(muted)
                                                .child(counts[i].to_string()),
                                        )
                                        .on_click(cx.listener(move |a, _, w, cx| {
                                            a.archive_section(i == 1, w, cx)
                                        }))
                                }),
                        ),
                    )
                    .child(
                        tool_button(
                            "archive-close-btn",
                            32.0,
                            7.0,
                            muted,
                            ink,
                            theme.hover,
                            false,
                            false,
                        )
                        .child(ui_icon("icons/ui/x.svg", 18.0, muted))
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _w, cx| {
                                this.close_panel(cx);
                            },
                        )),
                    ),
            )
            .when(has_archive, |d| {
                d.child(
                    div()
                        .mx(px(5.0))
                        .my(px(12.0))
                        .px(px(10.0))
                        .h(px(36.0))
                        .rounded(px(7.0))
                        .bg(frame)
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(ui_icon("icons/ui/search.svg", 16.0, muted))
                        .child(self.archive_search_input.clone()),
                )
            })
            .child(
                div()
                    .id("archive-list-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.archive_scroll)
                    .child(list),
            )
            .when(has_archive && !sleeping, |d| {
                d.child(
                    div().w_full().flex().justify_end().mt(px(10.0)).child(
                        div()
                            .id("archive-clear-btn")
                            .px(px(9.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .text_size(px(12.0))
                            .text_color(muted)
                            .cursor_pointer()
                            .hover(move |s| s.bg(frame))
                            .child(tr("清空归档"))
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.panel = Some(Panel::ClearArchive);
                                cx.notify();
                            })),
                    ),
                )
            })
            .into_any_element()
    }

    fn render_space_editor(
        &self,
        id: Option<&str>,
        theme: &Theme,
        m: &LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let existing = id.and_then(|sid| self.workspace.space_by_id(sid));
        let heading = if existing.is_some() {
            tr("编辑空间")
        } else {
            tr("新建空间")
        };
        let submit_label = if existing.is_some() {
            tr("保存")
        } else {
            tr("创建")
        };
        let can_submit = !self.space_name_input.read(cx).value().trim().is_empty();
        let dialog_w = 370.0_f32.min((m.width - 24.0).max(260.0));
        let ink = theme.ink;
        let muted = theme.muted;
        let surface = theme.surface;
        let frame = theme.frame;
        let hover_bg = theme.hover;
        let id_save = id.map(ToString::to_string);

        let mut save_btn = div()
            .id("space-save-btn")
            .px(px(17.0))
            .py(px(9.0))
            .rounded(px(7.0))
            .bg(ink)
            .text_color(surface)
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .child(submit_label);
        if can_submit {
            save_btn = save_btn
                .cursor_pointer()
                .hover(move |s| s.bg(muted))
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.save_space_editor(id_save.as_deref(), cx);
                }));
        } else {
            save_btn = save_btn.opacity(0.28);
        }

        div()
            .id("space-editor-dialog")
            .child(self.overlay_marker(12., theme.surface))
            .w(px(dialog_w))
            .p(px(23.0))
            .rounded(px(12.0))
            .bg(surface)
            .text_color(ink)
            .shadow(theme.float_shadow())
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(heading),
            )
            .child(div().mt(px(19.0)).child(self.space_name_input.clone()))
            .child(
                div()
                    .mt(px(15.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(3.0))
                    .children(ALL_SPACE_ICONS.iter().map(|&icon| {
                        let selected = self.space_icon_draft == icon;
                        let mut btn = div()
                            .id(SharedString::from(format!("space-icon-{icon:?}")))
                            .w(px(32.0))
                            .h(px(32.0))
                            .rounded(px(7.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(space_mark(icon, 17.0, if selected { surface } else { ink }));
                        if selected {
                            btn = btn.bg(ink);
                        } else {
                            btn = btn.hover(move |s| s.bg(hover_bg));
                        }
                        btn.on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.space_icon_draft = icon;
                            cx.notify();
                        }))
                    })),
            )
            .child(
                div()
                    .mt(px(14.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .children(
                        [
                            None,
                            Some(0x3578dc),
                            Some(0x139985),
                            Some(0x77a334),
                            Some(0xd48829),
                            Some(0xe65c56),
                            Some(0xcc548a),
                            Some(0x9162d8),
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(index, color)| {
                            let tint = color.map(|c| gpui::rgb(c).into()).unwrap_or(ink);
                            div()
                                .id(("space-color", index))
                                .size(px(27.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .when(self.space_color_draft == color, |d| {
                                    d.border_2().border_color(tint)
                                })
                                .child(div().size(px(17.)).rounded_full().bg(tint))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.space_color_draft = color;
                                    cx.notify();
                                }))
                        }),
                    ),
            )
            .child(
                div()
                    .mt(px(24.0))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(10.0))
                    .child(
                        div()
                            .id("space-cancel-btn")
                            .px(px(17.0))
                            .py(px(9.0))
                            .rounded(px(7.0))
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .cursor_pointer()
                            .hover(move |s| s.bg(frame))
                            .child(tr("取消"))
                            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.close_panel(cx);
                            })),
                    )
                    .child(save_btn),
            )
            .into_any_element()
    }

    fn render_shortcuts_dialog(
        &self,
        theme: &Theme,
        m: &LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let dialog_w = 370.0_f32.min((m.width - 24.0).max(260.0));
        let ink = theme.ink;
        let muted = theme.muted;

        let mut rows = div()
            .id("shortcuts-list")
            .flex()
            .flex_col()
            .w_full()
            .max_h(px(m.height - 120.))
            .overflow_y_scroll();
        for (label, keys) in SHORTCUTS {
            if self.workspace.is_private()
                && matches!(
                    *keys,
                    "Alt 1-9"
                        | "Ctrl Shift D"
                        | "Ctrl Shift T"
                        | "Ctrl H"
                        | "Ctrl Shift H"
                        | "Ctrl Shift Delete"
                )
            {
                continue;
            }
            let label = if self.workspace.is_private() && *keys == "F2" {
                tr("重命名标签")
            } else {
                tr(label)
            };
            rows = rows.child(
                div()
                    .min_h(px(34.0))
                    .pr(px(5.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(13.0))
                    .child(label)
                    .child(kbd_badge(*keys, muted)),
            );
        }

        div()
            .id("shortcuts-dialog")
            .child(self.overlay_marker(12., theme.surface))
            .w(px(dialog_w))
            .p(px(23.0))
            .rounded(px(12.0))
            .bg(theme.surface)
            .text_color(ink)
            .shadow(theme.float_shadow())
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .mb(px(12.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("键盘快捷键")),
                    )
                    .child(
                        tool_button(
                            "shortcuts-close-btn",
                            32.0,
                            7.0,
                            muted,
                            ink,
                            theme.hover,
                            false,
                            false,
                        )
                        .child(ui_icon("icons/ui/x.svg", 18.0, muted))
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _w, cx| {
                                this.close_panel(cx);
                            },
                        )),
                    ),
            )
            .child(rows)
            .into_any_element()
    }

    fn render_confirm_dialog(
        &self,
        deleting_space: bool,
        theme: &Theme,
        m: &LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let dialog_w = 370.0_f32.min((m.width - 24.0).max(260.0));
        let title = if deleting_space {
            trf!("删除“{}”？", self.workspace.current_space().name)
        } else {
            tr("清空归档？").to_string()
        };
        let body = if deleting_space {
            tr(
                "将从所有窗口删除此空间的标签、收藏、历史、密码和网站数据，无法撤销。已下载的文件会保留。",
            )
        } else {
            tr("清空后将无法再恢复这些标签页。")
        };
        let confirm_label = if deleting_space {
            tr("删除空间")
        } else {
            tr("清空归档")
        };
        let ink = theme.ink;
        let muted = theme.muted;
        let surface = theme.surface;
        let frame = theme.frame;

        div()
            .id("confirm-dialog")
            .child(self.overlay_marker(12., theme.surface))
            .w(px(dialog_w))
            .p(px(23.0))
            .rounded(px(12.0))
            .bg(surface)
            .text_color(ink)
            .shadow(theme.float_shadow())
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .my(px(12.0))
                    .text_size(px(14.0))
                    .line_height(px(22.0))
                    .text_color(muted)
                    .child(body),
            )
            .child(
                div()
                    .mt(px(14.0))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(10.0))
                    .child(
                        div()
                            .id("confirm-cancel-btn")
                            .px(px(17.0))
                            .py(px(9.0))
                            .rounded(px(7.0))
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .cursor_pointer()
                            .hover(move |s| s.bg(frame))
                            .child(tr("取消"))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                if deleting_space {
                                    this.close_panel(cx);
                                } else {
                                    this.panel = Some(Panel::Archive);
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        div()
                            .id("confirm-ok-btn")
                            .px(px(17.0))
                            .py(px(9.0))
                            .rounded(px(7.0))
                            .bg(ink)
                            .text_color(surface)
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .cursor_pointer()
                            .hover(move |s| s.bg(muted))
                            .child(confirm_label)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                if deleting_space {
                                    this.delete_space(cx);
                                } else {
                                    this.workspace.archive.clear();
                                }
                                this.close_panel(cx);
                            })),
                    ),
            )
            .into_any_element()
    }
}

impl MugiApp {
    fn split_actions(&self, kind: MenuKind, point: Point<Pixels>) -> Vec<MenuAction> {
        use crate::split::Tree;
        let l = self.workspace.layout();
        let Some(group) = l.current_group() else {
            return vec![];
        };
        let ids = group.tree.ids();
        let focus = l.active.clone();
        if kind == MenuKind::Swap {
            return ids
                .into_iter()
                .filter(|id| id != &focus)
                .map(|id| {
                    let title = self.workspace.tabs[&id].title();
                    MenuAction::ui("icons/ui/slide-right.svg", title, move |a, _, cx| {
                        if let Some(g) = a.workspace.layout_mut().current_mut() {
                            g.swap(&g.focus.clone(), &id);
                        }
                        cx.notify();
                    })
                })
                .collect();
        }
        if let MenuKind::Divider(key) = kind {
            return vec![
                MenuAction::ui(
                    "icons/ui/slide-right.svg",
                    tr("交换两侧"),
                    move |a, _, cx| {
                        if let Some(Tree::Cut { children, .. }) = a
                            .workspace
                            .layout_mut()
                            .current_mut()
                            .and_then(|g| g.tree.node(key))
                        {
                            children.swap(0, 1);
                        }
                        cx.notify();
                    },
                ),
                MenuAction::ui(
                    "icons/ui/columns-2.svg",
                    tr("切换分割方向"),
                    move |a, _, cx| {
                        if let Some(Tree::Cut { vertical, .. }) = a
                            .workspace
                            .layout_mut()
                            .current_mut()
                            .and_then(|g| g.tree.node(key))
                        {
                            *vertical = !*vertical;
                        }
                        cx.notify();
                    },
                ),
                MenuAction::ui(
                    "icons/ui/sliders-horizontal.svg",
                    tr("局部均分"),
                    move |a, _, cx| {
                        if let Some(g) = a.workspace.layout_mut().current_mut() {
                            g.tree.set_ratio(key, 0.5);
                        }
                        cx.notify();
                    },
                ),
            ];
        }
        let mut actions = vec![];
        if ids.len() < 4 {
            actions.push(MenuAction::ui(
                "icons/ui/plus.svg",
                tr("添加页面"),
                |a, w, cx| a.open_command(CommandMode::Split, None, w, cx),
            ));
        }
        let two = ids.len() == 2;
        actions.push(MenuAction::ui(
            "icons/ui/slide-right.svg",
            tr("交换位置"),
            move |a, _, cx| {
                if two {
                    if let Some(Tree::Cut { children, .. }) =
                        a.workspace.layout_mut().current_mut().map(|g| &mut g.tree)
                    {
                        children.swap(0, 1);
                    }
                    cx.notify();
                } else {
                    a.open_menu(MenuKind::Swap, point, None, cx);
                }
            },
        ));
        if two {
            let vertical = matches!(group.tree, Tree::Cut { vertical: true, .. });
            actions.push(MenuAction::ui(
                "icons/ui/columns-2.svg",
                if vertical {
                    tr("切换上下分屏")
                } else {
                    tr("切换左右分屏")
                },
                |a, _, cx| {
                    if let Some(g) = a.workspace.layout_mut().current_mut()
                        && let Tree::Cut { vertical, .. } = &mut g.tree
                    {
                        *vertical = !*vertical;
                        g.solo = false;
                    }
                    cx.notify();
                },
            ));
        }
        actions.push(MenuAction::ui(
            "icons/ui/rotate-cw.svg",
            tr("顺时针旋转"),
            |a, _, cx| {
                if let Some(g) = a.workspace.layout_mut().current_mut() {
                    g.tree.transform(true);
                    g.solo = false;
                }
                cx.notify();
            },
        ));
        actions.push(MenuAction::ui(
            "icons/ui/columns-2.svg",
            tr("左右镜像"),
            |a, _, cx| {
                if let Some(g) = a.workspace.layout_mut().current_mut() {
                    g.tree.transform(false);
                    g.solo = false;
                }
                cx.notify();
            },
        ));
        actions.push(MenuAction::ui(
            "icons/ui/sliders-horizontal.svg",
            tr("恢复均分"),
            |a, _, cx| {
                if let Some(g) = a.workspace.layout_mut().current_mut() {
                    g.tree.equalize();
                    g.solo = false;
                }
                cx.notify();
            },
        ));
        actions.push(MenuAction::ui(
            if group.solo {
                "icons/ui/minimize-2.svg"
            } else {
                "icons/ui/maximize-2.svg"
            },
            if group.solo {
                tr("恢复分屏")
            } else {
                tr("聚焦当前页面")
            },
            |a, _, cx| {
                if let Some(g) = a.workspace.layout_mut().current_mut() {
                    g.solo = !g.solo;
                }
                cx.notify();
            },
        ));
        actions.push(MenuAction::ui(
            "icons/ui/copy.svg",
            tr("替换当前页面"),
            |a, w, cx| a.open_command(CommandMode::Replace, None, w, cx),
        ));
        actions.push(MenuAction::ui(
            "icons/ui/external-link.svg",
            tr("移出当前页面"),
            |a, _, cx| {
                let l = a.workspace.layout_mut();
                let id = l.active.clone();
                l.prune(|x| x != id);
                cx.notify();
            },
        ));
        if !self.workspace.is_private() {
            actions.push(MenuAction::ui(
                "icons/ui/star.svg",
                tr("保存为组合"),
                |a, _, cx| {
                    if a.workspace.save_group(None).is_some() {
                        a.show_notice(tr("分屏组合已保存到收藏夹"), None, cx);
                    }
                },
            ));
        }
        actions.push(MenuAction::ui(
            "icons/ui/minus.svg",
            tr("解除分屏"),
            move |a, _, cx| {
                a.workspace.layout_mut().ungroup(&focus);
                cx.notify();
            },
        ));
        actions.push(MenuAction::ui(
            "icons/ui/x.svg",
            tr("关闭整个组合"),
            move |a, _, cx| a.request_close(ids.clone(), true, false, cx),
        ));
        actions
    }
}
