use super::*;
use crate::{
    components::{kbd_badge, menu_switch},
    system_browser::notebook,
};

fn toggle(
    label: &'static str,
    on: bool,
    hint: Option<&'static str>,
    t: &Theme,
    cx: &mut Context<MugiApp>,
    action: impl Fn(&mut MugiApp, &mut Context<MugiApp>) + 'static,
) -> AnyElement {
    line(label)
        .id(label)
        .min_h(px(32.))
        .cursor_pointer()
        .when_some(hint, |d, hint| d.child(kbd_badge(hint, t.muted)))
        .child(menu_switch(on, t))
        .on_click(cx.listener(move |a, _, _, cx| {
            action(a, cx);
            cx.notify()
        }))
        .into_any_element()
}
impl MugiApp {
    fn toggle_notebook(&mut self, cx: &mut Context<Self>) {
        if self.workspace.preferences.notes.enabled {
            if !self.can_close_notes(cx)
                || self
                    .normal_peers(cx)
                    .iter()
                    .any(|peer| !peer.update(cx, |a, cx| a.can_close_notes(cx)))
            {
                self.show_notice(tr("请先保存所有窗口中的笔记"), None, cx);
                return;
            }
            self.setup.notes_failed = notebook::register(false).is_err();
            if self.setup.notes_failed {
                return;
            }
            self.setup.notes_registered = false;
        }
        self.workspace.preferences.notes.enabled ^= true;
    }

    pub(super) fn notebook_view(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let p = &self.workspace.preferences.notes;
        let mut body = column()
            .gap(px(8.))
            .child(
                row()
                    .child(
                        div()
                            .rounded(px(6.))
                            .px(px(8.))
                            .py(px(3.))
                            .bg(t.hover)
                            .text_size(px(12.))
                            .child(tr("实验性功能")),
                    )
                    .child(note(tr("关闭后保留笔记文件，移除本程序的文件关联。"), t).flex_1()),
            )
            .child(toggle(
                tr("启用记事本"),
                p.enabled,
                None,
                t,
                cx,
                Self::toggle_notebook,
            ));
        if self.setup.notes_failed {
            body = body.child(note(tr("文件关联更新失败，请重试"), t));
        }
        if !p.enabled {
            return body;
        }
        let options: [(&str, bool, fn(&mut crate::notes::Settings)); 5] = [
            (tr("在网页标签上显示笔记标记"), p.badges, |s| {
                s.badges ^= true
            }),
            (tr("新建时与当前网页并排"), p.split, |s| {
                s.split ^= true
            }),
            (tr("快捷键新建 Markdown 笔记"), p.markdown, |s| {
                s.markdown ^= true
            }),
            (
                tr("延长自动保存间隔至 1.5 秒"),
                p.slow_save,
                |s| s.slow_save ^= true,
            ),
            (
                tr("拖入 Markdown 文件时打开记事本"),
                p.drop_files,
                |s| s.drop_files ^= true,
            ),
        ];
        for (label, on, change) in options {
            let hint = (label == tr("快捷键新建 Markdown 笔记")).then_some("Ctrl+Shift+M");
            body = body.child(toggle(label, on, hint, t, cx, move |a, _| {
                change(&mut a.workspace.preferences.notes)
            }));
        }
        body = body
            .child(
                div()
                    .mt(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("默认打开方式")),
            )
            .child(note(
                tr("Markdown 原地保存，富文本 XML 仅在笔记库内打开。"),
                t,
            ))
            .child(note(
                tr("点击“新建笔记”创建富文本，也可按 Ctrl+Shift+M 新建默认格式。"),
                t,
            ));
        for ext in quiet_editor::MARKDOWN_EXTS.into_iter().chain(["xml"]) {
            let read = p.read_only.contains(ext);
            let mut controls = row().id(ext).gap(px(4.));
            for (label, value) in [(tr("编辑"), false), (tr("阅读"), true)] {
                controls = controls.child(button(label, read == value, t, cx, move |a, _, _| {
                    let set = &mut a.workspace.preferences.notes.read_only;
                    if value {
                        set.insert(ext.into());
                    } else {
                        set.remove(ext);
                    }
                }));
            }
            body = body.child(
                row()
                    .child(div().flex_1().child(format!(".{ext}")))
                    .child(controls),
            );
        }
        let registered = self.setup.notes_registered;
        body = body
            .child(
                div()
                    .mt(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Windows"),
            )
            .child(toggle(
                tr("注册“用 Mugi 打开”"),
                registered,
                None,
                t,
                cx,
                move |a, _| {
                    a.setup.notes_failed = notebook::register(!registered).is_err();
                    if !a.setup.notes_failed {
                        a.setup.notes_registered = !registered;
                    }
                },
            ))
            .child(note(
                tr("为 Markdown 添加右键菜单和打开方式。默认应用由你在 Windows 中选择。"),
                t,
            ));
        if registered {
            body = body.child(row().child(button(
                tr("更改默认应用"),
                false,
                t,
                cx,
                |_, _, cx| cx.open_url("ms-settings:defaultapps?registeredAppUser=Mugi.Markdown"),
            )));
        }
        if !self.notes_enabled() {
            return body;
        }
        body.child(
            div()
                .mt(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr("回收站")),
        )
        .child(note(
            tr("在 Windows 回收站中还原或彻底删除笔记。还原后请刷新笔记库，外部文件需重新打开。"),
            t,
        ))
        .child(
            row()
                .child(button(tr("打开回收站"), false, t, cx, |a, _, cx| {
                    if std::process::Command::new("explorer.exe")
                        .arg("shell:RecycleBinFolder")
                        .spawn()
                        .is_err()
                    {
                        a.show_notice(tr("无法打开回收站"), None, cx);
                    }
                }))
                .child(button(tr("刷新笔记库"), false, t, cx, |a, _, cx| {
                    let message = match cx.global_mut::<crate::notes::Library>().discover() {
                        Ok(()) => tr("笔记库已刷新"),
                        Err(_) => tr("无法刷新笔记库"),
                    };
                    a.show_notice(message, None, cx);
                    cx.refresh_windows();
                })),
        )
    }
}
