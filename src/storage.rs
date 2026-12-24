use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::{fs, path::{Path, PathBuf}};

use crate::browser::{Bookmark, Space, TabRecord};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub sidebar_open: bool,
    pub active_space: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: "dark".into(), sidebar_open: true, active_space: "work".into() }
    }
}

pub struct Database {
    conn: Connection,
    pub directory: PathBuf,
    settings_path: PathBuf,
}

pub fn data_directory() -> Result<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .context("LOCALAPPDATA is not available")?;
    Ok(root.join("Mugi"))
}

impl Database {
    pub fn open(directory: PathBuf) -> Result<(Self, Settings, Vec<Space>, Vec<TabRecord>, Vec<Bookmark>, Vec<TabRecord>)> {
        fs::create_dir_all(&directory).with_context(|| format!("create {}", directory.display()))?;
        let path = directory.join("mugi.sqlite3");
        let conn = Connection::open(&path).with_context(|| format!("open {}", path.display()))?;
        conn.busy_timeout(std::time::Duration::from_secs(3))?;
        conn.execute_batch("PRAGMA foreign_keys=ON;
            CREATE TABLE IF NOT EXISTS spaces (
                id TEXT PRIMARY KEY, name TEXT NOT NULL, glyph TEXT NOT NULL, position INTEGER NOT NULL,
                active_tab TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE IF NOT EXISTS tabs (
                id TEXT PRIMARY KEY, space_id TEXT NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
                url TEXT NOT NULL, title TEXT NOT NULL, pinned INTEGER NOT NULL, position INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS tabs_by_space ON tabs(space_id, pinned, position);
            CREATE TABLE IF NOT EXISTS bookmarks (
                id INTEGER PRIMARY KEY, title TEXT NOT NULL, url TEXT NOT NULL UNIQUE, position INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS recently_closed (
                id INTEGER PRIMARY KEY, tab_id TEXT NOT NULL, space_id TEXT NOT NULL,
                url TEXT NOT NULL, title TEXT NOT NULL, pinned INTEGER NOT NULL, position INTEGER NOT NULL,
                closed_at INTEGER NOT NULL
            );");

        let settings_path = directory.join("settings.toml");
        let mut settings = if settings_path.exists() {
            let text = fs::read_to_string(&settings_path).context("read settings.toml")?;
            toml::from_str(&text).context("parse settings.toml")?
        } else { Settings::default() };

        let count: i64 = conn.query_row("SELECT COUNT(*) FROM spaces", [], |row| row.get(0))?;
        if count == 0 {
            let (spaces, tabs, bookmarks) = default_data();
            let db = Self { conn, directory, settings_path };
            db.save(&spaces, &tabs, &bookmarks, &[])?;
            settings.active_space = "work".into();
            db.save_settings(&settings)?;
            return Ok((db, settings, spaces, tabs, bookmarks, Vec::new()));
        }

        let mut spaces = Vec::new();
        {
            let mut query = conn.prepare("SELECT id,name,glyph,active_tab FROM spaces ORDER BY position")?;
            let rows = query.query_map([], |row| Ok(Space {
                id: row.get(0)?, name: row.get(1)?, glyph: row.get(2)?, active: row.get(3)?,
                pinned: Vec::new(), today: Vec::new(),
            }))?;
            for row in rows { spaces.push(row?); }
        }
        let mut tabs = Vec::new();
        {
            let mut query = conn.prepare("SELECT id,space_id,url,title,pinned FROM tabs ORDER BY space_id,pinned DESC,position")?;
            let rows = query.query_map([], |row| Ok(TabRecord {
                id: row.get(0)?, space_id: row.get(1)?, url: row.get(2)?, title: row.get(3)?, pinned: row.get::<_,i64>(4)? != 0,
                host: None,
            }))?;
            for row in rows { tabs.push(row?); }
        }
        for space in &mut spaces {
            space.pinned = tabs.iter().filter(|tab| tab.space_id == space.id && tab.pinned).map(|tab| tab.id.clone()).collect();
            space.today = tabs.iter().filter(|tab| tab.space_id == space.id && !tab.pinned).map(|tab| tab.id.clone()).collect();
            if !space.pinned.iter().chain(&space.today).any(|id| id == &space.active) {
                space.active = space.today.first().or(space.pinned.first()).cloned().unwrap_or_default();
            }
        }
        let bookmarks = {
            let mut query = conn.prepare("SELECT id,title,url FROM bookmarks ORDER BY position")?;
            let rows = query.query_map([], |row| Ok(Bookmark {
                id: row.get(0)?, title: row.get(1)?, url: row.get(2)?,
            }))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        let archive = {
            let mut query = conn.prepare("SELECT tab_id,space_id,url,title,pinned FROM recently_closed ORDER BY closed_at DESC,id DESC LIMIT 30")?;
            let rows = query.query_map([], |row| Ok(TabRecord {
                id: row.get(0)?, space_id: row.get(1)?, url: row.get(2)?, title: row.get(3)?, pinned: row.get::<_,i64>(4)? != 0,
                host: None,
            }))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };

        if !spaces.iter().any(|space| space.id == settings.active_space) {
            settings.active_space = spaces.first().map(|space| space.id.clone()).unwrap_or_else(|| "work".into());
        }
        let db = Self { conn, directory, settings_path };
        Ok((db, settings, spaces, tabs, bookmarks, archive))
    }

    pub fn save(&self, spaces: &[Space], tabs: &[TabRecord], bookmarks: &[Bookmark], archive: &[TabRecord]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM tabs", [])?;
        tx.execute("DELETE FROM spaces", [])?;
        for (position, space) in spaces.iter().enumerate() {
            tx.execute("INSERT INTO spaces(id,name,glyph,position,active_tab) VALUES(?1,?2,?3,?4,?5)",
                params![space.id, space.name, space.glyph, position as i64, space.active])?;
        }
        for space in spaces {
            for (pinned, ids) in [(true, &space.pinned), (false, &space.today)] {
                for (position, id) in ids.iter().enumerate() {
                    if let Some(tab) = tabs.iter().find(|tab| &tab.id == id) {
                        tx.execute("INSERT INTO tabs(id,space_id,url,title,pinned,position) VALUES(?1,?2,?3,?4,?5,?6)",
                            params![tab.id, space.id, tab.url, tab.title, pinned as i64, position as i64])?;
                    }
                }
            }
        }
        tx.execute("DELETE FROM bookmarks", [])?;
        for (position, bookmark) in bookmarks.iter().enumerate() {
            tx.execute("INSERT INTO bookmarks(id,title,url,position) VALUES(?1,?2,?3,?4)",
                params![bookmark.id, bookmark.title, bookmark.url, position as i64])?;
        }
        tx.execute("DELETE FROM recently_closed", [])?;
        for (position, tab) in archive.iter().take(30).enumerate() {
            tx.execute("INSERT INTO recently_closed(tab_id,space_id,url,title,pinned,position,closed_at) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![tab.id, tab.space_id, tab.url, tab.title, tab.pinned as i64, position as i64, (30 - position) as i64])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let text = toml::to_string_pretty(settings)?;
        let temporary = self.settings_path.with_extension("toml.tmp");
        fs::write(&temporary, text)?;
        if self.settings_path.exists() { fs::remove_file(&self.settings_path)?; }
        fs::rename(temporary, &self.settings_path)?;
        Ok(())
    }

    pub fn asset_directory(&self) -> &Path { &self.directory }
}

pub fn default_data() -> (Vec<Space>, Vec<TabRecord>, Vec<Bookmark>) {
    let spaces = vec![
        Space { id: "personal".into(), name: "个人空间".into(), glyph: "⌂".into(), pinned: vec!["pinterest".into(), "medium".into()], today: vec!["personal-unsplash".into(), "notion".into()], active: "personal-unsplash".into() },
        Space { id: "work".into(), name: "工作空间".into(), glyph: "▣".into(), pinned: vec!["github".into(), "linear".into()], today: vec!["newtab".into(), "awwwards".into(), "forma".into(), "unsplash".into(), "wikipedia".into()], active: "newtab".into() },
        Space { id: "explore".into(), name: "探索".into(), glyph: "◉".into(), pinned: vec!["dribbble".into(), "framer".into()], today: vec!["arena".into(), "explore-awwwards".into()], active: "arena".into() },
    ];
    let seeds = [
        ("pinterest", "personal", "Pinterest", "https://www.pinterest.com/", true),
        ("medium", "personal", "Medium", "https://medium.com/", true),
        ("personal-unsplash", "personal", "Unsplash", "https://unsplash.com/", false),
        ("notion", "personal", "Notion", "https://www.notion.so/", false),
        ("github", "work", "GitHub · Mugi", "https://github.com/", true),
        ("linear", "work", "Linear", "https://linear.app/", true),
        ("newtab", "work", "新建标签页", "mugi://newtab/", false),
        ("awwwards", "work", "Awwwards", "https://www.awwwards.com/", false),
        ("forma", "work", "Forma® Studio", "https://forma.studio/", false),
        ("unsplash", "work", "Unsplash", "https://unsplash.com/", false),
        ("wikipedia", "work", "维基百科", "https://zh.wikipedia.org/wiki/安藤忠雄", false),
        ("dribbble", "explore", "Dribbble", "https://dribbble.com/", true),
        ("framer", "explore", "Framer", "https://www.framer.com/", true),
        ("arena", "explore", "Are.na", "https://www.are.na/", false),
        ("explore-awwwards", "explore", "Awwwards", "https://www.awwwards.com/", false),
    ];
    let tabs = seeds.into_iter().map(|(id, space_id, title, url, pinned)| TabRecord {
        id: id.into(), space_id: space_id.into(), url: url.into(), title: title.into(), pinned, host: None,
    }).collect();
    let bookmarks = [
        ("GitHub", "https://github.com/"),
        ("ChatGPT", "https://chatgpt.com/"),
        ("Figma", "https://www.figma.com/"),
        ("Gmail", "https://mail.google.com/"),
    ].into_iter().enumerate().map(|(id,(title,url))| Bookmark { id: id as i64 + 1, title: title.into(), url: url.into() }).collect();
    (spaces, tabs, bookmarks)
}
