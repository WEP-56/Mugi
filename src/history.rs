use crate::i18n::tr;
use crate::{
    CommandMode, MugiApp, Panel,
    components::ui_icon,
    setup::{button, column, note, row},
    theme::{LayoutMetrics, Theme},
    workspace::{Visit, now_ms},
};
use gpui::{
    AnyElement, Context, FontWeight, MouseButton, ScrollHandle, Window, div, prelude::*, px,
};
use windows::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTimeEx},
};

pub const LIMIT: usize = 5_000;
const PAGE: usize = 60;

#[derive(Default)]
pub struct HistoryPanel {
    days: u64,
    page: usize,
    scroll: ScrollHandle,
}
impl HistoryPanel {
    pub fn reset_results(&mut self) {
        self.page = 0;
        self.scroll = ScrollHandle::new();
    }
}

fn local_time(ms: u64) -> Option<(String, String)> {
    if ms == 0 {
        return None;
    }
    let ticks = ms.checked_add(11_644_473_600_000)?.checked_mul(10_000)?;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        FileTimeToSystemTime(&file, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTimeEx(None, &utc, &mut local).ok()?;
    }
    Some((
        trf!("{} 年 {} 月 {} 日", local.wYear, local.wMonth, local.wDay),
        format!("{:02}:{:02}", local.wHour, local.wMinute),
    ))
}

fn matches_visit(v: &Visit, since: u64, query: &str) -> bool {
    v.time_ms >= since
        && (query.is_empty()
            || v.title.to_lowercase().contains(query)
            || v.url.to_lowercase().contains(query))
}

impl MugiApp {
    pub fn open_history(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.workspace.is_private() {
            return;
        }
        self.close_panel(cx);
        if let Some(host) = self.active_host() {
            let _ = host.focus_parent();
        }
        self.history = HistoryPanel::default();
        self.panel = Some(Panel::History);
        self.archive_search_input.update(cx, |field, cx| {
            field.clear(w, cx);
            field.set_placeholder("搜索标题或网址", cx);
            field.focus(w, cx);
        });
        cx.notify();
    }

    pub fn history_panel(
        &self,
        t: &Theme,
        m: &LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let query = self
            .archive_search_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let since = if self.history.days == 0 {
            0
        } else {
            now_ms().saturating_sub(self.history.days * 86_400_000)
        };
        let matches: Vec<_> = self
            .workspace
            .visits
            .iter()
            .enumerate()
            .filter(|(_, v)| matches_visit(v, since, &query))
            .collect();
        let pages = matches.len().div_ceil(PAGE).max(1);
        let page = self.history.page.min(pages - 1);
        let mut last_day = String::new();
        let muted = t.muted;
        let hover = t.hover;
        let mut list = column()
            .id("history-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.history.scroll)
            .gap(px(1.));
        if matches.is_empty() {
            list = list.child(
                note(
                    if self.workspace.visits.is_empty() {
                        tr("当前空间还没有浏览记录")
                    } else {
                        tr("没有匹配的浏览记录")
                    },
                    t,
                )
                .py(px(26.))
                .text_center(),
            );
        }
        for &(i, v) in matches.iter().skip(page * PAGE).take(PAGE) {
            let (date, clock) =
                local_time(v.time_ms).unwrap_or_else(|| (tr("未记录日期").into(), "".into()));
            if date != last_day {
                list = list.child(
                    note(date.clone(), t)
                        .mt(px(12.))
                        .mb(px(5.))
                        .px(px(8.))
                        .font_weight(FontWeight::SEMIBOLD),
                );
                last_day = date;
            }
            let url = v.url.clone();
            let selected = v.clone();
            let title = if v.title.is_empty() {
                crate::sites::domain(&url)
            } else {
                v.title.clone()
            };
            list = list.child(
                row()
                    .id(("visit", i))
                    .flex_none()
                    .w_full()
                    .rounded(px(9.))
                    .hover(move |s| s.bg(hover))
                    .px(px(8.))
                    .h(px(52.))
                    .child(
                        row()
                            .id("open")
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .child(note(clock, t).w(px(44.)).flex_none())
                            .child(
                                column()
                                    .gap(px(1.))
                                    .flex_1()
                                    .min_w_0()
                                    .child(div().truncate().child(title))
                                    .child(note(url.clone(), t).text_size(px(12.)).truncate()),
                            )
                            .on_click(cx.listener(move |a, _, _, cx| {
                                a.go(&url, CommandMode::New, None, None, cx)
                            })),
                    )
                    .child(
                        row()
                            .id("delete")
                            .size(px(28.))
                            .rounded(px(7.))
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .child(ui_icon("icons/ui/x.svg", 15., muted))
                            .on_click(cx.listener(move |a, _, _, cx| {
                                // Another normal window may have prepended a visit since paint.
                                if let Some(index) = a
                                    .workspace
                                    .visits
                                    .iter()
                                    .position(|entry| entry == &selected)
                                {
                                    a.workspace.visits.remove(index);
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        let compact = m.width < 510.;
        let filters = row().flex_wrap().gap(px(5.)).children(
            [
                (tr("全部"), 0),
                (tr("24 小时"), 1),
                (tr("7 天"), 7),
                (tr("30 天"), 30),
            ]
            .into_iter()
            .map(|(label, days)| {
                button(label, self.history.days == days, t, cx, move |a, _, _| {
                    a.history.days = days;
                    a.history.reset_results();
                })
            }),
        );
        column()
            .id("history-panel")
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .w(px((m.width - 24.).clamp(282., 624.)))
            .h(px((m.height - 30.).clamp(250., 608.)))
            .rounded(px(16.))
            .bg(t.surface)
            .text_color(t.ink)
            .text_size(px(14.))
            .shadow(t.float_shadow())
            .p(px(if compact { 12. } else { 20. }))
            .child(self.overlay_marker(16., t.surface))
            .child(
                row()
                    .child(
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("浏览历史")),
                    )
                    .child(
                        note(self.workspace.current_space().name.clone(), t)
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .child(button(tr("关闭"), false, t, cx, |a, _, cx| {
                        a.close_panel(cx)
                    })),
            )
            .child(
                row()
                    .flex_none()
                    .bg(t.frame)
                    .rounded(px(8.))
                    .px(px(10.))
                    .h(px(36.))
                    .child(ui_icon("icons/ui/search.svg", 16., muted))
                    .child(self.archive_search_input.clone()),
            )
            .child(filters)
            .child(list)
            .child(
                row()
                    .flex_wrap()
                    .child(note(trf!("{} 条", matches.len()), t).flex_1())
                    .when(page > 0, |r| {
                        r.child(button(tr("上一页"), false, t, cx, move |a, _, _| {
                            a.history.page = page - 1;
                            a.history.scroll = ScrollHandle::new();
                        }))
                    })
                    .when(page + 1 < pages, |r| {
                        r.child(button(tr("下一页"), false, t, cx, move |a, _, _| {
                            a.history.page = page + 1;
                            a.history.scroll = ScrollHandle::new();
                        }))
                    })
                    .child(button(
                        tr("清除浏览数据"),
                        false,
                        t,
                        cx,
                        Self::open_clear_data,
                    )),
            )
            .into_any_element()
    }
}

#[test]
fn history_keeps_returns_and_legacy_visits_without_inventing_dates() {
    let mut w = crate::workspace::Workspace::initial();
    for name in ["one", "one", "two", "one"] {
        w.record_visit(format!("https://example.org/{name}"), name.into());
    }
    assert_eq!(w.visits.len(), 3);
    assert!(matches_visit(&w.visits[0], 1, "one"));
    assert!(local_time(w.visits[0].time_ms).is_some());
    let old: Visit =
        serde_json::from_str(r#"{"url":"https://example.org/","title":"Old"}"#).unwrap();
    assert!(!matches_visit(&old, 1, ""));
    assert!(matches_visit(&old, 0, "old"));
    assert!(local_time(old.time_ms).is_none());
    w.visits.resize(LIMIT, old);
    w.record_visit("https://example.org/next".into(), "Next".into());
    assert_eq!(w.visits.len(), LIMIT);
}
