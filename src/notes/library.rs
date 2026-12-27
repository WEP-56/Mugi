use anyhow::{Context, Result, ensure};
use quiet_editor::Format;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Entry {
    pub path: PathBuf,
    pub title: String,
    pub site: Option<String>,
}

#[derive(Default)]
pub(crate) struct Library {
    pub(super) entries: Vec<Entry>,
    error: bool,
}
impl gpui::Global for Library {}

pub fn site(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    if !matches!(u.scheme(), "https" | "http") {
        return None;
    }
    let host = u.host_str()?.trim_end_matches('.');
    if u.domain().is_none() || host == "localhost" {
        return Some(format!("{host}:{}", u.port_or_known_default()?));
    }
    Some(psl::domain_str(host).unwrap_or(host).to_string())
}

pub fn root() -> Result<PathBuf> {
    let data = crate::storage::root()?;
    Ok(
        if std::env::current_exe()?
            .with_file_name("Mugi.portable")
            .is_file()
        {
            data.join("Notes")
        } else {
            dirs::document_dir().unwrap_or(data).join("Mugi Notes")
        },
    )
}
fn index() -> Result<PathBuf> {
    Ok(crate::storage::root()?.join("notes.json"))
}

impl Library {
    pub fn load() -> Self {
        let mut entries = vec![];
        let mut error = false;
        if let Ok(file) = index()
            && file.exists()
        {
            match fs::read(file)
                .ok()
                .and_then(|s| serde_json::from_slice(&s).ok())
            {
                Some(items) => entries = items,
                None => error = true,
            }
        }
        let mut library = Self { entries, error };
        let _ = library.discover();
        // Old indexes can still mention TXT files. Leave the files on disk.
        library.entries.retain(|entry| Format::of(&entry.path).is_some());
        library
    }
    pub(crate) fn discover(&mut self) -> Result<()> {
        let root = root()?;
        if !root.try_exists()? {
            return Ok(());
        }
        for file in fs::read_dir(root)?.flatten() {
            let path = file.path();
            if path.is_file() && Format::of(&path).is_some() && !self.has(&path) {
                self.entries.push(Entry {
                    title: stem(&path),
                    path,
                    site: None,
                });
            }
        }
        Ok(())
    }
    pub(crate) fn has(&self, path: &Path) -> bool {
        self.entries.iter().any(|entry| entry.path == path)
    }
    pub(super) fn forget(&mut self, path: &Path) -> Result<()> {
        ensure!(!self.error, "Unreadable notes index");
        let mut entries = self.entries.clone();
        entries.retain(|entry| entry.path != path);
        let file = index()?;
        write(&file, &serde_json::to_vec_pretty(&entries)?, None)?;
        self.entries = entries;
        Ok(())
    }
    pub(super) fn record(&mut self, entry: Entry) -> Result<()> {
        ensure!(!self.error, "Unreadable notes index");
        let mut entries = self.entries.clone();
        entries.retain(|e| e.path != entry.path);
        entries.insert(0, entry);
        let file = index()?;
        write(&file, &serde_json::to_vec_pretty(&entries)?, None)?;
        self.entries = entries;
        Ok(())
    }
}
pub fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}

pub fn available(dir: &Path, title: &str, fmt: Format) -> PathBuf {
    let mut safe: String = title
        .chars()
        .filter(|c| !c.is_control() && !"<>:/\\|?*\"".contains(*c))
        .take(72)
        .collect();
    safe = safe.trim_matches(['.', ' ']).to_owned();
    let base = safe.split('.').next().unwrap_or("").to_ascii_uppercase();
    if safe.is_empty()
        || ["CON", "AUX", "NUL", "PRN"].contains(&base.as_str())
        || base.starts_with("COM")
        || base.starts_with("LPT")
    {
        safe = format!("Note {safe}").trim().to_string()
    }
    let ext = fmt.extension();
    let mut p = dir.join(format!("{safe}.{ext}"));
    let mut i = 2;
    while p.exists() {
        p = dir.join(format!("{safe} ({i}).{ext}"));
        i += 1;
    }
    p
}

// Some(None) means a fresh draft, Some(Some(bytes)) an existing user file.
pub fn write(path: &Path, data: &[u8], expected: Option<Option<&[u8]>>) -> Result<()> {
    let dir = path.parent().context("Missing notes folder")?;
    fs::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(data)?;
    temp.as_file().sync_all()?;
    if let Some(Some(old)) = expected {
        ensure!(fs::read(path)? == old, "File changed outside this editor");
    }
    if expected == Some(None) {
        temp.persist_noclobber(path)?;
    } else {
        temp.persist(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn domain_scope() {
        assert_eq!(
            site("https://docs.rust-lang.org/book"),
            site("https://www.rust-lang.org/")
        );
        assert_eq!(
            site("https://one.example.co.uk/p?q=1").as_deref(),
            Some("example.co.uk")
        );
        assert_ne!(site("https://a.github.io"), site("https://b.github.io"));
        assert_ne!(site("http://localhost:88"), site("http://localhost:89"));
        assert_eq!(site("file:///c:/a"), None);
    }
    #[test]
    fn files_do_not_clobber() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let p = available(dir.path(), "../../项目", Format::Markdown);
        assert_eq!(p.parent(), Some(dir.path()));
        write(&p, b"first", Some(None))?;
        assert!(write(&p, b"new", Some(None)).is_err());
        assert!(write(&p, b"new", Some(Some(b"stale"))).is_err());
        assert_eq!(fs::read(&p)?, b"first");
        write(&p, b"saved", Some(Some(b"first")))?;
        Ok(())
    }
}
