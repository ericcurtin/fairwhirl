// SPDX-License-Identifier: Apache-2.0
//! Ball flight, bounce and roll on a fixed step.
//!
//! Drag and lift are fitted to TrackMan's published PGA and LPGA tour averages
//! (ball speed, launch angle, spin, carry, height, landing angle per club), see
//! <https://www.trackman.com/blog/golf/introducing-updated-tour-averages>.
//! The bounce follows A. R. Penner, "The run of a golf ball", Canadian Journal
//! of Physics 80 (2002). Cup capture follows B. W. Holmes, "Putting: how a golf
//! ball and hole interact", American Journal of Physics 59 (1991).

use crate::{Ground, Launch, Surface};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

pub const STEP: f64 = 1.0 / 240.0;
pub const MASS: f64 = 0.04593;
pub const RADIUS: f64 = 0.02135;
pub const CUP: f64 = 0.054;
const G: f64 = 9.81;
const PIN_HEIGHT: f64 = 2.2;
/// No shot runs longer than this.
const LIMIT: f64 = 60.0;

/// Base, per spin ratio, and per 1e5 of Reynolds number below the knee.
const DRAG: [f64; 3] = [0.1783, 0.2174, 0.0641];
const DRAG_KNEE: f64 = 2.21;
const LIFT: [f64; 2] = [0.4055, 0.1290];
/// Seconds for spin to fall to 37%.
const SPIN_LIFE: f64 = 29.7;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Air {
    /// Wind at 10 m, m/s, blowing towards (x, z).
    pub wind: DVec2,
    /// kg/m3
    pub density: f64,
}

impl Default for Air {
    fn default() -> Self {
        Self { wind: DVec2::ZERO, density: 1.225 }
    }
}

impl Air {
    pub fn at(altitude: f64, celsius: f64, wind: DVec2) -> Self {
        let density =
            1.225 * libm::exp(-altitude.clamp(-500.0, 5000.0) / 8500.0) * 288.15 / (273.15 + celsius.clamp(-30.0, 55.0));
        Self { wind, density }
    }
    fn wind_at(&self, above: f64) -> DVec3 {
        let k = (libm::log(above.max(0.15) / 0.1) / libm::log(100.0)).clamp(0.0, 1.35);
        DVec3::new(self.wind.x * k, 0.0, self.wind.y * k)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Phase {
    Flying,
    Rolling,
    Resting,
    Holed,
    Water,
    Lost,
}

impl Phase {
    pub fn done(self) -> bool {
        !matches!(self, Phase::Flying | Phase::Rolling)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BallEvent {
    Bounce { surface: Surface, speed: f64 },
    Leaves,
    Post,
    Pin,
    LipOut,
    Splash,
    Holed,
    Stopped,
    Lost,
}

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    /// Bottom of the ball.
    pub pos: DVec3,
    pub vel: DVec3,
    /// rad/s
    pub spin: DVec3,
    pub phase: Phase,
}

/// One shot from strike to rest.
#[derive(Clone, Debug)]
pub struct Sim {
    pub ball: Ball,
    pub air: Air,
    pub cup: Option<DVec2>,
    pub start: DVec3,
    pub time: f64,
    pub apex: f64,
    /// Where it first touched down.
    pub landed: Option<DVec3>,
    /// Last point over dry, in-bounds land.
    pub last_dry: DVec3,
    in_leaves: bool,
}

impl Sim {
    pub fn new(start: DVec3, launch: Launch, heading: f64, air: Air, cup: Option<DVec2>) -> Self {
        let (vel, spin) = launch.vectors(heading);
        // A putt or a topped ball starts on the ground.
        let phase = if vel.y < 0.4 { Phase::Rolling } else { Phase::Flying };
        let vel = if phase == Phase::Rolling { DVec3::new(vel.x, 0.0, vel.z) } else { vel };
        // Putts leave the face already rolling.
        let putt = phase == Phase::Rolling && launch.spin < 100.0;
        let spin = if putt { DVec3::Y.cross(vel) / RADIUS } else { spin };
        Self {
            ball: Ball { pos: start, vel, spin, phase },
            air,
            cup,
            start,
            time: 0.0,
            apex: 0.0,
            landed: (phase == Phase::Rolling).then_some(start),
            last_dry: start,
            in_leaves: false,
        }
    }

    pub fn carry(&self) -> f64 {
        self.landed.map_or(0.0, |p| flat(p - self.start).length())
    }
    pub fn total(&self) -> f64 {
        flat(self.ball.pos - self.start).length()
    }

    /// Runs to rest.
    pub fn finish(&mut self, ground: &impl Ground) -> &Ball {
        while !self.ball.phase.done() {
            self.step(ground, &mut |_| {});
        }
        &self.ball
    }

    pub fn step(&mut self, ground: &impl Ground, event: &mut impl FnMut(BallEvent)) {
        if self.ball.phase.done() {
            return;
        }
        self.time += STEP;
        match self.ball.phase {
            Phase::Flying => self.fly(ground, event),
            _ => self.roll(ground, event),
        }
        let b = &self.ball;
        if !(b.pos.is_finite() && b.vel.is_finite()) {
            self.ball.pos = self.last_dry;
            self.end(Phase::Lost, event, BallEvent::Lost);
            return;
        }
        self.apex = self.apex.max(b.pos.y - self.start.y);
        let (x, z) = (b.pos.x, b.pos.z);
        if ground.water(x, z).is_none() && !ground.out_of_bounds(x, z) {
            self.last_dry = DVec3::new(x, ground.height(x, z), z);
        }
        if self.time > LIMIT && !self.ball.phase.done() {
            self.settle(ground, event);
        }
    }

    fn end(&mut self, phase: Phase, event: &mut impl FnMut(BallEvent), e: BallEvent) {
        self.ball.phase = phase;
        self.ball.vel = DVec3::ZERO;
        self.ball.spin = DVec3::ZERO;
        event(e);
    }

    fn settle(&mut self, ground: &impl Ground, event: &mut impl FnMut(BallEvent)) {
        let p = self.ball.pos;
        self.ball.pos.y = ground.height(p.x, p.z);
        if ground.out_of_bounds(p.x, p.z) {
            self.end(Phase::Lost, event, BallEvent::Lost);
        } else {
            self.end(Phase::Resting, event, BallEvent::Stopped);
        }
    }

    fn accel(&self, vel: DVec3, above: f64) -> DVec3 {
        let v = vel - self.air.wind_at(above);
        let s = v.length().max(0.01);
        let ratio = self.ball.spin.length() * RADIUS / s;
        let reynolds = s * 2.0 * RADIUS / 1.48e-5 / 1e5;
        let cd = DRAG[0] + DRAG[1] * ratio.min(1.0) + DRAG[2] * (DRAG_KNEE - reynolds).max(0.0);
        let cl = LIFT[0] * ratio / (LIFT[1] + ratio);
        let k = 0.5 * self.air.density * std::f64::consts::PI * RADIUS * RADIUS * s / MASS;
        let lift = self.ball.spin.cross(v).normalize_or_zero() * s;
        DVec3::new(0.0, -G, 0.0) - v * k * cd + lift * k * cl
    }

    fn fly(&mut self, ground: &impl Ground, event: &mut impl FnMut(BallEvent)) {
        let (p, v) = (self.ball.pos, self.ball.vel);
        let above = p.y - ground.height(p.x, p.z);
        let mid = v + self.accel(v, above) * (STEP / 2.0);
        let mut vel = v + self.accel(mid, above) * STEP;
        let pos = p + mid * STEP;
        self.ball.spin *= libm::exp(-STEP / SPIN_LIFE);

        let leaves = ground.leaves(pos);
        if leaves > 0.0 {
            vel *= libm::exp(-leaves * 2.6 * STEP * 10.0);
            self.ball.spin *= 0.97;
            if !self.in_leaves {
                event(BallEvent::Leaves);
            }
        }
        self.in_leaves = leaves > 0.0;
        if let Some(post) = ground.post(pos) {
            let n = (DVec2::new(pos.x, pos.z) - post.centre).normalize_or(DVec2::X);
            let n = DVec3::new(n.x, 0.0, n.y);
            let into = vel.dot(n);
            if into < 0.0 {
                vel = (vel - n * into * 1.45) * 0.55;
                self.ball.spin *= 0.3;
                event(BallEvent::Post);
            }
        }
        if let Some(cup) = self.cup {
            let base = ground.height(cup.x, cup.y);
            let d = nearest(DVec2::new(p.x, p.z), DVec2::new(pos.x, pos.z), cup);
            if d.length() < RADIUS + 0.012 && pos.y < base + PIN_HEIGHT && flat(vel).length() > 1.0 {
                let n = d.normalize_or(-flat(vel).normalize_or(DVec2::X));
                let h = flat(vel);
                let out = (h - n * 2.0 * h.dot(n)) * 0.12;
                vel = DVec3::new(out.x, vel.y * 0.35, out.y);
                self.ball.spin *= 0.3;
                event(BallEvent::Pin);
            }
        }
        self.ball.pos = pos;
        self.ball.vel = vel;

        if let Some(level) = ground.water(pos.x, pos.z)
            && pos.y <= level
        {
            self.landed.get_or_insert(pos);
            self.ball.pos.y = level;
            self.end(Phase::Water, event, BallEvent::Splash);
            return;
        }
        let h = ground.height(pos.x, pos.z);
        if pos.y <= h {
            self.ball.pos.y = h;
            self.landed.get_or_insert(self.ball.pos);
            self.bounce(ground, event);
        }
    }

    fn bounce(&mut self, ground: &impl Ground, event: &mut impl FnMut(BallEvent)) {
        let p = self.ball.pos;
        let surface = ground.surface(p.x, p.z);
        let feel = surface.feel();
        let n = ground.normal(p.x, p.z);
        let v = self.ball.vel;
        let speed = v.length();
        event(BallEvent::Bounce { surface, speed });
        if let Some(cup) = self.cup
            && flat(p).distance(cup) < CUP
            && surface == Surface::Green
        {
            self.hole(cup, ground, event);
            return;
        }
        // Soft turf gives way, which tips the effective normal back at the ball.
        let incidence = (-v.dot(n) / speed.max(1e-6)).clamp(-1.0, 1.0);
        let incidence = libm::acos(incidence);
        let tip = (15.4f64.to_radians() * (speed / 18.6) * (incidence / 44.4f64.to_radians())).min(0.45) * feel.soft;
        let along = (v - n * v.dot(n)).normalize_or_zero();
        let n = (n * libm::cos(tip) - along * libm::sin(tip)).normalize();

        let into = -v.dot(n);
        if into <= 0.0 {
            self.ball.pos.y += 1e-3;
            return;
        }
        let e = if into < 20.0 { 0.510 - 0.0375 * into + 0.000903 * into * into } else { 0.12 };
        let e = (e * feel.bounce).clamp(0.0, 0.8);
        let normal_push = (1.0 + e) * into;
        let slip = v + n * into - self.ball.spin.cross(n) * RADIUS;
        let slip = slip - n * slip.dot(n);
        let push = (feel.grip * normal_push).min(slip.length() * 2.0 / 7.0);
        let dir = slip.normalize_or_zero();
        self.ball.vel = v + n * normal_push - dir * push;
        self.ball.spin += n.cross(dir) * push / (0.4 * RADIUS);

        let up = ground.normal(p.x, p.z);
        if self.ball.vel.dot(up) < 0.45 {
            self.ball.vel -= up * self.ball.vel.dot(up);
            self.ball.phase = Phase::Rolling;
        }
    }

    fn hole(&mut self, cup: DVec2, ground: &impl Ground, event: &mut impl FnMut(BallEvent)) {
        self.ball.pos = DVec3::new(cup.x, ground.height(cup.x, cup.y) - 0.10, cup.y);
        self.end(Phase::Holed, event, BallEvent::Holed);
    }

    fn roll(&mut self, ground: &impl Ground, event: &mut impl FnMut(BallEvent)) {
        let p = self.ball.pos;
        let feel = ground.surface(p.x, p.z).feel();
        let n = ground.normal(p.x, p.z);
        let mut v = self.ball.vel;
        v -= n * v.dot(n);
        let pull = DVec3::new(0.0, -G, 0.0) + n * G * n.y;

        // Leftover backspin skids and can draw the ball back.
        let slip = v - self.ball.spin.cross(n) * RADIUS;
        let slip = slip - n * slip.dot(n);
        let sliding = slip.length() > 0.12;
        if sliding {
            let dir = slip.normalize();
            let push = (feel.grip * 0.55 * G * STEP).min(slip.length() * 2.0 / 7.0);
            v += pull * STEP - dir * push;
            self.ball.spin += n.cross(dir) * push / (0.4 * RADIUS);
        } else {
            v += pull * (5.0 / 7.0) * STEP;
        }
        let s = v.length();
        let slow = feel.roll * G * STEP;
        if s <= slow && !sliding {
            // Stays put unless the slope beats the grass.
            if pull.length() * 5.0 / 7.0 < feel.roll * G * 1.05 || s < 1e-9 {
                self.settle(ground, event);
                return;
            }
        }
        v *= ((s - slow) / s.max(1e-9)).max(0.0);
        if !sliding {
            self.ball.spin = n.cross(v) / RADIUS;
        }

        let from = DVec2::new(p.x, p.z);
        let to = from + flat(v) * STEP;
        if let Some(cup) = self.cup {
            let near = nearest(from, to, cup);
            let off = near.length() / CUP;
            let closing = (cup - from).dot(to - from) >= 0.0 || off < 0.5;
            if off < 1.0 && closing {
                let limit = 1.75 * libm::sqrt(1.0 - off * off);
                if v.length() <= limit {
                    self.hole(cup, ground, event);
                    return;
                }
                if off > 0.35 && from.distance(cup) >= CUP {
                    // Too quick for the edge: it lips out.
                    let side = flat(v).perp_dot(cup - from).signum();
                    let turn = side * (1.0 - off) * 0.9;
                    v = glam::DQuat::from_rotation_y(-turn) * v * 0.72;
                    event(BallEvent::LipOut);
                }
            }
        }
        let next = p + v * STEP;
        if let Some(level) = ground.water(next.x, next.z)
            && ground.height(next.x, next.z) < level
        {
            self.ball.pos = DVec3::new(next.x, level, next.z);
            self.end(Phase::Water, event, BallEvent::Splash);
            return;
        }
        if let Some(post) = ground.post(next + DVec3::Y * 0.02) {
            let out = (DVec2::new(next.x, next.z) - post.centre).normalize_or(DVec2::X);
            let out = DVec3::new(out.x, 0.0, out.y);
            let into = v.dot(out);
            if into < 0.0 {
                self.ball.vel = (v - out * into * 1.4) * 0.6;
                event(BallEvent::Post);
                return;
            }
        }
        let h = ground.height(next.x, next.z);
        // The land can drop away faster than the ball falls.
        if next.y - h > 0.03 + s * s * 0.0004 {
            self.ball.pos = next;
            self.ball.vel = v;
            self.ball.phase = Phase::Flying;
            return;
        }
        self.ball.pos = DVec3::new(next.x, h, next.z);
        self.ball.vel = v;
    }
}

fn flat(v: DVec3) -> DVec2 {
    DVec2::new(v.x, v.z)
}

/// From `p` to the closest point of the segment a-b, as an offset from `p`.
fn nearest(a: DVec2, b: DVec2, p: DVec2) -> DVec2 {
    let d = b - a;
    let t = if d.length_squared() > 0.0 { ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    a + d * t - p
}

/// Carry and total on flat fairway in still air.
pub fn yardage(launch: Launch, air: Air) -> (f64, f64) {
    let mut s = Sim::new(DVec3::ZERO, launch, 0.0, Air { wind: DVec2::ZERO, ..air }, None);
    s.finish(&crate::ground::Flat(Surface::Fairway));
    (s.carry(), s.total())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ground::Flat,
        units::{MPH, YARD},
    };

    fn shot(mph: f64, angle: f64, rpm: f64) -> Sim {
        let l = Launch { speed: mph * MPH, angle, direction: 0.0, spin: rpm, axis: 0.0 };
        // Tour averages come from warm summer air.
        let mut s = Sim::new(DVec3::ZERO, l, 0.0, Air::at(0.0, 25.0, DVec2::ZERO), None);
        s.finish(&Flat(Surface::Fairway));
        s
    }

    #[test]
    fn matches_published_tour_carries() {
        // mph, launch, rpm, carry yd, apex yd: TrackMan tour averages.
        let table = [
            (167.0, 10.9, 2686.0, 275.0, 32.0),
            (158.0, 9.2, 3655.0, 243.0, 30.0),
            (152.0, 9.4, 4350.0, 230.0, 31.0),
            (137.0, 11.0, 4836.0, 203.0, 28.0),
            (132.0, 12.1, 5361.0, 194.0, 31.0),
            (127.0, 14.1, 6231.0, 183.0, 30.0),
            (120.0, 16.3, 7097.0, 172.0, 32.0),
            (115.0, 18.1, 7998.0, 160.0, 31.0),
            (109.0, 20.4, 8647.0, 148.0, 30.0),
            (102.0, 24.2, 9304.0, 136.0, 29.0),
            (140.0, 13.2, 2611.0, 218.0, 25.0),
            (111.0, 14.8, 5081.0, 161.0, 23.0),
            (104.0, 19.0, 6699.0, 141.0, 25.0),
            (86.0, 25.6, 8403.0, 107.0, 23.0),
        ];
        for (mph, angle, rpm, carry, apex) in table {
            let s = shot(mph, angle, rpm);
            let (c, a) = (s.carry() / YARD, s.apex / YARD);
            assert!((c / carry - 1.0).abs() < 0.05, "{mph} mph: carry {c:.1} yd, published {carry}");
            assert!((a - apex).abs() < 6.0, "{mph} mph: apex {a:.1} yd, published {apex}");
        }
    }

    #[test]
    fn roll_out_is_sane() {
        let d = shot(167.0, 10.9, 2686.0);
        let roll = (d.total() - d.carry()) / YARD;
        assert!((8.0..35.0).contains(&roll), "drive rolled {roll:.1} yd");
        let w = shot(102.0, 24.2, 9304.0);
        let roll = (w.total() - w.carry()) / YARD;
        assert!((-6.0..8.0).contains(&roll), "wedge rolled {roll:.1} yd");
    }

    #[test]
    fn stimp_is_about_ten_and_a_half() {
        let l = Launch { speed: 1.83, ..Default::default() };
        let mut s = Sim::new(DVec3::ZERO, l, 0.0, Air::default(), None);
        s.finish(&Flat(Surface::Green));
        let feet = s.total() / 0.3048;
        assert!((9.5..11.5).contains(&feet), "stimp {feet:.1}");
    }

    #[test]
    fn wind_and_axis_bend_the_right_way() {
        let l = Launch { speed: 65.0, angle: 12.0, direction: 0.0, spin: 3000.0, axis: 10.0 };
        let mut s = Sim::new(DVec3::ZERO, l, 0.0, Air::default(), None);
        s.finish(&Flat(Surface::Fairway));
        assert!(s.ball.pos.x > 10.0);
        let wind = Air { wind: DVec2::new(-6.0, 0.0), ..Default::default() };
        let mut s = Sim::new(DVec3::ZERO, Launch { axis: 0.0, ..l }, 0.0, wind, None);
        s.finish(&Flat(Surface::Fairway));
        assert!(s.ball.pos.x < -5.0);
    }

    #[test]
    fn cup_takes_slow_putts_and_refuses_fast_ones() {
        let putt = |speed: f64, off: f64| {
            let l = Launch { speed, ..Default::default() };
            let mut s = Sim::new(DVec3::ZERO, l, 0.0, Air::default(), Some(DVec2::new(off, -2.0)));
            s.finish(&Flat(Surface::Green)).phase
        };
        assert_eq!(putt(1.8, 0.0), Phase::Holed);
        assert_eq!(putt(5.0, 0.0), Phase::Resting);
        assert_eq!(putt(1.8, 0.2), Phase::Resting);
    }

    #[test]
    fn odd_input_never_hangs_or_panics() {
        let mut r = crate::Rng::new(3);
        for _ in 0..300 {
            let l = Launch {
                speed: r.range(0.0, 105.0),
                angle: r.range(-20.0, 80.0),
                direction: r.range(-60.0, 60.0),
                spin: r.range(0.0, 15000.0),
                axis: r.range(-90.0, 90.0),
            };
            let s = Surface::ALL[r.below(12)];
            let mut sim = Sim::new(DVec3::ZERO, l, r.range(-7.0, 7.0), Air::default(), Some(DVec2::new(0.0, -5.0)));
            assert!(sim.finish(&Flat(s)).phase.done());
            assert!(sim.ball.pos.is_finite());
        }
        let bad = Launch { speed: f64::NAN, ..Default::default() };
        let mut sim = Sim::new(DVec3::ZERO, bad, 0.0, Air::default(), None);
        assert!(sim.finish(&Flat(Surface::Fairway)).phase.done());
    }
}
