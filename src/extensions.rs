use crate::i18n::tr;
use crate::{MugiApp, webview::WebViewHost, workspace::ExtensionState};
use anyhow::{Context as _, Result};
use gpui::{Context, Window};
use std::{collections::HashMap, fs, path::PathBuf, rc::Rc};
mod package;
mod popup;
mod profile;
mod scripts;
mod shared;

#[derive(Copy, Clone)]
pub struct Product {
    pub id: &'static str,
    pub name: &'static str,
    pub shortcut: &'static str,
    pub permissions: &'static str,
    popup: &'static str,
    worker: &'static str,
}
pub const CATALOG: [Product; 3] = [
    Product {
        id: "bpoadfkcbjbfhfodiogcnhhhpibjhbnh",
        name: "沉浸式翻译",
        shortcut: "Ctrl+Shift+1",
        permissions: "所有网站的页面内容、网络请求、右键菜单和存储",
        popup: "popup.html",
        worker: "background.js",
    },
    Product {
        id: "gighmmpiobklfepjocnamgkkbiglidom",
        name: "AdBlock",
        shortcut: "Ctrl+Shift+2",
        permissions: "所有网站的网络请求与拦截、标签、脚本注入和存储",
        popup: "adblock-button-popup.html",
        worker: "abp-background.js",
    },
    Product {
        id: "dhdgffkkebhmkfjojejmpbldmpobfkfo",
        name: "Tampermonkey",
        shortcut: "Ctrl+Shift+3",
        permissions: "所有网站的用户脚本、Cookie、网络请求、剪贴板写入和存储",
        popup: "action.html",
        worker: "background.js",
    },
];
pub fn options_product(url: &str) -> Option<Product> {
    let path = url.split(['?', '#']).next()?;
    CATALOG.into_iter().find(|p| {
        let Some(page) = path.strip_prefix(&p.origin()) else {
            return false;
        };
        page == "options.html"
            || (p.id == CATALOG[0].id
                && matches!(
                    page,
                    "options-modern.html" | "options-v2.html" | "options-legacy.html"
                ))
    })
}
type State = Vec<ExtensionState>;
fn root() -> Result<PathBuf> {
    Ok(crate::storage::root()?.join("extensions"))
}
fn read() -> Result<State> {
    let path = root()?.join("installed.json");
    if !path.try_exists()? {
        return Ok(vec![]);
    }
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn save(state: &State) -> Result<()> {
    let dir = root()?;
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    serde_json::to_writer(&mut tmp, state)?;
    tmp.persist(dir.join("installed.json"))?;
    Ok(())
}
pub enum OtherAction {
    Refresh,
    Enable(String, bool),
    Remove(String),
}

#[derive(Default)]
pub struct OtherList {
    pub space: String,
    pub rows: Vec<profile::OtherExtension>,
    pub busy: bool,
    pub error: Option<String>,
    pub confirm: Option<String>,
}

#[derive(Default)]
pub struct Manager {
    pub others: OtherList,
    pub state: State,
    pub busy: Option<(&'static str, &'static str)>,
    pub error: Option<String>,
    pub scripts: Option<Vec<scripts::Script>>,
    pub retry: Option<(Product, Operation)>,
    changes: HashMap<&'static str, u64>,
    loaded: HashMap<String, usize>,
    lock: Rc<async_lock::Mutex<()>>,
    popup: Option<popup::Popup>,
    command: Option<gpui::Task<()>>,
}
impl Manager {
    pub fn sync_shared(&mut self, source: &Self) -> bool {
        if self.state == source.state && self.scripts == source.scripts {
            return false;
        }
        if self.state != source.state {
            self.loaded.clear();
        }
        self.state.clone_from(&source.state);
        self.scripts.clone_from(&source.scripts);
        true
    }
    pub fn for_window(&self) -> Self {
        Self {
            state: self.state.clone(),
            scripts: self.scripts.clone(),
            loaded: self.loaded.clone(),
            lock: self.lock.clone(),
            ..Default::default()
        }
    }
    pub fn new() -> Self {
        match read() {
            Ok(state) => Self {
                state,
                ..Default::default()
            },
            Err(e) => Self {
                error: Some(e.to_string()),
                ..Default::default()
            },
        }
    }
    pub fn enabled(&self, p: Product) -> bool {
        self.state.iter().any(|s| s.key == p.id && s.enabled)
    }
}
#[derive(Clone, Copy)]
pub enum Operation {
    Install,
    Enable(bool),
    Remove,
    Retry,
}

async fn hidden_host(
    parent: windows::Win32::Foundation::HWND,
    space: &str,
    executor: &gpui::BackgroundExecutor,
) -> Result<WebViewHost> {
    let host = WebViewHost::new_at(
        parent,
        crate::storage::space_dir(&crate::storage::root()?, space)?.join("webview"),
        "about:blank",
    )?;
    host.set_visible(false)?;
    let timer = executor.timer(std::time::Duration::from_secs(16));
    futures_lite::future::or(profile::wait_ready(host.subscribe()), async {
        timer.await;
        anyhow::bail!(tr("网页引擎启动超时"))
    })
    .await?;
    Ok(host)
}

impl MugiApp {
    pub fn other_extensions(&mut self, action: OtherAction, w: &Window, cx: &mut Context<Self>) {
        let space = self.workspace.current.clone();
        let other = &mut self.extensions.others;
        if other.busy && other.space == space {
            return;
        }
        if !matches!(action, OtherAction::Refresh) && other.space != space {
            return;
        }
        *other = OtherList {
            space: space.clone(),
            busy: true,
            ..Default::default()
        };
        cx.notify();
        let parent = crate::hwnd(w);
        let lock = self.extensions.lock.clone();
        cx.spawn(async move |weak, cx| {
            let _guard = lock.lock().await;
            let result = async {
                let host = weak.update(cx, |app, cx| app.extension_hosts(cx).remove(&space))?;
                let host = match host {
                    Some(host) => host,
                    None => hidden_host(parent?, &space, cx.background_executor()).await?,
                };
                let timer = cx
                    .background_executor()
                    .timer(std::time::Duration::from_secs(16));
                futures_lite::future::or(profile::others(&host, action), async {
                    timer.await;
                    anyhow::bail!(tr("扩展操作超时，请刷新列表"))
                })
                .await
            }
            .await;
            let _ = weak.update(cx, |app, cx| {
                let other = &mut app.extensions.others;
                if other.space != space {
                    return;
                }
                other.busy = false;
                match result {
                    Ok(rows) => other.rows = rows,
                    Err(e) => other.error = Some(format!("{e:#}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn extension_hosts(&self, cx: &gpui::App) -> HashMap<String, WebViewHost> {
        let mut hosts = HashMap::new();
        for peer in self.normal_peers(cx) {
            hosts.extend(peer.read(cx).local_hosts());
        }
        hosts.extend(self.local_hosts());
        hosts
    }
    fn local_hosts(&self) -> HashMap<String, WebViewHost> {
        self.live
            .values()
            .filter(|page| !page.failed && page.host.webview().is_some())
            .map(|page| (page.space.clone(), page.host.clone()))
            .collect()
    }
    pub fn sync_extensions(&mut self, space: String, host: WebViewHost, cx: &mut Context<Self>) {
        if self.extensions.busy.is_none()
            && self.extensions.state.is_empty()
            && root().is_ok_and(|dir| !dir.join("installed.json").exists())
        {
            host.start_pending();
            return;
        }
        let lock = self.extensions.lock.clone();
        cx.spawn(async move |weak, cx| {
            let _guard = lock.lock().await;
            let result: Result<()> = async {
                let Some(pid) = host.browser_pid() else {
                    return Ok(());
                };
                if weak.update(cx, |app, _| app.extensions.loaded.get(&space) == Some(&pid))? {
                    return Ok(());
                }
                let state = read()?;
                let timer = cx
                    .background_executor()
                    .timer(std::time::Duration::from_secs(16));
                let scripts = futures_lite::future::or(
                    profile::sync(&host, &space, &state, true, cx.background_executor()),
                    async {
                        timer.await;
                        anyhow::bail!(tr("同步超时"))
                    },
                )
                .await?;
                weak.update(cx, |app, cx| {
                    app.extensions.loaded.insert(space, pid);
                    app.extensions.scripts = scripts;
                    cx.notify();
                })?;
                Ok(())
            }
            .await;
            let _ = weak.update(cx, |app, cx| {
                if let Err(e) = result {
                    app.extensions.retry = None;
                    app.extensions.error = Some(trf!("同步失败：{e:#}", e = e));
                    cx.notify();
                }
                host.start_pending();
            });
        })
        .detach()
    }
    pub fn manage_extension(
        &mut self,
        p: Product,
        op: Operation,
        w: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.extensions.busy.is_some() {
            return;
        }
        let Ok(parent) = crate::hwnd(w) else { return };
        self.extensions.busy = Some((
            p.id,
            if matches!(op, Operation::Install) {
                tr("正在下载…")
            } else {
                tr("正在同步…")
            },
        ));
        self.extensions.error = None;
        self.extensions.retry = None;
        cx.notify();
        let lock = self.extensions.lock.clone();
        cx.spawn(async move |weak, cx| {
            let result: Result<State> = async {
                let dir = root()?;
                let prepared = if matches!(op, Operation::Install) {
                    let dest = dir.clone();
                    let bytes = cx
                        .background_executor()
                        .spawn(async move { package::download(p, &dest) })
                        .await?;
                    weak.update(cx, |app, cx| {
                        app.extensions.busy = Some((p.id, tr("正在验签和解压…")));
                        cx.notify()
                    })?;
                    let dest = dir.clone();
                    Some(
                        cx.background_executor()
                            .spawn(async move { package::prepare(p, &dest, bytes) })
                            .await?,
                    )
                } else {
                    None
                };
                let _guard = lock.lock().await;
                let mut state = read()?;
                let path = dir.join(p.id);
                if let Some((stage, version)) = prepared {
                    anyhow::ensure!(!state.iter().any(|s| s.key == p.id), tr("已安装"));
                    if path.try_exists()? {
                        fs::remove_dir_all(&path)?
                    }
                    fs::rename(stage.path(), &path)?;
                    state.push(ExtensionState {
                        key: p.id.into(),
                        name: p.name.into(),
                        enabled: true,
                        version,
                        approved_scripts: vec![],
                    });
                } else if let Operation::Enable(enabled) = op {
                    state
                        .iter_mut()
                        .find(|s| s.key == p.id)
                        .context(tr("尚未安装"))?
                        .enabled = enabled;
                } else if matches!(op, Operation::Remove) {
                    state.retain(|s| s.key != p.id);
                }
                let (space, mut hosts) = weak.update(cx, |app, cx| {
                    app.extensions.busy = Some((p.id, tr("正在同步…")));
                    cx.notify();
                    let hosts = app.extension_hosts(cx);
                    (app.workspace.current.clone(), hosts)
                })?;
                if !hosts.contains_key(&space) {
                    let host = hidden_host(parent, &space, cx.background_executor()).await?;
                    hosts.insert(space, host);
                }
                save(&state)?;
                let mut errors = vec![];
                weak.update(cx, |app, _| {
                    app.extensions.loaded.clear();
                    if p.id == CATALOG[2].id {
                        app.extensions.scripts = None;
                    }
                })?;
                for (space, host) in &hosts {
                    let timer = cx
                        .background_executor()
                        .timer(std::time::Duration::from_secs(60));
                    match futures_lite::future::or(
                        profile::sync(
                            host,
                            space,
                            &state,
                            matches!(op, Operation::Retry | Operation::Enable(true)),
                            cx.background_executor(),
                        ),
                        async {
                            timer.await;
                            anyhow::bail!(tr("同步超时"))
                        },
                    )
                    .await
                    {
                        Err(e) => errors.push(format!("{space} · {e:#}")),
                        Ok(scripts) => weak.update(cx, |app, _| {
                            if let Some(pid) = host.browser_pid() {
                                app.extensions.loaded.insert(space.clone(), pid);
                            }
                            if matches!(op, Operation::Retry | Operation::Enable(true)) {
                                app.extensions.scripts = scripts;
                            }
                        })?,
                    }
                }
                anyhow::ensure!(errors.is_empty(), "{}", errors.join(" · "));
                if matches!(op, Operation::Remove) && path.try_exists()? {
                    cx.background_executor()
                        .spawn(async move { fs::remove_dir_all(path) })
                        .await?;
                }
                Ok(state)
            }
            .await;
            let _ = weak.update(cx, |app, cx| {
                app.extensions.busy = None;
                match result {
                    Ok(state) => app.extensions.state = state,
                    Err(e) => {
                        if let Ok(state) = read() {
                            app.extensions.state = state
                        }
                        let retry = match op {
                            Operation::Install
                                if app.extensions.state.iter().any(|s| s.key == p.id) =>
                            {
                                Operation::Retry
                            }
                            _ => op,
                        };
                        app.extensions.retry = Some((p, retry));
                        app.extensions.error = Some(if matches!(op, Operation::Retry) {
                            trf!("同步失败：{e:#}", e = e)
                        } else {
                            format!("{}: {e:#}", tr(p.name))
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

thread_local! {static KEYS:std::cell::Cell<[bool;3]>=Default::default();}
pub fn shortcut_enabled(i: usize) -> bool {
    KEYS.get()[i]
}
pub fn shortcut(key: u32, ctrl: bool, alt: bool, shift: bool) -> Option<(usize, &'static str)> {
    match (ctrl, alt, shift, key) {
        (true, false, true, 0x31..=0x33) => Some(((key - 0x31) as usize, "")),
        (false, true, false, 0x41) => Some((0, "toggleTranslatePage")),
        (false, true, false, 0x57) => Some((0, "toggleTranslateTheWholePage")),
        (false, true, false, 0x49) => Some((0, "translateInputBox")),
        _ => None,
    }
}
impl Manager {
    pub fn update_keys(&self) {
        KEYS.set(CATALOG.map(|p| self.enabled(p)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restrict_management_pages_to_the_catalog() {
        for p in CATALOG {
            assert!(
                options_product(&format!("{}options.html#nav=dashboard", p.origin())).is_some()
            );
            for path in [
                "mugi-sync.html",
                "action.html",
                "options.html/fake",
                "../options.html",
            ] {
                assert!(options_product(&format!("{}{path}", p.origin())).is_none());
            }
        }
        assert!(options_product("https://example.org/options.html").is_none());
        assert!(options_product("chrome-extension://unknown/options.html").is_none());
    }
    #[test]
    fn hotkeys_ignore_space_switches() {
        assert!(shortcut(0x31, false, true, false).is_none());
        for i in 0..3 {
            assert_eq!(
                shortcut(0x31 + i, true, false, true),
                Some((i as usize, ""))
            );
        }
    }
    #[test]
    #[ignore = "Downloads signed Web Store packages into a disposable directory"]
    fn store_packages() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        for p in CATALOG {
            let bytes = package::download(p, tmp.path())?;
            let mut tampered = bytes.clone();
            *tampered.last_mut().unwrap() ^= 1;
            assert!(package::prepare(p, tmp.path(), tampered).is_err());
            let (stage, v) = package::prepare(p, tmp.path(), bytes)?;
            println!("{} {}", p.name, v);
            for file in [
                p.popup,
                "mugi-action.html",
                "mugi-popup.js",
                "mugi-worker.js",
                "mugi-target.js",
                "mugi-sync.html",
                "mugi-sync.js",
            ] {
                assert!(stage.path().join(file).is_file());
            }
        }
        Ok(())
    }
}
