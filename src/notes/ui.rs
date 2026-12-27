use super::*;
use crate::MenuKind;
use crate::{
    ResizeDrag,
    address_input::{InputEvent, InputStyle, TextInput},
    components::{tool_button, ui_icon},
    setup::{column, row},
    theme::LayoutMetrics,
    workspace::ToolbarMode,
};
use gpui::{AnyElement, ClickEvent, FontWeight, Hsla, MouseButton, MouseDownEvent, div, px};

fn action(
    label: &'static str,
    t: &Theme,
    cx: &Context<MugiApp>,
    f: impl Fn(&mut MugiApp, &mut Window, &mut Context<MugiApp>) + 'static,
) -> AnyElement {
    let hover = t.hover;
    div()
        .id(label)
        .flex_none()
        .px(px(8.))
        .py(px(5.))
        .rounded(px(6.))
        .text_size(px(13.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(label)
        .on_click(cx.listener(move |a, _: &ClickEvent, w, cx| {
            f(a, w, cx);
            cx.notify()
        }))
        .into_any_element()
}

impl MugiApp {
    fn note_tool(
        &self,
        icon: &'static str,
        label: &'static str,
        t: &Theme,
        cx: &Context<Self>,
        f: impl Fn(&mut MugiApp, &mut Window, &mut Context<MugiApp>) + 'static,
    ) -> AnyElement {
        let tip = crate::sidebar::PaneTip(label.into(), t.surface, t.ink, self.markers.clone());
        tool_button(label, 28., 6., t.ink, t.ink, t.hover, false, false)
            .child(ui_icon(icon, 16., t.ink))
            .tooltip(move |_, cx| cx.new(|_| tip.clone()).into())
            .on_click(cx.listener(move |a, _: &ClickEvent, w, cx| {
                f(a, w, cx);
                cx.notify();
            }))
            .into_any_element()
    }

    pub(crate) fn open_notes(
        &mut self,
        filter: Option<String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.notes_enabled() {
            return;
        }
        self.close_panel(cx);
        self.notes.filter = filter;
        self.notes.query.clear();
        let theme = Theme::for_mode(self.workspace.theme);
        let field = cx.new(|cx| {
            TextInput::new(
                tr("搜索笔记"),
                InputStyle::page_search(&theme, 32., 13.),
                cx,
            )
        });
        cx.subscribe_in(&field, w, |a, _, ev: &InputEvent, w, cx| {
            match ev {
                InputEvent::Changed(s) => a.notes.query = s.clone(),
                InputEvent::Escape => {
                    a.close_panel(cx);
                    w.focus(&a.focus_handle, cx);
                }
                InputEvent::Submit(_) => {
                    if let Some(e) = a.note_items(cx).first().cloned() {
                        a.show_note(
                            Some(e),
                            Format::Rich,
                            a.notes.filter.is_some() && a.side_allowed(),
                            w,
                            cx,
                        )
                    }
                }
                _ => return,
            }
            cx.notify()
        })
        .detach();
        field.update(cx, |f, cx| f.focus(w, cx));
        self.notes.search = Some(field);
        self.panel = Some(Panel::Notes);
        cx.notify();
    }
    fn note_items(&self, cx: &App) -> Vec<Entry> {
        let q = self.notes.query.trim().to_lowercase();
        cx.global::<Library>()
            .entries
            .iter()
            .filter(|e| {
                self.notes
                    .filter
                    .as_ref()
                    .is_none_or(|key| e.site.as_ref() == Some(key))
                    && (e.title.to_lowercase().contains(&q)
                        || e.site.as_ref().is_some_and(|s| s.contains(&q)))
            })
            .cloned()
            .collect()
    }
    pub(crate) fn note_badge(
        &self,
        id: &str,
        url: &str,
        t: &Theme,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        if !self.notes_enabled() || !self.workspace.preferences.notes.badges {
            return None;
        }
        let domain = site(url)?;
        if !cx
            .global::<Library>()
            .entries
            .iter()
            .any(|e| e.site.as_ref() == Some(&domain))
        {
            return None;
        }
        let id = id.to_owned();
        Some(
            tool_button("note-badge", 22., 5., t.ink, t.ink, t.hover, false, false)
                .child(ui_icon("icons/ui/book-open.svg", 14., t.ink))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |a, _: &ClickEvent, w, cx| {
                    cx.stop_propagation();
                    a.select_tab(&id, false, cx);
                    let entries: Vec<_> = cx
                        .global::<Library>()
                        .entries
                        .iter()
                        .filter(|e| e.site.as_ref() == Some(&domain))
                        .cloned()
                        .collect();
                    if entries.len() == 1 && a.side_allowed() {
                        a.show_note(entries.first().cloned(), Format::Rich, true, w, cx)
                    } else {
                        a.open_notes(Some(domain.clone()), w, cx)
                    }
                }))
                .into_any_element(),
        )
    }
    pub(crate) fn notes_panel(
        &self,
        t: &Theme,
        m: &LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hover = t.hover;
        let items = self.note_items(cx);
        let filter = self.notes.filter.is_some();
        let site = self.note_site();
        let mut panel = column()
            .id("notes-panel")
            .gap(px(8.))
            .w(px(288_f32.min(m.width - 24.)))
            .h(px((m.height - 100.).max(180.)))
            .rounded(px(15.))
            .shadow(t.float_shadow())
            .bg(t.surface)
            .p(px(12.))
            .occlude()
            .child(self.overlay_marker(15., t.surface))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                row()
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(15.))
                            .child(tr("笔记")),
                    )
                    .child(self.note_tool(
                        "icons/ui/folder-open.svg",
                        tr("打开文件"),
                        t,
                        cx,
                        Self::pick_note,
                    ))
                    .child(
                        self.note_tool("icons/ui/x.svg", tr("关闭"), t, cx, |a, _, cx| {
                            a.close_panel(cx)
                        }),
                    ),
            )
            .child(
                row()
                    .rounded(px(7.))
                    .bg(t.frame)
                    .child(ui_icon("icons/ui/search.svg", 14., t.muted))
                    .px(px(9.))
                    .child(div().flex_1().min_w_0().children(self.notes.search.clone())),
            )
            .child(
                row()
                    .gap(px(2.))
                    .child(ui_icon("icons/ui/plus.svg", 16., t.muted))
                    .child(action(tr("新建笔记"), t, cx, move |a, w, cx| {
                        a.show_note(None, Format::Rich, filter && a.side_allowed(), w, cx)
                    }))
                    .child(action("MD", t, cx, move |a, w, cx| {
                        a.show_note(None, Format::Markdown, filter && a.side_allowed(), w, cx)
                    })),
            );
        if let Some(domain) = site {
            panel = panel.child(
                row()
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_color(t.muted)
                            .child(domain.clone()),
                    )
                    .child(action(
                        if filter {
                            tr("全部笔记")
                        } else {
                            tr("本站笔记")
                        },
                        t,
                        cx,
                        move |a, _, _| a.notes.filter = (!filter).then(|| domain.clone()),
                    ))
                    .when(self.side_allowed(), |d| {
                        d.child(self.note_tool(
                            "icons/ui/columns-2.svg",
                            tr("旁写"),
                            t,
                            cx,
                            Self::new_note,
                        ))
                    }),
            );
        }
        panel
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .id("notes-rows")
                    .overflow_y_scroll()
                    .when(items.is_empty(), |d| {
                        d.child(div().py(px(18.)).text_color(t.muted).child(tr("暂无笔记")))
                    })
                    .children(items.into_iter().enumerate().map(|(i, e)| {
                        let side = filter && self.side_allowed();
                        let menu_path = e.path.to_string_lossy().into_owned();
                        let active = self
                            .notes
                            .doc
                            .as_ref()
                            .is_some_and(|d| d.entry.path == e.path && d.original.is_some());
                        row()
                            .id(("note", i))
                            .when(active, |d| d.bg(hover))
                            .cursor_pointer()
                            .rounded(px(8.))
                            .px(px(8.))
                            .py(px(6.))
                            .hover(move |s| s.bg(hover))
                            .child(ui_icon("icons/ui/file.svg", 16., t.muted))
                            .child(
                                column()
                                    .gap(px(2.))
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div().text_size(px(13.)).truncate().child(e.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(12.))
                                            .text_color(t.muted)
                                            .child(
                                                e.site
                                                    .clone()
                                                    .unwrap_or_else(|| tr("独立笔记").into()),
                                            ),
                                    ),
                            )
                            .child(
                                div().text_size(px(11.)).text_color(t.muted).child(
                                    e.path
                                        .extension()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .to_uppercase(),
                                ),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |a, ev: &MouseDownEvent, _w, cx| {
                                    cx.stop_propagation();
                                    a.open_menu(
                                        MenuKind::Note,
                                        ev.position,
                                        Some(menu_path.clone()),
                                        cx,
                                    );
                                }),
                            )
                            .on_click(cx.listener(move |a, _: &ClickEvent, w, cx| {
                                a.show_note(Some(e.clone()), Format::Rich, side, w, cx)
                            }))
                    })),
            )
            .into_any_element()
    }

    pub(crate) fn note_width(&self, m: &LayoutMetrics) -> f32 {
        let total = (m.width - m.rail - m.edge).max(1.);
        if self.notes.full() {
            total
        } else {
            self.notes
                .width
                .unwrap_or(total * 0.46)
                .clamp(320_f32.min(total * 0.5), (total - 240.).max(total * 0.5))
        }
    }
    pub(crate) fn note_view(
        &self,
        t: &Theme,
        m: &LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let d = self.notes.doc.as_ref()?;
        let width = self.note_width(m);
        let top = if self.workspace.toolbar_mode == ToolbarMode::Sidebar {
            m.page_top()
        } else {
            m.bar
        };
        let read = d.editor.read(cx).read_only;
        let ed = d.editor.clone();
        let note_focused = self.notes.split_focused();
        let focus_tint: Hsla = gpui::rgb(if t.is_dark() { 0x92b5ff } else { 0x2456cc }).into();
        let mut bar = row()
            .flex_none()
            .gap(px(3.))
            .h(px(44.))
            .px(px(10.))
            .text_size(px(13.))
            .child(action(tr("笔记"), t, cx, |a, w, cx| {
                a.open_notes(None, w, cx)
            }))
            .child(ui_icon("icons/ui/chevron-right.svg", 13., t.muted))
            .when(width > 540., |bar| {
                bar.child(
                    div().max_w(px(170.)).truncate().text_color(t.muted).child(
                        d.entry
                            .site
                            .clone()
                            .unwrap_or_else(|| tr("独立笔记").into()),
                    ),
                )
                .child(ui_icon("icons/ui/chevron-right.svg", 13., t.muted))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(d.entry.title.clone()),
            );
        if self.notes.error {
            bar = bar
                .child(action(tr("保存失败，重试"), t, cx, |a, _, cx| {
                    a.notes.flush(cx);
                }))
                .child(action(tr("另存副本"), t, cx, |a, _, cx| {
                    if let Err(err) = a.notes.save_copy(cx) {
                        tracing::warn!(%err, "note copy failed");
                        a.show_notice(tr("保存失败，重试"), None, cx);
                    } else {
                        a.show_notice(tr("已保存富文本副本"), None, cx);
                    }
                }));
        } else if d.dirty {
            bar = bar.child("•");
        }
        if !self.notes.error && !d.full && !read {
            bar = bar.child(self.note_tool(
                "icons/quote.svg",
                tr("引用"),
                t,
                cx,
                Self::quote_selection,
            ));
        }
        if !self.notes.error && width > 360. {
            bar = bar
                .child(
                    self.note_tool("icons/ui/search.svg", tr("查找"), t, cx, |a, w, cx| {
                        a.find_note(w, cx)
                    }),
                )
                .child(
                    self.note_tool("icons/list.svg", tr("大纲"), t, cx, |a, w, cx| {
                        if let Some(d) = &a.notes.doc {
                            d.editor.update(cx, |e, cx| e.toggle_outline(w, cx));
                        }
                    }),
                );
        }
        bar = bar.child(self.note_tool(
            if read {
                "icons/pen-line.svg"
            } else {
                "icons/eye.svg"
            },
            if read {
                tr("编辑")
            } else {
                tr("阅读模式")
            },
            t,
            cx,
            move |_, w, cx| {
                ed.update(cx, |e, cx| {
                    e.set_read_only(!read, cx);
                    w.focus(&e.focus, cx);
                });
            },
        ));
        if !d.full || d.source.is_some() && d.source == self.note_site() && self.side_allowed() {
            bar = bar.child(self.note_tool(
                if d.full {
                    "icons/ui/columns-2.svg"
                } else {
                    "icons/expand.svg"
                },
                if d.full { tr("并排") } else { tr("展开") },
                t,
                cx,
                |a, _, _| {
                    if let Some(d) = &mut a.notes.doc {
                        d.full = !d.full
                    }
                },
            ));
        }
        bar = bar.child(self.note_tool("icons/ui/x.svg", tr("关闭"), t, cx, Self::close_note));
        Some(
            column()
                .absolute()
                .gap_0()
                .right(px(m.edge))
                .top(px(top))
                .bottom(px(m.edge))
                .w(px(width))
                .bg(quiet_editor::paper())
                .rounded(px(12.))
                .when(note_focused, |d| {
                    d.border_2()
                        .border_color(focus_tint.opacity(0.55 * self.motion.selection()))
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|a, _: &MouseDownEvent, w, cx| {
                        a.focus_split_note(w, cx);
                        cx.notify();
                    }),
                )
                .overflow_hidden()
                .child(bar)
                .child(
                    div()
                        .flex_1()
                        .relative()
                        .min_h_0()
                        .overflow_hidden()
                        .child(d.editor.clone()),
                )
                .when(!d.full, |el| {
                    el.child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(5.))
                            .cursor_col_resize()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|a, _: &MouseDownEvent, _, cx| {
                                    a.resizing = Some(ResizeDrag::Notes);
                                    cx.stop_propagation();
                                }),
                            ),
                    )
                })
                .into_any_element(),
        )
    }
}
