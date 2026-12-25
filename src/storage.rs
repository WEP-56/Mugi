use crate::{
    theme::ThemeMode,
    workspace::{Space, SpaceData, ToolbarMode, Workspace},
};
use anyhow::{Context, Result, ensure};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, path::PathBuf};

#[derive(Serialize, Deserialize)]
struct Index {
    spaces: Vec<String>,
    current: String,
    theme: ThemeMode,
    toolbar_mode: ToolbarMode,
    next_seq: u64,
}

pub fn root() -> Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA unavailable")?)
            .join("Mugi"),
    )
}

// Keep the old unpartitioned mugi.sqlite3 and settings.toml untouched.
pub struct Store {
    root: PathBuf,
    last: HashMap<String, Vec<u8>>,
    index: String,
}
impl Store {
    fn path(&self, id: &str) -> Result<PathBuf> {
        ensure!(
            id.starts_with("space-") && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'),
            "invalid space id"
        );
        Ok(self.root.join("spaces").join(id).join("state.sqlite3"))
    }
    pub fn open(root: PathBuf) -> Result<(Self, Workspace)> {
        fs::create_dir_all(&root)?;
        let path = root.join("spaces.toml");
        let mut store = Self {
            root,
            index: String::new(),
            last: HashMap::new(),
        };
        if !path.try_exists()? {
            let w = Workspace::initial();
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
            spaces: vec![],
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
            let (space, mut data, seq): (Space, SpaceData, u64) = serde_json::from_slice(&raw)?;
            ensure!(
                space.id == id && !w.data.contains_key(&id),
                "space mismatch"
            );
            w.next_seq = w.next_seq.max(seq);
            w.spaces.push(space);
            data.initialize_favorites(&id);
            w.data.insert(id.clone(), data);
            store.last.insert(id, raw);
        }
        Ok((store, w))
    }
    pub fn save(&mut self, w: &Workspace) -> Result<()> {
        let index = toml::to_string(&Index {
            spaces: w.spaces.iter().map(|s| s.id.clone()).collect(),
            current: w.current.clone(),
            theme: w.theme,
            toolbar_mode: w.toolbar_mode,
            next_seq: w.next_seq,
        })?;
        for space in &w.spaces {
            let id = &space.id;
            let raw = serde_json::to_vec(&(space, &w.data[id], w.next_seq))?;
            if self.last.get(id) == Some(&raw) {
                continue;
            }
            let path = self.path(id)?;
            fs::create_dir_all(path.parent().unwrap())?;
            let db = Connection::open(path)?;
            db.execute_batch("CREATE TABLE IF NOT EXISTS session(id INTEGER PRIMARY KEY CHECK(id=1),body BLOB NOT NULL)")?;
            db.execute("INSERT OR REPLACE INTO session VALUES (1,?1)", [&raw])?;
            self.last.insert(id.clone(), raw);
        }
        if self.index != index {
            let tmp = self.root.join("spaces.toml.tmp");
            fs::write(&tmp, &index)?;
            fs::rename(tmp, self.root.join("spaces.toml"))?;
            self.index = index;
        }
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
        let b = w.create_space("B".into(), SpaceIcon::Box);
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
        w.close_tabs(&[tab]);
        w.current = b.clone();
        db.save(&w)?;
        let (_, mut w) = Store::open(root.clone())?;
        assert_eq!(w.current, b);
        assert_eq!(w.find_bookmark_by_url(url).unwrap().title, "B");
        assert!(w.archive.is_empty());
        w.current = a;
        assert_eq!(w.find_bookmark_by_url(url).unwrap().title, "A");
        assert_eq!(w.archive.len(), 1);
        assert!(db.path("../bad").is_err());
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
