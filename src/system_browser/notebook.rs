use crate::i18n::tr;
use anyhow::{Context, Result};
use std::path::Path;
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_SET_VALUE},
};

pub(super) fn launch(path: &Path) -> Option<String> {
    if quiet_editor::Format::of(path) != Some(quiet_editor::Format::Markdown) {
        return None;
    }
    crate::commands::local_url(path)
}
pub(crate) fn valid_launch(s: &str) -> bool {
    s.starts_with("file:///")
        && url::Url::parse(s)
            .ok()
            .and_then(|u| u.to_file_path().ok())
            .and_then(|p| launch(&p))
            .as_deref()
            == Some(s)
}

const PROG: &str = "Mugi.Markdown";
const BASE: &str = r"Software\Classes\Mugi.Markdown";
const CAPS: &str = r"Software\Mugi\Notebook\Capabilities";
const APPS: &str = r"Software\RegisteredApplications";
fn command() -> Result<String> {
    let exe = std::env::current_exe()?;
    Ok(format!(
        r#""{}" --note "%1""#,
        exe.to_str().context("invalid exe path")?
    ))
}
fn owned(hk: &RegKey, cmd: &str) -> bool {
    hk.open_subkey(format!(r"{BASE}\shell\open\command"))
        .and_then(|k| k.get_value::<String, _>(""))
        .is_ok_and(|s| s.eq_ignore_ascii_case(cmd))
}
pub(crate) fn registered() -> bool {
    command().is_ok_and(|cmd| owned(&RegKey::predef(HKEY_CURRENT_USER), &cmd))
}
fn missing_ok(r: std::io::Result<()>) -> std::io::Result<()> {
    match r {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}
fn configure(hk: &RegKey, cmd: &str, icon: &str, on: bool) -> Result<()> {
    if !on && !owned(hk, cmd) {
        return Ok(());
    }
    let set = |key: &str, name: &str, value: &str| hk.create_subkey(key)?.0.set_value(name, &value);
    let remove = |key: &str, name: &str| {
        missing_ok(
            hk.open_subkey_with_flags(key, KEY_SET_VALUE)
                .and_then(|k| k.delete_value(name)),
        )
    };
    if on {
        set(&format!(r"{BASE}\shell\open\command"), "", cmd)?;
        set(BASE, "", "Mugi Markdown")?;
        set(&format!(r"{BASE}\DefaultIcon"), "", icon)?;
        set(&format!(r"{BASE}\Application"), "ApplicationName", "Mugi")?;
        set(CAPS, "ApplicationName", "Mugi Markdown")?;
        set(CAPS, "ApplicationDescription", tr("用 Mugi 打开"))?;
        set(CAPS, "ApplicationIcon", icon)?;
        set(APPS, PROG, CAPS)?;
    }
    for ext in quiet_editor::MARKDOWN_EXTS {
        let open = format!(r"Software\Classes\.{ext}\OpenWithProgids");
        let verb = format!(r"Software\Classes\SystemFileAssociations\.{ext}\shell\MugiNote");
        if on {
            set(&open, PROG, "")?;
            set(
                &format!(r"{CAPS}\FileAssociations"),
                &format!(".{ext}"),
                PROG,
            )?;
            set(&verb, "", tr("用 Mugi 打开"))?;
            set(&verb, "Icon", icon)?;
            set(&format!(r"{verb}\command"), "", cmd)?;
        } else {
            remove(&open, PROG)?;
            missing_ok(hk.delete_subkey_all(&verb))?;
        }
    }
    if !on {
        remove(APPS, PROG)?;
        missing_ok(hk.delete_subkey_all(CAPS))?;
        missing_ok(hk.delete_subkey_all(BASE))?;
    }
    Ok(())
}
pub(crate) fn register(on: bool) -> Result<()> {
    let icon = format!(r#""{}",0"#, std::env::current_exe()?.display());
    configure(&RegKey::predef(HKEY_CURRENT_USER), &command()?, &icon, on)?;
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}

#[test]
fn only_local_markdown_is_forwarded() {
    for ext in quiet_editor::MARKDOWN_EXTS {
        let path = format!(r"C:\例 子\#1.{}", ext.to_uppercase());
        assert!(valid_launch(&launch(Path::new(&path)).unwrap()));
    }
    for s in [
        "file:///C:/a.txt",
        "file:///C:/a.xml",
        "file:///C:/a.md.exe",
        "file://server/share/a.md",
        "file:///C:/a.md?x",
        "https://a/a.md",
    ] {
        assert!(!valid_launch(s));
    }
}
#[test]
fn registration_round_trip() -> Result<()> {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let path = format!(r"Software\MugiNoteTest-{}", std::process::id());
    let (test, _) = hk.create_subkey(&path)?;
    let cmd = command()?;
    configure(&test, &cmd, "icon", true)?;
    configure(&test, "other", "", false)?;
    assert!(owned(&test, &cmd));
    for ext in quiet_editor::MARKDOWN_EXTS {
        let key = test.open_subkey(format!(
            r"Software\Classes\SystemFileAssociations\.{ext}\shell\MugiNote\command"
        ))?;
        assert_eq!(key.get_value::<String, _>("")?, cmd);
    }
    configure(&test, &cmd, "", false)?;
    assert!(!owned(&test, &cmd));
    drop(test);
    hk.delete_subkey_all(path)?;
    Ok(())
}
