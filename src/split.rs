//! A group owns geometry only. Page identity and WebView lifetimes stay with tabs.
use crate::workspace::TabLayout;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Tree {
    Page(String),
    Cut {
        vertical: bool,
        ratio: f32,
        children: Box<[Tree; 2]>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub tree: Tree,
    pub anchor: String,
    pub focus: String,
    #[serde(skip)]
    pub solo: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
    pub key: u8,
    pub area: Rect,
    pub bar: Rect,
    pub vertical: bool,
}
#[derive(Default)]
pub struct Plan<'a> {
    pub pages: Vec<(&'a str, Rect)>,
    pub handles: Vec<Handle>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
    Center,
}

impl Rect {
    pub fn size(w: f32, h: f32) -> Self {
        Self { x: 0., y: 0., w, h }
    }
    fn cut(self, vertical: bool, ratio: f32, gap: f32) -> [Self; 3] {
        let size = if vertical { self.w } else { self.h };
        let gap = gap.min(size * 0.25);
        let avail = size - gap;
        let first = avail * ratio;
        let mut pos = 0.;
        [first, gap, avail - first].map(|length| {
            let r = if vertical {
                Self {
                    x: self.x + pos,
                    w: length,
                    ..self
                }
            } else {
                Self {
                    y: self.y + pos,
                    h: length,
                    ..self
                }
            };
            pos += length;
            r
        })
    }
}

impl Handle {
    pub fn fraction(self, x: f32, y: f32) -> f32 {
        let (p, len, gap) = if self.vertical {
            (x - self.area.x, self.area.w, self.bar.w)
        } else {
            (y - self.area.y, self.area.h, self.bar.h)
        };
        let usable = (len - gap).max(1.);
        let raw = (p - gap / 2.) / usable;
        let min = (40. / usable).min(0.25);
        [0.5, 1. / 3., 2. / 3.]
            .into_iter()
            .find(|v| (raw - v).abs() * usable < 6.)
            .unwrap_or(raw)
            .clamp(min, 1. - min)
    }
}

impl Tree {
    fn cut(vertical: bool, a: Self, b: Self) -> Self {
        Self::Cut {
            vertical,
            ratio: 0.5,
            children: Box::new([a, b]),
        }
    }
    pub fn template(ids: &[String], kind: u8) -> Self {
        let leaf = |i: usize| Self::Page(ids[i].clone());
        if ids.len() == 4 && kind == 4 {
            return Self::cut(
                true,
                Self::cut(false, leaf(0), leaf(2)),
                Self::cut(false, leaf(1), leaf(3)),
            );
        }
        let mut t = match ids.len() {
            2 => Self::cut(true, leaf(0), leaf(1)),
            3 => Self::cut(true, leaf(0), Self::cut(false, leaf(1), leaf(2))),
            4 => {
                let mut side = Self::cut(false, leaf(1), Self::cut(false, leaf(2), leaf(3)));
                side.set_ratio(1, 1. / 3.);
                Self::cut(true, leaf(0), side)
            }
            _ => unreachable!("a split needs two to four pages"),
        };
        for _ in 0..kind {
            t.transform(true);
        }
        t
    }
    pub fn transform(&mut self, rotate: bool) {
        if let Self::Cut {
            vertical,
            ratio,
            children,
        } = self
        {
            if *vertical != rotate {
                children.swap(0, 1);
                *ratio = 1. - *ratio;
            }
            if rotate {
                *vertical = !*vertical;
            }
            for c in children.iter_mut() {
                c.transform(rotate)
            }
        }
    }
    pub fn node(&mut self, key: u8) -> Option<&mut Self> {
        if key == 1 {
            return Some(self);
        }
        if key == 0 {
            return None;
        }
        let Self::Cut { children, .. } = self.node(key / 2)? else {
            return None;
        };
        Some(&mut children[(key % 2) as usize])
    }
    pub fn set_ratio(&mut self, key: u8, value: f32) {
        if let Some(Self::Cut { ratio, .. }) = self.node(key) {
            *ratio = value;
        }
    }
    pub fn same_layout(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Page(_), Self::Page(_)) => true,
            (
                Self::Cut {
                    vertical: a,
                    children: x,
                    ..
                },
                Self::Cut {
                    vertical: b,
                    children: y,
                    ..
                },
            ) => a == b && x[0].same_layout(&y[0]) && x[1].same_layout(&y[1]),
            _ => false,
        }
    }
    pub fn equalize(&mut self) {
        if let Self::Cut {
            vertical,
            ratio,
            children,
        } = self
        {
            let parts = |t: &Tree| t.span(*vertical) as f32;
            let a = parts(&children[0]);
            *ratio = a / (a + parts(&children[1]));
            for c in children.iter_mut() {
                c.equalize();
            }
        }
    }
    pub fn span(&self, v: bool) -> usize {
        match self {
            Self::Page(_) => 1,
            Self::Cut {
                vertical, children, ..
            } => {
                let (a, b) = (children[0].span(v), children[1].span(v));
                if v == *vertical { a + b } else { a.max(b) }
            }
        }
    }
    pub fn plan(&self, area: Rect, gap: f32) -> Plan<'_> {
        let mut plan = Plan::default();
        self.place(1, area, gap, &mut plan);
        plan
    }
    fn place<'a>(&'a self, key: u8, area: Rect, gap: f32, out: &mut Plan<'a>) {
        match self {
            Self::Page(id) => out.pages.push((id, area)),
            Self::Cut {
                vertical,
                ratio,
                children,
            } => {
                // Equalise content, excluding gaps inside each subtree.
                let len = if *vertical { area.w } else { area.h };
                let first = children[0].span(*vertical) as f32;
                let total = first + children[1].span(*vertical) as f32;
                let adjusted = if len > total * gap && (*ratio - first / total).abs() < 0.00001 {
                    ((len - (total - 1.) * gap) * (*ratio) + (first - 1.) * gap) / (len - gap)
                } else {
                    *ratio
                };
                let [a, bar, b] = area.cut(*vertical, adjusted, gap);
                out.handles.push(Handle {
                    key,
                    area,
                    bar,
                    vertical: *vertical,
                });
                children[0].place(key * 2, a, gap, out);
                children[1].place(key * 2 + 1, b, gap, out);
            }
        }
    }
    pub fn contains(&self, id: &str) -> bool {
        match self {
            Self::Page(x) => x == id,
            Self::Cut { children, .. } => children.iter().any(|c| c.contains(id)),
        }
    }
    pub fn ids(&self) -> Vec<String> {
        let mut ids = vec![];
        self.visit(&mut |s| ids.push(s.to_owned()));
        ids
    }
    fn visit(&self, f: &mut impl FnMut(&str)) {
        match self {
            Self::Page(x) => f(x),
            Self::Cut { children, .. } => children.iter().for_each(|c| c.visit(f)),
        }
    }
    pub fn edit(&mut self, f: &mut impl FnMut(&mut String)) {
        match self {
            Self::Page(x) => f(x),
            Self::Cut { children, .. } => children.iter_mut().for_each(|c| c.edit(f)),
        }
    }
    fn insert(&mut self, at: &str, id: &str, edge: Edge) {
        match self {
            Self::Page(x) if x == at => {
                let new = Self::Page(id.into());
                let v = matches!(edge, Edge::Left | Edge::Right);
                *self = match edge {
                    Edge::Center => new,
                    Edge::Left | Edge::Top => Self::cut(v, new, self.clone()),
                    _ => Self::cut(v, self.clone(), new),
                };
            }
            Self::Cut { children, .. } => children.iter_mut().for_each(|c| c.insert(at, id, edge)),
            _ => {}
        }
    }
    pub fn retain_members(&mut self, keep: impl Fn(&str) -> bool) -> bool {
        self.retain(&keep)
    }
    fn retain(&mut self, keep: &impl Fn(&str) -> bool) -> bool {
        match self {
            Self::Page(x) => keep(x),
            Self::Cut {
                children, ratio, ..
            } => {
                if !(0.0..1.0).contains(ratio) || *ratio == 0. {
                    *ratio = 0.5;
                }
                match (children[0].retain(keep), children[1].retain(keep)) {
                    (false, false) => return false,
                    (true, true) => {}
                    (first, _) => *self = children[usize::from(!first)].clone(),
                }
                true
            }
        }
    }
    pub fn neighbor(&self, id: &str, dir: Option<Edge>) -> Option<String> {
        let plan = self.plan(Rect::size(1., 1.), 0.);
        let i = plan.pages.iter().position(|(s, _)| *s == id)?;
        let Some(dir) = dir else {
            return Some(plan.pages[(i + 1) % plan.pages.len()].0.into());
        };
        let r = plan.pages[i].1;
        let center = |p: Rect| (p.x + p.w / 2., p.y + p.h / 2.);
        let (x, y) = center(r);
        plan.pages
            .iter()
            .filter_map(|(s, p)| {
                let (a, b) = center(*p);
                let hit = match dir {
                    Edge::Left => p.x + p.w <= r.x + 0.0001,
                    Edge::Right => p.x >= r.x + r.w - 0.0001,
                    Edge::Top => p.y + p.h <= r.y + 0.0001,
                    Edge::Bottom => p.y >= r.y + r.h - 0.0001,
                    _ => false,
                };
                hit.then_some(((a - x).hypot(b - y), *s))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, s)| s.to_owned())
    }
}
impl Group {
    pub fn new(tree: Tree, anchor: String, focus: String) -> Self {
        Self {
            tree,
            anchor,
            focus,
            solo: false,
        }
    }
    fn repair(&mut self) {
        if !self.tree.contains(&self.anchor) {
            self.anchor = self.tree.ids()[0].clone();
        }
        if !self.tree.contains(&self.focus) {
            self.focus = self.anchor.clone();
        }
    }
    pub fn swap(&mut self, a: &str, b: &str) {
        if self.tree.contains(a) && self.tree.contains(b) {
            self.tree.edit(&mut |x| {
                if x == a {
                    *x = b.into()
                } else if x == b {
                    *x = a.into()
                }
            });
        }
    }
}

impl TabLayout {
    pub fn group(&self, id: &str) -> Option<&Group> {
        self.groups.iter().find(|g| g.tree.contains(id))
    }
    pub fn current_group(&self) -> Option<&Group> {
        self.group(&self.active)
    }
    pub fn current_mut(&mut self) -> Option<&mut Group> {
        self.groups
            .iter_mut()
            .find(|g| g.tree.contains(&self.active))
    }
    pub fn ungroup(&mut self, id: &str) {
        self.groups.retain(|g| !g.tree.contains(id));
    }
    pub fn prune(&mut self, keep: impl Fn(&str) -> bool) {
        let mut used = std::collections::HashSet::new();
        self.groups.retain_mut(|g| {
            if !g.tree.retain(&keep) || matches!(g.tree, Tree::Page(_)) {
                return false;
            }
            let ids = g.tree.ids();
            if ids.len() > 4
                || ids
                    .iter()
                    .enumerate()
                    .any(|(i, id)| used.contains(id) || ids[..i].contains(id))
            {
                return false;
            }
            used.extend(ids);
            g.repair();
            true
        });
    }
    pub fn join(&mut self, at: &str, id: &str, edge: Edge) -> bool {
        if at == id || self.group(id).is_some() {
            return false;
        }
        if let Some(g) = self.groups.iter_mut().find(|g| g.tree.contains(at)) {
            let edge = if g.tree.ids().len() == 4 {
                Edge::Center
            } else {
                edge
            };
            g.tree.insert(at, id, edge);
            if g.anchor == at && edge == Edge::Center {
                g.anchor = id.into();
            }
            g.focus = id.into();
            g.solo = false;
        } else if edge != Edge::Center {
            let mut tree = Tree::Page(at.into());
            tree.insert(at, id, edge);
            self.groups.push(Group::new(tree, at.into(), id.into()));
        } else {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::Workspace;
    fn tab(w: &mut Workspace, n: u8, join: bool) -> String {
        w.open_tab(format!("https://test.local/{n}"), "today", join, None)
    }
    #[test]
    fn split_templates_preserve_area_and_focus_directions() {
        let ids = ["a", "b", "c", "d"].map(String::from);
        for n in 2..=4 {
            for k in 0..if n == 4 { 5 } else { 4 } {
                let mut t = Tree::template(&ids[..n], k);
                for (w, h) in [(1400., 770.), (100., 300.), (2., 1.)] {
                    let p = t.plan(Rect::size(w, h), 8.);
                    let area: f32 = p
                        .pages
                        .iter()
                        .map(|(_, r)| r.w * r.h)
                        .chain(p.handles.iter().map(|h| h.bar.w * h.bar.h))
                        .sum();
                    assert!((area - w * h).abs() < 1.);
                    assert_eq!(p.pages.len(), n);
                    assert!(p.pages.iter().all(|(_, r)| r.w > 0. && r.h > 0.));
                }
                let original = t.clone();
                assert!(t.same_layout(&Tree::template(&t.ids(), k)));
                for _ in 0..4 {
                    t.transform(true);
                }
                assert_eq!(original.ids(), t.ids());
                t.transform(false);
                t.transform(false);
                assert_eq!(original.ids(), t.ids());
            }
        }
        let t = Tree::template(&ids, 4);
        assert_eq!(t.neighbor("a", Some(Edge::Right)).as_deref(), Some("b"));
        assert_eq!(t.neighbor("d", Some(Edge::Top)).as_deref(), Some("b"));
        assert_eq!(t.neighbor("d", Some(Edge::Right)), None);
    }
    #[test]
    fn split_local_cuts_replacement_and_archive() {
        let mut w = Workspace::initial();
        let a = tab(&mut w, 1, false);
        let b = tab(&mut w, 2, true);
        let c = tab(&mut w, 3, false);
        let d = tab(&mut w, 4, false);
        assert!(w.layout_mut().join(&a, &c, Edge::Top));
        assert!(w.layout_mut().join(&b, &d, Edge::Bottom));
        w.activate(&b, false);
        let g = w.layout_mut().current_mut().unwrap();
        g.tree.set_ratio(2, 0.37);
        g.swap(&a, &c);
        let original = g.tree.clone();
        let e = tab(&mut w, 5, true);
        assert_eq!(
            w.layout().current_group().unwrap().tree.ids(),
            [a.clone(), c.clone(), e.clone(), d.clone()]
        );
        assert!(w.layout().group(&b).is_none() && w.tabs.contains_key(&b));
        assert!(w.layout_mut().join(&e, &b, Edge::Center));
        w.activate(&b, false);
        w.close_page(&c);
        assert_eq!(w.layout().current_group().unwrap().tree.ids().len(), 3);
        w.restore_tab(None);
        assert_eq!(w.layout().current_group().unwrap().tree, original);
        w.close_tabs(&[c, d, b]);
        assert!(w.layout().groups.is_empty());
        assert_eq!(w.layout().active, a);
    }
    #[test]
    fn split_background_groups_and_saved_layout_roundtrip() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut db, mut w) = crate::storage::Store::open(dir.path().to_owned())?;
        let a = tab(&mut w, 1, false);
        let b = tab(&mut w, 2, true);
        let g = w.layout_mut().current_mut().unwrap();
        g.tree.set_ratio(1, 0.65);
        g.solo = true;
        let folder = w.save_group(None).unwrap();
        let c = tab(&mut w, 3, false);
        let d = tab(&mut w, 4, true);
        assert_eq!(w.layout().groups.len(), 2);
        w.tabs.get_mut(&b).unwrap().suspended_at = Some(1);
        w.activate(&a, false);
        assert!(w.tabs[&b].suspended_at.is_none());
        w.activate(&d, false);
        db.save(&w)?;
        drop(db);
        let (_, mut w) = crate::storage::Store::open(dir.path().to_owned())?;
        assert_eq!(w.layout().active, d);
        assert_eq!(w.layout().group(&c).unwrap().focus, d);
        assert!(!w.layout().group(&a).unwrap().solo);
        let opened = w.open_group(&folder);
        assert_eq!(opened.len(), 2);
        assert_eq!(w.layout().active, opened[1].0);
        assert!(matches!(
            w.layout().current_group().unwrap().tree,
            Tree::Cut { ratio: 0.65, .. }
        ));
        assert_eq!(w.layout().groups.len(), 3);
        assert!(w.save_group(Some(&folder)).is_some());
        w.add_bookmark_item("extra".into(), "https://other.test".into(), &folder);
        assert!(w.save_group(Some(&folder)).is_none());
        Ok(())
    }
    #[test]
    fn split_whole_restore_and_single_tab_stop() {
        let mut w = Workspace::initial();
        let a = tab(&mut w, 1, false);
        let b = tab(&mut w, 2, true);
        let c = tab(&mut w, 3, true);
        w.activate(&b, false);
        let group = w.layout().current_group().unwrap().clone();
        let space = w.current.clone();
        assert_eq!(w.tab_stops(), [b.clone()]);
        w.move_group(
            &b,
            crate::workspace::Placement {
                list: "pinned".into(),
                index: None,
                space_id: None,
            },
        );
        assert!(w.layout().today.is_empty());
        for id in [&a, &b, &c] {
            assert_eq!(w.locate(id).as_deref(), Some("pinned"));
        }
        for id in group.tree.ids() {
            w.close_tabs(&[id]);
        }
        w.finish_group_close(&space, group.clone());
        w.restore_tab(None);
        assert_eq!(w.layout().current_group(), Some(&group));
        assert!(w.archive.is_empty());
        assert_eq!(w.layout().active, b);
        w.close_page(&a);
        w.layout_mut().current_mut().unwrap().tree.transform(true);
        w.restore_tab(None);
        assert!(w.layout().group(&a).is_none());
        assert!(w.layout().group(&c).is_some());
    }
    #[test]
    fn split_snap_is_local() {
        let t = Tree::template(&["a".into(), "b".into(), "c".into()], 0);
        let h = t.plan(Rect::size(800., 608.), 8.).handles[1];
        assert_eq!(h.fraction(0., 208.), 1. / 3.);
        assert_eq!(h.fraction(0., 304.), 0.5);
        assert_eq!(h.fraction(0., 400.), 2. / 3.);
        assert_ne!(h.fraction(0., 214.), 1. / 3.);
    }
}
