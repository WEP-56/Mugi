use super::*;
impl Footwork {
    pub fn reset(&mut self) {
        self.legs.fill(Default::default());
    }
    pub fn align_stride(&mut self, fast: bool, old: Posture) -> f64 {
        let mut best: f64 = f64::INFINITY;
        let mut phase: f64 = 0.0;

        // Match support contacts, not the previous wall-clock time. A walk can
        // turn into a run with either of the front paws leading.
        for sample in 0..24 {
            let t: f64 = (sample as f64) / 24.0;
            let mut score: f64 = 0.0;

            for j in 0..4 {
                let mut curl = 0.;

                let d: V = Moves::step(fast, t, j, (if fast { 100 } else { 40 }) as f64, &mut curl)
                    - old.foot(j);

                score += d.z * d.z + 2.0 * d.y * d.y;
            }
            if score < best {
                phase = t;
                best = score;
            }
        }
        phase
    }
    pub fn plant(
        &mut self,
        p: &mut Posture,
        path: &Pursuit,
        dt: f64,
        swat: i32,
        stationary: bool,
        lifted: bool,
        carry: f64,
    ) {
        let forward: V = Pursuit::forward(path.yaw + p.yaw);
        let side: V = Pursuit::right(path.yaw + p.yaw);

        let origin: V = path.center + p.offset;

        let mut active: i32 = 0;

        let pace: f64 = path.travel.length() + 20.0 * f64::abs(path.turn_rate);

        let duration: f64 = Ease::bound(0.17 - pace * 0.0002, 0.09, 0.17);

        let quiet: bool = path.speed < 14.0 && f64::abs(path.turn_rate) < 0.6;

        for i in 0..4 {
            let mut foot: V = p.foot(i);

            self.preferred[i as usize] = origin + side * foot.x + forward * foot.z;
            let reaching: bool = i < 2 && (carry > 0.02 || swat == 3 || swat == i + 1);

            let mut leg: Foot = self.legs[i as usize];

            if lifted || foot.y > 0.9 || reaching {
                leg.stepping = false;
                leg.planted = leg.stepping;
                leg.home = self.preferred[i as usize];
                leg.height = 0.0;
                self.strain[i as usize] = -1.0;
            } else {
                if leg.stepping {
                    leg.clock += dt;
                    let u: f64 = Ease::limit(leg.clock / leg.duration);

                    leg.to = V::mix(
                        leg.to,
                        self.preferred[i as usize] + path.travel * (duration * 0.53),
                        Ease::ramp(u, 0.73, 0.33),
                    );
                    leg.home = V::mix(leg.from, leg.to, Ease::smooth(u));
                    foot.y += leg.height * f64::sin(u * std::f64::consts::PI);
                    p.put(i, foot);
                    leg.stepping = u < 1.0;
                    leg.planted = !leg.stepping;
                    if leg.stepping {
                        active += 1;
                    }
                    self.strain[i as usize] = -1.0;
                } else {
                    if !leg.planted {
                        leg.home = self.preferred[i as usize];
                        leg.planted = true;
                    }
                    self.strain[i as usize] = (leg.home - self.preferred[i as usize]).length();
                }
            }
            self.legs[i as usize] = leg;
        }
        for _n in 0..4 {
            let mut index: i32 = -1;

            let mut worst: f64 = 0.0;

            for j in 0..4 {
                // Mirror-symmetric targets can differ by a few ulps across math libraries.
                // Keep the original foot order for ties so landing timing stays stable.
                if self.strain[j as usize] > worst + 1e-10 {
                    index = j;
                    worst = self.strain[j as usize];
                }
            }
            if index < 0 {
                break;
            }
            self.strain[index as usize] = -1.0;
            let large: bool = worst > 17.0;

            if large
                || (active < 2
                    && !self.legs[(index ^ 1) as usize].stepping
                    && worst > (if quiet && stationary { 2.2 } else { 9.0 }))
            {
                let mut f: Foot = self.legs[index as usize];

                f.stepping = true;
                f.clock = 0.0;
                f.duration = duration * (if large { 0.75 } else { 1.0 });
                f.from = f.home;
                f.to = self.preferred[index as usize];
                f.height = Ease::bound(3.0 + worst * 0.35, 4.0, 9.0);
                self.legs[index as usize] = f;
                active += 1;
            }
        }
        for i in 0..4 {
            let mut delta: V = self.legs[i as usize].home - self.preferred[i as usize];

            let size: f64 = delta.length();

            if size > 16.0 {
                delta *= 16.0 / size;
            }
            let mut foot: V = p.foot(i);

            foot.x += delta.dot(side);
            foot.z += delta.dot(forward);
            p.put(i, foot);
        }
    }
}
impl Foot {}
impl ShakeDetector {
    pub fn clear(&mut self, v: V, t: f64, lockout: f64) {
        self.middle = v;
        self.last = self.middle;
        self.start = self.last;
        self.axis = V::default();
        self.hard = 0;
        self.count = self.hard;
        self.total = 0.0;
        self.previous_length = self.total;
        self.changed = t;
        self.since = self.changed;
        self.blocked = t + lockout;
    }
    pub fn push(&mut self, v: V, t: f64) -> i32 {
        if t < self.blocked {
            self.last = v;
            self.start = self.last;
            self.changed = t;
            self.since = self.changed;
            return 0;
        }
        if t - self.changed > 0.35 {
            self.clear(v, t, 0.);
            return 0;
        }
        let delta: V = v - self.last;

        if delta.length_squared() < 12.0 {
            return 0;
        }
        self.changed = t;
        let stroke: V = self.last - self.start;

        if self.axis.length_squared() < 0.5 {
            self.axis = delta.unit(V::X);
        }
        let len: f64 = stroke.length();

        if delta.dot(self.axis) < -1.5 && len >= 7.0 {
            let duration: f64 = f64::max(0.01, t - self.since);

            let speed: f64 = len / duration;

            let aligned: bool = delta.unit(self.axis).dot(stroke.unit(self.axis)) < -0.72;

            if !aligned || duration > 0.36 || speed < 40.0 || len > 320.0 {
                self.clear(self.last, t, 0.);
            } else {
                if self.count >= 2
                    && self.previous_length > 0.0
                    && (len > self.previous_length * 1.55 || len < self.previous_length * 0.33)
                {
                    self.hard = 0;
                    self.count = self.hard;
                    self.total = 0.0;
                }
                self.middle = (self.last + self.start) * 0.5;
                self.width = len;
                self.count += 1;
                self.total += duration;
                self.hard = if len >= 55.0 && speed > 1100.0 {
                    self.hard + 1
                } else {
                    0
                };
                self.previous_length = len;
                self.start = self.last;
                self.since = t;
            }
            self.axis = delta.unit(V::X);
            self.last = v;
            if self.hard >= 4 {
                return 2;
            }
            if self.count >= 3 && self.total >= 0.45 && speed <= 1100.0 && len <= 200.0 {
                return 1;
            }
            return 0;
        }
        if stroke.length() > 7.0 && f64::abs(stroke.dot(self.axis)) / stroke.length() < 0.69 {
            self.clear(v, t, 0.);
        }
        self.last = v;
        0
    }
}
