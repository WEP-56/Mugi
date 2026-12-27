use super::*;
use anyhow::ensure;
#[test]
#[ignore = "Requires WebView2 and displays a silent Windows test notification"]
fn live_web_notification() -> Result<()> {
    use crate::webview::{WebViewHost, site};
    use std::time::{Duration, Instant};
    use windows::{Win32::UI::WindowsAndMessaging::*, core::w};
    fn pump() {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = tracing_subscriber::fmt().try_init();
    let temp = tempfile::tempdir()?;
    let origin = "https://mugi.test";
    let html = temp.path().join("page");
    std::fs::create_dir(&html)?;
    std::fs::write(
        html.join("index.html"),
        r#"<title>start</title><script>
    document.title=Notification.permission;
    const n=new Notification('Mugi 妗岄潰閫氱煡娴嬭瘯',{body:'涓存椂娴嬭瘯椤甸潰',silent:true});
    n.onshow=()=>document.title='shown';
    n.onclick=()=>document.title='clicked';
    n.onerror=()=>document.title='failed';
    </script>"#,
    )?;
    let parent = unsafe {
        windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(w!("Mugi.Browser"))?;
        CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("test"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            480,
            360,
            None,
            None,
            None,
            None,
        )?
    };
    let host = WebViewHost::new_at(
        parent,
        temp.path().join("profile"),
        "https://mugi.test/index.html",
    )?;
    host.set_web_passwords(false);
    let events = host.subscribe();
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        ensure!(Instant::now() < until, "webview startup timed out");
        pump();
        if matches!(events.try_recv(), Ok(Event::Ready)) {
            break;
        }
    }
    let view = host.webview().unwrap();
    unsafe {
        view.cast::<ICoreWebView2_3>()?
            .SetVirtualHostNameToFolderMapping(
                w!("mugi.test"),
                &HSTRING::from(html.as_os_str()),
                COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS,
            )?;
    }
    let mut grant = std::pin::pin!(site::set_permission(
        &view,
        origin,
        COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
        COREWEBVIEW2_PERMISSION_STATE_ALLOW
    ));
    loop {
        ensure!(Instant::now() < until);
        pump();
        if let std::task::Poll::Ready(result) = grant
            .as_mut()
            .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
        {
            result?;
            break;
        }
    }
    host.start_pending();
    let mut pending = None;
    let mut clicked = false;
    loop {
        pump();
        let (_, title) = host.address_title()?;
        ensure!(Instant::now() < until, "notification timed out at {title}");
        while let Ok(ev) = events.try_recv() {
            if let Event::Toast(t) = ev {
                assert_eq!(t.origin, origin);
                pending = Some(t);
            }
        }
        if title == "shown" && !clicked {
            let t = pending.as_ref().context("missing toast")?;
            for _ in 0..70 {
                pump();
            }
            ensure!(
                t.result.try_recv() != Ok(false),
                "Windows rejected or dismissed toast"
            );
            let history = ToastNotificationManager::History()?
                .GetHistoryWithId(&HSTRING::from("Mugi.Browser"))?;
            ensure!(
                history.into_iter().any(|n| n
                    .Content()
                    .and_then(|doc| doc.GetXml())
                    .is_ok_and(|x| x.to_string().contains("mugi.test"))),
                "test notification missing from Windows history"
            );
            // Exercise WebView2's click callback without requiring a human click.
            t.clicked();
            clicked = true;
        }
        if title == "clicked" && clicked {
            break;
        }
    }
    drop(pending);
    host.close()?;
    unsafe {
        DestroyWindow(parent)?;
    }
    Ok(())
}
