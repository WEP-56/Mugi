//! Space-owned download history and live WebView2 controls.
//! Based on Ternlet 3ca7e96 webview-host and browser/fullscreen.rs (MIT).
use crate::i18n::tr;
use crate::{CommandMode, MugiApp, Panel, workspace::now_ms};
use gpui::{Context, Window};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::Path,
    time::{Duration, Instant},
};
use webview2_com::{CoTaskMemPWSTR, Microsoft::Web::WebView2::Win32::*};
use windows::core::{BOOL, HSTRING, PWSTR};

/// Keep the WebView decision pending while Windows is asking for a name.
/// Closing the tab/window or dropping an unanswered event cancels it.
pub struct PendingDownload {
    args: ICoreWebView2DownloadStartingEventArgs,
    deferral: ICoreWebView2Deferral,
    path: String,
    accepted: bool,
}
impl PendingDownload {
    pub fn new(args: ICoreWebView2DownloadStartingEventArgs) -> windows::core::Result<Self> {
        unsafe {
            let mut raw = PWSTR::null();
            args.ResultFilePath(&mut raw)?;
            let path = CoTaskMemPWSTR::from(raw).to_string();
            args.SetHandled(true)?;
            let deferral = args.GetDeferral()?;
            Ok(Self {
                args,
                deferral,
                path,
                accepted: false,
            })
        }
    }
    fn accept(
        mut self,
        chosen: Option<&Path>,
    ) -> anyhow::Result<(ICoreWebView2DownloadOperation, String)> {
        let path = chosen.unwrap_or_else(|| Path::new(&self.path));
        if let Some(dir) = path.parent() {
            anyhow::ensure!(
                !crate::storage::is_profile_path(dir),
                "download inside a browser profile"
            );
        }
        unsafe {
            let op = self.args.DownloadOperation()?;
            if chosen.is_some() {
                self.args
                    .SetResultFilePath(&HSTRING::from(path.as_os_str()))?;
            }
            self.accepted = true;
            Ok((op, path.to_string_lossy().into_owned()))
        }
    }
}
impl Drop for PendingDownload {
    fn drop(&mut self) {
        unsafe {
            if !self.accepted {
                let _ = self.args.SetCancel(true);
            }
            let _ = self.deferral.Complete();
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Media {
    pub present: bool,
    pub paused: bool,
    pub position: u64,
    pub duration: u64,
    pub title: String,
    pub artist: String,
    pub video: bool,
    pub volume: f32,
    pub rate: f32,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Download {
    pub id: String,
    pub path: String,
    pub url: String,
    pub bytes: i64,
    pub total: i64,
    pub started: u64,
    pub status: Status,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Running,
    Paused,
    Done,
    Cancelled,
    Interrupted,
}
impl Download {
    pub fn name(&self) -> String {
        Path::new(&self.path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
    pub fn active(&self) -> bool {
        matches!(self.status, Status::Running | Status::Paused)
    }
    pub fn fraction(&self) -> f32 {
        if self.status == Status::Done {
            1.
        } else if self.total > 0 {
            (self.bytes as f32 / self.total as f32).clamp(0., 1.)
        } else {
            0.
        }
    }
}
pub struct Transfer {
    // A direct attachment has no committed page. Keep its controller alive
    // until the operation finishes without persisting a tab that redownloads.
    _owner: Option<crate::webview::WebViewHost>,
    op: ICoreWebView2DownloadOperation,
    pub speed: i64,
    state_token: i64,
    bytes_token: i64,
    last: (Instant, i64),
    pub resumable: bool,
}
impl Drop for Transfer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.op.remove_StateChanged(self.state_token);
            let _ = self.op.remove_BytesReceivedChanged(self.bytes_token);
        }
    }
}
impl Transfer {
    fn update(&mut self, item: &mut Download) -> windows::core::Result<()> {
        unsafe {
            let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
            self.op.State(&mut state)?;
            self.op.BytesReceived(&mut item.bytes)?;
            let _ = self.op.TotalBytesToReceive(&mut item.total);
            let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default();
            let _ = self.op.InterruptReason(&mut reason);
            let mut can = BOOL(0);
            let _ = self.op.CanResume(&mut can);
            self.resumable = can.as_bool();
            item.status = if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
                let mut raw = PWSTR::null();
                if self.op.ResultFilePath(&mut raw).is_ok() {
                    item.path = CoTaskMemPWSTR::from(raw).to_string();
                }
                Status::Done
            } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED {
                Status::Paused
            } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED {
                Status::Cancelled
            } else if state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
                Status::Interrupted
            } else {
                Status::Running
            };
        }
        let elapsed = self.last.0.elapsed().as_secs_f64();
        if elapsed >= 0.75 {
            self.speed = ((item.bytes - self.last.1).max(0) as f64 / elapsed) as i64;
            self.last = (Instant::now(), item.bytes);
        }
        Ok(())
    }
}
#[derive(Default, Debug, Clone)]
pub struct Fullscreen {
    browser: bool,
    page: Option<String>,
}
impl Fullscreen {
    pub fn active(&self) -> bool {
        self.browser || self.page.is_some()
    }
    fn change(&mut self, id: &str, on: bool) {
        if on {
            self.page = Some(id.into());
        } else if self.page.as_deref() == Some(id) {
            self.page = None;
        }
    }
}
#[derive(Default)]
pub struct Activity {
    pub fullscreen: Fullscreen,
    pub transfers: HashMap<String, Transfer>,
    pub choosing: Option<String>,
}
impl MugiApp {
    pub fn open_activity(&mut self, media: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(host) = self.active_host() {
            let _ = host.focus_parent();
        }
        window.focus(&self.focus_handle, cx);
        self.panel = Some(Panel::Activity(media));
        cx.notify();
    }
    pub fn begin_download(
        &mut self,
        space: String,
        pending: PendingDownload,
        owner: Option<crate::webview::WebViewHost>,
        can_prompt: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(data) = self.workspace.data.get(&space) else {
            return;
        };
        let begin = move |app: &mut Self,
                          pending: PendingDownload,
                          path: Option<&Path>,
                          cx: &mut Context<Self>| {
            match pending.accept(path) {
                Ok((op, path)) => app.track_download(space, op, path, owner, cx),
                Err(_) if app.workspace.current == space => {
                    app.show_notice(tr("无法保存，请选择浏览器数据目录以外的位置"), None, cx)
                }
                Err(_) => (),
            }
        };
        if !data.ask_download {
            return begin(self, pending, None, cx);
        }
        if !can_prompt || self.activity.choosing.is_some() {
            return;
        }
        let suggested = Path::new(&pending.path);
        let Some(dir) = suggested.parent() else {
            return;
        };
        let pick = cx.prompt_for_new_path(dir, suggested.file_name().and_then(|s| s.to_str()));
        self.activity.choosing = Some(self.workspace.current.clone());
        cx.spawn(async move |weak, cx| {
            let result = pick.await;
            let _ = weak.update(cx, |app, cx| {
                if app.activity.choosing.take().as_ref() != Some(&app.workspace.current) {
                    return;
                }
                match result {
                    Ok(Ok(Some(path))) => begin(app, pending, Some(&path), cx),
                    Ok(Ok(None)) => (),
                    _ => app.show_notice(tr("无法打开保存窗口，下载已取消"), None, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn track_download(
        &mut self,
        space: String,
        op: ICoreWebView2DownloadOperation,
        path: String,
        owner: Option<crate::webview::WebViewHost>,
        cx: &mut Context<Self>,
    ) {
        let mut raw = PWSTR::null();
        let url = if unsafe { op.Uri(&mut raw) }.is_ok() {
            crate::drag::link(&CoTaskMemPWSTR::from(raw).to_string()).unwrap_or_default()
        } else {
            String::new()
        };
        let id = self.workspace.uid("download");
        let Some(data) = self.workspace.data.get_mut(&space) else {
            return;
        };
        data.downloads.insert(
            0,
            Download {
                id: id.clone(),
                path,
                url,
                bytes: 0,
                total: 0,
                status: Status::Running,
                started: now_ms(),
            },
        );
        // Coalesce byte notifications, but keep listening across pause and resume.
        let (tx, rx) = async_channel::bounded(1);
        let _ = tx.try_send(());
        let state = tx.clone();
        let mut state_token = 0;
        let mut bytes_token = 0;
        unsafe {
            let _ = op.add_StateChanged(
                &webview2_com::StateChangedEventHandler::create(Box::new(move |_, _| {
                    let _ = state.try_send(());
                    Ok(())
                })),
                &mut state_token,
            );
            let _ = op.add_BytesReceivedChanged(
                &webview2_com::BytesReceivedChangedEventHandler::create(Box::new(move |_, _| {
                    let _ = tx.try_send(());
                    Ok(())
                })),
                &mut bytes_token,
            );
        }
        self.activity.transfers.insert(
            id.clone(),
            Transfer {
                _owner: owner,
                op,
                speed: 0,
                state_token,
                bytes_token,
                last: (Instant::now(), 0),
                resumable: false,
            },
        );

        cx.spawn(async move |weak, cx| {
            while rx.recv().await.is_ok() {
                let alive = weak
                    .update(cx, |this, cx| {
                        let Some(transfer) = this.activity.transfers.get_mut(&id) else {
                            return false;
                        };
                        let Some(item) = this
                            .workspace
                            .data
                            .get_mut(&space)
                            .and_then(|s| s.downloads.iter_mut().find(|d| d.id == id))
                        else {
                            this.activity.transfers.remove(&id);
                            return false;
                        };
                        let old = (item.bytes, item.status, item.total, transfer.speed);
                        if transfer.update(item).is_err() {
                            item.status = Status::Interrupted;
                            transfer.resumable = false;
                        }
                        let running = item.status == Status::Running;
                        let completed = old.1 != Status::Done && item.status == Status::Done;
                        if old.1 != item.status {
                            eprintln!("[mugi-web] transfer {:?}", item.status);
                        }
                        if old != (item.bytes, item.status, item.total, transfer.speed) {
                            cx.notify();
                        }
                        if !running
                            && item.status != Status::Paused
                            && !(item.status == Status::Interrupted && transfer.resumable)
                        {
                            this.activity.transfers.remove(&id);
                        }
                        if completed && this.workspace.current == space && this.notice.is_none() {
                            this.show_notice(tr("下载完成"), None, cx);
                        }
                        this.activity.transfers.contains_key(&id)
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(400))
                    .await;
            }
        })
        .detach();
    }
    pub fn download_action(&mut self, id: &str, action: &str, cx: &mut Context<Self>) {
        let Some(item) = self
            .workspace
            .downloads
            .iter()
            .find(|d| d.id == id)
            .cloned()
        else {
            return;
        };
        match action {
            "remove" if !item.active() => {
                self.workspace.downloads.retain(|d| d.id != id);
                self.activity.transfers.remove(id);
            }
            "show" if item.status == Status::Done => {
                let path = Path::new(&item.path);
                if path.is_file() {
                    cx.reveal_path(path);
                } else {
                    self.show_notice(tr("文件已移动或删除"), None, cx);
                }
            }
            "retry" if !item.active() => {
                if let Some(url) = crate::drag::link(&item.url) {
                    self.go(&url, CommandMode::New, None, None, cx);
                } else {
                    self.show_notice(tr("请回到原网页重新下载"), None, cx);
                }
            }
            "cancel" | "pause" | "resume" => {
                let op = self
                    .activity
                    .transfers
                    .get(id)
                    .map(|t| t.op.clone())
                    .or_else(|| {
                        self.normal_peers(cx).iter().find_map(|peer| {
                            peer.read(cx)
                                .activity
                                .transfers
                                .get(id)
                                .map(|t| t.op.clone())
                        })
                    });
                let Some(op) = op else {
                    return;
                };
                let result = unsafe {
                    match action {
                        "pause" => op.Pause(),
                        "resume" => op.Resume(),
                        _ => op.Cancel(),
                    }
                };
                if result.is_err() {
                    self.show_notice(tr("下载状态已改变，请重试"), None, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }
    fn apply_fullscreen(&mut self, next: Fullscreen, window: &mut Window, cx: &mut Context<Self>) {
        if next.active() != self.activity.fullscreen.active() {
            window.toggle_fullscreen();
        }
        if next.active() {
            self.panel = None;
            self.peek = false;
        }
        self.activity.fullscreen = next;
        cx.notify();
    }
    pub fn page_fullscreen(
        &mut self,
        id: &str,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if on && self.workspace.layout().active != id {
            return;
        }
        let mut next = self.activity.fullscreen.clone();
        next.change(id, on);
        self.apply_fullscreen(next, window, cx);
    }
    pub fn f11(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.activity.fullscreen.page.is_some() {
            self.exit_fullscreen(window, cx);
            return;
        }
        let mut next = self.activity.fullscreen.clone();
        next.browser = !next.browser;
        self.apply_fullscreen(next, window, cx);
    }
    pub fn exit_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut next = self.activity.fullscreen.clone();
        if let Some(id) = next.page.take() {
            if let Some(p) = self.live.get(&id) {
                let _ = p.host.media_command("exit");
            }
        } else {
            next.browser = false;
        }
        self.apply_fullscreen(next, window, cx);
    }
    pub fn sync_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = &self.activity.fullscreen.page {
            if id != &self.workspace.layout().active
                || !self.live.get(id).is_some_and(|p| !p.failed)
            {
                self.exit_fullscreen(window, cx);
            }
        }
    }
}
#[test]
fn video_exit_preserves_f11() {
    let mut fs = Fullscreen {
        browser: true,
        page: None,
    };
    fs.change("a", true);
    fs.change("b", false);
    assert!(fs.page.is_some());
    fs.change("a", false);
    assert!(fs.active());
    fs.browser = false;
    assert!(!fs.active());
}
