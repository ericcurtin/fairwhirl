// SPDX-License-Identifier: Apache-2.0
//! Ball flight, bounce and roll on a fixed step.
//!
//! Drag and lift are fitted to carry, height and land angle published by TrackMan
//! for tour players and for amateurs, see `tests/published.rs`.
//! The bounce follows A. R. Penner, "The run of a golf ball", Canadian Journal
//! of Physics 80 (2002). Cup capture follows B. W. Holmes, "Putting: how a golf
//! ball and hole interact", American Journal of Physics 59 (1991).

use crate::{Ground, Launch, Surface, ground::Wall};
use alloc::vec::Vec;
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

pub const STEP: f64 = 1.0 / 240.0;
pub const MASS: f64 = 0.04593;
pub const RADIUS: f64 = 0.02135;
pub const CUP: f64 = 0.054;
const G: f64 = 9.81;
const PIN_HEIGHT: f64 = 2.2;
/// How fast a ball drops through leaves, in metres a second.
const DROP: f64 = 4.5;
/// Steps of knocking about on roofs and between walls, ten seconds. Then it is put down beside them.
const PATIENCE: u32 = 2400;
/// Dry sand slides on slopes of more than 34 degrees (Wikipedia, "Angle of repose"). That a ball starts
/// it a little earlier, at 30 degrees, is our own number. This is its cosine.
const SLIDES: f64 = 0.866;
/// How fast that is where it just begins to slide, m/s.
const TRICKLE: f64 = 0.7;
/// Hops slower than this, m/s, count as low. A ball that runs flat and fast makes a new one of its speed
/// each time it lands, for the turf tips against it, and a slope gives the speed back: that never ended.
const LOW: f64 = 1.2;
/// After so many low hops in a row, some seven seconds, the grass has it and it rolls. Our own number.
const HOPS: u32 = 60;
/// Share of its grip with which grass brakes a ball that has landed and still spins back.
const SKID: f64 = 0.55;
/// No shot runs longer than this.
const LIMIT: f64 = 60.0;

/// Base, per spin ratio and its square, and per 1e5 of Reynolds number below the knee.
const DRAG: [f64; 4] = [0.1718, 0.5947, -0.4567, 0.30];
const DRAG_KNEE: f64 = 1.0;
const LIFT: [f64; 2] = [0.4746, 0.1818];
/// What the player can change in the air with all there is for one shot: shares of the spin the
/// ball has, forward, back and to a side.
const TWIST: [f64; 3] = [0.15, 0.30, 0.18];
/// Seconds for spin to fall to 37%.
const SPIN_LIFE: f64 = 25.0;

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
    /// `humidity` from 0 to 1. Damp air is a little lighter than dry air.
    pub fn new(altitude: f64, celsius: f64, humidity: f64, wind: DVec2) -> Self {
        let celsius = celsius.clamp(-30.0, 55.0);
        let kelvin = 273.15 + celsius;
        // The standard atmosphere, and Tetens for the vapour.
        let pressure = 101_325.0 * libm::pow(1.0 - 2.25577e-5 * altitude.clamp(-500.0, 5000.0), 5.25588);
        let vapour = humidity.clamp(0.0, 1.0) * 610.78 * libm::exp(17.27 * celsius / (celsius + 237.3));
        let density = (pressure - vapour) / (287.05 * kelvin) + vapour / (461.5 * kelvin);
        Self { wind, density }
    }
    pub fn at(altitude: f64, celsius: f64, wind: DVec2) -> Self {
        Self::new(altitude, celsius, 0.5, wind)
    }
    /// Slower near the ground, faster high up.
    fn wind_at(&self, above: f64) -> DVec3 {
        let k = (libm::log(above.max(0.15) / 0.1) / libm::log(100.0)).clamp(0.0, 1.35);
        DVec3::new(self.wind.x * k, 0.0, self.wind.y * k)
    }
}

/// How the course was prepared.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Turf {
    /// 0 soaked, 0.5 normal, 1 baked hard.
    pub firm: f64,
    /// Green speed on the stimpmeter, feet.
    pub stimp: f64,
    /// How firm the greens are. None: like the rest.
    pub green: Option<f64>,
}

impl Default for Turf {
    fn default() -> Self {
        Self { firm: 0.5, stimp: STIMP, green: None }
    }
}

/// The green speed that `Surface::Green` stands for.
pub const STIMP: f64 = 10.5;

impl Turf {
    fn feel(&self, s: Surface) -> crate::ground::Feel {
        let mut f = s.feel();
        let own = self.green.filter(|_| matches!(s, Surface::Green | Surface::Fringe));
        let firm = own.unwrap_or(self.firm).clamp(0.0, 1.0) - 0.5;
        match s {
            Surface::Green | Surface::Fringe => f.roll *= STIMP / self.stimp.clamp(5.0, 16.0),
            Surface::Tee | Surface::Fairway | Surface::FirstCut | Surface::Rough | Surface::Waste => f.roll *= 1.0 - firm * 0.6,
            _ => {}
        }
        // Sand, stone and water do not care about the rain.
        if f.soft > 0.0 && !matches!(s, Surface::Sand | Surface::Beach | Surface::Water) {
            let k = if firm > 0.0 { 0.42 } else { 0.7 };
            f.bounce *= 1.0 + firm * k;
            f.soft *= 1.0 - firm * k;
        }
        f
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
/// A lip is clipped, not landed on, in so many seconds and metres after the strike, by a ball that goes up again as fast.
const CLIP: (f64, f64, f64) = (0.4, 4.0, 2.5);

#[derive(Clone, Debug)]
pub struct Sim {
    pub ball: Ball,
    pub air: Air,
    pub turf: Turf,
    pub cup: Option<DVec2>,
    pub start: DVec3,
    pub time: f64,
    pub apex: f64,
    /// Where it first touched down.
    pub landed: Option<DVec3>,
    /// Degrees below level at which it came down, 0 if it never flew.
    pub descent: f64,
    /// Last point over dry, in-bounds land.
    pub last_dry: DVec3,
    in_leaves: bool,
    /// Low hops in a row.
    hops: u32,
    /// What is left for the player to change the spin in the air, from 1 to 0.
    pub twist: f64,
    /// How long it has been knocking about on roofs and against walls.
    knocks: u32,
    /// Share of the grass's grip that brakes a ball which slides along the ground: all of it until a measured one rolls.
    skid: f64,
    /// It touched the lip of a bunker or a bank right after the strike and flew on.
    clipped: bool,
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
            turf: Turf::default(),
            cup,
            start,
            time: 0.0,
            apex: 0.0,
            landed: (phase == Phase::Rolling).then_some(start),
            descent: 0.0,
            last_dry: start,
            in_leaves: false,
            hops: 0,
            twist: 1.0,
            knocks: 0,
            skid: SKID,
            clipped: false,
        }
    }

    /// A ball that was measured. One that sets off along the ground slides with the spin it has, until the grass has
    /// made it roll: from no spin that takes 2/7 of its speed. Real putts do so, see `tests/putts.rs`.
    /// On the screen putts roll at once, and their strength is chosen for that.
    pub fn measured(start: DVec3, launch: Launch, heading: f64, air: Air, cup: Option<DVec2>) -> Self {
        let mut s = Self::new(start, launch, heading, air, cup);
        if s.ball.phase == Phase::Rolling {
            (s.ball.spin, s.skid) = (launch.vectors(heading).1, 1.0);
        }
        s
    }

    pub fn carry(&self) -> f64 {
        self.landed.map_or(0.0, |p| flat(p - self.start).length())
    }
    pub fn total(&self) -> f64 {
        flat(self.ball.pos - self.start).length()
    }

    /// The player turns the ball in the air: x to the right, y forward. A push of 1 uses all there is, and more
    /// has no effect. Nothing once it has touched the ground or a tree. Says what it took.
    /// Only for shots on screen, never for a measured one.
    pub fn turn(&mut self, push: DVec2) -> DVec2 {
        let free =
            self.ball.phase == Phase::Flying && self.landed.is_none() && !self.clipped && !self.in_leaves && self.knocks == 0;
        if !free || !push.is_finite() || self.twist <= 0.0 {
            return DVec2::ZERO;
        }
        let push = push.clamp_length_max(self.twist);
        self.twist -= push.length();
        let ahead = flat(self.ball.vel).normalize_or(DVec2::NEG_Y);
        let right = DVec3::new(-ahead.y, 0.0, ahead.x);
        let w = self.ball.spin.length();
        let along = push.y * TWIST[(push.y < 0.0) as usize];
        self.ball.spin -= (right * along + DVec3::Y * push.x * TWIST[2]) * w;
        push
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
            self.put_down(flat(self.ball.vel), ground, event);
        }
    }

    /// Ends the shot at the first free place that way, when the ball is caught high up.
    fn put_down(&mut self, way: DVec2, ground: &impl Ground, event: &mut impl FnMut(BallEvent)) {
        let (p, way) = (self.ball.pos, way.normalize_or(DVec2::X));
        if self.knocks > 0 && p.y - ground.height(p.x, p.z) > 0.05 {
            let along = (1..400).map(|i| flat(p) + way * (0.25 * i as f64));
            let free = |p: &DVec2| {
                let floor = DVec3::new(p.x, ground.height(p.x, p.y), p.y);
                ground.water(p.x, p.y).is_none() && ground.wall(floor + DVec3::Y * 200.0, floor).is_none()
            };
            let to = along.into_iter().find(free).unwrap_or(flat(self.last_dry));
            self.ball.pos = DVec3::new(to.x, 0.0, to.y);
        }
        self.settle(ground, event);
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
        let r = ratio.min(0.65);
        let cd = DRAG[0] + DRAG[1] * r + DRAG[2] * r * r + DRAG[3] * (DRAG_KNEE - reynolds).max(0.0);
        let cl = LIFT[0] * ratio / (LIFT[1] + ratio);
        let k = 0.5 * self.air.density * core::f64::consts::PI * RADIUS * RADIUS * s / MASS;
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
            // Twigs catch the ball, then it drops from one to the next.
            let kept = libm::exp(-leaves * 2.6 * STEP * 10.0);
            let fall = vel.y.clamp(-DROP, 0.0);
            vel = DVec3::new(vel.x * kept, fall + (vel.y - fall) * kept, vel.z * kept);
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
        let (mut pos, mut vel) = (pos, vel);
        if let Some(wall) = ground.wall(p, pos) {
            let rest = 1.0 - (p.distance(wall.at) / p.distance(pos).max(1e-9)).min(1.0);
            (pos, vel) = (wall.at, self.rebound(&wall, vel, event));
            if wall.normal.y > 0.5 {
                // Nothing stays on a roof.
                let down = flat(vel).dot(wall.off);
                let push = wall.off * (2.5 - down).max(0.0) - (flat(vel) - wall.off * down) * (4.0 * STEP);
                vel += DVec3::new(push.x, 0.0, push.y);
                let on = pos + DVec3::new(vel.x, 0.0, vel.z) * (STEP * rest);
                pos = if ground.wall(pos, on).is_none() { on } else { pos };
            }
            self.knocks += 1;
            if self.knocks > PATIENCE {
                self.ball.pos = pos;
                return self.put_down(wall.off, ground, event);
            }
        }
        self.ball.pos = pos;
        self.ball.vel = vel;

        if let Some(level) = ground.water(pos.x, pos.z)
            && pos.y <= level
        {
            if self.landed.is_none() {
                self.touch_down(pos, vel);
            }
            self.ball.pos.y = level;
            self.end(Phase::Water, event, BallEvent::Splash);
            return;
        }
        let h = ground.height(pos.x, pos.z);
        if pos.y <= h {
            self.ball.pos.y = h;
            if ground.wall(p, self.ball.pos).is_some() {
                // Between a beam and the grass there is no room for it: back out.
                (self.ball.pos, self.ball.vel) = (p, DVec3::new(vel.x * -0.4, 0.0, vel.z * -0.4));
                self.knocks += 1;
                return;
            }
            let first = self.landed.is_none();
            if first {
                self.touch_down(self.ball.pos, vel);
            }
            self.bounce(ground, event);
            // Hardly on its way and up again: that was no landing, the carry goes on.
            let near = self.time < CLIP.0 && flat(self.ball.pos - self.start).length() < CLIP.1;
            if first && near && self.ball.phase == Phase::Flying && self.ball.vel.y > CLIP.2 {
                (self.landed, self.descent, self.clipped) = (None, 0.0, true);
            }
        }
    }

    /// The speed after meeting a wall.
    fn rebound(&mut self, wall: &Wall, vel: DVec3, event: &mut impl FnMut(BallEvent)) -> DVec3 {
        let n = wall.normal;
        let into = -vel.dot(n);
        let along = vel + n * into;
        if into < 0.3 {
            return along;
        }
        self.ball.spin *= 0.3;
        event(BallEvent::Post);
        along * 0.75 + n * into * 0.45
    }

    fn touch_down(&mut self, at: DVec3, vel: DVec3) {
        self.landed = Some(at);
        self.descent = libm::atan2(-vel.y, flat(vel).length()).to_degrees();
    }

    fn bounce(&mut self, ground: &impl Ground, event: &mut impl FnMut(BallEvent)) {
        let p = self.ball.pos;
        let surface = ground.surface(p.x, p.z);
        let feel = self.turf.feel(surface);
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
        self.hops = if self.ball.vel.dot(up) < LOW { self.hops + 1 } else { 0 };
        if self.ball.vel.dot(up) < 0.45 || self.hops > HOPS {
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
        let surface = ground.surface(p.x, p.z);
        let feel = self.turf.feel(surface);
        let n = ground.normal(p.x, p.z);
        let mut v = self.ball.vel;
        v -= n * v.dot(n);
        let pull = DVec3::new(0.0, -G, 0.0) + n * G * n.y;

        // Leftover backspin skids and can draw the ball back.
        let slip = v - self.ball.spin.cross(n) * RADIUS;
        let slip = slip - n * slip.dot(n);
        // A measured ball slides to the very end, or how far it goes would climb in stairs.
        let first = self.skid > SKID;
        let sliding = slip.length() > if first { 1e-9 } else { 0.12 };
        if first && (!sliding || feel.grip * self.skid * G * STEP >= slip.length() * 2.0 / 7.0) {
            self.skid = SKID;
        }
        if sliding {
            let dir = slip.normalize();
            let grip = if first { feel.grip } else { feel.grip * SKID };
            let push = (grip * G * STEP).min(slip.length() * 2.0 / 7.0);
            v += pull * STEP - dir * push;
            self.ball.spin += n.cross(dir) * push / (0.4 * RADIUS);
        } else {
            v += pull * (5.0 / 7.0) * STEP;
        }
        let s = v.length();
        // Grass holds a fast ball harder: it keeps hopping through the blades. A slow one sinks
        // between them, so a slope must be steep to start it again.
        let sinks = matches!(surface, Surface::Tee | Surface::Fairway | Surface::FirstCut) as u8 as f64;
        let hold = feel.roll * (1.0 + sinks);
        let (fast, sunk) = (s / 9.0, s / 0.8);
        let slow = feel.roll * (1.0 + fast * fast + sinks * libm::exp(-(sunk * sunk))) * G * STEP;
        // Faster where it is steeper: about 2 m/s at 45 degrees.
        let down = TRICKLE * (1.0 + 12.0 * (SLIDES - n.y));
        let trickles = surface == Surface::Sand && n.y < SLIDES && s - slow < down;
        if s <= slow && !sliding && !trickles {
            // Stays put unless the slope beats the grass.
            if pull.length() * 5.0 / 7.0 < hold * G * 1.05 || s < 1e-9 {
                self.settle(ground, event);
                return;
            }
        }
        if trickles {
            v += (pull.normalize_or_zero() * down - v) * 0.05;
        } else {
            v *= ((s - slow) / s.max(1e-9)).max(0.0);
        }
        if !sliding || trickles {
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
        if let Some(wall) = ground.wall(p, DVec3::new(next.x, h, next.z)) {
            v = self.rebound(&wall, v, event);
            self.ball.vel = v;
            if wall.normal.y > 0.5 {
                self.ball.pos = wall.at;
                self.ball.phase = Phase::Flying;
                return;
            }
            // It lies still against the wall when nothing pulls it along.
            self.knocks += 1;
            let along = pull - wall.normal * pull.dot(wall.normal).min(0.0);
            let caught = along.length() * 5.0 / 7.0 < hold * G * 1.05 || self.knocks > PATIENCE / 10;
            if (v.length() < 0.1 && caught) || self.knocks > PATIENCE {
                self.settle(ground, event);
            }
            return;
        }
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

/// Distance and height of a straight ball until it lands, at so many places on its way.
pub fn curve(launch: Launch, air: Air, places: usize) -> Vec<(f64, f64)> {
    let level = crate::ground::Flat(Surface::Fairway);
    let mut s = Sim::new(DVec3::ZERO, launch, 0.0, Air { wind: DVec2::ZERO, ..air }, None);
    let mut all = alloc::vec![(0.0, 0.0)];
    while s.landed.is_none() && !s.ball.phase.done() {
        s.step(&level, &mut |_| {});
        all.push((libm::hypot(s.ball.pos.x, s.ball.pos.z), s.ball.pos.y.max(0.0)));
    }
    let last = all.len() - 1;
    (0..=places).map(|i| all[last * i / places.max(1)]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Club,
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
    fn the_curve_ends_where_the_ball_lands() {
        let l = Club::Iron7.usual(0.8);
        let all = curve(l, Air::default(), 24);
        assert_eq!((all.len(), all[0]), (25, (0.0, 0.0)));
        assert!((all[24].0 - yardage(l, Air::default()).0).abs() < 1.0 && all[24].1 < 0.5, "{:?}", all[24]);
        assert!(all.windows(2).all(|w| w[1].0 > w[0].0) && all[14].1 > 15.0);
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
    fn a_tree_does_not_hold_the_ball_in_the_air() {
        struct Tree;
        impl Ground for Tree {
            fn height(&self, _: f64, _: f64) -> f64 {
                0.0
            }
            fn surface(&self, _: f64, _: f64) -> Surface {
                Surface::Rough
            }
            fn leaves(&self, p: DVec3) -> f64 {
                if (-60.0..-50.0).contains(&p.z) && p.y > 2.0 { 1.0 } else { 0.0 }
            }
        }
        let l = Launch { speed: 40.0, angle: 20.0, ..Default::default() };
        let mut s = Sim::new(DVec3::ZERO, l, 0.0, Air::default(), None);
        s.finish(&Tree);
        assert!((-62.0..-48.0).contains(&s.ball.pos.z), "it went through: {:.1} m", -s.ball.pos.z);
        assert!(s.time < 8.0, "it hung in the leaves for {:.1} s", s.time);
    }

    #[test]
    fn grass_holds_a_ball_that_stops_uphill() {
        // Rises away from the player.
        struct Hill(Surface, f64);
        impl Ground for Hill {
            fn height(&self, _: f64, z: f64) -> f64 {
                -z * self.1
            }
            fn surface(&self, _: f64, _: f64) -> Surface {
                self.0
            }
        }
        // How far it comes back from the highest place it reached.
        let back = |on, steep| {
            // A little to the side, so it turns round without ever standing still.
            let l = Launch { speed: 5.0, direction: 4.0, ..Default::default() };
            let mut s = Sim::new(DVec3::ZERO, l, 0.0, Air::default(), None);
            let mut far = 0.0f64;
            for _ in 0..(20.0 / STEP) as usize {
                s.step(&Hill(on, steep), &mut |_| {});
                far = far.max(-s.ball.pos.z);
            }
            assert!(far > 0.5, "it never went up: {far:.2} m");
            far + s.ball.pos.z
        };
        assert!(back(Surface::Fairway, 0.22) < 0.05, "a fairway lets it roll back");
        assert!(back(Surface::Fairway, 0.50) > 2.0, "nothing holds on a bank");
        assert!(back(Surface::Green, 0.10) > 0.5, "a steep green does not hold it");
    }

    #[test]
    fn a_ball_on_steep_sand_trickles_down_to_where_it_is_flatter() {
        /// A bank that ends in level ground.
        struct Bank(Surface, f64);
        impl Ground for Bank {
            fn height(&self, _: f64, z: f64) -> f64 {
                (-z).max(0.0) * self.1.to_radians().tan()
            }
            fn surface(&self, _: f64, _: f64) -> Surface {
                self.0
            }
        }
        // Dropped three metres up: where it lies, and after how long.
        let rests = |on, degrees: f64| {
            let bank = Bank(on, degrees);
            let from = DVec3::new(0.0, bank.height(0.0, -3.0) + 0.1, -3.0);
            let mut s = Sim::new(from, Launch::default(), 0.0, Air::default(), None);
            s.finish(&bank);
            assert_eq!(s.ball.phase, Phase::Resting);
            (s.ball.pos.z, s.time)
        };
        for degrees in [10.0, 20.0, 29.0] {
            assert!(rests(Surface::Sand, degrees).0 < -2.5, "it leaves a slope of {degrees} degrees");
        }
        for degrees in [31.0, 40.0, 55.0] {
            let (z, time) = rests(Surface::Sand, degrees);
            assert!((-0.3..0.3).contains(&z) && time < 7.0, "{degrees} degrees: at {z:.2} after {time:.1} s");
        }
    }

    #[test]
    fn no_ball_hops_down_a_fairway_for_ever() {
        struct Slope;
        impl Ground for Slope {
            fn height(&self, _: f64, z: f64) -> f64 {
                z * 6.0f64.to_radians().tan()
            }
            fn surface(&self, _: f64, _: f64) -> Surface {
                Surface::Fairway
            }
        }
        let l = Launch { speed: 9.0, angle: 6.0, ..Default::default() };
        let mut s = Sim::new(DVec3::ZERO, l, 0.0, Air::default(), None);
        s.finish(&Slope);
        assert!(s.time < 30.0, "{:.0} s, {:.0} m", s.time, s.total());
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
    fn a_ball_into_the_water_has_a_landing_angle_too() {
        struct Lake;
        impl Ground for Lake {
            fn height(&self, _: f64, _: f64) -> f64 {
                -2.0
            }
            fn surface(&self, _: f64, _: f64) -> Surface {
                Surface::Water
            }
            fn water(&self, _: f64, _: f64) -> Option<f64> {
                Some(-1.0)
            }
        }
        let l = Launch { speed: 33.0, angle: 28.1, direction: 0.0, spin: 3232.0, axis: 0.0 };
        let mut s = Sim::new(DVec3::ZERO, l, 0.0, Air::default(), None);
        assert_eq!(s.finish(&Lake).phase, Phase::Water);
        assert!((25.0..60.0).contains(&s.descent), "{}", s.descent);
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
    fn spin_in_the_air_goes_the_way_it_is_pushed() {
        let fly = |angle: f64, rpm: f64, push: [f64; 2], parts: usize| {
            let l = Launch { speed: 52.0, angle, direction: 0.0, spin: rpm, axis: 0.0 };
            let mut s = Sim::new(DVec3::ZERO, l, 0.0, Air::default(), None);
            let ground = Flat(Surface::Green);
            for _ in 0..240 {
                s.step(&ground, &mut |_| {});
            }
            for _ in 0..parts {
                s.turn(DVec2::from(push) / parts as f64);
            }
            s.finish(&ground);
            (s.ball.pos, s.total() - s.carry())
        };
        let (still, run) = fly(20.0, 7000.0, [0.0, 0.0], 1);
        let (right, _) = fly(20.0, 7000.0, [1.0, 0.0], 1);
        let (left, _) = fly(20.0, 7000.0, [-1.0, 0.0], 1);
        assert!(right.x > 2.0 && right.x < 12.0 && (right.x + left.x).abs() < 0.2, "{right} {left}");
        assert!(still.x.abs() < 1e-9);
        assert!(fly(20.0, 7000.0, [0.0, 1.0], 1).1 > run + 0.5, "forward runs on");
        assert!(fly(20.0, 7000.0, [0.0, -1.0], 1).1 < run - 0.3, "back stops");
        // More than there is changes nothing more.
        assert_eq!(fly(20.0, 7000.0, [5.0, 0.0], 1), fly(20.0, 7000.0, [1.0, 0.0], 1));
        assert!(fly(20.0, 7000.0, [9.0, 0.0], 30).0.distance(right) < 0.5);
    }

    /// A bank of 25 degrees that ends two metres in front of the ball.
    struct Lip;
    impl Ground for Lip {
        fn height(&self, _: f64, z: f64) -> f64 {
            (-z).clamp(0.0, 2.0) * 0.47
        }
        fn surface(&self, _: f64, _: f64) -> Surface {
            Surface::Fairway
        }
    }

    #[test]
    fn a_clipped_lip_is_no_landing() {
        let play = |angle: f64, speed: f64| {
            let l = Launch { speed, angle, spin: 6000.0, ..Default::default() };
            let mut s = Sim::new(DVec3::ZERO, l, 0.0, Air::default(), None);
            let (mut bounces, mut last) = (0, 0.0);
            while !s.ball.phase.done() {
                s.step(&Lip, &mut |e| bounces += matches!(e, BallEvent::Bounce { .. }) as u32);
                last = s.total();
            }
            (s.carry(), last, bounces, s.descent)
        };
        let (carry, total, bounces, descent) = play(19.0, 43.0);
        assert!(bounces > 1 && carry > 15.0 && carry <= total && descent > 5.0, "{carry} of {total}, {bounces}, {descent}");
        // A weak one that stays on the bank has landed there.
        let (carry, ..) = play(12.0, 4.0);
        assert!(carry < 3.0, "{carry}");
        // And one that is topped into flat ground hops, it does not carry.
        let l = Launch { speed: 30.0, angle: 1.2, spin: 1000.0, ..Default::default() };
        let mut s = Sim::new(DVec3::ZERO, l, 0.0, Air::default(), None);
        while !s.ball.phase.done() {
            s.step(&Flat(Surface::Fairway), &mut |_| {});
        }
        assert!(s.carry() < 12.0, "{}", s.carry());
    }

    #[test]
    fn nobody_turns_a_ball_that_has_landed() {
        let l = Launch { speed: 40.0, angle: 15.0, direction: 0.0, spin: 4000.0, axis: 0.0 };
        let mut s = Sim::new(DVec3::ZERO, l, 0.0, Air::default(), None);
        while s.landed.is_none() {
            s.step(&Flat(Surface::Fairway), &mut |_| {});
        }
        let before = s.ball.spin;
        assert_eq!((s.turn(DVec2::X), s.ball.spin, s.twist), (DVec2::ZERO, before, 1.0));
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
