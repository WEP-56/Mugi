use super::*;
impl Pursuit {
    pub const RADIUS: f64 = 41.8;
    pub fn forward(angle: f64) -> V {
        V::new(f64::sin(angle), 0.0, f64::cos(angle))
    }
    pub fn right(angle: f64) -> V {
        V::new(f64::cos(angle), 0.0, -f64::sin(angle))
    }
    pub fn visible(v: V) -> f64 {
        f64::sqrt(v.x * v.x + v.z * v.z * Axes::BELOW * Axes::BELOW)
    }
    pub fn reset(&mut self, point: V) {
        self.count = 0;
        self.index = self.count;
        self.target = -std::f64::consts::PI / 4.0;
        self.yaw = self.target;
        self.rest_radius = Pursuit::RADIUS;
        self.center = point - Pursuit::forward(self.yaw) * Pursuit::RADIUS;
        self.previous = point;
        self.cursor = self.previous;
        self.prev_travel_speed = 0.0;
        self.brake_dip = self.prev_travel_speed;
        self.torque = self.brake_dip;
        self.spring = self.torque;
        self.spin_sign = self.spring;
        self.swerve = self.spin_sign;
        self.reverse = self.swerve;
        self.curb = self.reverse;
        self.screen_speed = self.curb;
        self.speed = self.screen_speed;
        self.turn_rate = self.speed;
        self.chase_vel = V::default();
        self.inertia = self.chase_vel;
        self.drag = self.inertia;
        self.lag = self.drag;
        self.travel = self.lag;
        self.velocity = self.travel;
        self.backing = false;
        self.pivoting = self.backing;
    }
    pub fn pivot(&mut self, to: f64, rate: f64) {
        self.pivoting = true;
        self.rotation_goal = to;
        self.turn_speed = rate;
    }
    pub fn rest_direction(&mut self, left: f64, right: f64, top: f64, bottom: f64) -> f64 {
        let cur_goal: V = self.cursor - Pursuit::forward(self.yaw) * Pursuit::RADIUS;

        let cur_margin: f64 = f64::min(cur_goal.x - left, right - cur_goal.x);

        let cur_vertical: f64 = f64::min(
            (cur_goal.z - top) * Axes::BELOW - 62.0,
            (bottom - cur_goal.z) * Axes::BELOW,
        );

        // Keep the natural arrival heading whenever inside screen margins and
        // not facing directly away from the viewer (avoid formulaic forced spins).
        if cur_margin >= 20.0 && cur_vertical >= 0.0 && f64::cos(self.yaw) >= -0.50 {
            return self.yaw;
        }
        let prefer: f64 = if self.yaw >= 0.0 { 0.88 } else { -0.88 };

        let mut best: f64 = self.yaw;
        let mut score: f64 = f64::INFINITY;

        for i in -20..=20 {
            let a: f64 = std::f64::consts::PI * (i as f64) * 0.05;

            let goal: V = self.cursor - Pursuit::forward(a) * Pursuit::RADIUS;

            let margin: f64 = f64::min(goal.x - left, right - goal.x);

            let vertical: f64 = f64::min(
                (goal.z - top) * Axes::BELOW - 62.0,
                (bottom - goal.z) * Axes::BELOW,
            );

            let back_penalty: f64 = if f64::cos(a) < -0.45 {
                4.0 * f64::abs(f64::cos(a) + 0.45)
            } else {
                0.0
            };

            let mut cost: f64 = f64::abs(Ease::delta(a - self.yaw))
                + 1.2 * f64::abs(Ease::delta(a - prefer))
                + back_penalty;

            cost += 0.06 * f64::max(0.0, 20.0 - margin)
                + ((if vertical < 0.0 { 50 } else { 0 }) as f64);
            if cost < score {
                score = cost;
                best = a;
            }
        }
        best
    }
    pub fn observe(&mut self, pointer: V, time: f64) {
        if self.count == 0 || (pointer - self.cursor).length_squared() > 0.0001 {
            self.index = (self.index + 1) % (self.recent.len() as i32);
            self.times[self.index as usize] = time;
            self.recent[self.index as usize] = pointer;
            self.count = i32::min(self.count + 1, self.recent.len() as i32);
        }
        self.cursor = pointer;
        self.velocity = V::default();
        if self.count > 1 {
            let mut a: i32 = self.index;

            let start: f64 = time - 0.05;

            {
                let mut n: i32 = 1;
                while n < self.count && self.times[a as usize] > start {
                    a = (a + (self.recent.len() as i32) - 1) % (self.recent.len() as i32);
                    n += 1;
                }
            }
            let mut anchor: V = self.recent[a as usize];

            if self.times[a as usize] < start && a != self.index {
                let b: i32 = (a + 1) % (self.recent.len() as i32);

                let period: f64 = self.times[b as usize] - self.times[a as usize];

                anchor = if period > 0.12 {
                    self.recent[b as usize]
                } else {
                    V::mix(
                        anchor,
                        self.recent[b as usize],
                        (start - self.times[a as usize]) / f64::max(0.001, period),
                    )
                };
            }
            self.velocity = (self.cursor - anchor) * 20.0;
        }
        self.screen_speed = Pursuit::visible(self.velocity);
    }
    pub fn land_at(&mut self, position: V, facing: f64, carry_vel: V) {
        self.center = position;
        self.target = facing;
        self.yaw = self.target;
        self.turn_rate = 0.0;
        self.chase_vel = carry_vel;
        self.speed = carry_vel.length();
        let normal: V = Pursuit::forward(self.yaw);

        self.curb = self.speed * f64::sqrt(normal.x * normal.x + 0.72 * 0.72 * normal.z * normal.z);
        self.backing = false;
        self.pivoting = self.backing;
    }
    pub fn follow(
        &mut self,
        goal: V,
        lead: V,
        dt: f64,
        freeze: bool,
        brake: bool,
        fast_return: bool,
    ) {
        let origin: V = self.center;

        if !freeze {
            let steps: i32 = i32::max(1, (f64::ceil(dt / 0.006)) as i32);

            let h: f64 = dt / (steps as f64);

            for n in 1..=steps {
                let point: V = V::mix(self.previous, goal, (n as f64) / (steps as f64));

                let mut ray: V = point - self.center;

                let mut distance: f64 = ray.length();

                let pace: f64 = Pursuit::visible(lead);

                if self.reverse > 7.0 && pace > 110.0 && !brake && !self.pivoting {
                    self.backing = true;
                }
                if pace < 70.0 || brake || ray.dot(lead) > 0.3 * Pursuit::RADIUS * lead.length() {
                    self.backing = false;
                }
                let mut anticipation: V = lead * (0.045 + 0.060 * Ease::ramp(pace, 150.0, 420.0));

                if anticipation.length_squared() > Pursuit::RADIUS * Pursuit::RADIUS * 2.56 {
                    anticipation = anticipation.unit(V::Z) * (1.6 * Pursuit::RADIUS);
                }
                let aim: V = ray + anticipation;

                if self.pivoting {
                    let gap: f64 = Ease::delta(self.rotation_goal - self.target);

                    self.target += Ease::bound(gap, -self.turn_speed * h, self.turn_speed * h);
                } else {
                    if self.backing {
                        self.target = f64::atan2(lead.x, lead.z);
                    } else {
                        if !brake
                            && aim.length()
                                > Pursuit::RADIUS * (0.45 - 0.25 * Ease::ramp(pace, 150.0, 420.0))
                        {
                            self.target = f64::atan2(aim.x, aim.z);
                        }
                    }
                }
                // Damped heading with a stable choice of side through a U-turn.
                let sprint: f64 = Ease::ramp(pace, 280.0, 850.0);

                let mut angle: f64 = Ease::delta(self.target - self.yaw);

                if f64::abs(angle) > 2.6 && self.spin_sign == 0.0 {
                    self.spin_sign = (if f64::sin(self.yaw) > 0.0 { -1 } else { 1 }) as f64;
                }
                if f64::abs(angle) > 2.4
                    && self.spin_sign != 0.0
                    && ((sign(angle)) as f64) != self.spin_sign
                {
                    angle += Ease::TAU * self.spin_sign;
                } else {
                    self.spin_sign = (if f64::abs(angle) > 0.6 {
                        sign(angle)
                    } else {
                        0
                    }) as f64;
                }
                let k_turn: f64 = Ease::mix(441.0, 540.0, sprint);
                let d_turn: f64 = Ease::mix(42.0, 46.0, sprint);
                let max_turn: f64 = Ease::mix(17.0, 22.0, sprint);

                self.turn_rate = Ease::bound(
                    self.turn_rate + h * (k_turn * angle - d_turn * self.turn_rate),
                    -max_turn,
                    max_turn,
                );
                self.yaw = Ease::delta(self.yaw + h * self.turn_rate);
                let rad: f64 = self.rest_radius;

                let front: V = Pursuit::forward(self.yaw);

                if self.pivoting {
                    let step: V = ray - front * rad;

                    self.center +=
                        step * f64::min(1.0, 700.0 * h / f64::max(0.0001, step.length()));
                    self.chase_vel = V::default();
                    continue;
                }
                // Multi-tier autonomous physical chasing:
                //   - Close & normal-pace zone: unhurried-to-brisk walking (up to ~245) without prematurely galloping
                //   - Far or fast-moving zone: smooth acceleration into trot -> full gallop (up to ~1060)
                //   - Smooth deceleration back through trot -> walk -> idle as kitten nears cursor
                if distance > rad {
                    let outside: f64 = distance - rad;

                    let far: f64 = Ease::ramp(outside, 165.0, 360.0);

                    let brisk: f64 =
                        Ease::ramp(pace, 290.0, 520.0) * Ease::ramp(outside, 65.0, 155.0);

                    let run_blend: f64 = if fast_return {
                        1.0
                    } else {
                        f64::max(far, brisk)
                    };

                    let walk_cap: f64 = Ease::mix(55.0, 240.0, Ease::ramp(outside, 4.0, 135.0));

                    let run_cap: f64 = if fast_return {
                        960.0
                    } else {
                        Ease::mix(320.0, 980.0, Ease::ramp(outside, 155.0, 440.0))
                    };

                    let mut desired_speed: f64 = Ease::mix(walk_cap, run_cap, run_blend);

                    if run_blend > 0.12 {
                        desired_speed = f64::min(1060.0, desired_speed + pace * 0.16 * run_blend);
                    }
                    let desired_vel: V = ray * (desired_speed / f64::max(0.0001, distance));

                    let accel_rate: f64 = if fast_return {
                        30.0
                    } else {
                        Ease::mix(10.5, 22.0, run_blend)
                    };

                    self.chase_vel =
                        V::mix(self.chase_vel, desired_vel, Ease::follow(accel_rate, h));
                    self.center += self.chase_vel * h;
                    ray = point - self.center;
                    distance = ray.length();
                } else {
                    self.chase_vel = V::mix(self.chase_vel, V::default(), Ease::follow(20.0, h));
                    self.center += self.chase_vel * h;
                    ray = point - self.center;
                    distance = ray.length();
                }
                // When the cursor reverses over a shoulder, step sideways and
                // turn. Pushing the whole body backwards looks like skating.
                let alignment: f64 = if distance < 0.45 * rad {
                    1.0
                } else {
                    Ease::ramp(ray.dot(front) / f64::max(0.001, distance), -0.1, 0.7)
                };

                let error: V = ray - front * rad;

                let along: f64 = lead.dot(front);

                let walk_back: f64 = Ease::ramp(pace, 4.0, 13.0) * Ease::ramp(pace, 125.0, 95.0);

                if error.length_squared() > 0.000001 && distance <= rad + 4.0 {
                    let rest: f64 = 210.0
                        * alignment
                        * (1.0 - 0.90 * Ease::ramp(pace, 260.0, 700.0))
                        * (if self.backing { 0.15 } else { 1.0 });

                    let limit: f64 = rest * h / f64::max(0.0001, Pursuit::visible(error));

                    let weight: f64 = 1.0 - 0.85 * walk_back * Ease::ramp(-along, 4.0, 25.0);

                    self.center += error * (weight * f64::min(Ease::follow(1.0 / 0.06, h), limit));
                }
                if along < -4.0 && distance <= rad + 14.0 {
                    self.reverse =
                        f64::min(60.0, self.reverse - along * h * Pursuit::visible(front));
                    let right: V = Pursuit::right(self.yaw);

                    let side: f64 = lead.dot(right);

                    if self.reverse < 10.0 && f64::abs(side) > 0.3 * lead.length() {
                        self.swerve = (sign(side)) as f64;
                    } else {
                        if self.swerve == 0.0 {
                            self.swerve = (if front.x > 0.0 { 1 } else { -1 }) as f64;
                        }
                    }
                    self.center +=
                        right * (self.swerve * h * f64::min(430.0, -5.5 * along * walk_back));
                } else {
                    self.reverse = f64::max(0.0, self.reverse - h * (40.0 + f64::max(0.0, along)));
                    if self.reverse == 0.0 {
                        self.swerve = 0.0;
                    }
                }
            }
        } else {
            self.turn_rate *= f64::exp(-dt * 20.0);
            self.chase_vel = V::default();
        }
        if self.pivoting && f64::abs(Ease::delta(self.yaw - self.rotation_goal)) < 0.03 {
            self.pivoting = false;
            self.target = self.yaw;
        }
        self.previous = goal;
        self.travel = (self.center - origin) / f64::max(0.001, dt);
        let tangent: V = Pursuit::right(self.yaw);
        let normal: V = Pursuit::forward(self.yaw);

        let v: f64 = self.travel.dot(normal);
        let sideway: f64 = 0.45 * self.travel.dot(tangent);

        self.speed = Ease::mix(
            self.speed,
            f64::sqrt(v * v + sideway * sideway),
            Ease::follow(1.0 / 0.045, dt),
        );
        self.curb = self.speed * f64::sqrt(normal.x * normal.x + 0.72 * 0.72 * normal.z * normal.z);
    }
    pub fn sway(&mut self, pose: &mut Posture, dt: f64, influence: f64) {
        // Secondary motion rides on acceleration, head-first turn wave, brake dip,
        // and the tail dragging as a counterbalance rudder behind the shoulders.
        let n: i32 = i32::max(2, (f64::ceil(dt / 0.010)) as i32);

        let h: f64 = dt / (n as f64);

        for _i in 0..n {
            self.lag = V::mix(self.lag, self.travel, Ease::follow(1.0 / 0.03, h));
            self.inertia += ((self.lag - self.drag) * 300.0 - self.inertia * 17.0) * h;
            self.drag += self.inertia * h;
            self.torque +=
                ((self.turn_rate * 0.075 - self.spring) * 210.0 - self.torque * 18.0) * h;
            self.spring += self.torque * h;
        }
        let cur_spd: f64 = self.travel.length();

        let decel: f64 = (self.prev_travel_speed - cur_spd) / f64::max(0.01, dt);

        self.prev_travel_speed = cur_spd;
        let want_brake: f64 = if decel > 260.0 && cur_spd > 85.0 {
            Ease::ramp(decel, 260.0, 900.0) * Ease::ramp(cur_spd, 85.0, 340.0)
        } else {
            0.0
        };

        self.brake_dip = Ease::mix(
            self.brake_dip,
            want_brake,
            Ease::follow(
                if want_brake > self.brake_dip {
                    14.0
                } else {
                    6.5
                },
                dt,
            ),
        );
        let recoil: V = self.drag - self.lag;

        let lean: f64 =
            Ease::bound(recoil.dot(Pursuit::forward(self.yaw)) * 0.02, -6.0, 6.0) * influence;

        let bank: f64 =
            Ease::bound(recoil.dot(Pursuit::right(self.yaw)) * 0.016, -4.0, 4.0) * influence;

        // Wave-turn propagation: head leads into the turn, chest follows, hips trail, tail counterbalances.
        let heading_gap: f64 = Ease::delta(self.target - self.yaw);

        let turn_lead: f64 = Ease::bound(heading_gap * 0.48 + self.turn_rate * 0.040, -0.58, 0.58)
            * influence
            * Ease::ramp(
                f64::abs(self.turn_rate) + f64::abs(heading_gap) * 2.0,
                0.25,
                1.8,
            );

        pose.hips += V::new(
            0.3 * bank - 1.2 * turn_lead,
            -1.8 * self.brake_dip * influence,
            0.4 * lean,
        );
        pose.chest += V::new(
            0.6 * bank + 1.8 * turn_lead,
            -0.15 * f64::abs(lean) - 3.8 * self.brake_dip * influence,
            0.8 * lean,
        );
        pose.head += V::new(
            1.1 * bank + 3.6 * turn_lead,
            -0.3 * f64::abs(lean) - 1.5 * self.brake_dip * influence,
            1.35 * lean + 2.0 * self.brake_dip * influence,
        );
        pose.hip_tilt += 0.09 * turn_lead;
        pose.chest_tilt -= 0.13 * turn_lead;
        pose.look += V::new(
            turn_lead,
            0.022 * lean + 0.06 * self.brake_dip * influence,
            -0.02 * bank - 0.14 * turn_lead,
        );
        pose.ear_l += 0.02 * f64::max(0.0, -lean) + 0.22 * self.brake_dip * influence;
        pose.ear_r += 0.02 * f64::max(0.0, -lean) + 0.22 * self.brake_dip * influence;
        if self.brake_dip > 0.02 && influence > 0.5 {
            let brace: f64 = 4.2 * self.brake_dip * influence;

            pose.fl.z += brace;
            pose.fr.z += brace;
        }
        let w: f64 = Ease::bound(self.spring, -0.75, 0.75) * influence;

        pose.tail_side -= 0.95 * w;
        pose.hook -= 1.75 * w;
        pose.bend += Ease::bound(0.05 * lean, -0.3, 0.3);
    }
}
