use crate::i18n::tr;
use crate::{
    MugiApp, Panel,
    setup::{button, column, note, row},
    theme::{LayoutMetrics, Theme},
    webview::site::{self, Connection, Data},
};
use gpui::{AnyElement, Context, FontWeight, FutureExt, MouseButton, Window, div, prelude::*, px};
use std::time::{Duration, Instant};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PERMISSION_KIND, COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
    COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DEFAULT, ICoreWebView2,
};

#[derive(Debug, Clone)]
pub struct SiteInfo {
    pub tab: String,
    generation: u64,
    space: String,
    origin: String,
    opened: Instant,
    connection: Option<Connection>,
    data: Data,
    busy: bool,
    confirm: bool,
    message: &'static str,
}
#[derive(Clone, Copy)]
enum Action {
    Read,
    Clear,
    Reset(COREWEBVIEW2_PERMISSION_KIND),
    AllowNotifications,
}

impl MugiApp {
    pub fn open_site_info(&mut self, tab: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self
            .live
            .get(tab)
            .filter(|p| p.visible && !p.failed && !p.loading)
        else {
            self.show_notice(tr("网页尚未加载完成"), None, cx);
            return;
        };
        let Some(origin) = page
            .host
            .address_title()
            .ok()
            .and_then(|(raw, _)| site::origin(&raw))
        else {
            return;
        };
        let _ = page.host.focus_parent();
        w.focus(&self.focus_handle, cx);
        let opened = Instant::now();
        let connection = page.host.connection(&origin);
        if connection.is_none()
            && let Some(view) = page.host.webview()
        {
            cx.spawn(async move |weak, cx| {
                let result = site::security(&view)
                    .with_timeout(Duration::from_secs(4), cx.background_executor())
                    .await;
                let _ = weak.update(cx, |app, cx| {
                    if let Some(Panel::SiteInfo(info)) = &mut app.panel
                        && info.opened == opened
                    {
                        info.connection =
                            Some(result.ok().and_then(Result::ok).unwrap_or_else(|| {
                                Connection::plain(tr("无法确认此连接的安全状态"))
                            }));
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        self.panel = Some(Panel::SiteInfo(SiteInfo {
            tab: tab.into(),
            generation: page.generation,
            space: page.space.clone(),
            origin,
            opened,
            connection,
            data: Data::default(),
            busy: false,
            confirm: false,
            message: "",
        }));
        self.site_action(Action::Read, cx);
    }
    fn site_view(&self, target: &SiteInfo) -> Option<ICoreWebView2> {
        let p = self.live.get(&target.tab)?;
        if p.generation != target.generation
            || !p.visible
            || p.failed
            || p.loading
            || p.space != target.space
            || self.workspace.current != target.space
        {
            return None;
        }
        if site::origin(&p.host.address_title().ok()?.0)? != target.origin {
            return None;
        }
        p.host.webview()
    }
    fn site_action(&mut self, action: Action, cx: &mut Context<Self>) {
        let Some(Panel::SiteInfo(target)) = &self.panel else {
            return;
        };
        if target.busy {
            return;
        }
        let Some(view) = self.site_view(target) else {
            self.close_panel(cx);
            return;
        };
        let Some(Panel::SiteInfo(target)) = &mut self.panel else {
            return;
        };
        if matches!(action, Action::Clear) && !target.confirm {
            target.confirm = true;
            return;
        }
        target.confirm = false;
        target.busy = true;
        let opened = target.opened;
        let origin = target.origin.clone();
        cx.spawn(async move |weak, cx| {
            let result = async {
                let message = match action {
                    Action::Read => "",
                    Action::Clear => {
                        if site::clear(&view, &origin).await.is_ok() {
                            tr("已清除，请刷新网页")
                        } else {
                            tr("部分数据可能未清除，请重试")
                        }
                    }
                    Action::AllowNotifications => {
                        if site::set_permission(
                            &view,
                            &origin,
                            COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
                            COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                        )
                        .await
                        .is_ok()
                        {
                            tr("已允许 Windows 通知，请刷新网页")
                        } else {
                            tr("当前引擎无法允许通知")
                        }
                    }
                    Action::Reset(kind) => {
                        if site::set_permission(
                            &view,
                            &origin,
                            kind,
                            COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
                        )
                        .await
                        .is_ok()
                        {
                            tr("已撤销，刷新后可重新询问")
                        } else {
                            tr("撤销失败，请重试")
                        }
                    }
                };
                (message, site::read(&view, &origin).await)
            }
            .with_timeout(Duration::from_secs(15), cx.background_executor())
            .await;
            let _ = weak.update(cx, |app, cx| {
                if let Some(Panel::SiteInfo(info)) = &mut app.panel
                    && info.opened == opened
                {
                    info.busy = false;
                    match result {
                        Ok((msg, data)) => {
                            info.message = msg;
                            info.data = data;
                        }
                        Err(_) => info.message = tr("操作超时，请重新打开网站信息"),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }
    fn certificate(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(Panel::SiteInfo(info)) = &self.panel else {
            return;
        };
        let Some(der) = info.connection.as_ref().and_then(|c| c.certificate.clone()) else {
            return;
        };
        let Some(parent) = self
            .native_window
            .filter(|_| self.site_view(info).is_some())
        else {
            return;
        };
        // A Windows modal dialog pumps messages. Enter it outside GPUI's update.
        cx.spawn(async move |weak, cx| {
            if site::show_certificate(parent, &der).is_err() {
                let _ = weak.update(cx, |app, cx| app.show_notice(tr("无法显示证书"), None, cx));
            }
        })
        .detach();
    }
    pub fn site_info_panel(
        &self,
        info: SiteInfo,
        t: &Theme,
        m: &LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut connection = row().child(
            div().min_w_0().flex_1().child(
                info.connection
                    .as_ref()
                    .map_or(tr("正在检查连接…"), |c| c.description),
            ),
        );
        if info
            .connection
            .as_ref()
            .is_some_and(|c| c.certificate.is_some())
        {
            connection = connection.child(button(tr("查看证书"), false, t, cx, Self::certificate));
        }
        let mut body = column()
            .id("site-body")
            .min_h_0()
            .overflow_y_scroll()
            .child(note(info.origin.clone(), t).truncate())
            .child(connection)
            .child(
                div()
                    .mt(px(6.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("网站权限")),
            );
        if info.busy {
            body = body.child(note(tr("正在更新…"), t));
        } else {
            match &info.data.permissions {
                Some(items) if items.is_empty() => {
                    body = body.child(note(tr("没有记住的权限决定"), t))
                }
                Some(items) => {
                    for (i, grant) in items.iter().enumerate() {
                        let kind = grant.kind;
                        body = body.child(
                            row()
                                .id(("permission", i))
                                .flex_none()
                                .child(div().flex_1().child(grant.label()))
                                .child(note(
                                    if grant.allowed {
                                        tr("允许")
                                    } else {
                                        tr("阻止")
                                    },
                                    t,
                                ))
                                .child(button(tr("撤销"), false, t, cx, move |a, _, cx| {
                                    a.site_action(Action::Reset(kind), cx)
                                })),
                        );
                    }
                }
                None => body = body.child(note(tr("当前无法读取网站权限"), t)),
            }
            if !self.workspace.is_private()
                && info.origin.starts_with("https://")
                && info.data.permissions.as_ref().is_some_and(|items| {
                    !items
                        .iter()
                        .any(|p| p.kind == COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS && p.allowed)
                })
            {
                body = body.child(button(
                    tr("允许本站发送 Windows 通知"),
                    false,
                    t,
                    cx,
                    |a, _, cx| a.site_action(Action::AllowNotifications, cx),
                ));
            }
            let counts = [
                info.data.cookies.map(|n| trf!("{n} 个 Cookie", n = n)),
                info.data
                    .bytes
                    .map(|n| trf!("可统计存储约 {}", crate::activity_ui::bytes(n))),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
            body = body
                .child(
                    div()
                        .mt(px(6.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("网站数据")),
                )
                .child(note(
                    if counts.is_empty() {
                        tr("无法统计网站数据").into()
                    } else {
                        counts
                    },
                    t,
                ));
            if info.confirm {
                body=body.child(note(tr("将清除这个来源的本地和离线数据，以及此域名可用的 Cookie。共享 Cookie 的子域名和其他端口也可能退出登录。"),t));
            }
            body = body.child(
                row()
                    .justify_end()
                    .when(info.confirm, |r| {
                        r.child(button(tr("取消"), false, t, cx, |a, _, _| {
                            if let Some(Panel::SiteInfo(info)) = &mut a.panel {
                                info.confirm = false
                            }
                        }))
                    })
                    .child(button(
                        if info.confirm {
                            tr("确认清除")
                        } else {
                            tr("清除网站数据…")
                        },
                        info.confirm,
                        t,
                        cx,
                        |a, _, cx| a.site_action(Action::Clear, cx),
                    )),
            );
        }
        if !info.message.is_empty() {
            body = body.child(note(info.message, t));
        }
        column()
            .id("site-info")
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .w(px((m.width - 24.).min(444.)))
            .max_h(px(m.height - 36.))
            .bg(t.surface)
            .rounded(px(16.))
            .p(px(20.))
            .text_size(px(14.))
            .text_color(t.ink)
            .shadow(t.float_shadow())
            .child(self.overlay_marker(16., t.surface))
            .child(
                row()
                    .flex_none()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(18.))
                            .child(tr("网站信息")),
                    )
                    .child(
                        note(
                            if self.workspace.is_private() {
                                tr("无痕窗口").into()
                            } else {
                                self.workspace.current_space().name.clone()
                            },
                            t,
                        )
                        .min_w_0()
                        .flex_1()
                        .truncate(),
                    )
                    .child(button(tr("完成"), false, t, cx, |a, _, cx| {
                        a.close_panel(cx)
                    })),
            )
            .child(body)
            .into_any_element()
    }
}
