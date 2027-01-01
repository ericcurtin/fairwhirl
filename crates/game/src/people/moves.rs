// SPDX-License-Identifier: Apache-2.0
//! Poses and moves, written as numbers. The swing is a row of key positions,
//! from address (1) over the top (4) and impact (7) to the finish (11).

use super::{
    girth::Girth,
    rig::{Foot, Hand, Pose, Skeleton, Solved, play},
    show, stances, style_aria, style_b, style_c, style_d, style_e, style_f,
};
use crate::play::Feeling;
use bevy::prelude::*;
use fairwhirl_content::golfers::SwingStyle;
use fairwhirl_core::Club;
use std::f32::consts::PI;

pub(super) fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Feet shoulder wide, arms down.
pub fn stand() -> Pose {
    Pose {
        hips: v(0.0, -0.006, -0.01),
        hip: v(0.0, 3.0, 0.0),
        chest: v(0.0, 2.0, 0.0),
        look: v(0.0, 0.0, 1.0),
        feet: [Foot { at: v(0.13, 0.0, 0.10), yaw: 14.0, heel: 0.0 }, Foot { at: v(-0.13, 0.0, 0.10), yaw: -14.0, heel: 0.0 }],
        hands: [
            Hand { at: v(0.30, 0.80, 0.06), palm: v(-1.0, 0.0, -0.2), fingers: v(0.05, -1.0, 0.15), curl: 0.28, ..default() },
            Hand { at: v(-0.30, 0.80, 0.06), palm: v(1.0, 0.0, -0.2), fingers: v(-0.05, -1.0, 0.15), curl: 0.28, ..default() },
        ],
        grip: v(0.27, 0.86, 0.06),
        shaft: v(0.32, -0.70, 0.62),
        club_face: v(1.0, 0.0, 0.0),
        ..default()
    }
}

/// Standing with the club in the lead hand.
pub fn hold_club() -> Pose {
    stand().with(|p| {
        p.hands[0].lock = 1.0;
        p.grip = v(0.29, 0.90, 0.10);
        p.shaft = v(0.25, -0.76, 0.52);
    })
}

/// Radius of the ball, metres.
const BALL: f32 = 0.02135;

/// A club as its model is made: the sole is flat on the ground when the shaft
/// stands at `lie`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Make {
    /// End of the grip to where the shaft would meet the ground, metres.
    pub len: f32,
    pub lie: f32,
    pub loft: f32,
    /// Middle of the face: ahead of the shaft, up from the ground, out to the toe.
    pub face: Vec3,
    /// How far the head sticks out from the shaft.
    pub toe: f32,
}

impl Make {
    pub fn of(club: Club, putter: &str) -> Self {
        // Loft, then the middle of the face in the frame of the club.
        let make = |len: f32, lie: f32, loft: f32, x: f32, down: f32, out: f32| {
            let (s, c) = lie.to_radians().sin_cos();
            Self { len, lie, loft, face: v(x, (len - down) * s + out * c, out * s - (len - down) * c), toe: out * 2.0 }
        };
        match club {
            Club::Driver => make(1.03, 50.0, 10.0, 0.0140, 1.0269, 0.0430),
            Club::Wood3 | Club::Wood5 => make(0.99, 52.5, 15.0, 0.0140, 0.9875, 0.0296),
            Club::Hybrid4 => make(0.98, 54.0, 21.0, 0.0140, 0.9764, 0.0273),
            Club::Putter if putter == "putter_stick_v2" => make(0.90, 66.0, 0.0, 0.0080, 0.9305, 0.1178),
            Club::Putter => make(0.85, 69.0, 3.0, 0.0060, 0.8488, 0.0326),
            c if c.is_wedge() => make(0.89, 59.5, 56.0, 0.0084, 0.8951, 0.0342),
            _ => make(0.93, 57.5, 33.0, 0.0090, 0.9313, 0.0365),
        }
    }

    /// Middle of the face in the frame of the club, whose shaft points down.
    #[cfg(test)]
    pub fn in_club(&self) -> Vec3 {
        let (s, c) = self.lie.to_radians().sin_cos();
        let (y, z) = (self.face.y - self.len * s, self.face.z + self.len * c);
        v(self.face.x, y * s - z * c, y * c + z * s)
    }

    /// The same club made `k` times as big.
    pub fn sized(self, k: f32) -> Self {
        Self { len: self.len * k, face: self.face * k, toe: self.toe * k, ..self }
    }
}

/// Free space a player leaves at the ball, metres: hands to thighs, and club to shoes.
const HANDS: f32 = 0.035;
const SHOES: f32 = 0.060;
/// And from the middle of an arm to the shirt.
const FREE: f32 = 0.030;

/// How far a wrist bends to the little finger at the ball, degrees. People reach 30 to 35.
const SIDEWAYS: f32 = 30.0;

/// Sizes of one swing for one person and club.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stance {
    pub club: Club,
    pub make: Make,
    /// Size of the person. Everything below is for the reference person.
    pub size: f32,
    pub ball: Vec3,
    /// How far the ball is off the ground, on a tee.
    pub tee: f32,
    pub lean: f32,
    /// How much lower the hips are, for short arms.
    pub dip: f32,
    /// The same at the strike.
    pub sink: f32,
    /// Degrees the shoulders lean away from the target.
    pub tilt: f32,
    pub style: SwingStyle,
}

impl Stance {
    pub fn new(club: Club, putter: &str, size: f32, style: SwingStyle) -> Self {
        let x = match club {
            Club::Putter => 0.03,
            Club::Driver => 0.11,
            c if c.is_wood() => 0.07,
            Club::Hybrid4 => 0.04,
            c if c.is_wedge() => -0.01,
            _ => 0.01,
        };
        let tilt = if club == Club::Putter {
            -5.0
        } else if club.is_wood() {
            -11.0
        } else {
            -8.0
        };
        // A punch is played from further back.
        let x = if style == SwingStyle::Punch && club != Club::Putter { x - 0.05 } else { x };
        let make = Make::of(club, putter);
        let mut s = Self { club, make, size, ball: v(x, 0.0, 0.0), tee: 0.0, lean: 34.0, dip: 0.0, sink: 0.0, tilt, style };
        s.stand_off(0.30);
        s
    }

    /// The stance that suits a person's arms: hands hang under the shoulders,
    /// the lead arm is nearly straight and the trail arm a little softer.
    pub fn suit(&mut self, skel: &Skeleton) {
        self.make = self.make.sized(skel.fit);
        let putt = self.club == Club::Putter;
        let (lead, hang, lean) = if putt {
            (0.940, 11.0, 45.0)
        } else if self.club.is_wood() {
            (0.99, 11.0, 41.0)
        } else {
            (0.99, 13.0, 43.0)
        };
        // Long putter shafts stand steep: there the back bends more, or the wrists would.
        let give = if putt { (1.0, 20.0, 5.0, 3.0) } else { (2.0, 6.0, if self.club.is_wedge() { 4.0 } else { 2.2 }, 1.5) };
        // How far the knees bend, and how closely he keeps to it.
        let (knees, near) = match self.club {
            Club::Driver if self.stick() => (30.0, 1.5),
            c if self.stick() && c.is_wedge() => (27.0, 1.5),
            _ if self.stick() => (30.0, 3.0),
            // Short legs under a long back.
            _ if self.style == SwingStyle::Clockwork => (17.0, 2.0),
            _ => (23.0, 3.0),
        };
        // Short arms reach less far out, and bend a little to spare the wrists.
        let (lead, hang) = match self.style {
            SwingStyle::Punch if putt => (lead + 0.02, hang - 3.0),
            SwingStyle::Punch => {
                (lead - if self.club.is_wedge() { 0.012 } else { 0.02 }, hang - if self.club.is_wedge() { 6.0 } else { 4.0 })
            }
            _ => (lead, hang),
        };
        let own = stances::own(self.style, self.club).unwrap_or_default();
        let (lead, hang, lean, knees) = (lead + own[1], hang + own[2], lean + own[3], knees + own[4]);
        // One of his shoes is longer than the other.
        let shoes = if self.stick() { SHOES + 0.03 } else { SHOES };
        // The upper arm of a wide grip is a little softer.
        let far = if self.slaps() { (lead - 0.080, lead - 0.018) } else { (lead, lead - 0.018) };
        let straight = match self.style {
            SwingStyle::Punch => {
                SIDEWAYS
                    - if putt {
                        16.0
                    } else if self.club.is_wedge() {
                        30.0
                    } else {
                        14.0
                    }
            }
            _ if self.stick() => SIDEWAYS - 8.0,
            _ => SIDEWAYS,
        };
        let straight = straight - own[5];
        let side = self.tilt;
        let cost = |s: &Self, whole: bool| {
            let r = skel.solve(&s.address(), [0.0; 2], [Vec2::ZERO; 2]);
            let mid = (r.shoulders[0] + r.shoulders[1]) * 0.5;
            let hands = r.wrists[0].midpoint(r.wrists[1]);
            let hangs = (hands.z - mid.z).atan2(mid.y - hands.y).to_degrees();
            // Air between the hands and the legs, and between the club and the shoes, whatever the body is like.
            // Left-handed too: a full pocket or a longer shoe is on one side only.
            let room = |p: &Pose, r: &Solved| {
                let m = p.mirror();
                let a = skel.room(p, r, s.make.len, s.make.toe);
                let b = skel.room(&m, &skel.solve(&m, [0.0; 2], [Vec2::ZERO; 2]), s.make.len, -s.make.toe);
                [a[0].min(b[0]), a[1].min(b[1])]
            };
            let tight = |air: f32, least: f32| ((least - air).max(0.0) / 0.005).powi(2);
            let [hands, club] = room(&s.address(), &r);
            let way = if whole { [-0.8, -0.45, 0.4].map(|x| s.stroke(x)).to_vec() } else { vec![] };
            let stroke: f32 = way
                .iter()
                .map(|p| room(p, &skel.solve(p, [0.0; 2], [Vec2::ZERO; 2])))
                .map(|[hands, club]| tight(hands, HANDS) + tight(club, shoes))
                .sum();
            stroke
                + tight(hands, if putt { HANDS + 0.015 } else { HANDS })
                + tight(club, shoes)
                + skel.arms_free(&r).map(|air| tight(air, FREE) * give.2).iter().sum::<f32>()
                + ((r.need[0] - far.0) / 0.005).powi(2)
                + ((r.need[1] - far.1) / 0.010).powi(2)
                + ((hangs - hang) / give.0).powi(2)
                + ((s.lean - lean) / give.1).powi(2)
                + ((skel.knees(&r) - knees) / near).powi(2)
                + [0, 1].map(|h| ((-skel.limb(&r, h).cock - straight).max(0.0) / give.3).powi(2)).iter().sum::<f32>()
                + ((s.tilt - side) / 3.0).powi(2)
        };
        let set = |s: &Self, n: [f32; 4]| {
            let mut s = *s;
            (s.lean, s.dip, s.tilt) = (
                if putt { n[0].clamp(36.0, 52.0) } else { n[0].clamp(35.0, 44.0) },
                n[1].clamp(-0.04, 0.16),
                n[3].clamp(-20.0, 0.0),
            );
            s.stand_off(n[2]);
            s
        };
        let search = |(mut best, mut now): (f32, [f32; 4]), mut step: [f32; 4], fine: f32, whole: bool| {
            while step[0] > fine {
                let mut moved = false;
                for (i, d) in step.into_iter().enumerate().flat_map(|(i, d)| [(i, d), (i, -d)]) {
                    let mut n = now;
                    n[i] += d;
                    let c = cost(&set(self, n), whole);
                    if c < best * 0.999 {
                        (now, best, moved) = (n, c, true);
                    }
                }
                if !moved {
                    step = step.map(|d| d * 0.5);
                }
            }
            (best, now)
        };
        // From near and from far, or it stops at the first stance that will do. Then with the hands past each thigh in a putt.
        let first = [0.06, 0.18, 0.30]
            .map(|off| search((f32::MAX, [lean, self.dip, off, self.tilt]), [5.0, 0.03, 0.06, 4.0], 1.0, false));
        let near = first.into_iter().fold((f32::MAX, [lean, 0.0, 0.3, side]), |a, b| if b.0 < a.0 { b } else { a });
        let (_, now) = search((f32::MAX, near.1), [2.5, 0.015, 0.03, 2.0], 0.1, putt);
        *self = set(self, now);
        self.sink = self.dip;
        for _ in 0..24 {
            let hit = if self.slaps() { self.slap_down(1.0, 1.0) } else { self.key(7) };
            let r = skel.solve(&hit, [0.0; 2], [Vec2::ZERO; 2]);
            if putt || r.need[0].max(r.need[1]) < 0.985 {
                break;
            }
            self.sink += 0.008;
        }
    }

    /// Puts the ball where the club reaches with the end of the grip `off` ahead of the ankles.
    fn stand_off(&mut self, off: f32) {
        self.ball.z = off + (self.make.len * self.angle().cos() + self.make.face.z) / self.size;
    }

    /// Club laid to the ball with the sole flat and the middle of the face
    /// behind it, and the end of the grip at `x`.
    pub(super) fn at_ball(&self, p: &mut Pose, x: f32) {
        self.meet(p, x, 0.0, self.behind());
    }

    /// `lift` raises the club to a ball on a tee, `gap` is the air before the ball.
    pub(super) fn meet(&self, p: &mut Pose, x: f32, lift: f32, gap: f32) {
        let (m, k) = (&self.make, 1.0 / self.size);
        let (s, c) = self.angle().sin_cos();
        let (lay, middle) = (self.lay(), self.tee + BALL);
        let (shaft, whole) = (lay * v(0.0, -s, c), lay * m.face);
        let mut press = Quat::IDENTITY;
        let mut foot = Vec3::ZERO;
        for _ in 0..4 {
            let face = press * whole + Vec3::Y * (lift + m.face.y - whole.y);
            let n = press * lay * v(m.loft.to_radians().cos(), m.loft.to_radians().sin(), 0.0);
            let high = middle - face.y;
            let ahead = (BALL - high * n.y) / n.x + gap;
            foot = self.ball + v(-face.x - ahead, lift + m.face.y - whole.y, -face.z) * k;
            let a = ((x - foot.x) / (m.len * -shaft.y * k)).clamp(-0.35, 0.35).asin();
            press = Quat::from_rotation_z(-a);
        }
        p.shaft = press * shaft;
        p.grip = foot - p.shaft * m.len * k;
        p.club_face = press * Vec3::X;
    }

    /// How much higher or lower than on a gentle slope the ball lies, as in the face of a bunker.
    pub(super) fn steep(&self) -> f32 {
        (self.ball.y - self.ball.y.clamp(-0.12, 0.12)).clamp(-0.45, 0.45)
    }

    /// Steps back from a ball far above the feet, or the belly is in the way of the hands.
    fn away(&self) -> f32 {
        self.steep().max(0.0) * 0.8
    }

    /// The sole lies on the ground, also where that rises to a ball above the feet. A stick with the hands apart
    /// stays steeper, or the upper hand comes into his lap.
    fn lay(&self) -> Quat {
        let gentle = (self.ball.y / self.ball.z).clamp(0.0, 0.12) * if self.stick() { 0.42 } else { 1.0 };
        Quat::from_rotation_x(-gentle - self.steep().max(0.0) * 1.8)
    }

    fn angle(&self) -> f32 {
        self.make.lie.to_radians()
    }

    /// Half the way between the feet, wider for a slap shot.
    fn width(&self) -> f32 {
        let wide = if self.stick() { 0.08 } else { 0.0 };
        wide + match self.club {
            Club::Driver => 0.27,
            c if c.is_wood() => 0.25,
            Club::Putter => 0.15,
            c if c.is_wedge() => 0.17,
            _ => 0.21,
        }
    }

    /// How far the pelvis leans: nearly all of it comes from the hips, the back stays straight.
    fn hinge(&self) -> f32 {
        (self.lean + self.stoop()) * 0.84
    }

    pub(super) fn see_ball(&self) -> Vec3 {
        (self.ball - v(0.0, 1.50, 0.33)).normalize()
    }

    /// Normal of the swing plane. The face always looks along the path.
    pub(super) fn plane(&self) -> Vec3 {
        let a = self.angle();
        v(0.0, a.cos(), a.sin())
    }

    pub(super) fn face(&self, shaft: Vec3) -> Vec3 {
        self.plane().cross(shaft).normalize_or(Vec3::X)
    }

    /// How much deeper the knees bend for a ball below the feet, and how much less for one above them.
    pub(super) fn low(&self) -> f32 {
        // The arms are soft in a putt and give enough.
        let part = match self.club {
            Club::Putter if self.stick() => {
                if self.ball.y > 0.0 {
                    1.0
                } else {
                    0.3
                }
            }
            Club::Putter => 0.0,
            _ => 1.0,
        };
        (if self.ball.y < 0.0 && !self.stick() { 0.5 } else { 0.45 }) * (-self.ball.y).clamp(-0.12, 0.12) * part
            + (-self.steep()).max(0.0) * 0.35
    }

    /// And how much further the chest leans, degrees.
    fn stoop(&self) -> f32 {
        let putt = self.club == Club::Putter;
        (-self.ball.y).clamp(-0.12, 0.12)
            * if self.ball.y > 0.0 && self.stick() {
                90.0
            } else if self.ball.y > 0.0 || putt {
                60.0
            } else {
                35.0
            }
            + self.steep().abs() * if self.ball.y > 0.0 { 20.0 } else { 100.0 }
    }

    pub fn address(&self) -> Pose {
        let w = self.width();
        let putt = self.club == Club::Putter;
        let mut p = stand().with(|p| {
            p.hips = v(0.0, -0.055, if putt { -0.14 } else { -0.110 });
            p.hip = v(0.0, self.hinge(), 0.0);
            p.chest = v(if putt { 3.0 } else { 7.0 }, self.lean + self.stoop(), self.tilt);
            p.look = self.see_ball();
            p.feet = [
                Foot { at: v(w, 0.0, 0.10), yaw: if putt { 4.0 } else { 20.0 }, heel: 0.0 },
                Foot { at: v(-w, 0.0, 0.10), yaw: if putt { -4.0 } else { -10.0 }, heel: 0.0 },
            ];
            p.hands[0].lock = 1.0;
            p.hands[1].lock = 1.0;
            p.putt = f32::from(putt);
            p.swing = 1.0;
            p.bank = self.steep().max(0.0);
            if self.stick() {
                p.spread = if putt { 0.0 } else { 0.04 };
            }
        });
        style_c::address(self, &mut p);
        p.hips.y -= self.dip + self.low();
        p.hips.z += self.ball.y.clamp(-0.12, 0.12) * if self.ball.y > 0.0 && self.stick() { 0.0 } else { 0.2 };
        for f in &mut p.feet {
            f.at.z -= self.away();
        }
        p.hips.z -= self.away();
        self.at_ball(&mut p, self.ball.x + self.ahead());
        match self.style {
            SwingStyle::Punch => style_b::punch_address(self, &mut p),
            SwingStyle::Clockwork => style_b::clock_address(self, &mut p),
            SwingStyle::Aria => {
                style_aria::address(self, &mut p);
                stances::address(self, &mut p);
            }
            _ => stances::address(self, &mut p),
        }
        p
    }

    /// Air between the face and the ball before the swing, so that the player sees the ball
    /// from behind.
    pub fn behind(&self) -> f32 {
        if self.stick() && self.club == Club::Putter { 0.030 } else { 0.020 }
    }

    /// How far the hands are ahead of the ball.
    pub(super) fn ahead(&self) -> f32 {
        match self.club {
            Club::Putter => 0.012,
            Club::Driver => -0.02,
            c if c.is_wood() => 0.0,
            c if c.is_wedge() => 0.035,
            _ => 0.03,
        }
    }

    /// How far the club comes up to a ball on a tee.
    pub(super) fn lift(&self) -> f32 {
        (self.tee + BALL - self.make.face.y).max(0.0)
    }

    fn stick(&self) -> bool {
        self.style == SwingStyle::SlapShot
    }

    pub(super) fn key(&self, n: usize) -> Pose {
        style_c::key(self, n, self.plain_key(n))
    }

    /// Key positions of a full swing.
    fn plain_key(&self, n: usize) -> Pose {
        match self.style {
            SwingStyle::Punch => return style_b::punch(self, n),
            SwingStyle::Clockwork if n == 7 => return style_b::clock_hit(self),
            _ => {}
        }
        let a = self.address();
        let full = match self.style {
            SwingStyle::Elegant => 1.05,
            SwingStyle::Smooth => 0.93,
            _ => 1.0,
        };
        let set = |hips: Vec3, hip: Vec3, chest: Vec3, grip: Vec3, shaft: Vec3| {
            a.with(|p| {
                p.hips = hips - Vec3::Y * if n < 7 { self.dip + self.low() } else { 0.0 } - Vec3::Z * self.away();
                p.hip = v(hip.x * full, hip.y * self.hinge() / 20.0, hip.z);
                p.chest = v(chest.x * full, chest.y + self.lean - 34.0 + self.stoop(), chest.z);
                p.grip = grip;
                p.shaft = shaft.normalize();
                p.club_face = self.face(p.shaft);
                p.taut = 1.0;
                p.flat = 1.0;
                stances::moving(self, p);
            })
        };
        let trail = |p: &mut Pose, heel: f32, yaw: f32, x: f32| {
            p.feet[1].heel = heel;
            p.feet[1].yaw = yaw;
            p.feet[1].at.x += x;
        };
        match n {
            1 => a,
            2 => set(
                v(-0.02, -0.055, -0.10),
                v(-12.0, 17.0, 0.0),
                v(-34.0, 34.0, -2.0),
                if self.club.is_wedge() { v(-0.38, 0.86, 0.44) } else { v(-0.33, 0.88, 0.39) },
                v(-0.97, 0.04, 0.08),
            ),
            3 => {
                set(v(-0.04, -0.055, -0.09), v(-30.0, 16.0, 1.0), v(-68.0, 33.0, 1.0), v(-0.49, 1.17, 0.24), v(0.08, 0.93, -0.36))
            }
            4 => set(
                v(-0.045, -0.05, -0.085),
                v(-46.0, 14.0, 2.0),
                v(-95.0, 30.0, 4.0),
                v(-0.38, 1.51, -0.12),
                v(0.93, 0.02, -0.15),
            )
            .with(|p| {
                p.feet[0].heel = 6.0;
                p.hands[1].elbow = v(0.1, -1.0, 0.1);
            }),
            5 => {
                set(v(0.04, -0.075, -0.08), v(-4.0, 18.0, -2.0), v(-58.0, 34.0, -3.0), v(-0.47, 1.16, 0.19), v(0.02, 0.86, -0.52))
                    .with(|p| p.hands[1].elbow = v(0.2, -0.6, 0.2))
            }
            6 => set(
                v(0.08, -0.06, -0.07),
                v(24.0, 15.0, -4.0),
                v(-18.0, 36.0, -10.0),
                v(-0.19, 0.84, 0.33),
                v(-0.97, 0.03, -0.12),
            )
            .with(|p| trail(p, 8.0, -6.0, 0.0)),
            7 => {
                let mut p = set(v(0.10, -0.03, -0.07), v(40.0, 11.0, -4.0), v(12.0, 35.0, -15.0), Vec3::ZERO, Vec3::NEG_Y);
                p.taut = 0.0;
                p.hips.y -= self.sink + self.low();
                self.meet(&mut p, self.ball.x + self.ahead() + if self.club.is_wood() { 0.03 } else { 0.07 }, self.lift(), 0.0);
                trail(&mut p, 18.0, 0.0, 0.01);
                p
            }
            // After the strike the spine stays over the ball while hips and then chest turn to the target.
            8.. if !self.stick() => self.goes_on(n, &set),
            8 => set(v(0.12, -0.02, -0.07), v(58.0, 8.0, -2.0), v(44.0, 33.0, -16.0), v(0.40, 0.88, 0.40), v(0.90, 0.02, 0.36))
                .with(|p| trail(p, 36.0, 12.0, 0.03)),
            9 => set(v(0.14, 0.0, -0.05), v(76.0, 4.0, 0.0), v(82.0, 22.0, -10.0), v(0.47, 1.26, 0.24), v(0.10, 0.92, -0.32))
                .with(|p| {
                    trail(p, 58.0, 30.0, 0.06);
                    p.look = v(0.86, 0.0, 0.42);
                }),
            // Three quarters of a finish: where a shorter swing ends, and a full one passes.
            10 => self.key(9).mix(&self.key(11), 0.5).with(|p| {
                p.grip = v(0.34, 1.57, -0.07);
                p.shaft = v(-0.21, 0.74, -0.08).normalize();
                p.club_face = v(-1.64, 0.05, -1.03);
                p.taut = 0.0;
                p.flat = 0.0;
            }),
            _ => set(v(0.16, 0.012, -0.02), v(92.0, 0.0, 2.0), v(114.0, 3.0, -2.0), v(0.18, 1.60, -0.30), v(-0.45, -0.50, 0.75))
                .with(|p| {
                    p.taut = 0.0;
                    p.flat = 0.0;
                    p.club_face = v(-0.50, -0.40, -0.70);
                    p.hands[0].elbow = v(1.0, 0.3, 0.0);
                    p.hands[1].elbow = v(0.9, 0.0, 0.3);
                    trail(p, 76.0, 52.0, 0.09);
                    p.look = v(1.0, 0.16, 0.02);
                    p.feet[0].yaw = 34.0;
                }),
        }
    }

    /// The keys after the strike.
    fn goes_on(&self, n: usize, set: &dyn Fn(Vec3, Vec3, Vec3, Vec3, Vec3) -> Pose) -> Pose {
        // Turned by `turn`, leaning towards the ball and back from the target.
        let lean = |turn: f32, ball: f32, back: f32| v(turn, ball, -back);
        let whole = self.lean + self.stoop();
        let full = if self.style == SwingStyle::Elegant { 1.05 } else { 1.0 };
        // Hips, how far they turn and lean, the same for the chest, end of the grip, shaft.
        let one = |hips: Vec3, hip: [f32; 2], chest: [f32; 3], grip: Vec3, shaft: Vec3| {
            set(hips, Vec3::ZERO, Vec3::ZERO, grip, shaft).with(|p| {
                p.hip = lean(hip[0] * full, hip[1] * self.hinge(), 0.0);
                p.chest = lean(chest[0] * full, chest[1] * whole, chest[2]);
            })
        };
        let trail = |p: &mut Pose, heel: f32, yaw: f32, x: f32| {
            p.feet[1].heel = heel;
            p.feet[1].yaw = yaw;
            p.feet[1].at.x += x;
        };
        match n {
            8 => one(v(0.12, -0.03, -0.075), [62.0, 0.52], [40.0, 0.98, 10.0], v(0.40, 0.90, 0.42), v(0.90, 0.02, 0.36))
                .with(|p| trail(p, 32.0, 12.0, 0.03)),
            9 => {
                one(v(0.15, -0.01, -0.06), [84.0, 0.36], [76.0, 0.74, 9.0], v(0.50, 1.38, 0.24), v(0.12, 0.92, -0.30)).with(|p| {
                    trail(p, 56.0, 30.0, 0.06);
                    p.look = v(0.80, -0.12, 0.52);
                })
            }
            10 => self.goes_on(9, set).mix(&self.goes_on(11, set), 0.5).with(|p| {
                p.chest = lean(98.0 * full, 0.36 * whole, 6.0);
                p.grip = v(0.36, 1.60, -0.05);
                p.shaft = v(-0.21, 0.74, -0.08).normalize();
                p.club_face = v(-1.64, 0.05, -1.03);
                p.taut = 0.0;
                p.flat = 0.0;
            }),
            // The club over the lead shoulder, straight back and a little up: there both wrists are at ease.
            _ => one(v(0.16, 0.012, -0.02), [94.0, 0.0], [114.0, 0.08, 3.0], v(0.20, 1.64, -0.38), v(-0.95, 0.22, -0.21)).with(
                |p| {
                    p.taut = 0.0;
                    p.flat = 0.0;
                    p.club_face = v(-0.03, -0.73, -0.68);
                    p.hands[0].elbow = v(1.0, 0.3, 0.0);
                    p.hands[1].elbow = v(0.9, 0.0, 0.3);
                    trail(p, 76.0, 52.0, 0.09);
                    p.look = v(1.0, 0.16, 0.02);
                    p.feet[0].yaw = 34.0;
                },
            ),
        }
    }

    /// Club back by a pull of 0 to 1.1.
    pub fn back(&self, pull: f32) -> Pose {
        if self.club == Club::Putter {
            return self.stroke(-pull.min(1.1));
        }
        if self.slaps() {
            return self.wind_up(pull);
        }
        if self.style == SwingStyle::Clockwork {
            return style_b::clock_back(self, pull);
        }
        if self.style == SwingStyle::Aria {
            return style_aria::back(pull, |n| self.key(n));
        }
        // The lead arm straightens at once.
        let off = self.key(1).mix(&self.key(2), 0.15).with(|p| p.taut = 1.0);
        let keys = [(0.0, self.key(1)), (0.04, off), (0.30, self.key(2)), (0.62, self.key(3)), (1.0, self.key(4))];
        style_d::takeaway(self, pull, play(&keys, pull.min(1.03)))
    }

    /// On the way down: 0 at the top, 1 at the ball.
    pub fn down(&self, k: f32, power: f32) -> Pose {
        if self.club == Club::Putter {
            return self.stroke(self.touch() * k - power * (1.0 - k) * (1.0 - k * 0.4));
        }
        if self.style == SwingStyle::Clockwork {
            return style_b::clock_down(self, k, power);
        }
        let top = if power > 0.92 { self.key(4) } else { self.back(power) };
        let p = power.clamp(0.0, 1.0);
        let keys = [
            (0.0, top),
            (0.42, top.mix(&self.key(5), (p * 0.95).clamp(0.25, 0.95))),
            (0.74, self.key(2).mix(&self.key(6), p.max(0.4))),
            (1.0, self.key(7)),
        ];
        play(&keys, k)
    }

    /// Seconds after the strike.
    pub fn through(&self, t: f32, power: f32) -> Pose {
        if self.club == Club::Putter {
            let s = (t / 0.42).min(1.0);
            let from = self.touch();
            let out = self.stroke(from + (power * 0.95 - from).max(0.0) * (s * std::f32::consts::FRAC_PI_2).sin());
            let look = ((t - 0.5) / 0.6).clamp(0.0, 1.0);
            return out.with(|p| {
                p.look = p.look.lerp(v(0.95, -0.35, 0.25), look);
                p.chest.y -= 5.0 * look;
            });
        }
        if self.slaps() {
            return self.slap_through(t, power);
        }
        match self.style {
            SwingStyle::Punch => return style_b::punch_through(self, t, power),
            SwingStyle::Clockwork => return style_b::clock_through(self, t, power),
            SwingStyle::Aria => return style_aria::through(t, power, |n| self.key(n)),
            _ => {}
        }
        if let Some(p) = style_c::through(self, t, power) {
            return p;
        }
        let p = power.clamp(0.25, 1.0);
        let round = ((p - 0.45) / 0.45).clamp(0.0, 1.0);
        let slow = 1.25 - 0.25 * p;
        let part = |k: f32| (round * 2.0 - k).clamp(0.0, 1.0);
        let short = self.key(9).mix(&self.key(8), 0.35 * (1.0 - round)).mix(&self.key(10), part(0.0));
        let end = short.mix(&self.key(11), part(1.0));
        let settle = end.with(|q| {
            q.grip.y -= 0.03;
            q.chest.y += 1.0;
        });
        let easy = hold_club().with(|q| {
            q.root_yaw = 60.0;
            q.look = v(0.5, 0.12, 0.85);
            // Uphill his leg comes near the club.
            if self.style == SwingStyle::Spring {
                q.grip.x += 0.09;
            }
        });
        let (end, settle, stay) = if self.style == SwingStyle::Elegant {
            // High hands, chest to the target, perfectly still, and a smile.
            let pose = |p: &mut Pose| {
                p.hips = v(0.18, 0.02, 0.0);
                p.chest = v(112.0, -5.0, -3.0);
                p.feet[1].heel = 80.0;
                p.look = v(0.98, 0.14, 0.12);
                p.face = face(&[(SMILE, 0.9), (BROWS, 0.2)]);
            };
            (end.with(pose), end.with(pose).with(|p| p.look = v(0.86, 0.10, 0.5)), 3.4)
        } else {
            (end, settle, 2.3)
        };
        let spring = self.style == SwingStyle::Spring;
        let (end, settle) = if spring {
            // A short finish leaves the arms lower and needs less of it.
            (
                end.mix(
                    &style_b::eased(
                        end,
                        [0.199, 0.005, -0.079, 0.143, 0.104, -0.171, 0.308, -0.179, 0.825, -0.311, -0.984, 0.899],
                        [-0.001, -0.018, -0.002, -0.044, -0.024, -0.073, 0.027, 0.030, 0.003, 0.166, -0.169, -0.043, 0.036],
                    ),
                    part(1.0),
                ),
                settle.mix(
                    &style_b::eased(
                        settle,
                        [0.199, 0.005, -0.079, 0.143, 0.104, -0.171, 0.308, -0.179, 0.825, -0.311, -0.984, 0.899],
                        [-0.001, -0.018, -0.002, -0.044, -0.024, -0.073, 0.027, 0.030, 0.003, 0.166, -0.169, -0.043, 0.036],
                    ),
                    part(1.0),
                ),
            )
        } else {
            (end, settle)
        };
        let flow = self.style == SwingStyle::Flow;
        let (end, settle) = if flow {
            (
                style_b::eased(
                    end,
                    [0.152, -0.056, -0.052, 0.332, -0.030, -0.459, -0.628, 0.089, 0.127, -0.239, -0.237, -0.317],
                    [0.0, 0.0, 0.0, -0.001, -0.003, 0.001, 0.0, -0.002, 0.0, -0.015, 0.0, -0.020, -0.015],
                ),
                style_b::eased(
                    settle,
                    [0.152, -0.056, -0.052, 0.332, -0.030, -0.459, -0.628, 0.089, 0.127, -0.239, -0.237, -0.317],
                    [0.0, 0.0, 0.0, -0.001, -0.003, 0.001, 0.0, -0.002, 0.0, -0.015, 0.0, -0.020, -0.015],
                ),
            )
        } else {
            (end, settle)
        };
        // Over the shoulder and down behind it: half way there the shaft lies level.
        let over = short.mix(&end, 0.5).with(|q| {
            let (a, b) = (short.shaft.normalize_or(Vec3::Y), end.shaft.normalize_or(Vec3::Y));
            q.shaft = a.lerp(b, 0.5).normalize_or(Vec3::NEG_X);
        });
        let keys = [
            (0.0, self.key(7)),
            (0.075 * slow, self.key(7).mix(&self.key(8), 0.55 + 0.45 * p)),
            (0.20 * slow, self.key(8).mix(&self.key(9), 0.35 + 0.65 * p)),
            (0.35 * slow, short),
            (0.46 * slow, over),
            (0.58 * slow, end),
            (0.95 * slow, settle),
            (stay, settle),
            (stay + 1.0, easy),
        ];
        if flow && t > stay {
            let front = style_b::eased(
                easy.with(|q| {
                    q.grip = v(0.30, 1.30, 0.34);
                    q.shaft = v(0.55, 0.60, 0.50).normalize();
                }),
                [0.0, 0.0, 0.0, 0.001, 0.002, 0.0, 0.001, -0.001, -0.004, 0.0, -0.001, 0.001],
                [0.0, 0.0, 0.0, -0.001, -0.001, 0.0, -0.001, 0.0, 0.002, 0.071, 0.047, -0.041, -0.057],
            );
            return play(&[(0.0, settle), (0.5, front), (1.0, easy), (9.0, easy)], t - stay);
        }
        if spring && t > stay {
            let front = style_b::eased(
                easy.with(|q| {
                    q.grip = v(0.30, 1.30, 0.34);
                    q.shaft = v(0.55, 0.60, 0.50).normalize();
                }),
                [-0.021, -0.012, 0.015, -0.095, 0.107, -0.327, -0.348, -1.218, 0.262, -0.216, -0.594, 0.409],
                [0.028, -0.011, 0.007, -0.013, 0.083, -0.026, 0.035, -0.040, -0.002, -0.334, -0.446, -0.416, -0.009],
            );
            return play(&[(0.0, settle), (0.5, front), (1.0, easy), (9.0, easy)], t - stay);
        }
        play(&keys, t)
    }

    /// Where in the stroke the face comes to the ball.
    fn touch(&self) -> f32 {
        // The head hangs 1.5 m below the middle of the shoulders and turns by 0.345 for a full stroke.
        self.behind() / (1.50 * 0.345)
    }

    /// A putt: arms and shoulders as one, `x` from -1.1 to 1.
    fn stroke(&self, x: f32) -> Pose {
        let a = self.address();
        let s = x * 0.30;
        a.with(|p| {
            // Swings about a point between the shoulders.
            let hub = v(p.grip.x, 1.32, 0.16);
            let q = Quat::from_axis_angle(v(0.0, 0.28, 0.96).normalize(), s * 1.15);
            p.grip = hub + q * (p.grip - hub);
            p.shaft = q * p.shaft;
            p.club_face = q * p.club_face;
            p.chest.x += s * 12.0;
            p.chest.z += -s * 16.0;
            p.look = self.see_ball();
        })
    }

    pub fn slaps(&self) -> bool {
        self.stick() && self.club != Club::Putter
    }

    /// Puts the body `x` metres along the way to the ball. Each foot has a way of its own, or it would slide,
    /// and is `up` by a part of a step.
    fn walk(p: &mut Pose, x: f32, feet: [f32; 2], up: [f32; 2]) {
        // A little towards the line as well, so the run comes in at an angle.
        let way = |x: f32| v(x, 0.0, -x * 0.30);
        p.root = way(x);
        for s in 0..2 {
            let f = &mut p.feet[s];
            f.at += way(feet[s]) - way(x) + Vec3::Y * 0.09 * up[s];
            f.heel += 26.0 * up[s];
        }
    }

    /// Steps back while the club goes up: the lead foot to the other one, which then makes room, and the same again.
    /// Between the steps both feet stand. Where the feet are, and how far they are up.
    fn steps(pull: f32) -> ([f32; 2], [f32; 2]) {
        const STEP: f32 = -0.32;
        let part = |from: f32| ((pull - from) / 0.15).clamp(0.0, 1.0);
        let one = |a: f32, b: f32| (STEP * (smooth(part(a)) + smooth(part(b))), ((part(a) + part(b)) * PI).sin().abs());
        let (lead, trail) = (one(0.07, 0.51), one(0.29, 0.73));
        ([lead.0, trail.0], [lead.1, trail.1])
    }

    /// Goes back from the ball and lifts the club like a stick.
    fn wind_up(&self, pull: f32) -> Pose {
        let k = pull.clamp(0.0, 1.05);
        let a = self.address();
        let (feet, up) = Self::steps(k);
        let far = (feet[0] + feet[1]) * 0.5;
        let top = self.key(3).with(|p| {
            p.grip = v(-0.44, 1.24, 0.24);
            p.shaft = v(-0.35, 0.90, -0.26).normalize();
            p.club_face = self.face(p.shaft);
            p.spread = 0.08;
        });
        let mut p = play(&[(0.0, a), (0.04, a.mix(&self.key(2), 0.12)), (0.40, self.key(2)), (1.0, top)], k.min(1.0)).with(|p| {
            p.look = (self.ball - v(far, 1.55, 0.2 - far * 0.3)).normalize();
            // The weight goes over the trail foot, the height stays.
            p.hips.x -= 0.05 * smooth(k);
            p.face[ANGRY] = 0.7 * k;
            p.face[SMIRK] = 0.6 * k;
        });
        Self::walk(&mut p, far, feet, up);
        p
    }

    /// The run to the ball: `k` 0 to 1 at the strike.
    pub fn slap_down(&self, k: f32, power: f32) -> Pose {
        let run = k.clamp(0.0, 1.0);
        let from = Self::steps(power.max(0.35)).0;
        let start = self.wind_up(power.max(0.35)).with(|p| {
            p.root = Vec3::ZERO;
            p.feet = self.address().feet;
        });
        let wide = 0.08;
        let high = self.key(3).mix(&self.key(4), 0.45).with(|p| {
            p.spread = wide;
            p.face[JAW] = 0.8;
        });
        let mut hit = self.key(7).with(|p| {
            p.spread = wide;
            p.hips = v(0.09, -0.01 - self.sink - self.low(), -0.09);
            p.chest = v(20.0, self.lean + 5.0 + self.stoop(), -14.0);
            p.hands[0].elbow = v(0.8, 0.0, 0.5);
            p.hip = v(40.0, self.hinge() * 0.8, -5.0);
            p.face[ANGRY] = 1.0;
            p.face[JAW] = 0.7;
        });
        self.meet(&mut hit, 0.13, self.lift(), 0.0);
        let wild = |p: &mut Pose| {
            p.spread = wide;
            // Past the chest, not along it.
            p.grip += v(0.0, -0.03, 0.10);
            p.face[ANGRY] = 1.0;
            p.face[JAW] = 0.8;
        };
        let keys = [
            (0.0, start),
            (0.42, high),
            (0.54, high.with(|p| p.chest.x -= 4.0)),
            (0.72, self.key(5).with(wild)),
            (0.86, self.key(6).with(wild)),
            (1.0, hit),
        ];
        let mut p = play(&keys, run);
        // Trail foot, lead foot, and the same again: the feet are never further apart than at the ball,
        // and all is down before the blow.
        let part = |a: f32, b: f32| ((run - a) / (b - a)).clamp(0.0, 1.0);
        let (one, two, three, four) = (part(0.0, 0.24), part(0.20, 0.44), part(0.40, 0.64), part(0.58, 0.84));
        let half = |a: f32, b: f32| 1.0 - 0.5 * (smooth(a) + smooth(b));
        let feet = [from[0] * half(two, four), from[1] * half(one, three)];
        let up = [(two * PI).sin() + (four * PI).sin(), (one * PI).sin() + (three * PI).sin()];
        let far = (from[0] + from[1]) * 0.5 * (1.0 - smooth(run * 0.88) / smooth(0.88));
        // A long last step, and the trail heel comes up with the hips.
        let (plant, turn) = (smooth(four), smooth(part(0.76, 1.0)));
        p.feet = self.address().feet;
        p.feet[0].at += v(0.0, 0.0, 0.01) * plant;
        p.feet[0].yaw += 10.0 * plant;
        p.feet[1].at += v(0.18, 0.0, -0.02) * turn;
        p.feet[1].heel = 60.0 * turn;
        Self::walk(&mut p, far, feet, up);
        p.look = (self.ball - v(far, 1.45, 0.25 - far * 0.3)).normalize();
        p
    }

    /// Carried on by the blow: round once more, a stumble, and a hand up to look for the ball.
    fn slap_through(&self, t: f32, power: f32) -> Pose {
        let hit = self.slap_down(1.0, power);
        let q = 0.55 + 0.45 * power.clamp(0.0, 1.0);
        let a = self.key(8).with(|p| {
            p.spread = 0.08;
            p.root.x = 0.20 * q;
            p.feet = hit.feet;
            p.feet[1].at.x -= 0.10 * q;
            p.feet[1].heel = 50.0;
            // The chest stays over the ball while the club goes on.
            p.chest = v(20.0, hit.chest.y - 1.0, -12.0);
            p.hips = hit.hips.lerp(p.hips, 0.35);
            p.look = hit.look;
            p.face[JAW] = 0.9;
            p.face[ANGRY] = 0.9;
        });
        let b = self.key(9).with(|p| {
            p.spread = 0.10;
            p.root.x = 0.45 * q;
            p.root_yaw = 24.0;
            p.hips = v(0.20, -0.10, 0.0);
            // The trail leg swings right round.
            p.feet[0] = Foot { at: v(0.14, 0.0, 0.08), yaw: 40.0, heel: 22.0 };
            p.feet[1] = Foot { at: v(0.0, 0.20, 0.36), yaw: 40.0, heel: 20.0 };
            p.grip = v(0.54, 1.50, 0.20);
            p.hands[1].at = v(0.10, 1.40, 0.46);
            p.shaft = v(0.62, 0.74, -0.24).normalize();
            p.club_face = self.face(p.shaft);
            p.look = v(0.95, 0.1, 0.25);
            p.chest.y = 16.0;
            p.chest.z = -12.0;
            p.face[JAW] = 0.9;
        });
        // Nearly over: one arm wheels, the feet hurry after the body.
        let trip = |x: f32, up: usize, lean: f32, arm: f32| {
            hold_club().with(|p| {
                p.root.x = x * q;
                p.root_yaw = 62.0;
                p.hips = v(0.0, -0.13, 0.06);
                p.chest = v(16.0 * arm, 30.0, lean);
                p.hip = v(0.0, 16.0, lean * 0.5);
                p.feet[up] = Foot { at: v(if up == 0 { 0.16 } else { -0.16 }, 0.24, 0.34), yaw: 8.0, heel: 14.0 };
                p.feet[1 - up] = Foot { at: v(if up == 0 { -0.14 } else { 0.14 }, 0.0, -0.12), yaw: 0.0, heel: 38.0 };
                p.hands[1] = Hand {
                    at: v(-0.58, 1.18 + 0.28 * arm, 0.16 - 0.22 * arm),
                    palm: v(0.0, -1.0, 0.2),
                    fingers: v(-0.9, 0.3 * arm, 0.2),
                    curl: 0.1,
                    ..default()
                };
                p.grip = v(0.52, 1.10 - 0.2 * arm, 0.20);
                p.shaft = v(0.85, 0.25 + 0.3 * arm, 0.25).normalize();
                p.look = v(0.5, 0.05, 0.9);
                p.face = face(&[(SURPRISE, 0.7), (JAW, 0.6)]);
            })
        };
        // The hand opens beside the club, comes back in front of the chest and then goes out to its own side.
        let front = |at: Vec3, k: f32| {
            b.mix(&trip(0.62, 1, -14.0, 1.0), k).with(|p| {
                p.hands[1] = Hand { at, palm: v(0.3, -0.5, -0.4), fingers: v(0.2, 0.3, 0.9), curl: 0.25, ..default() };
            })
        };
        let lets_go = front(v(0.30, 1.40, 0.56), 0.35).with(|p| p.hands[1].lock = 0.40);
        let passes = front(v(-0.14, 1.34, 0.62), 1.0);
        let c = hold_club().with(|p| {
            p.root.x = 1.02 * q;
            p.root_yaw = 66.0;
            p.feet[1].at = v(-0.19, 0.0, 0.02);
            p.feet[0].at = v(0.19, 0.0, 0.18);
            p.hips.y = -0.05;
            p.chest = v(0.0, 13.0, 0.0);
            p.look = v(0.30, 0.20, 0.95);
            // Hand above the eyes.
            p.hands[1] = Hand {
                at: v(-0.10, 1.65, 0.27),
                palm: v(0.0, -1.0, 0.1),
                fingers: v(0.9, 0.05, 0.35),
                curl: 0.1,
                elbow: v(-0.6, 0.6, 0.0),
                ..default()
            };
            p.face = face(&[(SMIRK, 0.7), (JAW, 0.25)]);
        });
        let keys = [
            (0.0, hit),
            (0.10, a),
            (0.32, b),
            (0.45, lets_go),
            (0.60, passes),
            (0.78, trip(0.84, 0, 12.0, -0.6)),
            (0.98, trip(0.98, 1, -8.0, 0.7)),
            (1.32, c),
            (3.0, c),
        ];
        let mut p = play(&keys, t);
        // Each foot stands where it came down until the next step, whatever the body does over it.
        let round = |deg: f32| Quat::from_rotation_y(deg.to_radians());
        let from = |s: usize| hit.root + hit.feet[s].at.with_y(0.0);
        let end = |s: usize| c.root + round(c.root_yaw) * c.feet[s].at;
        let on = v(0.70 * q, 0.0, 0.0) + round(62.0) * v(-0.12, 0.0, 0.20);
        let step = |a: f32, b: f32| ((t - a) / (b - a)).clamp(0.0, 1.0);
        let (lead, first, last) = (step(0.50, 0.80), step(0.12, 0.54), step(0.76, 1.06));
        let ways = [
            from(0).lerp(end(0), smooth(lead)) + Vec3::Y * 0.15 * (lead * PI).sin(),
            from(1).lerp(on, smooth(first)).lerp(end(1), smooth(last))
                + Vec3::Y * (0.20 * (first * PI).sin() + 0.13 * (last * PI).sin()),
        ];
        // The heel comes up before the foot does.
        let heels = [
            40.0 * step(0.30, 0.50) * (1.0 - smooth(lead)),
            (hit.feet[1].heel + 20.0 * step(0.0, 0.12)) * (1.0 - smooth(first)) + 38.0 * step(0.64, 0.76) * (1.0 - smooth(last)),
        ];
        let yaws = [
            hit.feet[0].yaw + (c.root_yaw + c.feet[0].yaw - hit.feet[0].yaw) * smooth(lead),
            hit.feet[1].yaw + (c.root_yaw + c.feet[1].yaw - hit.feet[1].yaw) * smooth(first),
        ];
        for (f, ((way, heel), yaw)) in p.feet.iter_mut().zip(ways.into_iter().zip(heels).zip(yaws)) {
            *f = Foot { at: round(-p.root_yaw) * (way - p.root), yaw: yaw - p.root_yaw, heel };
        }
        p
    }
}

/// Seconds after he comes to the ball in which he calms down before a putt. The player may putt at any time.
pub const DREAM: (f32, f32) = (0.8, 4.0);

/// Eyes shut, a long breath, and a smile, on top of how he stands at the ball.
pub fn breathe(p: &mut Pose, u: f32) {
    let k = smooth((u - DREAM.0) / 0.5) * smooth((DREAM.1 - u) / 0.5);
    if k <= 0.0 {
        return;
    }
    // No higher than his arms reach, or the club comes off the ground.
    p.chest.y -= (1.6 + 0.8 * (u * 2.6).sin()) * k;
    p.look = p.look.lerp(Vec3::new(0.0, 0.25, 1.0), k);
    p.tilt += 8.0 * k;
    (p.face[0], p.face[1]) = (k, k);
    p.face[SMILE] = 0.9 * k;
}

/// Cannot stand still while the club is up: the heels come up in turn, knees and hips give.
/// Hands and club stay where they are.
pub fn itch(p: &mut Pose, pull: f32, t: f32) {
    let k = smooth((pull - 0.35) / 0.4);
    let a = t * 5.0;
    p.hips.x += a.sin() * 0.008 * k;
    p.hips.y += ((a * 2.0).cos() - 1.0) * 0.005 * k;
    for (s, f) in p.feet.iter_mut().enumerate() {
        let up = (a + s as f32 * PI).sin().max(0.0);
        f.heel += up * up * 9.0 * k;
    }
}

/// How quickly somebody goes over to what they feel, seconds after the shot: the club
/// comes down from the shoulder first.
pub fn settle(t: f32) -> f32 {
    1.5 + 12.0 * t.min(0.7)
}

pub(super) fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// How somebody carries themselves whatever they do.
pub fn manner(style: SwingStyle, p: &mut Pose) {
    if matches!(style, SwingStyle::Punch | SwingStyle::Clockwork | SwingStyle::Aria) {
        style_b::carriage(style, p);
    }
    if style == SwingStyle::Drive {
        *p = style_b::eased(
            *p,
            [0.006, 0.002, -0.004, 0.004, 0.024, -0.009, 0.017, 0.520, -0.353, 0.081, -0.087, -0.056],
            [0.0, 0.0, -0.008, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.035, -0.002, 0.007, 0.0],
        );
    }
    if style == SwingStyle::SlapShot {
        // Round back, chin out, feet apart.
        p.chest.y += 13.0;
        p.hips += v(0.0, -0.035, 0.035);
        p.look.y += 0.06;
        p.tilt -= 3.0;
        p.feet[0].at.x += 0.05;
        p.feet[1].at.x -= 0.05;
        p.feet[0].yaw += 10.0;
        p.feet[1].yaw -= 10.0;
        // A hanging arm stays outside the wide jersey.
        for (s, k) in [(0, 1.0), (1, -1.0)] {
            let h = &mut p.hands[s];
            if h.lock < 0.5 && h.at.y < 1.0 && h.at.z < 0.2 && h.at.x * k > 0.0 {
                h.at.x = k * (h.at.x * k).max(0.40);
                h.at.z = h.at.z.max(0.12);
                h.elbow.x += 0.8 * k;
            }
        }
    }
}

/// Weight on one leg and a hand on the hip.
fn pose_hip(p: &mut Pose) {
    p.hips.x -= 0.045;
    p.hip.z -= 7.0;
    p.chest.z += 5.0;
    p.hands[1] = hip_hand(1);
    p.hands[1].at += v(-0.10, 0.0, -0.05);
    p.feet[0] = Foot { at: v(0.10, 0.0, 0.20), yaw: 24.0, heel: 10.0 };
}

fn poised() -> Pose {
    hold_club().with(pose_hip)
}

/// Between shots.
pub fn wait(style: SwingStyle, t: f32) -> Pose {
    if let Some(p) = style_c::wait(style, t) {
        return p;
    }
    let sway = (t * 0.55).sin();
    let mut p = hold_club().with(|p| {
        p.hips.x += 0.018 * sway;
        p.hip.z += 1.6 * sway;
        p.chest.x += 5.0 * (t * 0.37).sin();
        p.look = v(0.35 * (t * 0.31).sin(), -0.03, 1.0);
    });
    match style {
        SwingStyle::Elegant => pose_hip(&mut p),
        SwingStyle::SlapShot => {
            // The club over the shoulder.
            p.grip = v(0.24, 1.18, 0.26);
            p.shaft = v(0.10, 0.62, -0.78).normalize();
            p.face = face(&[(SMIRK, 0.8), (SMILE, 0.3)]);
        }
        SwingStyle::Punch | SwingStyle::Clockwork | SwingStyle::Aria => p = style_b::wait_b(style, t),
        SwingStyle::Whirl | SwingStyle::Flourish => return style_d::wait(style, t),
        SwingStyle::Prowl | SwingStyle::Spring => return style_e::wait(style, t),
        SwingStyle::Drive | SwingStyle::Still => return style_f::wait(style, t),
        SwingStyle::Smooth | SwingStyle::Flow | SwingStyle::Axe => {}
    }
    manner(style, &mut p);
    p
}

/// A hand on the hip.
pub(super) fn hip_hand(s: usize) -> Hand {
    let k = if s == 0 { 1.0 } else { -1.0 };
    Hand {
        at: v(0.21 * k, 0.99, 0.05),
        palm: v(-k, -0.15, 0.0),
        fingers: v(0.0 * k, -0.45, 0.85),
        curl: 0.25,
        elbow: v(0.9 * k, 0.2, -0.5),
        ..default()
    }
}

/// Fingers bent until the tips are in the palm.
const FIST: f32 = 1.4;

pub(super) fn fist(at: Vec3, up: Vec3) -> Hand {
    Hand { at, palm: v(0.0, 0.0, -1.0), fingers: up, curl: FIST, ..default() }
}

pub(super) fn face(list: &[(usize, f32)]) -> [f32; 11] {
    let mut f = [0.0; 11];
    list.iter().for_each(|(i, w)| f[*i] = *w);
    f
}

pub(super) const SMILE: usize = 2;
pub(super) const LAUGH: usize = 3;
pub(super) const FROWN: usize = 4;
pub(super) const ANGRY: usize = 5;
pub(super) const SURPRISE: usize = 6;
pub(super) const SAD: usize = 7;
pub(super) const JAW: usize = 8;
pub(super) const SMIRK: usize = 9;
pub(super) const BROWS: usize = 10;

/// A closed smile, a smile and a laugh that are drawn as whole mouths take turns and never add up. A small smile stays closed.
pub(super) fn drawn(f: &mut [f32; 11]) {
    let glad = (f[SMILE] + f[LAUGH]).min(1.0);
    let k = ((glad - 0.3) / 0.4).clamp(0.0, 1.0);
    let open = k * k * (3.0 - 2.0 * k);
    let share = open / (f[SMILE] + f[LAUGH]).max(1.0);
    f[SMILE] *= share;
    f[LAUGH] *= share;
    f[SMIRK] = f[SMIRK].max(glad * 1.4).min(1.0) * (1.0 - open);
    f[JAW] *= 1.0 - 0.6 * f[LAUGH];
}

/// The face on the picture beside the name.
pub fn portrait(style: SwingStyle) -> [f32; 11] {
    match style {
        SwingStyle::Elegant => face(&[(SMILE, 0.9), (SMIRK, 0.25), (BROWS, 0.15)]),
        SwingStyle::SlapShot => face(&[(SMIRK, 1.0), (SMILE, 0.6), (BROWS, 0.35)]),
        SwingStyle::Punch | SwingStyle::Clockwork | SwingStyle::Aria => style_b::portrait_b(style),
        SwingStyle::Whirl | SwingStyle::Flourish => style_d::portrait(style),
        SwingStyle::Prowl | SwingStyle::Spring => style_e::portrait(style),
        SwingStyle::Drive | SwingStyle::Still => style_f::portrait(style),
        _ => style_c::portrait(style).unwrap_or(face(&[(SMILE, 0.7)])),
    }
}

/// What a golfer does after a shot, seconds since it ended. `n` picks one of several ways.
pub fn feel(style: SwingStyle, f: Feeling, t: f32, n: u32) -> Pose {
    if let Some(p) = style_c::feel(style, f, t, n) {
        return p;
    }
    let mut p = match (style, f) {
        (SwingStyle::SlapShot, Feeling::Record) => show::ride(t),
        (SwingStyle::SlapShot, Feeling::Thrilled) if n % 3 == 1 => show::slide(t),
        (SwingStyle::SlapShot, Feeling::Thrilled) => slap_joy(t),
        (SwingStyle::SlapShot, Feeling::Pleased) => roar(t),
        (SwingStyle::SlapShot, Feeling::Calm) => show::sniff(t),
        (SwingStyle::SlapShot, Feeling::Cross) if boots(style, f, n) => show::boot(t),
        (SwingStyle::SlapShot, Feeling::Cross) => argue(t),
        (SwingStyle::SlapShot, Feeling::Furious) if hurls(style, f, n) => throw_club(t),
        (SwingStyle::SlapShot, Feeling::Furious) => show::snap(t),
        (SwingStyle::Elegant, Feeling::Record) => show::headline(t),
        (SwingStyle::Elegant, Feeling::Thrilled) if n % 3 == 1 => show::kiss(t),
        (SwingStyle::Elegant, Feeling::Thrilled) => star(t),
        (SwingStyle::Elegant, Feeling::Pleased) if n % 3 == 1 => show::hair_flick(t),
        (SwingStyle::Elegant, Feeling::Pleased) => wink(t),
        (SwingStyle::Elegant, Feeling::Calm) => film(t),
        (SwingStyle::Elegant, Feeling::Cross) => shrug(t),
        (SwingStyle::Elegant, Feeling::Furious) => show::composure(t),
        (SwingStyle::Smooth | SwingStyle::Flow | SwingStyle::Axe, Feeling::Record) => show::eureka(t),
        (SwingStyle::Punch | SwingStyle::Clockwork | SwingStyle::Aria, _) => style_b::feel_b(style, f, t),
        (SwingStyle::Whirl | SwingStyle::Flourish, _) => style_d::feel(style, f, t, n),
        (SwingStyle::Prowl | SwingStyle::Spring, _) => style_e::feel(style, f, t),
        (SwingStyle::Drive | SwingStyle::Still, _) => style_f::feel(style, f, t),
        (_, Feeling::Thrilled) => jump(t),
        (_, Feeling::Pleased) => pump(t),
        (_, Feeling::Cross) => shake_head(t),
        (_, Feeling::Furious) => despair(t),
        (_, Feeling::Calm) => nod(t),
    };
    // At rest the club hangs beside the foot, not before the shoe.
    let held = hold_club();
    let rest = (p.shaft.normalize_or(Vec3::Y).dot(held.shaft.normalize()) - 0.97) / 0.03;
    p.shaft = p.shaft.lerp(v(0.42, -0.80, 0.36), smooth(rest) * smooth((t - 1.0) / 0.8) * p.hands[0].lock.clamp(0.0, 1.0));
    manner(style, &mut p);
    p
}

/// The same with less motion: a nod, or a shake of the head.
pub fn little(style: SwingStyle, f: Feeling, t: f32) -> Pose {
    let mut p = if matches!(f, Feeling::Cross | Feeling::Furious) { shake_head(t) } else { nod(t) };
    if matches!(f, Feeling::Record | Feeling::Thrilled | Feeling::Pleased) {
        p.face[SMILE] = 0.9;
    }
    manner(style, &mut p);
    p
}

/// Whether the club flies this time.
pub fn hurls(style: SwingStyle, f: Feeling, n: u32) -> bool {
    style == SwingStyle::SlapShot && f == Feeling::Furious && n.is_multiple_of(2)
}

/// Whether the bag is kicked this time.
pub fn boots(style: SwingStyle, f: Feeling, n: u32) -> bool {
    style == SwingStyle::SlapShot && f == Feeling::Cross && n % 3 == 1
}

/// A run in place with a fist wheeling, then both arms up.
fn slap_joy(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(LAUGH, 1.0), (JAW, 0.7), (BROWS, 0.6)]));
    if t < 1.5 {
        let a = t * 13.0;
        return base.with(|p| {
            let r = v(-0.34, 1.52, 0.18) + v(0.0, a.sin() * 0.24, a.cos() * 0.24);
            p.hands[1] = fist(r, v(0.0, 0.6, 0.6));
            let step = t * 9.5;
            for s in 0..2 {
                let k = (step + s as f32 * PI).sin().max(0.0);
                p.feet[s].at.y = k * 0.26;
                p.feet[s].heel = k * 30.0;
            }
            p.hips.y -= 0.03 - 0.04 * (step * 2.0).sin().abs();
            p.chest = v(12.0 * (step).sin(), 8.0, 4.0 * (step).cos());
            p.grip = v(0.42, 1.10, 0.18);
            p.shaft = v(0.55, 0.78, 0.2);
        });
    }
    let u = t - 1.5;
    let drop = base.with(|p| {
        // Down on one knee, arms wide to the crowd.
        p.hips = v(0.0, -0.40, 0.06);
        p.hip = v(0.0, -4.0, 0.0);
        p.chest = v(0.0, -14.0, 0.0);
        p.look = v(0.0, 0.55, 1.0);
        p.feet[0] = Foot { at: v(0.16, 0.0, 0.36), yaw: 8.0, heel: 0.0 };
        p.feet[1] = Foot { at: v(-0.14, 0.02, -0.34), yaw: 0.0, heel: 72.0 };
        p.hands[1] = fist(v(-0.62, 1.42, 0.16), v(-0.4, 0.9, 0.1));
        p.grip = v(0.58, 1.10, 0.18);
        p.shaft = v(0.42, 0.86, 0.1);
    });
    let up = drop.with(|p| {
        p.hands[1] = fist(v(-0.36, 1.62, 0.18), v(-0.1, 1.0, 0.0));
        p.grip = v(0.40, 1.24, 0.18);
        p.shaft = v(0.10, 0.99, 0.0);
    });
    play(&[(0.0, base.with(|p| p.hips.y = 0.05)), (0.35, drop), (0.8, up), (1.15, drop), (1.5, up), (2.1, drop), (9.0, drop)], u)
}

fn roar(t: f32) -> Pose {
    let base = hold_club();
    let a = base.with(|p| {
        p.hands[1] = fist(v(-0.05, 1.22, 0.24), v(0.6, 0.4, 0.1));
        p.face = face(&[(ANGRY, 0.4), (JAW, 0.8), (SMILE, 0.6)]);
        p.chest = v(0.0, -6.0, 0.0);
        p.look = v(0.2, 0.15, 1.0);
    });
    let b = a.with(|p| {
        p.hands[1] = Hand { palm: v(0.9, 0.0, -0.4), elbow: v(0.0, -0.6, 0.0), ..fist(v(-0.40, 1.50, 0.34), v(0.0, 1.0, 0.1)) };
        p.chest = v(-10.0, 12.0, 3.0);
        p.hips = v(0.0, -0.08, 0.0);
        p.face = face(&[(LAUGH, 0.8), (JAW, 0.6)]);
    });
    play(
        &[
            (0.0, base),
            (0.25, a),
            (0.45, a.with(|p| p.hands[1].at.z += 0.08)),
            (0.6, a),
            (0.95, b),
            (1.2, b.with(|p| p.hands[1].at.y -= 0.12)),
            (1.6, b),
            (2.6, base.with(|p| p.face = face(&[(SMILE, 0.9)]))),
            (9.0, base),
        ],
        t,
    )
}

/// Leans over the grass and tells the ball what it did wrong.
fn argue(t: f32) -> Pose {
    let base = hold_club();
    let lean = base.with(|p| {
        p.chest = v(10.0, 38.0, 0.0);
        p.hip = v(0.0, 18.0, 0.0);
        p.hips = v(0.0, -0.05, -0.12);
        p.look = v(0.1, -0.85, 0.6);
        p.hands[1] =
            Hand { at: v(-0.16, 0.98, 0.62), palm: v(0.6, -0.4, 0.0), fingers: v(0.1, -0.55, 0.85), curl: 0.55, ..default() };
        p.face = face(&[(ANGRY, 1.0), (JAW, 0.5), (FROWN, 0.5)]);
    });
    let poke = lean.with(|p| {
        p.hands[1].at += v(0.02, -0.12, 0.10);
        p.face[JAW] = 0.95;
        p.chest.y += 5.0;
    });
    let arms = base.with(|p| {
        p.chest = v(0.0, -4.0, 0.0);
        p.look = v(0.0, 0.65, 0.8);
        p.hands[1] =
            Hand { at: v(-0.55, 1.10, 0.28), palm: v(0.1, 1.0, 0.2), fingers: v(-0.7, 0.1, 0.6), curl: 0.2, ..default() };
        p.face = face(&[(SAD, 0.7), (JAW, 0.7), (BROWS, 0.8)]);
    });
    play(
        &[
            (0.0, base),
            (0.35, lean),
            (0.55, poke),
            (0.72, lean),
            (0.90, poke),
            (1.08, lean),
            (1.25, poke),
            (1.5, lean),
            (2.0, arms),
            (2.7, arms),
            (3.4, base),
            (9.0, base),
        ],
        t,
    )
}

/// The club leaves his hands. The path of the club is drawn by the caller.
fn throw_club(t: f32) -> Pose {
    let base = hold_club();
    let up = base.with(|p| {
        p.hands[0].lock = 1.0;
        p.hands[1].lock = 1.0;
        // Beside the shoulder like a bat, the lead arm across the chest and under the chin.
        p.grip = v(-0.22, 1.34, 0.42);
        p.shaft = v(-0.45, 0.80, 0.10);
        p.hands[0].elbow = v(0.3, 0.2, 0.9);
        p.hands[1].elbow = v(-0.3, 0.0, 0.0);
        p.chest = v(-38.0, -8.0, 0.0);
        p.feet[0].at = v(0.2, 0.0, 0.26);
        p.feet[1].at = v(-0.18, 0.0, -0.04);
        p.face = face(&[(ANGRY, 1.0), (JAW, 0.8)]);
        p.look = v(0.3, 0.2, 0.9);
    });
    // Up in front of the body, not through it.
    let lift = up.with(|p| {
        p.grip = v(-0.04, 1.20, 0.48);
        p.shaft = v(-0.20, 0.90, 0.30);
        p.chest = v(-10.0, 0.0, 0.0);
    });
    let gone = base.with(|p| {
        p.hands[0].lock = 0.0;
        p.hands[1].lock = 0.0;
        p.hands[0] = Hand { at: v(0.30, 1.20, 0.55), palm: v(0.0, -1.0, 0.0), fingers: v(0.2, 0.1, 1.0), curl: 0.1, ..default() };
        p.hands[1] =
            Hand { at: v(-0.08, 1.22, 0.58), palm: v(0.0, -1.0, 0.0), fingers: v(0.2, 0.1, 1.0), curl: 0.1, ..default() };
        p.chest = v(24.0, 26.0, 0.0);
        p.hips = v(0.04, -0.06, 0.05);
        p.feet[0].at = v(0.2, 0.0, 0.30);
        p.feet[1] = Foot { at: v(-0.16, 0.0, -0.06), yaw: 0.0, heel: 35.0 };
        p.grip = v(0.1, 1.3, 0.8);
        p.face = face(&[(ANGRY, 1.0), (JAW, 1.0)]);
        p.look = v(0.2, 0.1, 1.0);
    });
    let sorry = stand().with(|p| {
        // Hands on the head: that was a good club.
        for s in 0..2 {
            let k = if s == 0 { 1.0 } else { -1.0 };
            p.hands[s] = Hand {
                at: v(0.085 * k, 1.775, 0.0),
                palm: v(-0.25 * k, -1.0, 0.0),
                fingers: v(-0.85 * k, 0.35, -0.25),
                curl: 0.25,
                ..default()
            };
        }
        p.face = face(&[(SURPRISE, 0.8), (SAD, 0.6), (JAW, 0.4)]);
        p.look = v(0.2, 0.05, 1.0);
    });
    // To the head and down again on the outside, past face and shirt.
    let wide = |y: f32, z: f32| {
        sorry.with(|p| {
            for s in 0..2 {
                let k = if s == 0 { 1.0 } else { -1.0 };
                p.hands[s] = Hand {
                    at: v(0.42 * k, y, z),
                    palm: v(-0.6 * k, -0.6, 0.0),
                    fingers: v(0.1 * k, 0.5, 0.8),
                    curl: 0.2,
                    ..default()
                };
            }
        })
    };
    play(
        &[
            (0.0, base),
            (0.24, lift),
            (0.52, up),
            (0.86, up),
            (1.06, gone),
            (1.35, gone),
            (1.65, wide(1.56, 0.26)),
            (1.95, sorry),
            (3.3, sorry),
            (3.8, wide(1.24, 0.30)),
            (4.6, stand()),
            (9.0, stand()),
        ],
        t,
    )
}

/// When the club flies, and for how long.
pub const THROW: (f32, f32) = (0.94, 1.5);

fn star(t: f32) -> Pose {
    let base = poised();
    let high = base.with(|p| {
        p.hands[1] =
            Hand { at: v(-0.34, 1.86, 0.10), palm: v(0.2, 0.0, 1.0), fingers: v(-0.15, 1.0, 0.05), curl: 0.05, ..default() };
        p.grip = v(0.38, 1.38, 0.14);
        p.shaft = v(0.24, 0.95, 0.0);
        p.chest = v(0.0, -8.0, 4.0);
        p.look = v(-0.1, 0.3, 1.0);
        p.hips.y = 0.02;
        p.face = face(&[(LAUGH, 1.0), (BROWS, 0.7), (JAW, 0.35)]);
        p.feet[1] = Foot { at: v(-0.12, 0.0, 0.05), yaw: -10.0, heel: 28.0 };
    });
    let wave = |s: f32| {
        high.with(|p| {
            p.hands[1].at.x += s * 0.09;
            p.hands[1].fingers.x += s * 0.5;
            p.root_yaw = 0.0;
        })
    };
    let hop = high.with(|p| p.hips.y = 0.05);
    play(
        &[
            (0.0, base),
            (0.4, hop),
            (0.65, high),
            (0.9, wave(1.0)),
            (1.1, wave(-1.0)),
            (1.3, wave(1.0)),
            (1.5, wave(-1.0)),
            (1.7, wave(1.0)),
            (2.1, wave(0.0)),
            (3.0, wink(1.2)),
            (9.0, wink(1.2)),
        ],
        t,
    )
}

fn wink(t: f32) -> Pose {
    let base = poised().with(|p| {
        p.hip.z = -4.0;
        p.hips.x = -0.02;
        p.face = face(&[(SMILE, 0.8)]);
    });
    let point = base.with(|p| {
        p.hands[1] =
            Hand { at: v(-0.26, 1.34, 0.52), palm: v(0.3, -0.9, 0.0), fingers: v(0.05, 0.25, 1.0), curl: 0.45, ..default() };
        p.tilt = -8.0;
        p.chest = v(6.0, 0.0, -2.0);
        p.face = face(&[(SMILE, 1.0), (0, 1.0), (SMIRK, 0.4), (BROWS, 0.3)]);
    });
    let soft = point.with(|p| p.face[0] = 0.0);
    play(&[(0.0, base), (0.4, soft), (0.6, point), (0.95, point), (1.1, soft), (1.6, soft), (2.2, base), (9.0, base)], t)
}

/// Holds up her phone and talks to it.
fn film(t: f32) -> Pose {
    let base = poised();
    let up = base.with(|p| {
        p.hands[1] =
            Hand { at: v(-0.30, 1.52, 0.44), palm: v(0.25, 0.0, -1.0), fingers: v(0.3, 0.95, 0.05), curl: 0.35, ..default() };
        p.look = v(-0.42, 0.02, 0.85);
        p.chest = v(-8.0, -3.0, -2.0);
        p.face = face(&[(SMILE, 0.9), (BROWS, 0.3)]);
        p.tilt = 5.0;
    });
    let talk = |j: f32| up.with(|p| p.face[JAW] = j);
    play(
        &[
            (0.0, base),
            (0.5, up),
            (0.8, talk(0.4)),
            (0.95, talk(0.05)),
            (1.1, talk(0.5)),
            (1.25, talk(0.1)),
            (1.4, talk(0.4)),
            (1.6, up),
            (2.4, up),
            (3.2, base),
            (9.0, base),
        ],
        t,
    )
}

/// Seconds in which the phone is in her hand.
pub const PHONE: (f32, f32) = (0.2, 3.0);

fn shrug(t: f32) -> Pose {
    let base = poised();
    let up = base.with(|p| {
        p.hands[1] =
            Hand { at: v(-0.44, 1.12, 0.26), palm: v(0.1, 1.0, 0.1), fingers: v(-0.75, 0.1, 0.6), curl: 0.15, ..default() };
        p.chest = v(0.0, -2.0, 0.0);
        p.tilt = 9.0;
        p.face = face(&[(SMIRK, 0.9), (BROWS, 0.8), (FROWN, 0.2)]);
    });
    let hip = base.with(|p| {
        p.tilt = -4.0;
        p.look = v(0.2, -0.1, 1.0);
        p.face = face(&[(SMIRK, 0.6)]);
    });
    play(&[(0.0, base), (0.4, up), (1.2, up), (1.8, hip), (9.0, hip)], t)
}

fn jump(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(LAUGH, 0.9), (JAW, 0.3), (BROWS, 0.6)]));
    let crouch = base.with(|p| {
        p.hips.y = -0.14;
        p.chest = v(0.0, 18.0, 0.0);
        p.hands[1] = fist(v(-0.34, 0.94, 0.20), v(0.0, 0.6, 0.5));
    });
    let air = base.with(|p| {
        p.root.y = 0.24;
        p.hands[1] = fist(v(-0.28, 1.86, 0.12), v(0.0, 1.0, 0.0));
        p.grip = v(0.34, 1.34, 0.14);
        p.shaft = v(0.18, 0.97, 0.0);
        p.chest = v(0.0, -6.0, 0.0);
        p.feet[0].heel = 40.0;
        p.feet[1].heel = 40.0;
        p.feet[1].at.z = -0.06;
        p.look = v(0.0, 0.35, 1.0);
    });
    let land = crouch.with(|p| {
        p.hips.y = -0.09;
        p.hands[1] = fist(v(-0.32, 1.40, 0.26), v(0.0, 1.0, 0.0));
    });
    play(
        &[
            (0.0, base),
            (0.22, crouch),
            (0.42, air),
            (0.62, land),
            (0.80, crouch),
            (1.0, air),
            (1.2, land),
            (1.6, base.with(|p| p.hands[1] = fist(v(-0.30, 1.30, 0.28), v(0.0, 1.0, 0.1)))),
            (2.6, base),
            (9.0, base),
        ],
        t,
    )
}

fn pump(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(SMILE, 0.9)]));
    let up = base.with(|p| {
        p.hands[1] = fist(v(-0.28, 1.36, 0.32), v(0.0, 1.0, 0.1));
        p.look = v(0.1, 0.05, 1.0);
    });
    let pull = up.with(|p| {
        p.hands[1] = fist(v(-0.34, 1.20, 0.26), v(0.0, 0.8, 0.5));
        p.hips.y = -0.05;
        p.chest = v(-8.0, 10.0, 2.0);
        p.face = face(&[(SMILE, 1.0), (JAW, 0.3), (ANGRY, 0.2)]);
    });
    play(&[(0.0, base), (0.30, up), (0.48, pull), (0.75, pull), (1.3, base), (9.0, base)], t)
}

fn nod(t: f32) -> Pose {
    let base = hold_club().with(|p| p.face = face(&[(SMILE, 0.3)]));
    let down = base.with(|p| p.look = v(0.0, -0.38, 1.0));
    play(&[(0.0, base), (0.5, base), (0.7, down), (0.9, base), (1.1, down), (1.35, base), (9.0, base)], t)
}

fn shake_head(t: f32) -> Pose {
    let base = hold_club().with(|p| {
        p.face = face(&[(FROWN, 0.8), (SAD, 0.4)]);
        p.look = v(0.0, -0.35, 1.0);
        p.chest = v(0.0, 9.0, 0.0);
    });
    let side = |x: f32| base.with(|p| p.look.x = x);
    play(&[(0.0, base), (0.4, side(0.4)), (0.7, side(-0.4)), (1.0, side(0.35)), (1.3, side(-0.3)), (1.6, base), (9.0, base)], t)
}

fn despair(t: f32) -> Pose {
    let base = hold_club();
    let palm = base.with(|p| {
        p.hands[1] =
            Hand { at: v(-0.01, 1.62, 0.415), palm: v(0.1, 0.1, -1.0), fingers: v(0.5, 0.85, 0.14), curl: 0.1, ..default() };
        p.chest = v(0.0, 14.0, 0.0);
        p.look = v(0.0, -0.45, 0.9);
        p.face = face(&[(SAD, 1.0), (0, 0.9), (1, 0.9)]);
    });
    let up = palm.with(|p| {
        p.look = v(0.0, 0.7, 0.75);
        p.chest = v(0.0, -8.0, 0.0);
        p.hands[1] =
            Hand { at: v(-0.40, 1.16, 0.30), palm: v(0.1, 1.0, 0.1), fingers: v(-0.6, 0.1, 0.7), curl: 0.2, ..default() };
        p.face = face(&[(SAD, 0.8), (JAW, 0.6), (BROWS, 0.7)]);
    });
    // Down past the shoulder, not through the chest.
    let past = palm.mix(&up, 0.5).with(|p| {
        p.hands[1].at = v(-0.36, 1.38, 0.42);
    });
    play(&[(0.0, base), (0.4, palm), (1.3, palm), (1.55, past), (1.8, up), (2.5, up), (3.2, base), (9.0, base)], t)
}

/// What people beside the course are doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Watch {
    #[default]
    Idle,
    /// Follow the ball with the eyes.
    Track,
    Clap,
    Cheer,
    Gasp,
    Groan,
    Point,
}

/// How somebody likes to stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Habit {
    #[default]
    Loose,
    Folded,
    Hips,
    Behind,
    Shade,
    /// Weight on one leg, a hand on the hip.
    Lazy,
    /// Over to a neighbour on the left, for a word.
    Lean,
    Clasped,
    /// Films with one hand, or with both.
    Phone,
    Phones,
}

impl Habit {
    pub const HANDS_FREE: [Habit; 8] = {
        use Habit::*;
        [Folded, Lazy, Behind, Shade, Hips, Clasped, Lean, Loose]
    };

    /// For number `i` of a crowd, one that is `free` if there is any. Few have a phone.
    pub fn of(i: usize, seed: u32, free: impl Fn(Habit) -> bool) -> Self {
        if (i + seed as usize % 3) % 11 == 4 {
            return if seed.is_multiple_of(2) { Habit::Phone } else { Habit::Phones };
        }
        let from = seed as usize % 8;
        (0..8).map(|n| Self::HANDS_FREE[(from + n) % 8]).find(|h| free(*h)).unwrap_or_default()
    }

    pub fn films(self) -> bool {
        matches!(self, Habit::Phone | Habit::Phones)
    }

    fn pose(self, p: &mut Pose, r: f32, g: &Girth) {
        let hand = |at, palm, fingers, elbow| Hand { at, palm, fingers, curl: 0.25, elbow, ..default() };
        // Which leg carries the weight.
        let k = if (r * 17.0).fract() < 0.5 { 1.0 } else { -1.0 };
        match self {
            Habit::Loose => rest(p, k),
            Habit::Folded => {
                p.hands[0] = hand(v(-0.075, 1.12, g.front + 0.055), v(0.0, 0.1, -1.0), v(-0.8, 0.6, -0.1), v(0.6, 0.0, 0.2));
                p.hands[1] = hand(v(0.065, 1.155, g.front + 0.095), v(0.0, 0.1, -1.0), v(0.9, 0.45, -0.2), v(-0.6, 0.0, 0.2));
                p.chest.y -= 3.0;
            }
            Habit::Hips => {
                p.hands = [hip_hand(0), hip_hand(1)];
                (p.hands[0].at.x, p.hands[1].at.x) = (g.side + 0.025, -g.side - 0.025);
            }
            Habit::Behind => {
                p.hands[0] = hand(v(0.05, 0.90, -g.back - 0.055), v(0.0, 0.2, 1.0), v(-0.8, -0.6, 0.0), v(0.7, 0.0, -0.5));
                p.hands[1] = hand(v(-0.04, 0.93, -g.back - 0.095), v(0.0, 0.2, 1.0), v(0.8, -0.6, 0.0), v(-0.7, 0.0, -0.5));
                p.chest.y -= 4.0;
            }
            Habit::Shade => {
                p.hands[1] =
                    hand(v(-0.085, g.brow + 0.04, g.brim + 0.055), v(0.1, -1.0, 0.1), v(0.9, 0.25, 0.25), v(-0.7, -0.1, 0.1));
                // The hand goes with the head.
                let turn = Quat::from_rotation_y(p.look.x.atan2(p.look.z).clamp(-0.5, 0.9));
                let h = &mut p.hands[1];
                (h.at, h.palm, h.fingers) = (turn * h.at, turn * h.palm, turn * h.fingers);
                rest(p, k);
            }
            Habit::Lazy => {
                let s = if k > 0.0 { 0 } else { 1 };
                rest(p, k);
                p.hands[s] = hip_hand(s);
                p.hands[s].at.x = (g.side + 0.075) * k;
            }
            Habit::Lean => {
                rest(p, 1.0);
                p.hip.z += 2.0;
                p.chest.z += 6.0;
                p.tilt += 9.0;
                p.hands[1] = hand(v(-0.02, 1.02, g.front + 0.09), v(0.0, 0.0, -1.0), v(0.9, -0.2, 0.0), v(-0.4, 0.0, 0.0));
                p.hands[0] = hand(v(0.03, 0.98, g.front + 0.06), v(0.0, 0.0, -1.0), v(-0.9, -0.2, 0.0), v(0.4, 0.0, 0.0));
            }
            Habit::Clasped => {
                p.hands[0] =
                    hand(v(0.03, 0.94, g.lap.max(g.front) + 0.115), v(-0.3, 0.0, -1.0), v(-0.6, -0.8, 0.0), v(1.0, 0.0, 0.1));
                p.hands[1] =
                    hand(v(-0.03, 0.97, g.lap.max(g.front) + 0.075), v(0.3, 0.0, -1.0), v(0.6, -0.8, 0.0), v(-1.0, 0.0, 0.1));
            }
            Habit::Phone => {
                // The phone leans on the fingers, the thumb is at its near side.
                p.hands[1] = hand(v(-0.10, 1.38, 0.40), v(0.35, 0.0, -1.0), v(0.7, 0.7, 0.2), v(-0.1, -0.5, 0.0));
                rest(p, 1.0);
            }
            Habit::Phones => {
                p.hands = [1.0, -1.0]
                    .map(|k| hand(v(0.115 * k, 1.40, 0.40), v(-k, 0.0, -0.5), v(-0.2 * k, 0.9, 0.45), v(0.1 * k, -0.5, 0.0)));
            }
        }
    }
}

/// Puts the weight on one leg, 1 for the left, and lets the other rest.
fn rest(p: &mut Pose, k: f32) {
    p.hips.x += 0.055 * k;
    p.hips.y -= 0.012;
    p.hip.z -= 4.5 * k;
    p.chest.z += 3.0 * k;
    let free = &mut p.feet[if k > 0.0 { 1 } else { 0 }];
    free.at += v(-0.05 * k, 0.0, 0.07);
    free.yaw -= 12.0 * k;
    p.hands[if k > 0.0 { 0 } else { 1 }].at.x += 0.05 * k;
}

/// A bystander. `r` is a random number that makes everyone different, `t` their own clock.
pub fn bystander(w: Watch, t: f32, r: f32, habit: Habit, g: &Girth, look: Vec3) -> Pose {
    let mut p = stand().with(|p| {
        p.hips.x = 0.012 * (t * (0.5 + r * 0.4)).sin();
        p.hip.z = 1.0 * (t * (0.5 + r * 0.4)).sin();
        p.chest.x = 3.0 * (t * (0.3 + r * 0.2)).sin();
        p.look = look;
        p.feet[0].at.x += (r - 0.5) * 0.06;
        for (hand, k) in p.hands.iter_mut().zip([1.0, -1.0]) {
            hand.at.x = (g.skirt + 0.06).max(0.25) * k;
        }
        p.face = face(&[(SMILE, 0.3 + r * 0.4)]);
    });
    let kind = (r * 5.0) as u32;
    // Whoever films goes on, and does not wave a phone about.
    if habit.films() && w != Watch::Point {
        habit.pose(&mut p, r, g);
        return p;
    }
    // Hands behind the back stay there, or come out to clap.
    let w = if habit == Habit::Behind && w == Watch::Cheer { Watch::Clap } else { w };
    match w {
        Watch::Gasp | Watch::Groan if habit == Habit::Behind => {
            habit.pose(&mut p, r, g);
            p.face = face(if w == Watch::Gasp { &[(SURPRISE, 0.8), (JAW, 0.3)] } else { &[(SAD, 0.8), (FROWN, 0.6)] });
            p.look = if w == Watch::Groan { v(0.0, -0.4, 1.0) } else { look };
        }
        Watch::Idle => habit.pose(&mut p, r, g),
        // Some shade their eyes now.
        Watch::Track => if habit == Habit::Loose { Habit::Shade } else { habit }.pose(&mut p, r, g),
        Watch::Clap => {
            let c = (t * (14.0 + r * 7.0)).sin() * 0.5 + 0.5;
            let y = 1.16 + r * 0.16;
            for s in 0..2 {
                let k = if s == 0 { 1.0 } else { -1.0 };
                p.hands[s] = Hand {
                    at: v(k * (0.025 + c * 0.11), y, g.front + 0.13),
                    palm: v(-k, 0.0, 0.0),
                    fingers: v(-0.1 * k, 0.75, 0.6),
                    curl: 0.08,
                    elbow: v(0.4 * k, 0.0, 0.0),
                    ..default()
                };
            }
            p.face = face(&[(SMILE, 0.9), (LAUGH, r * 0.6)]);
        }
        Watch::Cheer => {
            let hop = (t * (6.5 + r * 2.0)).sin().max(0.0);
            p.root.y = hop * 0.13 * (0.4 + r);
            for s in 0..2 {
                let k = if s == 0 { 1.0 } else { -1.0 };
                let wave = (t * 9.0 + s as f32 * 1.4).sin() * 0.08;
                // Up and away from the head.
                p.hands[s] = fist(v(k * 0.38 + wave, 2.00 + hop * 0.06, 0.14), v(k * 0.2, 1.0, 0.0));
            }
            if kind == 1 {
                p.hands[0] = stand().hands[0];
            }
            p.chest.y = -5.0;
            p.face = face(&[(LAUGH, 1.0), (JAW, 0.6), (BROWS, 0.5)]);
        }
        Watch::Gasp => {
            for s in 0..2 {
                let k = if s == 0 { 1.0 } else { -1.0 };
                p.hands[s] = Hand {
                    at: v((g.ear + 0.02) * k, g.brow - 0.17, 0.21),
                    palm: v(-0.7 * k, 0.0, -0.7),
                    fingers: v(0.1 * k, 1.0, 0.0),
                    curl: 0.1,
                    elbow: v(0.4 * k, 0.0, 0.2),
                    ..default()
                };
            }
            p.chest.y = 6.0;
            p.face = face(&[(SURPRISE, 1.0), (JAW, 0.6)]);
        }
        Watch::Groan => {
            if kind < 3 {
                for s in 0..2 {
                    let k = if s == 0 { 1.0 } else { -1.0 };
                    p.hands[s] = Hand {
                        at: v((g.ear + 0.04) * k, g.brow + 0.06, 0.05),
                        palm: v(-0.4 * k, -0.9, 0.0),
                        fingers: v(-0.7 * k, 0.4, -0.2),
                        curl: 0.2,
                        elbow: v(0.9 * k, 0.7, 0.3),
                        ..default()
                    };
                }
            }
            p.chest.y = 12.0;
            p.look = v(0.0, -0.4, 1.0);
            p.face = face(&[(SAD, 0.8), (FROWN, 0.6)]);
        }
        Watch::Point => {
            p.hands[1] =
                Hand { at: v(-0.18, 1.46, 0.58), palm: v(0.2, -0.9, 0.0), fingers: v(0.1, 0.2, 1.0), curl: 0.6, ..default() };
        }
    }
    p
}
