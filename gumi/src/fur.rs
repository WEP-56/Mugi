use super::*;
impl Cat {
    pub const SIAMESE: i32 = 6;
    pub const FURS: [i32; 7] = [
        0x181622, 0xff9d49, 0xfffdf8, 0xfff1d8, 0xc8cfd8, 0xc0906b, 0xf5dfc0,
    ];
    pub const MARKS: [i32; 7] = [
        0x050505, 0xc15b27, 0x868a94, 0x322b37, 0x424855, 0x4d3027, 0x422d32,
    ];
    pub const IRISES: [i32; 7] = [
        0xffcc53, 0xffedaf, 0x55c8c5, 0xe6ba50, 0xc1df74, 0xcfde78, 0x5dcafa,
    ];
    pub const RIMS: [i32; 7] = [
        0x3d364b, 0xb4520f, 0x716f78, 0x844b32, 0x384354, 0x55301f, 0x825f55,
    ];
    pub fn rgb(c: i32) -> i32 {
        c | (-16777216)
    }
    pub fn blend(a: i32, b: i32, f: f64) -> i32 {
        let w: i32 = if f <= 0.0 {
            0
        } else {
            if f >= 1.0 {
                255
            } else {
                (255.0 * f + 0.5) as i32
            }
        };

        let iw: i32 = 255 - w;

        let r: i32 = ((a >> 16 & 255) * iw + (b >> 16 & 255) * w + 127) / 255;

        let g: i32 = ((a >> 8 & 255) * iw + (b >> 8 & 255) * w + 127) / 255;

        let v: i32 = ((a & 255) * iw + (b & 255) * w + 127) / 255;

        (-16777216) | (r << 16) | (g << 8) | v
    }
    pub fn palette(&mut self) {
        self.fur = Cat::rgb(Cat::FURS[self.coat as usize]);
        self.stripe = Cat::rgb(Cat::MARKS[self.coat as usize]);
        self.iris = Cat::rgb(Cat::IRISES[self.coat as usize]);
        self.seam = Cat::rgb(Cat::RIMS[self.coat as usize]);
        self.border = Cat::rgb(if self.coat == 2 {
            0x827c91
        } else {
            if self.coat == 3 {
                0x8b695b
            } else {
                if self.coat == Cat::SIAMESE {
                    0x896760
                } else {
                    0xf6f6f3
                }
            }
        });
        self.pupil = Cat::rgb(if self.coat == 0 {
            0x0d0b17
        } else {
            if self.coat == 1 {
                0x1d0d04
            } else {
                if self.coat == Cat::SIAMESE {
                    0x191422
                } else {
                    0x241f28
                }
            }
        });
        self.muzzle = Cat::rgb(if self.coat == 4 { 0xf3f4f5 } else { 0xffda9e });
        self.apricot = Cat::rgb(0xf48c45);
        self.peach = Cat::rgb(0xff918b);
        self.shade_lo = Cat::rgb(if self.coat == 0 {
            0x090810
        } else {
            if self.coat == 1 {
                0xc96228
            } else {
                if self.coat == 2 {
                    0xd7d6e6
                } else {
                    if self.coat == 3 {
                        0xd4b6a4
                    } else {
                        if self.coat == 4 {
                            0x8f9aad
                        } else {
                            if self.coat == 5 { 0x8d6347 } else { 0xc7a387 }
                        }
                    }
                }
            }
        });
        self.shade_hi = Cat::rgb(if self.coat == 0 {
            0x3a3552
        } else {
            if self.coat == 2 { 0xffffff } else { 0xfff9ee }
        });
        self.lid = if self.coat == 0 {
            self.iris
        } else {
            if self.coat == Cat::SIAMESE {
                Cat::rgb(0xa5dbfd)
            } else {
                Cat::rgb(0x36222b)
            }
        };
        self.velvet_hi_k = if self.coat == 0 {
            0.46
        } else {
            if self.coat == 2 { 0.0 } else { 0.22 }
        };
        self.velvet_lo_k = if self.coat == 0 {
            0.18
        } else {
            if self.coat == 2 { 0.30 } else { 0.24 }
        };
        self.eye_size = 5.32 + 0.25 * self.p.spark;
        self.eye_rsq = self.eye_size * self.eye_size;
        self.inv_eye_r = 1.0 / self.eye_size;
        self.eye_open = Ease::bound(self.p.open * (1.0 - 0.65 * self.p.happy), 0.14, 1.1);
        self.inv_eye_open = 1.0 / self.eye_open;
        let p_val: f64 = Ease::bound(self.p.pupil, -0.6, 1.0);

        let pr: f64 = self.eye_size - 1.54 + 0.64 * p_val;

        self.pupil_rsq = pr * pr;
        let narrow: f64 = 1.0 + 0.22 * f64::max(0.0, -p_val);

        self.u_narrow_sq = narrow * narrow;
        self.glint_sq = (1.46 + 0.24 * f64::max(0.0, p_val)) * self.eye_open;
        self.glint2_sq = 0.38 * self.eye_open;
        let turn: f64 = self.p.gaze_x * 0.12;

        let eye_y: f64 = 1.94 + Ease::bound(self.p.gaze_y, -1.0, 1.0) * 1.43;

        let h: f64 = f64::sqrt(1.0 - eye_y * eye_y / 256.0);

        self.left_eye = V::new(
            20.8 * h * f64::sin(0.485 + turn),
            eye_y,
            17.2 * h * f64::cos(0.485 + turn),
        );
        self.right_eye = V::new(
            20.8 * h * f64::sin(turn - 0.485),
            eye_y,
            17.2 * h * f64::cos(turn - 0.485),
        );
        // Hoist per-frame body & head frame invariants out of the per-pixel loop!
        self.brow = self.body.transform(self.back);
        self.body_fwd = self.body.transform(self.forward);
        self.body_acr = self.body.transform(self.across);
        self.inv_len = 1.0 / self.length;
        self.inv_head = 1.0 / self.head_size;
        let yang: f64 = self.beat * 2.6;

        self.yarn_ca = f64::cos(yang);
        self.yarn_sa = f64::sin(yang);
        self.inv_yarn_r = 1.0 / f64::max(1.0, self.yarn_radius);
        for j in 0..=Cat::SEGMENTS {
            if self.coat == 0 || self.coat == 2 {
                self.tail_base[j as usize] = self.fur;
            } else {
                let f: f64 = (j as f64) / ((Cat::SEGMENTS) as f64);

                if self.coat == Cat::SIAMESE {
                    self.tail_base[j as usize] =
                        Cat::blend(Cat::rgb(0x916650), self.stripe, Ease::ramp(f, 0.0, 0.56));
                } else {
                    if self.coat == 3 {
                        let tc: i32 = Cat::blend(self.fur, self.apricot, Ease::ramp(f, 0.14, 0.36));

                        self.tail_base[j as usize] =
                            Cat::blend(tc, self.stripe, Ease::ramp(f, 0.54, 0.78));
                    } else {
                        self.tail_base[j as usize] =
                            if f > 0.855 || Ease::fraction(f * 4.6 + 0.11) < 0.33 {
                                self.stripe
                            } else {
                                self.fur
                            };
                    }
                }
            }
        }
        for leg in 0..4 {
            self.leg_sole[leg as usize] = -self.paw_axes[leg as usize].up.z;
        }
    }
    pub fn velvet(&self, color: i32, shade: f64) -> i32 {
        if shade > 0.0 {
            return if self.velvet_hi_k == 0.0 {
                color
            } else {
                Cat::blend(color, self.shade_hi, shade * self.velvet_hi_k)
            };
        }
        Cat::blend(color, self.shade_lo, -shade * self.velvet_lo_k)
    }
    pub fn calico_body(&self, rx: f64, ry: f64, rz: f64) -> i32 {
        let u: f64 =
            (rx * self.body_fwd.x + ry * self.body_fwd.y + rz * self.body_fwd.z) * self.inv_len;

        let high: f64 = rx * self.brow.x + ry * self.brow.y + rz * self.brow.z;

        let side: f64 = rx * self.body_acr.x + ry * self.body_acr.y + rz * self.body_acr.z;

        let wave: f64 = 0.05 * f64::sin(side * 0.22) + 0.04 * f64::cos(high * 0.25);

        let back_clip: f64 = Ease::ramp(high, -5.5, 4.5);

        let du1: f64 = u - 0.66 + wave;
        let dh1: f64 = high - 7.5;
        let ds1: f64 = side - 5.5;

        let g1: f64 =
            du1 * du1 * (1.0 / 0.18) + dh1 * dh1 * (1.0 / 210.0) + ds1 * ds1 * (1.0 / 260.0);

        let mut ginger: f64 = back_clip * Ease::ramp(g1, 1.42, 0.54);

        let du2: f64 = u - 0.10;
        let dh2: f64 = high - 2.5;
        let ds2: f64 = side - 9.0;

        let g2: f64 =
            du2 * du2 * (1.0 / 0.09) + dh2 * dh2 * (1.0 / 115.0) + ds2 * ds2 * (1.0 / 135.0);

        let g2v: f64 = Ease::ramp(high, -6.0, 2.5) * Ease::ramp(g2, 1.30, 0.48);

        if g2v > ginger {
            ginger = g2v;
        }
        let du3: f64 = u - 0.18 - wave;
        let dh3: f64 = high - 8.0;
        let ds3: f64 = side + 5.0;

        let c1: f64 =
            du3 * du3 * (1.0 / 0.19) + dh3 * dh3 * (1.0 / 215.0) + ds3 * ds3 * (1.0 / 260.0);

        let charcoal: f64 = back_clip * Ease::ramp(c1, 1.42, 0.54);

        let col: i32 = if ginger > 0.0 {
            Cat::blend(self.fur, self.apricot, ginger)
        } else {
            self.fur
        };

        if charcoal > 0.0 {
            Cat::blend(col, self.stripe, charcoal)
        } else {
            col
        }
    }
    pub fn trunk_coat(&self, qx: f64, qy: f64, qz: f64) -> i32 {
        if self.coat == 0 || self.coat == 2 {
            return self.fur;
        }
        let rx: f64 = qx - self.hips.x;
        let ry: f64 = qy - self.hips.y;
        let rz: f64 = qz - self.hips.z;

        if self.coat == 3 {
            return self.calico_body(rx, ry, rz);
        }
        let u: f64 =
            (rx * self.body_fwd.x + ry * self.body_fwd.y + rz * self.body_fwd.z) * self.inv_len;

        let high: f64 = rx * self.brow.x + ry * self.brow.y + rz * self.brow.z;

        if self.coat == Cat::SIAMESE {
            let saddle: f64 = Ease::ramp(high, -6.0, 16.0) * Ease::ramp(u, 1.2, -0.3);

            return if saddle > 0.0 {
                Cat::blend(self.fur, Cat::rgb(0xc99f77), saddle * 0.68)
            } else {
                self.fur
            };
        }
        if u > 1.08 {
            return self.fur;
        }
        if self.coat == 4 && u < 0.47 {
            let side: f64 = rx * self.body_acr.x + ry * self.body_acr.y + rz * self.body_acr.z;

            if f64::abs(side) > 8.0 {
                let whorl: f64 = (u - 0.03) * self.length;

                let r: f64 = whorl * whorl + (high - 1.0) * (high - 1.0);

                if r < 143.0 {
                    return if r < 19.0 || (r > 58.0 && r < 126.0) {
                        self.stripe
                    } else {
                        self.fur
                    };
                }
            }
        }
        if self.coat == 1 {
            if u <= -0.17 || u >= 0.94 || high <= -1.5 {
                return self.fur;
            }
            let s: f64 = (u + 0.16) * 4.25 + 0.06 * f64::sin(high * 0.36 + u * 5.0);

            let t: f64 = Ease::limit((high + 1.5) * (1.0 / 15.0));

            return if f64::abs(s - f64::round_ties_even(s)) < 0.18 * f64::sqrt(t) {
                self.stripe
            } else {
                self.fur
            };
        }
        if high <= -5.0 {
            return self.fur;
        }
        let mark: f64 =
            u * ((if self.coat == 4 { 3 } else { 4 }) as f64) + 0.09 * f64::sin(high * 0.25);

        if f64::abs(mark - f64::round_ties_even(mark))
            < 0.038 + 0.16 * Ease::limit((high + 5.0) * (1.0 / 16.0))
        {
            self.stripe
        } else {
            self.fur
        }
    }
    pub fn yarn_pigment(&self, qx: f64, qy: f64, qz: f64, shade: f64) -> i32 {
        let rx0: f64 = (qx - self.yarn_pos.x) * self.inv_yarn_r;
        let ry0: f64 = (qy - self.yarn_pos.y) * self.inv_yarn_r;
        let rz0: f64 = (qz - self.yarn_pos.z) * self.inv_yarn_r;

        let lx: f64 = rx0 * self.body.side.x + ry0 * self.body.side.y + rz0 * self.body.side.z;

        let ly: f64 = rx0 * self.body.up.x + ry0 * self.body.up.y + rz0 * self.body.up.z;

        let lz: f64 = rx0 * self.body.nose.x + ry0 * self.body.nose.y + rz0 * self.body.nose.z;

        let ry: f64 = ly * self.yarn_ca - lz * self.yarn_sa;
        let rz: f64 = ly * self.yarn_sa + lz * self.yarn_ca;

        let g1: f64 = f64::abs(f64::sin((lx * 0.86 + ry * 0.50) * 13.5));

        let g2: f64 = f64::abs(f64::sin((ry * 0.82 - rz * 0.57) * 12.0 + 0.7));

        let g3: f64 = f64::abs(f64::sin((rz * 0.78 + lx * 0.62) * 11.5 + 1.4));

        let groove: f64 = if g1 < g2 {
            if g1 < g3 { g1 } else { g3 }
        } else {
            if g2 < g3 { g2 } else { g3 }
        };

        let pink: i32 = Cat::rgb(0xff69b4);
        let deep: i32 = Cat::rgb(0xbe2d59);
        let hi: i32 = Cat::rgb(0xffd6e6);

        let mut col: i32 = Cat::blend(deep, pink, Ease::ramp(groove, 0.10, 0.38));

        if shade > 0.0 {
            col = Cat::blend(col, hi, shade * 0.52);
        } else {
            col = Cat::blend(col, deep, -shade * 0.38);
        }
        col
    }
    pub fn pigment(&self, qx: f64, qy: f64, qz: f64, id: i32, shade: f64) -> i32 {
        if id == Cat::TRUNK {
            return self.velvet(self.trunk_coat(qx, qy, qz), shade);
        }
        if id >= Cat::TAIL {
            return self.velvet(self.tail_base[(id - Cat::TAIL) as usize], shade);
        }
        if id == Cat::SKULL {
            let dx: f64 = qx - self.head.x;
            let dy: f64 = qy - self.head.y;
            let dz: f64 = qz - self.head.z;

            let tx: f64 = (dx * self.face.side.x + dy * self.face.side.y + dz * self.face.side.z)
                * self.inv_head;

            let ty: f64 =
                (dx * self.face.up.x + dy * self.face.up.y + dz * self.face.up.z) * self.inv_head;

            let tz: f64 = (dx * self.face.nose.x + dy * self.face.nose.y + dz * self.face.nose.z)
                * self.inv_head;

            return self.mask(tx, ty, tz, shade);
        }
        if id == Cat::EAR {
            let dx: f64 = qx - self.head.x;
            let dy: f64 = qy - self.head.y;
            let dz: f64 = qz - self.head.z;

            let tx: f64 = (dx * self.face.side.x + dy * self.face.side.y + dz * self.face.side.z)
                * self.inv_head;

            let ty: f64 =
                (dx * self.face.up.x + dy * self.face.up.y + dz * self.face.up.z) * self.inv_head;

            let tz: f64 = (dx * self.face.nose.x + dy * self.face.nose.y + dz * self.face.nose.z)
                * self.inv_head;

            let mut base_color: i32 = if self.coat == 3 {
                if tx < 0.0 { self.stripe } else { self.apricot }
            } else {
                self.fur
            };

            if self.coat == Cat::SIAMESE {
                base_color = Cat::blend(self.fur, self.stripe, Ease::ramp(ty, 7.0, 19.0));
            }
            if ty > 16.0 && ty < 28.5 && tz > 1.7 {
                let ax: f64 = f64::abs(tx) - 12.4;

                if f64::abs(ax) < (28.6 - ty) * 0.34
                    && ax * ax + (ty - 20.0) * (ty - 20.0) * 0.23 < 13.0
                {
                    return Cat::blend(
                        base_color,
                        self.peach,
                        if self.coat == 0 { 0.7 } else { 0.64 },
                    );
                }
            }
            return self.velvet(base_color, shade);
        }
        if id == Cat::YARN {
            return self.yarn_pigment(qx, qy, qz, shade);
        }
        // Leg / Tip
        let leg: i32 = (id - Cat::LEG) & 3;

        let mut lcol: i32 = self.fur;

        let m: V = self.mounts[leg as usize];
        let pw: V = self.paws[leg as usize];

        let mdx: f64 = qx - m.x;
        let mdy: f64 = qy - m.y;
        let mdz: f64 = qz - m.z;

        let m_sq: f64 = mdx * mdx + mdy * mdy + mdz * mdz;

        let root_blend: f64 = if m_sq >= 225.0 {
            0.0
        } else {
            if m_sq <= 25.0 {
                1.0
            } else {
                Ease::ramp(f64::sqrt(m_sq), 15.0, 5.0)
            }
        };

        if self.coat == Cat::SIAMESE {
            let pdx: f64 = qx - pw.x;
            let pdy: f64 = qy - pw.y;
            let pdz: f64 = qz - pw.z;

            let along: f64 = f64::sqrt(pdx * pdx + pdy * pdy + pdz * pdz);

            let w: f64 = Ease::ramp(along, if leg < 2 { 16.5 } else { 18.8 }, 7.0);

            let top_fur: i32 = if root_blend > 0.0 {
                Cat::blend(self.fur, self.trunk_coat(qx, qy, qz), root_blend)
            } else {
                self.fur
            };

            lcol = Cat::blend(
                Cat::blend(top_fur, Cat::rgb(0xa87e64), Ease::ramp(along, 23.0, 11.0)),
                self.stripe,
                w,
            );
        } else {
            if self.coat == 3 {
                if root_blend > 0.0 {
                    lcol = Cat::blend(
                        self.fur,
                        self.calico_body(qx - self.hips.x, qy - self.hips.y, qz - self.hips.z),
                        root_blend,
                    );
                }
            } else {
                if self.coat == 1 {
                    if root_blend > 0.0 {
                        lcol = Cat::blend(self.fur, self.trunk_coat(qx, qy, qz), root_blend * 0.85);
                    }
                    if leg >= 2 {
                        let t: f64 = (qx - pw.x) * self.body.up.x
                            + (qy - pw.y) * self.body.up.y
                            + (qz - pw.z) * self.body.up.z;

                        if t > 5.0
                            && t < 16.0
                            && f64::abs(t - 11.0) > 2.0
                            && f64::abs(t - 11.0) < 3.25
                            && f64::abs(
                                mdx * self.body.side.x
                                    + mdy * self.body.side.y
                                    + mdz * self.body.side.z,
                            ) > 4.5
                        {
                            lcol = self.stripe;
                        }
                    }
                } else {
                    if self.coat >= 4 {
                        if root_blend > 0.0 {
                            lcol = Cat::blend(
                                self.fur,
                                self.trunk_coat(qx, qy, qz),
                                root_blend * 0.85,
                            );
                        }
                        let pdx: f64 = qx - pw.x;
                        let pdy: f64 = qy - pw.y;
                        let pdz: f64 = qz - pw.z;

                        let d: f64 = pdx * pdx + pdy * pdy + pdz * pdz;

                        if d < 105.0 && leg < 2 {
                            lcol = self.muzzle;
                        } else {
                            if (d > 70.0 && d < 108.0) || (d > 167.0 && d < 220.0) {
                                lcol = self.stripe;
                            }
                        }
                    }
                }
            }
        }
        if id >= Cat::TIP {
            let sole: f64 = self.leg_sole[leg as usize];

            if sole > 0.12 {
                let pc: V = self.paw_centers[leg as usize];

                let pa: Axes = self.paw_axes[leg as usize];

                let px: f64 = qx - pc.x;
                let py: f64 = qy - pc.y;
                let pz: f64 = qz - pc.z;

                let ly: f64 = (px * pa.up.x + py * pa.up.y + pz * pa.up.z) * (1.0 / 1.055);

                if ly < -0.9 {
                    let lx: f64 =
                        (px * pa.side.x + py * pa.side.y + pz * pa.side.z) * (1.0 / 1.055);

                    let lz: f64 =
                        (px * pa.nose.x + py * pa.nose.y + pz * pa.nose.z) * (1.0 / 1.055);

                    let main_pad: f64 =
                        lx * lx * (1.0 / 5.2) + (lz + 0.5) * (lz + 0.5) * (1.0 / 4.2);

                    let toe_c: f64 =
                        lx * lx * (1.0 / 1.45) + (lz - 3.3) * (lz - 3.3) * (1.0 / 1.65);

                    let toe_l: f64 = (lx - 2.3) * (lx - 2.3) * (1.0 / 1.35)
                        + (lz - 2.2) * (lz - 2.2) * (1.0 / 1.55);

                    let toe_r: f64 = (lx + 2.3) * (lx + 2.3) * (1.0 / 1.35)
                        + (lz - 2.2) * (lz - 2.2) * (1.0 / 1.55);

                    if main_pad < 1.0 || toe_c < 1.0 || toe_l < 1.0 || toe_r < 1.0 {
                        let pad: i32 = if self.coat == 0 {
                            Cat::rgb(0x664e5f)
                        } else {
                            if self.coat == Cat::SIAMESE {
                                Cat::rgb(0x7c4e53)
                            } else {
                                Cat::rgb(0xff9ea7)
                            }
                        };

                        return Cat::blend(
                            self.velvet(lcol, shade),
                            pad,
                            Ease::ramp(sole, 0.12, 0.45),
                        );
                    }
                }
            }
        }
        self.velvet(lcol, shade)
    }
    pub fn markings(&self, tx: f64, ty: f64, tz: f64) -> i32 {
        let x: f64 = f64::abs(tx);

        if self.coat == Cat::SIAMESE {
            if tz <= 1.0 {
                return self.fur;
            }
            let eye: f64 =
                (x - 7.3) * (x - 7.3) * (1.0 / 110.0) + (ty + 0.25) * (ty + 0.25) * (1.0 / 84.0);

            let nose: f64 = x * x * (1.0 / 142.0) + (ty + 5.0) * (ty + 5.0) * (1.0 / 114.0);

            let mask: f64 = if eye < nose { eye } else { nose };

            let depth: f64 = Ease::ramp(tz, 1.0, 10.0);

            let warm: i32 = Cat::blend(
                self.fur,
                Cat::rgb(0xb48667),
                depth * Ease::ramp(mask, 2.35, 0.72),
            );

            return Cat::blend(warm, self.stripe, depth * Ease::ramp(mask, 1.64, 0.36));
        }
        if self.coat == 2 && tz > 0.0 && ty > 0.0 {
            let u: f64 = x * (1.0 / 7.6);

            if u < 1.0 {
                let v: f64 = (0.75 * tz - 0.661 * ty) * 1.25;

                if v >= -1.8 - 5.9 * f64::sqrt(4.0 * u * (1.0 - u))
                    && v <= 9.2 - 11.0 * u * f64::sqrt(u)
                {
                    return self.stripe;
                }
            }
        }
        if self.coat == 3 {
            let w: f64 = 1.4 * f64::sin(0.18 * tz);

            let dx_c: f64 = tx + 11.5 - w;
            let dy_c: f64 = ty - 10.2;
            let dz_c: f64 = tz + 1.5;

            let d_char: f64 = dx_c * dx_c * (1.0 / 185.0)
                + dy_c * dy_c * (1.0 / 115.0)
                + dz_c * dz_c * (1.0 / 320.0);

            let dx_g: f64 = tx - 11.8 - w;
            let dy_g: f64 = ty - 9.6;
            let dz_g: f64 = tz + 0.5;

            let d_ging: f64 = dx_g * dx_g * (1.0 / 195.0)
                + dy_g * dy_g * (1.0 / 125.0)
                + dz_g * dz_g * (1.0 / 320.0);

            let k_char: f64 = Ease::ramp(d_char, 1.28, 0.62) * Ease::ramp(tx, 1.5, -3.0);

            let k_ging: f64 = Ease::ramp(d_ging, 1.28, 0.62) * Ease::ramp(tx, -1.5, 3.0);

            let col: i32 = if k_ging > 0.0 {
                Cat::blend(self.fur, self.apricot, k_ging)
            } else {
                self.fur
            };

            return if k_char > 0.0 {
                Cat::blend(col, self.stripe, k_char)
            } else {
                col
            };
        }
        if (self.coat == 1 || self.coat >= 4) && tz > 5.6 {
            if self.coat >= 4
                && ty < -2.4
                && tx * tx * (1.0 / 72.4) + (ty + 7.2) * (ty + 7.2) * (1.0 / 16.6) < 1.0
            {
                return self.muzzle;
            }
            if ty > 4.8
                && (x < 0.17 * (ty - 4.0) || f64::abs(x - 3.68 - 0.2 * ty) < 0.17 * (ty - 5.6))
            {
                return self.stripe;
            }
            if x > 12.8 && x < 20.0 && f64::abs(f64::abs(ty + 0.18 * (x - 12.8) + 2.4) - 2.0) < 1.04
            {
                return self.stripe;
            }
        }
        self.fur
    }
    pub fn mask(&self, tx: f64, ty: f64, tz: f64, shade: f64) -> i32 {
        let base_color: i32 = self.velvet(self.markings(tx, ty, tz), shade);

        if tz < 4.5 {
            return base_color;
        }
        let ax: f64 = f64::abs(tx);

        let eye: V = if tx > 0.0 {
            self.left_eye
        } else {
            self.right_eye
        };

        let u: f64 = (tx - eye.x) * 1.035;
        let v: f64 = ty - eye.y;

        let r_lim: f64 = self.eye_size + 1.0;

        if f64::abs(u) < r_lim && f64::abs(v) < r_lim {
            if self.p.dizzy > 0.12 {
                let d2: f64 = u * u + v * v;

                if d2 < self.eye_rsq {
                    let d: f64 = f64::sqrt(d2);

                    if f64::cos(f64::atan2(v, u) - d * 3.05 + self.p.phase * Ease::TAU) > 0.05 {
                        return self.lid;
                    }
                }
            } else {
                if self.p.open < 0.19 || self.p.happy > 0.67 {
                    if f64::abs(u) < self.eye_size * 0.96 {
                        let k: f64 = (if self.p.happy > 0.5 { 1 } else { -1 }) as f64;

                        let arc: f64 = (1.15 - 2.1 * u * u / self.eye_rsq) * k;

                        if f64::abs(v - arc) < 1.03 {
                            return self.lid;
                        }
                    }
                } else {
                    let y: f64 = v * self.inv_eye_open;

                    let d: f64 = u * u + y * y;

                    if d < self.eye_rsq {
                        let glow: f64 = (u + 1.32) * (u + 1.32) + (v - 1.6) * (v - 1.6);

                        if glow < self.glint_sq
                            || (u - 1.37) * (u - 1.37) + (v + 0.98) * (v + 0.98) < self.glint2_sq
                        {
                            return Cat::rgb(0xfffefc);
                        }
                        if u * u * self.u_narrow_sq + y * y >= self.pupil_rsq {
                            return Cat::blend(
                                self.iris,
                                Cat::rgb(0xfff7d7),
                                Ease::limit(-v * self.inv_eye_r) * 0.58,
                            );
                        }
                        return self.pupil;
                    }
                }
            }
        }
        if self.p.mouth > 0.08 && ax < 6.0 && ty < -2.0 {
            let y: f64 = (ty + 6.75) / self.p.mouth;

            let m: f64 = tx * tx * (1.0 / 19.0) + y * y * (1.0 / 16.0);

            if m < 1.0 {
                if y > 1.55 && f64::abs(ax - 2.25) < 0.58 * (y - 1.55) {
                    return Cat::rgb(0xfff6e6);
                }
                return if y < -0.35 + 0.12 * tx * tx {
                    self.peach
                } else {
                    Cat::rgb(if self.coat == 0 { 0xa32a38 } else { 0x7c3235 })
                };
            }
        }
        if ty < -0.8 && ty > -9.0 && ax > 7.7 {
            let d: f64 = (ax - 12.65) * (ax - 12.65) * (1.0 / 17.0)
                + (ty + 4.15) * (ty + 4.15) * (1.0 / 4.5);

            if d < 1.0 {
                return Cat::blend(
                    base_color,
                    Cat::rgb(0xff8c92),
                    (0.36 + 0.46 * self.p.blush) * (1.0 - d * d),
                );
            }
        }
        if ax < 3.5 && ty < -1.5 && ty > -6.7 {
            if ty > -3.95 && ty < -1.96 && ax < (ty + 4.08) * 0.94 && ax < 1.65 {
                return if self.coat == 0 || self.coat == Cat::SIAMESE {
                    Cat::rgb(0xfca6a1)
                } else {
                    Cat::rgb(0xae625f)
                };
            }
            if self.p.mouth < 0.13
                && f64::abs(ty + 4.1 + self.p.smile * 0.58 - 0.44 * (ax - 1.5) * (ax - 1.5)) < 0.48
                && ax < 2.94
            {
                return if self.coat == 0 || self.coat == Cat::SIAMESE {
                    Cat::rgb(0xf7b6a4)
                } else {
                    Cat::rgb(0x673f39)
                };
            }
        }
        base_color
    }
}
