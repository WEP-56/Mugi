//! Vector overlays drawn after supersampling. No platform fonts or desktop DC.
use super::*;
use std::f32::consts::{PI, TAU};
use tiny_skia::*;
struct Ink<'a> {
    map: PixmapMut<'a>,
    tr: Transform,
}
impl Ink<'_> {
    fn path(&mut self, path: &Path, rgb: u32, a: f32, width: f32) {
        let mut paint = Paint::default();
        paint.set_color_rgba8(
            (rgb >> 16) as u8,
            (rgb >> 8) as u8,
            rgb as u8,
            a.round() as u8,
        );
        if width == 0. {
            self.map
                .fill_path(path, &paint, FillRule::Winding, self.tr, None)
        } else {
            self.map.stroke_path(
                path,
                &paint,
                &Stroke {
                    width,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                },
                self.tr,
                None,
            )
        }
    }
    fn dot(&mut self, x: f32, y: f32, r: f32, c: u32, a: f32) {
        if let Some(path) = PathBuilder::from_circle(x, y, r) {
            self.path(&path, c, a, 0.)
        }
    }
    fn line(&mut self, pts: &[(f32, f32)], c: u32, a: f32, w: f32) {
        let mut p = PathBuilder::new();
        p.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            p.line_to(x, y)
        }
        if let Some(path) = p.finish() {
            self.path(&path, c, a, w);
        }
    }
}
impl Cat {
    pub(super) fn accents(&self, out: &mut [u8], size: u32, ox: f32, oy: f32, unit: f32) {
        let p = self.p;
        let Some(map) = PixmapMut::from_bytes(out, size, size) else {
            return;
        };
        let mut ink = Ink {
            map,
            tr: Transform::from_row(unit, 0., 0., unit, ox, oy),
        };
        let (hx, hy) = (self.head.x as f32, self.head.y as f32);
        if self.yarn_radius >= 3. && self.yarn_pos.z >= self.head.z.max(self.chest.z) - 12. {
            let x = self.yarn_pos.x as f32;
            let y = (self.yarn_pos.y + self.yarn_radius * 0.68) as f32;
            let dir = if self.body.nose.x >= 0. { 1. } else { -1. };
            let wag = (self.beat * 3.6).sin() as f32 * 2.4;
            let mut b = PathBuilder::new();
            b.move_to(x + dir * 4., y);
            b.cubic_to(
                x + dir * 11.,
                y + 6. + wag,
                x + dir * 15.,
                y - 2. - wag,
                x + dir * 23.,
                y + 4. + wag * 0.5,
            );
            ink.path(&b.finish().unwrap(), 0xbe2d59, 205., 1.65);
        }
        if p.slap_l.max(p.slap_r) > 0.02 {
            let both = p.slap_l.min(p.slap_r) > 0.02;
            let foot = if both {
                (self.paws[0] + self.paws[1]) * 0.5
            } else {
                self.paws[(p.slap_r > p.slap_l) as usize]
            };
            let power = p.slap_l.max(p.slap_r) as f32;
            let gx = (foot.x + self.body.nose.x * 4.5) as f32;
            let gy = (Axes::BELOW * (foot.dot(Axes::CAMERA.nose) + 4.5)) as f32;
            let base = (self.body.nose.y * 0.45 + 0.2).atan2(self.body.nose.x) as f32;
            let count = if both { 6 } else { 5 };
            for i in 0..count {
                let angle =
                    base + (i as f32 / (count - 1) as f32 - 0.5) * if both { 2.65 } else { 2.35 };
                let r = if both { 10.5 } else { 7.5 }
                    + (1. - power) * 5.5
                    + if i % 2 == 0 { 1.1 } else { 0. };
                let at = |t: f32| (gx + angle.cos() * t, gy + angle.sin() * t * 0.52);
                ink.line(
                    &[at(r), at(r + if both { 5.6 } else { 4.8 } + 1.8 * power)],
                    if self.coat == 6 { 0x4e3437 } else { 0x201a1e },
                    235. * (power * 1.25).min(1.),
                    2.05,
                );
            }
            ink.dot(
                gx + (base - 1.2).cos() * (20. - 6. * power),
                gy + (base - 1.2).sin() * (10.5 - 3. * power),
                2.1,
                0xffd670,
                165. * Ease::ramp(power as f64, 0.35, 0.85) as f32,
            );
        }
        if p.spinner > 0.02 {
            let spot = self.head
                + if self.face.nose.z > 0.15 {
                    self.face.project(0., 6.8, 17.2) * self.head_size
                } else {
                    Axes::CAMERA.up * 26.
                };
            for k in 0..8 {
                let u = k as f32 / 8.;
                let angle = TAU * u - PI * 0.5;
                let w = (1. - (self.beat as f32 * 1.25 - u).rem_euclid(1.) * 1.15).max(0.);
                let x = spot.x as f32 + angle.cos() * 4.8;
                let y = spot.y as f32 + angle.sin() * 4.8;
                ink.dot(
                    x,
                    y,
                    1.7 + 0.75 * w,
                    0x302a30,
                    (40. + 105. * w) * p.spinner as f32,
                );
                ink.dot(
                    x,
                    y,
                    1.15 + 0.75 * w,
                    0xffffff,
                    (65. + 190. * w) * p.spinner as f32,
                );
            }
        }
        if p.snooze > 0.02 {
            for k in 0..3 {
                let u = (self.beat * 0.32 + k as f64 / 3.).fract();
                let a = (195. * Ease::window(u, 0., 0.18, 0.75, 1.) * p.snooze) as f32;
                let u = u as f32;
                let x = hx + 18. + u * 15. + (u * TAU).sin() * 1.8;
                let y = hy - 16. - u * 36.;
                let s = 5. + u * 5.;
                ink.line(
                    &[(x, y), (x + s * 0.8, y), (x, y + s), (x + s * 0.8, y + s)],
                    0x5e5a62,
                    a,
                    s * 0.21,
                );
            }
        }
        if p.hearts > 0.02 {
            for (k, side) in [-19., 21., 14.].into_iter().enumerate() {
                let u = (p.phase * 0.55 + k as f64 * 0.333).fract();
                let a = (Ease::window(u, 0., 0.16, 0.74, 1.) * p.hearts) as f32;
                let u = u as f32;
                let x = hx + side + (u * TAU + k as f32).sin() * 3.5;
                let y = hy - 22. - u * 24. + if k == 2 { 6. } else { 0. };
                let s = 3.8 + (u * PI).sin() * 2.;
                let mut b = PathBuilder::new();
                b.move_to(x, y + s * 0.9);
                b.cubic_to(
                    x - s * 1.2,
                    y + s * 0.1,
                    x - s * 1.15,
                    y - s * 0.85,
                    x,
                    y - s * 0.25,
                );
                b.cubic_to(
                    x + s * 1.15,
                    y - s * 0.85,
                    x + s * 1.2,
                    y + s * 0.1,
                    x,
                    y + s * 0.9,
                );
                b.close();
                let path = b.finish().unwrap();
                ink.path(
                    &path,
                    if k == 1 { 0xe8bf48 } else { 0xff8ea2 },
                    245. * a,
                    0.,
                );
                ink.path(&path, 0xffffff, 90. * a, 1.1);
            }
            let a = (125. * Ease::ramp(p.hearts, 0.5, 0.85)) as f32;
            let mid = (self.hips + self.chest) * 0.5;
            for dir in [-1., 1.] {
                for r in [25., 29.5] {
                    let points = std::array::from_fn::<_, 12, _>(|i| {
                        let t = (i as f32 / 11. - 0.5) * 0.977;
                        (
                            mid.x as f32 + dir * r * t.cos(),
                            mid.y as f32 - 2. + r * 0.82 * t.sin(),
                        )
                    });
                    ink.line(&points, 0x827e86, a, 1.45);
                }
            }
        }
        if p.stars > 0.02 {
            let cx = hx * 0.65 + self.chest.x as f32 * 0.35;
            let top = self.head.y.min(self.chest.y);
            let cy = (top - 22.).min(top.min(self.paws[0].y).min(self.paws[1].y) - 12.) as f32;
            for k in 0..4 {
                let t = p.phase as f32 * 2.4 + k as f32 * PI * 0.5;
                let x = cx + t.cos() * 22.;
                let y = cy + t.sin() * 7.5;
                let a = 240. * p.stars as f32 * (0.72 + 0.28 * t.sin());
                let mut b = PathBuilder::new();
                for i in 0..10 {
                    let angle = PI * (i as f32 / 5. - 0.5);
                    let r = 4.3 * (0.82 + 0.22 * t.sin()) * if i % 2 == 0 { 1. } else { 0.44 };
                    if i == 0 {
                        b.move_to(x, y - r)
                    } else {
                        b.line_to(x + r * angle.cos(), y + r * angle.sin())
                    }
                }
                b.close();
                let path = b.finish().unwrap();
                ink.path(&path, 0xf4c842, a, 0.);
                ink.path(&path, 0xa87818, a * 0.55, 0.9);
            }
        }
        if p.call > 0.02 {
            let x = (hx + 16.).clamp(-60., 60.);
            let y = (hy - 52.).clamp(-128., -46.) + (p.phase as f32 * TAU).sin() * 1.5;
            let k = unit * (0.86 + 0.14 * Ease::smooth((p.call * 1.6).min(1.)) as f32);
            ink.tr = Transform::from_row(k, 0., 0., k, ox + x * unit, oy + y * unit);
            let a = p.call as f32;
            let tx = ((hx - x) * 0.55).clamp(-18., 18.);
            for (x, y, r) in [(tx * 0.60, 18.3, 3.2), (tx * 0.88, 25.1, 2.1)] {
                ink.dot(x, y, r + 1., 0x221c22, 240. * a);
                ink.dot(x, y, r - 1., 0xfffdfa, 250. * a);
            }
            for (c, w) in [(0x221c22, 29.15), (0xfffdfa, 24.85)] {
                ink.line(&[(-18.5, 0.), (18.5, 0.)], c, 245. * a, w)
            }
            // Hand-lettered speech bubble, independent of installed fonts.
            for pts in [
                &[(-19., 4.), (-19., -4.), (-16., 1.), (-13., -4.), (-13., 4.)][..],
                &[(-5., -4.), (-10., -4.), (-10., 4.), (-5., 4.)],
                &[(-10., 0.), (-6., 0.)],
                &[
                    (-2., -3.),
                    (-1., -4.),
                    (2., -4.),
                    (3., -3.),
                    (3., 3.),
                    (2., 4.),
                    (-1., 4.),
                    (-2., 3.),
                    (-2., -3.),
                ],
                &[(6., -4.), (8., 4.), (11., -2.), (14., 4.), (16., -4.)],
                &[(19., -4.), (19., 1.)],
                &[(19., 3.8), (19., 4.)],
            ] {
                ink.line(pts, 0x1c161c, 240. * a, 1.7);
            }
        }
    }
}
