//! Native site details, queried only while the site sheet is open.
use super::*;
use crate::i18n::tr;
use base64::Engine;
use serde_json::{Value, json};

pub fn origin(raw: &str) -> Option<String> {
    let url = url::Url::parse(raw).ok()?;
    matches!(url.scheme(), "https" | "http").then(|| url.origin().ascii_serialization())
}

#[derive(Clone, Debug)]
pub struct Permission {
    pub kind: COREWEBVIEW2_PERMISSION_KIND,
    pub allowed: bool,
}
impl Permission {
    pub fn label(&self) -> &'static str {
        match self.kind {
            COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => tr("位置"),
            COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => tr("麦克风"),
            COREWEBVIEW2_PERMISSION_KIND_CAMERA => tr("摄像头"),
            COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => tr("通知"),
            COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => tr("读取剪贴板"),
            COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS => tr("传感器"),
            COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS => tr("自动下载多个文件"),
            COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE => tr("读写文件"),
            COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY => tr("自动播放"),
            COREWEBVIEW2_PERMISSION_KIND_LOCAL_FONTS => tr("本机字体"),
            COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT => tr("窗口管理"),
            COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES => tr("MIDI 设备"),
            _ => tr("其他权限"),
        }
    }
}

fn profile(view: &ICoreWebView2) -> Result<ICoreWebView2Profile4> {
    unsafe { Ok(view.cast::<ICoreWebView2_13>()?.Profile()?.cast()?) }
}

async fn permissions(view: &ICoreWebView2, target: &str) -> Result<Vec<Permission>> {
    let (tx, rx) = async_channel::bounded(1);
    let handler =
        GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(move |hr, list| {
            let _ = tx.try_send((hr, list));
            Ok(())
        }));
    unsafe {
        profile(view)?.GetNonDefaultPermissionSettings(&handler)?;
    }
    let (hr, list) = rx.recv().await?;
    hr?;
    let list = list.context("no permissions")?;
    let mut selected = Vec::new();
    unsafe {
        let mut count = 0;
        list.Count(&mut count)?;
        for index in 0..count {
            let item = list.GetValueAtIndex(index)?;
            let mut raw = PWSTR::null();
            item.PermissionOrigin(&mut raw)?;
            if origin(&take_pwstr(raw)).as_deref() != Some(target) {
                continue;
            }
            let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
            let mut state = COREWEBVIEW2_PERMISSION_STATE::default();
            item.PermissionKind(&mut kind)?;
            item.PermissionState(&mut state)?;
            if state != COREWEBVIEW2_PERMISSION_STATE_DEFAULT {
                selected.push(Permission {
                    kind,
                    allowed: state == COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                });
            }
        }
    }
    Ok(selected)
}

pub async fn set_permission(
    view: &ICoreWebView2,
    target: &str,
    kind: COREWEBVIEW2_PERMISSION_KIND,
    state: COREWEBVIEW2_PERMISSION_STATE,
) -> Result<()> {
    let (tx, rx) = async_channel::bounded(1);
    let handler = SetPermissionStateCompletedHandler::create(Box::new(move |hr| {
        let _ = tx.try_send(hr);
        Ok(())
    }));
    unsafe {
        profile(view)?.SetPermissionState(kind, &HSTRING::from(target), state, &handler)?;
    }
    rx.recv().await??;
    Ok(())
}

fn domain_matches(host: &str, domain: &str) -> bool {
    match domain.strip_prefix('.') {
        Some(parent) if !parent.is_empty() => {
            host == parent || host.strip_suffix(parent).is_some_and(|s| s.ends_with('.'))
        }
        _ => domain == host,
    }
}

// GetCookies(uri) omits other paths such as /account. Filter domain metadata
// only. Never copy cookie names, values or unrelated site data into the UI.
async fn cookies(view: &ICoreWebView2, target: &str, remove: bool) -> Result<u32> {
    let url = url::Url::parse(target)?;
    let host = url.host_str().context("host missing")?;
    let manager = unsafe { view.cast::<ICoreWebView2_2>()?.CookieManager()? };
    let (tx, rx) = async_channel::bounded(1);
    let handler = GetCookiesCompletedHandler::create(Box::new(move |hr, list| {
        let _ = tx.try_send((hr, list));
        Ok(())
    }));
    unsafe {
        manager.GetCookies(w!(""), &handler)?;
    }
    let (hr, list) = rx.recv().await?;
    hr?;
    let list = list.context("no cookie list")?;
    let mut total = 0;
    unsafe {
        let mut count = 0;
        list.Count(&mut count)?;
        for i in 0..count {
            let cookie = list.GetValueAtIndex(i)?;
            let mut raw = PWSTR::null();
            cookie.Domain(&mut raw)?;
            if domain_matches(host, &take_pwstr(raw)) {
                total += 1;
                if remove {
                    manager.DeleteCookie(&cookie)?;
                }
            }
        }
    }
    Ok(total)
}

async fn call(view: &ICoreWebView2, method: PCWSTR, args: Value) -> Result<Value> {
    let (tx, rx) = async_channel::bounded(1);
    let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, json| {
        let _ = tx.try_send((hr, json));
        Ok(())
    }));
    unsafe {
        view.CallDevToolsProtocolMethod(method, &HSTRING::from(args.to_string()), &done)?;
    }
    let (hr, json) = rx.recv().await?;
    hr?;
    let result: Value = serde_json::from_str(&json)?;
    anyhow::ensure!(
        result.is_object() && result.get("error").is_none(),
        "protocol call failed"
    );
    Ok(result)
}

pub async fn clear(view: &ICoreWebView2, target: &str) -> Result<()> {
    call(view,w!("Storage.clearDataForOrigin"),json!({"origin":target,"storageTypes":"local_storage,indexeddb,cache_storage,service_workers,file_systems,websql"})).await?;
    cookies(view, target, true).await?;
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct Data {
    pub permissions: Option<Vec<Permission>>,
    pub bytes: Option<i64>,
    pub cookies: Option<u32>,
}
pub async fn read(view: &ICoreWebView2, target: &str) -> Data {
    let permissions = permissions(view, target).await.ok();
    let cookies = cookies(view, target, false).await.ok();
    let bytes = call(
        view,
        w!("Storage.getUsageAndQuota"),
        json!({"origin":target}),
    )
    .await
    .ok()
    .and_then(|v| v["usage"].as_f64())
    .map(|n| n as i64);
    Data {
        permissions,
        bytes,
        cookies,
    }
}

#[derive(Clone, Debug)]
pub struct Connection {
    pub description: &'static str,
    pub certificate: Option<Rc<Vec<u8>>>,
}
impl Connection {
    pub fn plain(description: &'static str) -> Self {
        Self {
            description,
            certificate: None,
        }
    }
    fn from_state(state: &Value) -> Self {
        let details = &state["certificateSecurityState"];
        let certificate = details["certificate"][0]
            .as_str()
            .and_then(|der| base64::engine::general_purpose::STANDARD.decode(der).ok())
            .filter(|v| !v.is_empty())
            .map(Rc::new);
        let description = match state["securityState"].as_str() {
            Some("secure")
                if certificate.is_some() && details["certificateNetworkError"].is_null() =>
            {
                tr("HTTPS 连接已加密")
            }
            Some("insecure" | "insecure-broken" | "neutral") => {
                tr("连接存在风险，请勿输入敏感信息")
            }
            _ => tr("无法确认此连接的安全状态"),
        };
        Self {
            description,
            certificate,
        }
    }
}

impl WebViewHost {
    pub fn connection(&self, target: &str) -> Option<Connection> {
        let error = self.inner.borrow().navigation_error;
        let description = match error {
            Some(COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT) => {
                tr("证书与网站名称不匹配")
            }
            Some(COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED) => tr("网站证书已过期"),
            Some(COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED) => tr("网站证书已被吊销"),
            Some(COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID) => {
                tr("网站证书无效或不受信任")
            }
            Some(COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED) => tr("找不到服务器地址"),
            Some(COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT) => tr("连接超时"),
            Some(_) => tr("与网站的连接未能完成"),
            None if target.starts_with("http://") => tr("HTTP 连接未加密"),
            None => return None,
        };
        Some(Connection::plain(description))
    }
}

// Ask Chromium about the current document on demand. Remove the listener
// even on cancellation or timeout. Never override server certificate errors.
struct Watch(
    ICoreWebView2,
    ICoreWebView2DevToolsProtocolEventReceiver,
    i64,
);
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = self.1.remove_DevToolsProtocolEventReceived(self.2);
            let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
            let _ = self
                .0
                .CallDevToolsProtocolMethod(w!("Security.disable"), w!("{}"), &done);
        }
    }
}
pub async fn security(view: &ICoreWebView2) -> Result<Connection> {
    let (tx, rx) = async_channel::bounded(1);
    let receiver = unsafe {
        view.GetDevToolsProtocolEventReceiver(w!("Security.visibleSecurityStateChanged"))?
    };
    let handler = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
        if let Some(args) = args {
            let mut raw = PWSTR::null();
            unsafe {
                args.ParameterObjectAsJson(&mut raw)?;
            }
            if let Ok(json) = serde_json::from_str::<Value>(&take_pwstr(raw)) {
                let _ = tx.try_send(Connection::from_state(&json["visibleSecurityState"]));
            }
        }
        Ok(())
    }));
    let mut token = 0;
    unsafe {
        receiver.add_DevToolsProtocolEventReceived(&handler, &mut token)?;
    }
    let _watch = Watch(view.clone(), receiver, token);
    call(view, w!("Security.enable"), json!({})).await?;
    Ok(rx.recv().await?)
}

pub fn show_certificate(parent: HWND, der: &[u8]) -> Result<()> {
    use windows::Win32::Security::Cryptography::{
        CertCreateCertificateContext, CertFreeCertificateContext, UI::*, X509_ASN_ENCODING,
    };
    unsafe {
        let cert = CertCreateCertificateContext(X509_ASN_ENCODING, der);
        anyhow::ensure!(!cert.is_null(), "invalid certificate");
        let info = CRYPTUI_VIEWCERTIFICATE_STRUCTW {
            dwSize: std::mem::size_of::<CRYPTUI_VIEWCERTIFICATE_STRUCTW>() as _,
            hwndParent: parent,
            dwFlags: CRYPTUI_DISABLE_ADDTOSTORE | CRYPTUI_DISABLE_EDITPROPERTIES,
            pCertContext: cert,
            ..Default::default()
        };
        let mut changed = BOOL(0);
        let result = CryptUIDlgViewCertificateW(&info, &mut changed);
        let _ = CertFreeCertificateContext(Some(cert));
        result?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn site_data_and_grants_have_distinct_boundaries() {
        assert_eq!(
            origin("https://EXAMPLE.org:443/login?token=x").as_deref(),
            Some("https://example.org")
        );
        assert_ne!(
            origin("https://example.org:8443"),
            origin("https://example.org")
        );
        assert_eq!(origin("file:///C:/example.html"), None);
        assert!(domain_matches("a.example.org", ".example.org"));
        assert!(domain_matches("example.org", ".example.org"));
        assert!(!domain_matches("notexample.org", ".example.org"));
        assert!(!domain_matches("a.example.org", "example.org"));
        assert!(!domain_matches("example.org", "a.example.org"));
    }
    #[test]
    fn never_infer_security_from_scheme_or_incomplete_state() {
        for state in [
            json!({"securityState":"secure"}),
            json!({"securityState":"insecure","certificateSecurityState":{"certificate":["QQ=="]}}),
        ] {
            assert!(
                !Connection::from_state(&state)
                    .description
                    .contains(tr("已加密"))
            );
        }
    }
}
