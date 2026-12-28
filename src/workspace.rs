use crate::i18n::tr;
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
        tr("刚刚").to_string()
    } else if minutes < 60 {
        trf!("{minutes} 分钟前", minutes = minutes)
    } else {
        let hours = minutes / 60;
        if hours < 24 {
            trf!("{hours} 小时前", hours = hours)
        } else {
            trf!("{} 天前", hours / 24)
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
    // Unlike a closed pin, this tab retains its live document until restart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suspended_at: Option<u64>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved: Option<crate::split::Group>,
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

impl BookmarkFolder {
    pub fn intact(&self) -> bool {
        let Some(g) = &self.saved else { return false };
        let ids = g.tree.ids();
        (2..=4).contains(&ids.len())
            && ids.len() == self.children.len()
            && ids.contains(&g.focus)
            && ids.contains(&g.anchor)
            && self
                .children
                .iter()
                .all(|c| matches!(c,BookmarkNode::Link(l) if ids.contains(&l.id)))
    }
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
            SpaceIcon::Home => tr("个人"),
            SpaceIcon::Briefcase => tr("工作"),
            SpaceIcon::Planet => tr("探索"),
            SpaceIcon::Book => tr("阅读"),
            SpaceIcon::Box => tr("项目"),
            SpaceIcon::Mountain => tr("灵感"),
            SpaceIcon::Code => tr("开发"),
            SpaceIcon::Palette => tr("设计"),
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
    #[serde(default)]
    pub groups: Vec<crate::split::Group>,
    #[serde(default, rename = "split", skip_serializing)]
    pub legacy_pair: Option<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ArchiveEntry {
    pub tab: Tab,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<crate::split::Group>,
    #[serde(default)]
    pub whole: bool,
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
    // Only explicitly confirmed removals may schedule profile cleanup.
    #[serde(skip)]
    pub(crate) removed_spaces: std::collections::BTreeSet<String>,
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

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum WebColorMode {
    Native,
    Follow,
    #[default]
    ForceDark,
}

fn read_web_color_mode<'de, D: serde::Deserializer<'de>>(d: D) -> Result<WebColorMode, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Mode(WebColorMode),
        NativeOnly(bool),
    }
    Ok(match Stored::deserialize(d)? {
        Stored::Mode(mode) => mode,
        Stored::NativeOnly(true) => WebColorMode::Native,
        Stored::NativeOnly(false) => WebColorMode::ForceDark,
    })
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Preferences {
    #[serde(default)]
    pub(crate) notes: crate::notes::Settings,
    #[serde(default)]
    pub ui_language: String,
    #[serde(default)]
    pub gumi: bool,
    #[serde(default)]
    pub gumi_coat: usize,
    #[serde(
        default,
        alias = "native_colors_only",
        deserialize_with = "read_web_color_mode"
    )]
    pub web_color_mode: WebColorMode,
    #[serde(default)]
    pub hide_media_strip: bool,
    #[serde(default)]
    pub hide_download_strip: bool,
    #[serde(default)]
    pub performance: crate::performance::Settings,
    #[serde(default)]
    pub disable_update_check: bool,
    pub onboarding: bool,
    pub reduced: bool,
    #[serde(default)]
    pub frosted_frame: bool,
    pub start_empty: bool,
    pub engine: Engine,
    #[serde(default)]
    pub disable_ai: bool,
    #[serde(default)]
    pub ask_all: bool,
    #[serde(default)]
    pub ask_targets: Vec<String>,
    #[serde(default)]
    pub custom_sites: Vec<crate::search::Custom>,
    #[serde(default)]
    pub custom_default: String,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Engine {
    #[default]
    Google,
    Bing,
    DuckDuckGo,
    Baidu,
}
impl Engine {
    pub fn label(self) -> &'static str {
        tr(crate::search::PROVIDERS
            .iter()
            .find(|item| item.target == crate::search::Target::Search(self))
            .unwrap()
            .name)
    }

    pub fn search(self, s: &str) -> String {
        let base = match self {
            Self::Google => return crate::sites::search_url(s),
            Self::Bing => "https://www.bing.com/search",
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Baidu => "https://www.baidu.com/s",
        };
        let mut url = url::Url::parse(base).unwrap();
        url.query_pairs_mut()
            .append_pair(if self == Self::Baidu { "wd" } else { "q" }, s.trim());
        url.into()
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Visit {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub time_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SpaceData {
    #[serde(default)]
    pub disable_web_passwords: bool,
    #[serde(default)]
    pub ask_download: bool,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub site_zoom: HashMap<String, u16>,
    #[serde(default)]
    pub dark_exceptions: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub keep_awake: std::collections::BTreeSet<String>,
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
    pub fn zoom_for(&self, url: &str) -> f64 {
        crate::sites::web_host(url)
            .and_then(|host| self.site_zoom.get(&host))
            .copied()
            .unwrap_or(100) as f64
            / 100.
    }
    pub fn remember_zoom(&mut self, url: &str, percent: u16) -> bool {
        let Some(host) = crate::sites::web_host(url) else {
            return false;
        };
        match percent {
            100 => self.site_zoom.remove(&host).is_some(),
            25..=500 => self.site_zoom.insert(host, percent) != Some(percent),
            _ => false,
        }
    }
    pub fn record_visit(&mut self, url: String, title: String) {
        if crate::drag::link(&url).is_none() {
            return;
        }
        let time_ms = now_ms();
        // Collapse a quick retry of the same document, but keep genuine revisits.
        if let Some(last) = self.visits.first_mut()
            && last.url == url
            && time_ms.abs_diff(last.time_ms) < 30_000
        {
            last.time_ms = time_ms;
            if !title.is_empty() {
                last.title = title;
            }
            return;
        }
        self.visits.insert(
            0,
            Visit {
                url,
                title,
                time_ms,
            },
        );
        self.visits.truncate(crate::history::LIMIT);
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
        let mode = self.preferences.web_color_mode;
        let scheme = match mode {
            WebColorMode::Native => None,
            WebColorMode::Follow => Some(self.theme),
            WebColorMode::ForceDark => Some(ThemeMode::Dark),
        };
        let adaptive = mode == WebColorMode::ForceDark
            && crate::sites::web_host(url)
                .is_some_and(|host| !data.dark_exceptions.contains(&host));
        crate::webview::Colors { scheme, adaptive }
    }

    pub fn uid(&mut self, prefix: &str) -> String {
        // Two window events can allocate IDs before the next GPUI notification.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        use std::sync::atomic::Ordering::Relaxed;
        NEXT.fetch_max(self.next_seq, Relaxed);
        self.next_seq = NEXT.fetch_add(1, Relaxed) + 1;
        let scope = if self.is_private() { "private-" } else { "" };
        format!("{scope}{prefix}-{}", self.next_seq)
    }

    pub fn initial() -> Self {
        let mut w = Self::empty();
        w.create_space(tr("个人").into(), SpaceIcon::Home);
        w
    }

    fn empty() -> Self {
        Self {
            removed_spaces: Default::default(),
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
        // Inherit the toolbar once. Later layout changes belong to this window.
        w.toolbar_mode = self.toolbar_mode;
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
        changed |= sync(&mut self.removed_spaces, &source.removed_spaces);
        changed |= sync(&mut self.theme, &source.theme);
        let mut sleep_changed =
            self.preferences.performance.enabled != source.preferences.performance.enabled;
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
            let from = &source.data[&space.id];
            let to = self
                .data
                .entry(space.id.clone())
                .or_insert_with(|| SpaceData {
                    bookmarks_expanded: from.bookmarks_expanded,
                    ..Default::default()
                });
            changed |= sync(&mut to.favorites_initialized, &from.favorites_initialized);
            changed |= sync(&mut to.favorites, &from.favorites);
            changed |= sync_bookmarks(&mut to.bookmarks, &from.bookmarks);
            changed |= sync(&mut to.icons, &from.icons);
            changed |= sync(&mut to.visits, &from.visits);
            changed |= sync(&mut to.archive, &from.archive);
            changed |= sync(&mut to.downloads, &from.downloads);
            changed |= sync(&mut to.ask_download, &from.ask_download);
            changed |= sync(&mut to.site_zoom, &from.site_zoom);
            changed |= sync(&mut to.disable_web_passwords, &from.disable_web_passwords);
            if sync(&mut to.keep_awake, &from.keep_awake) {
                sleep_changed = true;
                changed = true;
            }
            changed |= sync(&mut to.dark_exceptions, &from.dark_exceptions);
        }
        if sleep_changed {
            self.apply_sleep_preferences();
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
            space.layout.groups.extend(
                src.layout
                    .groups
                    .iter()
                    .filter(|g| {
                        !closing || g.tree.ids().iter().all(|id| !src.layout.today.contains(id))
                    })
                    .cloned(),
            );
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
                                group: src.layout.group(id).cloned(),
                                whole: src.layout.group(id).is_some_and(|g| {
                                    g.tree.ids().iter().all(|x| src.layout.today.contains(x))
                                }),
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

    pub fn awake_today(&self) -> Vec<String> {
        self.layout()
            .today
            .iter()
            .filter(|id| self.tabs.get(*id).is_some_and(|t| t.suspended_at.is_none()))
            .cloned()
            .collect()
    }

    pub fn tab_stops(&self) -> Vec<String> {
        let layout = self.layout();
        self.current_tab_ids()
            .into_iter()
            .filter_map(|id| {
                if let Some(g) = layout.group(&id) {
                    return (id == g.anchor).then(|| g.focus.clone());
                }
                self.tabs
                    .get(&id)
                    .is_some_and(|t| t.suspended_at.is_none())
                    .then_some(id)
            })
            .collect()
    }
    pub fn awake_tab_ids(&self) -> Vec<String> {
        self.current_tab_ids()
            .into_iter()
            .filter(|id| self.tabs.get(id).is_some_and(|t| t.suspended_at.is_none()))
            .collect()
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
            tab.suspended_at = None;
        }
        let space = self.layout_mut();
        if split && !space.active.is_empty() {
            space.join(&space.active.clone(), id, crate::split::Edge::Right);
        }
        space.active = id.to_string();
        let mut anchor = id.to_string();
        if let Some(group) = space.current_mut() {
            group.focus = id.to_owned();
            anchor = group.anchor.clone();
            for member in group.tree.ids() {
                if let Some(tab) = self.tabs.get_mut(&member) {
                    tab.sleeping = false;
                    tab.suspended_at = None;
                }
            }
        }
        let folder_id = self.locate(&anchor);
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
                suspended_at: None,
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
        let awake = self.awake_tab_ids();
        let layout = self.layout_mut();
        let previous = layout
            .current_group()
            .map(|g| g.tree.ids())
            .unwrap_or_default();
        layout.prune(|id| ids.iter().any(|i| i == id));
        if layout.active.is_empty() || ids.contains(&layout.active) {
            return;
        }
        let next = previous
            .into_iter()
            .chain(preferred)
            .find(|id| ids.contains(id) && awake.contains(id))
            .or_else(|| layout.today.iter().find(|id| awake.contains(id)).cloned())
            .or_else(|| ids.into_iter().find(|id| awake.contains(id)));
        if let Some(id) = next {
            let focus = layout.group(&id).map(|g| g.focus.clone()).unwrap_or(id);
            self.activate(&focus, false);
        } else {
            layout.active.clear();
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

    pub fn close_script_window(&mut self, id: &str) {
        if self.tabs.get(id).is_some_and(|t| t.home.is_some()) {
            self.close_page(id);
        } else {
            self.remove_tabs(&[id.to_owned()], false);
        }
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

    pub fn can_transfer(&self, id: &str, target: &Self) -> bool {
        self.is_private() == target.is_private()
            && self.locate(id).is_some()
            && self.tabs.contains_key(id)
            && target
                .data
                .get(&self.current)
                .is_some_and(|d| !d.tabs.contains_key(id))
    }

    pub fn transfer_tab(&mut self, id: &str, target: &mut Self) {
        assert!(self.can_transfer(id, target));
        let pinned = self.locate(id).as_deref() != Some("today");
        let tab = self.tabs[id].clone();
        self.remove_tabs(&[id.to_owned()], false);
        target.current.clone_from(&self.current);
        target.tabs.insert(id.to_owned(), tab);
        let layout = target.layout_mut();
        let list = if pinned {
            &mut layout.pinned
        } else {
            &mut layout.today
        };
        list.insert(0, id.to_owned());
        target.activate(id, false);
    }

    pub fn close_tabs(&mut self, ids: &[String]) {
        self.remove_tabs(ids, true);
    }
    fn remove_tabs(&mut self, ids: &[String], archive: bool) {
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
                && archive
                && !self.is_private()
            {
                let group = self.layout().group(id).cloned();
                self.archive.insert(
                    0,
                    ArchiveEntry {
                        tab,
                        group,
                        whole: false,
                        time_ms: now_ms(),
                        space_id: current_space_id.clone(),
                    },
                );
            }
        }
        self.archive.truncate(150);
        self.repair_selection(neighbor);
    }

    pub(crate) fn finish_group_close(&mut self, space: &str, group: crate::split::Group) {
        if let Some(data) = self.data.get_mut(space) {
            for entry in &mut data.archive {
                if group.tree.contains(&entry.tab.id) {
                    entry.group = Some(group.clone());
                    entry.whole = true;
                }
            }
        }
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
        let entry = self.archive.remove(idx);
        let mut target = entry.tab.id.clone();
        let group = entry.group;
        let mut tabs = vec![entry.tab];
        if entry.whole
            && let Some(g) = &group
        {
            for member in g.tree.ids() {
                if let Some(i) = self
                    .archive
                    .iter()
                    .position(|e| e.whole && e.tab.id == member && e.group.as_ref() == Some(g))
                {
                    tabs.push(self.archive.remove(i).tab);
                }
            }
        }
        for mut tab in tabs {
            tab.home = None;
            tab.sleeping = false;
            tab.suspended_at = None;
            self.layout_mut().today.insert(0, tab.id.clone());
            self.tabs.insert(tab.id.clone(), tab);
        }
        if let Some(mut g) = group {
            let members = g.tree.ids();
            // Reattach only if the surviving panes still form the original subtree.
            // An undo must never silently replace a layout created in the meantime.
            let mut survivors = g.tree.clone();
            let present = survivors.retain_members(|id| id != target);
            let unchanged = if entry.whole {
                members.iter().all(|id| self.layout().group(id).is_none())
            } else if present && !matches!(survivors, crate::split::Tree::Page(_)) {
                self.layout()
                    .group(&survivors.ids()[0])
                    .is_some_and(|old| old.tree == survivors)
            } else {
                members.iter().all(|id| self.layout().group(id).is_none())
            };
            if unchanged
                && (2..=4).contains(&members.len())
                && members.iter().all(|id| self.tabs.contains_key(id))
            {
                for id in &members {
                    self.layout_mut().ungroup(id);
                }
                if entry.whole && members.contains(&g.focus) {
                    target = g.focus.clone();
                }
                g.solo = false;
                self.layout_mut().groups.push(g);
            }
        }
        self.activate(&target, false);
    }

    pub fn move_group(&mut self, id: &str, to: Placement) {
        let Some(g) = self.layout().group(id) else {
            return self.move_item(id, to);
        };
        let mut ids = g.tree.ids();
        if let Some(i) = ids.iter().position(|x| x == &g.anchor) {
            ids.swap(0, i);
        }
        let mut dest = to;
        for member in ids {
            self.move_item(&member, dest.clone());
            let list = match dest.list.as_str() {
                "today" => &self.layout().today,
                "pinned" => &self.layout().pinned,
                _ => match self.folders.get(&dest.list) {
                    Some(f) => &f.items,
                    None => return,
                },
            };
            dest.index = list.iter().position(|x| x == &member).map(|i| i + 1);
        }
    }

    pub fn remove_current_space(&mut self) {
        if self.spaces.len() < 2 || self.downloads.iter().any(|d| d.active()) {
            return;
        }
        let cur = self.current.clone();
        self.removed_spaces.insert(cur.clone());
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

    pub fn save_group(&mut self, target: Option<&str>) -> Option<String> {
        if self.is_private() {
            return None;
        }
        let mut g = self.layout().current_group()?.clone();
        let ids = g.tree.ids();
        let mut links = vec![];
        for id in &ids {
            let key = self.uid("bm");
            let t = self.tabs.get(id)?;
            links.push(BookmarkNode::Link(BookmarkItem {
                id: key,
                title: t.title(),
                url: t.url().to_string(),
            }));
        }
        let folder = if let Some(id) = target {
            let f = self.find_bookmark_folder(id)?;
            // Never overwrite a folder to which the user has added other bookmarks.
            if !f.intact() {
                return None;
            }
            id.to_owned()
        } else {
            let title = self.active_tab()?.title();
            self.create_bookmark_folder(trf!("{} · {} 页", title, ids.len()), "bm-root")
        };
        let f = find_bookmark_folder_mut(&mut self.bookmarks, &folder)?;
        let remap = |v: &mut String| {
            if let Some(i) = ids.iter().position(|id| v == id) {
                *v = links[i].id().into();
            }
        };
        g.tree.edit(&mut |id| remap(id));
        remap(&mut g.focus);
        remap(&mut g.anchor);
        g.solo = false;
        f.saved = Some(g);
        f.expanded = false;
        f.children = links;
        Some(folder)
    }

    pub fn open_group(&mut self, folder: &str) -> Vec<(String, String)> {
        let Some(f) = self.find_bookmark_folder(folder).cloned() else {
            return vec![];
        };
        let links: Vec<_> = f
            .children
            .iter()
            .filter_map(|n| {
                if let BookmarkNode::Link(l) = n {
                    Some(l)
                } else {
                    None
                }
            })
            .take(4)
            .collect();
        if links.len() < 2 {
            return vec![];
        }
        let pages = links
            .iter()
            .map(|link| {
                let id = self.open_tab(link.url.clone(), "today", false, Some(link.title.clone()));
                (id, link.url.clone())
            })
            .collect::<Vec<_>>();
        let ids = pages.iter().map(|p| p.0.clone()).collect::<Vec<_>>();
        let group = if f.intact() {
            let mut g = f.saved.unwrap();
            let remap = |v: &mut String| {
                if let Some(i) = links.iter().position(|l| l.id == *v) {
                    *v = ids[i].clone();
                }
            };
            g.tree.edit(&mut |id| remap(id));
            remap(&mut g.focus);
            remap(&mut g.anchor);
            g
        } else {
            crate::split::Group::new(
                crate::split::Tree::template(&ids, if ids.len() == 4 { 4 } else { 0 }),
                ids[0].clone(),
                ids[0].clone(),
            )
        };
        let focus = group.focus.clone();
        self.layout_mut().groups.push(group);
        self.activate(&focus, false);
        pages
    }

    pub fn create_bookmark_folder(&mut self, name: String, parent_id: &str) -> String {
        let id = self.uid("bmf");
        let folder = BookmarkNode::Folder(BookmarkFolder {
            saved: None,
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
            .map(|item| (item, tr("高频收藏").to_string()))
            .collect();
        collect_all_bookmarks(&self.bookmarks, tr("收藏夹"), &mut out);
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

// Expansion is stored in the tree for session restore, but belongs to the
// window. Avoid cloning the tree on every notification when only folds differ.
fn sync_bookmarks(local: &mut Vec<BookmarkNode>, source: &[BookmarkNode]) -> bool {
    fn same_content(a: &[BookmarkNode], b: &[BookmarkNode]) -> bool {
        a.len() == b.len()
            && a.iter().zip(b).all(|(a, b)| match (a, b) {
                (BookmarkNode::Folder(a), BookmarkNode::Folder(b)) => {
                    a.id == b.id && a.name == b.name && same_content(&a.children, &b.children)
                }
                _ => a == b,
            })
    }
    if same_content(local, source) {
        return false;
    }

    // Match by ID even when a folder was moved to a different parent.
    fn remember<'a>(nodes: &'a [BookmarkNode], folds: &mut HashMap<&'a str, bool>) {
        for node in nodes {
            if let BookmarkNode::Folder(f) = node {
                folds.insert(&f.id, f.expanded);
                remember(&f.children, folds);
            }
        }
    }
    fn restore(nodes: &mut [BookmarkNode], folds: &HashMap<&str, bool>) {
        for node in nodes {
            if let BookmarkNode::Folder(f) = node {
                if let Some(open) = folds.get(f.id.as_str()) {
                    f.expanded = *open;
                }
                restore(&mut f.children, folds);
            }
        }
    }
    let mut folds = HashMap::new();
    remember(local, &mut folds);
    let mut next = source.to_vec();
    restore(&mut next, &folds);
    *local = next;
    true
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
    fn transfer_repairs_split_and_preserves_space_and_pins() {
        let mut a = Workspace::initial();
        let one = a.open_tab("https://a.test".into(), "today", false, None);
        let two = a.open_tab("https://b.test".into(), "pinned", true, Some("B".into()));
        let mut b = a.new_window();
        b.create_space("Other".into(), SpaceIcon::Box);
        assert!(!a.can_transfer(&two, &Workspace::private()));
        a.transfer_tab(&two, &mut b);
        assert_eq!(a.layout().active, one);
        assert!(
            a.layout().current_group().is_none()
                && a.archive.is_empty()
                && !a.tabs.contains_key(&two)
        );
        assert_eq!(b.current, a.current);
        assert_eq!(b.layout().active, two);
        assert_eq!(b.locate(&two).as_deref(), Some("pinned"));
        assert_eq!(b.tabs[&two].name.as_deref(), Some("B"));
        b.transfer_tab(&two, &mut a);
        assert!(b.tabs.is_empty() && b.layout().active.is_empty());
        assert_eq!(a.tabs.len(), 2);
    }
    #[test]
    fn private_window_transfers_keep_both_tabs() {
        let (mut a, mut b) = (Workspace::private(), Workspace::private());
        let id = a.open_tab("https://a.test".into(), "today", false, None);
        b.open_tab("https://b.test".into(), "today", false, None);
        a.transfer_tab(&id, &mut b);
        assert_eq!(b.tabs.len(), 2);
        assert!(a.tabs.is_empty() && a.archive.is_empty());
    }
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
        assert!(private.layout().current_group().is_some());
        normal.include_tabs(&private, false);
        assert_eq!(normal.tabs.len(), 1);
        private.close_page(&second);
        assert_eq!(private.layout().active, first);
        assert!(private.layout().current_group().is_none());
        private.close_page(&first);
        assert!(private.archive.is_empty() && private.tabs.is_empty());
        let tmp = tempfile::tempdir()?;
        let (mut store, _) = crate::storage::Store::open(tmp.path().to_owned())?;
        assert!(store.save(&private).is_err());
        Ok(())
    }
    #[test]
    fn bookmark_folds_stay_local_across_content_changes() {
        let mut a = Workspace::initial();
        let parent = a.create_bookmark_folder("Parent".into(), "bm-root");
        let child = a.create_bookmark_folder("Child".into(), &parent);
        a.set_all_bookmark_folders_expanded(false);
        a.bookmarks_expanded = false;
        let mut b = a.new_window();
        assert!(!b.bookmarks_expanded && !b.find_bookmark_folder(&child).unwrap().expanded);
        b.set_all_bookmark_folders_expanded(true);
        assert!(!a.sync_shared(&b));
        assert!(!b.sync_shared(&a));
        assert!(b.bookmarks_expanded && b.find_bookmark_folder(&child).unwrap().expanded);
        let link = b.add_bookmark_item("Test".into(), "https://test.example".into(), &child);
        b.move_bookmark(&child, "bm-root", Some(0));
        assert!(a.sync_shared(&b));
        assert!(!a.bookmarks_expanded);
        assert!(!a.find_bookmark_folder(&parent).unwrap().expanded);
        assert!(!a.find_bookmark_folder(&child).unwrap().expanded);
        assert_eq!(a.find_bookmark_parent(&child), Some(("bm-root".into(), 0)));
        assert!(a.find_bookmark_link(&link).is_some());
        a.remove_bookmark_node(&link);
        assert!(b.sync_shared(&a));
        assert!(b.find_bookmark_link(&link).is_none());
        assert!(b.bookmarks_expanded && b.find_bookmark_folder(&child).unwrap().expanded);
        assert!(!a.sync_shared(&b));
    }

    #[test]
    fn toolbar_position_is_inherited_once_and_stays_local() {
        let mut a = Workspace::initial();
        a.toolbar_mode = ToolbarMode::Sidebar;
        let mut b = a.new_window();
        assert_eq!(b.toolbar_mode, ToolbarMode::Sidebar);
        b.toolbar_mode = ToolbarMode::Top;
        assert!(!a.sync_shared(&b));
        assert_eq!(a.toolbar_mode, ToolbarMode::Sidebar);
        a.preferences.hide_download_strip = true;
        assert!(b.sync_shared(&a));
        assert!(b.preferences.hide_download_strip);
        assert_eq!(b.toolbar_mode, ToolbarMode::Top);
        assert_eq!(b.new_window().toolbar_mode, ToolbarMode::Top);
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
