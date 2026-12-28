use crate::{
    theme::ThemeMode,
    workspace::{Space, SpaceData, ToolbarMode, Workspace},
};
use anyhow::{Context, Result, ensure};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    path::PathBuf,
};
mod cleanup;

#[derive(Serialize, Deserialize)]
struct Index {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    removed_spaces: BTreeSet<String>,
    #[serde(default)]
    preferences: crate::workspace::Preferences,
    spaces: Vec<String>,
    current: String,
    theme: ThemeMode,
    toolbar_mode: ToolbarMode,
    next_seq: u64,
}

// GPUI chooses its swap chain before opening the first window.
pub static FRAME_COMPOSITION: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| root().is_ok_and(|dir| frame_composition_at(&dir)));

fn frame_composition_at(dir: &std::path::Path) -> bool {
    fs::read_to_string(dir.join("spaces.toml"))
        .ok()
        .and_then(|s| toml::from_str::<Index>(&s).ok())
        .is_some_and(|i| i.preferences.frosted_frame)
}

pub fn needs_setup() -> bool {
    let Ok(dir) = root() else { return false };
    let path = dir.join("spaces.toml");
    !path.exists()
        || fs::read_to_string(path)
            .ok()
            .and_then(|s| toml::from_str::<Index>(&s).ok())
            .is_some_and(|i| i.preferences.onboarding)
}
pub fn root() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    if exe.with_file_name("Mugi.portable").try_exists()? {
        return Ok(exe.with_file_name("Data"));
    }
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA unavailable")?)
            .join("Mugi"),
    )
}

// Keep the old unpartitioned mugi.sqlite3 and settings.toml untouched.
pub struct Store {
    cleanup: cleanup::Queue,
    root: PathBuf,
    last: HashMap<String, Vec<u8>>,
    icons: HashMap<String, crate::favicons::SavedIcons>,
    index: String,
}
pub fn space_dir(root: &std::path::Path, id: &str) -> Result<PathBuf> {
    ensure!(
        id.starts_with("space-") && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'),
        "invalid space id"
    );
    Ok(root.join("spaces").join(id))
}
// Never offer to save a user's file among the databases and disposable
// WebView files. Resolve directory links and Windows path casing as well.
pub fn is_profile_path(dir: &std::path::Path) -> bool {
    let Ok(root) = root() else {
        return true;
    };
    let spaces = root.join("spaces");
    let spaces = spaces.canonicalize().unwrap_or(spaces);
    let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_owned());
    dir.ancestors()
        .any(|d| d.as_os_str().eq_ignore_ascii_case(spaces.as_os_str()))
}
impl Store {
    fn path(&self, id: &str) -> Result<PathBuf> {
        Ok(space_dir(&self.root, id)?.join("state.sqlite3"))
    }
    pub fn open(root: PathBuf) -> Result<(Self, Workspace)> {
        fs::create_dir_all(&root)?;
        let path = root.join("spaces.toml");
        let mut store = Self {
            cleanup: Default::default(),
            root,
            index: String::new(),
            last: HashMap::new(),
            icons: HashMap::new(),
        };
        if !path.try_exists()? {
            let mut w = Workspace::initial();
            w.preferences.onboarding = true;
            store.save(&w)?;
            return Ok((store, w));
        }
        store.index = fs::read_to_string(path)?;
        let index: Index = toml::from_str(&store.index)?;
        ensure!(
            index.spaces.contains(&index.current),
            "active space missing"
        );
        let mut w = Workspace {
            removed_spaces: index.removed_spaces,
            preferences: index.preferences,
            spaces: vec![],
            private_tabs: None,
            current: index.current,
            theme: index.theme,
            toolbar_mode: index.toolbar_mode,
            next_seq: index.next_seq,
            data: HashMap::new(),
        };
        for id in index.spaces {
            let db = Connection::open_with_flags(
                store.path(&id)?,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            let raw: Vec<u8> =
                db.query_row("SELECT body FROM session WHERE id=1", [], |r| r.get(0))?;
            let (mut space, mut data, seq): (Space, SpaceData, u64) = serde_json::from_slice(&raw)?;
            ensure!(
                space.id == id && !w.data.contains_key(&id),
                "space mismatch"
            );
            w.next_seq = w.next_seq.max(seq);
            if let Some((a, b)) = space.layout.legacy_pair.take() {
                space.layout.join(&a, &b, crate::split::Edge::Right);
            }
            space.layout.prune(|id| data.tabs.contains_key(id));
            let active = space.layout.active.clone();
            if let Some(g) = space.layout.current_mut() {
                g.focus = active;
            }
            w.spaces.push(space);
            for download in &mut data.downloads {
                if download.active() {
                    download.status = crate::activity::Status::Interrupted;
                }
            }
            data.initialize_favorites(&id);
            store.icons.insert(id.clone(), data.icons.read(&db)?);
            w.data.insert(id.clone(), data);
            store.last.insert(id, raw);
        }
        w.apply_sleep_preferences();
        store.cleanup.schedule(&store.root, &w);
        Ok((store, w))
    }
    pub fn icon_backfill_jobs(&self, w: &Workspace) -> Vec<(String, PathBuf, Vec<String>)> {
        w.spaces
            .iter()
            .filter_map(|space| {
                let path = self
                    .path(&space.id)
                    .ok()?
                    .with_file_name("webview")
                    .join("EBWebView/Default/Favicons");
                let hosts = w.data[&space.id].missing_icons();
                (!hosts.is_empty()).then(|| (space.id.clone(), path, hosts))
            })
            .collect()
    }
    pub fn save(&mut self, w: &Workspace) -> Result<()> {
        ensure!(!w.is_private(), "private windows cannot be saved");
        let index = toml::to_string(&Index {
            removed_spaces: cleanup::pending(&self.root, w),
            preferences: w.preferences.clone(),
            spaces: w.spaces.iter().map(|s| s.id.clone()).collect(),
            current: w.current.clone(),
            theme: w.theme,
            toolbar_mode: w.toolbar_mode,
            next_seq: w.next_seq,
        })?;
        for space in &w.spaces {
            let id = &space.id;
            let raw = serde_json::to_vec(&(space, &w.data[id], w.next_seq))?;
            let icons = w.data[id].saved_icons();
            let empty = crate::favicons::SavedIcons::new();
            let prior = self.icons.get(id).unwrap_or(&empty);
            if self.last.get(id) == Some(&raw) && *prior == icons {
                continue;
            }
            let path = self.path(id)?;
            fs::create_dir_all(path.parent().unwrap())?;
            let mut connection = Connection::open(path)?;
            let db = connection.transaction()?;
            db.execute_batch("CREATE TABLE IF NOT EXISTS session(id INTEGER PRIMARY KEY CHECK(id=1),body BLOB NOT NULL)")?;
            db.execute("INSERT OR REPLACE INTO session VALUES (1,?1)", [&raw])?;
            w.data[id].icons.sync(&db, prior, &icons)?;
            db.commit()?;
            self.icons.insert(id.clone(), icons);
            self.last.insert(id.clone(), raw);
        }
        if self.index != index {
            let tmp = self.root.join("spaces.toml.tmp");
            fs::write(&tmp, &index)?;
            fs::rename(tmp, self.root.join("spaces.toml"))?;
            self.index = index;
            // The new list and its cleanup requests have been published together.
            self.cleanup.schedule(&self.root, w);
        }
        self.icons.retain(|id, _| w.data.contains_key(id));
        self.last.retain(|id, _| w.data.contains_key(id));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{Placement, SpaceIcon};
    #[test]
    fn favorite_defaults_are_per_space_and_seeded_once() -> Result<()> {
        let mut w = Workspace::initial();
        let first = w.current.clone();
        assert_eq!(
            w.favorites
                .iter()
                .map(|f| f.title.as_str())
                .collect::<Vec<_>>(),
            ["GitHub", "ChatGPT", "Figma", "Gmail"]
        );
        let mut old = serde_json::to_value(&*w)?;
        old.as_object_mut().unwrap().remove("favorites_initialized");
        old["favorites"] = serde_json::json!([]);
        let mut migrated: SpaceData = serde_json::from_value(old.clone())?;
        migrated.initialize_favorites(&first);
        assert_eq!(migrated.favorites.len(), 4);
        migrated.favorites.clear();
        let mut reloaded: SpaceData = serde_json::from_slice(&serde_json::to_vec(&migrated)?)?;
        reloaded.initialize_favorites(&first);
        assert!(reloaded.favorites.is_empty());
        old["favorites"] =
            serde_json::json!([{"id":"custom","title":"Mine","url":"https://example.org/"}]);
        let mut custom: SpaceData = serde_json::from_value(old)?;
        custom.initialize_favorites(&first);
        assert_eq!(custom.favorites.len(), 1);
        assert_eq!(custom.favorites[0].id, "custom");
        w.favorites.clear();
        w.create_space("B".into(), SpaceIcon::Box);
        assert_eq!(w.favorites.len(), 4);
        assert!(w.data[&first].favorites.is_empty());
        Ok(())
    }

    #[test]
    fn icons_follow_bookmarks_across_restarts() -> Result<()> {
        let root = std::env::temp_dir().join(format!(
            "mugi-icons-{}-{}",
            std::process::id(),
            crate::workspace::now_ms()
        ));
        let (mut store, mut w) = Store::open(root.clone())?;
        let a = w.current.clone();
        let png = |size: u32| {
            let mut data = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
            data.extend(size.to_be_bytes());
            data.extend(size.to_be_bytes());
            std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, data))
        };
        let url = "https://example.org/path";
        w.remember_icon(url, png(16));
        w.remember_icon("https://example.org:444/", png(24));
        let folder = w.create_bookmark_folder("nested".into(), "bm-root");
        w.add_bookmark_item("A".into(), "https://EXAMPLE.org/other".into(), &folder);
        let b = w.create_space("B".into(), SpaceIcon::Box);
        assert!(w.icons.get(url).is_none());
        w.favorites[0].url = url.into();
        store.save(&w)?;
        w.remember_icon(url, png(32));
        store.save(&w)?;
        let (mut store, mut w) = Store::open(root.clone())?;
        assert_eq!(w.data[&b].icons.get(url), Some(png(32)));
        assert_eq!(w.data[&a].icons.get(url), Some(png(16)));
        assert!(w.data[&a].icons.get("https://example.org:444/").is_none());
        w.favorites.clear();
        store.save(&w)?;
        let (_, w) = Store::open(root.clone())?;
        assert!(w.icons.get(url).is_none());
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn restart_interrupts_only_unfinished_downloads() -> Result<()> {
        use crate::activity::{Download, Status::*};
        let root = std::env::temp_dir().join(format!(
            "mugi-downloads-{}-{}",
            std::process::id(),
            crate::workspace::now_ms()
        ));
        let (mut db, mut w) = Store::open(root.clone())?;
        let first = w.current.clone();
        for status in [Running, Paused, Cancelled, Done] {
            w.downloads.push(Download {
                id: format!("{status:?}"),
                status,
                path: "file.txt".into(),
                url: "https://example.org/file".into(),
                bytes: 12,
                total: 12,
                started: 1,
            });
        }
        w.create_space("B".into(), SpaceIcon::Box);
        db.save(&w)?;
        let (_, mut w) = Store::open(root.clone())?;
        assert!(w.downloads.is_empty());
        w.current = first;
        assert_eq!(
            w.downloads.iter().map(|d| d.status).collect::<Vec<_>>(),
            [Interrupted, Interrupted, Cancelled, Done]
        );
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn web_password_preference_is_per_space() -> Result<()> {
        let root = std::env::temp_dir().join(format!(
            "mugi-logins-{}-{}",
            std::process::id(),
            crate::workspace::now_ms()
        ));
        let (mut store, mut w) = Store::open(root.clone())?;
        let first = w.current.clone();
        assert!(!w.disable_web_passwords);
        w.disable_web_passwords = true;
        w.create_space("B".into(), SpaceIcon::Box);
        store.save(&w)?;
        let (_, w) = Store::open(root.clone())?;
        assert!(!w.disable_web_passwords);
        assert!(w.data[&first].disable_web_passwords);
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn sidebar_preferences_are_independent_and_persist() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut store, mut w) = Store::open(dir.path().into())?;
        assert!(!w.preferences.hide_media_strip && !w.preferences.hide_download_strip);
        assert!(!frame_composition_at(dir.path()));
        w.preferences.frosted_frame = true;
        w.preferences.hide_media_strip = true;
        store.save(&w)?;
        let (_, mut w) = Store::open(dir.path().into())?;
        assert!(w.preferences.hide_media_strip && !w.preferences.hide_download_strip);
        assert!(w.preferences.frosted_frame && frame_composition_at(dir.path()));
        w.preferences.frosted_frame = false;
        w.preferences.hide_media_strip = false;
        w.preferences.hide_download_strip = true;
        store.save(&w)?;
        let (_, w) = Store::open(dir.path().into())?;
        assert!(!w.preferences.hide_media_strip && w.preferences.hide_download_strip);
        assert!(!frame_composition_at(dir.path()));
        Ok(())
    }

    #[test]
    fn appearance_migrates_legacy_preferences() -> Result<()> {
        use crate::workspace::{Preferences, WebColorMode};
        for (old, mode) in [
            (true, WebColorMode::Native),
            (false, WebColorMode::ForceDark),
        ] {
            let mut raw = serde_json::to_value(Preferences::default())?;
            raw.as_object_mut().unwrap().remove("web_color_mode");
            raw.as_object_mut().unwrap().remove("frosted_frame");
            raw["native_colors_only"] = old.into();
            let prefs: Preferences = serde_json::from_value(raw)?;
            assert!(!prefs.frosted_frame);
            assert_eq!(prefs.web_color_mode, mode);
            let saved: Preferences = serde_json::from_slice(&serde_json::to_vec(&prefs)?)?;
            assert_eq!(saved.web_color_mode, mode);
        }
        Ok(())
    }

    #[test]
    fn appearance_with_space_specific_exceptions() -> Result<()> {
        let root = std::env::temp_dir().join(format!(
            "mugi-colors-{}-{}",
            std::process::id(),
            crate::workspace::now_ms()
        ));
        let (mut store, mut w) = Store::open(root.clone())?;
        let first = w.current.clone();
        let url = "https://EXAMPLE.org/article";
        assert!(w.web_colors(&w, url).adaptive);
        w.dark_exceptions.insert("example.org".into());
        assert!(
            w.web_colors(&w, url).scheme == Some(ThemeMode::Dark)
                && !w.web_colors(&w, url).adaptive
        );
        assert!(w.web_colors(&w, "https://sub.example.org").adaptive);
        w.create_space("B".into(), SpaceIcon::Box);
        store.save(&w)?;
        let (_, mut w) = Store::open(root.clone())?;
        assert!(w.web_colors(&w, url).adaptive);
        assert!(!w.web_colors(&w.data[&first], url).adaptive);
        use crate::workspace::WebColorMode;
        w.preferences.web_color_mode = WebColorMode::Native;
        assert_eq!(w.web_colors(&w, url).scheme, None);
        assert!(!w.web_colors(&w, url).adaptive);
        w.preferences.web_color_mode = WebColorMode::Follow;
        assert!(
            w.web_colors(&w, url).scheme == Some(ThemeMode::Dark)
                && !w.web_colors(&w, url).adaptive
        );
        w.theme = ThemeMode::Light;
        w.preferences.web_color_mode = WebColorMode::ForceDark;
        assert_eq!(w.web_colors(&w, url).scheme, Some(ThemeMode::Dark));
        assert!(w.web_colors(&w, url).adaptive);
        w.preferences.web_color_mode = WebColorMode::Follow;
        assert!(
            w.web_colors(&w, url).scheme == Some(ThemeMode::Light)
                && !w.web_colors(&w, url).adaptive
        );
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn independent_spaces_survive_restart() -> Result<()> {
        let root = std::env::temp_dir().join(format!(
            "mugi-store-{}-{}",
            std::process::id(),
            crate::workspace::now_ms()
        ));
        let (mut db, mut w) = Store::open(root.clone())?;
        let a = w.current.clone();
        let url = "https://example.org/";
        let tab = w.open_tab(url.into(), "today", false, None);
        w.add_bookmark_item("A".into(), url.into(), "bm-root");
        w.record_visit(url.into(), "A".into());
        let b = w.create_space("B".into(), SpaceIcon::Box);
        assert!(w.visits.is_empty());
        w.record_visit(url.into(), "B".into());
        w.current_space_mut().color = Some(0x3578dc);
        w.move_space(&b, -1);
        w.move_space(&b, -1);
        assert!(w.tabs.is_empty() && w.bookmarks.is_empty());
        w.add_bookmark_item("B".into(), url.into(), "bm-root");
        w.current = a.clone();
        w.move_item(
            &tab,
            Placement {
                list: "today".into(),
                index: None,
                space_id: Some(b.clone()),
            },
        );
        assert_eq!(w.current_tab_ids(), vec![tab.clone()]);
        w.tabs.get_mut(&tab).unwrap().muted = true;
        w.close_tabs(&[tab]);
        w.current = b.clone();
        db.save(&w)?;
        let (_, mut w) = Store::open(root.clone())?;
        assert_eq!(w.current, b);
        assert_eq!(w.spaces[0].id, b);
        assert_eq!(w.spaces[0].color, Some(0x3578dc));
        assert_eq!(w.visits[0].title, "B");
        assert_eq!(w.find_bookmark_by_url(url).unwrap().title, "B");
        assert!(w.archive.is_empty());
        w.current = a;
        assert_eq!(w.find_bookmark_by_url(url).unwrap().title, "A");
        assert_eq!(w.archive.len(), 1);
        assert!(w.archive[0].tab.muted);
        assert_eq!(w.visits[0].title, "A");
        assert!(db.path("../bad").is_err());
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
