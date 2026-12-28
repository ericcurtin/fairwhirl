// SPDX-License-Identifier: Apache-2.0
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// How the ball leaves the club. Everything downstream depends only on this.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    /// m/s
    pub speed: f64,
    /// Degrees above level.
    pub angle: f64,
    /// Degrees right of the aim line.
    pub direction: f64,
    /// Total spin, rpm. Less than none is a ball that rolls forward from the start.
    pub spin: f64,
    /// Degrees the spin axis tips to the right. Positive curves right.
    pub axis: f64,
}

impl Launch {
    /// False for anything a golf ball cannot do, including NaN.
    pub fn plausible(&self) -> bool {
        let r = |v: f64, lo: f64, hi: f64| v.is_finite() && v >= lo && v <= hi;
        r(self.speed, 0.0, 105.0)
            && r(self.angle, -20.0, 80.0)
            && r(self.direction, -60.0, 60.0)
            && r(self.spin, -5000.0, 15_000.0)
            && r(self.axis, -90.0, 90.0)
    }
    /// Start velocity (m/s) and spin (rad/s) for an aim heading.
    /// Heading 0 looks along -z, and grows clockwise seen from above.
    pub fn vectors(&self, heading: f64) -> (DVec3, DVec3) {
        let h = heading + self.direction.to_radians();
        let flat = DVec3::new(libm::sin(h), 0.0, -libm::cos(h));
        let right = DVec3::new(libm::cos(h), 0.0, libm::sin(h));
        let a = self.angle.to_radians();
        let vel = (flat * libm::cos(a) + DVec3::Y * libm::sin(a)) * self.speed;
        let up = right.cross(vel.normalize_or(flat));
        let t = self.axis.to_radians();
        let spin = (right * libm::cos(t) - up * libm::sin(t)) * self.spin * crate::units::RPM;
        (vel, spin)
    }
    pub fn backspin(&self) -> f64 {
        self.spin * libm::cos(self.axis.to_radians())
    }
    pub fn sidespin(&self) -> f64 {
        self.spin * libm::sin(self.axis.to_radians())
    }
    /// Total spin and axis from back and side spin.
    pub fn spin_from_parts(back: f64, side: f64) -> (f64, f64) {
        let total = libm::hypot(back, side);
        let axis = if total > 0.0 { libm::atan2(side, back.abs().max(1e-9)).to_degrees() } else { 0.0 };
        (total, axis)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_zero_flies_to_minus_z() {
        let l = Launch { speed: 50.0, angle: 10.0, spin: 3000.0, ..Default::default() };
        let (v, w) = l.vectors(0.0);
        assert!(v.z < -40.0 && v.x.abs() < 1e-9 && v.y > 0.0);
        assert!(w.cross(v).y > 0.0, "backspin lifts");
        let (v, w) = Launch { axis: 20.0, ..l }.vectors(0.0);
        assert!(w.cross(v).x > 0.0, "positive axis curves right");
    }

    #[test]
    fn spin_parts_round_trip() {
        let l = Launch { spin: 4000.0, axis: -12.0, ..Default::default() };
        let (s, a) = Launch::spin_from_parts(l.backspin(), l.sidespin());
        assert!((s - 4000.0).abs() < 1e-6 && (a + 12.0).abs() < 1e-6);
    }

    #[test]
    fn nonsense_is_refused() {
        assert!(!Launch { speed: f64::NAN, ..Default::default() }.plausible());
        assert!(!Launch { speed: 300.0, ..Default::default() }.plausible());
        assert!(Launch { speed: 70.0, angle: 11.0, ..Default::default() }.plausible());
    }
}
