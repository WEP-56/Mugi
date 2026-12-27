//! A read-only preview. Only commit the selected rows to the destination Space.
use crate::i18n::tr;
use crate::workspace::{Visit, Workspace};
use anyhow::{Result, ensure};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
};

#[derive(Clone)]
pub struct Profile {
    pub browser: &'static str,
    pub name: String,
    dir: PathBuf,
}
impl Profile {
    pub fn detect(default: &str) -> Vec<Self> {
        let mut profiles = vec![];
        for (browser, var, path) in [
            ("Edge", "LOCALAPPDATA", "Microsoft/Edge/User Data"),
            ("Chrome", "LOCALAPPDATA", "Google/Chrome/User Data"),
            (
                "Brave",
                "LOCALAPPDATA",
                "BraveSoftware/Brave-Browser/User Data",
            ),
            ("Vivaldi", "LOCALAPPDATA", "Vivaldi/User Data"),
            ("Firefox", "APPDATA", "Mozilla/Firefox/Profiles"),
        ] {
            let Some(base) = std::env::var_os(var) else {
                continue;
            };
            let root = PathBuf::from(base).join(path);
            let state = fs::read(root.join("Local State"))
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
            for entry in fs::read_dir(root).into_iter().flatten().flatten() {
                let dir = entry.path();
                let id = entry.file_name().to_string_lossy().into_owned();
                if browser == "Firefox" {
                    if !dir.join("places.sqlite").is_file() {
                        continue;
                    }
                } else if !(id == "Default" || id.starts_with("Profile "))
                    || !(dir.join("Bookmarks").is_file() || dir.join("History").is_file())
                {
                    continue;
                }
                let label = state
                    .as_ref()
                    .and_then(|v| v["profile"]["info_cache"][&id]["name"].as_str())
                    .filter(|n| !n.is_empty())
                    .unwrap_or(&id);
                profiles.push(Self {
                    browser,
                    name: format!("{browser}  ·  {label}"),
                    dir,
                });
            }
        }
        profiles.sort_by_key(|p| (p.browser != default, p.browser != "Edge", p.dir.clone()));
        profiles
    }
    pub fn counts(&self) -> [Option<usize>; 2] {
        let firefox = self.browser == "Firefox";
        let bookmarks = if !firefox && !self.dir.join("Bookmarks").exists() {
            Some(0)
        } else {
            self.read(true, false).ok().map(|p| p.links.len())
        };
        let path = self
            .dir
            .join(if firefox { "places.sqlite" } else { "History" });
        let history = if !path.exists() {
            Some(0)
        } else {
            Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_ONLY).ok().and_then(|db|{
            db.busy_timeout(std::time::Duration::from_millis(500)).ok()?;
            let query=if firefox{"SELECT COUNT(*) FROM moz_places WHERE last_visit_date>0 AND (url LIKE 'https://%' OR url LIKE 'http://%')"}else{"SELECT COUNT(*) FROM urls WHERE last_visit_time>0 AND hidden=0 AND (url LIKE 'https://%' OR url LIKE 'http://%')"};
            db.query_row(query,[],|r|r.get::<_,i64>(0)).ok().and_then(|n|usize::try_from(n).ok())
        })
        };
        [bookmarks, history]
    }
    pub fn read(&self, bookmarks: bool, history: bool) -> Result<Preview> {
        let mut out = Preview::default();
        let firefox = self.browser == "Firefox";
        if bookmarks && !firefox {
            let file = fs::File::open(self.dir.join("Bookmarks"))?;
            ensure!(
                file.metadata()?.len() < 64 * 1024 * 1024,
                tr("书签文件过大")
            );
            let v: Value = serde_json::from_reader(file)?;
            let roots = v["roots"]
                .as_object()
                .ok_or_else(|| anyhow::anyhow!(tr("书签格式不支持")))?;
            for key in ["bookmark_bar", "other", "synced"] {
                if let Some(node) = roots.get(key) {
                    out.chromium(node, &mut vec![])
                }
            }
        }
        if firefox || history {
            let db = Connection::open_with_flags(
                self.dir
                    .join(if firefox { "places.sqlite" } else { "History" }),
                OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            db.busy_timeout(std::time::Duration::from_millis(500))?;
            if bookmarks && firefox {
                out.firefox(&db)?
            }
            if history {
                let mut query = db.prepare(if firefox {
                    "SELECT url,coalesce(title,''),last_visit_date/1000 FROM moz_places WHERE last_visit_date>0 ORDER BY last_visit_date DESC LIMIT 500"
                } else {
                    "SELECT url,coalesce(title,''),max(0,last_visit_time/1000-11644473600000) FROM urls WHERE last_visit_time>0 AND hidden=0 ORDER BY last_visit_time DESC LIMIT 500"
                })?;
                for row in query.query_map([], |r| {
                    Ok(Visit {
                        url: r.get(0)?,
                        title: r.get(1)?,
                        time_ms: r.get::<_, i64>(2)?.max(0) as u64,
                    })
                })? {
                    let v = row?;
                    if valid(&v.url) {
                        out.history.push(v)
                    }
                }
            }
        }
        Ok(out)
    }
}
fn valid(s: &str) -> bool {
    url::Url::parse(s).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
fn key(s: &str) -> String {
    url::Url::parse(s)
        .map(String::from)
        .unwrap_or_else(|_| s.into())
}
#[derive(Default)]
pub struct Preview {
    links: Vec<(Vec<String>, Visit)>,
    history: Vec<Visit>,
    pub duplicates: usize,
    pub overflow: usize,
}
impl Preview {
    fn chromium(&mut self, v: &Value, path: &mut Vec<String>) {
        let name = v["name"].as_str().unwrap_or("");
        if let Some(children) = v["children"].as_array() {
            path.push(name.to_owned());
            for c in children {
                self.chromium(c, path)
            }
            path.pop();
        } else if let Some(url) = v["url"].as_str().filter(|s| valid(s)) {
            self.links.push((
                path.clone(),
                Visit {
                    title: name.into(),
                    url: url.into(),
                    time_ms: 0,
                },
            ));
        }
    }
    fn firefox(&mut self, db: &Connection) -> Result<()> {
        let mut folders = HashMap::new();
        let mut links = vec![];
        let mut stmt=db.prepare("SELECT b.id,b.parent,coalesce(b.title,''),p.url FROM moz_bookmarks b LEFT JOIN moz_places p ON p.id=b.fk WHERE b.type IN (1,2) ORDER BY b.parent,b.position")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let id: i64 = r.get(0)?;
            let parent: i64 = r.get(1)?;
            let title: String = r.get(2)?;
            match r.get::<_, Option<String>>(3)? {
                Some(url) if valid(&url) => links.push((
                    parent,
                    Visit {
                        title,
                        url,
                        time_ms: 0,
                    },
                )),
                None => {
                    folders.insert(id, (parent, title));
                }
                _ => {}
            }
        }
        for (mut id, v) in links {
            let mut path = vec![];
            for _ in 0..48 {
                let Some((p, name)) = folders.get(&id) else {
                    break;
                };
                if !name.is_empty() {
                    path.push(name.clone())
                }
                id = *p;
            }
            path.reverse();
            self.links.push((path, v));
        }
        Ok(())
    }
    pub fn filter(&mut self, w: &Workspace) {
        let before = self.links.len() + self.history.len();
        let mut seen: HashSet<_> = w.all_bookmarks().iter().map(|(b, _)| key(&b.url)).collect();
        self.links.retain(|(_, v)| seen.insert(key(&v.url)));
        seen = w.visits.iter().map(|v| key(&v.url)).collect();
        self.history.retain(|v| seen.insert(key(&v.url)));
        self.duplicates += before - self.links.len() - self.history.len();
        let free = crate::history::LIMIT.saturating_sub(w.visits.len());
        self.overflow += self.history.len().saturating_sub(free);
        self.history.truncate(free);
    }
    pub fn summary(&self) -> String {
        trf!(
            "书签 {}   ·   历史 {}   ·   跳过重复 {}{}",
            self.links.len(),
            self.history.len(),
            self.duplicates,
            if self.overflow > 0 {
                trf!("   ·   超出容量 {}", self.overflow)
            } else {
                String::new()
            }
        )
    }
    pub fn apply(mut self, w: &mut Workspace, name: String) -> String {
        self.filter(w);
        let summary = self.summary();
        let mut ids = HashMap::new();
        if !self.links.is_empty() {
            let root = w.create_bookmark_folder(name, "bm-root");
            for (path, v) in self.links {
                let mut parent = root.clone();
                for folder in path {
                    let k = (parent.clone(), folder.clone());
                    parent = ids
                        .entry(k)
                        .or_insert_with(|| w.create_bookmark_folder(folder, &parent))
                        .clone();
                }
                w.add_bookmark_item(v.title, v.url, &parent);
            }
            w.set_bookmark_folder_expanded(&root, false);
        }
        w.visits.extend(self.history);
        w.visits.sort_by_key(|v| std::cmp::Reverse(v.time_ms));
        summary
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_nested_and_repeat() {
        let mut w = Workspace::initial();
        let mut p = Preview::default();
        p.chromium(&serde_json::json!({"name":"bar","children":[{"name":"A","url":"https://a.test"},{"url":"https://a.test/"},{"url":"javascript:alert(1)"}]}),&mut vec![]);
        p.filter(&w);
        assert_eq!(p.duplicates, 1);
        assert_eq!(p.links.len(), 1);
        p.apply(&mut w, "Edge".into());
        assert!(
            w.all_bookmarks()
                .iter()
                .any(|(v, path)| v.title == "A" && path.contains("bar"))
        );
    }
    #[test]
    fn firefox_nested_folders() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE moz_places(id,url);
            CREATE TABLE moz_bookmarks(id,parent,title,fk,type,position);
            INSERT INTO moz_places VALUES(1,'https://a.test/'),(2,'about:blank');
            INSERT INTO moz_bookmarks VALUES(1,0,'Bar',NULL,2,0),(2,1,'Work',NULL,2,0),
                (3,2,'A',1,1,0),(4,2,'Internal',2,1,1);",
        )
        .unwrap();
        let mut preview = Preview::default();
        preview.firefox(&db).unwrap();
        assert_eq!(preview.links.len(), 1);
        assert_eq!(preview.links[0].0, ["Bar", "Work"]);
        assert_eq!(preview.links[0].1.title, "A");
    }
    #[test]
    fn preserve_local_history() {
        let mut w = Workspace::initial();
        w.visits = vec![Visit::default(); crate::history::LIMIT];
        let mut p = Preview::default();
        p.history.push(Visit {
            url: "https://b.test".into(),
            time_ms: 0,
            title: String::new(),
        });
        p.filter(&w);
        assert_eq!(p.overflow, 1);
        assert!(p.history.is_empty());
    }
}
