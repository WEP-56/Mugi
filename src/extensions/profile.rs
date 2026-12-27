use super::{CATALOG, OtherAction, State, root};
use crate::i18n::tr;
use crate::webview::{Event, WebViewHost};
use anyhow::{Context, Result};
use std::{fs, path::Path};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{BOOL, HSTRING, Interface, PWSTR};

type Extension = ICoreWebView2BrowserExtension;

fn id(ext: &Extension) -> Result<String> {
    let mut raw = PWSTR::null();
    unsafe { ext.Id(&mut raw)? };
    Ok(CoTaskMemPWSTR::from(raw).to_string())
}
async fn list(profile: &ICoreWebView2Profile7) -> Result<Vec<Extension>> {
    let (tx, rx) = async_channel::bounded(1);
    unsafe {
        profile.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(
            Box::new(move |r, v| {
                let _ = tx.try_send(r.map(|_| v));
                Ok(())
            }),
        ))?;
        let list = rx.recv().await??.context(tr("无法读取扩展列表"))?;
        let mut n = 0;
        list.Count(&mut n)?;
        Ok((0..n)
            .map(|i| list.GetValueAtIndex(i))
            .collect::<windows::core::Result<_>>()?)
    }
}
async fn change(ext: &Extension, enabled: Option<bool>) -> Result<()> {
    let (tx, rx) = async_channel::bounded(1);
    let done = Box::new(move |r: windows::core::Result<()>| {
        let _ = tx.try_send(r);
        Ok(())
    });
    unsafe {
        if let Some(on) = enabled {
            let mut current = BOOL::default();
            ext.IsEnabled(&mut current)?;
            if current.as_bool() == on {
                return Ok(());
            }
            ext.Enable(on, &BrowserExtensionEnableCompletedHandler::create(done))?;
        } else {
            ext.Remove(&BrowserExtensionRemoveCompletedHandler::create(done))?;
        }
    }
    rx.recv().await??;
    Ok(())
}
async fn add(
    profile: &ICoreWebView2Profile7,
    key: &str,
    path: &Path,
    replacing: bool,
    executor: &gpui::BackgroundExecutor,
) -> Result<Extension> {
    let (tx, rx) = async_channel::bounded(1);
    unsafe {
        profile.AddBrowserExtension(
            &HSTRING::from(path.as_os_str()),
            &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |r, v| {
                let _ = tx.try_send(r.map(|_| v));
                Ok(())
            })),
        )?;
    }
    // A large unpacked extension may already be registered while WebView2
    // is still processing the initial rulesets. Query the actual profile before
    // reporting a timeout or issuing another AddBrowserExtension.
    let timer = executor.timer(std::time::Duration::from_secs(12));
    let ext = futures_lite::future::or(
        async { rx.recv().await??.context(tr("WebView2 未返回扩展")) },
        async {
            timer.await;
            // The old registration already has this ID. Only the completion
            // callback can confirm a replacement in that case.
            if replacing {
                return std::future::pending().await;
            }
            if let Some(ext) = list(profile)
                .await?
                .into_iter()
                .find(|e| id(e).is_ok_and(|s| s == key))
            {
                return Ok(ext);
            }
            std::future::pending().await
        },
    )
    .await?;
    if id(&ext)? != key {
        change(&ext, None).await?;
        anyhow::bail!(tr("运行时返回了不同的扩展 ID"))
    }
    Ok(ext)
}

pub struct OtherExtension {
    pub id: String,
    pub name: String,
    pub enabled: bool,
}

fn outside_catalog(key: &str) -> bool {
    !CATALOG.iter().any(|p| p.id == key)
}

#[test]
fn other_extensions_exclude_catalog_ids() {
    assert!(CATALOG.iter().all(|p| !outside_catalog(p.id)));
    assert!(outside_catalog("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
}

fn profile7(host: &WebViewHost) -> Result<ICoreWebView2Profile7> {
    let view = host.webview().context(tr("网页引擎未就绪"))?;
    unsafe { Ok(view.cast::<ICoreWebView2_13>()?.Profile()?.cast()?) }
}

pub async fn others(host: &WebViewHost, action: OtherAction) -> Result<Vec<OtherExtension>> {
    let profile = profile7(host)?;
    let mut items = list(&profile).await?;
    let target = match action {
        OtherAction::Refresh => None,
        OtherAction::Enable(key, enabled) => Some((key, Some(enabled))),
        OtherAction::Remove(key) => Some((key, None)),
    };
    if let Some((key, enabled)) = target {
        anyhow::ensure!(outside_catalog(&key), tr("请通过内置扩展列表操作"));
        let ext = items
            .iter()
            .find(|e| id(e).is_ok_and(|v| v == key))
            .context(tr("扩展已不存在，请刷新列表"))?;
        change(ext, enabled).await?;
        items = list(&profile).await?;
    }
    let mut rows = Vec::new();
    for ext in items {
        let id = id(&ext)?;
        if !outside_catalog(&id) {
            continue;
        }
        let mut raw = PWSTR::null();
        let mut enabled = BOOL::default();
        unsafe { ext.Name(&mut raw)? };
        let name = CoTaskMemPWSTR::from(raw).to_string();
        unsafe { ext.IsEnabled(&mut enabled)? };
        rows.push(OtherExtension {
            id,
            name,
            enabled: enabled.as_bool(),
        });
    }
    rows.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    Ok(rows)
}

// All profile mutations run on the UI apartment under the catalog lock.
pub async fn sync(
    host: &WebViewHost,
    space: &str,
    state: &State,
    restore: bool,
    executor: &gpui::BackgroundExecutor,
) -> Result<Option<Vec<super::scripts::Script>>> {
    let profile = profile7(host)?;
    let installed = list(&profile).await?;
    let space_dir = crate::storage::space_dir(&crate::storage::root()?, space)?;
    let packages = root()?;
    let mut errors = vec![];
    let mut scripts = None;
    for p in CATALOG {
        let result: Result<()> = async {
            let current = installed.iter().find(|e| id(e).is_ok_and(|v| v == p.id));
            let binding = space_dir.join(format!("extension-{}.json", p.id));
            let Some(item) = state.iter().find(|s| s.key == p.id) else {
                if let Some(ext) = current {
                    change(ext, None).await?;
                }
                if binding.try_exists()? {
                    fs::remove_file(binding)?;
                }
                return Ok(());
            };
            if !item.enabled {
                if let Some(ext) = current {
                    change(ext, Some(false)).await?;
                }
                return Ok(());
            }
            // Profile7 exposes IDs but not the registered unpacked directory.
            // Older builds used a different folder with the same store ID and
            // no Mugi action page. Re-add in place, without removing user data.
            let path = packages.join(p.id);
            let worker = super::package::sync_worker(p, &path)?;
            let expected = serde_json::to_vec(&(&path, &item.version, worker))?;
            if let Some(ext) = current.filter(|_| fs::read(&binding).is_ok_and(|b| b == expected)) {
                change(ext, Some(true)).await?;
            } else {
                let ext = add(&profile, p.id, &path, current.is_some(), executor).await?;
                change(&ext, Some(true)).await?;
                fs::write(binding, expected)?;
            }
            if restore {
                if let Some(items) = super::shared::apply(host, p, executor).await? {
                    scripts = Some(items);
                }
            }
            Ok(())
        }
        .await;
        if let Err(e) = result {
            errors.push(format!("{}: {e:#}", tr(p.name)));
        }
    }
    anyhow::ensure!(errors.is_empty(), "{}", errors.join(" · "));
    Ok(scripts)
}

pub async fn wait_ready(events: async_channel::Receiver<Event>) -> Result<()> {
    while let Ok(ev) = events.recv().await {
        match ev {
            Event::Ready => return Ok(()),
            Event::Failed | Event::ProcessLost(_) => break,
            _ => {}
        }
    }
    anyhow::bail!(tr("网页引擎启动失败"))
}

pub(super) async fn restart(host: &WebViewHost, p: super::Product) -> Result<()> {
    let view = host.webview().context(tr("引擎已关闭"))?;
    let profile = unsafe {
        view.cast::<ICoreWebView2_13>()?
            .Profile()?
            .cast::<ICoreWebView2Profile7>()?
    };
    let extensions = list(&profile).await?;
    let ext = extensions
        .iter()
        .find(|e| id(e).is_ok_and(|v| v == p.id))
        .context(tr("扩展已卸载"))?;
    change(ext, Some(false)).await?;
    change(ext, Some(true)).await
}
