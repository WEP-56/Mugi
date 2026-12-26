use super::*;
impl Cat {
    pub const WIDTH: i32 = 210;
    pub const HEIGHT: i32 = 198;
    pub const X0: i32 = 105;
    pub const Y0: i32 = 139;
    pub fn round(&mut self, center: V, size: f64, part: i32) {
        let y: f64 = center.dot(Axes::CAMERA.up) - self.p.offset.y;

        if y < size - 0.3 && part < Cat::TAIL {
            let fraction: f64 = Ease::bound(y / size, 0.24, 1.0);

            let r: f64 = size * f64::powf(fraction, 0.26);

            self.oval(center, Axes::CAMERA, r, size * fraction, r, part);
        } else {
            self.ball(center, size as f32, part);
        }
    }
    // Intersect camera rays with an oriented ellipsoid. Precompute the
    // quadratic coefficients once per joint and keep only the nearest sample.
    pub fn oval(&mut self, center: V, axes: Axes, a: f64, b: f64, c: f64, part: i32) {
        let ia: f64 = 1.0 / a;
        let ib: f64 = 1.0 / b;
        let ic: f64 = 1.0 / c;

        let u: V = axes.side * ia;
        let v: V = axes.up * ib;
        let q: V = axes.nose * ic;

        let xx: f32 = (u.x * u.x + v.x * v.x + q.x * q.x) as f32;

        let yy: f32 = (u.y * u.y + v.y * v.y + q.y * q.y) as f32;

        let zz: f32 = (u.z * u.z + v.z * v.z + q.z * q.z) as f32;

        let izz: f32 = 1.0 / zz;

        let xy: f32 = (u.x * u.y + v.x * v.y + q.x * q.y) as f32;

        let xz: f32 = (u.x * u.z + v.x * v.z + q.x * q.z) as f32;

        let yz: f32 = (u.y * u.z + v.y * v.z + q.y * q.z) as f32;

        self.span(
            center,
            (f64::max(a, f64::max(b, c))) as f32,
            part,
            xx - xz * xz * izz,
            yy - yz * yz * izz,
            2.0 * (xy - xz * yz * izz),
            -xz * izz,
            -yz * izz,
            izz,
        );
    }
    pub fn ball(&mut self, center: V, size: f32, part: i32) {
        let k: f32 = size * size;

        self.span(center, size, part, 1.0 / k, 1.0 / k, 0.0, 0.0, 0.0, k);
    }
    pub fn crease_weight_fast(i: u8, j: u8, dz: f32) -> f64 {
        if (j as i32) == 0
            || (i as i32) == (j as i32)
            || (j as i32) == Cat::EAR
            || (i as i32) == Cat::EAR
            || ((i as i32) >= Cat::TAIL && (j as i32) >= Cat::TAIL)
        {
            return 0.0;
        }
        if (i as i32) >= Cat::LEG
            && (i as i32) < Cat::TAIL
            && (j as i32) >= Cat::LEG
            && (j as i32) < Cat::TAIL
            && (((i as i32) - Cat::LEG) & 3) == (((j as i32) - Cat::LEG) & 3)
        {
            return 0.0;
        }
        if (i as i32) == Cat::YARN || (j as i32) == Cat::YARN {
            return Ease::ramp(dz as f64, 1.8, 4.6) * 0.88;
        }
        if (i as i32) >= Cat::LEG && (i as i32) < Cat::TIP && (j as i32) == Cat::TRUNK {
            return Ease::ramp(dz as f64, 11.5, 16.5) * 0.62;
        }
        if (i as i32) >= Cat::TIP && (i as i32) < Cat::TAIL && (j as i32) == Cat::TRUNK {
            return Ease::ramp(dz as f64, 8.5, 13.0) * 0.75;
        }
        Ease::ramp(dz as f64, 4.2, 7.2) * 0.88
    }
}
