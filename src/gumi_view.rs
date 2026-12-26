use super::*;
use gpui::{AnyElement, RenderImage, canvas, point};
use gumi::{Cat, FrameInput, Kitten};
use std::{cell::RefCell, rc::Rc, sync::Arc, time::Instant};

#[derive(Clone, Copy, PartialEq)]
pub enum Home {
    Page,
    Search,
    Box,
    Rail,
}

#[derive(Default)]
pub struct Companion {
    pet: Kitten,
    model: Cat,
    home: Option<Home>,
    time: f64,
    last: Option<Instant>,
    image: Option<Arc<RenderImage>>,
    rect: Bounds<Pixels>,
    input: FrameInput,
    down: Option<Point<Pixels>>,
    pending: bool,
    area: Size<Pixels>,
    reduced: bool,
    coat: usize,
}
pub type Resident = Rc<RefCell<Companion>>;

impl Companion {
    pub fn play(&mut self, name: &'static str) {
        self.input.demo = name;
    }
    fn draw(
        &mut self,
        b: Bounds<Pixels>,
        home: Home,
        coat: usize,
        reduced: bool,
        w: &mut Window,
        cx: &mut App,
        owner: &Resident,
    ) {
        let width = f32::from(b.size.width);
        let height = f32::from(b.size.height);
        if width < 20. || height < 20. {
            return;
        }
        let roomy = matches!(home, Home::Page | Home::Search);
        let scale = match home {
            Home::Page | Home::Search => 1.48_f32,
            Home::Box => 1.18,
            Home::Rail => 0.89,
        }
        .min(width / 115.)
        .min(height / 115.);
        let dpi = w.scale_factor();
        let unit = (scale * dpi).min(4.);
        let side = (216. * unit).ceil() as usize;
        let switched = self.home != Some(home);
        let now = Instant::now();
        let elapsed = self
            .last
            .map_or(0.016, |t| now.duration_since(t).as_secs_f64());
        let active = w.is_window_active() && !reduced;
        let delay = match self.pet.state {
            "sleep" => 150,
            "sit" | "idle" => 55,
            _ => 30,
        };
        if switched
            || self.image.is_none()
            || self.coat != coat
            || self.reduced != reduced
            || self.area != b.size
            || self.rect.size.width != px(side as f32 / dpi)
            || active && elapsed * 1000. >= delay as f64
        {
            if switched {
                self.down = None;
                self.input.grab = false;
                self.home = Some(home);
            }
            self.last = Some(now);
            self.coat = coat;
            self.area = b.size;
            self.reduced = reduced;
            let dt = elapsed.min(0.06);
            self.time += dt;
            let pointer = w.mouse_position();
            let x = f32::from(pointer.x - b.origin.x);
            let y = f32::from(pointer.y - b.origin.y);
            let target = if b.contains(&pointer) && !reduced {
                (x, y)
            } else {
                (width * 0.44, height * 0.72)
            };
            // FrameInput is in logical pixels. Limit a small habitat's target without scaling time.
            let limit = |v: f32, lo: f32, hi: f32| v.clamp(lo.min(hi), hi);
            let tx = if roomy {
                limit(target.0, 78. * scale, width - 78. * scale)
            } else {
                width * 0.5 + (target.0 - width * 0.5) * 0.32
            };
            let ty = if roomy {
                limit(target.1, 106. * scale, height - 35. * scale)
            } else {
                height * 0.74 + (target.1 - height * 0.5) * 0.09
            };
            let mut f = FrameInput {
                time: self.time,
                dt,
                x: (tx / scale) as f64,
                y: (ty / scale) as f64,
                width: (width / scale) as f64,
                height: (height / scale) as f64,
                unit: 1.,
                ..self.input
            };
            self.input.press = 0;
            self.input.scroll = 0;
            self.input.demo = "";
            if switched && self.pet.initialized {
                // Rebase coordinates only. Keep sleep, gestures and the current animation phase.
                self.pet.relocate(f.x, f.y, f.time);
            }
            if reduced {
                f.demo = "sit";
                f.grab = false;
                f.press = 0;
                f.scroll = 0;
            }
            self.pet.step(f);
            if reduced {
                self.pet.sit_still();
            }
            let px_x = if roomy {
                limit(self.pet.x as f32 * scale, 46. * scale, width - 46. * scale)
            } else {
                width * 0.5 + (self.pet.x as f32 * scale - width * 0.5) * 0.35
            };
            let px_y = if roomy {
                let ground = self.pet.y as f32 * scale;
                // Let Gumi pass around the sides, keeping her face clear of the search field.
                let (half, bottom) = if home == Home::Search {
                    (282., (height * 0.22).clamp(48., 240.) + 68.)
                } else {
                    (180., height * 0.5 + 62.)
                };
                let edge = ((half + 75. * scale - (px_x - width * 0.5).abs()) / (45. * scale))
                    .clamp(0., 1.);
                let floor = 86. * scale + bottom * edge * edge * (3. - 2. * edge);
                limit(ground, floor, height - 24. * scale)
            } else {
                height * 0.77
            };
            let mut display = self.pet;
            display.x = (px_x * dpi) as f64;
            display.y = (px_y * dpi) as f64;
            let mut rgba = vec![0; side * side * 4];
            self.model
                .draw(&display, coat, unit, self.time, side, &mut rgba);
            let [l, t, r, bottom] = gumi::to_straight_bgra(&mut rgba, side);
            let img = image::RgbaImage::from_raw(side as u32, side as u32, rgba).unwrap();
            let frame = Arc::new(RenderImage::new(vec![image::Frame::new(img)]));
            if let Some(old) = self.image.replace(frame) {
                let _ = w.drop_image(old);
            }
            // Keep the highest jump and the tail tip inside the frame without
            // changing the pose. The texture also contains transparent margins.
            let fit = |length: f32, span: usize| (length - 6.) * dpi / span.max(1) as f32;
            let zoom = fit(width, r.saturating_sub(l))
                .min(fit(height, bottom.saturating_sub(t)))
                .min(1.);
            let ratio = zoom / dpi;
            let sz = side as f32 * ratio;
            let left = limit(
                px_x - sz * 0.5,
                3. - l as f32 * ratio,
                width - 3. - r as f32 * ratio,
            );
            let top = limit(
                px_y - sz * 0.7,
                3. - t as f32 * ratio,
                height - 3. - bottom as f32 * ratio,
            );
            self.rect = Bounds::new(point(px(left), px(top)), size(px(sz), px(sz)));
        }
        if let Some(img) = &self.image {
            let dst = Bounds::new(b.origin + self.rect.origin, self.rect.size);
            let _ = w.paint_image(b, dst, Default::default(), img.clone(), 0, false);
        }
        if active && !self.pending {
            self.pending = true;
            let weak = Rc::downgrade(owner);
            w.spawn(cx, async move |cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                if let Some(owner) = weak.upgrade() {
                    owner.borrow_mut().pending = false;
                    // Redraw without notifying MugiApp’s debounced session writer.
                    let _ = cx.update(|w, _| {
                        if w.is_window_active() {
                            w.refresh();
                        }
                    });
                }
            })
            .detach();
        }
    }
}
impl MugiApp {
    pub fn gumi_new(&self) -> bool {
        self.workspace.preferences.gumi
            && !self.activity.fullscreen.active()
            && matches!(
                self.panel,
                Some(Panel::Command {
                    mode: CommandMode::New,
                    ..
                })
            )
    }
    pub fn gumi_scene(&self, home: Home) -> AnyElement {
        let state = self.gumi.clone();
        state.borrow_mut().input.busy = home == Home::Rail
            && self
                .workspace
                .active_tab()
                .and_then(|t| self.live.get(&t.id))
                .is_some_and(|p| p.loading);
        let coat = self.workspace.preferences.gumi_coat.min(6);
        let reduced = self.workspace.preferences.reduced || crate::motion::system_reduced();
        let mut scene = div().relative().size_full().overflow_hidden();
        for (button, press) in [
            (MouseButton::Left, 1),
            (MouseButton::Right, 2),
            (MouseButton::Middle, 3),
        ] {
            let owner = state.clone();
            scene = scene.on_mouse_down(button, move |ev, _, cx| {
                let mut cat = owner.borrow_mut();
                cat.input.press = press;
                if press == 1 {
                    cat.down = Some(ev.position);
                }
                cx.stop_propagation();
            });
        }
        let drag = state.clone();
        let release = state.clone();
        let outside = state.clone();
        let wheel = state.clone();
        scene
            .on_mouse_move(move |ev, _, _| {
                let mut cat = drag.borrow_mut();
                if let Some(start) = cat.down {
                    cat.input.grab = ev.pressed_button == Some(MouseButton::Left)
                        && ((ev.position.x - start.x).abs() + (ev.position.y - start.y).abs()
                            > px(9.));
                }
            })
            .on_mouse_up(MouseButton::Left, move |_, _, _| {
                release.borrow_mut().release()
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, _| {
                outside.borrow_mut().release()
            })
            .on_scroll(move |ev, _, cx| {
                let y = f32::from(ev.delta.pixel_delta(px(32.)).y);
                if y != 0. {
                    wheel.borrow_mut().input.scroll = 120 * y.signum() as i32;
                    cx.stop_propagation();
                }
            })
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, _, w, cx| {
                        state
                            .borrow_mut()
                            .draw(b, home, coat, reduced, w, cx, &state)
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }
}
impl Companion {
    pub fn release(&mut self) {
        self.down = None;
        self.input.grab = false;
    }
    pub fn clear(&mut self, w: &mut Window) {
        if let Some(old) = self.image.take() {
            let _ = w.drop_image(old);
            *self = Self::default();
        }
    }
}
