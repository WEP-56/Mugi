//! Adapted from Ternlet 3ca7e96 favicon_cache.rs (MIT, docs/LICENSE-ternlet.txt).
//! Only bookmarked hosts persist. The SQLite file belongs to one space.
use crate::workspace::{BookmarkNode, SpaceData};
use gpui::{Image, ImageFormat};
use rusqlite::{Connection, Transaction};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

pub type SavedIcons = HashMap<String, u64>;
#[derive(Clone, Debug, Default)]
pub struct Icons(Arc<HashMap<String, Arc<Image>>>);

impl PartialEq for Icons {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

fn key(raw: &str) -> Option<String> {
    let url = url::Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    Some(url[url::Position::BeforeHost..url::Position::AfterPort].to_owned())
}

fn collect(nodes: &[BookmarkNode], keys: &mut HashSet<String>) {
    for node in nodes {
        match node {
            BookmarkNode::Link(item) => keys.extend(key(&item.url)),
            BookmarkNode::Folder(folder) => collect(&folder.children, keys),
        }
    }
}

impl SpaceData {
    fn bookmarked_hosts(&self) -> HashSet<String> {
        let mut keys = self.favorites.iter().filter_map(|b| key(&b.url)).collect();
        collect(&self.bookmarks, &mut keys);
        keys
    }
    pub fn remember_icon(&mut self, url: &str, image: Arc<Image>) {
        let Some(host) = key(url) else {
            return;
        };
        if self
            .icons
            .0
            .get(&host)
            .is_some_and(|old| old.id() == image.id())
        {
            return;
        }
        // Bound non-bookmarked images even during a long browsing session.
        if self.icons.0.len() >= 256 && !self.icons.0.contains_key(&host) {
            let keep = self.bookmarked_hosts();
            if self.icons.0.len() >= keep.len() + 256 {
                Arc::make_mut(&mut self.icons.0).retain(|k, _| keep.contains(k));
            }
        }
        Arc::make_mut(&mut self.icons.0).insert(host, image);
    }
    pub fn missing_icons(&self) -> Vec<String> {
        self.bookmarked_hosts()
            .into_iter()
            .filter(|host| !self.icons.0.contains_key(host))
            .collect()
    }
    pub fn saved_icons(&self) -> SavedIcons {
        if self.icons.0.is_empty() {
            return SavedIcons::new();
        }
        self.bookmarked_hosts()
            .into_iter()
            .filter_map(|host| {
                let id = self.icons.0.get(&host)?.id();
                Some((host, id))
            })
            .collect()
    }
}

impl Icons {
    pub fn get(&self, url: &str) -> Option<Arc<Image>> {
        if self.0.is_empty() {
            return None;
        }
        self.0.get(&key(url)?).cloned()
    }
    pub fn read(&mut self, db: &Connection) -> rusqlite::Result<SavedIcons> {
        let mut saved = SavedIcons::new();
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='favicons')",
            [],
            |r| r.get::<_, bool>(0),
        )? {
            return Ok(saved);
        }
        let mut stmt =
            db.prepare("SELECT host,png FROM favicons WHERE length(png) BETWEEN 24 AND 262144")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let host: String = row.get(0)?;
            let bytes: Vec<u8> = row.get(1)?;
            if !valid_png(&bytes) {
                continue;
            }
            let image = Arc::new(Image::from_bytes(ImageFormat::Png, bytes));
            saved.insert(host.clone(), image.id());
            Arc::make_mut(&mut self.0).insert(host, image);
        }
        Ok(saved)
    }
    pub fn sync(
        &self,
        tx: &Transaction,
        prior: &SavedIcons,
        next: &SavedIcons,
    ) -> rusqlite::Result<()> {
        if prior == next {
            return Ok(());
        }
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS favicons(host TEXT PRIMARY KEY, png BLOB NOT NULL)",
        )?;
        for host in prior.keys().filter(|h| !next.contains_key(*h)) {
            tx.execute("DELETE FROM favicons WHERE host=?1", [host])?;
        }
        for (host, id) in next {
            if prior.get(host) != Some(id) {
                tx.execute(
                    "INSERT OR REPLACE INTO favicons VALUES (?1,?2)",
                    rusqlite::params![host, &self.0[host].bytes],
                )?;
            }
        }
        Ok(())
    }
}

// Ternlet crates/edge-import/src/favicons.rs, adapted to a single Mugi
// profile. Run off the UI thread and skip locked/older databases.
pub fn backfill(hosts: Vec<String>, path: &std::path::Path) -> rusqlite::Result<Icons> {
    let mut found = Icons::default();
    if !path.is_file() {
        return Ok(found);
    }
    let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.busy_timeout(std::time::Duration::ZERO)?;
    let mut stmt = db.prepare(
        "SELECT width,image_data FROM icon_mapping JOIN favicon_bitmaps USING(icon_id)
 WHERE page_url >= ?1 AND page_url < ?2 AND length(image_data) BETWEEN 24 AND 262144 LIMIT 64",
    )?;
    for host in hosts {
        for scheme in ["https", "http"] {
            let prefix = format!("{scheme}://{host}/");
            let upper = format!("{prefix}\u{10ffff}");
            let mut rows = stmt.query([prefix, upper])?;
            let mut best = None;
            while let Some(row) = rows.next()? {
                let width: i64 = row.get(0)?;
                if !(1..=512).contains(&width) {
                    continue;
                }
                let rank = if width <= 32 { 32 - width } else { width };
                let bytes: Vec<u8> = row.get(1)?;
                if valid_png(&bytes) && best.as_ref().is_none_or(|(old, _)| rank < *old) {
                    best = Some((rank, bytes));
                    if rank == 0 {
                        break;
                    }
                }
            }
            if let Some((_, bytes)) = best {
                Arc::make_mut(&mut found.0)
                    .insert(host, Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                break;
            }
        }
    }
    Ok(found)
}

impl Icons {
    pub fn merge_missing(&mut self, found: Self) -> bool {
        if found.0.is_empty() {
            return false;
        }
        let images = Arc::make_mut(&mut self.0);
        let before = images.len();
        for (host, image) in found.0.iter() {
            images.entry(host.clone()).or_insert_with(|| image.clone());
        }
        images.len() != before
    }
}
pub(crate) fn valid_png(bytes: &[u8]) -> bool {
    bytes.len() >= 24
        && bytes.len() <= 256 * 1024
        && bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        && bytes[16..24]
            .chunks_exact(4)
            .all(|dim| (1..=512).contains(&u32::from_be_bytes(dim.try_into().unwrap())))
}
