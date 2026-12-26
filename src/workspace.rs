use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::sites::{Site, title_for};
use crate::theme::ThemeMode;

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn relative_time(time_ms: u64) -> String {
    let now = now_ms();
    let minutes = now.saturating_sub(time_ms) / 60_000;
    if minutes < 1 {
        "刚刚".to_string()
    } else if minutes < 60 {
        format!("{minutes} 分钟前")
    } else {
        let hours = minutes / 60;
        if hours < 24 {
            format!("{hours} 小时前")
        } else {
            format!("{} 天前", hours / 24)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Tab {
    #[serde(default)]
    pub muted: bool,
    pub id: String,
    #[serde(skip)]
    pub page_title: String,
    pub history: Vec<String>,
    pub index: usize,
    pub name: Option<String>,
    pub home: Option<String>,
    pub sleeping: bool,
}

impl Tab {
    pub fn url(&self) -> &str {
        self.history
            .get(self.index)
            .map(String::as_str)
            .unwrap_or("")
    }

    pub fn title(&self) -> String {
        if let Some(name) = &self.name {
            if !name.trim().is_empty() {
                return name.clone();
            }
        }
        if !self.page_title.is_empty() && self.home.is_none() {
            return self.page_title.clone();
        }
        title_for(self.home.as_deref().unwrap_or_else(|| self.url()))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub expanded: bool,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BookmarkItem {
    pub id: String,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BookmarkFolder {
    pub id: String,
    pub name: String,
    pub expanded: bool,
    pub children: Vec<BookmarkNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum BookmarkNode {
    Link(BookmarkItem),
    Folder(BookmarkFolder),
}

impl BookmarkNode {
    pub fn id(&self) -> &str {
        match self {
            BookmarkNode::Link(item) => &item.id,
            BookmarkNode::Folder(folder) => &folder.id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolbarMode {
    Top,
    Sidebar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpaceIcon {
    Briefcase,
    Home,
    Planet,
    Book,
    Box,
    Mountain,
    Code,
    Palette,
}

pub const ALL_SPACE_ICONS: &[SpaceIcon] = &[
    SpaceIcon::Briefcase,
    SpaceIcon::Home,
    SpaceIcon::Planet,
    SpaceIcon::Book,
    SpaceIcon::Box,
    SpaceIcon::Mountain,
    SpaceIcon::Code,
    SpaceIcon::Palette,
];

impl SpaceIcon {
    pub fn icon_path(self) -> &'static str {
        match self {
            SpaceIcon::Home => "icons/ui/house.svg",
            SpaceIcon::Briefcase => "icons/ui/briefcase.svg",
            SpaceIcon::Planet => "icons/ui/orbit.svg",
            SpaceIcon::Book => "icons/ui/book-open.svg",
            SpaceIcon::Box => "icons/ui/box.svg",
            SpaceIcon::Mountain => "icons/ui/mountain.svg",
            SpaceIcon::Code => "icons/ui/code-xml.svg",
            SpaceIcon::Palette => "icons/ui/palette.svg",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SpaceIcon::Home => "个人",
            SpaceIcon::Briefcase => "工作",
            SpaceIcon::Planet => "探索",
            SpaceIcon::Book => "阅读",
            SpaceIcon::Box => "项目",
            SpaceIcon::Mountain => "灵感",
            SpaceIcon::Code => "开发",
            SpaceIcon::Palette => "设计",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Space {
    #[serde(default)]
    pub color: Option<u32>,
    pub id: String,
    pub name: String,
    pub icon: SpaceIcon,
    #[serde(flatten)]
    pub layout: TabLayout,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TabLayout {
    pub pinned: Vec<String>,
    pub today: Vec<String>,
    pub active: String,
    pub split: Option<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ArchiveEntry {
    pub tab: Tab,
    pub time_ms: u64,
    pub space_id: String,
}

#[derive(Debug, Clone)]
pub struct Placement {
    pub list: String,
    pub index: Option<usize>,
    pub space_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    #[serde(default)]
    pub preferences: Preferences,
    pub spaces: Vec<Space>,
    #[serde(skip)]
    pub(crate) private_tabs: Option<TabLayout>,
    pub current: String,
    pub data: HashMap<String, SpaceData>,
    pub toolbar_mode: ToolbarMode,
    pub theme: ThemeMode,
    pub next_seq: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Preferences {
    #[serde(default)]
    pub gumi: bool,
    #[serde(default)]
    pub gumi_coat: usize,
    #[serde(default)]
    pub native_colors_only: bool,
    pub onboarding: bool,
    pub reduced: bool,
    pub start_empty: bool,
    pub engine: Engine,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Engine {
    #[default]
    Google,
    Bing,
    DuckDuckGo,
}
impl Engine {
    pub fn search(self, s: &str) -> String {
        let base = match self {
            Self::Google => return crate::sites::search_url(s),
            Self::Bing => "https://www.bing.com/search",
            Self::DuckDuckGo => "https://duckduckgo.com/",
        };
        let mut url = url::Url::parse(base).unwrap();
        url.query_pairs_mut().append_pair("q", s.trim());
        url.into()
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Visit {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SpaceData {
    #[serde(default)]
    pub disable_web_passwords: bool,
    #[serde(default)]
    pub dark_exceptions: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub downloads: Vec<crate::activity::Download>,
    #[serde(skip)]
    pub icons: crate::favicons::Icons,
    #[serde(default)]
    pub visits: Vec<Visit>,
    pub favorites: Vec<BookmarkItem>,
    #[serde(default)]
    favorites_initialized: bool,
    pub bookmarks: Vec<BookmarkNode>,
    pub bookmarks_expanded: bool,
    pub tabs: HashMap<String, Tab>,
    pub folders: HashMap<String, Folder>,
    pub archive: Vec<ArchiveEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtensionState {
    pub key: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub approved_scripts: Vec<String>,
}

impl SpaceData {
    pub fn record_visit(&mut self, url: String, title: String) {
        if crate::drag::link(&url).is_none() {
            return;
        }
        self.visits.retain(|item| item.url != url);
        self.visits.insert(0, Visit { url, title });
        self.visits.truncate(500);
    }

    // Old previews stored an empty list even before the user had seen the grid.
    // Do not repopulate a list the user has deliberately emptied after migration.
    pub fn initialize_favorites(&mut self, space_id: &str) {
        if self.favorites_initialized {
            return;
        }
        self.favorites_initialized = true;
        if !self.favorites.is_empty() {
            return;
        }
        self.favorites = [Site::Github, Site::Openai, Site::Figma, Site::Gmail]
            .into_iter()
            .enumerate()
            .map(|(index, site)| BookmarkItem {
                id: format!("{space_id}-favorite-{index}"),
                title: site.title().into(),
                url: site.url().into(),
            })
            .collect();
    }
}

impl std::ops::Deref for Workspace {
    type Target = SpaceData;
    fn deref(&self) -> &SpaceData {
        &self.data[&self.current]
    }
}
impl std::ops::DerefMut for Workspace {
    fn deref_mut(&mut self) -> &mut SpaceData {
        self.data.get_mut(&self.current).expect("active space")
    }
}

impl Workspace {
    pub fn web_colors(&self, data: &SpaceData, url: &str) -> crate::webview::Colors {
        let dark = self.theme == ThemeMode::Dark;
        let adaptive = dark
            && !self.preferences.native_colors_only
            && crate::sites::web_host(url)
                .is_some_and(|host| !data.dark_exceptions.contains(&host));
        crate::webview::Colors { dark, adaptive }
    }

    pub fn uid(&mut self, prefix: &str) -> String {
        if self.is_private() {
            self.next_seq += 1;
            return format!("private-{prefix}-{}", self.next_seq);
        }
        // Two window events can allocate IDs before the next GPUI notification.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        use std::sync::atomic::Ordering::Relaxed;
        NEXT.fetch_max(self.next_seq, Relaxed);
        self.next_seq = NEXT.fetch_add(1, Relaxed) + 1;
        format!("{prefix}-{}", self.next_seq)
    }

    pub fn initial() -> Self {
        let mut w = Self::empty();
        w.create_space("个人".into(), SpaceIcon::Home);
        w
    }

    fn empty() -> Self {
        Self {
            preferences: Preferences::default(),
            spaces: Vec::new(),
            private_tabs: None,
            current: String::new(),
            data: HashMap::new(),
            toolbar_mode: ToolbarMode::Top,
            theme: ThemeMode::Dark,
            next_seq: 0,
        }
    }

    pub fn new_window(&self) -> Self {
        let mut w = Self::empty();
        w.current = self.current.clone();
        w.sync_shared(self);
        w
    }

    // Propagate shared Space content without replacing another window's live
    // tabs, split, selected Space or scroll positions. Notify only on changes.
    pub fn sync_shared(&mut self, source: &Self) -> bool {
        if self.is_private() || source.is_private() {
            return false;
        }
        let mut changed = false;
        fn sync<T: Clone + PartialEq>(to: &mut T, from: &T) -> bool {
            if to == from {
                return false;
            }
            to.clone_from(from);
            true
        }
        self.next_seq = self.next_seq.max(source.next_seq);
        changed |= sync(&mut self.theme, &source.theme);
        changed |= sync(&mut self.toolbar_mode, &source.toolbar_mode);
        changed |= sync(&mut self.preferences, &source.preferences);
        if !self
            .spaces
            .iter()
            .map(|s| &s.id)
            .eq(source.spaces.iter().map(|s| &s.id))
        {
            self.spaces = source
                .spaces
                .iter()
                .map(|s| Space {
                    layout: self
                        .space_by_id(&s.id)
                        .map(|s| s.layout.clone())
                        .unwrap_or_default(),
                    id: s.id.clone(),
                    name: s.name.clone(),
                    icon: s.icon,
                    color: s.color,
                })
                .collect();
            self.data.retain(|id, _| source.data.contains_key(id));
            if !source.data.contains_key(&self.current) {
                self.current = source.current.clone();
            }
            changed = true;
        }
        for (space, other) in self.spaces.iter_mut().zip(&source.spaces) {
            changed |= sync(&mut space.name, &other.name);
            changed |= sync(&mut space.icon, &other.icon);
            changed |= sync(&mut space.color, &other.color);
            let to = self.data.entry(space.id.clone()).or_default();
            let from = &source.data[&space.id];
            changed |= sync(&mut to.favorites_initialized, &from.favorites_initialized);
            changed |= sync(&mut to.favorites, &from.favorites);
            changed |= sync(&mut to.bookmarks, &from.bookmarks);
            changed |= sync(&mut to.bookmarks_expanded, &from.bookmarks_expanded);
            changed |= sync(&mut to.icons, &from.icons);
            changed |= sync(&mut to.visits, &from.visits);
            changed |= sync(&mut to.archive, &from.archive);
            changed |= sync(&mut to.downloads, &from.downloads);
            changed |= sync(&mut to.disable_web_passwords, &from.disable_web_passwords);
            changed |= sync(&mut to.dark_exceptions, &from.dark_exceptions);
        }
        changed
    }

    // Persist open tabs together for crash recovery. On deliberate window
    // close, retain pins and make the closed tabs available in the archive.
    pub fn include_tabs(&mut self, other: &Self, closing: bool) {
        if self.is_private() || other.is_private() {
            return;
        }
        self.next_seq = self.next_seq.max(other.next_seq);
        for space in &mut self.spaces {
            let Some(src) = other.space_by_id(&space.id) else {
                continue;
            };
            let from = &other.data[&space.id];
            let to = self.data.get_mut(&space.id).unwrap();
            space.layout.pinned.extend_from_slice(&src.layout.pinned);
            to.folders.extend(from.folders.clone());
            to.tabs.extend(from.tabs.clone());
            if closing {
                for id in src.layout.today.iter().rev() {
                    if let Some(tab) = to.tabs.remove(id) {
                        to.archive.insert(
                            0,
                            ArchiveEntry {
                                tab,
                                time_ms: now_ms(),
                                space_id: space.id.clone(),
                            },
                        );
                    }
                }
                to.archive.truncate(150);
            } else {
                space.layout.today.extend_from_slice(&src.layout.today);
            }
        }
    }

    pub fn private() -> Self {
        let mut w = Self::empty();
        w.private_tabs = Some(TabLayout::default());
        w.data.insert(
            String::new(),
            SpaceData {
                disable_web_passwords: true,
                ..Default::default()
            },
        );
        w
    }
    pub fn is_private(&self) -> bool {
        self.private_tabs.is_some()
    }
    pub fn layout(&self) -> &TabLayout {
        self.private_tabs
            .as_ref()
            .unwrap_or_else(|| &self.current_space().layout)
    }
    pub fn layout_mut(&mut self) -> &mut TabLayout {
        if let Some(layout) = &mut self.private_tabs {
            return layout;
        }
        &mut self
            .spaces
            .iter_mut()
            .find(|s| s.id == self.current)
            .expect("active space")
            .layout
    }

    pub fn current_space(&self) -> &Space {
        self.spaces
            .iter()
            .find(|s| s.id == self.current)
            .unwrap_or(&self.spaces[0])
    }

    pub fn current_space_mut(&mut self) -> &mut Space {
        let idx = self
            .spaces
            .iter()
            .position(|s| s.id == self.current)
            .unwrap_or(0);
        &mut self.spaces[idx]
    }

    pub fn space_by_id(&self, id: &str) -> Option<&Space> {
        self.spaces.iter().find(|s| s.id == id)
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        let active_id = &self.layout().active;
        self.tabs.get(active_id)
    }

    pub fn create_space(&mut self, name: String, icon: SpaceIcon) -> String {
        let id = format!("space-{}-{}", now_ms(), self.uid("s"));
        let mut data = SpaceData {
            bookmarks_expanded: true,
            ..Default::default()
        };
        data.initialize_favorites(&id);
        self.data.insert(id.clone(), data);
        self.spaces.push(Space {
            color: None,
            id: id.clone(),
            name,
            icon,
            layout: TabLayout::default(),
        });
        self.current = id.clone();
        id
    }

    pub fn move_space(&mut self, id: &str, delta: isize) {
        let Some(index) = self.spaces.iter().position(|s| s.id == id) else {
            return;
        };
        if let Some(to) = index
            .checked_add_signed(delta)
            .filter(|i| *i < self.spaces.len())
        {
            self.spaces.swap(index, to);
        }
    }

    pub fn update_space(&mut self, id: &str, name: String, icon: SpaceIcon) {
        if let Some(space) = self.spaces.iter_mut().find(|s| s.id == id) {
            space.name = name;
            space.icon = icon;
        }
    }

    pub fn tab_ids_for_space(&self, space: &TabLayout) -> Vec<String> {
        let mut out = Vec::new();
        for id in &space.pinned {
            if let Some(folder) = self.folders.get(id) {
                out.extend(folder.items.iter().cloned());
            } else {
                out.push(id.clone());
            }
        }
        out.extend(space.today.iter().cloned());
        out
    }

    pub fn current_tab_ids(&self) -> Vec<String> {
        self.tab_ids_for_space(self.layout())
    }

    pub fn locate_in_space(&self, id: &str, space: &TabLayout) -> Option<String> {
        if space.today.iter().any(|t| t == id) {
            return Some("today".to_string());
        }
        if space.pinned.iter().any(|t| t == id) {
            return Some("pinned".to_string());
        }
        for fid in &space.pinned {
            if let Some(folder) = self.folders.get(fid) {
                if folder.items.iter().any(|t| t == id) {
                    return Some(fid.clone());
                }
            }
        }
        None
    }

    pub fn locate(&self, id: &str) -> Option<String> {
        self.locate_in_space(id, self.layout())
    }

    pub fn create_folder(&mut self, name: String, children: Vec<String>) -> String {
        let id = self.uid("folder");
        self.folders.insert(
            id.clone(),
            Folder {
                id: id.clone(),
                name,
                expanded: true,
                items: children,
            },
        );
        self.layout_mut().pinned.push(id.clone());
        id
    }

    pub fn ungroup_folder(&mut self, id: &str) {
        let items = self.folders.remove(id).map(|f| f.items).unwrap_or_default();
        let pinned = &mut self.layout_mut().pinned;
        if let Some(pos) = pinned.iter().position(|x| x == id) {
            pinned.splice(pos..=pos, items);
        }
    }

    pub fn activate(&mut self, id: &str, split: bool) {
        if id.is_empty() || !self.tabs.contains_key(id) {
            return;
        }
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.sleeping = false;
        }
        let folder_id = self.locate(id);
        let space = self.layout_mut();
        if let Some((a, b)) = &mut space.split {
            if a != id && b != id {
                if *a == space.active {
                    *a = id.to_string();
                } else {
                    *b = id.to_string();
                }
            }
        } else if split && !space.active.is_empty() && space.active != id {
            space.split = Some((space.active.clone(), id.to_string()));
        }
        space.active = id.to_string();
        if let Some(fid) = folder_id {
            if let Some(folder) = self.folders.get_mut(&fid) {
                folder.expanded = true;
            }
        }
    }

    pub fn visit(&mut self, tab_id: &str, url: String) {
        if let Some(tab) = self.tabs.get_mut(tab_id) {
            if tab.url() == url {
                return;
            }
            tab.history.truncate(tab.index + 1);
            tab.history.push(url);
            if tab.history.len() > 60 {
                let excess = tab.history.len() - 60;
                tab.history.drain(0..excess);
            }
            tab.index = tab.history.len().saturating_sub(1);
        }
    }

    pub fn open_tab(
        &mut self,
        url: String,
        list: &str,
        split: bool,
        name: Option<String>,
    ) -> String {
        let id = self.uid("tab");
        let home = if list == "today" {
            None
        } else {
            Some(url.clone())
        };
        self.tabs.insert(
            id.clone(),
            Tab {
                muted: false,
                page_title: String::new(),
                id: id.clone(),
                history: vec![url],
                index: 0,
                name,
                home,
                sleeping: false,
            },
        );
        if list == "today" {
            self.layout_mut().today.insert(0, id.clone());
        } else if list == "pinned" {
            self.layout_mut().pinned.insert(0, id.clone());
        } else if let Some(folder) = self.folders.get_mut(list) {
            folder.items.insert(0, id.clone());
            folder.expanded = true;
        } else {
            self.layout_mut().today.insert(0, id.clone());
        }
        self.activate(&id, split);
        id
    }

    pub fn discard_attachment_tab(&mut self, id: &str) {
        self.layout_mut().today.retain(|t| t != id);
        self.tabs.remove(id);
        self.repair_selection(None);
    }

    fn repair_selection(&mut self, preferred: Option<String>) {
        let ids: Vec<_> = self
            .current_tab_ids()
            .into_iter()
            .filter(|id| self.tabs.get(id).is_some_and(|t| !t.sleeping))
            .collect();
        let layout = self.layout_mut();
        let previous = layout.split.clone();
        if previous
            .as_ref()
            .is_some_and(|(a, b)| !ids.contains(a) || !ids.contains(b))
        {
            layout.split = None;
        }
        if layout.active.is_empty() || ids.contains(&layout.active) {
            return;
        }
        let next = previous
            .into_iter()
            .flat_map(|(a, b)| [a, b])
            .chain(preferred)
            .find(|id| ids.contains(id))
            .or_else(|| layout.today.first().filter(|id| ids.contains(id)).cloned())
            .or_else(|| ids.first().cloned())
            .unwrap_or_default();
        layout.active = next.clone();
        if let Some(fid) = self.locate(&next)
            && let Some(folder) = self.folders.get_mut(&fid)
        {
            folder.expanded = true;
        }
    }

    pub fn move_item(&mut self, id: &str, to: Placement) {
        let Some(source) = self.locate(id) else {
            return;
        };
        if self.folders.contains_key(id) && to.list != "pinned" {
            return;
        }
        let dest_space_id = to.space_id.unwrap_or_else(|| self.current.clone());
        if dest_space_id != self.current
            || (to.list != "today" && to.list != "pinned" && !self.folders.contains_key(&to.list))
        {
            return;
        }

        let same_list = source == to.list && dest_space_id == self.current;

        // Remove from source
        let mut old_index = None;
        let mut neighbor = None;
        if source == "today" {
            let list = &mut self.layout_mut().today;
            if let Some(pos) = list.iter().position(|x| x == id) {
                old_index = Some(pos);
                list.remove(pos);
                neighbor = list
                    .get(pos)
                    .or_else(|| pos.checked_sub(1).and_then(|p| list.get(p)))
                    .cloned();
            }
        } else if source == "pinned" {
            let list = &mut self.layout_mut().pinned;
            if let Some(pos) = list.iter().position(|x| x == id) {
                old_index = Some(pos);
                list.remove(pos);
                neighbor = list
                    .get(pos)
                    .or_else(|| pos.checked_sub(1).and_then(|p| list.get(p)))
                    .cloned();
            }
        } else if let Some(folder) = self.folders.get_mut(&source) {
            if let Some(pos) = folder.items.iter().position(|x| x == id) {
                old_index = Some(pos);
                folder.items.remove(pos);
                neighbor = folder
                    .items
                    .get(pos)
                    .or_else(|| pos.checked_sub(1).and_then(|p| folder.items.get(p)))
                    .cloned();
            }
        }
        let Some(old_pos) = old_index else {
            return;
        };

        // Insert into destination
        let mut insert_at = to.index;
        if same_list {
            if let Some(idx) = insert_at {
                if old_pos < idx {
                    insert_at = Some(idx.saturating_sub(1));
                }
            }
        }
        let inserted_id = id.to_string();
        if matches!(to.list.as_str(), "today" | "pinned") {
            let layout = self.layout_mut();
            let list = if to.list == "today" {
                &mut layout.today
            } else {
                &mut layout.pinned
            };
            let idx = insert_at.unwrap_or(list.len()).min(list.len());
            list.insert(idx, inserted_id.clone());
        } else if let Some(folder) = self.folders.get_mut(&to.list) {
            let idx = insert_at
                .unwrap_or(folder.items.len())
                .min(folder.items.len());
            folder.items.insert(idx, inserted_id.clone());
            folder.expanded = true;
        }

        if let Some(tab) = self.tabs.get_mut(id) {
            if to.list == "today" {
                tab.home = None;
                tab.sleeping = false;
            } else if tab.home.is_none() {
                tab.home = Some(tab.url().to_string());
            }
        }
        if self.layout().active.is_empty() && self.tabs.contains_key(id) {
            self.layout_mut().active = id.to_string();
            if let Some(tab) = self.tabs.get_mut(id) {
                tab.sleeping = false;
            }
        }
        self.repair_selection(neighbor);
    }

    pub fn close_page(&mut self, id: &str) {
        let is_pinned = self.tabs.get(id).and_then(|t| t.home.as_ref()).is_some();
        if !is_pinned {
            self.close_tabs(&[id.to_string()]);
            return;
        }
        if let Some(tab) = self.tabs.get_mut(id) {
            if let Some(home) = tab.home.clone() {
                tab.history = vec![home];
                tab.index = 0;
                tab.sleeping = true;
            }
        }
        self.repair_selection(None);
    }

    pub fn close_tabs(&mut self, ids: &[String]) {
        let mut neighbor = None;
        let active_before = self.layout().active.clone();
        let current_space_id = self.current.clone();
        for id in ids {
            let Some(source) = self.locate(id) else {
                continue;
            };
            if !self.tabs.contains_key(id) {
                continue;
            }
            let removed_neighbor = if source == "today" {
                let list = &mut self.layout_mut().today;
                list.iter().position(|x| x == id).map(|pos| {
                    list.remove(pos);
                    list.get(pos)
                        .or_else(|| pos.checked_sub(1).and_then(|p| list.get(p)))
                        .cloned()
                })
            } else if source == "pinned" {
                let list = &mut self.layout_mut().pinned;
                list.iter().position(|x| x == id).map(|pos| {
                    list.remove(pos);
                    list.get(pos)
                        .or_else(|| pos.checked_sub(1).and_then(|p| list.get(p)))
                        .cloned()
                })
            } else if let Some(folder) = self.folders.get_mut(&source) {
                folder.items.iter().position(|x| x == id).map(|pos| {
                    folder.items.remove(pos);
                    folder
                        .items
                        .get(pos)
                        .or_else(|| pos.checked_sub(1).and_then(|p| folder.items.get(p)))
                        .cloned()
                })
            } else {
                None
            };
            if active_before == *id {
                if let Some(n) = removed_neighbor.flatten() {
                    neighbor = Some(n);
                }
            }
            if let Some(tab) = self.tabs.remove(id)
                && !self.is_private()
            {
                self.archive.insert(
                    0,
                    ArchiveEntry {
                        tab,
                        time_ms: now_ms(),
                        space_id: current_space_id.clone(),
                    },
                );
            }
        }
        self.archive.truncate(150);
        self.repair_selection(neighbor);
    }

    pub fn restore_tab(&mut self, id: Option<&str>) {
        if self.archive.is_empty() {
            return;
        }
        let idx = match id {
            Some(target) => match self.archive.iter().position(|e| e.tab.id == target) {
                Some(i) => i,
                None => return,
            },
            None => 0,
        };
        let mut tab = self.archive.remove(idx).tab;
        tab.home = None;
        tab.sleeping = false;
        let tab_id = tab.id.clone();
        self.tabs.insert(tab_id.clone(), tab);
        self.layout_mut().today.insert(0, tab_id.clone());
        self.activate(&tab_id, false);
    }

    pub fn remove_current_space(&mut self) {
        if self.spaces.len() < 2 {
            return;
        }
        let ids = self.current_tab_ids();
        self.close_tabs(&ids);
        let folder_ids: Vec<String> = self.layout().pinned.clone();
        for fid in folder_ids {
            self.folders.remove(&fid);
        }
        let cur = self.current.clone();
        self.data.remove(&cur);
        self.spaces.retain(|s| s.id != cur);
        self.current = self.spaces[0].id.clone();
    }

    pub fn rename_any(&mut self, id: &str, text: &str) {
        let name = text.trim();
        if name.is_empty() {
            return;
        }
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.name = Some(name.to_string());
            return;
        }
        if let Some(folder) = self.folders.get_mut(id) {
            folder.name = name.to_string();
            return;
        }
        if let Some(fav) = self.favorites.iter_mut().find(|f| f.id == id) {
            fav.title = name.to_string();
            return;
        }
        rename_bookmark_recursive(&mut self.bookmarks, id, name);
    }

    // Bookmark helpers

    pub fn find_bookmark_link(&self, id: &str) -> Option<BookmarkItem> {
        if let Some(fav) = self.favorites.iter().find(|f| f.id == id) {
            return Some(fav.clone());
        }
        find_bookmark_node(&self.bookmarks, id).and_then(|node| match node {
            BookmarkNode::Link(item) => Some(item.clone()),
            BookmarkNode::Folder(_) => None,
        })
    }

    pub fn find_bookmark_folder(&self, id: &str) -> Option<&BookmarkFolder> {
        find_bookmark_node(&self.bookmarks, id).and_then(|node| match node {
            BookmarkNode::Folder(folder) => Some(folder),
            BookmarkNode::Link(_) => None,
        })
    }

    pub fn find_bookmark_parent(&self, id: &str) -> Option<(String, usize)> {
        if let Some(idx) = self.favorites.iter().position(|f| f.id == id) {
            return Some(("bm-favorites".to_string(), idx));
        }
        find_bookmark_parent_recursive(&self.bookmarks, "bm-root", id)
    }

    pub fn create_bookmark_folder(&mut self, name: String, parent_id: &str) -> String {
        let id = self.uid("bmf");
        let folder = BookmarkNode::Folder(BookmarkFolder {
            id: id.clone(),
            name,
            expanded: true,
            children: Vec::new(),
        });
        if parent_id == "bm-root" || parent_id == "bm-favorites" {
            self.bookmarks.push(folder);
        } else if let Some(target) = find_bookmark_folder_mut(&mut self.bookmarks, parent_id) {
            target.expanded = true;
            target.children.push(folder);
        } else {
            self.bookmarks.push(folder);
        }
        self.bookmarks_expanded = true;
        id
    }

    pub fn add_bookmark_item(&mut self, title: String, url: String, parent_id: &str) -> String {
        let id = self.uid("bm");
        let clean_title = if title.trim().is_empty() {
            title_for(&url)
        } else {
            title.trim().to_string()
        };
        let item = BookmarkItem {
            id: id.clone(),
            title: clean_title,
            url,
        };
        if parent_id == "bm-favorites" {
            if self.favorites.len() < 8 {
                self.favorites.push(item);
            } else {
                self.bookmarks.insert(0, BookmarkNode::Link(item));
            }
            return id;
        }
        if parent_id == "bm-root" {
            self.bookmarks.push(BookmarkNode::Link(item));
        } else if let Some(folder) = find_bookmark_folder_mut(&mut self.bookmarks, parent_id) {
            folder.expanded = true;
            folder.children.push(BookmarkNode::Link(item));
        } else {
            self.bookmarks.push(BookmarkNode::Link(item));
        }
        self.bookmarks_expanded = true;
        id
    }

    pub fn update_bookmark_item(
        &mut self,
        id: &str,
        title: String,
        url: String,
        target_parent_id: &str,
    ) {
        let clean_title = if title.trim().is_empty() {
            title_for(&url)
        } else {
            title.trim().to_string()
        };
        if let Some(fav) = self.favorites.iter_mut().find(|f| f.id == id) {
            fav.title = clean_title.clone();
            fav.url = url.clone();
        } else {
            update_bookmark_link_recursive(&mut self.bookmarks, id, &clean_title, &url);
        }
        let current_parent = self.find_bookmark_parent(id).map(|(p, _)| p);
        if current_parent.as_deref() != Some(target_parent_id) {
            self.move_bookmark(id, target_parent_id, None);
        }
    }

    pub fn remove_bookmark_node(&mut self, id: &str) {
        if let Some(idx) = self.favorites.iter().position(|f| f.id == id) {
            self.favorites.remove(idx);
            return;
        }
        take_bookmark_node_recursive(&mut self.bookmarks, id);
    }

    pub fn ungroup_bookmark_folder(&mut self, id: &str) {
        ungroup_bookmark_folder_recursive(&mut self.bookmarks, id);
    }

    pub fn move_bookmark(&mut self, id: &str, parent_id: &str, index: Option<usize>) {
        if let Some(BookmarkNode::Folder(folder)) = find_bookmark_node(&self.bookmarks, id) {
            if parent_id == "bm-favorites"
                || parent_id == folder.id
                || is_descendant(folder, parent_id)
            {
                return;
            }
        }
        let already_fav = self.favorites.iter().any(|f| f.id == id);
        if parent_id == "bm-favorites" && !already_fav && self.favorites.len() >= 8 {
            return;
        }
        let Some((src_parent, src_idx)) = self.find_bookmark_parent(id) else {
            return;
        };
        let node = if src_parent == "bm-favorites" {
            BookmarkNode::Link(self.favorites.remove(src_idx))
        } else {
            match take_bookmark_node_recursive(&mut self.bookmarks, id) {
                Some(n) => n,
                None => return,
            }
        };
        let mut target_idx = index;
        if src_parent == parent_id {
            if let Some(idx) = target_idx {
                if src_idx < idx {
                    target_idx = Some(idx.saturating_sub(1));
                }
            }
        }
        if parent_id == "bm-favorites" {
            if let BookmarkNode::Link(item) = node {
                let idx = target_idx
                    .unwrap_or(self.favorites.len())
                    .min(self.favorites.len());
                self.favorites.insert(idx, item);
            }
            return;
        }
        self.bookmarks_expanded = true;
        if parent_id == "bm-root" {
            let idx = target_idx
                .unwrap_or(self.bookmarks.len())
                .min(self.bookmarks.len());
            self.bookmarks.insert(idx, node);
        } else if let Some(folder) = find_bookmark_folder_mut(&mut self.bookmarks, parent_id) {
            folder.expanded = true;
            let idx = target_idx
                .unwrap_or(folder.children.len())
                .min(folder.children.len());
            folder.children.insert(idx, node);
        } else {
            self.bookmarks.push(node);
        }
    }

    pub fn toggle_bookmark_folder(&mut self, id: &str) {
        if let Some(folder) = find_bookmark_folder_mut(&mut self.bookmarks, id) {
            folder.expanded = !folder.expanded;
        }
    }

    pub fn set_bookmark_folder_expanded(&mut self, id: &str, expanded: bool) {
        if let Some(folder) = find_bookmark_folder_mut(&mut self.bookmarks, id) {
            folder.expanded = expanded;
        }
    }

    pub fn set_all_bookmark_folders_expanded(&mut self, expanded: bool) {
        self.bookmarks_expanded = true;
        set_all_expanded_recursive(&mut self.bookmarks, expanded);
    }

    pub fn list_bookmark_folders(&self) -> Vec<(String, String, usize)> {
        let mut out = Vec::new();
        collect_bookmark_folders(&self.bookmarks, 0, &mut out);
        out
    }

    pub fn all_bookmarks(&self) -> Vec<(BookmarkItem, String)> {
        let mut out: Vec<(BookmarkItem, String)> = self
            .favorites
            .iter()
            .cloned()
            .map(|item| (item, "高频收藏".to_string()))
            .collect();
        collect_all_bookmarks(&self.bookmarks, "收藏夹", &mut out);
        out
    }

    pub fn find_bookmark_by_url(&self, url: &str) -> Option<BookmarkItem> {
        self.all_bookmarks()
            .into_iter()
            .find(|(item, _)| item.url == url)
            .map(|(item, _)| item)
    }

    pub fn is_bookmark_descendant(&self, folder_id: &str, target_id: &str) -> bool {
        match find_bookmark_node(&self.bookmarks, folder_id) {
            Some(BookmarkNode::Folder(folder)) => is_descendant(folder, target_id),
            _ => false,
        }
    }
}

fn find_bookmark_node<'a>(nodes: &'a [BookmarkNode], id: &str) -> Option<&'a BookmarkNode> {
    for node in nodes {
        if node.id() == id {
            return Some(node);
        }
        if let BookmarkNode::Folder(folder) = node {
            if let Some(hit) = find_bookmark_node(&folder.children, id) {
                return Some(hit);
            }
        }
    }
    None
}

fn find_bookmark_folder_mut<'a>(
    nodes: &'a mut [BookmarkNode],
    id: &str,
) -> Option<&'a mut BookmarkFolder> {
    for node in nodes {
        if let BookmarkNode::Folder(folder) = node {
            if folder.id == id {
                return Some(folder);
            }
            if let Some(hit) = find_bookmark_folder_mut(&mut folder.children, id) {
                return Some(hit);
            }
        }
    }
    None
}

fn find_bookmark_parent_recursive(
    nodes: &[BookmarkNode],
    parent_id: &str,
    target_id: &str,
) -> Option<(String, usize)> {
    for (idx, node) in nodes.iter().enumerate() {
        if node.id() == target_id {
            return Some((parent_id.to_string(), idx));
        }
        if let BookmarkNode::Folder(folder) = node {
            if let Some(hit) =
                find_bookmark_parent_recursive(&folder.children, &folder.id, target_id)
            {
                return Some(hit);
            }
        }
    }
    None
}

fn rename_bookmark_recursive(nodes: &mut [BookmarkNode], id: &str, name: &str) -> bool {
    for node in nodes {
        match node {
            BookmarkNode::Link(item) if item.id == id => {
                item.title = name.to_string();
                return true;
            }
            BookmarkNode::Folder(folder) => {
                if folder.id == id {
                    folder.name = name.to_string();
                    return true;
                }
                if rename_bookmark_recursive(&mut folder.children, id, name) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn update_bookmark_link_recursive(
    nodes: &mut [BookmarkNode],
    id: &str,
    title: &str,
    url: &str,
) -> bool {
    for node in nodes {
        match node {
            BookmarkNode::Link(item) if item.id == id => {
                item.title = title.to_string();
                item.url = url.to_string();
                return true;
            }
            BookmarkNode::Folder(folder) => {
                if update_bookmark_link_recursive(&mut folder.children, id, title, url) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn take_bookmark_node_recursive(nodes: &mut Vec<BookmarkNode>, id: &str) -> Option<BookmarkNode> {
    if let Some(pos) = nodes.iter().position(|n| n.id() == id) {
        return Some(nodes.remove(pos));
    }
    for node in nodes.iter_mut() {
        if let BookmarkNode::Folder(folder) = node {
            if let Some(found) = take_bookmark_node_recursive(&mut folder.children, id) {
                return Some(found);
            }
        }
    }
    None
}

fn ungroup_bookmark_folder_recursive(nodes: &mut Vec<BookmarkNode>, id: &str) -> bool {
    if let Some(pos) = nodes.iter().position(|n| n.id() == id) {
        if let BookmarkNode::Folder(folder) = nodes.remove(pos) {
            nodes.splice(pos..pos, folder.children);
            return true;
        }
        return false;
    }
    for node in nodes.iter_mut() {
        if let BookmarkNode::Folder(folder) = node {
            if ungroup_bookmark_folder_recursive(&mut folder.children, id) {
                return true;
            }
        }
    }
    false
}

fn is_descendant(folder: &BookmarkFolder, target_id: &str) -> bool {
    for child in &folder.children {
        if child.id() == target_id {
            return true;
        }
        if let BookmarkNode::Folder(sub) = child {
            if is_descendant(sub, target_id) {
                return true;
            }
        }
    }
    false
}

fn set_all_expanded_recursive(nodes: &mut [BookmarkNode], expanded: bool) {
    for node in nodes {
        if let BookmarkNode::Folder(folder) = node {
            folder.expanded = expanded;
            set_all_expanded_recursive(&mut folder.children, expanded);
        }
    }
}

fn collect_bookmark_folders(
    nodes: &[BookmarkNode],
    depth: usize,
    out: &mut Vec<(String, String, usize)>,
) {
    for node in nodes {
        if let BookmarkNode::Folder(folder) = node {
            out.push((folder.id.clone(), folder.name.clone(), depth));
            collect_bookmark_folders(&folder.children, depth + 1, out);
        }
    }
}

fn collect_all_bookmarks(
    nodes: &[BookmarkNode],
    prefix: &str,
    out: &mut Vec<(BookmarkItem, String)>,
) {
    for node in nodes {
        match node {
            BookmarkNode::Link(item) => out.push((item.clone(), prefix.to_string())),
            BookmarkNode::Folder(folder) => {
                let next = format!("{prefix} / {}", folder.name);
                collect_all_bookmarks(&folder.children, &next, out);
            }
        }
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;
    #[test]
    fn private_tabs_have_no_space_archive_or_persistent_snapshot() -> anyhow::Result<()> {
        let mut normal = Workspace::initial();
        normal.open_tab("https://ordinary.test".into(), "today", false, None);
        let mut private = Workspace::private();
        assert!(!private.sync_shared(&normal));
        assert!(
            private.spaces.is_empty() && private.tabs.is_empty() && private.favorites.is_empty()
        );
        assert!(private.disable_web_passwords);
        let first = private.open_tab("https://private.test/1".into(), "today", false, None);
        let second = private.open_tab("https://private.test/2".into(), "today", true, None);
        assert!(private.layout().split.is_some());
        normal.include_tabs(&private, false);
        assert_eq!(normal.tabs.len(), 1);
        private.close_page(&second);
        assert_eq!(private.layout().active, first);
        assert!(private.layout().split.is_none());
        private.close_page(&first);
        assert!(private.archive.is_empty() && private.tabs.is_empty());
        let tmp = tempfile::tempdir()?;
        let (mut store, _) = crate::storage::Store::open(tmp.path().to_owned())?;
        assert!(store.save(&private).is_err());
        Ok(())
    }
    #[test]
    fn ordinary_windows_share_bookmarks_and_keep_their_own_tabs() -> anyhow::Result<()> {
        let mut a = Workspace::initial();
        let first = a.open_tab("https://a.test/".into(), "today", false, None);
        let pin = a.open_tab("https://pin.test/".into(), "pinned", false, None);
        let mut b = a.new_window();
        assert_eq!(a.current, b.current);
        assert!(b.layout().active.is_empty() && b.tabs.is_empty());
        let second = b.open_tab("https://b.test/".into(), "today", false, None);
        b.add_bookmark_item("B".into(), "https://b.test/".into(), "bm-root");
        assert!(a.sync_shared(&b));
        assert!(a.find_bookmark_by_url("https://b.test/").is_some());
        assert_eq!(a.layout().active, pin);
        assert!(!b.sync_shared(&a));
        let mut snapshot = b.clone();
        snapshot.include_tabs(&a, false);
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().to_owned();
        let (mut store, _) = crate::storage::Store::open(root.clone())?;
        store.save(&snapshot)?;
        let (_, saved) = crate::storage::Store::open(root)?;
        assert_eq!(saved.tabs.len(), 3);
        assert_eq!(saved.layout().active, second);
        b.include_tabs(&a, true);
        assert_eq!(b.layout().active, second);
        assert_eq!(b.layout().pinned, [pin]);
        assert_eq!(b.archive[0].tab.id, first);
        b.restore_tab(None);
        assert_eq!(b.layout().active, first);
        Ok(())
    }
}
