use super::*;

// Rasterize the near side of each projected ellipsoid into a shared depth field.
impl Cat {
    pub(super) fn span(
        &mut self,
        center: V,
        r: f32,
        part: i32,
        xx: f32,
        yy: f32,
        xy: f32,
        zx: f32,
        zy: f32,
        zz: f32,
    ) {
        let s = self.samples as f32;
        let cx = ((center.x + 105.) * s as f64 - 0.5) as f32;
        let cy = ((center.y + 139.) * s as f64 - 0.5) as f32;
        let x0 = (self.radius + 1).max((cx - r * s) as i32);
        let y0 = (self.radius + 1).max((cy - r * s) as i32);
        let x1 = (self.w - self.radius - 2).min((cx + r * s) as i32);
        let y1 = (self.h - self.radius - 2).min((cy + r * s) as i32);
        if x0 > x1 || y0 > y1 {
            return;
        }
        self.x_min = self.x_min.min(x0);
        self.x_max = self.x_max.max(x1);
        self.y_min = self.y_min.min(y0);
        self.y_max = self.y_max.max(y1);
        let inv = 0.5 / xx;
        let k = 1. / s;
        for y in y0..=y1 {
            let dy = (y as f32 - cy) * k;
            let line = 1. - yy * dy * dy;
            let skew = dy * xy;
            let disc = skew * skew + 4. * xx * line;
            if disc <= 0. {
                continue;
            }
            let half = disc.sqrt() * inv;
            let mid = -skew * inv;
            let lo = x0.max((cx + (mid - half) * s).ceil() as i32);
            let hi = x1.min((cx + (mid + half) * s).floor() as i32);
            let mut dx = (lo as f32 - cx) * k;
            for x in lo..=hi {
                let inside = line - dx * (xx * dx + skew);
                let base = center.z as f32 + dy * zy + dx * zx;
                dx += k;
                if inside <= 0. {
                    continue;
                }
                let i = (y * self.w + x) as usize;
                let old = self.parts[i] as i32;
                let z = base + (inside * zz).sqrt();
                if old != 0 {
                    let diff = z - self.depth[i];
                    // Smooth the join between leg sockets and trunk, retaining the nearest material.
                    if (part == Self::TRUNK && (4..8).contains(&old)
                        || old == Self::TRUNK && (4..8).contains(&part))
                        && diff.abs() < 7.2
                    {
                        let f = (7.2 - diff.abs()) * (1. / 7.2);
                        self.depth[i] = z.max(self.depth[i]) + f * f * 1.8;
                        if diff > 0. {
                            self.parts[i] = part as u8
                        }
                        continue;
                    }
                    if diff <= 0. {
                        continue;
                    }
                }
                self.depth[i] = z;
                self.parts[i] = part as u8;
            }
        }
    }
    fn soften(&mut self) {
        let d = self.soft_d as usize;
        let w = self.w as usize;
        let (l, r, t, b) = (
            self.x_min as usize - d - 1,
            self.x_max as usize + d,
            self.y_min as usize - d - 1,
            self.y_max as usize + d,
        );
        let ii = &mut self.integral;
        ii[t * w + l..=t * w + r].fill(0);
        for y in t + 1..=b {
            let mut sum = 0;
            ii[y * w + l] = 0;
            for x in l + 1..=r {
                let i = y * w + x;
                sum += (self.parts[i] != 0) as i32;
                ii[i] = sum + ii[i - w];
            }
        }
        let low = (0.472 * ((2 * d + 1).pow(2)) as f64) as i32;
        for y in self.y_min..=self.y_max {
            for x in self.x_min..=self.x_max {
                let i = (y * self.w + x) as usize;
                let a = i + d * w;
                let b = i - (d + 1) * w;
                let score = ii[a + d] - ii[a - d - 1] - ii[b + d] + ii[b - d - 1];
                if score < low {
                    self.parts[i] = 0;
                } else if self.parts[i] == 0 {
                    for n in 1..=d {
                        if let Some(j) = [i + n, i + w * n, i - n, i - w * n]
                            .into_iter()
                            .find(|&j| self.parts[j] != 0)
                        {
                            self.parts[i] = self.parts[j];
                            self.depth[i] = self.depth[j];
                            break;
                        }
                    }
                }
            }
        }
    }
    fn paint(&mut self) {
        for y in self.y_min..=self.y_max {
            let mut x = self.x_min;
            while x <= self.x_max {
                if self.parts[(y * self.w + x) as usize] == 0 {
                    x += 1;
                    continue;
                }
                let lo = x;
                while x <= self.x_max && self.parts[(y * self.w + x) as usize] != 0 {
                    x += 1
                }
                for j in -self.radius..=self.radius {
                    let d = self.rim[j.unsigned_abs() as usize];
                    let off = (y + j) * self.w;
                    self.pixels[(off + lo - d) as usize..(off + x + d) as usize].fill(self.border);
                }
            }
        }
        let w = self.w as usize;
        let gap = (0.6 * self.samples as f32).round() as usize;
        let k = 1. / self.samples as f32;
        let nz = 2. * k;
        for y in self.y_min..=self.y_max {
            for x in self.x_min..=self.x_max {
                let i = (y * self.w + x) as usize;
                let id = self.parts[i];
                if id == 0 {
                    continue;
                }
                let z = self.depth[i];
                let near = |j: usize| {
                    if self.parts[j] != 0 && (self.depth[j] - z).abs() < 4.5 {
                        self.depth[j]
                    } else {
                        z
                    }
                };
                let dx = near(i + 1) - near(i - 1);
                let dy = near(i + w) - near(i - w);
                let inv = 1. / (dx * dx + dy * dy + nz * nz).sqrt();
                let shade = ((0.24 * dx + 0.62 * dy + 0.74 * nz) * inv) as f64 - 0.58;
                let mut color = self.pigment(
                    (x as f64 + 0.5) * k as f64 - 105.,
                    (y as f64 + 0.5) * k as f64 - 139.,
                    z as f64,
                    id as i32,
                    shade,
                );
                if id != 1 && id != 3 {
                    let mut cw = 0f64;
                    for j in [i + gap, i - gap, i + w * gap, i - w * gap] {
                        if id != self.parts[j] {
                            cw = cw.max(Self::crease_weight_fast(
                                id,
                                self.parts[j],
                                z - self.depth[j],
                            ))
                        }
                    }
                    if cw > 0.02 {
                        color = Self::blend(color, self.seam, cw)
                    }
                }
                self.pixels[i] = color;
            }
        }
    }
}

// Premultiplied RGBA throughout the raster pass.
fn over(dst: &mut [u8], src: [i32; 4]) {
    for (d, v) in dst.iter_mut().zip(src) {
        *d = (v + (*d as i32 * (255 - src[3]) + 127) / 255).min(255) as u8;
    }
}
impl Cat {
    pub fn draw(
        &mut self,
        pet: &Kitten,
        coat: usize,
        unit: f32,
        time: f64,
        side: usize,
        out: &mut [u8],
    ) {
        assert_eq!(out.len(), side * side * 4);
        let unit = unit.clamp(0.1, 4.);
        let samples = if unit > 1.85 { 3 } else { 2 };
        if self.samples != samples {
            self.samples = samples;
            self.w = Self::WIDTH * samples;
            self.h = Self::HEIGHT * samples;
            let len = (self.w * self.h) as usize;
            self.depth.resize(len, 0.);
            self.parts.resize(len, 0);
            self.pixels.resize(len, 0);
            self.integral.resize(len, 0);
            self.radius = (3.15 * samples as f64).round() as i32;
            self.soft_d = (2.05 * samples as f64).round() as i32;
            self.rim = (0..=self.radius)
                .map(|i| ((self.radius * self.radius - i * i) as f64).sqrt().round() as i32)
                .collect();
        }
        self.parts.fill(0);
        self.pixels.fill(0);
        out.fill(0);
        self.x_min = self.w;
        self.y_min = self.h;
        self.x_max = 0;
        self.y_max = 0;
        self.p = pet.pose;
        self.coat = coat.min(6) as i32;
        self.beat = time;
        self.solve();
        self.palette();
        self.build();
        if self.x_max < self.x_min {
            return;
        }
        self.soften();
        self.paint();
        let ox = (pet.x - (pet.x - side as f64 * 0.5).round_ties_even()) as f32;
        let oy = (pet.y - (pet.y - side as f64 * 0.7).round_ties_even()) as f32;
        let mut shadow = |x: f32, y: f32, rx: f32, ry: f32, a: f32| {
            let (x, y, rx, ry) = (ox + x * unit, oy + y * unit, rx * unit, ry * unit);
            if rx < 1. || ry < 1. {
                return;
            }
            for row in (y - ry) as usize..side.min((y + ry).ceil() as usize) {
                for col in (x - rx) as usize..side.min((x + rx).ceil() as usize) {
                    let fall = 1.
                        - ((col as f32 + 0.5 - x) / rx).powi(2)
                        - ((row as f32 + 0.5 - y) / ry).powi(2);
                    if fall > 0. {
                        let sa = (a * fall * fall).round() as i32;
                        over(
                            &mut out[(row * side + col) * 4..],
                            [
                                (45 * sa + 127) / 255,
                                (32 * sa + 127) / 255,
                                (31 * sa + 127) / 255,
                                sa,
                            ],
                        );
                    }
                }
            }
        };
        let project = |v: V| {
            let h = v.dot(Axes::CAMERA.up);
            (
                (v.x + h * 0.23) as f32,
                (Axes::BELOW * (v.dot(Axes::CAMERA.nose) + h * 0.08)) as f32,
                h,
            )
        };
        let (x, y, l) = project(self.hips);
        let (xx, yy, r) = project(self.chest);
        let shrink = (1. / (1. + (l.min(r) - 22.).max(0.) * 0.012)) as f32;
        shadow(
            (x + xx) * 0.5,
            (y + yy) * 0.5,
            (x - xx).abs() * 0.5 + 19.5 * shrink,
            (y - yy).abs() * 0.5 + 6.8 * shrink,
            (22. * shrink).round().max(8.),
        );
        for foot in self.paws {
            if foot.dot(Axes::CAMERA.up) <= 14. {
                shadow(
                    foot.x as f32,
                    (Axes::BELOW * foot.dot(Axes::CAMERA.nose)) as f32,
                    8.6,
                    3.4,
                    (18. * shrink).round().max(6.),
                );
            }
        }
        if self.yarn_radius > 2. {
            let s = self.yarn_radius as f32 * 1.25;
            shadow(
                self.yarn_pos.x as f32,
                (Axes::BELOW * self.yarn_pos.dot(Axes::CAMERA.nose)) as f32,
                s,
                s * 0.38,
                20.,
            );
        }
        let scale = samples as f64 / unit as f64;
        let step = (scale * 65536.).round_ties_even() as i32;
        let left = (ox
            + (self.x_min - self.radius - 2 - 105 * samples) as f32 * (unit / samples as f32))
            .floor() as usize;
        let sx0 = (((left as f64 + 0.5 - ox as f64) * scale + (105 * samples) as f64 - 0.5)
            * 65536.)
            .round_ties_even() as i32;
        for row in 0..side {
            let sy = (((row as f64 + 0.5 - oy as f64) * scale + (139 * samples) as f64 - 0.5)
                * 65536.)
                .round_ties_even() as i32;
            let y = sy >> 16;
            if y < 0 || y >= self.h - 1 {
                continue;
            }
            let fy = (sy >> 8) & 255;
            for col in left..side {
                let sx = sx0 + (col - left) as i32 * step;
                let x = sx >> 16;
                if x < 0 || x >= self.w - 1 {
                    continue;
                }
                let fx = (sx >> 8) & 255;
                let i = (y * self.w + x) as usize;
                let j = i + self.w as usize;
                let [a, b, c, d] = [i, i + 1, j, j + 1].map(|n| self.pixels[n]);
                if a | b | c | d == 0 {
                    continue;
                }
                let weights = [
                    (256 - fx) * (256 - fy),
                    fx * (256 - fy),
                    (256 - fx) * fy,
                    fx * fy,
                ]
                .map(|a| a >> 8);
                let color = [16, 8, 0, 24].map(|shift| {
                    ([a, b, c, d]
                        .into_iter()
                        .zip(weights)
                        .map(|(v, w)| ((v >> shift) & 255) * w)
                        .sum::<i32>()
                        + 128)
                        >> 8
                });
                over(&mut out[(row * side + col) * 4..], color);
            }
        }
        self.accents(out, side as u32, ox, oy, unit);
    }
}
