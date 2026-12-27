use crate::i18n::tr;
use anyhow::{Context, Result};
use std::{
    fs::{File, OpenOptions},
    hash::{DefaultHasher, Hash, Hasher},
    io::{Read, Write},
    os::windows::io::{AsRawHandle, FromRawHandle},
};
use windows::{
    Win32::{
        Foundation::{ERROR_PIPE_CONNECTED, HANDLE},
        Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND},
        System::Pipes::*,
    },
    core::HSTRING,
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};
const PROG: &str = "Mugi.BrowserURL";
pub const OTHER_COPY: &str = "Mugi（其他位置）";

fn open_command(path: &str) -> String {
    format!(r#""{path}" "%1""#)
}

fn registered_here(command: &str) -> bool {
    std::env::current_exe().is_ok_and(|exe| {
        exe.to_str()
            .is_some_and(|path| command.eq_ignore_ascii_case(&open_command(path)))
    })
}

fn choice(scheme: &str) -> String {
    let id: String = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(format!(
            r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{scheme}\UserChoice"
        ))
        .and_then(|k| k.get_value("ProgId"))
        .unwrap_or_default();
    if id == PROG {
        // Setup and portable copies share the ProgID, but only one receives links.
        let command: String = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(format!(r"Software\Classes\{PROG}\shell\open\command"))
            .and_then(|k| k.get_value(""))
            .unwrap_or_default();
        return if registered_here(&command) {
            "Mugi"
        } else {
            OTHER_COPY
        }
        .into();
    }
    for (prefix, name) in [
        ("LinoBrowser", "Lino"),
        ("MSEdge", "Edge"),
        ("ChromeHTML", "Chrome"),
        ("FirefoxURL", "Firefox"),
        ("Brave", "Brave"),
        ("Vivaldi", "Vivaldi"),
    ] {
        if id.starts_with(prefix) {
            return name.into();
        }
    }
    if id.is_empty() {
        tr("未知").into()
    } else {
        id
    }
}
pub fn current() -> String {
    let a = choice("https");
    let b = choice("http");
    if a == b {
        a
    } else {
        format!("HTTPS · {a}   HTTP · {b}")
    }
}
// Register only on an explicit click. Windows owns UserChoice.
pub fn register() -> Result<()> {
    let exe = std::env::current_exe()?;
    let path = exe.to_str().context("invalid executable path")?;
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let caps = r"Software\Clients\StartMenuInternet\Mugi\Capabilities";
    let set = |key: &str, name: &str, value: &str| hk.create_subkey(key)?.0.set_value(name, &value);
    let icon = format!(r#""{path}",0"#);
    let command = open_command(path);
    for (base, title, cmd) in [
        (
            r"Software\Clients\StartMenuInternet\Mugi".to_string(),
            "Mugi",
            format!(r#""{path}""#),
        ),
        (format!(r"Software\Classes\{PROG}"), "Mugi URL", command),
    ] {
        set(&base, "", title)?;
        set(&format!(r"{base}\DefaultIcon"), "", &icon)?;
        set(&format!(r"{base}\shell\open\command"), "", &cmd)?;
    }
    set(&format!(r"Software\Classes\{PROG}"), "URL Protocol", "")?;
    set(caps, "ApplicationName", "Mugi")?;
    set(caps, "ApplicationDescription", tr("Mugi 浏览器"))?;
    set(caps, "ApplicationIcon", &icon)?;
    for scheme in ["http", "https"] {
        set(&format!(r"{caps}\URLAssociations"), scheme, PROG)?;
    }
    set(r"Software\RegisteredApplications", "Mugi", caps)?;
    Ok(())
}
fn web_url(s: &str) -> Option<String> {
    url::Url::parse(s)
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
        .map(Into::into)
}
// A single writer per data directory. Route external URLs to an ordinary window.
pub fn launches() -> Result<Option<async_channel::Receiver<String>>> {
    let mut hash = DefaultHasher::new();
    crate::storage::root()?.hash(&mut hash);
    let name = format!(r"\\.\pipe\Mugi-{:x}", hash.finish());
    let url = std::env::args_os()
        .nth(1)
        .and_then(|s| web_url(s.to_str()?))
        .unwrap_or_default();
    let handle = unsafe {
        CreateNamedPipeW(
            &HSTRING::from(&name),
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_REJECT_REMOTE_CLIENTS | PIPE_TYPE_BYTE,
            1,
            0,
            65536,
            0,
            None,
        )
    };
    if handle.is_invalid() {
        for _ in 0..40 {
            if let Ok(mut client) = OpenOptions::new().write(true).open(&name) {
                client.write_all(url.as_bytes())?;
                return Ok(None);
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        anyhow::bail!("cannot reach Mugi window")
    }
    let mut pipe = unsafe { File::from_raw_handle(handle.0) };
    let (tx, rx) = async_channel::unbounded();
    if !url.is_empty() {
        tx.try_send(url)?;
    }
    std::thread::spawn(move || {
        let h = HANDLE(pipe.as_raw_handle());
        loop {
            if let Err(err) = unsafe { ConnectNamedPipe(h, None) } {
                if err.code() != ERROR_PIPE_CONNECTED.to_hresult() {
                    break;
                }
            }
            let mut s = String::new();
            let _ = (&mut pipe).take(65537).read_to_string(&mut s);
            unsafe {
                let _ = DisconnectNamedPipe(h);
            }
            if s.len() <= 65536
                && (s.is_empty() || web_url(&s).is_some())
                && tx.send_blocking(s).is_err()
            {
                break;
            }
        }
    });
    Ok(Some(rx))
}
#[test]
fn default_browser_is_bound_to_the_registered_copy() {
    let exe = std::env::current_exe().unwrap();
    assert!(registered_here(&open_command(exe.to_str().unwrap())));
    assert!(!registered_here(&open_command(r"C:\Another copy\mugi.exe")));
    assert!(!registered_here(""));
}

#[test]
fn only_web_links() {
    assert!(web_url("file:///C:/test").is_none());
    assert!(web_url("--flag").is_none());
    assert_eq!(web_url("https://a.test").unwrap(), "https://a.test/");
}
