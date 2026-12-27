use anyhow::{Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{System::Com::*, UI::Shell::*},
    core::{HSTRING, Interface},
};

fn filename(title: &str) -> String {
    let name: String = title
        .chars()
        .take(84)
        .map(|c| {
            if c.is_control()
                || r#"<>:"/\|?*"#.contains(c)
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    let name = name.trim_matches([' ', '.']);
    if name.is_empty() {
        return "Mugi".into();
    }
    let stem = name
        .split('.')
        .next()
        .unwrap()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || (stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem[3..].chars().count() == 1
        && "0123456789¹²³".contains(&stem[3..])
    {
        return format!("_{name}");
    }
    name.into()
}

fn site_icon(png: &[u8]) -> Result<PathBuf> {
    ensure!(crate::favicons::valid_png(png));
    let dir = crate::storage::root()?.join("shortcut-icons");
    fs::create_dir_all(&dir)?;
    let hash = ring::digest::digest(&ring::digest::SHA256, png);
    let key: String = hash.as_ref()[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let path = dir.join(format!("{key}.ico"));
    // ICO directory with a single PNG entry.
    let dim = |i| -> Result<u8> {
        let n = u32::from_be_bytes(png[i..i + 4].try_into()?);
        ensure!(n <= 256);
        Ok(n as u8)
    };
    let mut bytes = vec![0, 0, 1, 0, 1, 0, dim(16)?, dim(20)?, 0, 0, 1, 0, 32, 0];
    bytes.extend((png.len() as u32).to_le_bytes());
    bytes.extend(22u32.to_le_bytes());
    bytes.extend(png);
    if !path.exists() {
        fs::write(&path, bytes)?;
    }
    Ok(path)
}

pub fn shortcut(title: &str, raw: &str, png: Option<&[u8]>) -> Result<()> {
    let desktop = unsafe { SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)? };
    let dir = PathBuf::from(webview2_com::CoTaskMemPWSTR::from(desktop).to_string());
    save_link(&dir, title, raw, png)
}

fn save_link(dir: &Path, title: &str, raw: &str, png: Option<&[u8]>) -> Result<()> {
    let url = url::Url::parse(raw)?;
    ensure!(
        matches!(url.scheme(), "https" | "http")
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
    );
    ensure!(!url.as_str().contains('"') && url.as_str().len() < 32000);
    let exe = std::env::current_exe()?;
    let icon = png
        .and_then(|p| site_icon(p).ok())
        .unwrap_or_else(|| exe.clone());
    let temp = tempfile::Builder::new()
        .suffix(".lnk")
        .tempfile_in(dir)?
        .into_temp_path();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe.as_os_str()))?;
        link.SetArguments(&HSTRING::from(format!(r#""{url}""#)))?;
        link.SetIconLocation(&HSTRING::from(icon.as_os_str()), 0)?;
        link.cast::<IPersistFile>()?
            .Save(&HSTRING::from(temp.as_os_str()), true)?;
    }
    let base = filename(title);
    let mut tmp = temp;
    for i in 1..=999 {
        let file = if i == 1 {
            format!("{base}.lnk")
        } else {
            format!("{base} ({i}).lnk")
        };
        match tmp.persist_noclobber(dir.join(file)) {
            Ok(()) => return Ok(()),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => tmp = e.path,
            Err(e) => return Err(e.error.into()),
        }
    }
    anyhow::bail!("too many shortcuts")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shell_link_roundtrip() -> Result<()> {
        assert_eq!(filename("CON.txt"), "_CON.txt");
        assert_eq!(filename("../网页: 测试. "), "_网页_ 测试");
        let dir = tempfile::tempdir()?;
        assert!(save_link(dir.path(), "x", "file:///C:/x", None).is_err());
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        let url = "https://example.org/a?x=1&y=2#frag";
        for _ in 0..2 {
            save_link(dir.path(), "网页", url, None)?;
        }
        assert!(dir.path().join("网页.lnk").exists());
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.cast::<IPersistFile>()?.Load(
                &HSTRING::from(dir.path().join("网页 (2).lnk").as_os_str()),
                STGM_READ,
            )?;
            let mut args = [0; 256];
            link.GetArguments(&mut args)?;
            assert_eq!(
                String::from_utf16_lossy(&args).trim_end_matches('\0'),
                format!(r#""{url}""#)
            );
            drop(link);
            CoUninitialize();
        }
        Ok(())
    }
}
