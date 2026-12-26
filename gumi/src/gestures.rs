use super::*;
impl Moves {
    pub fn counter_step(foot: V, angle: f64) -> V {
        V::new(
            foot.x * f64::cos(angle) - foot.z * f64::sin(angle),
            foot.y,
            foot.z * f64::cos(angle) + foot.x * f64::sin(angle),
        )
    }
    // The strike is an overlay. A walking kitten can swat without resetting
    // its stride; the other three paws counter-rotate to support the wind-up.
    pub fn swat(p: &mut Posture, paw: i32, t: f64, facing: f64, moving: f64) {
        let pair: bool = paw == 3;

        let sign: i32 = if paw == 2 { -1 } else { 1 };

        let hand: i32 = if sign == 1 { 0 } else { 1 };

        let turn: f64 = (sign as f64) * facing;

        let rear: f64 = 1.0 - Moves::fade(turn, -0.68, 0.68) * Moves::fade(turn, 2.22, 1.53);

        let coil: f64 = if pair {
            Moves::hold(t, 0.0, 0.084, 0.086, 0.27)
        } else {
            0.0
        };

        let up: f64 = if pair {
            Moves::fade(t, 0.075, 0.265)
        } else {
            Moves::fade(t, 0.0, 0.24)
        };

        let mut down: f64 =
            Ease::limit((t - (if pair { 0.27 } else { 0.24 })) / (if pair { 0.13 } else { 0.16 }));

        down *= down;
        let high: f64 = up * (1.0 - down);
        let press: f64 = down * (1.0 - Moves::fade(t, if pair { 0.58 } else { 0.565 }, 0.765));

        let wind: f64 = if pair {
            -0.663 * f64::sin(facing) * Moves::hold(t, 0.04, 0.25, 0.276, 0.4)
        } else {
            (sign as f64) * 0.419 * rear * high
        };

        let mass: f64 = 1.0 - 0.55 * moving;

        let push: f64 = Moves::hold(t, 0.4, 0.536, 0.54, 0.619);

        let shift: f64 = if pair {
            0.0
        } else {
            (sign as f64) * (-4.0 * high + 2.0 * press)
        };

        let arch: f64 =
            high * (if pair { 13.5 } else { 6.5 }) - (if pair { 4.5 * coil } else { 0.0 });

        p.yaw += wind * (1.0 - 0.6 * moving);
        p.hips += V::new(
            0.0,
            if pair {
                -7.0 * Ease::limit(coil + high)
            } else {
                -7.0 * high - 1.5 * press
            },
            (if pair { 3.1 } else { Moves::l(1.5, 3.5, rear) }) * high
                + (if pair { 5.5 } else { 4.5 }) * press,
        ) * mass;
        p.chest += V::new(
            shift,
            arch - press * ((if pair { 10 } else { 9 }) as f64)
                - push * (if pair { 0.86 } else { 0.7 }),
            high * (if pair { -14.0 } else { -12.0 + 5.0 * rear })
                + (if pair { -0.5 * coil } else { 0.0 })
                + 4.0 * press,
        ) * (1.0 - 0.3 * moving);
        let head_up: f64 = ((if pair { 12 } else { 4 }) as f64) * high - 7.0 * coil;

        let load: f64 = down * (1.0 - Moves::fade(t, if pair { 0.56 } else { 0.54 }, 0.87));

        p.head += V::new(
            if pair {
                0.0
            } else {
                ((-9 * sign) as f64) * high
            },
            head_up
                - load * ((if pair { 16 } else { 14 }) as f64)
                - push * (if pair { 1.45 } else { 1.0 }),
            (if pair { -14.0 } else { -11.0 + 2.5 * rear }) * high
                + ((if pair { 3 } else { 2 }) as f64) * load,
        ) * (1.0 - 0.15 * moving);
        p.look += V::new(
            if pair {
                0.0
            } else {
                (sign as f64) * ((0.07 - 0.04 * rear) * high + 0.105 * press)
            },
            if pair {
                0.107 * coil - 0.07 * high + 0.28 * load
            } else {
                0.033 * high + 0.245 * load
            },
            if pair {
                0.0
            } else {
                (sign as f64) * (-(0.24 + 0.04 * rear) * high + 0.09 * press)
            },
        );
        if !pair {
            p.chest_tilt += (sign as f64) * 0.174 * (high + 0.67 * press);
        }
        let ear: f64 = if pair {
            0.18 * high + 0.14 * coil + 0.54 * load - 0.09 * Moves::bump(t, 0.66, 0.08)
        } else {
            0.16 * high + 0.46 * load - 0.08 * Moves::bump(t, 0.64, 0.08)
        };

        p.ear_l += ear;
        p.ear_r += ear;
        p.spread_l += 0.17 * load;
        p.spread_r += 0.17 * load;
        // Elastic squash-and-stretch: lengthen at peak windup, compress on impact, rebound softly.
        let squash: f64 = Moves::bump(t, 0.44, 0.075) * (if pair { 0.09 } else { 0.06 });

        let rebound: f64 = Moves::bump(t, 0.60, 0.085) * (if pair { 0.035 } else { 0.022 });

        p.scale *= 1.0 + (if pair { 0.062 } else { 0.035 }) * high - squash + rebound;
        p.spark = f64::max(p.spark, Ease::limit((high + press) * 0.95));
        p.blush = f64::max(p.blush, 0.48 * Ease::limit(high + press));
        let tail_action: f64 = Moves::hold(t, 0.29, 0.46, 0.59, 0.83);

        p.tail_rise += if pair {
            -0.42 * Moves::hold(t, 0.13, 0.31, 0.34, 0.45) + 0.44 * tail_action
        } else {
            0.22 * tail_action
        };
        p.tail_side += if pair {
            0.0
        } else {
            (sign as f64) * (-0.19 * high + 0.10 * press)
        };
        p.hook += if pair {
            0.42 * high
        } else {
            (sign as f64) * (-0.18 * high + 0.28 * press)
        };
        let pull: f64 =
            Ease::limit((t - (if pair { 0.57 } else { 0.55 })) / (if pair { 0.43 } else { 0.45 }));

        let recoil: f64 = 7.4 * f64::powf(Moves::lift(pull), 1.45);

        let recovery: f64 = 1.0 - f64::powf(1.0 - pull, 2.3);

        let flare: f64 = if t < 0.4 {
            0.0
        } else {
            f64::powf(Ease::limit(1.0 - (t - 0.4) / 0.34), 1.25)
        };

        for i in 0..4 {
            let side: f64 = (if i % 2 == 0 { 1 } else { -1 }) as f64;

            if i < 2 && (i == hand || pair) {
                let start: V = p.foot(i);

                let raise: V = if pair {
                    V::new(39.0 * side, 58.0, 9.0)
                } else {
                    V::new(
                        (27.0 + 11.0 * rear) * side,
                        47.0 + 8.0 * rear,
                        25.6 - 15.6 * rear,
                    )
                };

                let contact: V = V::new(
                    side * (if pair { 7.5 } else { 5.0 }),
                    0.0,
                    40.0 + (if pair { 0.0 } else { 0.6 * push }),
                );

                let takeoff: V = V::mix(start, raise, high) + V::new(side * 1.4, 5.2, 2.0) * coil;

                let goal: V = V::mix(contact, start, recovery) + V::Y * recoil;

                p.put(i, V::mix(takeoff, goal, down));
                let curl: f64 = 0.52 * coil
                    + (if pair { 0.26 } else { 0.24 - 0.06 * rear }) * high
                    + 0.08 * recoil;

                if i == 0 {
                    p.curl_fl = curl;
                    p.slap_l = flare;
                } else {
                    p.curl_fr = curl;
                    p.slap_r = flare;
                }
            } else {
                let foot: V = p.foot(i);

                let mut planted: V = Moves::counter_step(foot, wind);

                if i < 2 {
                    planted.z -= press;
                }
                p.put(i, V::mix(planted, foot, moving));
            }
        }
    }
    pub fn roll(phase: f64) -> Posture {
        let mut p: Posture = Posture::stand();

        p.pitch = Ease::TAU * phase;
        p.pivot = 22.0;
        p.offset.y = 2.0 * Ease::smooth(0.5 + 0.5 * Moves::c(phase - 0.36));
        p.hips = V::new(0.0, 18.0, -10.0);
        p.chest = V::new(0.0, 26.0, 0.0);
        p.head = V::new(0.0, 21.0, 14.0);
        p.look.y = 0.56;
        p.fl = V::new(7.0, 3.0, 6.0);
        p.fr = V::new(-7.0, 3.0, 6.0);
        p.bl = V::new(9.0, 2.0, -2.0);
        p.br = V::new(-9.0, 2.0, -2.0);
        p.curl_br = 1.0;
        p.curl_bl = p.curl_br;
        p.curl_fr = p.curl_bl;
        p.curl_fl = p.curl_fr;
        p.tail(-2.01, 0.0, -2.09, 0.0);
        p.ground = 0.0;
        p.ears(1.17, 0.0);
        p
    }
    pub fn call(p: &mut Posture, age: f64, volume: f64) {
        let t: f64 = Ease::limit(age / 1.1);

        let voice: f64 = Moves::hold(t, 0.018, 0.178, 0.71, 0.98);

        let lift: f64 = voice * (0.78 + 0.22 * volume) - 0.12 * Moves::bump(t, 0.035, 0.051);

        p.hips.y -= 1.5 * lift;
        p.chest += V::new(0.0, 3.0, 1.5) * lift;
        p.head += V::new(0.0, 6.0, 3.0) * lift;
        p.look.y -= 0.335 * lift;
        p.look.z += 0.033 * Moves::s(t * 2.7 - 0.34) * voice;
        p.ear_l += 0.35 * voice;
        p.ear_r += 0.35 * voice;
        p.spread_l += 0.28 * voice;
        p.spread_r += 0.28 * voice;
        p.tail_rise = Moves::l(p.tail_rise, 1.15, voice);
        p.bend = Moves::l(p.bend, 0.44, voice);
        p.happy = Moves::hold(t, 0.048, 0.144, 0.79, 0.96);
        p.mouth = Moves::hold(t, 0.065, 0.165, 0.79, 0.94) * (0.97 + 0.06 * Moves::s(t * 7.0));
        p.call = Moves::hold(t, 0.09, 0.174, 0.79, 0.94);
        p.phase = t;
    }
    pub fn carry(p: &mut Posture, time: f64, weight: f64) {
        let mut q: Posture = *p;

        // Playful kitten pounce-crouch: alternating gentle paw batting on the
        // yarn ball, eager rump wiggle, perked ears and excited tail swish.
        let t: f64 = time / 2.2;
        let sway: f64 = Moves::s(t);
        let bob: f64 = sway * sway;

        let bat: f64 = Moves::s(time * 2.6);
        let bat_l: f64 = f64::max(0.0, bat);
        let bat_r: f64 = f64::max(0.0, -bat);

        q.hips = V::new(2.1 * sway, 32.5 + 0.8 * bob, -20.75 + 0.9 * Moves::c(t));
        q.chest = V::new(-0.8 * bat, 18.0 + 1.1 * bob, 11.6 - 0.75 * bob);
        q.head = V::new(-0.9 * bat, 40.8 + 1.3 * bob, 19.8 - 0.75 * bob);
        q.hip_tilt = 0.12 * sway;
        q.chest_tilt = 0.11 * bat;
        q.look = V::new(0.07 * sway, 0.085 + 0.04 * bob, 0.09 * sway);
        q.fl = V::new(6.6, 12.5 + 3.6 * bat_l, 40.0 + 2.2 * bat_l);
        q.fr = V::new(-6.6, 12.5 + 3.6 * bat_r, 40.0 + 2.2 * bat_r);
        q.bl.z -= 5.0;
        q.br.z -= 5.0;
        q.tail(
            1.32 + 0.08 * bob,
            0.28 * sway,
            0.62,
            -0.14 + 0.28 * Moves::c(t),
        );
        q.ripple = 0.22;
        q.wave = Ease::TAU * t * 1.5;
        q.tilt_tip = 0.45 * Moves::s(t * 1.5 - 0.2);
        q.ears(0.20 + 0.06 * bob, 0.16);
        q.open = 1.0 - Moves::bump(Ease::fraction(t), 0.5, 0.04);
        q.curl_fl = 0.42 + 0.28 * bat_l;
        q.curl_fr = 0.42 + 0.28 * bat_r;
        q.spark = 0.88;
        q.blush = 0.56;
        q.smile = 0.75;
        q.stretch = 1.0;
        (*p) = Posture::mix(*p, q, 0.9 * weight, -1.0);
        p.fl = V::mix(p.fl, q.fl, weight);
        p.fr = V::mix(p.fr, q.fr, weight);
    }
    pub fn wake(t: f64) -> Posture {
        let mut p: Posture = Moves::sleep(0.0);

        let peek: f64 = Moves::fade(t, 0.01, 0.128);
        let rise: f64 = Moves::fade(t, 0.18, 0.338);
        let bow: f64 = Moves::fade(t, 0.34, 0.5);
        let up: f64 = Moves::fade(t, 0.604, 0.752);

        let yawn: f64 = Moves::hold(t, 0.37, 0.44, 0.51, 0.59);

        p.snooze = 1.0 - Moves::fade(t, 0.0, 0.05);
        p.head.y += 10.0 * peek;
        p.look = V::mix(p.look, V::new(0.45, 0.0, 0.07), peek);
        p = Posture::mix(p, Posture::stand(), rise, -1.0);
        p.open = Ease::limit(
            0.52 * peek - 0.45 * Moves::bump(t, 0.175, 0.042) + 0.14 * rise - 0.66 * bow
                + 0.46 * up
                + 0.54 * Moves::fade(t, 0.865, 0.935)
                - 0.43 * Moves::bump(t, 0.85, 0.057),
        );
        p.hips.y = Moves::l(12.0, 22.0, Moves::fade(t, 0.209, 0.367)) + 11.5 * bow - 4.8 * up;
        p.hips.z = Moves::l(-15.0, -14.0, rise) - 5.0 * bow + 2.2 * up;
        p.chest = V::mix(V::new(-2.0, 12.0, 5.0), V::new(0.0, 19.0, 7.0), rise)
            + V::new(0.0, -7.2, 0.0) * bow;
        p.head = V::mix(V::new(4.0, p.head.y, 22.0), V::new(0.0, 39.5, 18.0), rise)
            + V::new(0.0, -14.0, 3.2) * bow;
        p.look.y += 0.06 * rise - 0.31 * bow;
        p.scale = 1.0 + 0.04 * bow * (1.0 - up);
        p.mouth = 0.62 * yawn;
        p.happy = 0.55 * yawn;
        p.blush = 0.48 * yawn;
        p.tail_rise = -0.17 + 1.90 * Moves::fade(t, 0.237, 0.524);
        p.tail_side = 1.47 * (1.0 - Moves::fade(t, 0.218, 0.449));
        p.bend = 0.98 * Moves::fade(t, 0.21, 0.419) - 0.25 * Moves::fade(t, 0.5, 0.65);
        p.hook = 2.44 - 2.88 * Moves::fade(t, 0.225, 0.421);
        p.tilt_tip = 0.42 * yawn * Moves::s(t * 14.0);
        p.fr.z = 9.0 + 9.0 * rise + 22.0 * Moves::fade(t, 0.32, 0.502);
        p.fl.z = p.fr.z;
        p.fl.y = 4.0 * Moves::bump(t, 0.30, 0.07) + 5.0 * Moves::bump(t, 0.669, 0.067);
        p.fr.y = 3.0 * Moves::bump(t, 0.325, 0.07) + 4.0 * Moves::bump(t, 0.695, 0.063);
        p.br.z = Moves::l(p.bl.z, -18.0, rise);
        p.bl.z = p.br.z;
        let open: f64 = p.open;
        let mouth: f64 = p.mouth;
        let happy: f64 = p.happy;
        let blush: f64 = p.blush;

        p = Posture::mix(p, Moves::idle(0.0), up, -1.0);
        p.open = open;
        p.mouth = mouth;
        p.happy = happy;
        p.blush = blush;
        let shake: f64 = Moves::hold(t, 0.747, 0.785, 0.875, 0.923) * Moves::s(t * 16.5 + 0.24);

        p.look.x += shake * 0.21;
        p.look.z += shake * 0.25;
        p.ear_l += shake * 0.32;
        p.ear_r -= shake * 0.32;
        p.spread_l += f64::abs(shake) * 0.22;
        p.spread_r += f64::abs(shake) * 0.22;
        p.head.y += Moves::bump(t, 0.766, 0.132) * 2.2;
        p
    }
    pub fn rounded_turn(time: f64, start: f64, end: f64, ease: f64) -> f64 {
        // Constant speed through the middle; finite acceleration on both ends.
        let t: f64 = Ease::bound(time - start, 0.0, end - start);
        let d: f64 = end - start;

        let w: f64 = if t < ease {
            t * t / (2.0 * ease)
        } else {
            if t > d - ease {
                d - ease - (d - t) * (d - t) / (2.0 * ease)
            } else {
                t - 0.5 * ease
            }
        };

        w / (d - ease)
    }
    pub fn prance(p: &mut Posture, step: f64, weight: f64) {
        for i in 0..4 {
            let side: f64 = (if i == 0 || i == 3 { 1 } else { -1 }) as f64;

            let phase: f64 = step - 0.017 * (i as f64);

            let angle: f64 = weight * 0.27 * Moves::s(phase * 2.0);

            let mut paw: V = Moves::counter_step(p.foot(i), angle * side);

            paw.y = weight * 12.0 * f64::max(0.0, -side * Moves::c(phase));
            p.put(i, paw);
        }
    }
    pub fn purr(t: f64) -> Posture {
        let mut p: Posture = Posture::stand();

        let wind: f64 = Moves::bump(t, 0.076, 0.081);
        let up: f64 = Moves::hold(t, 0.087, 0.179, 0.795, 0.948);

        let cycle: f64 = 3.9 * (t - 0.114);

        p.yaw = Ease::TAU * Moves::rounded_turn(t, 0.083, 0.897, 0.14);
        p.hips.y += up * (2.3 + 0.8 * Moves::s(cycle + 0.03)) - 2.5 * wind;
        p.chest.y += up * (3.5 + 0.9 * Moves::s(cycle - 0.063)) - 3.0 * wind;
        p.hips.x = -1.3 * up * Moves::c(cycle);
        p.chest.x = -p.hips.x;
        p.hip_tilt = 0.07 * up * Moves::c(cycle);
        p.chest_tilt = -p.hip_tilt;
        p.head += V::new(0.0, up * (5.0 + Moves::s(cycle + 0.06)) - 4.5 * wind, -up);
        p.look = V::new(
            0.244 * up,
            -0.12 * up + 0.12 * wind,
            0.12 * up * Moves::s(t - 0.052),
        );
        Moves::prance(&mut p, cycle, Moves::hold(t, 0.115, 0.164, 0.834, 0.917));
        p.tail(
            0.873 + 0.698 * Moves::hold(t, 0.055, 0.17, 0.85, 0.979),
            0.0,
            Moves::l(0.83, 0.1, up),
            -0.4 - 0.18 * up + 0.15 * up * Moves::c(cycle * 2.0),
        );
        p.happy = Moves::hold(t, 0.08, 0.16, 0.9, 0.98);
        p.hearts = Moves::hold(t, 0.17, 0.25, 0.88, 0.955);
        p.phase = t * 2.0;
        p
    }
    // The tumble has four independent rhythms: spin, wobble, flop and rise.
    // Model the rapid spin with a decelerating angular velocity, not a
    // shortest-path rotation, so a dropped frame cannot reverse it.
    pub fn spin_angle(t: f64) -> f64 {
        if t < 0.05 {
            return -0.45 * Moves::fade(t, 0.0, 0.05);
        }
        if t < 0.1 {
            return -0.45 + 2.83 * f64::powf((t - 0.05) * 20.0, 1.83);
        }
        if t < 0.40 {
            return 3.0 * Ease::TAU - (3.0 * Ease::TAU - 2.38) * f64::powf((0.40 - t) / 0.30, 1.76);
        }
        3.0 * Ease::TAU - 0.611 * Moves::hold(t, 0.4, 0.617, 0.82, 0.934)
    }
    pub fn stumble(t: f64) -> Posture {
        let mut p: Posture = Posture::stand();

        let crouch: f64 = Moves::fade(t, 0.0, 0.05);
        let rise: f64 = Moves::fade(t, 0.05, 0.13);
        let fade: f64 = Moves::fade(t, 0.345, 0.415);
        let spin: f64 = rise * (1.0 - fade);

        let angle: f64 = Moves::spin_angle(t);
        let step: f64 = angle / Ease::TAU;

        p.offset = V::new(f64::sin(angle), 0.0, f64::cos(angle)) * (spin * 3.5);
        p.yaw = angle;
        p.roll = -0.106 * spin * Moves::s(t * 9.5 - 0.068);
        p.hips.y -= 7.0 * crouch - 3.0 * rise + 2.0 * fade;
        p.chest.y -= 7.5 * crouch - 4.0 * rise + 2.0 * fade;
        p.head.y -= 11.0 * crouch - 6.0 * rise + 4.0 * fade;
        p.look = V::new(
            -0.24 * (crouch - rise),
            -0.03 * spin,
            0.12 * spin * Moves::c(t * 12.0),
        );
        p.tail(
            0.873 - 0.35 * spin,
            0.24 * (crouch - rise) - 0.44 * spin,
            0.83 - 0.66 * spin,
            -0.39 + 0.8 * (crouch - rise) - 1.27 * spin,
        );
        Moves::prance(&mut p, step * 2.25, spin);
        p.dizzy = Moves::fade(t, 0.135, 0.178);
        p.phase = t * 5.25;
        if t < 0.375 {
            return p;
        }
        let wobble: f64 = Moves::hold(t, 0.375, 0.414, 0.50, 0.57);

        p.roll += wobble * (-0.16 + 0.43 * Moves::fade(t, 0.431, 0.516));
        p.chest.x = wobble * (2.7 - 6.7 * Moves::fade(t, 0.433, 0.511));
        p.hips.x = p.chest.x;
        p.head.x = 1.32 * p.hips.x;
        p.head.y += wobble * Moves::fade(t, 0.439, 0.51);
        p.fl.y += wobble * 17.0 * Moves::fade(t, 0.43, 0.51);
        p.bl.y += wobble * 9.0 * Moves::fade(t, 0.43, 0.51);
        p.tail_side += 0.49 * wobble * Moves::c(t * 6.0 + 0.33);
        p.hook += 1.4 * wobble * Moves::c(t * 5.0 + 0.82);
        if t <= 0.51 {
            return p;
        }
        let mut side: Posture = Posture::stand();

        side.hips = V::new(0.0, 1.0, -10.5);
        side.chest = V::new(0.0, 1.0, 18.0);
        side.head = V::new(0.0, 14.0, 33.0);
        side.look = V::new(0.16, 0.44, 0.12);
        side.offset.y = 7.0;
        side.roll = std::f64::consts::PI / 2.0;
        side.fl = V::new(14.0, -16.0, 25.0);
        side.fr = V::new(-16.0, -10.0, 21.0);
        side.bl = V::new(17.0, -13.0, -16.0);
        side.br = V::new(-17.0, -13.0, -13.0);
        let fall: f64 = Ease::limit((t - 0.51) / 0.06);

        p = Posture::mix(p, side, fall * fall, -1.0);
        p.hips.x += 5.5 * Moves::bump(t, 0.555, 0.019);
        p.chest.x += 5.5 * Moves::bump(t, 0.555, 0.019);
        if t > 0.57 {
            let mut flop: Posture = Posture::stand();

            let toes: f64 = Moves::s(t * 15.0);
            let kick: f64 = Moves::c(t * 13.2);

            flop.offset.y = 9.0 + 4.0 * Moves::bump(t, 0.607, 0.037);
            flop.roll = 2.618 + 0.27 * Moves::bump(t, 0.61, 0.021);
            flop.hips = V::new(-10.39, 19.0, -7.5);
            flop.chest = V::new(-10.39, 19.0, 20.0);
            flop.head = V::new(-12.39, 28.0, 36.0);
            flop.look = V::new(-0.44, 1.08, 0.09);
            flop.fl = V::new(13.6, -19.0, 22.0 + 2.7 * toes);
            flop.fr = V::new(-34.4, -15.0, 22.0 - 3.0 * kick);
            flop.bl = V::new(15.6, -14.0, -13.0 - 3.0 * toes);
            flop.br = V::new(-28.4, -17.5 + kick, -13.0 + 2.0 * toes);
            flop.tail(0.44, 0.0, 0.35 * Moves::s(t * 10.0 - 0.16), -0.96);
            p = Posture::mix(side, flop, Moves::fade(t, 0.57, 0.61), -1.0);
            if t > 0.82 {
                let mut crouched: Posture = Posture::stand();

                crouched.hips = V::new(6.0, 11.0, -16.5);
                crouched.chest = V::new(6.0, 12.0, 14.0);
                crouched.head = V::new(7.0, 31.0, 21.0);
                crouched.offset.y = 3.45;
                crouched.roll = 0.71;
                crouched.look = V::new(0.05, 0.24, 0.12);
                crouched.fl = V::new(14.0, -10.0, 21.0);
                crouched.fr = V::new(-13.0, -8.0, 16.0);
                crouched.bl = V::new(15.0, -9.0, -17.0);
                crouched.br = V::new(-10.0, -10.0, -17.0);
                let knee: f64 = Moves::fade(t, 0.82, 0.88);

                p = Posture::mix(flop, crouched, knee, -1.0);
                p.hips.y -= 3.2 * Moves::bump(t, 0.86, 0.023);
                p.chest.y -= 3.2 * Moves::bump(t, 0.86, 0.023);
                p = Posture::mix(p, Moves::idle(0.0), Moves::fade(t, 0.88, 0.96), -1.0);
                p.roll = if t < 0.88 {
                    p.roll
                } else {
                    0.71 * (1.0 - Moves::fade(t, 0.875, 0.931))
                };
                p.look.z += 0.13 * Moves::bump(t, 0.92, 0.045);
            }
        }
        p.yaw = angle;
        p.dizzy = 1.0 - Moves::fade(t, 0.852, 0.887);
        p.stars = Moves::hold(t, 0.536, 0.58, 0.865, 0.896);
        p.phase = t * 5.25;
        p
    }
    pub fn wash(t: f64) -> Posture {
        let mut p: Posture = Moves::sit(t * 2.45, false);

        let active: f64 = Moves::hold(t, 0.05, 0.15, 0.85, 0.96);

        // Two authentic cat-grooming cycles: dip to lick paw, then sweep up
        // over cheek and fold the ear down before springing it back up.
        let cyc: f64 = Ease::fraction(Ease::limit((t - 0.12) / 0.76) * 2.0);

        let lick: f64 = Moves::hold(cyc, 0.0, 0.18, 0.30, 0.46);

        let sweep: f64 = Ease::limit((cyc - 0.38) / 0.56);

        let arc: f64 = Moves::lift(sweep);

        let ear_brush: f64 = Moves::bump(sweep, 0.48, 0.22);

        p.chest.y += 2.2 * active;
        p.head += V::new(
            2.8 * active - 1.8 * lick,
            -4.8 * active - 2.8 * lick + 3.0 * arc,
            3.5 * active + 2.0 * lick,
        );
        p.look = V::new(
            0.32 * active - 0.14 * lick,
            0.24 * active + 0.22 * lick - 0.12 * arc,
            -0.22 * active - 0.18 * arc,
        );
        let idle_paw: V = p.fl;

        let lick_pos: V = V::new(13.5, 35.5, 29.5);

        let wipe_pos: V = V::new(
            22.0 - 4.5 * sweep,
            46.0 + 13.0 * arc,
            20.5 + 4.5 * f64::cos(sweep * std::f64::consts::PI),
        );

        let paw_goal: V = V::mix(wipe_pos, lick_pos, lick);

        p.fl = V::mix(idle_paw, paw_goal, active);
        p.curl_fl = (0.35 + 0.48 * lick + 0.35 * arc) * active;
        // Fold the ear under the brushing paw, then pop back up!
        p.ear_l += (0.78 * ear_brush - 0.14 * Moves::bump(sweep, 0.78, 0.14)) * active;
        p.spread_l += 0.32 * ear_brush * active;
        p.mouth = 0.34 * lick * active;
        p.happy = (0.76 * arc + 0.38 * lick) * active;
        p.open = 1.0 - (0.85 * arc + 0.48 * lick) * active;
        p.blush = 0.62 * active;
        p.smile = 0.78 * active;
        p.tilt_tip = 0.48 * Moves::s(t * 2.0);
        p
    }
    pub fn knead(t: f64) -> Posture {
        let mut p: Posture = Posture::stand();

        let active: f64 = Moves::hold(t, 0.05, 0.16, 0.84, 0.96);

        let step: f64 = t * 4.0;

        let wave: f64 = Moves::s(step);

        let left: f64 = f64::max(0.0, wave);
        let right: f64 = f64::max(0.0, -wave);

        let press_l: f64 = f64::max(0.0, -wave);
        let press_r: f64 = f64::max(0.0, wave);

        p.hips = V::new(-1.8 * wave * active, 30.2 + 2.2 * active, -17.5);
        p.chest = V::new(
            2.2 * wave * active,
            20.5 - 2.6 * active + 1.8 * f64::abs(wave),
            13.8,
        );
        p.head = V::new(
            2.0 * wave * active,
            42.5 - 2.8 * active + 1.6 * f64::abs(wave),
            23.8,
        );
        p.scale = 1.0 - 0.028 * f64::abs(wave) * active;
        p.chest_tilt = 0.23 * wave * active;
        p.hip_tilt = -0.11 * wave * active;
        p.look = V::new(
            0.18 * active,
            0.22 * active + 0.06 * f64::abs(wave),
            0.18 * wave * active,
        );
        // Alternating soft lift-and-curl vs gentle cushion press.
        p.fl = V::new(
            8.8 + 1.2 * press_l * active,
            13.5 * left * active,
            21.5 + 6.2 * left * active - 1.2 * press_l * active,
        );
        p.fr = V::new(
            -8.8 - 1.2 * press_r * active,
            13.5 * right * active,
            21.5 + 6.2 * right * active - 1.2 * press_r * active,
        );
        p.curl_fl = (0.18 + 0.80 * left) * active;
        p.curl_fr = (0.18 + 0.80 * right) * active;
        p.bl = V::new(10.5, 0.0, -18.0);
        p.br = V::new(-10.5, 0.0, -18.0);
        p.tail(1.22, 0.28 * wave, 0.62, 0.46 * Moves::s(step * 0.5));
        p.ripple = 0.18;
        p.wave = Ease::TAU * t * 1.5;
        p.ears(0.20 * active, 0.18 * active);
        p.happy = 0.86 * active;
        p.open = 1.0 - 0.86 * active;
        p.blush = 0.76 * active;
        p.smile = 0.90 * active;
        p.tilt_tip = 0.56 * Moves::c(step * 0.5);
        p.hearts = 0.50 * Moves::hold(t, 0.18, 0.30, 0.75, 0.90);
        p.phase = t * 2.0;
        p
    }
    // Continuous 4-phase feline pounce without any branch discontinuity:
    // low predator crouch -> hind-leg push-off -> true parabolic airborne arc ->
    // front-paws-first cushioned touchdown & spring rebound.
    pub fn pounce(t: f64, height: f64) -> Posture {
        let mut p: Posture = Posture::stand();

        let coil: f64 = Moves::hold(t, 0.0, 0.13, 0.20, 0.30);

        let push: f64 = Moves::bump(t, 0.29, 0.085);

        let u: f64 = Ease::limit((t - 0.26) / 0.52);

        let air_arc: f64 = 4.0 * u * (1.0 - u);

        let loft: f64 = f64::powf(f64::max(0.0, air_arc), 0.92);

        let air: f64 = Moves::hold(t, 0.24, 0.34, 0.72, 0.82);

        let ascend: f64 = Ease::ramp(u, 0.62, 0.0) * air;

        let dive: f64 = Ease::ramp(u, 0.52, 1.0) * air;

        let front_touch: f64 = Moves::bump(t, 0.79, 0.075);

        let land: f64 = Moves::bump(t, 0.84, 0.085);

        let rebound: f64 = Moves::bump(t, 0.94, 0.055);

        let wiggle: f64 = coil * Moves::s(t * 13.0);

        // Smooth vertical lift and spine pitch across all phases
        p.offset.y = height * loft;
        p.pitch = -0.32 * push - 0.24 * ascend + 0.24 * dive + 0.10 * front_touch;
        p.pivot = 18.0;
        // Spine & head: crouch low -> lift chest on push-off -> stretch in air -> front-first absorb
        p.hips = V::new(
            1.6 * wiggle,
            28.0 + 4.6 * coil - 1.5 * push - 2.0 * loft - 4.2 * land,
            -16.5 - 3.0 * coil - 2.5 * push - 5.2 * loft - 1.2 * land,
        );
        p.chest = V::new(
            -0.6 * wiggle,
            29.5 - 13.5 * coil + 2.8 * push + 0.8 * loft - 6.8 * front_touch - 5.5 * land,
            14.0 - 1.6 * coil + 2.8 * push + 5.2 * loft + 1.8 * front_touch,
        );
        p.head = V::new(
            -0.6 * wiggle,
            53.0 - 16.2 * coil + 1.5 * push - 5.5 * loft - 7.5 * front_touch - 6.5 * land,
            23.0 + 2.2 * coil + 4.5 * push + 8.2 * loft + 2.0 * front_touch,
        );
        p.hip_tilt = 0.13 * wiggle;
        p.look = V::new(
            0.0,
            0.16 * coil - 0.16 * push - 0.12 * ascend + 0.22 * dive + 0.14 * land,
            0.06 * wiggle,
        );
        // Front paws: tucked in crouch -> reach up & out on push-off -> extend forward -> touch down FIRST
        let f_lift: f64 = 11.0 * push + 13.0 * ascend - 2.5 * dive;

        let f_reach: f64 = -3.2 * coil + 12.0 * push + 19.0 * loft + 5.0 * front_touch + 2.5 * land;

        p.fl = V::new(9.0 - 0.5 * loft, f64::max(0.0, f_lift), 17.0 + f_reach);
        p.fr = V::new(-9.0 + 0.5 * loft, f64::max(0.0, f_lift), 17.0 + f_reach);
        p.curl_fr = 0.12 * coil + 0.28 * push + 0.25 * ascend + 0.12 * dive;
        p.curl_fl = p.curl_fr;
        // Hind paws: stay grounded pushing off during launch -> trail sleekly through apex -> swing under AFTER front paws
        let b_air: f64 = Moves::hold(t, 0.30, 0.40, 0.75, 0.85);

        let b_back: f64 = -2.2 * coil - 8.5 * push - 19.0 * ascend - 13.0 * loft + 17.0 * dive;

        let b_lift: f64 = f64::max(0.0, 4.5 * b_air * (1.0 - 0.65 * dive));

        p.bl = V::new(10.2 - 0.6 * loft, b_lift, -17.0 + b_back);
        p.br = V::new(-10.2 + 0.6 * loft, b_lift, -17.0 + b_back);
        p.curl_br = 0.24 * b_air;
        p.curl_bl = p.curl_br;
        // Tail: dips low & twitches in crouch -> streams smoothly behind in flight -> lifts gently on recovery
        let tail_pitch: f64 = Moves::l(0.92 - 0.66 * coil, 0.24 + 0.22 * dive, air);

        let tail_side: f64 = 0.28 * wiggle * (1.0 - air);

        let tail_curl: f64 = Moves::l(0.80 - 0.44 * coil, 0.20 + 0.26 * loft, air);

        let tail_hook: f64 = Moves::l(0.46 * Moves::s(t * 6.0), 0.16 * Moves::s(u * 1.5), air);

        p.tail(tail_pitch, tail_side, tail_curl, tail_hook);
        p.ripple = 0.24 * air;
        p.wave = -Ease::TAU * u;
        p.tilt_tip = 0.58 * coil * Moves::s(t * 11.0) * (1.0 - air);
        // Ears, stretch/squash & expression
        p.ears(
            0.38 * coil + 0.24 * push + 0.22 * ascend + 0.10 * dive + 0.22 * land,
            0.26 * coil + 0.16 * air + 0.12 * land,
        );
        p.scale = 1.0 - 0.08 * coil + 0.04 * push + 0.10 * loft - 0.085 * land + 0.03 * rebound;
        p.spark = Ease::limit(coil * 0.85 + air * 0.95 + land * 0.45);
        p.blush = 0.42 * coil + 0.46 * air + 0.30 * land;
        p.smile = 0.62;
        // Soft front-paw touchdown accent lines right as front paws meet ground
        if (0.76..0.88).contains(&t) {
            let puff: f64 = f64::powf(Ease::limit(1.0 - (t - 0.76) / 0.12), 1.4) * 0.50;

            p.slap_r = puff;
            p.slap_l = p.slap_r;
        }
        p
    }
    // Easter Egg 1: Authentic feline hind-leg ear scratch!
    // Kitten tilts its head down to meet its lifted left hind paw, rapidly scratches
    // the folded ear 5 times while squinting happily, sets foot down, and shakes its head.
    pub fn ear_scratch(t: f64) -> Posture {
        let mut p: Posture = Moves::sit(t * 2.4, false);

        let lean: f64 = Moves::hold(t, 0.04, 0.16, 0.66, 0.78);

        let scratch: f64 = Moves::hold(t, 0.16, 0.24, 0.62, 0.70);

        let thump: f64 = f64::sin((t - 0.18) * Ease::TAU * 7.5);

        let kick: f64 = f64::max(0.0, thump) * scratch;

        let shake: f64 = Moves::hold(t, 0.79, 0.83, 0.91, 0.96) * Moves::s((t - 0.79) * 18.0);

        // Hunch & lean head down-left to meet the lifted hind foot naturally (no leg over-stretch)
        p.hips += V::new(-1.8 * lean, 1.5 * lean, 1.5 * lean);
        p.chest += V::new(
            -2.2 * lean + 0.6 * kick,
            -4.2 * lean - 0.8 * kick,
            2.2 * lean,
        );
        p.head += V::new(
            8.5 * lean + 0.9 * kick,
            -12.5 * lean - 1.2 * kick,
            3.2 * lean,
        );
        p.hip_tilt = -0.22 * lean;
        p.chest_tilt = -0.18 * lean + 0.06 * kick;
        p.look = V::new(
            -0.32 * lean + 0.28 * shake,
            0.34 * lean + 0.06 * kick,
            0.48 * lean + 0.06 * kick + 0.36 * shake,
        );
        // Support weight steadily on front paws (right front paw slightly wider for balance)
        p.fl = V::new(6.5, 0.0, 17.5);
        p.fr = V::new(-10.5, 0.0, 16.5);
        // Lift left hind leg right up to the folded left ear and rapidly thump-scratch!
        let rest_bl: V = p.bl;

        let scratch_bl: V = V::new(17.5 + 1.8 * kick, 25.5 + 8.5 * kick, 5.5 + 4.8 * kick);

        p.bl = V::mix(rest_bl, scratch_bl, lean);
        p.curl_bl = (0.32 + 0.52 * kick) * lean;
        // Fold left ear tightly under the scratching toes, then flop both ears during head shake
        p.ear_l += 0.88 * lean + 0.18 * kick + shake * 0.38;
        p.ear_r += 0.14 * lean - shake * 0.38;
        p.spread_l += 0.28 * lean + f64::abs(shake) * 0.34;
        p.spread_r += f64::abs(shake) * 0.34;
        p.tail(
            0.78 - 0.12 * lean,
            -0.45 * lean,
            0.75,
            0.48 * Moves::s(t * 8.0),
        );
        p.tilt_tip = 0.55 * lean * Moves::s(t * 12.0);
        p.happy = 0.82 * lean;
        p.open = 1.0 - 0.85 * lean;
        p.blush = 0.62 * lean;
        p.smile = 0.78;
        p
    }
    // Easter Egg 2: Kitten suddenly spots an invisible floating speck/butterfly overhead,
    // tracks it with big sparkling eyes, rears up to bat at the air twice, then blinks innocently.
    pub fn peek_bug(t: f64) -> Posture {
        let mut p: Posture = Moves::sit(t * 2.6, false);

        let track: f64 = Moves::hold(t, 0.03, 0.12, 0.78, 0.90);

        let rear: f64 = Moves::hold(t, 0.30, 0.40, 0.66, 0.78);

        let bat1: f64 = Moves::bump(t, 0.45, 0.075);

        let bat2: f64 = Moves::bump(t, 0.59, 0.075);

        let sweep: f64 = Moves::s((t - 0.05) * 1.25);

        // Lift chest & gaze upward tracking the imaginary floating butterfly
        p.hips.y += 1.2 * rear;
        p.chest += V::new(1.6 * sweep * track, 6.8 * rear, -1.8 * rear);
        p.head += V::new(2.4 * sweep * track, 7.2 * rear + 1.5 * track, -2.2 * rear);
        p.chest_tilt = 0.14 * sweep * track;
        p.look = V::new(
            0.38 * sweep * track,
            -0.38 * track - 0.14 * rear,
            0.20 * sweep * track,
        );
        p.gaze_x = 0.55 * sweep * track;
        p.gaze_y = -0.78 * track;
        // Alternating cute upward air-swats with front paws
        let idle_l: V = p.fl;
        let idle_r: V = p.fr;

        let up_l: V = V::new(12.0 + 3.0 * bat1, 34.0 + 15.0 * bat1, 22.0 + 6.0 * bat1);

        let up_r: V = V::new(-12.0 - 3.0 * bat2, 34.0 + 15.0 * bat2, 22.0 + 6.0 * bat2);

        p.fl = V::mix(idle_l, up_l, Ease::limit(rear * 0.75 + bat1));
        p.fr = V::mix(idle_r, up_r, Ease::limit(rear * 0.75 + bat2));
        p.curl_fl = (0.28 + 0.55 * bat1) * Ease::limit(rear + bat1);
        p.curl_fr = (0.28 + 0.55 * bat2) * Ease::limit(rear + bat2);
        // Innocent double-blink at the end ("nothing happened!")
        let blink_end: f64 = Moves::bump(t, 0.85, 0.032) + Moves::bump(t, 0.93, 0.032);

        p.open = Ease::limit(1.0 - 0.92 * blink_end);
        p.ears(0.26 * track + 0.12 * rear, 0.24 * track);
        p.tail(
            0.75 + 0.25 * track,
            0.35 * sweep * track,
            0.72,
            0.45 * Moves::s(t * 7.0),
        );
        p.tilt_tip = 0.58 * track * Moves::s(t * 10.0);
        p.spark = Ease::limit(0.95 * track);
        p.blush = 0.52 * track + 0.35 * rear;
        p.smile = 0.72;
        p.pupil = 0.95 * track;
        p
    }
    // Blissful petting / head-scritches reaction: leans cheek and crown affectionately
    // into the cursor, closes eyes into happy crescents, arches gently with purr breathing,
    // raises a swaying question-mark tail, and emits warm hearts.
    pub fn pet(time: f64, lean: f64, sitting: bool) -> Posture {
        let mut p: Posture = if sitting {
            Moves::sit(time * 0.85, false)
        } else {
            Moves::idle(time * 0.85)
        };

        let sway: f64 = Moves::s(time * 0.55);

        let purr: f64 = Moves::s(time * 4.2);

        let tilt: f64 = Ease::bound(lean, -1.0, 1.0);

        if sitting {
            p.chest += V::new(1.6 * tilt, 2.0 + 0.55 * purr, 1.5);
            p.head += V::new(3.8 * tilt + 1.0 * sway, 2.6 + 0.45 * purr, 2.2);
            p.chest_tilt = 0.14 * tilt;
            p.look = V::new(-0.18 * tilt, -0.24 + 0.04 * purr, 0.28 * tilt + 0.08 * sway);
            p.tail(
                0.42,
                2.15 + 0.16 * sway,
                0.48,
                -1.65 + 0.38 * Moves::s(time * 0.9),
            );
        } else {
            p.hips += V::new(-tilt, 1.8 + 0.45 * purr, 1.2);
            p.chest += V::new(1.8 * tilt, 3.2 + 0.65 * purr, 0.6);
            p.head += V::new(3.6 * tilt + 1.0 * sway, 3.0 + 0.50 * purr, 1.6);
            p.chest_tilt = 0.15 * tilt;
            p.hip_tilt = -0.08 * tilt;
            p.look = V::new(-0.20 * tilt, -0.26 + 0.04 * purr, 0.30 * tilt + 0.08 * sway);
            p.tail(1.24, 0.22 * sway, 0.58, 0.44 * Moves::s(time * 1.1));
        }
        p.ears(0.24 + 0.04 * purr, 0.28);
        p.tilt_tip = 0.46 * Moves::s(time * 1.3);
        p.scale = 1.0 + 0.024 * purr;
        p.happy = 0.94;
        p.open = 0.08;
        p.blush = 0.86;
        p.smile = 0.96;
        p.hearts = 0.84;
        p.phase = time * 1.15;
        p
    }
    // Sudden surprise mini-hop ("Halloween cat" quick arch): brief arched spine,
    // crisp small vertical hop, airplane ears, puffed upright tail, wide hunter pupils,
    // then cushioned landing and quick composed recovery.
    pub fn startle(t: f64) -> Posture {
        let mut p: Posture = Posture::stand();

        let pop: f64 = Moves::hold(t, 0.0, 0.12, 0.30, 0.52);

        let hop: f64 = Moves::lift(Ease::limit((t - 0.05) / 0.34));

        let land: f64 = Moves::bump(t, 0.44, 0.09);

        p.offset.y = 17.0 * hop;
        p.hips = V::new(0.0, 28.0 + 6.8 * pop - 3.5 * land, -16.5 + 4.6 * pop);
        p.chest = V::new(0.0, 29.5 + 4.8 * pop - 4.8 * land, 14.0 - 3.8 * pop);
        p.head = V::new(0.0, 53.0 - 3.5 * pop - 5.2 * land, 23.0 + 2.8 * pop);
        p.look = V::new(0.0, 0.14 * pop, 0.06 * Moves::s(t * 9.0) * pop);
        // Paws splay slightly during the crisp startled jump
        p.fl = V::new(11.5, 6.0 * hop, 16.5 + 3.0 * pop);
        p.fr = V::new(-11.5, 6.0 * hop, 16.5 + 3.0 * pop);
        p.bl = V::new(12.2, 5.0 * hop, -15.5 - 2.0 * pop);
        p.br = V::new(-12.2, 5.0 * hop, -15.5 - 2.0 * pop);
        p.curl_br = 0.35 * hop;
        p.curl_bl = p.curl_br;
        p.curl_fr = p.curl_bl;
        p.curl_fl = p.curl_fr;
        p.ears(0.55 * pop + 0.18 * land, 0.52 * pop + 0.14 * land);
        p.tail(
            1.48 * pop + 0.87 * (1.0 - pop),
            0.0,
            1.25 * pop + 0.83 * (1.0 - pop),
            -0.25 * pop,
        );
        p.scale = 1.0 + 0.06 * hop - 0.08 * land;
        p.open = 1.08;
        p.pupil = Ease::limit(pop * 1.1);
        p.spark = Ease::limit(pop);
        p.blush = 0.25 * pop;
        p
    }
}
