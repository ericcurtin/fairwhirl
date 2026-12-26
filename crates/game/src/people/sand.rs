// SPDX-License-Identifier: Apache-2.0
//! Every steep lie in the bunkers of every hole: hands on the club, its sole at the ball, and nobody on their knees.

use super::{
    drill::{DT, everybody, stances},
    swing_pose,
};
use crate::play::Motion;
use bevy::{math::DVec2, prelude::*};
use fairwhirl_content::{HoleMap, courses, hole_seed, terrain::world};
use fairwhirl_core::{Ground, Surface};

use std::collections::BTreeMap;

/// Rise a metre from which a lie is steep: 6 degrees.
const STEEP: f32 = 0.105;
/// And from which it is the wall of a bunker, where nobody stands: 25 degrees.
const WALL: f32 = 0.47;
/// Lies whose rise differs by less than this count as the same.
const SAME: f32 = 0.04;

/// A ball in the sand, and which way the pin is.
struct Lie {
    hole: usize,
    ball: DVec2,
    to_pin: Vec3,
}

/// The rise at a place towards the pin and to the right.
fn rise(map: &HoleMap, p: DVec2, ahead: Vec3) -> Vec2 {
    let high = |v: Vec3| map.height(p.x + v.x as f64, p.y + v.z as f64) as f32;
    let right = Vec3::new(-ahead.z, 0.0, ahead.x);
    Vec2::new(high(ahead * 0.4) - high(ahead * -0.4), high(right * 0.4) - high(right * -0.4)) / 0.8
}

/// One of every kind of steep lie of a hole.
fn lies(map: &HoleMap, hole: usize, bunkers: impl Iterator<Item = (DVec2, f64)>) -> Vec<Lie> {
    let mut all = BTreeMap::new();
    for (middle, size) in bunkers {
        let n = (size / 0.5).ceil() as i32;
        for (i, j) in (-n..=n).flat_map(|i| (-n..=n).map(move |j| (i, j))) {
            let ball = middle + DVec2::new(i as f64, j as f64) * 0.5;
            if map.surface(ball.x, ball.y) != Surface::Sand {
                continue;
            }
            let to = (map.pin - ball).normalize_or(DVec2::X);
            let to_pin = Vec3::new(to.x as f32, 0.0, to.y as f32);
            let r = rise(map, ball, to_pin);
            if (STEEP..WALL).contains(&r.length()) {
                all.entry(((r / SAME).round().as_ivec2()).to_array()).or_insert(Lie { hole, ball, to_pin });
            }
        }
    }
    all.into_values().collect()
}

#[test]
fn steep_lies_in_the_sand() {
    let course = &courses()[0];
    let maps: Vec<HoleMap> = course.holes.iter().enumerate().map(|(i, h)| HoleMap::new(h, hole_seed(course, i), 0)).collect();
    let all: Vec<Lie> = maps
        .iter()
        .enumerate()
        .flat_map(|(i, map)| {
            let bunkers = course.holes[i].bunkers.iter();
            lies(map, i, bunkers.map(|b| (world(b.at()), b.size().0.max(b.size().1) + 2.0)))
        })
        .collect();
    assert!(all.len() > 50, "only {} steep lies found", all.len());
    let bad = std::sync::Mutex::new(BTreeMap::<String, (usize, f32, String)>::new());
    everybody(|g, name, skel| {
        // The wedge, the only club for such a place.
        let own = stances(g, skel)[3];
        let k = skel.size;
        for (lie, left) in all.iter().flat_map(|l| [(l, false), (l, true)]) {
            let map = &maps[lie.hole];
            // As the game puts them there.
            let (f, r) = (lie.to_pin, Vec3::new(-lie.to_pin.z, 0.0, lie.to_pin.x));
            let turn = Quat::from_mat3(&if left { Mat3::from_cols(-f, Vec3::Y, -r) } else { Mat3::from_cols(f, Vec3::Y, r) });
            let mirror = |v: Vec3| if left { Vec3::new(-v.x, v.y, v.z) } else { v };
            let high = |p: Vec3| map.height(p.x as f64, p.z as f64) as f32;
            let ball = Vec3::new(lie.ball.x as f32, 0.0, lie.ball.y as f32);
            let ball = ball.with_y(high(ball));
            let at = ball - turn * mirror(own.ball) * k;
            let at = at.with_y(high(at));
            let mut st = own;
            st.ball.y = (ball.y - at.y) / k;
            let ground = |p: Vec3| high(at + turn * p) - at.y;
            let want = swing_pose(&st, st.style, Motion::Address, 0.0).0;
            let want = if left { want.mirror() } else { want };
            let under = |f: Vec3| ground(f * k).clamp(-0.4, 0.4);
            let feet = want.feet.map(|f| under(f.at));
            let slope = want.feet.map(|f| {
                let way = |v: Vec3| (ground(f.at * k + v * 0.1) - ground(f.at * k - v * 0.1)) / 0.2;
                Vec2::new(way(Vec3::X), way(Vec3::Z)).clamp_length_max(0.6)
            });
            let mut pose = want;
            let whole = want.with(|p| (p.long, p.toe) = (st.make.len, if left { -st.make.toe } else { st.make.toe }));
            let s = skel.go_on(&whole, &mut pose, feet, slope, [Vec2::ZERO; 2], 7.0, DT);
            let rise = rise(map, lie.ball, lie.to_pin);
            let say = |what: &str, size: f32, most: f32| {
                if size > most {
                    let note = format!("hole {}, left {left}, rise {rise:.2} at {:.1}", lie.hole + 1, lie.ball);
                    let mut bad = bad.lock().unwrap();
                    let b = bad.entry(format!("{name} {what}")).or_default();
                    b.0 += 1;
                    if size > b.1 {
                        (b.1, b.2) = (size, note);
                    }
                }
            };
            // Hands: where the club wants the wrists, and where they are.
            for h in 0..2 {
                let hold = skel.hold(&whole, h).expect("a hand");
                say("hand off the club, mm", s.hands[h].distance(s.grip + s.club * hold.wrist) * 1000.0, 12.0);
            }
            // The face at the ball: as far from it as it stands on level ground, and the sole neither in the sand nor over it.
            let hand = Vec3::new(1.0, 1.0, if left { -1.0 } else { 1.0 });
            let face = s.grip + s.club * (st.make.in_club() * hand);
            let to = turn.inverse() * (ball - at) + Vec3::Y * 0.02135 - face;
            say("head from the ball, mm", to.length() * 1000.0, 75.0);
            for h in 0..2 {
                let knee = skel.knee(&s, h);
                say("knee near the ground, mm short of 250", 250.0 - (knee.y - ground(knee)) * 1000.0, 0.0);
            }
            say("bend of the knees", skel.knees(&s), 95.0);
        }
    });
    let bad = bad.into_inner().unwrap();
    let list: Vec<_> = bad.iter().map(|(k, (n, size, note))| format!("{k}: {size:.0}, {n} lies, {note}")).collect();
    println!("{} steep lies, both hands", all.len());
    assert!(list.is_empty(), "in the sand:\n{}", list.join("\n"));
}
