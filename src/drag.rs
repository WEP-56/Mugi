use crate::i18n::tr;
use crate::split::Edge;
use crate::{CommandMode, MugiApp, workspace::Placement};
use gpui::{
    AnyElement, Bounds, Context, Pixels, Point, Render, Window, canvas, div, point, prelude::*, px,
    rgb,
};
use std::time::{Duration, Instant};
use std::{cell::RefCell, rc::Rc};

pub fn link(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.chars().any(char::is_control)
        || !matches!(
            s.split_once(':')?.0.to_ascii_lowercase().as_str(),
            "http" | "https"
        )
    {
        return None;
    }
    crate::sites::parse_address(s)
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Zone {
    Address,
    List(String),
    Tab(String),
    Folder(String),
    Bookmarks(String),
    BookmarkFolder(String),
    Bookmark(String),
    Favorite(String),
    Tail,
    Split(String),
    SplitButton(String),
    Member(String),
    Pane(String, Edge, bool),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Landing {
    zone: Zone,
    after: bool,
    bounds: Bounds<Pixels>,
    // A deliberate pause in the center of a tab offers a split instead of sorting.
    split_row: Option<Bounds<Pixels>>,
}
pub enum External {
    Over(String, Point<Pixels>),
    Commit(String, Landing, String),
    File(String, String),
    Leave,
}
#[derive(Default)]
pub struct Layout {
    pub space: String,
    pub scale: f32,
    pub rows: Vec<(Bounds<Pixels>, Zone)>,
    pub blocked: bool,
    pub note_drop: bool,
    pub favorites_full: bool,
    pub compact: bool,
}
impl Layout {
    pub fn logical(&self, x: i32, y: i32) -> Point<Pixels> {
        point(px(x as f32 / self.scale), px(y as f32 / self.scale))
    }
    pub fn target(&self, pos: Point<Pixels>) -> Option<Landing> {
        if self.blocked {
            return None;
        }
        // Snap the padding between rows. The scroll viewport is a fallback target
        // only below the final visible row, never over the headers or dock.
        let viewport = self
            .rows
            .iter()
            .find(|(_, z)| *z == Zone::Tail)
            .map(|(b, _)| *b);
        let mut tail = None;
        let mut nearest = None;
        let mut distance = px(10.);
        for (r, z) in self.rows.iter().rev() {
            if *z == Zone::Tail {
                continue;
            }
            if r.contains(&pos) {
                nearest = Some((r, z));
                break;
            }
            if matches!(
                z,
                Zone::Address | Zone::SplitButton(_) | Zone::Pane(..) | Zone::Member(_)
            ) {
                continue;
            }
            if matches!(z, Zone::Favorite(_)) {
                if pos.y >= r.top()
                    && pos.y <= r.bottom()
                    && pos.x >= r.left() - px(4.)
                    && pos.x <= r.right() + px(4.)
                {
                    nearest = Some((r, z));
                    break;
                }
                continue;
            }
            if !viewport.is_some_and(|v| v.contains(&pos)) {
                continue;
            }
            if tail.is_none() {
                tail = Some(*r);
            }
            let gap = (r.top() - pos.y).max(pos.y - r.bottom()).max(px(0.));
            if gap < distance {
                nearest = Some((r, z));
                distance = gap;
            }
        }
        let Some((row, zone)) = nearest else {
            let mut b = tail?;
            if pos.y < b.bottom() {
                return None;
            }
            b.origin.y += b.size.height;
            b.size.height = px(2.);
            return Some(Landing {
                zone: Zone::Tail,
                after: true,
                bounds: b,
                split_row: None,
            });
        };
        if let Zone::Pane(id, _, full) = zone {
            let mut bounds = *row;
            let x = f32::from(pos.x - row.left()) / f32::from(row.size.width);
            let y = f32::from(pos.y - row.top()) / f32::from(row.size.height);
            let edge = if *full || x.min(1. - x).min(y.min(1. - y)) >= 0.25 {
                Edge::Center
            } else if x.min(1. - x) < y.min(1. - y) {
                if x < 0.5 { Edge::Left } else { Edge::Right }
            } else if y < 0.5 {
                Edge::Top
            } else {
                Edge::Bottom
            };
            match edge {
                Edge::Left | Edge::Right => {
                    bounds.size.width = bounds.size.width * 0.5;
                    if edge == Edge::Right {
                        bounds.origin.x += bounds.size.width;
                    }
                }
                Edge::Top | Edge::Bottom => {
                    bounds.size.height = bounds.size.height * 0.5;
                    if edge == Edge::Bottom {
                        bounds.origin.y += bounds.size.height;
                    }
                }
                Edge::Center => {}
            }
            return Some(Landing {
                zone: Zone::Pane(id.clone(), edge, *full),
                bounds,
                after: false,
                split_row: None,
            });
        }
        let mut bounds = *row;
        let mut after = pos.y > row.origin.y + row.size.height * 0.5;
        let mut zone = zone.clone();
        let split_row = (matches!(zone, Zone::Tab(_))
            && pos.y > row.top() + row.size.height * 0.25
            && pos.y < row.bottom() - row.size.height * 0.25
            && row.contains(&pos))
        .then_some(*row);
        if pos.y < row.top() + px(7.) || pos.y > row.bottom() - px(7.) {
            zone = match zone {
                Zone::Folder(id) => Zone::Tab(id),
                Zone::BookmarkFolder(id) => Zone::Bookmark(id),
                other => other,
            };
        }
        if matches!(zone, Zone::Favorite(_)) && !self.compact {
            after = pos.x > row.left() + row.size.width * 0.5;
            if after {
                bounds.origin.x += bounds.size.width - px(3.);
            }
            bounds.size.width = px(3.);
        } else if matches!(zone, Zone::Tab(_) | Zone::Bookmark(_) | Zone::Favorite(_)) {
            if after {
                bounds.origin.y += bounds.size.height - px(2.);
            }
            bounds.size.height = px(2.);
        }
        Some(Landing {
            zone,
            after,
            bounds,
            split_row,
        })
    }
    pub fn external_target(&self, pos: Point<Pixels>) -> Option<Landing> {
        self.target(pos)
            .filter(|l| !(self.favorites_full && matches!(l.zone, Zone::Favorite(_))))
    }
}
#[derive(Clone)]
pub struct Item {
    pub whole: bool,
    pub space: String,
    pub id: String,
    pub title: String,
    pub url: Option<String>,
}
pub struct Preview {
    ghost: Option<crate::drag_ghost::Ghost>,
    title: String,
    offset: Pixels,
}

pub fn preview(
    item: &Item,
    grab: Point<Pixels>,
    window: &mut Window,
    cx: &mut gpui::App,
) -> gpui::Entity<Preview> {
    cx.new(|_| Preview {
        ghost: crate::drag_ghost::Ghost::new(&item.title, window.scale_factor()),
        title: item.title.clone(),
        offset: grab.y,
    })
}

impl Render for Preview {
    fn render(&mut self, w: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if let Some(ghost) = &self.ghost {
            ghost.follow();
            return div();
        }
        // GPUI anchors the preview at the source row's grab offset. Leave the
        // destination and its insertion mark visible on either side of the pointer.
        let below = w.mouse_position().y < w.viewport_size().height - px(66.);
        div()
            .relative()
            .top(self.offset + px(if below { 24. } else { -54. }))
            .shadow_sm()
            .opacity(0.92)
            .px_3()
            .py_1()
            .max_w(px(220.))
            .truncate()
            .rounded_md()
            .bg(rgb(0x36363a))
            .text_color(rgb(0xffffff))
            .text_size(px(13.))
            .child(self.title.clone())
    }
}

#[derive(Default)]
pub struct DragState {
    pub layout: Rc<RefCell<Layout>>,
    landing: Option<Landing>,
    pub pointer: Option<Point<Pixels>>,
    pub item: Option<Item>,
    hovering: Option<(Zone, Instant)>,
    pub expanded: std::collections::HashSet<String>,
    timer: Option<gpui::Task<()>>,
    page_hint: Option<gpui::Task<()>>,
}
impl DragState {
    pub fn clear(&mut self) {
        self.page_hint = None;
        self.timer = None;
        self.pointer = None;
        self.item = None;
        self.landing = None;
        self.hovering = None;
        self.expanded.clear();
    }
    pub fn over_split_button(&self) -> bool {
        matches!(
            self.landing.as_ref().map(|l| &l.zone),
            Some(Zone::SplitButton(_))
        )
    }
    fn split(&self, mut target: Landing) -> Landing {
        if let (Zone::Tab(id), Some(bounds), Some((zone, since))) =
            (&target.zone, target.split_row, &self.hovering)
        {
            if *zone == target.zone && since.elapsed() >= Duration::from_millis(510) {
                target.zone = Zone::Split(id.clone());
                target.bounds = bounds;
            }
        }
        target
    }
}
impl MugiApp {
    // WebView2 owns the page HWND. Before the pointer reaches native chrome
    // it may only suggest a highlight. OLE alone supplies and validates the URL.
    pub fn page_drag_hint(&mut self, on: bool, cx: &mut Context<Self>) {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON,
        };
        let held = || unsafe {
            GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 && GetAsyncKeyState(VK_ESCAPE.0 as i32) >= 0
        };
        if !on {
            self.drag.page_hint = None;
        } else if self.drag.pointer.is_none() && self.drag.page_hint.is_none() && held() {
            self.drag.page_hint = Some(cx.spawn(async move |weak, cx| {
                // A cancelled native drag need not send dragend to the document.
                while held() {
                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;
                }
                let _ = weak.update(cx, |this, cx| {
                    this.drag.page_hint = None;
                    cx.notify();
                });
            }));
        }
    }
    pub fn split_offer(&self) -> bool {
        if self.panel.is_some() || self.editing.is_some() || self.activity.fullscreen.active() {
            return false;
        }
        let Some(active) = self.workspace.active_tab() else {
            return false;
        };
        if self.drag.pointer.is_none() {
            return self.drag.page_hint.is_some();
        }
        self.drag
            .item
            .as_ref()
            .is_none_or(|item| self.accepts(item, &Zone::SplitButton(active.id.clone())))
    }
    pub fn init_drop(window: &mut Window, cx: &mut Context<Self>) -> DragState {
        let drag = DragState::default();
        let (tx, rx) = async_channel::unbounded();
        if let Ok(hwnd) = crate::hwnd(window) {
            if let Err(error) = crate::ole::register(hwnd, drag.layout.clone(), tx) {
                tracing::warn!(%error,"URL drop unavailable");
            }
        }
        cx.spawn_in(window, async move |weak, cx| {
            while let Ok(event) = rx.recv().await {
                if weak
                    .update_in(cx, |this, w, cx| match event {
                        External::File(space, url)
                            if space == this.workspace.current
                                && this.panel.is_none()
                                && !this.in_setup() =>
                        {
                            this.drag.clear();
                            this.open_local(&url, true, w, cx);
                        }
                        External::Over(space, pos) if space == this.workspace.current => {
                            this.track_drag(pos, None, cx);
                        }
                        External::Commit(space, landing, url)
                            if space == this.workspace.current =>
                        {
                            this.finish_drop(None, Some(url), Some(landing), cx);
                        }
                        _ if this.drag.pointer.is_some() && this.drag.item.is_none() => {
                            this.drag.clear();
                            cx.notify();
                        }
                        _ => {}
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        drag
    }
    pub fn drop_zone(&self, zone: Zone) -> AnyElement {
        let layout = self.drag.layout.clone();
        let split_button = matches!(zone, Zone::SplitButton(_));
        canvas(
            move |bounds, w, _| {
                let bounds = bounds.intersect(&w.content_mask().bounds);
                if bounds.size.height > px(0.) && bounds.size.width > px(0.) {
                    layout.borrow_mut().rows.push((bounds, zone));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        // Include the upper-right badge throughout its bounce, even after
        // the pointer enters and the badge settles into its ready state.
        .when(split_button, |d| d.top(px(-8.)).right(px(-4.)))
        .into_any_element()
    }
    pub fn drag_item(&self, id: &str, title: &str) -> Item {
        Item {
            whole: false,
            space: self.workspace.current.clone(),
            id: id.into(),
            title: title.into(),
            url: None,
        }
    }
    pub fn drop_internal(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        let landing = self.drag.layout.borrow().target(window.mouse_position());
        self.finish_drop(Some(item), None, landing, cx);
    }
    pub fn landing_line(&self) -> Option<AnyElement> {
        let landing = self.drag.landing.as_ref()?;
        let w = &self.workspace;
        let full = |id: &str| {
            w.layout()
                .group(id)
                .is_some_and(|g| g.tree.ids().len() == 4)
        };
        if matches!(&landing.zone, Zone::SplitButton(id) if !full(id)) {
            return None; // The button paints its own drop feedback.
        }
        let b = landing.bounds;
        let (label, pane) =
            match &landing.zone {
                Zone::Pane(id, edge, _) => {
                    let swap = self.drag.item.as_ref().is_some_and(|i| {
                        w.layout().group(&i.id).is_some_and(|g| g.tree.contains(id))
                    });
                    (
                        if swap {
                            tr("交换位置")
                        } else if *edge == Edge::Center {
                            if w.layout().group(id).is_some() {
                                tr("替换此页")
                            } else {
                                tr("切换页面")
                            }
                        } else {
                            tr("分屏打开")
                        },
                        true,
                    )
                }
                Zone::Split(id) | Zone::Member(id) | Zone::SplitButton(id) => (
                    if self.drag.item.as_ref().is_some_and(|i| {
                        w.layout().group(&i.id).is_some_and(|g| g.tree.contains(id))
                    }) {
                        tr("交换")
                    } else if full(id) {
                        tr("替换")
                    } else {
                        tr("分屏打开")
                    },
                    false,
                ),
                _ => ("", false),
            };
        let split = !label.is_empty();
        let line = b.size.height <= px(3.) || b.size.width <= px(3.);
        let theme = crate::theme::Theme::for_mode(w.theme);
        let color: gpui::Hsla = rgb(if theme.is_dark() { 0x92b5ff } else { 0x2456cc }).into();
        Some(
            div()
                .absolute()
                .left(b.origin.x)
                .top(b.origin.y)
                .w(b.size.width)
                .h(b.size.height)
                .rounded_md()
                .bg(color.opacity(if line { 1. } else { 0.23 }))
                .when(!line, |d| d.border_1().border_color(color))
                .when(pane, |d| d.child(self.overlay_marker(6., color)))
                .when(split, |d| {
                    d.flex()
                        .items_center()
                        .when(pane, |d| d.justify_center())
                        .when(!pane, |d| d.justify_end())
                        .pr_1()
                        .child(
                            div()
                                .rounded_md()
                                .bg(rgb(0x315bc2))
                                .px_2()
                                .py_1()
                                .text_xs()
                                .text_color(rgb(0xffffff))
                                .child(label),
                        )
                })
                .into_any_element(),
        )
    }
    fn accepts(&self, item: &Item, zone: &Zone) -> bool {
        if item.space != self.workspace.current {
            return false;
        }
        let id = &item.id;
        let w = &self.workspace;
        if item.whole {
            return matches!(
                zone,
                Zone::Tail | Zone::Folder(_) | Zone::List(_) | Zone::Tab(_)
            );
        }
        if let Zone::Pane(dest, ..)
        | Zone::Member(dest)
        | Zone::Split(dest)
        | Zone::SplitButton(dest) = zone
        {
            if id == dest || w.layout().group(id).is_some_and(|g| !g.tree.contains(dest)) {
                return false;
            }
            if !(item.url.is_some()
                || w.tabs.contains_key(id)
                || w.find_bookmark_link(id).is_some())
            {
                return false;
            }
        }
        if let Zone::SplitButton(active) = zone {
            return w.layout().active == *active
                && id != active
                && (item.url.is_some()
                    || w.tabs.contains_key(id)
                    || w.find_bookmark_link(id).is_some());
        }
        if item.url.is_some() {
            return !matches!(zone, Zone::Address)
                && !(matches!(zone, Zone::Favorite(_)) && w.favorites.len() >= 8);
        }
        if w.folders.contains_key(id) {
            return match zone {
                Zone::List(list) => list == "pinned",
                Zone::Tab(dest) => id != dest && w.locate(dest).as_deref() == Some("pinned"),
                _ => false,
            };
        }
        if !w.tabs.contains_key(id) && w.find_bookmark_folder(id).is_some() {
            let parent = match zone {
                Zone::Bookmarks(p) | Zone::BookmarkFolder(p) => p.clone(),
                Zone::Bookmark(dest) if dest != id => match w.find_bookmark_parent(dest) {
                    Some((p, _)) => p,
                    _ => return false,
                },
                _ => return false,
            };
            return parent != "bm-favorites"
                && *id != parent
                && !w.is_bookmark_descendant(id, &parent);
        }
        match zone {
            Zone::Favorite(dest) => {
                id != dest && (w.favorites.len() < 8 || w.favorites.iter().any(|f| f.id == *id))
            }
            Zone::Tab(dest) | Zone::Bookmark(dest) | Zone::Split(dest) => id != dest,
            _ => true,
        }
    }
    pub fn track_drag(&mut self, pos: Point<Pixels>, item: Option<&Item>, cx: &mut Context<Self>) {
        if self.panel.is_some()
            || self.editing.is_some()
            || self.activity.fullscreen.active()
            || self.in_setup()
        {
            return;
        }
        if self.drag.pointer.is_none() {
            // Wake the split button even when entering through an empty spacer.
            self.drag.page_hint = None;
            cx.notify();
        }
        self.drag.pointer = Some(pos);
        self.drag.item = item.cloned();
        let m = self.metrics();
        if !self.peek
            && (!self.sidebar_open || m.narrow)
            && pos.x >= px(0.)
            && pos.x <= px(m.rail + 2.)
            && pos.y >= px(m.bar)
            && pos.y < px(m.height)
        {
            self.peek = true;
            self.motion.drag_drawer = true;
            cx.notify();
        }
        self.update_landing(pos, cx);
        if self.drag.timer.is_some() {
            return;
        }
        self.drag.timer = Some(cx.spawn(async move |weak, cx| {
            let mut tick = Instant::now();
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let elapsed = tick.elapsed().as_secs_f32().min(0.05);
                tick = Instant::now();
                if !weak
                    .update(cx, |this, cx| {
                        let Some(pos) = this.drag.pointer else {
                            return false;
                        };
                        if (this.drag.item.is_some() && !cx.has_active_drag())
                            || this.drag.layout.borrow().blocked
                        {
                            this.drag.clear();
                            cx.notify();
                            return false;
                        }
                        let bounds = this.sidebar_scroll.bounds();
                        if (this.sidebar_open || this.peek || this.metrics().narrow)
                            && bounds.contains(&pos)
                        {
                            let speed = autoscroll_speed(
                                pos.y.into(),
                                bounds.top().into(),
                                bounds.bottom().into(),
                            );
                            let mut off = this.sidebar_scroll.offset();
                            let next = (off.y - px(speed * elapsed))
                                .clamp(-this.sidebar_scroll.max_offset().y, px(0.));
                            if next != off.y {
                                off.y = next;
                                this.sidebar_scroll.set_offset(off);
                                cx.notify();
                            }
                        }
                        // Layout was measured in prepaint on the previous frame. Re-evaluate
                        // even when the cursor has not moved after expansion or scrolling.
                        this.update_landing(pos, cx);
                        true
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        }));
    }
    fn update_landing(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let target = {
            let layout = self.drag.layout.borrow();
            match &self.drag.item {
                None => layout.external_target(pos),
                Some(item) => layout.target(pos).filter(|l| self.accepts(item, &l.zone)),
            }
        };
        let candidate = target.as_ref().and_then(|l| match &l.zone {
            Zone::Tab(_) if l.split_row.is_some() => Some(l.zone.clone()),
            Zone::Folder(_) | Zone::Bookmarks(_) | Zone::BookmarkFolder(_) => Some(l.zone.clone()),
            _ => None,
        });
        if self.drag.hovering.as_ref().map(|(z, _)| z) != candidate.as_ref() {
            self.drag.hovering = candidate.map(|z| (z, Instant::now()));
        }
        if let Some((Zone::Folder(id) | Zone::Bookmarks(id) | Zone::BookmarkFolder(id), since)) =
            &self.drag.hovering
        {
            if since.elapsed() >= Duration::from_millis(420)
                && self.drag.expanded.insert(id.clone())
            {
                cx.notify();
            }
        }
        let next = target
            .map(|l| {
                if self.drag.item.as_ref().is_some_and(|i| i.whole) {
                    l
                } else {
                    self.drag.split(l)
                }
            })
            .filter(|l| {
                self.drag
                    .item
                    .as_ref()
                    .is_none_or(|i| self.accepts(i, &l.zone))
            });
        if next != self.drag.landing {
            self.drag.landing = next;
            cx.notify();
        }
    }
    fn finish_drop(
        &mut self,
        item: Option<&Item>,
        external: Option<String>,
        target: Option<Landing>,
        cx: &mut Context<Self>,
    ) {
        let landing = target.map(|l| {
            if item.is_some_and(|i| i.whole) {
                l
            } else {
                self.drag.split(l)
            }
        });
        self.drag.clear();
        cx.notify();
        let Some(landing) = landing else { return };
        if self.in_setup()
            || self.activity.fullscreen.active()
            || self.editing.is_some()
            || self.panel.is_some()
            || item.is_some_and(|i| !self.accepts(i, &landing.zone))
        {
            return;
        }
        self.receive_drop(item, external, landing, cx);
    }
    fn receive_drop(
        &mut self,
        item: Option<&Item>,
        external: Option<String>,
        landing: Landing,
        cx: &mut Context<Self>,
    ) {
        if self.notes.split()
            && matches!(
                landing.zone,
                Zone::Split(_) | Zone::SplitButton(_) | Zone::Pane(..) | Zone::Member(_)
            )
        {
            return;
        }
        let id = item.map(|i| i.id.as_str()).unwrap_or("");
        let tab = self.workspace.tabs.get(id);
        let bookmark = (!id.is_empty() && tab.is_none())
            .then(|| self.workspace.find_bookmark_link(id))
            .flatten();
        let url = external
            .or_else(|| item.and_then(|i| i.url.clone()))
            .or_else(|| tab.map(|t| t.url().to_string()))
            .or_else(|| bookmark.as_ref().map(|b| b.url.clone()));
        let title = item.map(|i| i.title.clone()).unwrap_or_default();
        let edge = match &landing.zone {
            Zone::Pane(_, e, _) => *e,
            _ => Edge::Right,
        };
        let from_button = matches!(landing.zone, Zone::SplitButton(_));
        let after = usize::from(landing.after);
        match landing.zone {
            Zone::Address => {
                if let Some(url) = url {
                    self.go(&url, CommandMode::Address, None, None, cx);
                }
            }
            Zone::Pane(dest, ..)
            | Zone::Member(dest)
            | Zone::Split(dest)
            | Zone::SplitButton(dest) => {
                let space = self.workspace.layout();
                if !self.workspace.tabs.contains_key(&dest) || (from_button && space.active != dest)
                {
                    return;
                }
                let second = if tab.is_some() {
                    id.to_owned()
                } else if let Some(url) = url {
                    let new_id = self.workspace.open_tab(url.clone(), "today", false, None);
                    self.shell_gets.insert(new_id.clone(), url);
                    new_id
                } else {
                    return;
                };
                let layout = self.workspace.layout_mut();
                if let Some(g) = layout
                    .groups
                    .iter_mut()
                    .find(|g| g.tree.contains(&dest) && g.tree.contains(&second))
                {
                    g.swap(&dest, &second);
                } else {
                    layout.join(&dest, &second, edge);
                }
                self.select_tab(&second, false, cx);
            }
            Zone::Bookmarks(_)
            | Zone::BookmarkFolder(_)
            | Zone::Favorite(_)
            | Zone::Bookmark(_) => {
                let (parent, index) = match landing.zone {
                    Zone::Bookmarks(p) | Zone::BookmarkFolder(p) => (p, None),
                    Zone::Favorite(ref dest) | Zone::Bookmark(ref dest) => {
                        let Some((p, i)) = self.workspace.find_bookmark_parent(dest) else {
                            return;
                        };
                        (p, Some(i + after))
                    }
                    _ => unreachable!(),
                };
                // Keep only the destination path open. Other hover previews vanish
                // with DragState, even when the drop succeeds in a different tree.
                let mut ancestor = parent.clone();
                while let Some((next, _)) = self.workspace.find_bookmark_parent(&ancestor) {
                    self.workspace.set_bookmark_folder_expanded(&ancestor, true);
                    ancestor = next;
                }
                if bookmark.is_some() || self.workspace.find_bookmark_folder(id).is_some() {
                    self.workspace.move_bookmark(id, &parent, index);
                } else if let Some(url) = url {
                    if parent == "bm-favorites" && self.workspace.favorites.len() >= 8 {
                        return;
                    }
                    let new_id = self.workspace.add_bookmark_item(title, url, &parent);
                    if index.is_some() {
                        self.workspace.move_bookmark(&new_id, &parent, index);
                    }
                }
            }
            zone => {
                let (list, index) = match zone {
                    Zone::Tail => ("today".into(), None),
                    Zone::List(list) => (list, Some(0)),
                    Zone::Folder(list) => (list, None),
                    Zone::Tab(dest) => {
                        let Some(list) = self.workspace.locate(&dest) else {
                            return;
                        };
                        let rows = match list.as_str() {
                            "pinned" => &self.workspace.layout().pinned,
                            "today" => &self.workspace.layout().today,
                            _ => &self.workspace.folders[&list].items,
                        };
                        let Some(i) = rows.iter().position(|s| s == &dest) else {
                            return;
                        };
                        (list, Some(i + after))
                    }
                    _ => return,
                };
                let placement = Placement {
                    list: list.clone(),
                    index,
                    space_id: None,
                };
                if tab.is_some() || self.workspace.folders.contains_key(id) {
                    if item.is_some_and(|i| i.whole) {
                        self.workspace.move_group(id, placement);
                    } else {
                        if self.workspace.layout().group(id).is_some() {
                            self.workspace.layout_mut().prune(|member| member != id);
                        }
                        self.workspace.move_item(id, placement);
                    }
                } else if let Some(url) = url {
                    let new_id = self.workspace.open_tab(url.clone(), "today", false, None);
                    self.shell_gets.insert(new_id.clone(), url);
                    self.workspace.move_item(
                        &new_id,
                        Placement {
                            index: index.map(|i| i + usize::from(list == "today")),
                            ..placement
                        },
                    );
                }
            }
        }
        cx.notify();
    }
}

// OpenArc Desktop/openarc-shell/src/ui/window/sidebar_drag.rs (MIT, docs/LICENSE-OpenArc.txt)
const AUTOSCROLL_EDGE: f32 = 32.;
const AUTOSCROLL_SPEED: f32 = 480.;
pub(super) fn autoscroll_speed(y: f32, top: f32, bottom: f32) -> f32 {
    if y < top - 8. || y > bottom + 8. {
        return 0.;
    }
    let edge = AUTOSCROLL_EDGE.min((bottom - top) / 4.);
    if edge <= 0. {
        return 0.;
    }
    if y < top + edge {
        -((top + edge - y) / edge).min(1.) * AUTOSCROLL_SPEED
    } else if y > bottom - edge {
        ((y - bottom + edge) / edge).min(1.) * AUTOSCROLL_SPEED
    } else {
        0.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;
    #[test]
    fn accepts_http_links_only() {
        assert_eq!(
            link("https://example.org/A").as_deref(),
            Some("https://example.org/A")
        );
        for invalid in [
            "javascript:alert(1)",
            "file:///c:/test",
            "https://a.test/\nhttp://b.test",
            "https://user:pw@example.org",
            "plain text",
        ] {
            assert_eq!(link(invalid), None);
        }
    }
    #[test]
    fn scaled_row_and_folder_targets() {
        let mut layout = Layout {
            scale: 1.5,
            ..Default::default()
        };
        let rect = Bounds::new(point(px(10.), px(20.)), size(px(100.), px(36.)));
        layout.rows.push((rect, Zone::Tab("a".into())));
        assert!(!layout.target(layout.logical(30, 38)).unwrap().after);
        assert!(layout.target(layout.logical(30, 72)).unwrap().after);
        layout.rows.push((rect, Zone::Folder("folder".into())));
        assert!(matches!(
            layout.target(layout.logical(30, 38)).unwrap().zone,
            Zone::Tab(_)
        ));
        assert!(matches!(
            layout.target(layout.logical(30, 72)).unwrap().zone,
            Zone::Folder(_)
        ));
        layout.blocked = true;
        assert!(layout.target(layout.logical(30, 72)).is_none());
    }
    #[test]
    fn edge_scrolling_stops_outside() {
        assert!(autoscroll_speed(11., 10., 300.) < 0.);
        assert!(autoscroll_speed(295., 10., 300.) > 0.);
        assert_eq!(autoscroll_speed(90., 10., 300.), 0.);
        assert_eq!(autoscroll_speed(320., 10., 300.), 0.);
    }

    fn rect(left: f32, top: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(left), px(top)), size(px(w), px(h)))
    }
    #[test]
    fn bookmark_edges_gaps_and_blank_tail() {
        let mut layout = Layout::default();
        layout.rows.push((rect(0., 100., 200., 300.), Zone::Tail));
        layout.rows.push((
            rect(10., 100., 180., 32.),
            Zone::BookmarkFolder("dir".into()),
        ));
        layout
            .rows
            .push((rect(10., 136., 180., 32.), Zone::List("today".into())));
        let target = |y| layout.target(point(px(50.), px(y))).unwrap();
        assert_eq!(target(102.).zone, Zone::Bookmark("dir".into()));
        assert!(!target(102.).after);
        assert_eq!(target(117.).zone, Zone::BookmarkFolder("dir".into()));
        assert_eq!(target(130.).zone, Zone::Bookmark("dir".into()));
        assert!(target(130.).after);
        assert_eq!(target(135.).zone, Zone::List("today".into()));
        assert_eq!(target(310.).zone, Zone::Tail);
        assert!(layout.target(point(px(225.), px(300.))).is_none());
    }
    #[test]
    fn split_pane_hotspots_and_full_replacement() {
        let mut l = Layout::default();
        l.rows.push((
            rect(100., 10., 400., 200.),
            Zone::Pane("a".into(), Edge::Center, false),
        ));
        for (x, y, e) in [
            (120., 100., Edge::Left),
            (470., 100., Edge::Right),
            (300., 13., Edge::Top),
            (300., 201., Edge::Bottom),
            (350., 100., Edge::Center),
        ] {
            let hit = l.target(point(px(x), px(y))).unwrap();
            assert_eq!(hit.zone, Zone::Pane("a".into(), e, false));
            assert!(hit.bounds.contains(&point(px(x), px(y))));
        }
        l.rows[0].1 = Zone::Pane("a".into(), Edge::Center, true);
        let hit = l.target(point(px(101.), px(60.))).unwrap();
        assert_eq!(hit.zone, Zone::Pane("a".into(), Edge::Center, true));
        assert_eq!(hit.bounds, l.rows[0].0);
    }
    #[test]
    fn split_button_is_immediate_and_does_not_capture_sidebar_gaps() {
        let mut layout = Layout {
            scale: 1.5,
            ..Default::default()
        };
        let button = Zone::SplitButton("current".into());
        layout.rows.push((rect(0., 96., 240., 580.), Zone::Tail));
        layout.rows.push((rect(12., 54., 218., 32.), Zone::Address));
        layout
            .rows
            .push((rect(203., 48., 32., 36.), button.clone()));
        let pos = layout.logical(330, 105);
        assert_eq!(layout.target(pos).unwrap().zone, button);
        let landing = layout.external_target(pos).unwrap();
        assert_eq!(landing.zone, button);
        assert_eq!(DragState::default().split(landing).zone, button);
        assert_eq!(
            layout.target(layout.logical(150, 105)).unwrap().zone,
            Zone::Address
        );
        assert!(layout.target(layout.logical(330, 150)).is_none());
        layout.blocked = true;
        assert!(layout.external_target(pos).is_none());
    }
    #[test]
    fn favorite_half_and_capacity() {
        let mut layout = Layout::default();
        layout
            .rows
            .push((rect(10., 30., 50., 46.), Zone::Favorite("fav".into())));
        let right = point(px(55.), px(33.));
        assert!(layout.target(right).unwrap().after);
        assert!(!layout.target(point(px(12.), px(70.))).unwrap().after);
        layout.favorites_full = true;
        assert!(layout.external_target(right).is_none());
        assert!(layout.target(right).is_some());
        layout.compact = true;
        assert!(!layout.target(right).unwrap().after);
    }
    #[test]
    fn split_only_after_dwell_on_same_tab_and_cancel_resets() {
        let mut state = DragState::default();
        let tab = Zone::Tab("one".into());
        state
            .layout
            .borrow_mut()
            .rows
            .push((rect(0., 10., 120., 40.), tab.clone()));
        let row = |y| state.layout.borrow().target(point(px(20.), px(y))).unwrap();
        let center = row(30.);
        let top = row(13.);
        state.hovering = Some((tab.clone(), Instant::now()));
        assert_eq!(state.split(center.clone()).zone, tab);
        state.hovering = Some((tab.clone(), Instant::now() - Duration::from_secs(1)));
        assert_eq!(state.split(top).zone, tab);
        assert_eq!(state.split(center.clone()).zone, Zone::Split("one".into()));
        state.expanded.insert("folder".into());
        state.clear();
        assert!(state.expanded.is_empty());
        assert_eq!(state.split(center).zone, tab);
    }
}
