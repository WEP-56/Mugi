use super::{CATALOG, Product, profile, root, scripts};
use crate::i18n::tr;
use crate::{
    MugiApp,
    webview::{Event, WebViewHost},
};
use anyhow::{Context as _, Result, bail, ensure};
use gpui::Context;
use serde_json::Value;
use std::{fs, path::PathBuf, time::Duration};
use webview2_com::{
    CoTaskMemPWSTR, NavigationStartingEventHandler, WebMessageReceivedEventHandler,
};
use windows::core::{HSTRING, PWSTR};

fn file(p: Product) -> Result<PathBuf> {
    Ok(root()?.join(p.id).join("preferences.dat"))
}
fn entropy(p: Product) -> String {
    format!("Mugi/extensions/1/{}", p.id)
}

// A short-lived, hidden document runs in the extension's own origin. No website
// gets a storage bridge, and WebView2 remains the only writer of profile data.
async fn exchange(host: &WebViewHost, p: Product, data: Option<&str>) -> Result<Value> {
    let url = format!("{}mugi-sync.html", p.origin());
    let helper = WebViewHost::new_with_environment(
        host.parent_hwnd(),
        host.environment().context(tr("引擎已关闭"))?,
        &url,
    )?;
    helper.set_visible(false)?;
    let events = helper.subscribe();
    profile::wait_ready(events.clone()).await?;
    let view = helper.webview().context(tr("无法创建同步页"))?;
    let (tx, rx) = async_channel::bounded(1);
    let expected = url.clone();
    let mut token = 0;
    unsafe {
        let allowed = url.clone();
        view.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut raw = PWSTR::null();
                    args.Uri(&mut raw)?;
                    if CoTaskMemPWSTR::from(raw).to_string() != allowed {
                        args.SetCancel(true)?;
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut raw = PWSTR::null();
                    args.Source(&mut raw)?;
                    if CoTaskMemPWSTR::from(raw).to_string() == expected
                        && args.TryGetWebMessageAsString(&mut raw).is_ok()
                    {
                        let message = CoTaskMemPWSTR::from(raw).to_string();
                        if let Some(payload) = message.strip_prefix("mugi:sync:") {
                            let _ = tx.try_send(payload.to_owned());
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    helper.start_pending();
    loop {
        match events.recv().await? {
            Event::Visited(source, _) => {
                ensure!(source == url, tr("同步页地址异常"));
                break;
            }
            Event::Failed | Event::ProcessLost(_) => bail!(tr("同步页已关闭")),
            _ => {}
        }
    }
    ensure!(helper.address_title()?.0 == url, tr("同步页已跳转"));
    unsafe {
        view.PostWebMessageAsJson(&HSTRING::from(data.unwrap_or("null")))?;
    }
    let reply = rx.recv().await?;
    ensure!(reply != "error", tr("无法读取或更新扩展配置"));
    Ok(serde_json::from_str(&reply)?)
}

pub(super) async fn apply(
    host: &WebViewHost,
    p: Product,
    executor: &gpui::BackgroundExecutor,
) -> Result<Option<Vec<scripts::Script>>> {
    let path = file(p)?;
    if !path.try_exists()? {
        return Ok(None);
    }
    let contents = executor
        .spawn(async move { crate::vault::dpapi(entropy(p).as_bytes(), &fs::read(path)?, false) })
        .await?;
    let result = exchange(host, p, Some(std::str::from_utf8(&contents)?)).await?;
    if result["reload"] == true {
        profile::restart(host, p).await?;
    }
    if result["compat"] == true {
        return executor
            .spawn(async move {
                Ok(Some(scripts::available(&serde_json::from_slice(
                    &contents,
                )?)))
            })
            .await;
    }
    Ok(None)
}

impl MugiApp {
    pub fn extension_changed(&mut self, p: Product, space: String, cx: &mut Context<Self>) {
        if !self.extensions.enabled(p) {
            return;
        }
        if p.id == CATALOG[2].id {
            self.extensions.scripts = None;
        }
        let lock = self.extensions.lock.clone();
        let delay = cx.background_executor().timer(Duration::from_millis(450));
        let revision = self.extensions.changes.entry(p.id).or_default();
        *revision += 1;
        let revision = *revision;
        cx.spawn(async move |weak, cx| {
            delay.await;
            let _guard = lock.lock().await;
            let timer = cx.background_executor().timer(Duration::from_secs(12));
            let result = futures_lite::future::or(
                async {
                    if !weak.update(cx, |app, _| {
                        app.extensions.changes.get(p.id) == Some(&revision)
                    })? {
                        return Ok(());
                    }
                    let mut hosts = weak.update(cx, |app, cx| app.extension_hosts(cx))?;
                    let source = hosts.remove(&space).context(tr("原空间已关闭"))?;
                    if !weak.update(cx, |app, _| app.extensions.enabled(p))? {
                        return Ok(());
                    }
                    let result = exchange(&source, p, None).await?;
                    let (changed, scripts) = cx
                        .background_executor()
                        .spawn(async move {
                            let snapshot = result.get("snapshot").context(tr("扩展未返回配置"))?;
                            let scripts =
                                (result["compat"] == true).then(|| scripts::available(snapshot));
                            let bytes = serde_json::to_vec(snapshot)?;
                            let path = file(p)?;
                            let key = entropy(p);
                            if path.try_exists()?
                                && *crate::vault::dpapi(key.as_bytes(), &fs::read(&path)?, false)?
                                    == bytes
                            {
                                return Ok::<_, anyhow::Error>((false, scripts));
                            }
                            let sealed = crate::vault::dpapi(key.as_bytes(), &bytes, true)?;
                            let tmp = tempfile::NamedTempFile::new_in(root()?)?;
                            fs::write(tmp.path(), &*sealed)?;
                            tmp.persist(path)?;
                            Ok((true, scripts))
                        })
                        .await?;
                    if p.id == CATALOG[2].id {
                        weak.update(cx, |app, cx| {
                            if app.extensions.changes.get(p.id) == Some(&revision) {
                                app.extensions.scripts = scripts;
                                cx.notify();
                            }
                        })?;
                    }
                    if !changed {
                        return Ok(());
                    }
                    for (other, host) in hosts {
                        if let Err(e) = apply(&host, p, cx.background_executor()).await {
                            weak.update(cx, |app, _| {
                                app.extensions.loaded.remove(&other);
                            })?;
                            bail!(trf!("无法同步到其他空间：{e:#}", e = e));
                        }
                    }
                    Ok(())
                },
                async {
                    timer.await;
                    bail!(tr("同步超时"))
                },
            )
            .await;
            if let Err(e) = result {
                let _ = weak.update(cx, |app, cx| {
                    app.extensions.retry = Some((p, super::Operation::Retry));
                    app.extensions.error = Some(trf!("{} 配置同步失败：{e:#}", tr(p.name), e = e));
                    cx.notify();
                });
            }
        })
        .detach();
    }
}
