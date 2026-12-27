use super::*;
use crate::i18n::tr;
use crate::updates::{self, State};

impl MugiApp {
    pub(super) fn about_view(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let (message, checking, available) = match cx.global::<State>() {
            State::Idle => (tr("尚未检查更新").to_string(), false, false),
            State::Checking => (tr("正在检查更新…").into(), true, false),
            State::Current => (tr("已是最新版本").into(), false, false),
            State::Available(v) => (trf!("发现新版本 v{v}", v = v), false, true),
            State::Failed => (tr("检查失败，请稍后重试").into(), false, false),
        };
        let auto = !self.workspace.preferences.disable_update_check;
        let brand = column()
            .gap(px(8.))
            .flex_none()
            .child(
                row()
                    .gap(px(12.))
                    .child(
                        div()
                            .size(px(50.))
                            .rounded(px(11.))
                            .overflow_hidden()
                            .child(img("icon.png").size_full()),
                    )
                    .child(
                        svg()
                            .path("icons/mugi-wordmark.svg")
                            .w(px(106.))
                            .h(px(42.))
                            .text_color(t.ink),
                    ),
            )
            .child(note(format!("v{}  ·  Windows x64", updates::current()), t));
        let hero = row()
            .w_full()
            .h(px(164.))
            .rounded(px(15.))
            .bg(t.frame)
            .pl(px(22.))
            .child(brand)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.gumi_scene(crate::gumi_view::Home::Box)),
            );
        let status = row()
            .flex_wrap()
            .justify_between()
            .child(
                row()
                    .gap(px(9.))
                    .child(ui_icon(
                        if available {
                            "icons/ui/arrow-up-right.svg"
                        } else if matches!(cx.global::<State>(), State::Current) {
                            "icons/ui/check.svg"
                        } else {
                            "icons/ui/rotate-cw.svg"
                        },
                        17.,
                        t.ink,
                    ))
                    .child(div().font_weight(FontWeight::MEDIUM).child(message)),
            )
            .when(!checking, |d| {
                d.child(button(tr("检查更新"), true, t, cx, |_, _, cx| {
                    updates::check(cx)
                }))
            })
            .when(checking, |d| d.h(px(35.)));
        let switch = line(tr("启动时自动检查更新"))
            .id("startup-update-check")
            .h(px(38.))
            .cursor_pointer()
            .child(crate::components::menu_switch(auto, t))
            .on_click(cx.listener(|a, _, _, cx| {
                a.workspace.preferences.disable_update_check ^= true;
                cx.notify();
            }));
        column()
            .gap(px(18.))
            .child(hero)
            .child(column().gap(px(8.)).child(status).child(switch).child(note(
                tr("每次启动只检查一次 GitHub 正式版，不会自动下载或安装。"),
                t,
            )))
            .child(
                row()
                    .flex_wrap()
                    .border_t_1()
                    .border_color(t.hover)
                    .pt(px(16.))
                    .children(
                        [
                            (tr("GitHub 仓库"), updates::REPO, false),
                            (
                                tr("笔记致谢 · Quiet"),
                                "https://github.com/s1dashu/quiet-md",
                                false,
                            ),
                            (
                                if available {
                                    tr("查看新版本")
                                } else {
                                    tr("发布说明")
                                },
                                updates::RELEASES,
                                available,
                            ),
                        ]
                        .into_iter()
                        .map(|(label, url, primary)| {
                            let color = if primary { t.frame } else { t.ink };
                            let hover = t.hover;
                            row()
                                .id(label)
                                .h(px(35.))
                                .px(px(13.))
                                .rounded(px(9.))
                                .cursor_pointer()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(color)
                                .bg(if primary { t.ink } else { hover })
                                .hover(|d| d.opacity(0.8))
                                .child(label)
                                .child(ui_icon("icons/ui/arrow-up-right.svg", 15., color))
                                .on_click(cx.listener(move |a, _, _, cx| {
                                    a.go(url, CommandMode::New, None, None, cx)
                                }))
                        }),
                    ),
            )
    }
}
