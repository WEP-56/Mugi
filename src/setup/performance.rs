use super::*;
use crate::i18n::tr;

impl MugiApp {
    pub(super) fn performance_view(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let settings = &self.workspace.preferences.performance;
        let asleep = self
            .workspace
            .tabs
            .values()
            .filter(|t| t.suspended_at.is_some())
            .count();
        let host = self
            .workspace
            .active_tab()
            .and_then(|tab| crate::sites::web_host(tab.url()));
        let mut view = column()
            .child(
                line(tr("自动休眠后台标签"))
                    .id("auto-sleep")
                    .h(px(36.))
                    .cursor_pointer()
                    .child(crate::components::menu_switch(settings.enabled, t))
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.workspace.preferences.performance.enabled ^= true;
                        a.workspace.apply_sleep_preferences();
                        cx.notify();
                    })),
            )
            .child(note(
                tr("普通标签休眠后移入「归档 → 休眠」，点击唤醒。关闭此项可全部移回侧栏。"),
                t,
            ));
        if settings.enabled {
            let mut delays = row().flex_wrap();
            for (minutes, label) in [
                (1, tr("1 分钟")),
                (5, tr("5 分钟")),
                (15, tr("15 分钟")),
                (30, tr("30 分钟")),
                (60, tr("1 小时")),
                (120, tr("2 小时")),
            ] {
                delays = delays.child(button(
                    label,
                    settings.minutes == minutes,
                    t,
                    cx,
                    move |a, _, _| {
                        a.workspace.preferences.performance.minutes = minutes;
                    },
                ));
            }
            view = view
                .child(div().mt(px(5.)).font_weight(FontWeight::MEDIUM).child(tr("闲置多久后休眠")))
                .child(delays)
                .child(line(tr("内存紧张时提前休眠")).id("pressure").h(px(35.)).cursor_pointer()
                    .child(crate::components::menu_switch(settings.pressure,t))
                    .on_click(cx.listener(|a,_,_,cx| {
                        a.workspace.preferences.performance.pressure ^= true;
                        cx.notify();
                    })))
                .child(note(tr("内存使用率达到 85% 时，最多等待 5 分钟。固定标签、分屏、播放中和检测到编辑的页面会保持活动。"),t))
                .child(row().mt(px(4.)).rounded(px(10.)).p(px(12.)).bg(t.frame)
                    .child(div().flex_1().child(trf!("本空间已休眠 {asleep} 个标签", asleep=asleep)))
                    .child(button(tr("立即休眠后台标签"),false,t,cx,|a,_,_|a.suspend_background(true))));
        }
        view = view.child(
            div()
                .mt(px(7.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr("本空间始终保持活动的网站")),
        );
        if let Some(host) = host.filter(|h| !self.workspace.keep_awake.contains(h)) {
            view = view.child(
                row()
                    .child(div().flex_1().min_w_0().truncate().child(host.clone()))
                    .child(button(
                        tr("添加当前网站"),
                        false,
                        t,
                        cx,
                        move |a, _, _| {
                            a.workspace.keep_awake.insert(host.clone());
                            a.workspace.apply_sleep_preferences();
                        },
                    )),
            );
        } else if self.workspace.keep_awake.is_empty() {
            view = view.child(note(tr("在网页上打开设置，即可把当前网站加入例外。"), t));
        }
        for host in &self.workspace.keep_awake {
            let host = host.clone();
            view = view.child(
                row()
                    .id(gpui::SharedString::from(format!("awake-{host}")))
                    .child(div().flex_1().min_w_0().truncate().child(host.clone()))
                    .child(button(tr("移除"), false, t, cx, move |a, _, _| {
                        a.workspace.keep_awake.remove(&host);
                    })),
            );
        }
        view
    }
}
