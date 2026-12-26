//! Native port of PawCursor (c) 2026 miniongk, see LICENSE-PawCursor.

mod accents;
mod raster;
mod types;
use types::*;
pub use types::{Cat, FrameInput, Kitten};
mod cat;
mod footwork;
mod fur;
mod gestures;
mod kitten;
mod movement;
mod posture;
mod pursuit;
mod surface;
mod toys;
use glam::DVec3 as V;
trait Vector {
    fn reject(self, n: V) -> V;
    fn unit(self, f: V) -> V;
    fn mix(a: V, b: V, t: f64) -> V {
        a + (b - a) * t
    }
    fn quad(a: V, b: V, c: V, t: f64) -> V {
        V::mix(V::mix(a, b, t), V::mix(b, c, t), t)
    }
}
impl Vector for V {
    fn reject(self, n: V) -> V {
        self - n * self.dot(n)
    }
    fn unit(self, f: V) -> V {
        if self.length() < 1e-7 {
            f
        } else {
            self / self.length()
        }
    }
}
impl Axes {
    const fn new(side: V, up: V, nose: V) -> Self {
        Self { side, up, nose }
    }
}
fn sign(x: f64) -> i32 {
    (x > 0.) as i32 - (x < 0.) as i32
}
#[derive(Clone, Copy)]
pub struct Rng(u64);
impl Default for Rng {
    fn default() -> Self {
        Self(0x8af3157)
    }
}
impl Rng {
    fn next_double(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }
    fn next(&mut self, n: i32) -> i32 {
        (self.next_double() * n as f64) as i32
    }
}

impl Kitten {
    pub fn sit_still(&mut self) {
        self.pose = Moves::sit(0., false);
    }

    /// Move between browser habitats without resetting the current gesture or waking a sleeping cat.
    pub fn relocate(&mut self, x: f64, y: f64, time: f64) {
        let pixels = V::new(x, 0., y);
        let offset = Self::plane(pixels, 1.) - self.path.cursor;
        self.path.center += offset;
        self.path.previous += offset;
        self.path.cursor += offset;
        self.path.count = 0;
        self.rest_anchor += offset;
        self.center_of_play += offset;
        self.jump_from += offset;
        self.jump_to += offset;
        self.feet.reset();
        self.shakes.clear(pixels, time, 0.16);
    }
}

/// Convert the premultiplied raster output for GPUI's straight BGRA atlas.
/// Return the visible pixel bounds, with exclusive right and bottom edges.
pub fn to_straight_bgra(rgba: &mut [u8], width: usize) -> [usize; 4] {
    let mut bounds = [width, rgba.len() / (4 * width), 0, 0];
    for (y, row) in rgba.chunks_exact_mut(4 * width).enumerate() {
        for (x, pixel) in row.chunks_exact_mut(4).enumerate() {
            let a = pixel[3] as u32;
            if a == 0 {
                continue;
            }
            if a != 255 {
                for c in &mut pixel[..3] {
                    *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
            pixel.swap(0, 2);
            if a > 8 {
                bounds[0] = bounds[0].min(x);
                bounds[1] = bounds[1].min(y);
                bounds[2] = bounds[2].max(x + 1);
                bounds[3] = y + 1;
            }
        }
    }
    bounds
}
