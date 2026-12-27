use super::*;
use crate::i18n::tr;
use crate::{
    storage,
    webview::{Event, WebViewHost},
    workspace::{SpaceData, now_ms},
};
use anyhow::Context as _;
use gpui::{FutureExt, PathPromptOptions};
use std::path::PathBuf;
use std::time::Duration;
use webview2_com::{ClearBrowsingDataCompletedHandler, Microsoft::Web::WebView2::Win32::*};
use windows_core::Interface;
use windows_core::{HSTRING, PWSTR};

const KINDS: [(&str, COREWEBVIEW2_BROWSING_DATA_KINDS); 5] = [
    (
        "浏览历史",
        COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY,
    ),
    (
        "下载记录",
        COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY,
    ),
    (
        "缓存的图片和文件",
        COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE,
    ),
    (
        "Cookie 和登录状态",
        COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES,
    ),
    (
        "网站本地存储和离线数据",
        COREWEBVIEW2_BROWSING_DATA_KINDS(
            COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_DOM_STORAGE.0
                | COREWEBVIEW2_BROWSING_DATA_KINDS_SERVICE_WORKERS.0,
        ),
    ),
];

#[derive(Clone, Copy)]
struct Selection {
    hours: u64,
    kinds: [bool; KINDS.len()],
}
impl Default for Selection {
    fn default() -> Self {
        Self {
            hours: 1,
            kinds: [true, false, false, false, false],
        }
    }
}
impl Selection {
    fn mask(self) -> COREWEBVIEW2_BROWSING_DATA_KINDS {
        COREWEBVIEW2_BROWSING_DATA_KINDS(
            self.kinds
                .iter()
                .zip(KINDS)
                .filter(|(yes, _)| **yes)
                .fold(0, |v, (_, (_, flag))| v | flag.0),
        )
    }
    fn start(self, end: u64) -> u64 {
        if self.hours == 0 {
            0
        } else {
            end.saturating_sub(self.hours * 3_600_000)
        }
    }
    fn apply(self, data: &mut SpaceData, end: u64) {
        let range = self.start(end)..end;
        if self.kinds[0] {
            data.visits.retain(|v| !range.contains(&v.time_ms));
        }
        if self.kinds[1] {
            data.downloads
                .retain(|d| d.active() || !range.contains(&d.started));
        }
    }
    async fn clear(self, host: DataHost, end: u64) -> Result<()> {
        let profile = host.profile().await?.cast::<ICoreWebView2Profile2>()?;
        let (tx, rx) = async_channel::bounded(1);
        let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |result| {
            let _ = tx.try_send(result);
            Ok(())
        }));
        unsafe {
            if self.hours == 0 {
                profile.ClearBrowsingData(self.mask(), &handler)?;
            } else {
                profile.ClearBrowsingDataInTimeRange(
                    self.mask(),
                    self.start(end) as f64 / 1000.,
                    end as f64 / 1000.,
                    &handler,
                )?;
            }
        }
        rx.recv().await??;
        Ok(())
    }
}

struct DataHost(WebViewHost, Option<async_channel::Receiver<Event>>);
impl DataHost {
    async fn profile(&self) -> Result<ICoreWebView2Profile> {
        if let Some(events) = &self.1 {
            loop {
                match events.recv().await? {
                    Event::Ready => break,
                    Event::Failed | Event::ProcessLost(_) => anyhow::bail!("profile unavailable"),
                    _ => (),
                }
            }
        }
        let view = self.0.webview().context("profile unavailable")?;
        Ok(unsafe { view.cast::<ICoreWebView2_13>()?.Profile()? })
    }
    async fn folder(self, path: Option<PathBuf>) -> Result<String> {
        let profile = self.profile().await?;
        unsafe {
            if let Some(dir) = path {
                profile.SetDefaultDownloadFolderPath(&HSTRING::from(dir.as_os_str()))?;
            }
            let mut raw = PWSTR::null();
            profile.DefaultDownloadFolderPath(&mut raw)?;
            Ok(webview2_com::take_pwstr(raw))
        }
    }
}

#[derive(Default)]
pub(super) struct DataPage {
    selection: Option<Selection>,
    clearing: Option<String>,
    confirm: bool,
    message: &'static str,
    folder: String,
}
impl DataPage {
    pub(super) fn reset(&mut self) {
        self.selection = None;
        self.confirm = false;
        self.message = "";
    }
}
impl MugiApp {
    pub fn clearing_data(&self, space: &str) -> bool {
        self.setup.data.clearing.as_deref() == Some(space)
    }
    pub fn open_clear_data(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.workspace.is_private() {
            return;
        }
        if !matches!(self.panel, Some(Panel::Settings)) {
            self.settings(w, cx);
        }
        self.leave_passwords();
        self.setup.tab = 3;
        self.setup.data.reset();
        self.setup.data.selection = Some(Selection::default());
        cx.notify();
    }

    // A space with no open tabs still has a WebView profile. Use a hidden
    // non-navigating controller only for this operation, never a different space.
    fn data_host(&self) -> Result<DataHost> {
        if let Some(p) = self
            .live
            .values()
            .find(|p| p.space == self.workspace.current && !p.failed && p.host.webview().is_some())
        {
            return Ok(DataHost(p.host.clone(), None));
        }
        let path = storage::space_dir(&storage::root()?, &self.workspace.current)?.join("webview");
        let host = WebViewHost::new_at(
            self.native_window.context("window unavailable")?,
            path,
            "about:blank",
        )?;
        let events = host.subscribe();
        host.set_visible(false)?;
        Ok(DataHost(host, Some(events)))
    }
    pub(super) fn download_folder(&mut self, path: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.workspace.is_private() {
            return;
        }
        let space = self.workspace.current.clone();
        let setting = path.is_some();
        if !setting {
            self.setup.data.folder.clear();
        }
        let host = self.data_host();
        cx.spawn(async move |weak, cx| {
            let result = async { host?.folder(path).await }
                .with_timeout(Duration::from_secs(15), cx.background_executor())
                .await;
            let _ = weak.update(cx, |app, cx| {
                if app.workspace.current != space {
                    return;
                }
                if let Ok(Ok(folder)) = result {
                    app.setup.data.folder = folder.clone();
                    if setting {
                        app.setup.data.message = "";
                        for peer in app.normal_peers(cx) {
                            peer.update(cx, |other, cx| {
                                if other.workspace.current == space {
                                    other.setup.data.folder = folder.clone();
                                    cx.notify();
                                }
                            });
                        }
                    }
                } else if setting {
                    app.setup.data.message = tr("无法更改下载位置，请检查文件夹权限");
                } else {
                    app.setup.data.folder = tr("无法读取下载位置").into();
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn pick_folder(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let space = self.workspace.current.clone();
        let pick = cx.prompt_for_paths(PathPromptOptions {
            extensions: None,
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr("选择下载位置").into()),
        });
        cx.spawn(async move |weak, cx| {
            let Ok(Ok(Some(paths))) = pick.await else {
                return;
            };
            let Some(dir) = paths.into_iter().next() else {
                return;
            };
            let _ = weak.update(cx, |app, cx| {
                if app.workspace.current != space {
                    return;
                }
                if storage::is_profile_path(&dir) {
                    app.setup.data.message = tr("请选择浏览器数据目录以外的位置");
                    cx.notify();
                    return;
                }
                app.download_folder(Some(dir), cx);
            });
        })
        .detach();
    }
    fn clear_data(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let data = &mut self.setup.data;
        let Some(selection) = data.selection else {
            return;
        };
        if data.clearing.is_some() || self.workspace.is_private() || selection.mask().0 == 0 {
            return;
        }
        if !data.confirm {
            data.confirm = true;
            return;
        }
        let space = self.workspace.current.clone();
        data.clearing = Some(space.clone());
        data.confirm = false;
        let host = self.data_host();
        let end = now_ms() + 1;
        cx.spawn(async move |weak, cx| {
            let result = async { selection.clear(host?, end).await }
                .with_timeout(Duration::from_secs(60), cx.background_executor())
                .await;
            let _ = weak.update(cx, |app, cx| {
                app.setup.data.clearing = None;
                let success = matches!(result, Ok(Ok(())));
                if success && let Some(data) = app.workspace.data.get_mut(&space) {
                    selection.apply(data, end);
                }
                if app.workspace.current == space {
                    let message = if success {
                        tr("已清除所选数据")
                    } else {
                        tr("清除未完成，请重试或检查 WebView2")
                    };
                    if matches!(app.panel, Some(Panel::Settings)) && app.setup.tab == 3 {
                        app.setup.data.reset();
                        app.setup.data.message = message;
                        app.download_folder(None, cx);
                    } else {
                        app.show_notice(message, None, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn data_view(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let data = &self.setup.data;
        let mut panel = column().child(note(
            trf!("仅影响当前空间「{}」", self.workspace.current_space().name),
            t,
        ));
        if let Some(selection) = data.selection {
            panel = panel
                .child(line(tr("清除浏览数据")).child(button(
                    tr("返回"),
                    false,
                    t,
                    cx,
                    |a, _, cx| {
                        a.setup.data.reset();
                        a.download_folder(None, cx);
                    },
                )))
                .child(
                    row().flex_wrap().children(
                        [
                            (tr("1 小时"), 1),
                            (tr("24 小时"), 24),
                            (tr("7 天"), 168),
                            (tr("全部时间"), 0),
                        ]
                        .into_iter()
                        .map(|(name, hours)| {
                            button(name, selection.hours == hours, t, cx, move |a, _, _| {
                                a.setup.data.confirm = false;
                                if let Some(s) = &mut a.setup.data.selection {
                                    s.hours = hours;
                                }
                            })
                        }),
                    ),
                );
            for (i, (label, _)) in KINDS.into_iter().enumerate() {
                panel = panel.child(
                    line(tr(label))
                        .id(label)
                        .min_h(px(28.))
                        .cursor_pointer()
                        .child(crate::components::menu_switch(selection.kinds[i], t))
                        .on_click(cx.listener(move |a, _, _, cx| {
                            a.setup.data.confirm = false;
                            if let Some(s) = &mut a.setup.data.selection {
                                s.kinds[i] ^= true;
                            }
                            cx.notify();
                        })),
                );
            }
            panel = panel.child(note(
                if selection.kinds[3] || selection.kinds[4] {
                    tr("部分网站可能退出登录或丢失离线内容。保留密码、收藏、归档和下载文件。")
                } else {
                    tr("保留密码、收藏、归档、下载文件和未完成的下载。")
                },
                t,
            ));
            if selection.mask().0 == 0 {
                return panel.child(note(tr("请选择要清除的数据"), t));
            }
            if data.clearing.is_none() {
                return panel.child(row().justify_end().child(button(
                    if data.confirm {
                        tr("确认清除所选数据")
                    } else {
                        tr("清除所选数据")
                    },
                    true,
                    t,
                    cx,
                    Self::clear_data,
                )));
            }
        } else {
            panel = panel
                .child(line(tr("浏览历史")).child(button(
                    tr("查看历史"),
                    false,
                    t,
                    cx,
                    Self::open_history,
                )))
                .child(note(
                    trf!(
                        "已记录 {} 条，最多保留最近 {} 条。",
                        self.workspace.visits.len(),
                        crate::history::LIMIT
                    ),
                    t,
                ))
                .child(line(tr("下载")).child(button(
                    tr("下载管理"),
                    false,
                    t,
                    cx,
                    |a, w, cx| a.open_activity(false, w, cx),
                )))
                .child(
                    row()
                        .child(
                            note(
                                if data.folder.is_empty() {
                                    tr("正在读取下载位置…")
                                } else {
                                    &data.folder
                                },
                                t,
                            )
                            .min_w_0()
                            .flex_1()
                            .truncate(),
                        )
                        .child(button(tr("更改位置…"), false, t, cx, Self::pick_folder)),
                )
                .child(
                    line(tr("每次下载时询问保存位置"))
                        .id("ask-download")
                        .cursor_pointer()
                        .min_h(px(32.))
                        .child(crate::components::menu_switch(
                            self.workspace.ask_download,
                            t,
                        ))
                        .on_click(cx.listener(|a, _, _, cx| {
                            a.workspace.ask_download ^= true;
                            cx.notify();
                        })),
                )
                .child(line(tr("本地数据")).child(button(
                    tr("清除浏览数据…"),
                    false,
                    t,
                    cx,
                    Self::open_clear_data,
                )));
        }
        if data.clearing.is_some() {
            panel = panel.child(note(tr("正在清除所选数据…"), t));
        }
        if !data.message.is_empty() {
            panel = panel.child(note(data.message, t));
        }
        panel
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::{Download, Status};
    #[test]
    fn types_time_and_space_are_bounded() {
        let mut w = Workspace::initial();
        let end = 7_200_000;
        for time_ms in [0, 3_599_999, 3_600_000, 7_199_999, end] {
            w.visits.push(crate::workspace::Visit {
                time_ms,
                ..Default::default()
            });
        }
        for status in [Status::Done, Status::Running, Status::Paused] {
            w.downloads.push(Download {
                id: String::new(),
                path: "saved.pdf".into(),
                url: String::new(),
                bytes: 0,
                total: 0,
                started: end - 1,
                status,
            });
        }
        let other = w.current.clone();
        w.create_space("Second".into(), crate::workspace::SpaceIcon::Home);
        let mut sel = Selection::default();
        sel.apply(&mut w.data.get_mut(&other).unwrap(), end);
        assert!(w.visits.is_empty());
        let d = w.data.get_mut(&other).unwrap();
        assert_eq!(
            d.visits.iter().map(|v| v.time_ms).collect::<Vec<_>>(),
            [0, 3_599_999, end]
        );
        assert_eq!(d.downloads.len(), 3);
        sel.kinds = [false, true, false, true, false];
        assert_eq!(
            sel.mask().0,
            COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY.0
                | COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES.0
        );
        sel.apply(d, end);
        assert_eq!(d.downloads.len(), 2);
        assert!(d.downloads.iter().all(Download::active));
    }
}
