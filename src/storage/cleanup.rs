//! Only an explicit, committed Space deletion can retire a profile. Do not
//! discover "orphans" by scanning a directory that may contain user files.
use super::*;
use std::{io, os::windows::fs::MetadataExt, path::Path, thread, time::Duration};

#[derive(Default)]
pub(super) struct Queue(HashMap<String, thread::JoinHandle<()>>);

pub(super) fn pending(root: &Path, w: &Workspace) -> BTreeSet<String> {
    w.removed_spaces
        .iter()
        .filter(|id| {
            if w.spaces.iter().any(|s| s.id.eq_ignore_ascii_case(id)) {
                return false;
            }
            let Ok(path) = space_dir(root, id) else {
                return false;
            };
            owned_paths(&path)
                .iter()
                .any(|p| p.try_exists().unwrap_or(true))
        })
        .cloned()
        .collect()
}

fn owned_paths(path: &Path) -> [PathBuf; 9] {
    [
        "webview",
        "state.sqlite3-wal",
        "state.sqlite3-shm",
        "state.sqlite3-journal",
        "state.sqlite3",
        "passwords.sqlite3-wal",
        "passwords.sqlite3-shm",
        "passwords.sqlite3-journal",
        "passwords.sqlite3",
    ]
    .map(|s| path.join(s))
}

fn remove_profile(root: &Path, id: &str) -> Result<()> {
    let path = space_dir(root, id)?;
    // A junction at any of these levels could redirect cleanup elsewhere.
    for dir in [&root.join("spaces"), &path, &path.join("webview")] {
        match fs::symlink_metadata(dir) {
            Ok(m) => ensure!(
                m.is_dir() && m.file_attributes() & 0x400 == 0,
                "unexpected profile directory"
            ),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    // Delete only WebView's own directory and the state database. A custom
    // downloads folder or an unknown file beside them is left untouched.
    for (i, entry) in owned_paths(&path).iter().enumerate() {
        let result = if i == 0 {
            fs::remove_dir_all(entry)
        } else {
            fs::remove_file(entry)
        };
        if let Err(e) = result
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(e.into());
        }
    }
    let _ = fs::remove_dir(path); // only succeeds if empty
    Ok(())
}

impl Queue {
    pub(super) fn schedule(&mut self, root: &Path, w: &Workspace) {
        for id in pending(root, w) {
            if self.0.contains_key(&id) {
                continue;
            }
            let root = root.to_owned();
            let target = id.clone();
            let job = thread::Builder::new()
                .name("mugi-remove-space".into())
                .spawn(move || {
                    // Controller.Close is asynchronous. WebView2 child processes
                    // can retain open handles after the last tab has disappeared.
                    for millis in [0, 100, 250, 500, 1000, 2000] {
                        thread::sleep(Duration::from_millis(millis));
                        let current = fs::read_to_string(root.join("spaces.toml"))
                            .ok()
                            .and_then(|s| toml::from_str::<Index>(&s).ok());
                        if !current.is_some_and(|i| {
                            i.removed_spaces.contains(&target)
                                && !i.spaces.iter().any(|s| s.eq_ignore_ascii_case(&target))
                        }) {
                            return;
                        }
                        if remove_profile(&root, &target).is_ok() {
                            return;
                        }
                    }
                    tracing::warn!("Space data still in use. Will retry on next start");
                });
            if let Ok(job) = job {
                self.0.insert(id, job);
            }
        }
    }
}
impl Drop for Queue {
    fn drop(&mut self) {
        for (_, job) in self.0.drain() {
            let _ = job.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::SpaceIcon;
    #[test]
    fn removal_waits_for_index_and_does_not_scan_or_delete_downloads() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let (mut db, mut w) = Store::open(root.into())?;
        let keep = w.current.clone();
        let id = w.create_space("Temp".into(), SpaceIcon::Home);
        db.save(&w)?;
        let dir = space_dir(root, &id)?;
        let profile = dir.join("webview");
        fs::create_dir(&profile)?;
        fs::write(dir.join("passwords.sqlite3"), b"test")?;
        fs::write(profile.join("test"), b"data")?;
        let file = dir.join("download.txt");
        fs::write(&file, b"user file")?;
        let other = space_dir(root, "space-unlisted")?.join("webview");
        fs::create_dir_all(&other)?;
        w.remove_current_space();
        w.removed_spaces
            .extend([keep.to_ascii_uppercase(), "space-../outside".into()]);
        assert_eq!(pending(root, &w), BTreeSet::from([id.clone()]));
        let obstacle = root.join("spaces.toml.tmp");
        fs::create_dir(&obstacle)?;
        assert!(db.save(&w).is_err());
        assert!(profile.exists() && db.path(&id)?.exists());
        fs::remove_dir(obstacle)?;
        db.save(&w)?;
        drop(db);
        assert!(
            !profile.exists()
                && !dir.join("state.sqlite3").exists()
                && !dir.join("passwords.sqlite3").exists()
        );
        assert_eq!(fs::read(&file)?, b"user file");
        assert!(other.exists());
        let (_, w) = Store::open(root.into())?;
        assert_eq!(w.current, keep);
        Ok(())
    }
    #[test]
    fn retries_locked_profile_and_pending_deletions_on_restart() -> Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let (mut db, mut w) = Store::open(root.into())?;
        let id = w.create_space("Temp".into(), SpaceIcon::Home);
        db.save(&w)?;
        let dir = space_dir(root, &id)?;
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(db.path(&id)?)?;
        w.remove_current_space();
        db.save(&w)?;
        thread::sleep(Duration::from_millis(120));
        assert!(dir.exists());
        drop(lock);
        drop(db);
        assert!(!dir.exists());
        fs::create_dir_all(dir.join("webview"))?;
        drop(Store::open(root.into())?);
        assert!(!dir.exists());
        Ok(())
    }
}
