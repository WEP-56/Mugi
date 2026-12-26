use super::*;
use crate::extensions::{CATALOG, Operation};
impl MugiApp {
    pub(super) fn extension_settings(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let mut body = column().child(note(
            "所有空间共用安装、开关、翻译设置、自定义规则和脚本。更改后请刷新网页。",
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
                        Operation::Install => "重试下载",
                        Operation::Remove => "重试卸载",
                        _ => "重试同步",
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
            let mut actions = line(p.name);
            if let Some((id, msg)) = self.extensions.busy {
                if id == p.id {
                    actions = actions.child(note(msg, t))
                }
            } else if let Some(s) = installed {
                let enabled = s.enabled;
                actions = actions.child(note(format!("v{}", s.version), t));
                if enabled {
                    actions = actions
                        .child(button("弹窗", true, t, cx, move |a, w, cx| {
                            a.open_extension(i, "", w, cx)
                        }))
                        .child(button("管理", false, t, cx, move |a, _, cx| {
                            a.extension_options(i, cx)
                        }));
                }
                actions = actions
                    .child(button(
                        if enabled { "停用" } else { "启用" },
                        false,
                        t,
                        cx,
                        move |a, w, cx| a.manage_extension(p, Operation::Enable(!enabled), w, cx),
                    ))
                    .child(button("卸载", false, t, cx, move |a, w, cx| {
                        a.manage_extension(p, Operation::Remove, w, cx)
                    }));
            } else {
                actions = actions.child(button("下载安装", true, t, cx, move |a, w, cx| {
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
                    .child(note(p.permissions, t))
                    .child(note(
                        format!(
                            "{} 打开弹窗{}",
                            p.shortcut,
                            if i == 0 {
                                "  ·  Alt+A 翻译 / 恢复  ·  Alt+W 全页  ·  Alt+I 输入框"
                            } else {
                                ""
                            }
                        ),
                        t,
                    )),
            );
        }
        if self.extensions.enabled(CATALOG[2]) {
            body = body.child(note("若油猴提示缺少脚本权限，可在下方单独允许 Mugi 运行可信脚本。仅支持 @grant none、@match、页面加载后执行，受网站安全策略限制。", t));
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
                                    "撤销授权"
                                } else {
                                    "允许在所有空间运行"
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
        body
    }
}
