// SPDX-License-Identifier: Apache-2.0
//! Where the caddie is: at the start of a full shot he stands before the golfer and points, whole in
//! the picture. Then he walks out of it, back to his bag behind the camera.

use super::{act, gallery::Spot};
use crate::{
    app::Stage,
    director::{self, View},
    fx::tee_markers,
    play::Game,
};
use bevy::prelude::*;
use fairwhirl_content::HoleMap;
use fairwhirl_core::{Club, Ground, Surface};
use glam::Vec3Swizzles;

/// Where he points: metres to the side the golfer looks to, and ahead of the ball. Further away in a
/// wide picture, clear of the gauge and of what is said. Left-handed there are panels on that side.
pub fn post(aspect: f32, left: bool) -> Vec2 {
    Vec2::new(
        if left {
            1.50
        } else if aspect > 1.9 {
            2.45
        } else {
            1.58
        },
        -0.3,
    )
}
/// The same, or a place near it when a tee marker would look out half from behind him there. None without one:
/// then he does not come.
pub fn stand(map: &HoleMap, l: &Line, v: &View, aspect: f32) -> Option<Vec2> {
    let first = post(aspect, l.left);
    let ground = |p: Vec3| p.with_y(map.height(p.x as f64, p.z as f64) as f32);
    let across = |mid: Vec3, wide: f32| {
        let r = (mid - v.eye).with_y(0.0).normalize_or(l.ahead).cross(Vec3::Y) * wide;
        let [a, b] = [mid - r, mid + r].map(|p| v.sees(p, aspect).map_or(f32::MAX, |q| q.x));
        (a, b)
    };
    let markers: Vec<_> = (0..map.land.tees().len())
        .filter(|t| map.land.tees()[*t].at.distance(l.ball.as_dvec3().xz()) < 6.0)
        .flat_map(|t| tee_markers(map, t))
        .map(|p| across(ground(Vec3::new(p.x as f32, 0.0, p.y as f32)), 0.10))
        .collect();
    let clear = |p: &Vec2| {
        let at = ground(l.at(*p));
        // Beside him, or behind him as a whole.
        let ((a, b), (c, d)) = (across(at, 0.30), across(at, 0.16));
        markers.iter().all(|m| m.1 < a || m.0 > b || m.0 > c && m.1 < d)
    };
    // Left-handed the panels leave him less room.
    let near = if l.left {
        [(0.05, 0.0), (0.05, 0.3), (-0.05, 0.0), (0.1, 0.6), (0.0, 0.0)]
    } else {
        [0.0, 0.1, 0.2, 0.3, 0.4].map(|x| (x, 0.0))
    };
    near.into_iter().map(|p| first + Vec2::from(p)).find(clear)
}

/// Where he goes first, out of the picture: through its side, so that the edge cuts him for a moment only, and
/// not so near the camera that it cuts his feet.
fn door(aspect: f32, left: bool) -> Vec2 {
    let (back, side, _, fov) = director::stands(false, aspect);
    let ahead = post(aspect, left).y - 0.6;
    Vec2::new(side + (director::lens(fov, aspect) * 0.5).tan() * aspect * (ahead + back) + 0.6, ahead)
}
/// Where he waits, measured the same way: behind the camera.
pub const WAIT: Vec2 = Vec2::new(2.3, -4.9);
/// Seconds he points.
pub const POINTS: f32 = 2.6;
/// Half his width and depth with the arm that points, and his height.
const BODY: Vec3 = Vec3::new(0.34, 1.95, 0.30);

/// A shot as he sees it: the ball, the way ahead, and the side the golfer looks to.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub ball: Vec3,
    pub ahead: Vec3,
    pub side: Vec3,
    pub left: bool,
}

impl Line {
    pub fn new(ball: Vec3, ahead: Vec3, left: bool) -> Self {
        Self { ball, ahead, side: Vec3::new(-ahead.z, 0.0, ahead.x) * if left { -1.0 } else { 1.0 }, left }
    }
    pub fn at(&self, p: Vec2) -> Vec3 {
        self.ball + self.side * p.x + self.ahead * p.y
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Caddie {
    spot: Spot,
    /// Where he points from. He does not run after every small turn of the aim.
    stands: Vec3,
    /// How far that is from the ball, as [`post`].
    post: Vec2,
    key: (Vec3, f32),
    /// Comes into the picture for this shot.
    comes: bool,
    /// On the way out of it.
    gone: bool,
    /// Through the door.
    past: bool,
    /// Out of it.
    out: bool,
}

/// What goes on around him.
#[derive(Clone, Copy, Debug, Default)]
struct Now {
    full: bool,
    early: bool,
    swings: bool,
    /// The picture has cut to something else.
    shown: bool,
}

/// What he does now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Points,
    Stands,
    Walks(f32),
    Waits,
}

/// Whether he can stand before the golfer in this picture, whole, and walk away from there.
pub fn room(map: &HoleMap, l: &Line, v: &View, aspect: f32) -> bool {
    let ground = |p: Vec3| p.with_y(map.height(p.x as f64, p.z as f64) as f32);
    let walks = (0..=6).all(|i| {
        let p = ground(l.at(post(aspect, l.left).lerp(door(aspect, l.left), i as f32 / 6.0)));
        !matches!(map.surface(p.x as f64, p.z as f64), Surface::Water | Surface::Sand)
            && (p.y - l.ball.y).abs() < 0.6
            && map.leaves(p.as_dvec3() + glam::DVec3::Y) <= 0.0
    });
    let Some(at) = stand(map, l, v, aspect) else { return false };
    let foot = ground(l.at(at));
    let corners = (0..8).map(|i| {
        let k = |bit: usize| if i >> bit & 1 == 1 { 1.0 } else { -1.0 };
        foot + l.side * BODY.x * k(0) + l.ahead * BODY.z * k(1) + Vec3::Y * if i & 4 == 4 { BODY.y } else { 0.0 }
    });
    // Left-handed he would stand among the panels: they say more on a slope, and fill a low picture.
    let tee = map.surface(l.ball.x as f64, l.ball.z as f64) == Surface::Tee;
    // Upright there is no width for two.
    walks
        && !director::upright(aspect)
        && (!l.left || tee && aspect < 2.0)
        && corners.into_iter().all(|p| v.sees(p, aspect).is_some_and(|q| q.x.abs() < 0.96 && (-0.68..0.69).contains(&q.y)))
}

impl Caddie {
    pub fn new() -> Self {
        Self {
            spot: Spot::new(&Transform::IDENTITY),
            stands: Vec3::ZERO,
            post: Vec2::ZERO,
            key: (Vec3::MAX, 0.0),
            comes: false,
            gone: false,
            past: false,
            out: false,
        }
    }

    /// Where he is now, and the way he looks.
    pub fn go(&mut self, g: &Game, l: &Line, turn: usize, shown: bool, aspect: f32, dt: f32) -> Does {
        let new = self.key.0.distance(l.ball) > 0.05 || (self.key.1 - aspect).abs() > 0.02;
        if new {
            let v = director::address(g, turn, l.left, aspect);
            self.comes = room(&g.map, l, &v, aspect);
            self.post = stand(&g.map, l, &v, aspect).unwrap_or(post(aspect, l.left));
        }
        let now = Now {
            full: g.club != Club::Putter,
            early: matches!(g.stage, Stage::Loading | Stage::Flyover) || g.stage == Stage::Aim && g.clock < POINTS,
            swings: matches!(g.stage, Stage::Swing | Stage::Flight),
            shown,
        };
        self.step(l, aspect, new, now, dt)
    }

    fn step(&mut self, l: &Line, aspect: f32, new: bool, n: Now, dt: f32) -> Does {
        if new {
            self.key = (l.ball, aspect);
            (self.gone, self.past, self.out) = (false, false, false);
        }
        let [post, door, wait] = [self.post, door(aspect, l.left), WAIT].map(|p| l.at(p));
        if new || self.stands.distance(post) > 0.5 {
            self.stands = post;
        }
        // Whoever swings early has him standing still beside them.
        let stays = n.swings && !self.gone && !new;
        let here = self.comes && n.full && !self.gone && !n.shown && (n.early || stays);
        self.gone |= !here;
        self.out |= n.shown || new && !here;
        // Out of the picture he goes round with the golfer.
        let (to, face) = match here {
            true => (self.stands, -l.side * 0.8 - l.ahead * 0.62),
            false => (if self.past || self.out { wait } else { door }, l.ball - wait),
        };
        self.spot.send(to, new || self.out);
        let step = self.spot.go(face.x.atan2(face.z), dt);
        if !here && self.spot.arrived() {
            self.out |= self.past;
            self.past = true;
        }
        match step {
            Some(s) => Does::Walks(s),
            None if !here => Does::Waits,
            None if n.early => Does::Points,
            None => Does::Stands,
        }
    }

    pub fn place(&self, t: &mut Mut<Transform>, ground: impl Fn(Vec3) -> f32) {
        self.spot.place(t, ground);
    }
}

/// Whether a bag can lie at `p`: not on a green.
pub fn bag_lies(map: &HoleMap, p: Vec3) -> bool {
    !matches!(map.surface(p.x as f64, p.z as f64), Surface::Green | Surface::Water | Surface::Sand)
}

/// His own bag is there to be kicked, but only when the picture has cut to the golfer.
pub fn show_bag(d: Res<director::Director>, bag: Res<act::Bag>, mut q: Query<(&act::Stood, &mut Visibility)>) {
    let want = if bag.there && d.on_golfer() { Visibility::Inherited } else { Visibility::Hidden };
    for (s, mut vis) in &mut q {
        if s.is_bag() {
            vis.set_if_neq(want);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// He walks out, or stands still while somebody swings early, and never jumps where he can be seen.
    #[test]
    fn the_caddie_never_vanishes() {
        let (dt, l) = (1.0 / 60.0, Line::new(Vec3::ZERO, Vec3::NEG_Z, false));
        let run = |swing: f32| {
            let mut c = Caddie::new();
            (c.comes, c.post) = (true, post(1.78, false));
            let mut was: Option<(Vec3, f32)> = None;
            for i in 0..600 {
                let t = i as f32 * dt;
                let n = Now { full: true, early: t < POINTS && t < swing, swings: t >= swing, shown: false };
                c.step(&l, 1.78, i == 0, n, dt);
                let at = c.spot.now();
                let (step, turn) = was.map_or((0.0, 0.0), |w| {
                    let by = (w.1 - at.1 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    (w.0.distance(at.0), by.abs() / dt)
                });
                assert!(step < 0.05, "swing at {swing}: jumps {step:.2} m at {t:.2} s");
                assert!(c.out || turn < 4.0, "swing at {swing}: turns {turn:.1} radians a second at {t:.2} s");
                was = Some(at);
            }
            was.unwrap().0
        };
        assert!(run(9.0).distance(l.at(WAIT)) < 0.1, "he does not leave");
        assert!(run(1.0).distance(l.at(post(1.78, false))) < 0.1, "he walks about in a swing");
        assert!(run(3.0).distance(l.at(WAIT)) < 0.1, "he stops half way out");
    }

    #[test]
    fn the_caddie_stands_still_while_the_aim_turns_a_little() {
        let mut c = Caddie::new();
        (c.comes, c.post) = (true, post(1.78, false));
        let n = || Now { full: true, early: true, swings: false, shown: false };
        for i in 0..90 {
            let turn = Quat::from_rotation_y((i as f32 * 0.01).min(0.2));
            let l = Line::new(Vec3::ZERO, turn * Vec3::NEG_Z, false);
            assert!(!matches!(c.step(&l, 1.78, i == 0, n(), 1.0 / 60.0), Does::Walks(_)), "he walks after {i} frames");
        }
    }

    /// Seconds in which the edge of the picture cuts somebody who walks along `way`.
    fn cut(aspect: f32, left: bool, way: &[Vec2]) -> f32 {
        let l = Line::new(Vec3::ZERO, Vec3::NEG_Z, left);
        let (back, side, up, fov) = director::stands(false, aspect);
        let eye = l.at(Vec2::new(side, -back)) + Vec3::Y * up;
        let v = View { eye, look: l.ahead * 30.0 - Vec3::Y * 1.0, fov };
        let (dt, mut time) = (1.0 / 60.0, 0.0);
        for leg in way.windows(2) {
            let (a, b) = (l.at(leg[0]), l.at(leg[1]));
            let go = (b - a).normalize();
            let n = (a.distance(b) / (1.7 * dt)) as usize;
            for i in 0..n {
                let at = a + go * 1.7 * dt * i as f32;
                let body = (0..8).map(|c| {
                    let k = |bit: usize| if c >> bit & 1 == 1 { 1.0 } else { -1.0 };
                    at + go * 0.26 * k(0) + go.cross(Vec3::Y) * 0.27 * k(1) + Vec3::Y * if c & 4 == 4 { 1.8 } else { 0.0 }
                });
                let sees = |p| v.sees(p, aspect).is_some_and(|q: Vec2| q.x.abs() < 1.0 && q.y.abs() < 1.0);
                let n = body.filter(|p| sees(*p)).count();
                time += if n > 0 && n < 8 { dt } else { 0.0 };
            }
        }
        time
    }

    /// The edge of the picture cuts him for a moment only, in every shape of it.
    #[test]
    fn the_caddie_is_out_of_the_picture_quickly() {
        for left in [false, true] {
            // Left-handed there is no room for him in a wide picture.
            for aspect in [1.33, 1.6, 1.78, 1.95, 2.28, 2.39].into_iter().filter(|a| !left || *a < 2.0) {
                let now = cut(aspect, left, &[post(aspect, left), door(aspect, left), WAIT]);
                let before = cut(aspect, left, &[Vec2::new(1.58, -0.3), WAIT]);
                println!("cut at {aspect}, left {left}: {now:.2} s, straight to his bag {before:.2} s");
                assert!(now < 0.6, "cut by the edge for {now:.2} s at {aspect}, left {left}");
            }
        }
    }
}
