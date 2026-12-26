use super::*;
impl Cat {
    pub const TRUNK: i32 = 1;
    pub const SKULL: i32 = 2;
    pub const EAR: i32 = 3;
    pub const LEG: i32 = 4;
    pub const TIP: i32 = 8;
    pub const YARN: i32 = 14;
    pub const TAIL: i32 = 16;
    pub const SEGMENTS: i32 = 26;
    pub fn place(&mut self, q: V) -> V {
        self.center
            + self.body.project(
                q.x * self.wide,
                (q.y - self.p.pivot) * self.squish,
                q.z * self.wide,
            )
    }
    pub fn solve(&mut self) {
        self.squish = Ease::bound(self.p.scale, 0.68, 1.32);
        self.wide = 1.0 / f64::sqrt(self.squish);
        self.body = Axes::CAMERA.turn(self.p.yaw, self.p.pitch, self.p.roll);
        self.center = Axes::CAMERA.transform(self.p.offset + V::Y * self.p.pivot);
        self.hips = self.place(self.p.hips);
        self.chest = self.place(self.p.chest);
        let rolled: f64 = Ease::ramp(f64::abs(self.p.roll), 0.45, 1.45);

        let floor_min: f64 = 8.0 + 5.4 * rolled;

        let lift: f64 = f64::max(
            0.0,
            floor_min + self.p.offset.y
                - f64::min(
                    self.hips.dot(Axes::CAMERA.up),
                    self.chest.dot(Axes::CAMERA.up),
                ),
        );

        self.center += Axes::CAMERA.up * lift;
        self.hips += Axes::CAMERA.up * lift;
        self.chest += Axes::CAMERA.up * lift;
        let d: V = self.p.chest - self.p.hips;

        self.length = f64::max(1.0, d.length());
        self.forward = d.unit(V::Z);
        self.stand = Ease::ramp(self.forward.y, 0.08, 0.84);
        let flat: V = V::new(d.x, 0.0, f64::max(d.z, 10.0 + 5.0 * self.stand)).unit(V::Z);

        self.across = V::Y.cross(flat);
        self.back = self.forward.cross(self.across).unit(V::Y);
        // Keep the upturned belly softly rounded instead of curving downward into a dent.
        let arch: f64 = Ease::mix(
            Ease::bound(1.2 + 0.13 * (29.0 - self.length), -0.8, 3.2),
            -2.6,
            rolled,
        );

        self.spine = V::mix(self.p.hips, self.p.chest, 0.5) + self.back * arch;
        self.face = self.body.turn(self.p.look.x, self.p.look.y, self.p.look.z);
        self.head_size = 1.045 + 0.013 * self.p.spark;
        self.head = self.place(V::mix(self.p.chest, self.p.head, 0.85));
        // The chin can brush the floor, but should never fold through it.
        let y: f64 = self.head.dot(Axes::CAMERA.up) - self.p.offset.y;

        let right: f64 = self.face.side.dot(Axes::CAMERA.up) * 20.8;
        let nose: f64 = self.face.nose.dot(Axes::CAMERA.up) * 17.2;

        let brow: f64 = self.face.up.dot(Axes::CAMERA.up) * 16.0;

        let bottom: f64 = f64::sqrt(right * right + nose * nose + brow * brow) * self.head_size;

        if y < bottom {
            self.head += Axes::CAMERA.up * (bottom - y);
        }
        for i in 0..4 {
            self.solve_leg(i, flat);
        }
        self.solve_tail(flat);
    }
    pub fn solve_leg(&mut self, i: i32, flat: V) {
        let front: bool = i < 2;

        let sign: f64 = (if i % 2 == 0 { 1 } else { -1 }) as f64;
        let twist: f64 = if front {
            self.p.chest_tilt
        } else {
            self.p.hip_tilt
        };

        let width: f64 = sign * (if front { 8.6 } else { 9.2 + 2.0 * self.stand });

        let drop: f64 = if front {
            5.0 + self.stand
        } else {
            5.0 - 4.0 * self.stand
        };

        let joint: V = (if front { self.p.chest } else { self.p.hips })
            + flat
                * (if front {
                    1.0 + 9.5 * self.stand
                } else {
                    2.5 * self.stand
                })
            + self.across * (width * f64::cos(twist) + drop * f64::sin(twist))
            + V::Y * (width * f64::sin(twist) - drop * f64::cos(twist));

        let target: V = self.p.foot(i) + V::Y * 4.6;

        let ray: V = target - joint;

        let axis: V = ray.unit(V::Y * -1.0_f64);

        let reach: f64 = ray.length();

        let bone: f64 = if front { 10.5 } else { 11.5 };

        // Keep the elbow on its anatomical side as the wrist changes direction.
        let horizontal: f64 = axis.dot(self.across);

        let bend: V = (flat * ((if front { -1 } else { 1 }) as f64)
            + self.across * (sign * 0.29)
            + V::Y * (((if front { -1 } else { 1 }) as f64) * 0.75 * horizontal * horizontal))
            .reject(axis)
            .unit(self.across * sign);

        let extension: f64 = Ease::bound(reach / (bone * 1.97), 1.0, 1.8);

        let radius: f64 = bone * extension;

        let flex: f64 = f64::sqrt(f64::max(0.01, radius * radius - 0.25 * reach * reach));

        self.mounts[i as usize] = self.place(joint);
        self.knees[i as usize] = self.place((joint + target) * 0.5 + bend * flex);
        self.paws[i as usize] = self.place(target);
    }
    pub fn solve_tail(&mut self, flat: V) {
        // Parallel-transport a small local frame along the tail. This lets the
        // tip curl independently while the root is carried along by the hips.
        let heading: f64 = self.p.tail_side;
        let rise: f64 = self.p.tail_rise;

        let course: V = self.across * f64::sin(heading) - flat * f64::cos(heading);

        let mut right: V = self.across * f64::cos(heading) + flat * f64::sin(heading);

        let mut aim: V = course * f64::cos(rise) + V::Y * f64::sin(rise);

        let mut up: V = V::Y * f64::cos(rise) - course * f64::sin(rise);

        let root: V =
            self.p.hips - flat * (3.0 + 7.0 * self.stand) - self.forward * (9.0 + self.stand)
                + self.back * (3.0 * (1.0 - self.stand));

        let mut point: V = self.place(root);

        let floor: f64 = 4.55 + self.p.offset.y;

        let altitude: f64 = point.dot(Axes::CAMERA.up);

        point += Axes::CAMERA.up * (self.p.ground * f64::max(0.0, floor - altitude));
        self.tail[0_usize] = point;
        let step: f64 = 52.0 / ((Cat::SEGMENTS) as f64);

        let mut flat_motion: V = self
            .body
            .transform(aim)
            .reject(Axes::CAMERA.up)
            .unit(self.body.nose * -1.0_f64);

        for j in 1..=Cat::SEGMENTS {
            let u: f64 = ((j as f64) - 0.5) / ((Cat::SEGMENTS) as f64);

            let up_rate: f64 = self.p.bend / ((Cat::SEGMENTS) as f64);

            let turn: f64 = (self.p.hook
                + 3.5 * self.p.ripple * f64::cos(self.p.wave - u * 3.6)
                + self.p.tilt_tip * u * u * 3.0)
                / ((Cat::SEGMENTS) as f64);

            let mut next: V = aim + up * up_rate + right * turn;

            next = next.unit(aim);
            let mut r#move: V = self.body.transform(V::mix(aim, next, 1.55).unit(aim));

            let v: f64 = r#move.dot(Axes::CAMERA.up);

            let height: f64 = point.dot(Axes::CAMERA.up);

            let min_y: f64 = self.p.offset.y + 4.55 - 2.75 * f64::powf(u, 0.9);

            if self.p.ground > 0.0 && height + v * step < min_y {
                // Glide along the floor without shortening or kinking the tail.
                let dy: f64 = Ease::bound((min_y - height) / step, -1.0, 1.0);

                let mut plane: V = r#move.reject(Axes::CAMERA.up).unit(flat_motion);

                if plane.dot(flat_motion) < 0.0 {
                    plane = flat_motion;
                }
                r#move = V::mix(
                    r#move,
                    plane * f64::sqrt(f64::max(0.0, 1.0 - dy * dy)) + Axes::CAMERA.up * dy,
                    self.p.ground,
                );
                next = self.body.inverse(r#move).unit(aim);
            }
            flat_motion = r#move.reject(Axes::CAMERA.up).unit(flat_motion);
            point += r#move * step;
            self.tail[j as usize] = point;
            right = right.reject(next).unit(right);
            up = right.cross(next).unit(up);
            aim = next;
        }
    }
    pub fn spine(&mut self) {
        let width: f64 = Ease::bound(f64::powf(29.0 / self.length, 0.25), 0.93, 1.13);

        let rolled: f64 = Ease::ramp(f64::abs(self.p.roll), 0.45, 1.45);

        let ha: f64 = (14.75 + 4.2 * self.stand) * width;
        let waist: f64 = (14.55 + 4.55 * self.stand + 2.0 * rolled) * width;
        let shoulder: f64 = (14.65 + 1.75 * self.stand) * width;

        let ctrl: V = self.place(self.spine * 2.0 - (self.p.hips + self.p.chest) * 0.5);

        for i in 0..=14 {
            let t: f64 = (i as f64) / 14.0;

            let r: f64 = Ease::mix(Ease::mix(ha, waist, t), Ease::mix(waist, shoulder, t), t);

            self.round(V::quad(self.hips, ctrl, self.chest, t), r, Cat::TRUNK);
        }
        let neck: V = V::mix(self.chest, self.head, 0.42) + self.body.transform(self.forward) * 3.0;

        for i in 1..9 {
            let t: f64 = (i as f64) / 9.0;

            self.round(
                V::quad(self.chest, neck, self.head, t),
                Ease::mix(shoulder, 11.0 + 1.6 * self.stand, f64::sqrt(t)),
                Cat::TRUNK,
            );
        }
    }
    pub fn draw_leg(&mut self, i: i32) {
        let front: bool = i < 2;

        let anchor: V = if front { self.chest } else { self.hips };

        let a: V = V::mix(self.mounts[i as usize], anchor, 0.28);
        let b: V = self.paws[i as usize];

        let hinge: V = V::mix(a, b, 0.5) + (self.knees[i as usize] - V::mix(a, b, 0.5)) * 1.62;

        let thigh: f64 = if front {
            11.5 + 0.7 * self.stand
        } else {
            12.8 + 1.5 * self.stand
        };

        let elbow: f64 = if front { 7.55 } else { 8.55 + 1.0 * self.stand };

        let steps: i32 = i32::max(10, ((b - a).length() * 0.55) as i32);

        for j in 0..=steps {
            let t: f64 = (j as f64) / (steps as f64);

            let r: f64 = Ease::mix(Ease::mix(thigh, elbow, t), Ease::mix(elbow, 5.1, t), t);

            // Fuse the shoulder/hip root socket directly into Trunk for organic plush continuity
            self.round(
                V::quad(a, hinge, b, t),
                r,
                if t <= 0.16 { Cat::TRUNK } else { Cat::LEG + i },
            );
        }
        let path: V = (b - self.knees[i as usize]).unit(self.body.nose);

        let ahead: V = self.body.transform(self.across.cross(V::Y));

        let mut dir: V = V::mix(
            ahead,
            (path + ahead * (if front { 0.92 } else { 0.0 })).unit(ahead),
            Ease::ramp(self.p.foot(i).y, 4.0, 16.0) * 0.85,
        );

        dir = V::mix(
            dir,
            self.body.up * -1.0_f64 - self.body.nose * 0.25,
            self.p.curl(i) * 0.82,
        )
        .unit(ahead);
        let x: V = self.body.up.cross(dir).unit(self.body.side);

        let y: V = dir.cross(x).unit(self.body.up);

        let radius: f64 = 1.055;

        let paw_center: V = b + dir * 1.8 - self.body.up * 0.2;

        let paw_frame: Axes = Axes::new(x, y, dir);

        self.paw_centers[i as usize] = paw_center;
        self.paw_axes[i as usize] = paw_frame;
        self.oval(
            paw_center,
            paw_frame,
            5.2 * radius,
            4.5 * radius,
            7.0 * radius,
            Cat::TIP + i,
        );
    }
    pub fn ears(&mut self, sign: i32) {
        let fold: f64 = if sign == 1 {
            self.p.ear_l
        } else {
            self.p.ear_r
        };

        let outwards: f64 = if sign == 1 {
            self.p.spread_l
        } else {
            self.p.spread_r
        };

        let size: f64 = self.head_size * 0.965;

        for n in 0..=20 {
            let u: f64 = (n as f64) / 20.0;

            let height: f64 = 19.65 - 27.8 * u;
            let hinge: f64 = f64::max(height, 0.0);

            let fan: f64 = 1.0 - f64::powf(1.0 - u, 1.72);

            let radius: f64 = size * (1.16 + 8.6 * f64::powf(fan, 0.86));

            let x: f64 = 12.25 - fan * 1.1 + hinge * f64::sin(outwards);

            let y: f64 = 12.8 + height + hinge * (f64::cos(outwards) * f64::cos(fold) - 1.0);

            let z: f64 = -1.5 - hinge * f64::sin(fold);

            let origin: V = self.head + self.face.project(x * (sign as f64), y, z) * size;

            self.oval(
                origin,
                self.face.turn(0.0, -fold, -outwards * (sign as f64)),
                radius,
                1.4 + fan * 2.2,
                1.45 + 8.55 * fan,
                Cat::EAR,
            );
        }
    }
    pub fn build(&mut self) {
        for i in 0..=Cat::SEGMENTS {
            self.round(
                self.tail[i as usize],
                4.55 - 2.72 * f64::powf((i as f64) / ((Cat::SEGMENTS) as f64), 0.9),
                Cat::TAIL + i,
            );
        }
        self.spine();
        for leg in 0..4 {
            self.draw_leg(leg);
        }
        let sit: f64 =
            Ease::ramp(self.p.hips.y, 18.0, 14.0) * Ease::ramp(f64::abs(self.p.roll), 0.6, 0.15);

        if sit > 0.0 {
            // The haunches spread under the cat's weight. Join the planted
            // paws with a low belly, keeping each leg free as soon as it lifts.
            for i in 0..4 {
                let press: f64 = sit * Ease::ramp(self.p.foot(i).y, 14.0, 1.0);

                if press < 0.04 {
                    continue;
                }
                for j in i + 1..4 {
                    if self.p.foot(j).y > 4.0 {
                        continue;
                    }
                    for k in 1..=5 {
                        self.round(
                            V::mix(
                                self.paws[i as usize],
                                self.paws[j as usize],
                                (k as f64) / 6.0,
                            ) - V::Z * 9.0,
                            6.9 * press,
                            Cat::TRUNK,
                        );
                    }
                }
                if i < 2 && self.stand > 0.05 {
                    for k in 1..=6 {
                        self.round(
                            V::mix(self.paws[i as usize], self.chest, (k as f64) / 7.0)
                                - V::Z * 8.0,
                            press * self.stand * (7.0 + 0.79 * (k as f64)),
                            Cat::TRUNK,
                        );
                    }
                }
            }
        }
        self.oval(
            self.head,
            self.face,
            20.8 * self.head_size,
            16.0 * self.head_size,
            17.2 * self.head_size,
            Cat::SKULL,
        );
        self.ears(-1);
        self.ears(1);
        self.yarn_radius = 0.0;
        if self.p.stretch > 0.06 {
            self.yarn_radius = 10.2 * Ease::ramp(self.p.stretch, 0.06, 0.42);
            self.yarn_pos = self.place(V::new(0.0, self.yarn_radius + 0.2, 43.2));
            let floor_lift: f64 =
                self.yarn_radius - self.yarn_pos.dot(Axes::CAMERA.up) + self.p.offset.y;

            if floor_lift > 0.0 {
                self.yarn_pos += Axes::CAMERA.up * floor_lift;
            }
            self.ball(self.yarn_pos, self.yarn_radius as f32, Cat::YARN);
        }
    }
}
