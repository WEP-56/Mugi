//! Chrome motion uses the same interpolated geometry for painting, hit testing and HWND cutouts.
use crate::{MugiApp, Panel, theme::LayoutMetrics, workspace::ToolbarMode};
use gpui::{Context, Hsla, Window, canvas, prelude::*, px};
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::POINT,
    Graphics::Gdi::ScreenToClient,
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON},
        WindowsAndMessaging::{
            GA_ROOT, GetAncestor, GetCursorPos, GetForegroundWindow, SPI_GETCLIENTAREAANIMATION,
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW, WindowFromPoint,
        },
    },
};
use windows::core::BOOL;

#[derive(Default)]
struct Dwell(Option<Instant>);
impl Dwell {
    fn ready(&mut self, pending: bool, now: Instant, ms: u64) -> bool {
        if !pending {
            self.0 = None;
            return false;
        }
        now.duration_since(*self.0.get_or_insert(now)) >= Duration::from_millis(ms)
    }
}

#[derive(Default)]
struct Fade {
    value: f32,
    target: bool,
    start: Option<(Instant, f32)>,
}
impl Fade {
    fn snap(&mut self, on: bool) {
        self.target = on;
        self.start = None;
        self.value = if on { 1. } else { 0. };
    }
    fn step(&mut self, on: bool, now: Instant, ms: f32, instant: bool) -> bool {
        if instant {
            self.snap(on);
            return false;
        }
        if self.target != on {
            self.start = Some((now, self.value));
            self.target = on;
        }
        let Some((start, from)) = self.start else {
            return false;
        };
        let t = now.duration_since(start).as_secs_f32() * 1000. / ms;
        if t >= 1. {
            self.snap(on);
            return false;
        }
        let to = if on { 1. } else { 0. };
        self.value = to + (from - to) * (1. - t).powi(3);
        true
    }
}

#[derive(Default)]
pub struct Motion {
    side_wait: Dwell,
    corner_wait: Dwell,
    watching: bool,
    pub drag_drawer: bool,
    narrow: Option<bool>,
    rail: Fade,
    drawer: Fade,
    corner: Fade,
    space: Fade,
    panel: Fade,
    toast: Fade,
    panel_key: Option<(std::mem::Discriminant<Panel>, Option<crate::MenuKind>)>,
    toast_seq: Option<u64>,
    active: String,
    selection: Fade,
    shape: Option<crate::split::Tree>,
    composition: Fade,
    refresh: Fade,
    folders: std::collections::HashMap<String, Fade>,
    caption_visible: bool,
    split_since: Option<Instant>,
    pub split_lift: f32,
    wheel: Option<(Instant, Option<f32>)>,
    pub toast_leaving: bool,
}
impl Motion {
    pub fn split_offered(&self) -> bool {
        self.split_since.is_some()
    }
    pub fn refresh(&mut self) {
        self.refresh.snap(false);
    }
    pub fn refresh_rotation(&self) -> gpui::Radians {
        gpui::radians((self.refresh.value - 1.) * 0.8 * std::f32::consts::TAU)
    }
    pub fn fold(&mut self, id: &str, expanded: bool) {
        let fade = self.folders.entry(id.into()).or_insert_with(|| {
            let mut fade = Fade::default();
            fade.snap(!expanded);
            fade
        });
        fade.step(expanded, Instant::now(), 175., false);
    }
    pub fn chevron(
        &self,
        id: &str,
        expanded: bool,
        size: f32,
        color: Hsla,
    ) -> impl IntoElement + use<> {
        let progress = self
            .folders
            .get(id)
            .map(|fade| fade.value)
            .unwrap_or(if expanded { 1. } else { 0. });
        gpui::svg()
            .path("icons/ui/chevron-right.svg")
            .size(px(size))
            .flex_none()
            .text_color(color)
            .with_transformation(gpui::Transformation::rotate(gpui::percentage(
                progress * 0.25,
            )))
    }
    pub fn drawer(&self) -> f32 {
        self.drawer.value
    }
    pub fn corner(&self) -> f32 {
        self.corner.value
    }
    pub fn space(&self) -> f32 {
        self.space.value
    }
    pub fn panel(&self) -> f32 {
        self.panel.value
    }
    pub fn toast(&self) -> f32 {
        self.toast.value
    }
    pub fn composition(&self) -> f32 {
        self.composition.value
    }
    pub fn selection(&self) -> f32 {
        self.selection.value
    }
}

struct Reduced(bool);
impl gpui::Global for Reduced {}

pub fn system_reduced() -> bool {
    let mut enabled = BOOL(1);
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut enabled as *mut BOOL).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
            && !enabled.as_bool()
    }
}

// This canvas lives under a stateful button. The parent's hover style invalidates it
// on entry/exit, and its element-local state disappears when the button does.
pub fn hover_fill(radius: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |bounds, w, _| w.insert_hitbox(bounds, Default::default()),
        move |bounds, hit, w, cx| {
            let hot = hit.is_hovered(w) && !cx.has_active_drag();
            let reduced = cx.try_global::<Reduced>().is_some_and(|r| r.0);
            w.with_global_id("hover-fill".into(), |id, w| {
                w.with_element_state(id, |old: Option<Fade>, w| {
                    let mut fade = old.unwrap_or_default();
                    if fade.step(hot, Instant::now(), 130., reduced) {
                        w.request_animation_frame();
                    }
                    if fade.value > 0. {
                        w.paint_quad(
                            gpui::fill(bounds, color.opacity(fade.value)).corner_radii(px(radius)),
                        );
                    }
                    ((), fade)
                })
            });
        },
    )
    .absolute()
    .inset_0()
}

impl MugiApp {
    pub fn sidebar_wheel(
        &mut self,
        ev: &gpui::ScrollEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.drag.pointer.is_some()
            || cx.has_active_drag()
            || self.panel.is_some()
            || self.editing.is_some()
            || self.workspace.spaces.len() < 2
        {
            return;
        }
        let delta = ev.delta.pixel_delta(px(32.));
        let x = f32::from(delta.x);
        if x.abs() <= f32::from(delta.y).abs() * 1.6 {
            return;
        }
        let now = Instant::now();
        let sum = match self.motion.wheel {
            Some((last, total)) if now.duration_since(last) < Duration::from_millis(180) => {
                total.map(|v| v + x)
            }
            _ => Some(x),
        };
        // One switch per gesture, including inertial events from the touchpad.
        if let Some(sum) = sum.filter(|x| x.abs() >= 62.) {
            self.cycle_space(if sum < 0. { 1 } else { -1 }, cx);
            self.motion.wheel = Some((now, None));
        } else {
            self.motion.wheel = Some((now, sum));
        }
        cx.stop_propagation();
    }
    pub fn update_motion(
        &mut self,
        m: &mut LayoutMetrics,
        switched: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let full = self.activity.fullscreen.active();
        let side_tools = self.workspace.toolbar_mode == ToolbarMode::Sidebar;
        let now = Instant::now();
        let reduced = self.workspace.preferences.reduced || system_reduced();
        if cx.try_global::<Reduced>().is_none_or(|r| r.0 != reduced) {
            cx.set_global(Reduced(reduced));
        }
        let button_visible = !side_tools || self.peek || self.sidebar_open && !m.narrow;
        let offer = button_visible && self.split_offer();
        let motion = &mut self.motion;
        // Move the badge only. The native drop rectangle never shifts under the mouse.
        motion.split_lift = 0.;
        if !offer {
            motion.split_since = None;
        } else {
            let elapsed = now
                .duration_since(*motion.split_since.get_or_insert(now))
                .as_secs_f32();
            if elapsed < 0.8 && !reduced && !self.drag.over_split_button() {
                let phase = (elapsed / 0.4).fract();
                motion.split_lift =
                    4. * phase * (1. - phase) * if elapsed < 0.4 { 4. } else { 2.5 };
                w.request_animation_frame();
            }
        }
        let reset = motion.narrow.replace(m.narrow) != Some(m.narrow) || full;
        if reset || self.sidebar_open && !m.narrow {
            self.peek = false;
            motion.drag_drawer = false;
        }
        if !side_tools || full || self.panel.is_some() {
            motion.caption_visible = false;
        }
        let fixed = self.sidebar_open && !m.narrow;
        let instant = reduced || reset || self.resizing.is_some();
        let mut moving = motion.rail.step(
            fixed,
            now,
            200.,
            instant || motion.drawer.value > 0. && fixed,
        );
        moving |= motion.drawer.step(
            self.peek && !fixed,
            now,
            if self.peek { 175. } else { 135. },
            instant || fixed || switched || self.drag.pointer.is_some(),
        );
        moving |= motion
            .corner
            .step(motion.caption_visible, now, 140., instant);
        if !m.narrow {
            m.rail = m.edge + (m.side_size - m.edge) * motion.rail.value;
        }
        if reset || switched {
            motion.refresh.snap(true);
            motion.folders.clear();
        }
        moving |= motion.refresh.step(true, now, 360., instant);
        motion
            .folders
            .retain(|_, fade| fade.step(fade.target, now, 175., instant));
        moving |= !motion.folders.is_empty();
        if switched {
            motion.space.snap(false);
        }
        moving |= motion.space.step(true, now, 175., instant);
        let shape = self.workspace.layout().current_group().map(|g| &g.tree);
        if shape != motion.shape.as_ref() {
            motion.shape = shape.cloned();
            motion.composition.snap(false);
        }
        moving |= motion.composition.step(true, now, 160., instant);
        let active = &self.workspace.layout().active;
        if *active != motion.active {
            motion.active.clone_from(active);
            motion.selection.snap(false);
        }
        moving |= motion.selection.step(true, now, 145., instant);
        let key = self.panel.as_ref().map(|panel| {
            let menu = match panel {
                Panel::Menu { kind, .. } => Some(*kind),
                _ => None,
            };
            (std::mem::discriminant(panel), menu)
        });
        if key != motion.panel_key {
            motion.panel_key = key;
            motion.panel.snap(false);
        }
        moving |= motion.panel.step(key.is_some(), now, 155., reduced);
        let seq = self.notice.as_ref().map(|n| n.seq);
        if seq != motion.toast_seq {
            motion.toast_seq = seq;
            motion.toast.snap(false);
            motion.toast_leaving = false;
        }
        moving |= motion
            .toast
            .step(seq.is_some() && !motion.toast_leaving, now, 150., reduced);
        if moving {
            w.request_animation_frame();
        }
        if !motion.watching && !full && (side_tools || !self.sidebar_open && !m.narrow || self.peek)
        {
            motion.watching = true;
            cx.spawn_in(w, async move |weak, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(35))
                        .await;
                    if !weak
                        .update_in(cx, |this, w, cx| this.watch_edges(w, cx))
                        .unwrap_or(false)
                    {
                        break;
                    }
                }
            })
            .detach();
        }
    }

    // MouseMove is not delivered to GPUI over the WebView2 child or non-client borders.
    // Sample client coordinates without invalidating frames while the pointer is idle.
    fn watch_edges(&mut self, w: &Window, cx: &mut Context<Self>) -> bool {
        let m = self.metrics();
        let side_tools = self.workspace.toolbar_mode == ToolbarMode::Sidebar;
        let enabled = !self.in_setup() && !self.activity.fullscreen.active();
        let side = enabled && (!self.sidebar_open && !m.narrow || self.peek);
        let corner = enabled && side_tools;
        let dragging = self.drag.pointer.is_some();
        let mut point = POINT::default();
        let inside = crate::hwnd(w).is_ok_and(|hwnd| unsafe {
            (GetForegroundWindow() == hwnd || dragging)
                && GetCursorPos(&mut point).is_ok()
                && GetAncestor(WindowFromPoint(point), GA_ROOT) == hwnd
                && ScreenToClient(hwnd, &mut point).as_bool()
        });
        let x = point.x as f32 / w.scale_factor();
        let y = point.y as f32 / w.scale_factor();
        let inside = inside && x >= 0. && y >= 0. && x < m.width && y < m.height;
        let down = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 };
        let now = Instant::now();
        let blocked = self.panel.is_some() || self.editing.is_some() || self.resizing.is_some();
        let edge = inside && x <= m.edge + 2. && y >= m.bar.max(5.) && y < m.height - 4.;
        let open = side && !m.narrow && edge && !down && !blocked;
        let keep = inside && (x <= m.side_size + 16. && y >= m.bar - 4. || down);
        let motion = &mut self.motion;
        let change = if self.peek {
            side && !blocked && !dragging && !keep && (!m.narrow || motion.drag_drawer)
        } else {
            open
        };
        if motion
            .side_wait
            .ready(change, now, if self.peek { 155 } else { 80 })
        {
            self.peek = !self.peek;
            motion.side_wait = Dwell::default();
            motion.drag_drawer = false;
            cx.notify();
        }
        let shown = motion.caption_visible;
        let hot = inside && x >= m.width - 148. && (y <= 34. || x >= m.width - m.edge && y <= 46.);
        let retain = inside && (down || x >= m.width - 158. && y <= m.edge + 53.);
        let want = corner && !blocked && !dragging && if shown { retain } else { hot && !down };
        if motion
            .corner_wait
            .ready(want != shown, now, if shown { 175 } else { 55 })
        {
            motion.caption_visible = want;
            motion.corner_wait = Dwell::default();
            cx.notify();
        }
        motion.watching = side || corner;
        motion.watching
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refresh_rotates_back_to_rest_even_after_a_restart() {
        let mut motion = Motion::default();
        let t = Instant::now();
        let mid = t + Duration::from_millis(180);
        let start = gpui::radians(-0.8 * std::f32::consts::TAU);
        motion.refresh();
        assert!(motion.refresh.step(true, t, 360., false));
        assert_eq!(motion.refresh_rotation(), start);
        assert!(motion.refresh.step(true, mid, 360., false));
        let halfway = motion.refresh_rotation().0;
        assert!(start.0 < halfway && halfway < 0.);

        motion.refresh();
        assert_eq!(motion.refresh_rotation(), start);
        assert!(motion.refresh.step(true, mid, 360., false));
        let end = mid + Duration::from_millis(360);
        assert!(!motion.refresh.step(true, end, 360., false));
        assert_eq!(motion.refresh_rotation(), gpui::radians(0.));

        motion.refresh();
        assert!(!motion.refresh.step(true, end, 360., true));
        assert_eq!(motion.refresh_rotation(), gpui::radians(0.));
    }

    #[test]
    fn reversing_a_drawer_keeps_the_current_position() {
        let mut fade = Fade::default();
        let t = Instant::now();
        let mid = t + Duration::from_millis(45);
        assert!(fade.step(true, t, 180., false));
        fade.step(true, mid, 180., false);
        let position = fade.value;
        assert!(position > 0. && position < 1.);
        fade.step(false, mid, 140., false);
        assert_eq!(position, fade.value);
        assert!(!fade.step(false, mid + Duration::from_millis(150), 140., false));
        assert_eq!(fade.value, 0.);
        assert!(!fade.step(true, mid, 180., true));
        assert_eq!(fade.value, 1.);
    }
    #[test]
    fn dwell_requires_continuous_presence() {
        let mut dwell = Dwell::default();
        let t = Instant::now();
        let pending = |d: &mut Dwell, ms| d.ready(true, t + Duration::from_millis(ms), 80);
        assert!(!pending(&mut dwell, 0));
        assert!(!pending(&mut dwell, 75));
        assert!(!dwell.ready(false, t + Duration::from_millis(78), 80));
        assert!(!pending(&mut dwell, 85));
        assert!(pending(&mut dwell, 165));
    }
}
