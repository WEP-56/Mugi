use super::*;
impl Axes {
    pub const BELOW: f64 = 0.374606593415912;
    pub const ACROSS: f64 = 0.927183854566787;
    pub const CAMERA: Axes = Axes::new(
        V::X,
        V::new(0.0, -Axes::ACROSS, Axes::BELOW),
        V::new(0.0, Axes::BELOW, Axes::ACROSS),
    );
    pub fn transform(&self, p: V) -> V {
        self.side * p.x + self.up * p.y + self.nose * p.z
    }
    pub fn project(&self, x: f64, y: f64, z: f64) -> V {
        self.side * x + self.up * y + self.nose * z
    }
    pub fn inverse(&self, p: V) -> V {
        V::new(p.dot(self.side), p.dot(self.up), p.dot(self.nose))
    }
    pub fn turn(&self, yaw: f64, nod: f64, tilt: f64) -> Axes {
        let dir: V = self.side * f64::sin(yaw) + self.nose * f64::cos(yaw);

        let across: V = self.side * f64::cos(yaw) - self.nose * f64::sin(yaw);

        let normal: V = self.up * f64::cos(nod) + dir * f64::sin(nod);

        Axes::new(
            across * f64::cos(tilt) + normal * f64::sin(tilt),
            normal * f64::cos(tilt) - across * f64::sin(tilt),
            dir * f64::cos(nod) - self.up * f64::sin(nod),
        )
    }
}
impl Ease {
    pub const TAU: f64 = std::f64::consts::PI * 2.0;
    pub fn bound(x: f64, lo: f64, hi: f64) -> f64 {
        f64::max(lo, f64::min(x, hi))
    }
    pub fn limit(x: f64) -> f64 {
        x.clamp(0., 1.)
    }
    pub fn mix(a: f64, b: f64, t: f64) -> f64 {
        a + (b - a) * t
    }
    pub fn smooth(mut t: f64) -> f64 {
        t = Ease::limit(t);
        t * t * (3.0 - 2.0 * t)
    }
    pub fn ramp(t: f64, a: f64, b: f64) -> f64 {
        Ease::smooth((t - a) / (b - a))
    }
    pub fn window(t: f64, start: f64, hi: f64, end_hi: f64, end: f64) -> f64 {
        Ease::ramp(t, start, hi) * Ease::ramp(t, end, end_hi)
    }
    pub fn fraction(t: f64) -> f64 {
        t - f64::floor(t)
    }
    pub fn delta(t: f64) -> f64 {
        t - (t / Self::TAU).round_ties_even() * Self::TAU
    }
    pub fn follow(rate: f64, dt: f64) -> f64 {
        1.0 - f64::exp(-rate * dt)
    }
    pub fn pulse(t: f64, middle: f64, radius: f64) -> f64 {
        Ease::smooth(1.0 - f64::abs(t - middle) / radius)
    }
}
impl Posture {
    pub fn foot(&self, i: i32) -> V {
        if i == 0 {
            self.fl
        } else {
            if i == 1 {
                self.fr
            } else {
                if i == 2 { self.bl } else { self.br }
            }
        }
    }
    pub fn curl(&self, i: i32) -> f64 {
        if i == 0 {
            self.curl_fl
        } else {
            if i == 1 {
                self.curl_fr
            } else {
                if i == 2 { self.curl_bl } else { self.curl_br }
            }
        }
    }
    pub fn put(&mut self, i: i32, point: V) {
        match i {
            0 => {
                self.fl = point;
            }
            1 => {
                self.fr = point;
            }
            2 => {
                self.bl = point;
            }
            _ => {
                self.br = point;
            }
        }
    }
    pub fn ears(&mut self, fold: f64, splay: f64) {
        self.ear_r = fold;
        self.ear_l = self.ear_r;
        self.spread_r = splay;
        self.spread_l = self.spread_r;
    }
    pub fn tail(&mut self, rise: f64, angle: f64, curl: f64, arc: f64) {
        self.tail_rise = rise;
        self.tail_side = angle;
        self.bend = curl;
        self.hook = arc;
    }
    pub fn stand() -> Posture {
        let p: Posture = Posture {
            hips: V::new(0.0, 28.0, -16.5),
            chest: V::new(0.0, 29.5, 14.0),
            head: V::new(0.0, 53.0, 23.0),
            fl: V::new(10.0, 0.0, 17.0),
            fr: V::new(-10.0, 0.0, 17.0),
            bl: V::new(10.0, 0.0, -17.0),
            br: V::new(-10.0, 0.0, -17.0),
            open: 1.0,
            scale: 1.0,
            ground: 1.0,
            tail_rise: 0.873,
            bend: 0.83,
            ..Default::default()
        };

        p
    }
    pub fn mix(mut a: Posture, mut b: Posture, t: f64, mut tail: f64) -> Posture {
        if tail < 0.0 {
            tail = t;
        }
        if t >= 1.0 && tail >= 1.0 {
            return b;
        }
        if t <= 0.0 && tail <= 0.0 {
            return a;
        }
        b.yaw = a.yaw + Ease::delta(b.yaw - a.yaw);
        b.pitch = a.pitch + Ease::delta(b.pitch - a.pitch);
        b.roll = a.roll + Ease::delta(b.roll - a.roll);
        a.offset = V::mix(a.offset, b.offset, t);
        a.hips = V::mix(a.hips, b.hips, t);
        a.chest = V::mix(a.chest, b.chest, t);
        a.head = V::mix(a.head, b.head, t);
        a.look = V::mix(a.look, b.look, t);
        a.fl = V::mix(a.fl, b.fl, t);
        a.fr = V::mix(a.fr, b.fr, t);
        a.bl = V::mix(a.bl, b.bl, t);
        a.br = V::mix(a.br, b.br, t);
        a.yaw = Ease::mix(a.yaw, b.yaw, t);
        a.pitch = Ease::mix(a.pitch, b.pitch, t);
        a.roll = Ease::mix(a.roll, b.roll, t);
        a.pivot = Ease::mix(a.pivot, b.pivot, t);
        a.scale = Ease::mix(a.scale, b.scale, t);
        a.hip_tilt = Ease::mix(a.hip_tilt, b.hip_tilt, t);
        a.chest_tilt = Ease::mix(a.chest_tilt, b.chest_tilt, t);
        a.curl_fl = Ease::mix(a.curl_fl, b.curl_fl, t);
        a.curl_fr = Ease::mix(a.curl_fr, b.curl_fr, t);
        a.curl_bl = Ease::mix(a.curl_bl, b.curl_bl, t);
        a.curl_br = Ease::mix(a.curl_br, b.curl_br, t);
        a.ear_l = Ease::mix(a.ear_l, b.ear_l, t);
        a.ear_r = Ease::mix(a.ear_r, b.ear_r, t);
        a.spread_l = Ease::mix(a.spread_l, b.spread_l, t);
        a.spread_r = Ease::mix(a.spread_r, b.spread_r, t);
        a.tail_rise = Ease::mix(a.tail_rise, b.tail_rise, tail);
        a.tail_side = Ease::mix(a.tail_side, b.tail_side, tail);
        a.bend = Ease::mix(a.bend, b.bend, tail);
        a.hook = Ease::mix(a.hook, b.hook, tail);
        a.ripple = Ease::mix(a.ripple, b.ripple, tail);
        a.wave = Ease::mix(a.wave, b.wave, tail);
        a.ground = Ease::mix(a.ground, b.ground, tail);
        a.open = Ease::mix(a.open, b.open, t);
        a.gaze_x = Ease::mix(a.gaze_x, b.gaze_x, t);
        a.gaze_y = Ease::mix(a.gaze_y, b.gaze_y, t);
        a.happy = Ease::mix(a.happy, b.happy, t);
        a.dizzy = Ease::mix(a.dizzy, b.dizzy, t);
        a.mouth = Ease::mix(a.mouth, b.mouth, t);
        a.snooze = Ease::mix(a.snooze, b.snooze, t);
        a.hearts = Ease::mix(a.hearts, b.hearts, t);
        a.stars = Ease::mix(a.stars, b.stars, t);
        a.slap_l = Ease::mix(a.slap_l, b.slap_l, t);
        a.slap_r = Ease::mix(a.slap_r, b.slap_r, t);
        a.call = Ease::mix(a.call, b.call, t);
        a.spinner = Ease::mix(a.spinner, b.spinner, t);
        a.phase = Ease::mix(a.phase, b.phase, t);
        a.smile = Ease::mix(a.smile, b.smile, t);
        a.blush = Ease::mix(a.blush, b.blush, t);
        a.spark = Ease::mix(a.spark, b.spark, t);
        a.stretch = Ease::mix(a.stretch, b.stretch, t);
        a.tilt_tip = Ease::mix(a.tilt_tip, b.tilt_tip, t);
        a.pupil = Ease::mix(a.pupil, b.pupil, t);
        a
    }
}
