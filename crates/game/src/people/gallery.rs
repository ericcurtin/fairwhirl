// SPDX-License-Identifier: Apache-2.0
//! Where spectators stand while somebody plays: out of the line, out of the swing,
//! never right behind the golfer in the picture, and never on top of each other.

use super::{Actor, Who, moves::Habit, rig::Pose};
use crate::{
    app::{Profile, Round, Stage},
    director::{ADDRESS, Director, REPLAY, lens, turned},
    play::Game,
    world::Loaded,
};
use bevy::prelude::*;
use fairwhirl_core::Club;
use glam::DVec2;
use std::f32::consts::{PI, TAU};

/// A spectator's own place and where they are now.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    home: Vec3,
    turn: f32,
    now: Vec3,
    to: Vec3,
    yaw: f32,
    step: f32,
    fresh: bool,
    /// Has a place for this shot.
    set: bool,
}

/// Room a player gets, metres: to each side of the line, around the ball, and behind for the swing.
const SIDE: f32 = 5.0;
const ROUND: f32 = 5.5;
const BEHIND: f32 = 12.0;
const WALK: f32 = 1.7;
/// From one footprint to the next.
pub(super) const STEP: f32 = 0.66;
/// Radians a second.
const TURN: f32 = 3.6;
/// Shoulder to shoulder.
const APART: f32 = 0.85;

/// A shot, for those who watch it.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub ball: Vec3,
    pub ahead: Vec3,
    pub left: bool,
    pub putt: bool,
    /// Width of the picture for a height of 1.
    pub wide: f32,
}

impl Shot {
    /// Metres to the side the golfer looks to, and ahead.
    fn side_and_ahead(&self, p: Vec3) -> Vec2 {
        let (q, f) = (p - self.ball, self.ahead);
        let side = q.dot(Vec3::new(-f.z, 0.0, f.x));
        Vec2::new(if self.left { -side } else { side }, q.dot(f))
    }

    /// Whether the edge of the picture would cut somebody at `p` in half. Far away it does not matter.
    pub fn cuts(&self, p: Vec3) -> bool {
        let (back, side, _, fov) = ADDRESS[self.putt as usize];
        let eye = Vec2::new(side, -back);
        let way = (Vec2::new(0.0, if self.putt { 5.0 } else { 30.0 }) - eye).normalize();
        let q = self.side_and_ahead(p) - eye;
        let half = (lens(fov, self.wide) * 0.5).tan() * self.wide;
        let off = (q.perp_dot(way).abs() - half * q.dot(way)) / half.hypot(1.0);
        q.length() < 25.0 && q.dot(way) > -0.5 && off.abs() < 0.45
    }

    /// Whether somebody at `p` stands right behind the golfer for one of the usual cameras.
    pub fn hides(&self, p: Vec3) -> bool {
        let q = self.side_and_ahead(p);
        let golfer = Vec2::new(if self.putt { -0.5 } else { -0.7 }, 0.0);
        let (back, side, ..) = ADDRESS[self.putt as usize];
        let shown = (0..7).map(|i| after(self.putt, i as f32 - 1.0));
        let replay = Vec2::new(if self.left { -REPLAY.0 } else { REPLAY.0 }, REPLAY.1);
        shown.chain([Vec2::new(side, -back), replay]).any(|eye| {
            let (g, d) = (golfer - eye, q - eye);
            let (near, far) = (g.length(), d.length());
            far > near + 0.8 && far < 60.0 && g.angle_to(d).abs() < 0.40 / near + 0.28 / far
        })
    }
}

/// Where the camera is `t` seconds after a shot: to the side the golfer looks to, and ahead.
fn after(putt: bool, t: f32) -> Vec2 {
    Vec2::from_angle(turned(putt, t)).yx() * 3.4 + Vec2::NEG_X * 0.75
}

pub fn after_shot(t: f32) -> Vec2 {
    after(false, t)
}

/// Where somebody would like to stand.
#[derive(Clone, Copy, Debug)]
pub struct Home {
    at: Vec3,
    seed: u32,
    /// Which model: twins do not stand side by side.
    looks: u32,
}

/// A place for everybody. Who is in the way or behind the golfer moves to the nearest free one.
pub fn places(shot: &Shot, homes: &[Home], free: impl Fn(usize, Vec3) -> bool) -> Vec<Vec3> {
    let clear = |p: Vec3, seed| aside(p, shot.ball, shot.ahead, seed) == p && !shot.hides(p) && !shot.cuts(p);
    let mut out: Vec<Option<Vec3>> = homes.iter().map(|h| clear(h.at, h.seed).then_some(h.at)).collect();
    let mut rest: Vec<usize> = (0..homes.len()).filter(|i| out[*i].is_none()).collect();
    rest.sort_by(|a, b| homes[*a].at.distance_squared(shot.ball).total_cmp(&homes[*b].at.distance_squared(shot.ball)));
    for i in rest {
        let Home { at, seed, looks } = homes[i];
        let from = aside(at, shot.ball, shot.ahead, seed);
        let round = (0..1300).map(|n| {
            let a = n as f32 * 2.399_963 + (seed % 628) as f32 * 0.01;
            from + Vec3::new(a.sin(), 0.0, a.cos()) * (n as f32).sqrt() * 0.5
        });
        let lonely = |p: Vec3| {
            out.iter().zip(homes).filter_map(|(q, h)| Some((q.as_ref()?, h))).all(|(q, h)| {
                let room = if h.looks == looks { APART * 3.0 } else { APART };
                q.xz().distance_squared(p.xz()) > room * room
            })
        };
        let to = round.filter(|p| clear(*p, seed) && lonely(*p)).find(|p| free(i, *p));
        out[i] = Some(to.unwrap_or(from));
    }
    out.into_iter().flatten().collect()
}

/// Sends everybody to their places when a shot begins, or when the player turns round.
pub fn stand(
    (game, round, loaded): (Option<Res<Game>>, Option<Res<Round>>, Option<Res<Loaded>>),
    (profile, director): (Res<Profile>, Res<Director>),
    mut fans: Query<&mut Actor>,
    mut at: Local<Option<(Vec3, f64, bool, f32)>>,
) {
    let (Some(g), Some(round), Some(l)) = (game, round, loaded) else { return };
    if !matches!(g.stage, Stage::Loading | Stage::Flyover | Stage::Aim) {
        return;
    }
    let ball = g.play(round.turn).ball.as_vec3();
    let putt = g.club == Club::Putter;
    let same = at.is_some_and(|(b, h, p, w)| {
        b.distance(ball) < 0.05 && (h - g.heading).abs() < 0.12 && p == putt && (w - director.aspect).abs() < 0.02
    });
    if same && fans.iter().all(|a| a.spot.is_none_or(|s| s.set || s.home.y <= -40.0)) {
        return;
    }
    *at = Some((ball, g.heading, putt, director.aspect));
    let mut fans: Vec<_> =
        fans.iter_mut().filter(|a| matches!(a.who, Who::Fan { .. }) && a.spot.is_some_and(|s| s.home.y > -40.0)).collect();
    let homes: Vec<Home> = fans
        .iter()
        .filter_map(|a| {
            let Who::Fan { seed } = a.who else { return None };
            Some(Home { at: a.spot?.home, seed, looks: a.id.bytes().fold(0, |n, b| n * 31 % 9973 + b as u32) })
        })
        .collect();
    let shot = Shot { ball, ahead: g.aim_dir(), left: profile.settings.left_handed, putt, wide: director.aspect };
    let own: Vec<bool> = fans.iter().map(|a| a.own).collect();
    let to = places(&shot, &homes, |i, p| {
        let q = DVec2::new(p.x as f64, p.z as f64);
        if own[i] { (p - ball).dot(shot.ahead) <= 0.0 && super::act::room(&l.map, ball, q, 2.5) } else { l.map.stands(q) }
    });
    for (a, to) in fans.iter_mut().zip(to) {
        if let Some(s) = &mut a.spot {
            (s.to, s.set) = (to, true);
        }
    }
}

/// Where somebody at `p` goes when a ball at `ball` is played along `f`.
fn aside(p: Vec3, ball: Vec3, f: Vec3, seed: u32) -> Vec3 {
    let r = Vec3::new(-f.z, 0.0, f.x);
    let q = p - ball;
    let (along, side) = (q.dot(f), q.dot(r));
    let need = if along > -1.0 { (SIDE + 0.17 * along.max(0.0)).max(if along < ROUND { ROUND } else { 0.0 }) } else { SIDE };
    if !(-BEHIND..=130.0).contains(&along) || side.abs() > need {
        return p;
    }
    // Those furthest in end up furthest back, so they do not pile up.
    let away = need + 0.3 + (need - side.abs()) * 0.35 + (seed % 7) as f32 * 0.16;
    p + r * (away * if side < 0.0 { -1.0 } else { 1.0 } - side)
}

impl Spot {
    pub fn new(at: &Transform) -> Self {
        let f = at.rotation * Vec3::Z;
        let turn = f.x.atan2(f.z);
        Self {
            home: at.translation,
            turn,
            now: at.translation,
            to: at.translation,
            yaw: turn,
            step: 0.0,
            fresh: true,
            set: false,
        }
    }

    /// Moves on, and says how far the walk has come if there is one.
    pub fn follow(&mut self, game: Option<&Game>, turn: usize, dt: f32) -> Option<f32> {
        let mut face = self.turn;
        if let Some(g) = game {
            let ball = g.ball(turn);
            // The picture cuts to the next shot, and they have walked meanwhile.
            self.fresh |= g.stage == Stage::Flyover || g.stage == Stage::Aim && g.clock < 0.12;
            let d = (ball - self.now).with_y(0.0);
            if d.length() < 140.0 && d.length() > 1.0 {
                face = d.x.atan2(d.z);
            }
        } else {
            self.to = self.home;
        }
        self.go(face, dt)
    }

    #[cfg(test)]
    pub fn now(&self) -> (Vec3, f32) {
        (self.now, self.yaw)
    }

    pub fn arrived(&self) -> bool {
        self.now.xz().distance(self.to.xz()) < 0.04
    }

    /// A new place to go to, or to be at once.
    pub fn send(&mut self, to: Vec3, at_once: bool) {
        self.to = to;
        self.fresh |= at_once;
    }

    /// Walks on, or turns to `face`.
    pub fn go(&mut self, mut face: f32, dt: f32) -> Option<f32> {
        if std::mem::take(&mut self.fresh) {
            (self.now, self.yaw) = (self.to, face);
            return None;
        }
        let d = (self.to - self.now).with_y(0.0);
        let walks = d.length() > 0.04;
        if walks {
            // Turns first, so that nobody walks sideways.
            let turned = (Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos()).dot(d.normalize()) * 1.4 - 0.4).clamp(0.0, 1.0);
            let go = d.normalize() * (WALK * turned * dt).min(d.length());
            self.now += go;
            self.step += go.length() / STEP;
            face = d.x.atan2(d.z);
        }
        let by = (face - self.yaw + PI).rem_euclid(TAU) - PI;
        let by = by * (1.0 - (-dt * if walks { 7.0 } else { 2.2 }).exp());
        let by = by.clamp(-TURN * dt, TURN * dt);
        self.yaw += by;
        // The feet go along with a turn.
        if walks {
            self.step += by.abs() * 0.45;
        }
        walks.then_some(self.step)
    }

    /// Whoever stands still is not touched, so that nothing has to be worked out again.
    pub fn place(&self, t: &mut Mut<Transform>, ground: impl Fn(Vec3) -> f32) {
        let turn = Quat::from_rotation_y(self.yaw);
        if t.translation.distance_squared(self.now.with_y(t.translation.y)) > 1e-8 || t.rotation.angle_between(turn) > 1e-3 {
            **t = Transform { translation: self.now.with_y(ground(self.now)), rotation: turn, scale: t.scale };
        }
    }
}

/// The phone of somebody who films, from the hands: fingers, out of the palm, wrist, and wrist to knuckles. It stands up
/// in one hand, or lies between two.
pub fn phone(habit: Habit, hands: [(Vec3, Vec3, Vec3, f32); 2]) -> Transform {
    let [(f1, n1, a1, l1), (f, n, a, l)] = hands;
    let (up, out, middle) = if habit == Habit::Phones {
        let ends = [a1 + f1 * l1, a + f * l];
        let up = (ends[0] - ends[1]).normalize_or(Vec3::X);
        (up, (n1 + n).reject_from(up), (ends[0] + ends[1]) * 0.5)
    } else {
        (Vec3::Y.reject_from(n), n, a + f * l * 1.05 + n * 0.024)
    };
    let (up, out) = (up.normalize_or(Vec3::Y), out.normalize_or(Vec3::NEG_Z));
    let rotation = Quat::from_mat3(&Mat3::from_cols(up.cross(out).normalize_or(Vec3::X), up, out));
    // The model begins at its lower end.
    let low = if habit == Habit::Phones { LONG } else { LONG - 0.03 };
    Transform { translation: middle - up * low, rotation, ..default() }
}

/// Half as long as a phone is.
const LONG: f32 = 0.076;

/// Legs of somebody walking, `s` in steps.
pub fn walk(p: &mut Pose, s: f32) {
    for (i, foot) in p.feet.iter_mut().enumerate() {
        let a = (s + i as f32).rem_euclid(2.0);
        // On the ground it stays where it is while the body goes on. Then it swings past the other one.
        let u = (a - 1.0).max(0.0);
        let far = if a < 1.0 { 0.5 - a } else { u * u * (3.0 - 2.0 * u) - 0.5 };
        foot.at.z += far * STEP;
        // Off the ground at once, not along it.
        foot.at.y += (u * PI).sin().max(0.0).sqrt() * 0.055;
        foot.heel += if a < 1.0 { ((a - 0.55) / 0.45).max(0.0) } else { (1.0 - u * 1.6).max(0.0) } * 28.0;
    }
    for (i, hand) in p.hands.iter_mut().enumerate() {
        hand.at.z += ((s + i as f32) * PI).cos() * -0.10;
    }
    p.hips.y -= 0.02 + 0.015 * (s * TAU).cos();
    p.look = Vec3::Z;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_foot_on_the_ground_does_not_slide() {
        let at = |s: f32| {
            let mut p = super::super::moves::stand();
            walk(&mut p, s);
            p.feet.map(|f| f.at + Vec3::Z * s * STEP)
        };
        for i in 0..400 {
            let (a, b) = (at(i as f32 * 0.01), at(i as f32 * 0.01 + 0.01));
            let still = (0..2).filter(|f| a[*f].distance(b[*f]) < 1e-3).count();
            let jump = (0..2).map(|f| a[f].distance(b[f])).fold(0.0, f32::max);
            assert!(still > 0 && jump < 0.03, "both feet move at {:.2}, {jump:.3} m", i as f32 * 0.01);
        }
    }

    #[test]
    fn everybody_steps_out_of_the_line() {
        let ball = Vec3::new(40.0, 0.0, -150.0);
        for heading in [0.0f32, 0.7, 2.4, -1.9] {
            let f = Vec3::new(heading.sin(), 0.0, -heading.cos());
            let r = Vec3::new(-f.z, 0.0, f.x);
            for i in 0..4000u32 {
                let p = ball + Vec3::new((i % 80) as f32 * 0.8 - 32.0, 0.0, (i / 80) as f32 * 2.0 - 50.0);
                let q = aside(p, ball, f, i) - ball;
                let (along, side) = (q.dot(f), q.dot(r).abs());
                assert!(q.length() > SIDE - 0.01, "too near the ball: {q}");
                assert!(!(along > 0.0 && along < 130.0 && side < SIDE + 0.17 * along - 0.01), "in the line: {q}");
                // Nobody walks who has no reason to.
                let (a, s) = ((p - ball).dot(f), (p - ball).dot(r).abs());
                assert!(a > -BEHIND - 0.01 && s < 28.0 || aside(p, ball, f, i) == p);
            }
        }
    }

    /// For every tee and shots along every hole, left- and right-handed, for a full swing and a putt.
    #[test]
    fn nobody_stands_right_behind_the_golfer() {
        let (mut all, mut lost) = (0, 0);
        for course in fairwhirl_content::courses() {
            for (i, hole) in course.holes.iter().enumerate() {
                let map = fairwhirl_content::HoleMap::new(hole, fairwhirl_content::hole_seed(&course, i), 0);
                let homes: Vec<_> = map
                    .people
                    .iter()
                    .enumerate()
                    .map(|(n, p)| Home { at: p.pos.as_vec3(), seed: p.seed, looks: n as u32 % 12 })
                    .collect();
                let mut shots: Vec<_> =
                    map.land.tees().iter().flat_map(|t| map.tee_targets().into_iter().map(|to| (t.at, to, false))).collect();
                for left in [150.0, 60.0, 25.0] {
                    let from = map.land.axis().at((map.length() - left).max(30.0));
                    shots.push((from + DVec2::new(6.0, 0.0), map.pin, false));
                }
                shots.push((map.pin + DVec2::new(1.5, 4.0), map.pin, true));
                for (from, to, putt) in shots {
                    for (left, wide) in [(false, 1.78), (true, 1.78), (false, 1.33), (true, 2.28), (false, 0.56)] {
                        let d = (to - from).normalize().as_vec2();
                        let ball = Vec3::new(from.x as f32, 0.0, from.y as f32);
                        let shot = Shot { ball, ahead: Vec3::new(d.x, 0.0, d.y), left, putt, wide };
                        let now = places(&shot, &homes, |_, p| map.stands(DVec2::new(p.x as f64, p.z as f64)));
                        all += now.len();
                        for (n, p) in now.iter().enumerate() {
                            let what = format!("hole {} from {from}, left {left}: {p}", i + 1);
                            assert_eq!(aside(*p, ball, shot.ahead, homes[n].seed), *p, "in the way: {what}");
                            lost += (shot.hides(*p) || shot.cuts(*p)) as usize;
                            let near = now[..n].iter().enumerate().find(|(m, q)| {
                                q.xz().distance(p.xz()) < 0.5 && homes[*m].at.xz().distance(homes[n].at.xz()) > 0.5
                            });
                            assert!(near.is_none(), "in somebody else: {what}");
                        }
                    }
                }
            }
        }
        assert!(lost * 1000 < all, "{lost} of {all} stand behind the golfer");
    }
}
