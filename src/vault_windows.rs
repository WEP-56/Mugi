//! Native reauthentication, adapted from OpenArc credentials_windows.rs (MIT,
//! docs/LICENSE-OpenArc.txt). The fallback must match the running user's SID.
use crate::i18n::tr;
use windows::{
    Security::Credentials::UI::{
        UserConsentVerificationResult as Verdict, UserConsentVerifier as Hello,
        UserConsentVerifierAvailability as Availability,
    },
    Win32::{
        Foundation::{CloseHandle, GlobalFree, HANDLE, HWND},
        Security::{Credentials::*, *},
        System::{
            Com::*, DataExchange::*, Memory::*, Ole::CF_UNICODETEXT, Threading::*,
            WinRT::IUserConsentVerifierInterop,
        },
    },
    core::{HSTRING, PCWSTR, PWSTR, factory, w},
};
use zeroize::{Zeroize, Zeroizing};

// Called on a worker. Cancellation and failed Hello attempts never fall through.
pub fn verify(owner: usize) -> bool {
    let hwnd = HWND(owner as _);
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return false;
        }
        let result = hello(hwnd).unwrap_or(false);
        CoUninitialize();
        result
    }
}
fn hello(hwnd: HWND) -> windows::core::Result<bool> {
    match Hello::CheckAvailabilityAsync()?.join()? {
        Availability::Available => {
            let api = factory::<Hello, IUserConsentVerifierInterop>()?;
            let request: windows_future::IAsyncOperation<Verdict> = unsafe {
                api.RequestVerificationForWindowAsync(
                    hwnd,
                    &HSTRING::from(tr("验证身份以管理 Mugi 中保存的密码")),
                )?
            };
            Ok(request.join()? == Verdict::Verified)
        }
        Availability::DeviceNotPresent
        | Availability::NotConfiguredForUser
        | Availability::DisabledByPolicy => account_verification(hwnd),
        _ => Ok(false),
    }
}

struct Token(HANDLE);
impl Drop for Token {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
fn same_user(a: &Token, b: &Token) -> windows::core::Result<()> {
    // TokenUser writes a TOKEN_USER followed by its SID. Keep each buffer alive
    // until the comparison is complete.
    #[repr(C)]
    #[derive(Default)]
    struct User {
        info: TOKEN_USER,
        storage: [u64; 9],
    }
    let (mut x, mut y) = (User::default(), User::default());
    unsafe {
        for (token, dest) in [(a, &mut x), (b, &mut y)] {
            let mut count = 0;
            GetTokenInformation(
                token.0,
                TokenUser,
                Some(std::ptr::from_mut(dest).cast()),
                size_of::<User>() as u32,
                &mut count,
            )?;
        }
        EqualSid(x.info.User.Sid, y.info.User.Sid)
    }
}
fn account_verification(hwnd: HWND) -> windows::core::Result<bool> {
    let message = HSTRING::from(tr("请验证当前 Windows 帐户，以管理 Mugi 中保存的密码。"));
    let ui = CREDUI_INFOW {
        cbSize: size_of::<CREDUI_INFOW>() as u32,
        hwndParent: hwnd,
        pszCaptionText: w!("Mugi"),
        pszMessageText: PCWSTR(message.as_ptr()),
        ..Default::default()
    };
    let mut package = 0;
    let mut packed = std::ptr::null_mut();
    let mut length = 0;
    let mut principal = [0u16; 1024];
    let mut secret = Zeroizing::new([0u16; 1024]);
    let mut domain = [0u16; 1024];
    let (mut nu, mut np, mut nd) = (1024, 1024, 1024);
    unsafe {
        if CredUIPromptForWindowsCredentialsW(
            Some(&ui),
            0,
            &mut package,
            None,
            0,
            &mut packed,
            &mut length,
            None,
            CREDUIWIN_ENUMERATE_CURRENT_USER | CREDUIWIN_SECURE_PROMPT,
        ) != 0
            || packed.is_null()
        {
            return Ok(false);
        }
        let unpacked = CredUnPackAuthenticationBufferW(
            CRED_PACK_PROTECTED_CREDENTIALS,
            packed,
            length,
            Some(PWSTR(principal.as_mut_ptr())),
            &mut nu,
            Some(PWSTR(domain.as_mut_ptr())),
            Some(&mut nd),
            Some(PWSTR(secret.as_mut_ptr())),
            &mut np,
        );
        std::slice::from_raw_parts_mut(packed.cast::<u8>(), length as usize).zeroize();
        CoTaskMemFree(Some(packed));
        unpacked?;
        if secret[0] == 0 || principal[0] == 0 {
            return Ok(false);
        }
        let mut name = [0u16; 1024];
        let mut parsed = [0u16; 1024];
        let mut user = PCWSTR(principal.as_ptr());
        if domain[0] == 0
            && CredUIParseUserNameW(user, &mut name, &mut parsed).is_ok()
            && parsed[0] != 0
        {
            user = PCWSTR(name.as_ptr());
            domain = parsed;
        }
        let realm = if domain[0] == 0 {
            PCWSTR::null()
        } else {
            PCWSTR(domain.as_ptr())
        };
        let mut verified = HANDLE::default();
        LogonUserW(
            user,
            realm,
            PCWSTR(secret.as_ptr()),
            LOGON32_LOGON_NETWORK,
            LOGON32_PROVIDER_DEFAULT,
            &mut verified,
        )?;
        secret.zeroize();
        let verified = Token(verified);
        let mut current = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut current)?;
        Ok(same_user(&verified, &Token(current)).is_ok())
    }
}

struct Clipboard;
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}
fn place(format: u32, data: &[u16]) -> anyhow::Result<()> {
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, size_of_val(data))?;
        let p = GlobalLock(block).cast::<u16>();
        if p.is_null() {
            let _ = GlobalFree(Some(block));
            anyhow::bail!("clipboard allocation");
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        let _ = GlobalUnlock(block);
        // Windows takes ownership only on success.
        if let Err(e) = SetClipboardData(format, Some(HANDLE(block.0))) {
            let p = GlobalLock(block).cast::<u16>();
            if !p.is_null() {
                std::slice::from_raw_parts_mut(p, data.len()).zeroize();
                let _ = GlobalUnlock(block);
            }
            let _ = GlobalFree(Some(block));
            return Err(e.into());
        }
        Ok(())
    }
}
pub fn copy(owner: HWND, value: &str) -> anyhow::Result<u32> {
    let text = Zeroizing::new(value.encode_utf16().chain([0]).collect::<Vec<_>>());
    unsafe {
        let private = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        anyhow::ensure!(private != 0);
        OpenClipboard(Some(owner))?;
        let _guard = Clipboard;
        EmptyClipboard()?;
        place(private, &[0, 0])?;
        place(CF_UNICODETEXT.0 as u32, &text)?;
        Ok(GetClipboardSequenceNumber())
    }
}
pub fn expire(number: u32) {
    unsafe {
        if number != 0 && GetClipboardSequenceNumber() == number && OpenClipboard(None).is_ok() {
            let _guard = Clipboard;
            if GetClipboardSequenceNumber() == number {
                let _ = EmptyClipboard();
            }
        }
    }
}
