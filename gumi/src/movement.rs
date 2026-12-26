use super::*;
impl Moves {
    pub const TROT: [f64; 4] = [0.25, 0.75, 0., 0.5];
    pub const GALLOP: [f64; 4] = [0.51, 0.43, 0., 0.07];
    pub fn c(cycles: f64) -> f64 {
        f64::cos(Ease::TAU * cycles)
    }
    pub fn s(cycles: f64) -> f64 {
        f64::sin(Ease::TAU * cycles)
    }
    pub fn fade(t: f64, a: f64, b: f64) -> f64 {
        Ease::ramp(t, a, b)
    }
    pub fn bump(t: f64, c: f64, h: f64) -> f64 {
        Ease::pulse(t, c, h)
    }
    pub fn lift(t: f64) -> f64 {
        f64::sin(std::f64::consts::PI * Ease::limit(t))
    }
    pub fn hold(t: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
        Ease::window(t, a, b, c, d)
    }
    pub fn l(a: f64, b: f64, w: f64) -> f64 {
        Ease::mix(a, b, w)
    }
    pub fn idle(time: f64) -> Posture {
        let t: f64 = Ease::fraction(time * 0.25);
        let wave: f64 = Moves::s(t);
        let breath: f64 = 0.5 - 0.5 * Moves::c(t * 2.0);

        let mut p: Posture = Posture::stand();

        p.chest.x = 0.85 * wave;
        p.hips.x = p.chest.x;
        p.hips.y += 0.65 * breath;
        p.chest.y += 1.15 * breath;
        p.scale = 1.0 + 0.016 * breath;
        let glance: f64 = Moves::hold(t, 0.38, 0.58, 0.64, 0.84);

        p.head = V::new(
            1.1 * wave,
            53.75 - 0.82 * Moves::c(2.0 * t - 0.09),
            23.2 + 0.35 * breath,
        );
        p.look = V::new(
            0.13 * glance,
            0.025 * Moves::s(t * 2.0 - 0.15),
            0.095 * glance,
        );
        p.open = 1.0 - Moves::hold(t, 0.265, 0.293, 0.311, 0.35);
        p.ear_l = 0.20 * Moves::bump(t, 0.596, 0.052) - 0.08 * Moves::bump(t, 0.648, 0.043)
            + 0.04 * breath;
        p.spread_l = 1.7 * p.ear_l;
        p.ear_r = 0.18 * Moves::bump(t, 0.66, 0.05) + 0.04 * breath;
        p.spread_r = 1.45 * p.ear_r;
        p.tail(
            0.90,
            0.28 * wave,
            0.96 - 0.16 * Moves::c(t * 2.0 + 0.07),
            0.58 * Moves::s(t - 0.14),
        );
        p.ripple = 0.08;
        p.wave = Ease::TAU * t;
        p.tilt_tip = 0.22 * Moves::s(t - 0.22);
        p
    }
    pub fn sit(time: f64, busy: bool) -> Posture {
        let t: f64 = Ease::fraction(time / (if busy { 3.2 } else { 4.0 }));
        let w: f64 = Moves::s(t);
        let breath: f64 = 0.5 - 0.5 * Moves::c(2.0 * t);

        let mut p: Posture = Posture::stand();

        p.hips = V::new(0.0, 14.0, -6.0);
        p.chest = V::new(0.0, 33.1 + breath * 1.05, 3.5);
        p.scale = 1.0 + 0.014 * breath;
        p.head = V::new(0.6 * w, 63.2 - 0.75 * Moves::c(2.0 * t - 0.09), 12.2);
        p.look = V::new(
            if busy { 0.42 } else { 0.06 * w },
            -0.035 + 0.025 * breath,
            (if busy { 0.17 } else { 0.065 }) * w,
        );
        p.fl = V::new(7.5, 0.0, 18.0);
        p.fr = V::new(-7.5, 0.0, 18.0);
        p.bl = V::new(16.0, 0.0, 8.0);
        p.br = V::new(-16.0, 0.0, 8.0);
        p.tail(
            0.03,
            2.35 + 0.09 * w,
            0.25 * Moves::bump(t, 0.55, 0.135),
            -2.1 + 0.34 * Moves::s(t - 0.10),
        );
        p.tilt_tip = 0.28 * Moves::s(t - 0.25);
        p.open = 1.0 - Moves::hold(t, 0.366, 0.392, 0.411, 0.448);
        if busy {
            p.ears(0.11 * w, 0.12 * w);
            p.spinner = 1.0;
        }
        p
    }
    pub fn sleep(time: f64) -> Posture {
        let mut p: Posture = Posture::stand();

        let t: f64 = Ease::fraction(time / 3.6);
        let breath: f64 = 0.5 - 0.5 * Moves::c(t);

        p.hips = V::new(6.0, 12.0 + 1.25 * breath, -15.0);
        p.chest = V::new(-2.0, 12.0 + 1.55 * breath, 5.0);
        p.head = V::new(4.0, 14.32 - 0.48 * Moves::c(t - 0.10), 22.0);
        p.look = V::new(0.91, 0.17 + 0.03 * breath, 0.244);
        p.fl = V::new(13.0, 0.0, 9.0);
        p.fr = V::new(-4.0, 0.0, 16.0);
        p.bl = V::new(17.0, 0.0, 1.0);
        p.br = V::new(-9.0, 0.0, -10.0);
        p.curl_fr = 1.0;
        p.curl_fl = p.curl_fr;
        p.curl_br = 0.6;
        p.curl_bl = p.curl_br;
        p.scale = 1.0 + 0.038 * breath;
        p.tail(-0.174, 1.47, 0.0, 2.44 + 0.12 * breath);
        // Subtle dream ear twitch once per sleep breath cycle.
        let dream: f64 = 0.24 * Moves::bump(t, 0.72, 0.042) - 0.09 * Moves::bump(t, 0.77, 0.035);

        p.ears(0.14, 0.07);
        p.ear_l += dream;
        p.spread_l = 0.1 + dream * 0.8;
        p.open = 0.0;
        p.snooze = 1.0;
        p
    }
    pub fn settle(t: f64) -> Posture {
        // Hips touch down first. Advance the forefeet before lowering the
        // shoulders, turn inwards, then fold the paws under the cheek.
        let mut p: Posture = Posture::mix(
            Moves::idle(0.0),
            Moves::sit(0.0, false),
            Moves::fade(t, 0.005, 0.26),
            Moves::fade(t, 0.055, 0.302),
        );

        if t < 0.28 {
            p.look.z += 0.03 * Moves::lift(t / 0.28);
            p.look.y += 0.095 * Moves::fade(t, 0.02, 0.25);
            p.br.y = 6.8 * Moves::lift(t / 0.255);
            p.bl.y = p.br.y;
            return p;
        }
        let lower: f64 = Moves::fade(t, 0.373, 0.567);
        let tuck: f64 = Moves::fade(t, 0.59, 0.79);
        let chin: f64 = Moves::fade(t, 0.764, 0.92);

        let mut crouch: Posture = Moves::sit(0.0, false);

        crouch.hips = V::new(0.0, 11.0, -11.55);
        crouch.chest = V::new(0.0, 12.0, 6.0);
        crouch.head = V::new(0.0, 32.0, 16.0);
        crouch.look = V::new(0.14, 0.10, 0.15);
        crouch.fl = V::new(8.0, 0.0, 24.0);
        crouch.fr = V::new(-8.0, 0.0, 24.0);
        crouch.bl = V::new(14.0, 0.0, -5.0);
        crouch.br = V::new(-14.0, 0.0, -5.0);
        let bed: Posture = Moves::sleep(0.0);

        p = Posture::mix(p, crouch, lower, -1.0);
        p.hips.z = Moves::l(-6.0, -15.0, Moves::fade(t, 0.35, 0.8));
        p.fl.y = 2.4 * Moves::bump(t, 0.43, 0.05);
        p.fr.y = 2.4 * Moves::bump(t, 0.506, 0.055);
        p.head.y = 62.5 - 1.1 * Moves::fade(t, 0.28, 0.365) - 29.4 * Moves::fade(t, 0.36, 0.61);
        p.head.z = 12.0 + 4.0 * Moves::fade(t, 0.38, 0.6);
        p.look.y = 0.05 + 0.05 * lower;
        p.ear_r = 0.14 * lower;
        p.ear_l = p.ear_r;
        p = Posture::mix(p, bed, tuck, -1.0);
        p.hips.y += 1.0 * Moves::bump(t, 0.78, 0.115);
        p.chest.y += 1.0 * Moves::bump(t, 0.78, 0.115);
        p.hips.x = 6.0 * Moves::fade(t, 0.61, 0.81);
        p.head.x = 5.0 * tuck - chin;
        p.head.y = 62.5
            - 1.1 * Moves::fade(t, 0.28, 0.365)
            - 29.4 * Moves::fade(t, 0.36, 0.61)
            - 9.0 * Moves::fade(t, 0.58, 0.8)
            - 9.4 * Moves::fade(t, 0.78, 0.895)
            + 0.45 * Moves::fade(t, 0.89, 0.94);
        p.head.z =
            12.0 + 4.0 * Moves::fade(t, 0.38, 0.6) + 5.0 * Moves::fade(t, 0.58, 0.815) + chin;
        p.look = V::new(
            0.47 - 0.33 * Moves::fade(t, 0.38, 0.594) + 0.77 * Moves::fade(t, 0.605, 0.913),
            0.05 + 0.05 * lower - 0.07 * tuck + 0.14 * chin,
            0.15 - 0.06 * tuck + 0.15 * chin,
        );
        p.fl = V::mix(
            V::new(7.5, p.fl.y, 18.0 + lower * 6.0),
            V::new(13.0, 0.0, 19.0),
            tuck,
        );
        p.fl.z -= 10.0 * Moves::fade(t, 0.77, 0.905);
        p.fr = V::mix(
            V::new(-7.5, p.fr.y, 18.0 + lower * 6.0),
            bed.fr,
            Moves::fade(t, 0.59, 0.81),
        );
        p.tail(
            -0.174 * Moves::fade(t, 0.63, 0.82),
            2.35 - 0.88 * Moves::fade(t, 0.415, 0.82),
            0.0,
            -2.1 + 4.54 * Moves::fade(t, 0.40, 0.946),
        );
        p.open = Ease::limit(
            1.0 - 0.3 * Moves::bump(t, 0.365, 0.045)
                - 0.26 * Moves::fade(t, 0.43, 0.6)
                - 0.72 * Moves::fade(t, 0.58, 0.815),
        );
        p.snooze = 0.0;
        p.scale = 1.0 - 0.055 * Moves::bump(t, 0.892, 0.05);
        p
    }
    // Continuous 1D feline locomotion blendspace (gallop: 0=walk, 0.45=brisk trot/canter, 1=full gallop).
    // Drives all 4 feet and spine from one unified phase so speeding up or slowing down
    // never suffers frozen-snapshot crossfades or leg-phase tangling.
    pub fn locomotion(gallop: f64, phase: f64, distance: f64) -> Posture {
        let g: f64 = Ease::smooth(Ease::limit(gallop));

        let t: f64 = Ease::fraction(phase);

        let mut w: Posture = Posture::stand();

        if g < 0.999 {
            let back: f64 = Moves::s(t - 0.06);
            let lead: f64 = -Moves::c(t - 0.06);

            w.hips = V::new(1.9 * back, 27.4 + 1.55 * Moves::c(t * 2.0 + 0.38), -16.5);
            w.chest = V::new(1.65 * lead, 29.1 + 1.5 * Moves::c(t * 2.0 - 0.12), 14.0);
            w.head = V::new(
                -1.1 * Moves::c(t - 0.12),
                52.1 + 1.35 * Moves::c(t * 2.0 - 0.28),
                24.6 + 0.9 * Moves::c(t * 2.0 - 0.3),
            );
            w.scale = 1.0 + 0.018 * Moves::c(t * 2.0 - 0.15);
            w.hip_tilt = 0.13 * back;
            w.chest_tilt = 0.105 * lead;
            w.look = V::new(
                0.0,
                0.052 + 0.048 * Moves::c(t * 2.0 - 0.22),
                0.048 * Moves::c(t - 0.08),
            );
            w.tail(
                0.86 + 0.09 * Moves::c(t * 2.0 + 0.2),
                0.24 * Moves::s(t - 0.20),
                1.06 + 0.18 * Moves::c(t * 2.0 - 0.05),
                -0.56 * Moves::s(t + 0.07),
            );
            w.ripple = 0.14;
            w.wave = -Ease::TAU * t;
            w.tilt_tip = 0.24 * Moves::s(t - 0.15);
            let ear_bob: f64 = 0.055 * Moves::c(t * 2.0 - 0.38);

            w.ear_l += ear_bob;
            w.ear_r += ear_bob;
        }
        let mut r: Posture = Posture::stand();

        if g > 0.001 {
            let arch: f64 = Moves::c(t - 0.36);
            let bob: f64 = 2.3 * Moves::c(2.0 * t + 0.26);

            r.hips = V::new(
                0.0,
                28.0 + 4.8 * Moves::c(t + 0.14) + bob,
                -16.0 - 5.2 * arch,
            );
            r.chest = V::new(0.0, 29.0 + 4.3 * Moves::c(t - 0.3) + bob, 14.0 + 5.6 * arch);
            r.head = V::new(0.0, 49.2 + 2.9 * arch + bob * 0.85, 27.2 + 5.4 * arch);
            r.scale = 1.0 + 0.048 * Moves::c(t - 0.30);
            r.look.y = 0.122 + 0.125 * Moves::c(t + 0.04);
            r.tail(
                0.52 + 0.22 * Moves::c(t - 0.18),
                0.12 * Moves::s(t),
                0.62 + 0.36 * Moves::c(t - 0.42),
                0.30 * Moves::s(t - 0.16),
            );
            r.ripple = 0.36;
            r.wave = -Ease::TAU * t;
            r.tilt_tip = 0.32 * Moves::s(t - 0.25);
            let ear_lag: f64 = 0.15 + 0.14 * Moves::c(t - 0.08);

            r.ear_l = ear_lag;
            r.ear_r = ear_lag + 0.03 * Moves::s(t);
            r.spread_r = 0.11 + 0.08 * Moves::s(t - 0.06);
            r.spread_l = r.spread_r;
        }
        let mut p: Posture = if g <= 0.001 {
            w
        } else {
            if g >= 0.999 {
                r
            } else {
                Posture::mix(w, r, g, -1.0)
            }
        };

        for i in 0..4 {
            let mut curl = 0.;

            let step: V = Moves::step_blend(g, t, i, distance, &mut curl);

            p.put(i, step);
            match i {
                0 => {
                    p.curl_fl = curl;
                }
                1 => {
                    p.curl_fr = curl;
                }
                2 => {
                    p.curl_bl = curl;
                }
                _ => {
                    p.curl_br = curl;
                }
            }
        }
        p
    }
    pub fn step(run: bool, t: f64, leg: i32, distance: f64, curl: &mut f64) -> V {
        Moves::step_blend(
            (if run { 1 } else { 0 }) as f64,
            t,
            leg,
            distance,
            &mut (*curl),
        )
    }
    pub fn step_blend(g: f64, t: f64, leg: i32, distance: f64, curl: &mut f64) -> V {
        let front: bool = leg < 2;

        let offset: f64 = Moves::l(Moves::TROT[leg as usize], Moves::GALLOP[leg as usize], g);

        let phase: f64 = Ease::fraction(t - offset);

        let duty: f64 = Moves::l(0.62, 0.27, g);
        let swing: f64 = Ease::limit((phase - duty) / (1.0 - duty));

        let center: f64 = if front {
            Moves::l(17.0, 22.0, g)
        } else {
            Moves::l(-17.0, -16.0, g)
        };

        let z: f64 = center + distance * (duty * 0.5 - phase + Ease::smooth(swing));

        let walk_w: f64 = 8.6 - 1.4 * Moves::lift(swing);
        let run_w: f64 = if front { 7.5 } else { 9.0 };

        let width: f64 = Moves::l(walk_w, run_w, g);

        let height: f64 = if front {
            Moves::l(10.5, 13.0, g)
        } else {
            Moves::l(9.0, 12.0, g)
        };

        let amount: f64 = Moves::lift(swing);

        let y: f64 = height * amount * (1.39 - 0.8 * swing);

        (*curl) = Moves::l(0.8, 0.9, g)
            * Ease::limit(amount * amount * (1.96 - 2.13 * swing) + 0.39 * amount * (1.0 - swing));
        V::new(((if leg % 2 == 0 { 1 } else { -1 }) as f64) * width, y, z)
    }
}
