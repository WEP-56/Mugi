use crate::{CommandMode, MugiApp, workspace::Placement};
use gpui::{
    AnyElement, Bounds, Context, Pixels, Point, Render, Window, canvas, div, point, prelude::*, px,
    rgb,
};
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
#[derive(Clone)]
pub enum Zone {
    Address,
    List(String),
    Tab(String),
    Folder(String),
    Bookmarks(String),
    Bookmark(String),
}
#[derive(Clone)]
pub struct Landing {
    zone: Zone,
    after: bool,
    bounds: Bounds<Pixels>,
}
pub enum External {
    Over(Landing),
    Commit(String, Landing, String),
    Leave,
}
#[derive(Default)]
pub struct Layout {
    pub space: String,
    pub scale: f32,
    pub rows: Vec<(Bounds<Pixels>, Zone)>,
    pub blocked: bool,
}
impl Layout {
    pub fn logical(&self, x: i32, y: i32) -> Point<Pixels> {
        point(px(x as f32 / self.scale), px(y as f32 / self.scale))
    }
    pub fn target(&self, pos: Point<Pixels>) -> Option<Landing> {
        if self.blocked {
            return None;
        }
        let (row, zone) = self.rows.iter().rev().find(|(r, _)| r.contains(&pos))?;
        let mut bounds = *row;
        let after = pos.y > row.origin.y + row.size.height * 0.5;
        let mut zone = zone.clone();
        if let Zone::Folder(id) = &zone {
            if pos.y < row.origin.y + px(7.) {
                zone = Zone::Tab(id.clone());
            }
        }
        if matches!(zone, Zone::Tab(_) | Zone::Bookmark(_)) {
            if after {
                bounds.origin.y += bounds.size.height - px(2.);
            }
            bounds.size.height = px(2.);
        }
        Some(Landing {
            zone,
            after,
            bounds,
        })
    }
}
#[derive(Clone)]
pub struct Item {
    pub space: String,
    pub id: String,
    pub title: String,
}
impl Render for Item {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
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
    pub landing: Option<Landing>,
    pub pointer: Option<Point<Pixels>>,
    pub scrolling: bool,
}
impl MugiApp {
    pub fn init_drop(window: &Window, cx: &mut Context<Self>) -> DragState {
        let drag = DragState::default();
        let (tx, rx) = async_channel::unbounded();
        if let Ok(hwnd) = crate::hwnd(window) {
            if let Err(error) = crate::ole::register(hwnd, drag.layout.clone(), tx) {
                tracing::warn!(%error,"URL drop unavailable");
            }
        }
        cx.spawn(async move |weak, cx| {
            while let Ok(event) = rx.recv().await {
                if weak
                    .update(cx, |this, cx| {
                        this.drag.landing = match event {
                            External::Over(landing) => Some(landing),
                            External::Commit(space, landing, url)
                                if space == this.workspace.current && this.panel.is_none() =>
                            {
                                this.receive_drop(None, Some(url), landing, cx);
                                None
                            }
                            _ => None,
                        };
                        cx.notify();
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
        .into_any_element()
    }
    pub fn drag_item(&self, id: &str, title: &str) -> Item {
        Item {
            space: self.workspace.current.clone(),
            id: id.into(),
            title: title.into(),
        }
    }
    pub fn landing_line(&self) -> Option<AnyElement> {
        let b = self.drag.landing.as_ref()?.bounds;
        Some(
            div()
                .absolute()
                .left(b.origin.x)
                .top(b.origin.y)
                .w(b.size.width)
                .h(b.size.height)
                .rounded_md()
                .bg(rgb(0x76a5ff))
                .opacity(if b.size.height <= px(2.) { 1. } else { 0.24 })
                .into_any_element(),
        )
    }
    pub fn track_drag(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        self.drag.pointer = Some(pos);
        self.drag.landing = self.drag.layout.borrow().target(pos);
        cx.notify();
        let bounds = self.sidebar_scroll.bounds();
        if self.drag.scrolling || !bounds.contains(&pos) {
            return;
        }
        let speed = autoscroll_speed(pos.y.into(), bounds.top().into(), bounds.bottom().into());
        if speed == 0. {
            return;
        }
        self.drag.scrolling = true;
        cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(16))
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.drag.scrolling = false;
                if let Some(pos) = this.drag.pointer.filter(|_| cx.has_active_drag()) {
                    let mut off = this.sidebar_scroll.offset();
                    off.y = (off.y - px(speed * 0.016))
                        .clamp(-this.sidebar_scroll.max_offset().y, px(0.));
                    this.sidebar_scroll.set_offset(off);
                    this.track_drag(pos, cx);
                }
            });
        })
        .detach();
    }
    pub fn receive_drop(
        &mut self,
        item: Option<&Item>,
        external: Option<String>,
        landing: Landing,
        cx: &mut Context<Self>,
    ) {
        if self.panel.is_some() || item.is_some_and(|i| i.space != self.workspace.current) {
            return;
        }
        let id = item.map(|i| i.id.as_str()).unwrap_or("");
        let tab = self.workspace.tabs.get(id);
        let bookmark = self.workspace.find_bookmark_link(id);
        let url = external
            .or_else(|| tab.map(|t| t.url().to_string()))
            .or_else(|| bookmark.as_ref().map(|b| b.url.clone()));
        let title = item.map(|i| i.title.clone()).unwrap_or_default();
        let after = usize::from(landing.after);
        match landing.zone {
            Zone::Address => {
                if let Some(url) = url {
                    self.go(&url, CommandMode::Address, None, None, cx);
                }
            }
            Zone::Bookmarks(_) | Zone::Bookmark(_) => {
                let (parent, index) = match landing.zone {
                    Zone::Bookmarks(p) => (p, None),
                    Zone::Bookmark(ref dest) => {
                        let Some((p, i)) = self.workspace.find_bookmark_parent(dest) else {
                            return;
                        };
                        (p, Some(i + after))
                    }
                    _ => unreachable!(),
                };
                if bookmark.is_some() || self.workspace.find_bookmark_folder(id).is_some() {
                    self.workspace.move_bookmark(id, &parent, index);
                } else if let Some(url) = url {
                    let new_id = self.workspace.add_bookmark_item(title, url, &parent);
                    if index.is_some() {
                        self.workspace.move_bookmark(&new_id, &parent, index);
                    }
                }
            }
            zone => {
                let (list, index) = match zone {
                    Zone::List(list) => (list, Some(0)),
                    Zone::Folder(list) => (list, None),
                    Zone::Tab(dest) => {
                        let Some(list) = self.workspace.locate(&dest) else {
                            return;
                        };
                        let rows = match list.as_str() {
                            "pinned" => &self.workspace.current_space().pinned,
                            "today" => &self.workspace.current_space().today,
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
                    self.workspace.move_item(id, placement);
                } else if let Some(url) = url {
                    let new_id = self.workspace.open_tab(url, "today", false, None);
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
}
