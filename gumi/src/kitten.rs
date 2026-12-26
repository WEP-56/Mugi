use super::*;
impl FrameInput {}
impl Kitten {
    pub fn reset(&mut self, point: V, pixels: V, time: f64) {
        self.path.reset(point);
        self.rest_anchor = point;
        self.shakes.clear(pixels, time, 0.);
        self.feet.reset();
        self.state = "idle";
        self.action = self.state;
        self.manual = "";
        self.look_y = 0.0;
        self.look_x = self.look_y;
        self.pause = self.look_x;
        self.blink = self.pause;
        self.look = self.blink;
        self.slow = self.look;
        self.fast = self.slow;
        self.stride = self.fast;
        self.age = self.stride;
        self.rest = self.age;
        self.step = 0.0;
        self.scroll_energy = self.step;
        self.roll_phase = self.scroll_energy;
        self.roll_speed = self.roll_phase;
        self.quiet_wheel = self.roll_speed;
        self.release_time = self.quiet_wheel;
        self.held_time = self.release_time;
        self.hold = self.held_time;
        self.busy_age = self.hold;
        self.still_time = 0.0;
        self.duration = self.still_time;
        self.volume = self.duration;
        self.queued = self.volume;
        self.tap_delay = self.queued;
        self.swat_time = self.tap_delay;
        self.calling = -1.0;
        self.gait_mix = 0.0;
        self.peak_cursor_speed = self.gait_mix;
        self.prev_speed = self.peak_cursor_speed;
        self.ear_vel = self.prev_speed;
        self.ear_spring = self.ear_vel;
        self.jump_to = point;
        self.jump_from = self.jump_to;
        self.jump_slide_vel = V::default();
        self.jump_duration = 0.58;
        self.jump_height = 44.0;
        self.jump_yaw = self.path.yaw;
        self.pounce_cooldown = 0.0;
        self.run_approach_time = 0.0;
        self.idle_quirk_cooldown = 6.0;
        self.idle_quirk_at = 0.0;
        self.pupil_smooth = 0.0;
        self.sleep_peek = self.pupil_smooth;
        self.startle_cooldown = self.sleep_peek;
        self.pet_lean = self.startle_cooldown;
        self.pet_phase = self.pet_lean;
        self.pet_charge = self.pet_phase;
        self.energy = 0.85;
        self.blink_timer = 0.0;
        self.next_blink = 2.6;
        self.blink_dur = 0.18;
        self.blink_kind = 0;
        self.ear_twitch_timer = 0.0;
        self.ear_twitch_next = 3.8;
        self.ear_twitch_side = 1;
        self.pending = 0;
        self.paw = self.pending;
        self.blend = 1.0;
        self.voice = false;
        self.ball = self.voice;
        self.idle_quirk_playing = self.ball;
        self.idle_quirk_tried = self.idle_quirk_playing;
        self.approach_will_pounce = self.idle_quirk_tried;
        self.approach_active = self.approach_will_pounce;
        self.pet_was_sitting = self.approach_active;
        self.jump_launched = self.pet_was_sitting;
        self.pounce_preview = self.jump_launched;
        self.fast_wake = self.pounce_preview;
        self.standing = self.fast_wake;
        self.body = Moves::idle(0.0);
        self.pose = self.body;
        self.previous = self.pose;
        self.initialized = true;
    }
    pub fn change(&mut self, next: &'static str, seconds: f64) {
        if self.action == next {
            return;
        }
        let gait_shift: bool =
            (self.action == "walk" && next == "run") || (self.action == "run" && next == "walk");

        if gait_shift {
            // Keep locomotion live through the continuous Walk->Trot->Gallop blendspace
            // instead of crossfading from a frozen snapshot!
            self.action = next;
            return;
        }
        self.previous = self.body;
        self.action = next;
        self.age = 0.0;
        self.blend = seconds;
        if next == "walk" || next == "run" {
            self.stride = self.feet.align_stride(next == "run", self.body);
            self.gait_mix = (if next == "run" { 1 } else { 0 }) as f64;
        }
        if next == "roll" {
            self.scroll_energy = 0.0;
            self.quiet_wheel = self.scroll_energy;
            self.roll_speed = self.quiet_wheel;
            self.roll_phase = self.roll_speed;
        }
        if next == "wake"
            || next == "roll"
            || next == "purr360"
            || next == "spinFall"
            || next == "pounce"
            || next == "earScratch"
            || next == "peekBug"
            || next == "startle"
        {
            self.feet.reset();
        }
    }
    pub fn paw_key(name: &'static str) -> i32 {
        if name == "pawLeft" {
            1
        } else {
            if name == "pawRight" {
                2
            } else {
                if name == "pawBoth" { 3 } else { 0 }
            }
        }
    }
    pub fn start_pounce(&mut self, target_point: V, preview: bool) {
        self.pounce_preview = preview;
        self.jump_launched = false;
        self.jump_from = self.path.center;
        // Carry a gentle fraction of current running velocity into the crouch brake
        let cv: V = self.path.chase_vel;

        let cv_len: f64 = cv.length();

        self.jump_slide_vel = if preview || cv_len < 1.0 {
            V::default()
        } else {
            cv * (f64::min(240.0, cv_len * 0.45) / cv_len)
        };
        if preview {
            self.jump_yaw = self.path.yaw;
            self.jump_to = self.path.center;
            self.jump_duration = 0.66;
            self.jump_height = 44.0;
        } else {
            let delta: V = target_point - self.path.center;

            self.jump_yaw = f64::atan2(delta.x, delta.z);
            let mut goal: V = target_point - Pursuit::forward(self.jump_yaw) * Pursuit::RADIUS;

            let span_vec: V = goal - self.jump_from;

            let vis: f64 = Pursuit::visible(span_vec);

            let max_span: f64 = 380.0;

            if vis > max_span {
                goal = self.jump_from + span_vec * (max_span / vis);
            }
            self.jump_to = goal;
            let span: f64 = Pursuit::visible(self.jump_to - self.jump_from);

            self.jump_duration = Ease::bound(0.54 + span * 0.00028, 0.56, 0.66);
            self.jump_height = Ease::bound(38.0 + span * 0.036, 38.0, 52.0);
        }
        self.path.pivoting = false;
        self.change("pounce", 0.08);
        self.age = 0.0;
    }
    pub fn demo(&mut self, f: &mut FrameInput, point: V) {
        let name: &'static str = f.demo;

        if name.is_empty() {
            return;
        }
        self.manual = "";
        let hand: i32 = Kitten::paw_key(name);

        if hand != 0 {
            f.press = hand;
            return;
        }
        if name == "meow" {
            f.volume = 1;
            return;
        }
        if name == "roll" {
            f.scroll = 120;
            return;
        }
        if name == "pounce" {
            self.manual = "pounce";
            self.duration = 0.66;
            self.start_pounce(point, true);
            return;
        }
        if name == "purr360" || name == "spinFall" {
            self.center_of_play = point;
            self.change(name, 0.12);
            self.age = 0.0;
            self.path.pivoting = false;
            return;
        }
        self.manual = name;
        self.duration = match name {
            "wake" => 2.8,
            "wash" => 2.45,
            "knead" => 2.65,
            "earScratch" => 2.35,
            "peekBug" => 2.75,
            "startle" => 0.58,
            "lieDown" => 2.1,
            "sleep" => 4.3,
            "stretch" => 2.4,
            _ => 3.0,
        };
        self.fast_wake = false;
        self.change(
            if name == "stretch" { "idle" } else { name },
            if name == "sit" { 0.34 } else { 0.18 },
        );
        self.age = 0.0;
    }
    pub fn track_gait(&mut self, dt: f64) {
        let run: bool = self.action == "run";
        let walking: bool = self.action == "walk";

        let speed: f64 = self.path.curb;

        let target_mix: f64 = Ease::ramp(speed, 255.0, 435.0);

        // Smooth, unhurried gear-shift (~0.35s) between Walk -> Trot/Canter -> Gallop
        self.gait_mix = Ease::mix(
            self.gait_mix,
            target_mix,
            Ease::follow(if target_mix > self.gait_mix { 5.4 } else { 4.6 }, dt),
        );
        self.slow = if speed < 9.0 { self.slow + dt } else { 0.0 };
        if self.gait_mix > 0.38 {
            self.change("run", 0.0);
        } else {
            if (run && self.gait_mix < 0.22)
                || (!run && !walking && speed > 18.0)
                || self.path.pivoting
            {
                self.change("walk", 0.16);
            } else {
                if !run && (!walking || self.slow > 0.06) {
                    self.change("idle", 0.20);
                }
            }
        }
    }
    pub fn gait(&mut self, dt: f64, run: bool) -> Posture {
        let demo: bool = self.manual == "walk" || self.manual == "run";

        let g: f64 = if demo {
            (if run { 1 } else { 0 }) as f64
        } else {
            self.gait_mix
        };

        let length: f64 = Ease::mix(40.0, 100.0, g);

        let target: f64 = length * Ease::mix(2.4, 2.9, g);

        let stretch: f64 = if demo {
            1.0
        } else {
            Ease::bound(
                self.path.speed / target,
                1.0,
                Ease::mix(1.22, 1.32, g) + 0.42 * f64::powf(f64::sin(self.path.yaw), 4.0),
            )
        };

        let v: f64 = self.path.travel.dot(Pursuit::forward(self.path.yaw));

        let mut rate: f64 = if demo {
            target / length
        } else {
            v / (length * stretch)
        };

        let min_rate: f64 = Ease::mix(-3.5, 1.6, Ease::ramp(g, 0.35, 0.85));

        let max_rate: f64 = Ease::mix(3.6, 4.6, g);

        rate = Ease::bound(rate, min_rate, max_rate);
        self.stride = Ease::fraction(self.stride + dt * rate);
        Moves::locomotion(g, self.stride, length * stretch)
    }
    pub fn tap(&mut self, button: i32, dt: f64) {
        self.hit = 0;
        self.tap_delay += dt;
        if button != 0 {
            if self.paw == 0 || self.swat_time > 0.68 {
                self.paw = button;
                self.pending = 0;
                self.swat_time = 0.0;
            } else {
                if self.swat_time < 0.14 && (button | self.paw) == 3 {
                    self.paw = 3;
                } else {
                    self.pending = button;
                }
            }
            self.tap_delay = 0.0;
        }
        if self.paw == 0 {
            return;
        }
        let old: f64 = self.swat_time;

        self.swat_time += dt / (if self.paw == 3 { 0.52 } else { 0.42 })
            * (if self.swat_time >= 0.4 { 1.25 } else { 1.0 })
            * (if self.pending != 0 { 1.7 } else { 1.0 });
        if old < 0.4 && self.swat_time >= 0.4 {
            self.hit = self.paw;
        }
        if self.swat_time >= 1.0 || self.pending != 0 && self.swat_time > 0.72 {
            self.paw = self.pending;
            self.pending = 0;
            self.swat_time = 0.0;
        }
    }
    pub fn strike(&mut self, p: &mut Posture, point: V, weight: f64) {
        Moves::swat(&mut (*p), self.paw, self.swat_time, self.path.yaw, weight);
        let forward: V = Pursuit::forward(self.path.yaw + p.yaw);

        let side: V = Pursuit::right(self.path.yaw + p.yaw);

        let mut offset: V = point
            - self.path.center
            - forward * 40.0
            - side
                * ((if self.paw == 3 {
                    0
                } else {
                    if self.paw == 1 { 5 } else { -5 }
                }) as f64);

        offset *= f64::min(1.0, 26.0 / f64::max(0.1, offset.length()))
            * Ease::window(self.swat_time, 0.16, 0.40, 0.55, 0.83);
        let correction: V = V::new(offset.dot(side), 0.0, offset.dot(forward));

        if self.paw != 2 {
            p.fl += correction;
        }
        if self.paw != 1 {
            p.fr += correction;
        }
    }
    pub fn aim(&mut self, p: &mut Posture, dt: f64, weight: f64) {
        let aim: V = self.path.cursor + self.path.velocity * 0.12 - self.path.center;

        let yaw: f64 = Ease::delta(f64::atan2(aim.x, aim.z) - self.path.yaw);

        let gaze: f64 = Ease::bound(yaw, -0.85, 0.85);

        let attention: f64 = Ease::follow(18.0, dt);

        self.look = Ease::mix(self.look, gaze, attention);
        self.look_x = Ease::mix(
            self.look_x,
            Ease::bound((yaw - self.look) * 2.4 + 0.33 * self.look, -1.0, 1.0),
            attention,
        );
        self.look_y = Ease::mix(
            self.look_y,
            Ease::bound((aim.length() - 42.0) * 0.013, -0.6, 0.6),
            attention,
        );
        p.look.x += self.look * weight;
        p.gaze_x += self.look_x * weight;
        p.gaze_y += self.look_y * weight;
    }
    pub fn overlay_voice(&mut self, key: i32, dt: f64) {
        self.voice = false;
        if key != 0 {
            self.queued = key as f64;
        }
        if self.queued != 0.0
            && self.action != "spinFall"
            && self.action != "purr360"
            && self.action != "roll"
            && self.action != "wake"
        {
            self.volume = if self.queued == -2.0 {
                0.2
            } else {
                if self.queued < 0.0 { 0.57 } else { 1.0 }
            };
            self.calling = 0.0;
            self.voice = true;
            self.queued = 0.0;
            if f64::cos(self.path.yaw) < 0.15 && self.path.screen_speed < 30.0 {
                self.path.pivot(
                    if self.path.yaw >= 0.0 { 0.78 } else { -0.78 },
                    330.0 / Pursuit::RADIUS,
                );
            }
        }
        if self.calling >= 0.0 {
            self.calling += dt;
            if self.calling > 1.1 {
                self.calling = -1.0;
            }
        }
    }
    pub fn plane(raw: V, unit: f64) -> V {
        V::new(raw.x / unit, 0.0, raw.z / (unit * Axes::BELOW))
    }
    pub fn direct(&mut self, f: &mut FrameInput, pixels: V, point: V, dt: f64) {
        let unit: f64 = if f.unit > 0.0 { f.unit } else { 1.0 };

        let cur_cat_x: f64 = self.path.center.x * unit;

        let cur_cat_y: f64 = self.path.center.z * unit * Axes::BELOW;

        let hover_x: f64 = (pixels.x - cur_cat_x) / unit;

        let hover_y: f64 = (pixels.z - (cur_cat_y - 24.0 * unit)) / unit;

        let hover_dist: f64 = f64::sqrt(hover_x * hover_x + hover_y * hover_y);

        // Generous elliptical body/head petting zone (head, ears & back) with exit hysteresis
        let in_pet_zone: bool =
            (hover_x * hover_x) / (46.0 * 46.0) + (hover_y * hover_y) / (40.0 * 40.0) <= 1.0;

        let in_pet_exit: bool =
            (hover_x * hover_x) / (60.0 * 60.0) + (hover_y * hover_y) / (52.0 * 52.0) <= 1.0;

        let visible_gap: f64 = Pursuit::visible(point - self.path.center);

        let rest_move: f64 = Pursuit::visible(point - self.rest_anchor);

        let event_now: bool = f.grab || f.press != 0 || f.scroll != 0 || f.volume != 0;

        let resting_sleep: bool = self.action == "sleep" || self.action == "lieDown";

        // Close-range personal deadzone: when cursor moves smoothly into/around the kitten's
        // immediate space (e.g. reaching over to pet its head), hold the body still and track
        // with eyes/head instead of dodging or backing away, while still letting a walking cat
        // finish approaching a distant stopped cursor!
        let in_deadzone: bool = !f.fast_rest
            && !event_now
            && !self.idle_quirk_playing
            && ((in_pet_zone && self.path.screen_speed < 560.0)
                || ((self.action == "idle" || self.action == "sit")
                    && visible_gap < self.path.rest_radius + 28.0
                    && self.path.screen_speed < 480.0)
                || (self.action == "walk"
                    && visible_gap <= self.path.rest_radius + 2.0
                    && self.path.screen_speed < 480.0));

        let sit_watch: bool = !f.fast_rest
            && self.action == "sit"
            && !event_now
            && !self.idle_quirk_playing
            && visible_gap < 108.0;

        let moved: bool = if f.fast_rest {
            rest_move > 2.5
        } else {
            if resting_sleep {
                !in_pet_zone && rest_move > 34.0
            } else {
                !sit_watch && !in_deadzone && rest_move > 2.5
            }
        };

        // Tiny accidental mouse nudge while sleeping triggers a lazy ear-twitch & eye-slit peek without yanking awake!
        if !f.fast_rest
            && resting_sleep
            && !event_now
            && rest_move > 2.5
            && rest_move <= 34.0
            && self.path.screen_speed > 12.0
        {
            self.sleep_peek = 1.0;
        }
        self.sleep_peek = f64::max(0.0, self.sleep_peek - dt * 1.15);
        self.startle_cooldown = f64::max(0.0, self.startle_cooldown - dt);
        if moved || event_now {
            self.rest_anchor = point;
            if self.action != "roll" {
                self.path.pivoting = false;
            }
            if self.action != "pounce" && self.action != "startle" {
                self.manual = "";
            }
            if self.idle_quirk_playing {
                self.idle_quirk_playing = false;
                self.change("idle", 0.15);
            }
            if resting_sleep && f.scroll == 0 {
                self.fast_wake = true;
                self.shakes.clear(pixels, f.time, 0.);
                self.change("wake", 0.3);
            }
        }
        self.pounce_cooldown = f64::max(0.0, self.pounce_cooldown - dt);
        self.idle_quirk_cooldown = f64::max(0.0, self.idle_quirk_cooldown - dt);
        self.peak_cursor_speed = f64::max(
            self.path.screen_speed,
            self.peak_cursor_speed * f64::exp(-dt * 4.5),
        );
        self.busy_age = if f.busy { self.busy_age + dt } else { 0.0 };
        self.demo(f, point);
        if !self.manual.is_empty() && self.age >= self.duration {
            self.manual = "";
            if self.idle_quirk_playing {
                self.idle_quirk_playing = false;
                self.change("sit", 0.24);
            }
        }
        let mut pouncing: bool = self.action == "pounce";

        let mut startling: bool = self.action == "startle";

        let mut playing: bool = self.action == "spinFall" || self.action == "purr360";

        // Gentle petting / head-scritch detector: stroking slowly over the kitten's head/back
        // melts it into a blissful purr; deadzone keeps the kitten still while your cursor approaches!
        let can_pet: bool = !f.fast_rest
            && !playing
            && !pouncing
            && !startling
            && !f.grab
            && f.press == 0
            && f.scroll == 0
            && self.action != "roll"
            && self.action != "wake"
            && self.shakes.count < 2
            && (self.manual.is_empty() || self.idle_quirk_playing);

        let stroking: bool = can_pet
            && (if self.action == "pet" {
                in_pet_exit
            } else {
                in_pet_zone
            })
            && self.path.screen_speed >= 12.0
            && self.path.screen_speed <= ((if self.action == "pet" { 560 } else { 480 }) as f64);

        if stroking {
            self.pet_charge = f64::min(1.5, self.pet_charge + dt * 3.4);
            let side_local: f64 =
                (point - self.path.center).dot(Pursuit::right(self.path.yaw)) / 22.0;

            self.pet_lean = Ease::mix(
                self.pet_lean,
                Ease::bound(side_local, -1.0, 1.0),
                Ease::follow(8.0, dt),
            );
        } else {
            let decay: f64 = if self.action == "pet" && can_pet && in_pet_exit {
                0.75
            } else {
                2.8
            };

            self.pet_charge = f64::max(0.0, self.pet_charge - dt * decay);
        }
        if self.action != "pet" && self.pet_charge >= 0.65 && can_pet {
            self.pet_was_sitting =
                self.action == "sit" || self.action == "lieDown" || self.action == "sleep";
            self.idle_quirk_playing = false;
            self.manual = "";
            self.pet_phase = 0.0;
            self.path.pivoting = false;
            self.change("pet", 0.20);
        }
        if self.action == "pet" {
            self.pet_phase += dt;
            if self.pet_charge <= 0.10 || !can_pet {
                self.change(if self.pet_was_sitting { "sit" } else { "idle" }, 0.26);
            }
        }
        let petting: bool = self.action == "pet";

        // Rare authentic startled mini-hop when cursor darts straight onto a resting kitten at extreme speed
        if !f.fast_rest
            && !playing
            && !pouncing
            && !petting
            && !startling
            && self.startle_cooldown <= 0.0
            && !event_now
            && (self.action == "idle"
                || self.action == "sit"
                || self.action == "lieDown"
                || (self.action == "walk" && self.age < 0.20))
            && hover_dist < 32.0
            && self.path.screen_speed > 1850.0
            && self.manual.is_empty()
            && self.shakes.count < 2
        {
            self.startle_cooldown = 12.0;
            self.pet_charge = 0.0;
            self.path.pivoting = false;
            self.change("startle", 0.05);
            self.age = 0.0;
            startling = true;
        }
        if startling && self.age >= 0.58 {
            self.change("idle", 0.18);
            startling = false;
        }
        if playing
            || pouncing
            || petting
            || stroking
            || startling
            || f.scroll != 0
            || f.grab
            || !self.manual.is_empty()
        {
            self.shakes.clear(pixels, f.time, 0.16);
        }
        let shake: i32 = self.shakes.push(pixels, f.time);

        if shake > 0 && !playing && !pouncing && !petting && !startling {
            self.change(if shake == 2 { "spinFall" } else { "purr360" }, 0.14);
            self.center_of_play = Kitten::plane(self.shakes.middle, f.unit);
            self.path.pivoting = false;
            playing = true;
        }
        if self.action == "spinFall" && self.age >= 3.6
            || self.action == "purr360"
                && (self.age >= 2.6
                    || Pursuit::visible(point - self.center_of_play) > 175.0
                    || f.press != 0
                    || f.grab)
        {
            self.change("idle", 0.18);
            playing = false;
            self.release_time = 0.25;
        }
        if pouncing {
            let u: f64 = Ease::limit(self.age / f64::max(0.1, self.jump_duration));

            if !self.pounce_preview {
                if u < 0.26 {
                    // Gentle braking slide into hunter crouch (no sudden dead freeze!)
                    let slide_decay: f64 = 1.0 - u / 0.26;

                    self.path.center += self.jump_slide_vel * (slide_decay * dt);
                    let delta: V = point - self.path.center;

                    if delta.length_squared() > 4.0 {
                        self.jump_yaw = f64::atan2(delta.x, delta.z);
                    }
                } else {
                    if u <= 0.78 {
                        if !self.jump_launched {
                            self.jump_launched = true;
                            self.jump_from = self.path.center;
                            let delta: V = point - self.jump_from;

                            if delta.length_squared() > 4.0 {
                                self.jump_yaw = f64::atan2(delta.x, delta.z);
                            }
                            let mut goal: V =
                                point - Pursuit::forward(self.jump_yaw) * Pursuit::RADIUS;

                            let span_vec: V = goal - self.jump_from;

                            let vis: f64 = Pursuit::visible(span_vec);

                            if vis > 380.0 {
                                goal = self.jump_from + span_vec * (380.0 / vis);
                            }
                            self.jump_to = goal;
                        } else {
                            if u < 0.52 {
                                // Subtle aim correction only in early ascent; stay ballistic afterward
                                let delta: V = point - self.jump_from;

                                let live_yaw: f64 = if delta.length_squared() > 4.0 {
                                    f64::atan2(delta.x, delta.z)
                                } else {
                                    self.jump_yaw
                                };

                                let mut live_goal: V =
                                    point - Pursuit::forward(live_yaw) * Pursuit::RADIUS;

                                let span_vec: V = live_goal - self.jump_from;

                                let vis: f64 = Pursuit::visible(span_vec);

                                if vis > 380.0 {
                                    live_goal = self.jump_from + span_vec * (380.0 / vis);
                                }
                                self.jump_to =
                                    V::mix(self.jump_to, live_goal, Ease::follow(2.2, dt));
                                let dir: V = self.jump_to - self.jump_from;

                                if dir.length_squared() > 4.0 {
                                    self.jump_yaw = f64::atan2(dir.x, dir.z);
                                }
                            }
                        }
                        let s: f64 = Ease::limit((u - 0.26) / 0.52);

                        // True ballistic horizontal curve: energetic launch, natural gentle deceleration
                        let flight: f64 = 1.0 - f64::powf(1.0 - s, 1.32);

                        self.path.center = V::mix(self.jump_from, self.jump_to, flight);
                    } else {
                        // Soft forward landing carry-through (no brick-wall dead stop)
                        let rem_vec: V = point
                            - Pursuit::forward(self.jump_yaw) * Pursuit::RADIUS
                            - self.path.center;

                        let rem_vis: f64 = Pursuit::visible(rem_vec);

                        if rem_vis > 8.0 {
                            let decay: f64 = 1.0 - Ease::limit((u - 0.78) / 0.22);

                            let carry: f64 = f64::min(rem_vis / f64::max(0.02, dt), 190.0 * decay);

                            self.path.center +=
                                rem_vec * (carry * dt / f64::max(0.001, rem_vec.length()));
                        }
                    }
                }
                self.path.yaw +=
                    Ease::delta(self.jump_yaw - self.path.yaw) * Ease::follow(20.0, dt);
            }
            if self.age >= self.jump_duration {
                let mut keep_running: bool = false;

                if !self.pounce_preview {
                    let rem: f64 = Pursuit::visible(point - self.path.center);

                    keep_running = rem > 80.0;
                    let exit_vel: V = Pursuit::forward(self.jump_yaw)
                        * (if keep_running {
                            f64::min(680.0, rem * 2.2)
                        } else {
                            35.0
                        });

                    self.path.land_at(self.path.center, self.jump_yaw, exit_vel);
                }
                self.pounce_preview = false;
                self.jump_launched = false;
                let prey_toy: bool =
                    self.active_toy == CursorToys::LASER || self.active_toy == CursorToys::MOUSE;

                self.pounce_cooldown = (if prey_toy { 2.4 } else { 3.5 })
                    + self.rng.next_double() * (if prey_toy { 1.5 } else { 2.0 });
                self.peak_cursor_speed = 0.0;
                self.approach_active = false;
                self.run_approach_time = 0.0;
                self.manual = "";
                if keep_running {
                    self.gait_mix = 0.85;
                    self.change("run", 0.10);
                } else {
                    self.gait_mix = 0.0;
                    self.change("idle", 0.12);
                }
                pouncing = false;
            }
        }
        if f.scroll != 0 && !playing && !pouncing && !petting && !startling {
            let was_rolling: bool = self.action == "roll";

            if !was_rolling {
                self.change("roll", 0.117);
            }
            self.quiet_wheel = 0.0;
            self.scroll_energy = f64::min(
                1.0,
                self.scroll_energy + ((i32::abs(f.scroll)) as f64) / 360.0,
            );
            let next_sign: i32 = if f.scroll > 0 { 1 } else { -1 };

            if !was_rolling || next_sign != self.wheel_sign {
                self.wheel_sign = next_sign;
                if self.path.screen_speed < 35.0 {
                    self.path
                        .pivot(((-self.wheel_sign) as f64) * 1.135, 260.0 / Pursuit::RADIUS);
                }
            }
        }
        if self.action == "roll" {
            self.quiet_wheel += dt;
            self.scroll_energy = f64::max(0.0, self.scroll_energy - dt * 2.4);
            let settle_wait: f64 = if f.fast_rest { 0.16 } else { 0.26 };

            let speed: f64 = if self.quiet_wheel > settle_wait {
                2.55
            } else {
                1.55 + self.scroll_energy * 1.35
            };

            self.roll_speed = Ease::mix(self.roll_speed, speed, Ease::follow(10.0, dt));
            let next: f64 = self.roll_phase + self.roll_speed * dt;

            if self.quiet_wheel > settle_wait
                && f64::floor(next + 0.1) > f64::floor(self.roll_phase + 0.1)
            {
                self.change("idle", 0.255);
                self.pause = 0.255;
            }
            self.roll_phase = next;
        }
        self.overlay_voice(f.volume, dt);
        let will_hold: bool =
            (f.grab || self.manual == "stretch") && !playing && !pouncing && !petting && !startling;

        if playing || pouncing || petting || startling || will_hold || self.action == "roll" {
            self.hit = 0;
            self.pending = self.hit;
            self.paw = self.pending;
            if playing {
                self.calling = -1.0;
            }
        } else {
            self.tap(f.press, dt);
        }
        self.held_time = if will_hold { self.held_time + dt } else { 0.0 };
        self.hold = Ease::bound(
            self.hold + (if will_hold { dt / 0.24 } else { -dt / 0.2 }),
            0.0,
            1.0,
        );
        self.ball = will_hold;
        if moved
            || event_now
            || (!self.manual.is_empty() && !self.idle_quirk_playing)
            || self.calling >= 0.0
            || playing
            || pouncing
            || petting
            || startling
            || self.action == "roll"
            || self.action == "wake"
            || self.ball
            || !f.demo.is_empty() && !f.demo.is_empty()
        {
            if moved
                || event_now
                || playing
                || pouncing
                || petting
                || startling
                || self.action == "roll"
                || self.action == "wake"
                || self.ball
            {
                self.rest = 0.0;
                self.standing = false;
                self.idle_quirk_tried = false;
                self.idle_quirk_at = 0.0;
            } else {
                if !self.idle_quirk_playing {
                    self.rest = 0.0;
                    self.standing = false;
                }
            }
        } else {
            if !self.idle_quirk_playing
                && self.paw == 0
                && !(in_deadzone && self.path.screen_speed > 15.0)
            {
                self.rest += dt;
            }
        }
        // Subtle natural energy rhythm: sprinting/pouncing tires slightly; resting/petting recovers
        if self.action == "run" {
            self.energy = f64::max(0.25, self.energy - dt * 0.055);
        } else {
            if pouncing {
                self.energy = f64::max(0.25, self.energy - dt * 0.22);
            } else {
                if self.action == "sleep"
                    || self.action == "lieDown"
                    || self.action == "sit"
                    || petting
                {
                    self.energy = f64::min(1.0, self.energy + dt * 0.085);
                } else {
                    self.energy = f64::min(1.0, self.energy + dt * 0.02);
                }
            }
        }
        if self.rest > 0.5 && !self.standing && !self.path.pivoting {
            self.standing = true;
            let goal: f64 = self.path.rest_direction(
                0.0,
                f.width / f.unit,
                0.0,
                f.height / f.unit / Axes::BELOW,
            );

            if f64::abs(Ease::delta(self.path.yaw - goal)) > 0.04 {
                self.path.pivot(goal, 95.0 / Pursuit::RADIUS);
            }
        }
        if self.action == "spinFall" {
            let target: f64 = -std::f64::consts::PI / 4.0;

            if self.age > 0.37 && self.age < 1.48 {
                self.path.yaw += Ease::delta(target - self.path.yaw)
                    * f64::min(1.0, dt / f64::max(dt, 1.44 - self.age));
            }
        }
        // Tier 3 (Run-up + optional Pounce): When the cursor is very far away, first sprint
        // to close into striking range, then probabilistically (energy-influenced ~35-65%)
        // pause-crouch and pounce right onto the cursor.
        if !f.fast_rest
            && !playing
            && !pouncing
            && !petting
            && !startling
            && !will_hold
            && self.action != "roll"
            && self.action != "sleep"
            && self.action != "wake"
            && self.manual.is_empty()
            && self.shakes.count < 2
        {
            let prey_toy: bool =
                self.active_toy == CursorToys::LASER || self.active_toy == CursorToys::MOUSE;

            let play_toy: bool =
                self.active_toy == CursorToys::YARN || self.active_toy == CursorToys::FEATHER;

            let pounce_gap: f64 = (if prey_toy {
                375
            } else {
                if play_toy { 410 } else { 440 }
            }) as f64;

            if visible_gap > 145.0 && !self.approach_active && self.action != "run" {
                self.path.rest_radius = 35.0 + self.rng.next_double() * 19.0;
            }
            if visible_gap > pounce_gap && !self.approach_active && self.pounce_cooldown <= 0.0 {
                self.approach_active = true;
                self.run_approach_time = 0.0;
                let boost: f64 = if prey_toy {
                    0.20
                } else {
                    if play_toy { 0.10 } else { 0.0 }
                };

                self.approach_will_pounce =
                    self.rng.next_double() < f64::min(0.88, 0.35 + 0.30 * self.energy + boost);
            }
            if self.approach_active {
                if visible_gap < 165.0 {
                    self.approach_active = false;
                    self.run_approach_time = 0.0;
                } else {
                    if self.action == "run" || self.path.curb > 180.0 {
                        self.run_approach_time += dt;
                    }
                    // After a genuine running approach (0.22s+), once in sweet-spot leap range
                    // (205..405 units), plant paws, crouch briefly, and leap right onto the cursor!
                    if self.approach_will_pounce
                        && self.pounce_cooldown <= 0.0
                        && self.run_approach_time >= 0.22
                        && (205.0..=405.0).contains(&visible_gap)
                    {
                        self.approach_active = false;
                        self.run_approach_time = 0.0;
                        self.start_pounce(point, false);
                        pouncing = true;
                    }
                }
            }
        } else {
            self.approach_active = false;
            self.run_approach_time = 0.0;
        }
        if f.fast_rest {
            self.path.rest_radius = Pursuit::RADIUS;
        }
        let mut pursuer: V = point;

        if will_hold {
            pursuer += V::new(0.0, 0.0, 7.5 / Axes::BELOW);
        }
        let brake: bool = self.shakes.count >= 2 || self.action == "purr360";

        if self.action == "purr360" {
            pursuer = self.center_of_play;
        } else {
            if brake {
                pursuer = Kitten::plane(self.shakes.middle, f.unit);
            }
        }
        self.release_time = f64::max(0.0, self.release_time - dt);
        let hold_still: bool = self.action == "spinFall"
            || pouncing
            || petting
            || startling
            || sit_watch
            || in_deadzone
            || (!f.fast_rest && self.pet_charge > 0.08);

        self.path.follow(
            pursuer,
            if brake {
                V::default()
            } else {
                self.path.velocity
            },
            dt,
            hold_still,
            brake,
            self.release_time > 0.0,
        );
        if playing
            || pouncing
            || petting
            || startling
            || self.action == "roll"
            || !self.manual.is_empty() && self.manual != "stretch"
        {
            return;
        }
        if self.action == "wake"
            && self.age < (if self.fast_wake { 0.29 } else { 2.8 })
            && self.manual.is_empty()
            && !event_now
        {
            return;
        }
        self.quick_rest = f.fast_rest;
        let sit_at: f64 = if self.quick_rest { 1.0 } else { 2.5 };

        let lie_at: f64 = if self.quick_rest { 2.2 } else { 9.0 };

        let sleep_at: f64 = if self.quick_rest { 3.71 } else { 12.5 };

        // Spontaneous pre-sleep feline quirks (wash, knead, gentle curiosity tap, or rare easter eggs)
        // Only occasionally (global 20-30s cooldown, at most once per rest), keeping desktop life fresh!
        if !self.quick_rest
            && self.action == "sit"
            && !self.idle_quirk_tried
            && !self.path.pivoting
            && self.idle_quirk_cooldown <= 0.0
            && self.paw == 0
            && self.calling < 0.0
            && self.busy_age <= 0.0
            && !will_hold
        {
            if self.idle_quirk_at <= 0.0 {
                self.idle_quirk_at = 4.2 + self.rng.next_double() * 2.6;
            }
            if self.rest >= self.idle_quirk_at {
                self.idle_quirk_tried = true;
                if self.rng.next_double() < 0.65 {
                    self.idle_quirk_cooldown = 20.0 + self.rng.next_double() * 10.0;
                    let roll: f64 = self.rng.next_double();

                    let wash_cut: f64 = if self.energy < 0.50 { 0.36 } else { 0.24 };

                    if roll < wash_cut {
                        self.manual = "wash";
                        self.duration = 2.45;
                        self.idle_quirk_playing = true;
                        self.change("wash", 0.20);
                        self.age = 0.0;
                        return;
                    } else {
                        if roll < 0.44 {
                            self.manual = "knead";
                            self.duration = 2.65;
                            self.idle_quirk_playing = true;
                            self.change("knead", 0.20);
                            self.age = 0.0;
                            return;
                        } else {
                            if roll < 0.64 {
                                // Playful curiosity poke at the idle cursor (left or right paw)
                                let paw = self.rng.next(2) + 1;
                                self.tap(paw, dt);
                            } else {
                                if roll < 0.82 {
                                    // Easter egg 1: authentic hind-leg ear scratch + head shake!
                                    self.manual = "earScratch";
                                    self.duration = 2.35;
                                    self.idle_quirk_playing = true;
                                    self.change("earScratch", 0.18);
                                    self.age = 0.0;
                                    return;
                                } else {
                                    // Easter egg 2: spot & bat at an invisible floating butterfly!
                                    self.manual = "peekBug";
                                    self.duration = 2.75;
                                    self.idle_quirk_playing = true;
                                    self.change("peekBug", 0.18);
                                    self.age = 0.0;
                                    return;
                                }
                            }
                        }
                    }
                }
            }
        }
        if self.busy_age > 0.22 && self.path.screen_speed < 25.0 {
            self.change("loading", 0.31);
        } else {
            if self.rest > lie_at && !self.path.pivoting {
                if self.action == "lieDown" && self.age >= 1.51 && self.rest >= sleep_at {
                    self.change("sleep", 0.22);
                } else {
                    if self.action != "sleep" {
                        self.change("lieDown", 0.18);
                    }
                }
            } else {
                if self.rest >= sit_at && !self.path.pivoting {
                    self.change("sit", 0.34);
                } else {
                    if self.pause > 0.0 {
                        self.pause -= dt;
                    } else {
                        self.track_gait(dt);
                    }
                }
            }
        }
    }
    pub fn base_pose(&mut self, dt: f64) -> Posture {
        match self.action {
            "walk" => self.gait(dt, false),
            "run" => self.gait(dt, true),
            "sit" => Moves::sit(self.age, false),
            "loading" => {
                if self.manual == "loading" || self.rest >= 1.0 {
                    return Moves::sit(self.age, true);
                }
                let mut lp: Posture = Moves::idle(self.age);
                lp.spinner = 1.0;
                lp
            }
            "lieDown" => {
                {
                    let u: f64 = Ease::limit(
                        (if self.manual == "lieDown" {
                            0.0
                        } else {
                            0.2775
                        }) + self.age / 2.1,
                    );

                    let mut p: Posture = Moves::settle(u);

                    if u >= 1.0 {
                        // Gentle cozy breathing while lying awake before falling asleep
                        let breath: f64 = f64::sin(self.age * 2.2);

                        p.chest.y += 0.45 * breath;
                        p.head.y += 0.25 * breath;
                    }
                    if self.manual != "lieDown" {
                        let sleep_at: f64 = if self.quick_rest { 3.71 } else { 12.5 };

                        p.snooze = if self.quick_rest {
                            Ease::ramp(u, 0.91, 0.99)
                        } else {
                            Ease::ramp(self.rest, sleep_at - 1.0, sleep_at - 0.1)
                        };
                    }
                    p
                }
            }
            "sleep" => Moves::sleep(self.age),
            "wake" => Moves::wake(Ease::limit(if self.fast_wake {
                self.age / 0.88
            } else {
                self.age / 2.8
            })),
            "roll" => Moves::roll(self.roll_phase),
            "purr360" => Moves::purr(Ease::limit(self.age / 2.6)),
            "spinFall" => Moves::stumble(Ease::limit(self.age / 3.6)),
            "wash" => Moves::wash(Ease::limit(self.age / 2.45)),
            "knead" => Moves::knead(Ease::limit(self.age / 2.65)),
            "pounce" => Moves::pounce(
                Ease::limit(self.age / f64::max(0.1, self.jump_duration)),
                self.jump_height,
            ),
            "earScratch" => Moves::ear_scratch(Ease::limit(self.age / 2.35)),
            "peekBug" => Moves::peek_bug(Ease::limit(self.age / 2.75)),
            "pet" => Moves::pet(self.pet_phase, self.pet_lean, self.pet_was_sitting),
            "startle" => Moves::startle(Ease::limit(self.age / 0.58)),
            _ => Moves::idle(self.age),
        }
    }
    pub fn enliven(&mut self, p: &mut Posture, dt: f64) {
        let busy: bool = self.action == "spinFall"
            || self.action == "roll"
            || self.action == "sleep"
            || self.action == "wake";

        // Second-order ear spring driven by acceleration, turns and paw impacts.
        let accel: f64 = (self.path.speed - self.prev_speed) / f64::max(0.008, dt);

        self.prev_speed = self.path.speed;
        let mut impulse: f64 =
            Ease::bound(accel * 0.00045, -0.28, 0.28) + (if self.hit != 0 { 0.26 } else { 0.0 });

        let steps: i32 = i32::max(1, (f64::ceil(dt / 0.012)) as i32);

        let h: f64 = dt / (steps as f64);

        for _i in 0..steps {
            self.ear_vel += ((-self.ear_spring) * 260.0 - self.ear_vel * 16.0 + impulse * 42.0) * h;
            self.ear_spring = Ease::bound(self.ear_spring + self.ear_vel * h, -0.35, 0.35);
            impulse = 0.0;
        }
        // Organic irregular blinking + affectionate slow-blink ("cat I-love-you") when calm
        if self.quick_rest {
            self.blink += dt;
            if self.blink > 4.4 {
                self.blink -= 4.4;
            }
            if !busy && p.open > 0.6 && p.happy < 0.3 && p.dizzy < 0.1 {
                let dip: f64 = Ease::window(self.blink, 3.82, 3.90, 3.95, 4.06);

                p.open = f64::min(p.open, 1.0 - 0.95 * dip);
            }
        } else {
            self.blink_timer += dt;
            if self.blink_timer >= self.next_blink + self.blink_dur {
                self.blink_timer = 0.0;
                self.next_blink = 2.1 + self.rng.next_double() * 4.3;
                let r: f64 = self.rng.next_double();

                if (self.action == "idle" || self.action == "sit") && r < 0.14 {
                    self.blink_kind = 2;
                    self.blink_dur = 0.72;
                } else {
                    if r < 0.28 {
                        self.blink_kind = 1;
                        self.blink_dur = 0.36;
                    } else {
                        self.blink_kind = 0;
                        self.blink_dur = 0.18;
                    }
                }
            }
            if !busy
                && self.action != "pet"
                && self.action != "startle"
                && p.open > 0.6
                && p.happy < 0.3
                && p.dizzy < 0.1
                && self.blink_timer >= self.next_blink
            {
                let bu: f64 = Ease::limit(
                    (self.blink_timer - self.next_blink) / f64::max(0.08, self.blink_dur),
                );

                let dip: f64 = if self.blink_kind == 1 {
                    f64::max(Ease::pulse(bu, 0.24, 0.20), Ease::pulse(bu, 0.76, 0.20))
                } else {
                    if self.blink_kind == 2 {
                        Ease::window(bu, 0.0, 0.35, 0.62, 1.0)
                    } else {
                        Ease::pulse(bu, 0.45, 0.45)
                    }
                };

                p.open = f64::min(p.open, 1.0 - 0.95 * dip);
                if self.blink_kind == 2 {
                    p.happy = f64::max(p.happy, 0.38 * dip);
                }
            }
        }
        // Independent organic ear flicks (listening to ambient sounds)
        self.ear_twitch_timer += dt;
        let mut twitch_l: f64 = 0.0;
        let mut twitch_r: f64 = 0.0;

        if self.ear_twitch_timer >= self.ear_twitch_next + 0.26 {
            self.ear_twitch_timer = 0.0;
            self.ear_twitch_next = if self.quick_rest {
                4.5
            } else {
                3.2 + self.rng.next_double() * 5.5
            };
            self.ear_twitch_side = if self.quick_rest {
                1
            } else {
                if self.rng.next(2) == 0 { 1 } else { -1 }
            };
        }
        if self.ear_twitch_timer >= self.ear_twitch_next {
            let tu: f64 = Ease::limit((self.ear_twitch_timer - self.ear_twitch_next) / 0.26);

            let flick: f64 = Ease::pulse(tu, 0.42, 0.42);

            if self.ear_twitch_side > 0 {
                twitch_l = flick;
            } else {
                twitch_r = flick;
            }
        }
        // Dynamic hunter pupil dilation: expands into glossy boba orbs when pouncing/swatting/hunting,
        // subtly relaxes into vertical almond when peacefully sitting or drowsy.
        // Toy synergy: Laser/Mouse triggers peak hunter alertness; Fish triggers bright foodie sparkle;
        // Yarn/Feather triggers playful wide-eyed curiosity.
        let prey_toy: bool =
            self.active_toy == CursorToys::LASER || self.active_toy == CursorToys::MOUSE;

        let fish_toy: bool = self.active_toy == CursorToys::FISH;

        let play_toy: bool =
            self.active_toy == CursorToys::YARN || self.active_toy == CursorToys::FEATHER;

        let pace: f64 = Ease::ramp(self.path.screen_speed, 15.0, 240.0);

        let excited: f64 = Ease::limit(
            pace * 0.45
                + (if self.paw != 0 { 0.85 } else { 0.0 })
                + (if self.calling >= 0.0 { 0.7 } else { 0.0 })
                + (if self.hold > 0.0 { 0.75 } else { 0.0 })
                + (if self.action == "purr360" { 0.95 } else { 0.0 })
                + (if self.action == "knead" { 0.78 } else { 0.0 })
                + (if self.action == "wash" { 0.62 } else { 0.0 })
                + ((if self.action == "pounce" { 1 } else { 0 }) as f64)
                + (if self.action == "peekBug" { 0.95 } else { 0.0 })
                + ((if self.action == "startle" { 1 } else { 0 }) as f64)
                + (if prey_toy {
                    0.26
                } else {
                    if play_toy {
                        0.16
                    } else {
                        if fish_toy { 0.22 } else { 0.0 }
                    }
                }),
        );

        let mut want_pupil: f64 = if self.action == "pounce"
            || self.action == "startle"
            || self.action == "peekBug"
            || self.paw != 0
        {
            0.95
        } else {
            if self.action == "run" || self.hold > 0.0 {
                0.65
            } else {
                if self.action == "sit" && self.rest > 3.5 || self.action == "lieDown" {
                    if prey_toy { 0.0 } else { -0.35 }
                } else {
                    pace * 0.55 - 0.12
                        + (if prey_toy {
                            0.36
                        } else {
                            if play_toy {
                                0.22
                            } else {
                                if fish_toy { 0.18 } else { 0.0 }
                            }
                        })
                }
            }
        };

        want_pupil = Ease::bound(want_pupil, -0.45, 1.0);
        self.pupil_smooth = Ease::mix(
            self.pupil_smooth,
            want_pupil,
            Ease::follow(
                if want_pupil > self.pupil_smooth {
                    11.0
                } else {
                    4.2
                },
                dt,
            ),
        );
        if p.pupil == 0.0 {
            p.pupil = self.pupil_smooth;
        } else {
            p.pupil = f64::max(p.pupil, self.pupil_smooth);
        }
        if !busy && self.action != "pet" {
            let sway: f64 = f64::sin(self.step * 2.1);

            let turn_ear: f64 = Ease::bound(self.path.turn_rate * 0.022, -0.12, 0.12);

            let toy_ear: f64 = if prey_toy {
                0.07
            } else {
                if play_toy { 0.04 } else { 0.0 }
            };

            p.ear_l +=
                0.04 * f64::sin(self.step * 3.4) + 0.14 * twitch_l + self.ear_spring + turn_ear;
            p.ear_r += 0.04 * f64::sin(self.step * 3.4 + 0.9) + 0.14 * twitch_r + self.ear_spring
                - turn_ear;
            p.spread_l +=
                0.09 * twitch_l + 0.05 * excited + f64::abs(self.ear_spring) * 0.45 + toy_ear;
            p.spread_r +=
                0.09 * twitch_r + 0.05 * excited + f64::abs(self.ear_spring) * 0.45 + toy_ear;
            if self.action == "idle" || self.action == "sit" {
                let tilt: f64 = Ease::bound(self.look * 0.28, -0.20, 0.20) + 0.05 * sway;

                p.look.z += tilt;
            }
            p.tilt_tip += 0.26 * f64::sin(self.step * 3.1)
                + 0.35 * excited * f64::sin(self.step * 5.8)
                + (if fish_toy {
                    0.22 * f64::sin(self.step * 4.6)
                } else {
                    0.0
                });
            p.spark = Ease::limit(
                p.spark
                    + excited * 0.85
                    + 0.25 * Ease::ramp(self.path.speed, 12.0, 180.0)
                    + (if fish_toy { 0.24 } else { 0.0 }),
            );
            p.smile = Ease::limit(
                p.smile
                    + 0.45
                    + 0.45 * excited
                    + (if self.action == "sit" { 0.28 } else { 0.0 })
                    + (if fish_toy { 0.22 } else { 0.0 }),
            );
            p.blush = Ease::limit(
                p.blush
                    + 0.20
                    + 0.62 * excited
                    + (if p.happy > 0.4 { 0.35 } else { 0.0 })
                    + (if fish_toy { 0.18 } else { 0.0 }),
            );
        } else {
            if self.action == "sleep" {
                p.blush = f64::max(p.blush, 0.34);
                p.smile = f64::max(p.smile, 0.38);
                if self.sleep_peek > 0.02 {
                    let pk: f64 = f64::sin(std::f64::consts::PI * self.sleep_peek);

                    p.open = f64::max(p.open, 0.28 * pk);
                    p.ear_l += 0.22 * pk;
                    p.spread_l += 0.18 * pk;
                }
            }
        }
    }
    pub fn step(&mut self, mut f: FrameInput) {
        let mut dt: f64 = Ease::bound(f.dt, 0.001, 0.06);

        let unit: f64 = if f.unit > 0.0 { f.unit } else { 1.0 };

        let pixels: V = V::new(f.x, 0.0, f.y);

        let point: V = Kitten::plane(pixels, unit);

        if !self.initialized || f.reset {
            self.reset(point, pixels, f.time);
            dt = 0.016;
        }
        self.step += dt;
        self.active_toy = if !f.fast_rest && f.toy_reaction {
            f.toy
        } else {
            CursorToys::DEFAULT
        };
        self.path.observe(point, f.time);
        self.direct(&mut f, pixels, point, dt);
        self.age += dt;
        if self.path.screen_speed < 12.0 {
            self.still_time += dt;
        } else {
            self.still_time = 0.0;
        }
        let target: Posture = self.base_pose(dt);

        let t: f64 = if self.blend > 0.0 {
            Ease::smooth(self.age / self.blend)
        } else {
            1.0
        };

        self.body = if t < 1.0 {
            Posture::mix(self.previous, target, t, -1.0)
        } else {
            target
        };
        let mut p: Posture = self.body;

        if self.action == "wake" {
            p.snooze *= Ease::ramp(self.age, 0.10, 0.0);
        }
        let clipped: bool = self.action == "roll"
            || self.action == "purr360"
            || self.action == "spinFall"
            || self.action == "pounce"
            || self.action == "sleep"
            || self.action == "lieDown"
            || self.action == "wake"
            || self.action == "wash"
            || self.action == "knead"
            || self.action == "earScratch"
            || self.action == "peekBug"
            || self.action == "pet"
            || self.action == "startle";

        let sway_weight: f64 = if clipped {
            0.0
        } else {
            if self.action == "sit" || self.action == "loading" {
                0.18
            } else {
                1.0
            }
        };

        self.path.sway(&mut p, dt, sway_weight);
        let mut aim_weight: f64 = if clipped || self.action == "loading" {
            0.0
        } else {
            if self.action == "sit" { 0.85 } else { 1.0 }
        };

        if self.paw != 0 {
            aim_weight = f64::max(aim_weight, 1.0);
        }
        self.aim(&mut p, dt, aim_weight);
        if self.paw != 0 {
            self.strike(&mut p, point, Ease::ramp(self.path.speed, 25.0, 160.0));
        }
        if self.calling >= 0.0 {
            Moves::call(&mut p, self.calling, self.volume);
        }
        if self.hold > 0.0 {
            Moves::carry(&mut p, self.held_time, Ease::smooth(self.hold));
        }
        self.enliven(&mut p, dt);
        let stationary: bool = self.action == "idle"
            || self.action == "sit"
            || self.action == "loading"
            || self.action == "pet";

        let lifted: bool = self.action == "roll"
            || self.action == "purr360"
            || self.action == "spinFall"
            || self.action == "pounce"
            || self.action == "sleep"
            || self.action == "lieDown"
            || self.action == "wake"
            || self.action == "wash"
            || self.action == "earScratch"
            || self.action == "peekBug"
            || self.action == "startle";

        self.feet.plant(
            &mut p, &self.path, dt, self.paw, stationary, lifted, self.hold,
        );
        p.yaw += self.path.yaw;
        self.pose = p;
        self.state = match self.action {
            "spinFall" | "purr360" | "roll" | "pounce" | "pet" | "startle" => self.action,
            _ if self.ball => "stretch",
            _ if self.paw == 1 => "pawLeft",
            _ if self.paw == 2 => "pawRight",
            _ if self.paw != 0 => "pawBoth",
            _ if self.calling >= 0.0 => "meow",
            _ => self.action,
        };
        self.x = self.path.center.x * unit;
        self.y = self.path.center.z * unit * Axes::BELOW;
    }
}
