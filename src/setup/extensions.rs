use super::*;
use crate::extensions::{CATALOG, Operation, OtherAction};
use crate::i18n::tr;
impl MugiApp {
    pub(super) fn extension_settings(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let mut body = column().child(note(
            tr("以下内置扩展在所有空间共用安装、开关、翻译设置、自定义规则和脚本。更改后请刷新网页。"),
            t,
        ));
        if let Some(error) = &self.extensions.error {
            body = body.child(note(error, t));
            if let Some((p, op)) = self.extensions.retry.or_else(|| {
                CATALOG
                    .into_iter()
                    .find(|p| self.extensions.enabled(*p))
                    .map(|p| (p, Operation::Retry))
            }) {
                body = body.child(button(
                    match op {
                        Operation::Install => tr("重试下载"),
                        Operation::Remove => tr("重试卸载"),
                        _ => tr("重试同步"),
                    },
                    false,
                    t,
                    cx,
                    move |a, w, cx| a.manage_extension(p, op, w, cx),
                ));
            }
        }
        for (i, p) in CATALOG.into_iter().enumerate() {
            let installed = self.extensions.state.iter().find(|s| s.key == p.id);
            let mut actions = line(tr(p.name));
            if let Some((id, msg)) = self.extensions.busy {
                if id == p.id {
                    actions = actions.child(note(msg, t))
                }
            } else if let Some(s) = installed {
                let enabled = s.enabled;
                actions = actions.child(note(format!("v{}", s.version), t));
                if enabled {
                    actions = actions
                        .child(button(tr("弹窗"), true, t, cx, move |a, w, cx| {
                            a.open_extension(i, "", w, cx)
                        }))
                        .child(button(tr("管理"), false, t, cx, move |a, _, cx| {
                            a.extension_options(i, cx)
                        }));
                }
                actions = actions
                    .child(button(
                        if enabled { tr("停用") } else { tr("启用") },
                        false,
                        t,
                        cx,
                        move |a, w, cx| a.manage_extension(p, Operation::Enable(!enabled), w, cx),
                    ))
                    .child(button(tr("卸载"), false, t, cx, move |a, w, cx| {
                        a.manage_extension(p, Operation::Remove, w, cx)
                    }));
            } else {
                actions =
                    actions.child(button(tr("下载安装"), true, t, cx, move |a, w, cx| {
                        a.manage_extension(p, Operation::Install, w, cx)
                    }));
            }
            body = body.child(
                column()
                    .id(("extension", i))
                    .gap(px(4.))
                    .border_t_1()
                    .border_color(t.hover)
                    .pt(px(9.))
                    .child(actions.flex_wrap())
                    .child(note(tr(p.permissions), t))
                    .child(note(
                        trf!(
                            "{} 打开弹窗{}",
                            p.shortcut,
                            if i == 0 {
                                tr("  ·  Alt+A 翻译 / 恢复  ·  Alt+W 全页  ·  Alt+I 输入框")
                            } else {
                                ""
                            }
                        ),
                        t,
                    )),
            );
        }
        if self.extensions.enabled(CATALOG[2]) {
            body = body.child(note(tr("若油猴提示缺少脚本权限，可在下方单独允许 Mugi 运行可信脚本。仅支持 @grant none、@match、页面加载后执行，受网站安全策略限制。"), t));
            if let Some(state) = self
                .extensions
                .state
                .iter()
                .find(|s| s.key == CATALOG[2].id)
            {
                for (i, script) in self.extensions.scripts.iter().flatten().enumerate() {
                    let key = script.fingerprint.clone();
                    let allowed = state.approved_scripts.contains(&key);
                    body = body.child(
                        row()
                            .id(("script", i))
                            .child(
                                column()
                                    .flex_1()
                                    .gap(px(2.))
                                    .child(script.name.clone())
                                    .child(note(script.patterns.join("、"), t)),
                            )
                            .child(button(
                                if allowed {
                                    tr("撤销授权")
                                } else {
                                    tr("允许在所有空间运行")
                                },
                                allowed,
                                t,
                                cx,
                                move |app, _, cx| {
                                    if let Err(e) = app.extensions.approve_script(&key, !allowed) {
                                        app.show_notice(e.to_string(), None, cx);
                                    }
                                    cx.notify();
                                },
                            )),
                    );
                }
            }
        }
        let other = &self.extensions.others;
        let current = other.space == self.workspace.current;
        let mut header = line(tr("其他已安装扩展"));
        if current && other.busy {
            header = header.child(note(tr("正在处理…"), t));
        } else {
            header = header.child(button(tr("刷新"), false, t, cx, |a, w, cx| {
                a.other_extensions(crate::extensions::OtherAction::Refresh, w, cx)
            }));
        }
        body = body
            .child(header.border_t_1().border_color(t.hover).pt(px(12.)))
            .child(note(
                tr("仅管理当前空间的 WebView2 扩展。更改后请刷新已打开的网页。"),
                t,
            ));
        if !current {
            return body.child(note(tr("空间已切换，请刷新列表。"), t));
        }
        if other.busy {
            return body;
        }
        if let Some(error) = &other.error {
            return body.child(note(error, t));
        }
        if other.rows.is_empty() {
            return body.child(note(tr("当前空间没有其他扩展。"), t));
        }
        for (i, ext) in other.rows.iter().enumerate() {
            let key = ext.id.clone();
            let enabled = ext.enabled;
            let mut actions = row().id(("other-extension", i)).gap(px(6.)).child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.))
                    .child(div().truncate().child(ext.name.clone()))
                    .child(note(
                        format!(
                            "{} · {}",
                            if enabled {
                                tr("已启用")
                            } else {
                                tr("已禁用")
                            },
                            ext.id
                        ),
                        t,
                    )),
            );
            if other.confirm.as_ref() == Some(&key) {
                actions = actions
                    .child(button(tr("取消"), false, t, cx, |a, _, _| {
                        a.extensions.others.confirm = None
                    }))
                    .child(button(tr("确认卸载"), true, t, cx, move |a, w, cx| {
                        a.other_extensions(OtherAction::Remove(key.clone()), w, cx)
                    }));
            } else {
                let toggle = key.clone();
                actions = actions
                    .child(button(
                        if enabled { tr("禁用") } else { tr("启用") },
                        false,
                        t,
                        cx,
                        move |a, w, cx| {
                            a.other_extensions(OtherAction::Enable(toggle.clone(), !enabled), w, cx)
                        },
                    ))
                    .child(button(tr("卸载"), false, t, cx, move |a, _, _| {
                        a.extensions.others.confirm = Some(key.clone())
                    }));
            }
            body = body.child(actions);
        }
        body
    }
}
