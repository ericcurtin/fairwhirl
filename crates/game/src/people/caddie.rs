// SPDX-License-Identifier: Apache-2.0
//! Where the caddie is: at the start of a full shot he stands before the golfer and points, whole in
//! the picture. Then he walks out of it, back to his bag behind the camera.

use super::{act, gallery::Spot};
use crate::{
    app::Stage,
    director::{self, View},
    play::Game,
};
use bevy::prelude::*;
use fairwhirl_content::HoleMap;
use fairwhirl_core::{Club, Ground, Surface};

/// Where he points: metres to the side the golfer looks to, and ahead of the ball. Further away in a
/// wide picture, clear of the gauge and of what is said. Left-handed there are panels on that side.
pub fn post(aspect: f32, left: bool) -> Vec2 {
    let side = if left { 1.50 } else { 1.58 + ((aspect - 1.8) / 0.4).clamp(0.0, 1.0) * 0.62 };
    Vec2::new(side, -0.3)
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
    key: (Vec3, f32),
    /// Comes into the picture for this shot.
    comes: bool,
    /// On the way out of it.
    gone: bool,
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
        let p = ground(l.at(post(aspect, l.left).lerp(WAIT, i as f32 * 0.1)));
        !matches!(map.surface(p.x as f64, p.z as f64), Surface::Water | Surface::Sand)
            && (p.y - l.ball.y).abs() < 0.6
            && map.leaves(p.as_dvec3() + glam::DVec3::Y) <= 0.0
    });
    let foot = ground(l.at(post(aspect, l.left)));
    let corners = (0..8).map(|i| {
        let k = |bit: usize| if i >> bit & 1 == 1 { 1.0 } else { -1.0 };
        foot + l.side * BODY.x * k(0) + l.ahead * BODY.z * k(1) + Vec3::Y * if i & 4 == 4 { BODY.y } else { 0.0 }
    });
    // Left-handed he would stand among the panels: they say more on a slope, and fill a low picture.
    let tee = map.surface(l.ball.x as f64, l.ball.z as f64) == Surface::Tee;
    walks
        && (!l.left || tee && aspect < 2.0)
        && corners.into_iter().all(|p| v.sees(p, aspect).is_some_and(|q| q.x.abs() < 0.96 && (-0.68..0.69).contains(&q.y)))
}

impl Caddie {
    pub fn new() -> Self {
        Self { spot: Spot::new(&Transform::IDENTITY), key: (Vec3::MAX, 0.0), comes: false, gone: false, out: false }
    }

    /// Where he is now, and the way he looks.
    pub fn go(&mut self, g: &Game, l: &Line, turn: usize, shown: bool, aspect: f32, dt: f32) -> Does {
        let new = self.key.0.distance(l.ball) > 0.05 || (self.key.1 - aspect).abs() > 0.02;
        if new {
            self.comes = room(&g.map, l, &director::address(g, turn, l.left), aspect);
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
            (self.gone, self.out) = (false, false);
        }
        let (post, wait) = (l.at(post(aspect, l.left)), l.at(WAIT));
        // Whoever swings early has him standing still beside them.
        let stays = n.swings && !self.gone && !new;
        let here = self.comes && n.full && !self.gone && !n.shown && (n.early || stays);
        self.gone |= !here;
        self.out |= n.shown || new && !here;
        // Out of the picture he goes round with the golfer.
        let (to, face) = if here { (post, -l.side * 0.8 - l.ahead * 0.62) } else { (wait, l.ball - wait) };
        self.spot.send(to, new || self.out);
        let step = self.spot.go(face.x.atan2(face.z), dt);
        self.out |= !here && self.spot.arrived();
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
            c.comes = true;
            let mut was: Option<Vec3> = None;
            for i in 0..600 {
                let t = i as f32 * dt;
                let n = Now { full: true, early: t < POINTS && t < swing, swings: t >= swing, shown: false };
                c.step(&l, 1.78, i == 0, n, dt);
                let at = c.spot.now();
                let step = was.map_or(0.0, |w| w.distance(at));
                assert!(step < 0.05, "swing at {swing}: jumps {step:.2} m at {t:.2} s");
                was = Some(at);
            }
            was.unwrap()
        };
        assert!(run(9.0).distance(l.at(WAIT)) < 0.1, "he does not leave");
        assert!(run(1.0).distance(l.at(post(1.78, false))) < 0.1, "he walks about in a swing");
        assert!(run(3.0).distance(l.at(WAIT)) < 0.1, "he stops half way out");
    }
}
