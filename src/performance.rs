//! Suspend hidden WebView2 controllers in place. Never use close/reload as a fallback.
use crate::{
    MugiApp,
    browser::Page,
    webview::{Event, WebViewHost},
    workspace::{Workspace, now_ms},
};
use gpui::Context;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use webview2_com::{
    ExecuteScriptCompletedHandler, Microsoft::Web::WebView2::Win32::ICoreWebView2_3,
    TrySuspendCompletedHandler,
};
use windows::{
    Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
    core::{Interface, w},
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub minutes: u32,
    pub pressure: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            minutes: 30,
            pressure: false,
        }
    }
}

impl Settings {
    fn delay(&self, load: u32) -> Duration {
        let minutes = self.minutes.clamp(1, 1440);
        let minutes = if self.pressure && load >= 85 {
            minutes.min(5)
        } else {
            minutes
        };
        Duration::from_secs(u64::from(minutes) * 60)
    }
}

fn memory_load() -> u32 {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut status) }
        .map(|_| status.dwMemoryLoad)
        .unwrap_or(0)
}

pub struct Idle {
    since: Instant,
    pending: Option<Instant>,
    pub suspended: bool,
}
impl Default for Idle {
    fn default() -> Self {
        Self {
            since: Instant::now(),
            pending: None,
            suspended: false,
        }
    }
}

impl Page {
    pub fn wake(&mut self) {
        if self.idle.suspended || self.idle.pending.is_some() {
            self.host.resume();
        }
        self.idle = Idle::default();
    }
    fn eligible(&self, w: &Workspace, id: &str) -> bool {
        if self.visible
            || self.failed
            || self.loading
            || self.playing
            || self.media.as_ref().is_some_and(|m| !m.paused)
            || !w.preferences.performance.enabled
            || w.is_private()
        {
            return false;
        }
        let Some(data) = w.data.get(&self.space) else {
            return false;
        };
        let Some(tab) = data.tabs.get(id) else {
            return false;
        };
        let Some(layout) = w.space_by_id(&self.space).map(|s| &s.layout) else {
            return false;
        };
        tab.home.is_none()
            && !tab.sleeping
            && layout.active != id
            && !layout
                .split
                .as_ref()
                .is_some_and(|(a, b)| a == id || b == id)
            && crate::sites::web_host(tab.url()).is_some_and(|h| !data.keep_awake.contains(&h))
            && !data.downloads.iter().any(|d| d.active())
    }
}

impl WebViewHost {
    fn check_idle(&self, token: Instant) -> anyhow::Result<()> {
        let Some(tx) = self.event_sender() else {
            anyhow::bail!("no event channel")
        };
        let Some(view) = self.webview() else {
            anyhow::bail!("not ready")
        };
        let cb = ExecuteScriptCompletedHandler::create(Box::new(move |hr, value| {
            let _ = tx.try_send(Event::SleepChecked(token, hr.is_ok() && value == "true"));
            Ok(())
        }));
        unsafe {
            view.ExecuteScript(w!("window.__mugiCanSuspend?.() === true"), &cb)?;
        }
        Ok(())
    }
    fn suspend(&self, token: Instant) -> anyhow::Result<()> {
        let Some(tx) = self.event_sender() else {
            anyhow::bail!("no event channel")
        };
        let Some(view) = self.webview() else {
            anyhow::bail!("not ready")
        };
        let cb = TrySuspendCompletedHandler::create(Box::new(move |hr, ok| {
            let _ = tx.try_send(Event::Suspended(token, hr.is_ok() && ok));
            Ok(())
        }));
        unsafe {
            view.cast::<ICoreWebView2_3>()?.TrySuspend(&cb)?;
        }
        Ok(())
    }
    fn resume(&self) {
        if let Some(view) = self
            .webview()
            .and_then(|v| v.cast::<ICoreWebView2_3>().ok())
        {
            if let Err(e) = unsafe { view.Resume() } {
                tracing::warn!(%e,"resume WebView");
            }
        }
    }
}

impl MugiApp {
    pub fn start_idle_timer(cx: &mut Context<Self>) {
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(10))
                    .await;
                if weak
                    .update(cx, |app, _| app.suspend_background(false))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn suspend_background(&mut self, manual: bool) {
        let prefs = &self.workspace.preferences.performance;
        if !prefs.enabled || self.closing || self.drag.pointer.is_some() {
            return;
        }
        let delay = prefs.delay(if prefs.pressure { memory_load() } else { 0 });
        for (id, page) in &mut self.live {
            if page.idle.suspended {
                continue;
            }
            if let Some(token) = page.idle.pending {
                if token.elapsed() > Duration::from_secs(30) {
                    page.wake();
                }
                continue;
            }
            if manual && page.space != self.workspace.current {
                continue;
            }
            if !page.eligible(&self.workspace, id) {
                page.idle.since = Instant::now();
                continue;
            }
            if !manual && page.idle.since.elapsed() < delay {
                continue;
            }
            let token = Instant::now();
            if page.host.check_idle(token).is_ok() {
                page.idle.pending = Some(token);
            }
        }
    }

    pub fn sleep_event(&mut self, id: &str, event: Event, cx: &mut Context<Self>) {
        let Some(page) = self.live.get_mut(id) else {
            return;
        };
        let allowed =
            !self.closing && self.drag.pointer.is_none() && page.eligible(&self.workspace, id);
        match event {
            Event::SleepChecked(token, safe) if page.idle.pending == Some(token) => {
                if !safe || !allowed || page.host.suspend(token).is_err() {
                    page.idle = Idle::default();
                }
            }
            Event::Suspended(token, ok) => {
                if page.idle.pending != Some(token) {
                    if ok && !page.idle.suspended {
                        page.host.resume();
                    }
                    return;
                }
                if !ok || !allowed {
                    page.wake();
                    return;
                }
                page.idle.pending = None;
                page.idle.suspended = true;
                if let Some(tab) = self
                    .workspace
                    .data
                    .get_mut(&page.space)
                    .and_then(|d| d.tabs.get_mut(id))
                {
                    tab.suspended_at = Some(now_ms());
                    cx.notify();
                }
            }
            _ => {}
        }
    }
}

impl Workspace {
    // Only revisit saved timestamps on profile load or a change to the sleep policy.
    pub fn apply_sleep_preferences(&mut self) {
        let enabled = self.preferences.performance.enabled;
        for space in &self.spaces {
            let Some(data) = self.data.get_mut(&space.id) else {
                continue;
            };
            let layout = &space.layout;
            for (id, tab) in &mut data.tabs {
                if tab.suspended_at.is_some()
                    && (!enabled
                        || layout.active == *id
                        || tab.home.is_some()
                        || layout
                            .split
                            .as_ref()
                            .is_some_and(|(a, b)| a == id || b == id)
                        || (!data.keep_awake.is_empty()
                            && crate::sites::web_host(tab.url())
                                .is_some_and(|h| data.keep_awake.contains(&h))))
                {
                    tab.suspended_at = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suspended_tabs_survive_restart_without_entering_archive() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut store, mut w) = crate::storage::Store::open(dir.path().into())?;
        let idle = w.open_tab("https://sleep.test/".into(), "today", false, None);
        let front = w.open_tab("https://front.test/".into(), "today", false, None);
        w.tabs.get_mut(&idle).unwrap().suspended_at = Some(now_ms());
        w.preferences.performance.minutes = 15;
        store.save(&w)?;
        let (_, mut w) = crate::storage::Store::open(dir.path().into())?;
        assert_eq!(w.preferences.performance.minutes, 15);
        assert_eq!(w.awake_today(), [front.clone()]);
        w.close_tabs(&[front]);
        assert!(w.layout().active.is_empty());
        w.archive.clear();
        assert!(w.tabs[&idle].suspended_at.is_some());
        w.activate(&idle, false);
        assert_eq!(w.layout().active, idle);
        assert_eq!(w.awake_tab_ids(), [idle]);
        assert!(w.archive.is_empty());
        Ok(())
    }
    #[test]
    fn sleep_exceptions_are_scoped_and_shared_without_sharing_tabs() {
        let mut a = Workspace::initial();
        let id = a.open_tab("https://keep.test/".into(), "today", false, None);
        a.open_tab("https://front.test/".into(), "today", false, None);
        a.tabs.get_mut(&id).unwrap().suspended_at = Some(1);
        let mut b = a.new_window();
        let original = b.current.clone();
        b.create_space("other".into(), crate::workspace::SpaceIcon::Box);
        b.keep_awake.insert("keep.test".into());
        a.sync_shared(&b);
        assert_eq!(a.tabs[&id].suspended_at, Some(1));
        b.current = original;
        b.keep_awake.insert("keep.test".into());
        a.sync_shared(&b);
        assert_eq!(a.tabs[&id].suspended_at, None);
        assert!(b.tabs.is_empty());
        a.tabs.get_mut(&id).unwrap().suspended_at = Some(2);
        b.keep_awake.clear();
        b.preferences.performance.enabled = false;
        a.sync_shared(&b);
        assert_eq!(a.tabs[&id].suspended_at, None);
    }
    #[test]
    fn pressure_only_shortens_long_delays_when_enabled() {
        let mut p = Settings::default();
        assert_eq!(p.delay(95).as_secs(), 1800);
        p.pressure = true;
        assert_eq!(p.delay(84).as_secs(), 1800);
        assert_eq!(p.delay(85).as_secs(), 300);
        p.minutes = 1;
        assert_eq!(p.delay(99).as_secs(), 60);
    }
}
