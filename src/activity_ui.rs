use crate::i18n::tr;
use crate::{
    MugiApp, Panel,
    activity::{Download, Status},
    components::{tool_button, ui_icon},
    sites::domain,
    theme::{LayoutMetrics, Theme},
    workspace::relative_time,
};
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, Hsla, MouseButton, SharedString, div, prelude::*,
    px, relative, rgb,
};

pub(crate) fn bytes(n: i64) -> String {
    let mut n = n.max(0) as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if n < 1024. || unit == "GB" {
            return if unit == "B" {
                format!("{n:.0} B")
            } else {
                format!("{n:.1} {unit}")
            };
        }
        n /= 1024.;
    }
    unreachable!()
}
fn clock(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}
fn accent(t: &Theme) -> Hsla {
    if t.is_dark() {
        rgb(0x8dc5ff).into()
    } else {
        rgb(0x2369bb).into()
    }
}
fn bar(progress: f32, color: Hsla, t: &Theme) -> impl IntoElement {
    div()
        .w_full()
        .h(px(4.))
        .flex_none()
        .rounded_full()
        .bg(t.ink.opacity(0.1))
        .child(
            div()
                .h_full()
                .rounded_full()
                .w(relative(progress.clamp(0., 1.)))
                .bg(color),
        )
}
fn badge(icon: &'static str, color: Hsla) -> impl IntoElement {
    div()
        .flex_none()
        .size(px(38.))
        .rounded(px(11.))
        .bg(color.opacity(0.13))
        .flex()
        .items_center()
        .justify_center()
        .child(ui_icon(icon, 20., color))
}
impl MugiApp {
    fn media_tabs(&self) -> Vec<String> {
        self.workspace
            .current_tab_ids()
            .into_iter()
            .filter(|id| {
                self.live.get(id).is_some_and(|p| {
                    !p.failed
                        && p.space == self.workspace.current
                        && (p.media.is_some() || p.playing)
                })
            })
            .collect()
    }
    pub fn activity_button(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let active = self.workspace.downloads.iter().any(Download::active);
        let color = if active { accent(t) } else { t.muted };
        tool_button(
            "downloads",
            32.,
            7.,
            color,
            t.ink,
            t.hover,
            matches!(self.panel, Some(Panel::Activity(false))),
            false,
        )
        .child(ui_icon("icons/ui/download.svg", 18., color))
        .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.open_activity(false, w, cx)))
        .into_any_element()
    }
    pub fn activity_strip(
        &self,
        compact: bool,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let prefs = &self.workspace.preferences;
        let d = if prefs.hide_download_strip {
            None
        } else {
            self.workspace.downloads.iter().find(|d| d.active())
        };
        let media = if prefs.hide_media_strip {
            Vec::new()
        } else {
            self.media_tabs()
        };
        if d.is_none() && media.is_empty() {
            return None;
        }
        let mut strip = div()
            .flex_none()
            .mx(px(10.))
            .mt(px(5.))
            .flex()
            .flex_col()
            .gap(px(4.));
        let hover = t.hover;
        if let Some(d) = d {
            let label = if d.status == Status::Paused {
                tr("已暂停").into()
            } else if d.total > 0 {
                format!("{:.0}%", d.fraction() * 100.)
            } else {
                bytes(d.bytes)
            };
            let color = accent(t);
            strip = strip.child(
                div()
                    .id("transfer-strip")
                    .rounded(px(9.))
                    .bg(t.favorite_bg)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .p(px(9.))
                    .flex()
                    .flex_col()
                    .gap(px(7.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .text_size(px(12.))
                            .child(ui_icon("icons/ui/download.svg", 16., color))
                            .when(!compact, |s| {
                                s.child(div().min_w_0().flex_1().truncate().child(d.name()))
                                    .child(div().text_color(color).child(label))
                            }),
                    )
                    .when(!compact, |s| s.child(bar(d.fraction(), color, t)))
                    .on_click(cx.listener(|this, _, w, cx| this.open_activity(false, w, cx))),
            );
        }
        if let Some(id) = media.first() {
            let page = &self.live[id];
            let m = page.media.as_ref();
            let title = m
                .filter(|m| !m.title.is_empty())
                .map(|m| m.title.clone())
                .unwrap_or_else(|| self.workspace.tabs[id].title());
            let control_id = id.clone();
            strip = strip.child(
                div()
                    .id("media-strip")
                    .px(px(9.))
                    .h(px(40.))
                    .rounded(px(9.))
                    .bg(t.favorite_bg)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .text_size(px(12.))
                    .child(ui_icon("icons/ui/audio.svg", 16., accent(t)))
                    .when(!compact, |s| {
                        s.child(div().min_w_0().flex_1().truncate().child(title))
                            .when_some(m, |s, m| {
                                s.child(
                                    tool_button(
                                        "quick-play",
                                        26.,
                                        7.,
                                        t.ink,
                                        t.ink,
                                        t.hover,
                                        false,
                                        false,
                                    )
                                    .child(ui_icon(
                                        if m.paused {
                                            "icons/ui/play.svg"
                                        } else {
                                            "icons/ui/pause.svg"
                                        },
                                        15.,
                                        t.ink,
                                    ))
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.control_media(&control_id, "toggle", cx);
                                        },
                                    )),
                                )
                            })
                    })
                    .on_click(cx.listener(|this, _, w, cx| this.open_activity(true, w, cx))),
            );
        }
        Some(strip.into_any_element())
    }
    fn control_media(&mut self, id: &str, action: &str, cx: &mut Context<Self>) {
        if !self.workspace.tabs.contains_key(id) {
            return;
        }
        match action {
            "mute" => self.toggle_mute(id, cx),
            "visit" => self.select_tab(id, false, cx),
            _ => {
                if let Some(p) = self.live.get(id) {
                    if p.host.media_command(action).is_err() {
                        self.show_notice(tr("播放器暂时不可用"), None, cx);
                    }
                }
            }
        }
    }
    fn download_row(&self, d: &Download, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let live = self.activity.transfers.get(&d.id);
        let mut detail = bytes(d.bytes);
        if d.total > 0 && d.status != Status::Done {
            detail.push_str(&format!(" / {}", bytes(d.total)));
        }
        let (icon, color, state) = match d.status {
            Status::Done => (
                "icons/ui/check.svg",
                if t.is_dark() {
                    rgb(0x7ad9b2).into()
                } else {
                    rgb(0x147659).into()
                },
                relative_time(d.started),
            ),
            Status::Running => (
                "icons/ui/download.svg",
                accent(t),
                live.filter(|l| l.speed > 0)
                    .map(|l| {
                        let speed = format!("{}/s", bytes(l.speed));
                        if d.total <= d.bytes {
                            return speed;
                        }
                        let remaining = (d.total - d.bytes) as u64;
                        trf!(
                            "{speed} · 剩余 {}",
                            clock(remaining.div_ceil(l.speed as u64)),
                            speed = speed
                        )
                    })
                    .unwrap_or_else(|| tr("下载中").into()),
            ),
            Status::Paused => ("icons/ui/pause.svg", t.muted, tr("已暂停").into()),
            Status::Interrupted => ("icons/ui/rotate-ccw.svg", t.danger, tr("已中断").into()),
            Status::Cancelled => ("icons/ui/file.svg", t.muted, tr("已取消").into()),
        };
        let action = |command: &'static str, label: &'static str| {
            let id = d.id.clone();
            let hover = t.hover;
            div()
                .id(SharedString::from(format!("{command}-{id}")))
                .flex_none()
                .px(px(7.))
                .py(px(5.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .text_size(px(12.))
                .text_color(if command == "cancel" || command == "remove" {
                    t.muted
                } else {
                    t.ink
                })
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| this.download_action(&id, command, cx)))
        };
        let mut controls = div().flex().items_center().flex_none();
        controls = match d.status {
            Status::Running => controls
                .child(action("pause", tr("暂停")))
                .child(action("cancel", tr("取消"))),
            Status::Paused => controls
                .child(action("resume", tr("继续")))
                .child(action("cancel", tr("取消"))),
            Status::Done => controls
                .child(action("show", tr("定位")))
                .child(action("remove", tr("移除"))),
            _ => controls
                .child(if live.is_some_and(|l| l.resumable) {
                    action("resume", tr("继续"))
                } else {
                    action("retry", tr("重试"))
                })
                .child(action("remove", tr("移除"))),
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .p(px(12.))
            .gap(px(10.))
            .rounded(px(12.))
            .bg(t.frame.opacity(0.55))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(if d.active() && d.total > 0 {
                        div()
                            .flex_none()
                            .size(px(40.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(11.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color)
                            .bg(color.opacity(0.12))
                            .child(format!("{:.0}%", d.fraction() * 100.))
                            .into_any_element()
                    } else {
                        badge(icon, color).into_any_element()
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(d.name()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .text_color(t.muted)
                                    .child(format!("{detail}  ·  {state}")),
                            ),
                    )
                    .child(controls),
            )
            .when(d.active() && d.total > 0, |row| {
                row.child(bar(d.fraction(), color, t))
            })
            .into_any_element()
    }
    fn level_bar(
        &self,
        id: &str,
        seek: bool,
        value: f32,
        t: &Theme,
        cx: &Context<Self>,
    ) -> AnyElement {
        let id = id.to_owned();
        let bounds = std::rc::Rc::new(std::cell::Cell::new((0f32, 0f32)));
        let measured = bounds.clone();
        let generation = self.live[&id].generation;
        div()
            .id(SharedString::from(format!("media-level-{id}-{seek}")))
            .relative()
            .w_full()
            .h(px(18.))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(
                gpui::canvas(
                    move |b, _, _| measured.set((b.origin.x.into(), b.size.width.into())),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(bar(value, accent(t), t))
            .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                let (left, width) = bounds.get();
                if width > 0. {
                    if let Some(p) = this
                        .live
                        .get(&id)
                        .filter(|p| p.generation == generation && p.space == this.workspace.current)
                    {
                        if p.host
                            .media_level(seek, (f32::from(ev.position().x) - left) / width)
                            .is_err()
                        {
                            this.show_notice(tr("播放器暂时不可用"), None, cx);
                        }
                    }
                }
            }))
            .into_any_element()
    }
    fn media_row(&self, id: &str, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let tab = &self.workspace.tabs[id];
        let page = &self.live[id];
        let m = page.media.as_ref();
        let title = m
            .filter(|m| !m.title.is_empty())
            .map(|m| m.title.clone())
            .unwrap_or_else(|| tab.title());
        let artist = m
            .filter(|m| !m.artist.is_empty())
            .map(|m| m.artist.clone())
            .unwrap_or_else(|| domain(tab.url()));
        let button = |action: &'static str, path: &'static str, primary: bool| {
            let id = id.to_owned();
            let color = if primary { t.surface } else { t.ink };
            tool_button(
                format!("media-{id}-{action}"),
                if primary { 38. } else { 32. },
                20.,
                color,
                color,
                if primary {
                    t.ink.opacity(0.88)
                } else {
                    t.hover
                },
                false,
                false,
            )
            .when(primary, |b| {
                let ink = t.ink;
                b.bg(ink)
            })
            .child(ui_icon(
                path,
                if primary {
                    19.
                } else if matches!(action, "back" | "ahead") {
                    21.
                } else {
                    16.
                },
                color,
            ))
            .on_click(cx.listener(move |this, _, _, cx| this.control_media(&id, action, cx)))
        };
        let rate_id = id.to_owned();
        let hover = t.hover;
        let paused = m.is_some_and(|v| v.paused);
        div()
            .flex_none()
            .p(px(16.))
            .rounded(px(14.))
            .bg(gpui::linear_gradient(
                125.,
                gpui::linear_color_stop(
                    if t.is_dark() {
                        rgb(0x273849)
                    } else {
                        rgb(0xe1efff)
                    },
                    0.,
                ),
                gpui::linear_color_stop(
                    if t.is_dark() {
                        rgb(0x312e41)
                    } else {
                        rgb(0xefeafb)
                    },
                    1.,
                ),
            ))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(11.))
                    .child(badge(
                        if m.is_some_and(|m| m.video) {
                            "icons/ui/video.svg"
                        } else {
                            "icons/ui/audio.svg"
                        },
                        accent(t),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(t.muted)
                                    .truncate()
                                    .child(artist),
                            ),
                    )
                    .child(button("visit", "icons/ui/arrow-up-right.svg", false)),
            )
            .when_some(m.filter(|m| m.duration > 0), |d, m| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .text_size(px(11.))
                        .text_color(t.muted)
                        .child(clock(m.position))
                        .child(div().flex_1().child(self.level_bar(
                            id,
                            true,
                            m.position as f32 / m.duration as f32,
                            t,
                            cx,
                        )))
                        .child(clock(m.duration)),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(button(
                        "mute",
                        if tab.muted {
                            "icons/ui/mute.svg"
                        } else {
                            "icons/ui/volume.svg"
                        },
                        false,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .when_some(m, |d, m| {
                                d.when(m.duration > 0, |d| {
                                    d.child(button("back", "icons/ui/back-10.svg", false))
                                })
                                .child(button(
                                    "toggle",
                                    if paused {
                                        "icons/ui/play.svg"
                                    } else {
                                        "icons/ui/pause.svg"
                                    },
                                    true,
                                ))
                                .when(m.duration > 0, |d| {
                                    d.child(button("ahead", "icons/ui/ahead-10.svg", false))
                                })
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(t.muted)
                            .child(if paused {
                                tr("已暂停")
                            } else {
                                tr("播放中")
                            }),
                    ),
            )
            .when_some(m, |d, m| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .text_size(px(11.5))
                        .text_color(t.muted)
                        .child(tr("音量"))
                        .child(
                            div()
                                .flex_1()
                                .child(self.level_bar(id, false, m.volume, t, cx)),
                        )
                        .child(div().w(px(37.)).child(format!("{:.0}%", 100. * m.volume)))
                        .when(m.duration > 0, |row| {
                            row.child(
                                div()
                                    .id(SharedString::from(format!("rate-{id}")))
                                    .rounded(px(7.))
                                    .px(px(10.))
                                    .py(px(4.))
                                    .bg(t.ink.opacity(0.08))
                                    .hover(move |s| s.bg(hover))
                                    .text_color(t.ink)
                                    .cursor_pointer()
                                    .child(format!("{}×", m.rate))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.control_media(&rate_id, "rate", cx)
                                    })),
                            )
                        }),
                )
            })
            .into_any_element()
    }
    pub fn activity_panel(
        &self,
        media: bool,
        t: &Theme,
        m: &LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tabs = self.media_tabs();
        let files = &self.workspace.downloads;
        let count = if media { tabs.len() } else { files.len() };
        let mut list = div()
            .id(if media {
                "media-list"
            } else {
                "downloads-list"
            })
            .flex()
            .flex_col()
            .min_h_0()
            .gap(px(8.))
            .overflow_y_scroll();
        if count == 0 {
            list = list.child(
                div()
                    .h(px(164.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(11.))
                    .child(badge(
                        if media {
                            "icons/ui/audio.svg"
                        } else {
                            "icons/ui/download.svg"
                        },
                        t.muted,
                    ))
                    .child(if media {
                        tr("没有正在播放的内容")
                    } else {
                        tr("暂无下载记录")
                    }),
            );
        } else if media {
            for id in &tabs {
                list = list.child(self.media_row(id, t, cx));
            }
        } else {
            for active in [true, false] {
                for d in files.iter().filter(|d| d.active() == active) {
                    list = list.child(self.download_row(d, t, cx));
                }
            }
        }
        let switch = |is_media: bool, title: &'static str, n: usize| {
            let selected = media == is_media;
            let hover = t.hover;
            div()
                .id(if is_media {
                    "media-tab"
                } else {
                    "downloads-tab"
                })
                .rounded(px(8.))
                .h(px(32.))
                .px(px(11.))
                .cursor_pointer()
                .flex()
                .gap(px(7.))
                .items_center()
                .when(selected, |d| {
                    d.bg(t.frame).font_weight(FontWeight::SEMIBOLD)
                })
                .when(!selected, |d| {
                    d.text_color(t.muted).hover(move |s| s.bg(hover))
                })
                .child(title)
                .when(n > 0, |d| {
                    d.child(
                        div()
                            .text_size(px(11.))
                            .text_color(if selected { accent(t) } else { t.muted })
                            .child(n.to_string()),
                    )
                })
                .on_click(cx.listener(move |this, _, w, cx| this.open_activity(is_media, w, cx)))
        };
        let hover = t.hover;
        div()
            .id("activity-panel")
            .absolute()
            .right(px(12.))
            .top(px(m.bar + 4.))
            .w(px(412f32.min(m.width - 24.)))
            .max_h(px((m.height - m.bar - 22.).max(140.)))
            .child(self.overlay_marker(16., t.surface))
            .p(px(12.))
            .rounded(px(16.))
            .bg(t.surface)
            .text_color(t.ink)
            .text_size(px(13.))
            .shadow(t.float_shadow())
            .flex()
            .flex_col()
            .gap(px(12.))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex_none()
                    .flex()
                    .gap(px(4.))
                    .items_center()
                    .child(switch(false, tr("下载"), files.len()))
                    .child(switch(true, tr("媒体"), tabs.len()))
                    .child(div().flex_1())
                    .child(
                        tool_button(
                            "activity-close",
                            28.,
                            7.,
                            t.muted,
                            t.ink,
                            t.hover,
                            false,
                            false,
                        )
                        .child(ui_icon("icons/ui/x.svg", 16., t.muted))
                        .on_click(cx.listener(|this, _, _, cx| this.close_panel(cx))),
                    ),
            )
            .child(list)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .px(px(4.))
                    .gap(px(7.))
                    .text_size(px(11.5))
                    .text_color(t.muted)
                    .child(ui_icon(
                        if self.workspace.is_private() {
                            "icons/ui/private.svg"
                        } else {
                            self.workspace.current_space().icon.icon_path()
                        },
                        14.,
                        t.muted,
                    ))
                    .child(div().flex_1().min_w_0().truncate().child(
                        if self.workspace.is_private() {
                            tr("无痕浏览").to_string()
                        } else {
                            self.workspace.current_space().name.clone()
                        },
                    ))
                    .when(!media && files.iter().any(|d| !d.active()), |d| {
                        d.child(
                            div()
                                .id("clear-download-history")
                                .px(px(7.))
                                .py(px(4.))
                                .rounded(px(6.))
                                .hover(move |s| s.bg(hover))
                                .cursor_pointer()
                                .child(tr("清除已结束记录"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    for item in
                                        this.workspace.downloads.iter().filter(|d| !d.active())
                                    {
                                        this.activity.transfers.remove(&item.id);
                                    }
                                    this.workspace.downloads.retain(Download::active);
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .into_any_element()
    }
}
#[test]
fn units_and_timestamps() {
    assert_eq!(bytes(1536), "1.5 KB");
    assert_eq!(clock(3723), "1:02:03");
}
