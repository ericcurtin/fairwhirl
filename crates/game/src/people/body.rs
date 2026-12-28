// SPDX-License-Identifier: Apache-2.0
//! How thick a person is, measured from the model, and a club kept outside of it.

use bevy::prelude::*;
use std::f32::consts::TAU;

const ROUND: usize = 16;
/// Height of one ring, metres.
const RING: f32 = 0.035;
/// Half the thickness of a shaft with a little air.
const SHAFT: f32 = 0.011;
const HEAD: f32 = 0.024;

/// What a tube follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Bone(usize),
    /// Upper arm or forearm of a side.
    Arm(usize, usize),
}

/// The skin and clothes round one bone, as the distance from a line in rings.
#[derive(Clone, Debug)]
pub struct Tube {
    pub part: Part,
    pub name: String,
    /// Start of the line, from the bone, and its axes: along, and two across.
    from: Vec3,
    axes: [Vec3; 3],
    low: f32,
    rings: Vec<[f32; ROUND]>,
    most: f32,
}

impl Tube {
    /// `list` is measured from the bone, in the axes of the resting model.
    pub fn new(part: Part, name: &str, along: Vec3, list: &[Vec3]) -> Option<Self> {
        if list.len() < 12 {
            return None;
        }
        let along = along.normalize_or(Vec3::Y);
        let a = Vec3::X.reject_from(along).try_normalize().unwrap_or(Vec3::Z.reject_from(along).normalize());
        let b = along.cross(a);
        let ends = |d: Vec3| list.iter().map(|p| p.dot(d)).fold((f32::MAX, f32::MIN), |(l, h), x| (l.min(x), h.max(x)));
        let mid = |d: Vec3| (ends(d).0 + ends(d).1) * 0.5;
        // Limbs are measured from the bone, the trunk from its middle.
        let from = if matches!(part, Part::Bone(_)) { a * mid(a) + b * mid(b) } else { Vec3::ZERO };
        let (low, high) = ends(along);
        let mut rings = vec![[0.0f32; ROUND]; ((high - low) / RING).ceil().max(1.0) as usize];
        for p in list {
            let q = *p - from;
            let turn = q.dot(b).atan2(q.dot(a)).rem_euclid(TAU) / TAU * ROUND as f32;
            let r = &mut rings[(((q.dot(along) - low) / RING) as usize).min(((high - low) / RING).ceil().max(1.0) as usize - 1)]
                [turn as usize % ROUND];
            *r = r.max(q.reject_from(along).length());
        }
        // Gaps take the size of their neighbours.
        for r in &mut rings {
            let old = *r;
            for i in 0..ROUND {
                if old[i] == 0.0 {
                    r[i] = (1..ROUND / 2)
                        .map(|n| old[(i + n) % ROUND].max(old[(i + ROUND - n) % ROUND]))
                        .find(|x| *x > 0.0)
                        .unwrap_or(0.0);
                }
            }
        }
        let most = rings.iter().flatten().fold(0.0f32, |a, b| a.max(*b));
        Some(Self { part, name: name.into(), from, axes: [along, a, b], low, rings, most })
    }

    /// How deep a point `thick` in size is inside, and the way out, both from the resting bone.
    pub fn depth(&self, p: Vec3, thick: f32) -> Option<(f32, Vec3)> {
        let q = p - self.from;
        let h = q.dot(self.axes[0]) - self.low;
        if h < -thick || h > self.rings.len() as f32 * RING + thick {
            return None;
        }
        let out = q.reject_from(self.axes[0]);
        let far = out.length();
        if far > self.most + thick {
            return None;
        }
        let turn = out.dot(self.axes[2]).atan2(out.dot(self.axes[1])).rem_euclid(TAU) / TAU * ROUND as f32 - 0.5;
        let up = (h / RING - 0.5).clamp(0.0, self.rings.len() as f32 - 1.0);
        let (i, j) = (turn.rem_euclid(ROUND as f32), up as usize);
        let (i0, i1) = (i as usize % ROUND, (i as usize + 1) % ROUND);
        let ring = |r: &[f32; ROUND]| r[i0] + (r[i1] - r[i0]) * i.fract();
        let r = ring(&self.rings[j]);
        let r = r + (ring(&self.rings[(j + 1).min(self.rings.len() - 1)]) - r) * up.fract();
        (r > 0.0 && r + thick > far).then(|| (r + thick - far, out.normalize_or(self.axes[1])))
    }
}

impl Tube {
    /// Free space between the skin and a point, both from the resting bone.
    fn air(&self, p: Vec3) -> f32 {
        let q = p - self.from;
        let long = self.rings.len() as f32 * RING;
        let h = q.dot(self.axes[0]) - self.low;
        let out = q.reject_from(self.axes[0]);
        let turn = out.dot(self.axes[2]).atan2(out.dot(self.axes[1])).rem_euclid(TAU) / TAU * ROUND as f32 - 0.5;
        let i = turn.rem_euclid(ROUND as f32);
        let r = &self.rings[((h / RING) as usize).min(self.rings.len() - 1)];
        let (a, b) = (r[i as usize % ROUND], r[(i as usize + 1) % ROUND]);
        let side = out.length() - (a + (b - a) * i.fract());
        let past = (-h).max(h - long);
        if past > 0.0 { side.max(0.0).hypot(past) } else { side }
    }
}

/// The least free space between some points, each with a thickness, and parts of the body.
pub fn air(tubes: &[Tube], at: &[Option<Placed>], parts: &[&str], points: impl Iterator<Item = (Vec3, f32)>) -> f32 {
    let near: Vec<_> = tubes.iter().zip(at).filter(|(t, _)| parts.contains(&t.name.as_str())).collect();
    points
        .flat_map(|(p, thick)| {
            near.iter()
                .filter_map(move |(t, at)| at.map(|(pos, turn)| t.air(turn.inverse() * (p - pos)) - thick))
                .collect::<Vec<_>>()
        })
        .fold(f32::MAX, f32::min)
}

/// How deep the deepest of some points, each `thick` in size, is in parts of the body, and the way out.
pub fn deepest(tubes: &[Tube], at: &[Option<Placed>], parts: &[&str], points: &[Vec3], thick: f32) -> Option<(f32, Vec3)> {
    let near = tubes.iter().zip(at).filter(|(t, _)| parts.contains(&t.name.as_str())).filter_map(|(t, at)| Some((t, (*at)?)));
    let deep = near.flat_map(|(t, (pos, turn))| {
        points.iter().filter_map(move |p| t.depth(turn.inverse() * (*p - pos), thick).map(|(deep, out)| (deep, turn * out)))
    });
    deep.max_by(|a, b| a.0.total_cmp(&b.0))
}

/// A club as a line with a head at the end.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub grip: Vec3,
    pub turn: Quat,
    pub long: f32,
    /// How far the head reaches out to the toe.
    pub toe: f32,
    /// How far it goes on above the grip.
    pub over: f32,
    /// How far down each hand holds it, if it does.
    pub held: [Option<f32>; 2],
    /// Air between a wrist and the middle of the club in its own hand. In a putt its end lies along the forearm.
    pub near: f32,
}

/// The deepest place of a club inside somebody.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub deep: f32,
    pub out: Vec3,
    /// Metres down the club.
    pub down: f32,
    #[cfg_attr(not(test), allow(dead_code))]
    pub tube: usize,
}

/// A body part where it is now: the bone, and its turn from rest.
pub type Placed = (Vec3, Quat);

impl Line {
    /// Points along the club, head and all: how far down, where, and how thick it is there.
    fn points(&self) -> impl Iterator<Item = (f32, Vec3, f32)> + Clone {
        let c = *self;
        let whole = c.long + c.over;
        let n = (whole / 0.03).ceil().max(1.0) as usize;
        (0..=n)
            .map(move |i| (whole * i as f32 / n as f32 - c.over, 0.0, SHAFT))
            .chain([(c.long, c.toe * 0.5, HEAD), (c.long, c.toe, HEAD)])
            .map(move |(d, z, thick)| (d, c.grip + c.turn * Vec3::new(0.0, -d, z), thick))
    }

    /// How deep one of its points is in one part of the body, and the way out.
    fn inside(&self, (down, p, thick): (f32, Vec3, f32), t: &Tube, at: &Option<Placed>) -> Option<(f32, Vec3)> {
        // An arm may touch the club where its own hand holds it, but its middle stays out of the wrist.
        let near = matches!(t.part, Part::Arm(s, _) if self.held[s].is_some_and(|h| (down - h).abs() < 0.10));
        let thick = if near { self.near } else { thick };
        let (pos, turn) = at.as_ref()?;
        t.depth(turn.inverse() * (p - *pos), thick)
    }
}

/// Where the club is deepest inside the body.
pub fn touch(tubes: &[Tube], at: &[Option<Placed>], c: &Line) -> Option<Touch> {
    let mut worst: Option<Touch> = None;
    for q in c.points() {
        for (i, (t, at)) in tubes.iter().zip(at).enumerate() {
            let Some((deep, out)) = c.inside(q, t, at) else { continue };
            if worst.is_none_or(|w| deep > w.deep) {
                worst = Some(Touch { deep, out: at.map_or(out, |a| a.1 * out), down: q.0, tube: i });
            }
        }
    }
    worst
}

/// How deep the club is inside the body, but only if that is less than `most`: hundreds of places are tried for one
/// club, and most are worse than one before. `last` is where such a one was caught, by point and tube: the next one
/// is mostly caught there too.
pub fn less_deep(tubes: &[Tube], at: &[Option<Placed>], c: &Line, most: f32, last: &mut (usize, usize)) -> Option<f32> {
    if let Some(q) = c.points().nth(last.0)
        && let Some((deep, _)) = c.inside(q, &tubes[last.1], &at[last.1])
        && deep >= most
    {
        return None;
    }
    let mut worst = 0.0;
    for (i, q) in c.points().enumerate() {
        for (j, (t, at)) in tubes.iter().zip(at).enumerate() {
            let Some((deep, _)) = c.inside(q, t, at) else { continue };
            if deep >= most {
                *last = (i, j);
                return None;
            }
            worst = f32::max(worst, deep);
        }
    }
    Some(worst)
}

/// Turns the club about the hand at `hold`, or moves it, until it is outside.
pub fn clear(tubes: &[Tube], at: &[Option<Placed>], c: &mut Line, hold: f32) -> bool {
    let mut moved = false;
    for _ in 0..10 {
        let Some(t) = touch(tubes, at, c).filter(|t| t.deep > 0.0005) else { break };
        let shaft = c.turn * Vec3::NEG_Y;
        let out = t.out.reject_from(shaft).try_normalize().unwrap_or(shaft.any_orthonormal_vector());
        let deep = (t.deep - 0.0004) / t.out.dot(out).max(0.35);
        let arm = t.down - hold;
        let k = ((arm.abs() - 0.10) / 0.40).clamp(0.0, 1.0);
        let hand = c.grip + shaft * hold;
        if k > 0.0 {
            let q = Quat::from_axis_angle(shaft.cross(out), (deep * k / arm).clamp(-0.3, 0.3));
            c.turn = (q * c.turn).normalize();
        }
        c.grip = hand + out * deep * (1.0 - k) - c.turn * Vec3::NEG_Y * hold;
        moved = true;
    }
    // Caught between two parts.
    if let Some(t) = touch(tubes, at, c).filter(|t| t.deep > 0.003) {
        let mut last = (0, 0);
        *c = escape(c, &t, hold, |c, most| less_deep(tubes, at, c, most, &mut last));
    }
    moved
}

/// The nearest way for a caught club that is free, or the best there is. `deep` tells how deep a club is, if it is less
/// deep than the best so far.
pub fn escape(c: &Line, caught: &Touch, hold: f32, mut deep: impl FnMut(&Line, f32) -> Option<f32>) -> Line {
    let shaft = c.turn * Vec3::NEG_Y;
    let hand = c.grip + shaft * hold;
    let (a, b) = shaft.any_orthonormal_pair();
    let mut best = (caught.deep, *c);
    for far in 0..=10 {
        for i in 0..if far == 0 { 1 } else { 12 } {
            let (y, x) = (i as f32 / 12.0 * TAU).sin_cos();
            for out in [0.0, 0.02, 0.05, 0.10] {
                let turn = (Quat::from_axis_angle(a * x + b * y, far as f32 * 0.08) * c.turn).normalize();
                let grip = hand + caught.out * out - turn * Vec3::NEG_Y * hold;
                let line = Line { grip, turn, ..*c };
                let Some(deep) = deep(&line, best.0) else { continue };
                best = (deep, line);
                if deep < 0.001 {
                    return line;
                }
            }
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A body of upright tubes side by side, some thinner than others.
    fn body() -> (Vec<Tube>, Vec<Option<Placed>>) {
        let tube = |i: usize| Tube {
            part: if i < 6 { Part::Bone(i) } else { Part::Arm(i % 2, 1) },
            name: String::new(),
            from: Vec3::ZERO,
            axes: [Vec3::Y, Vec3::X, Vec3::Z],
            low: 0.0,
            rings: (0..12).map(|r| std::array::from_fn(|k| 0.05 + 0.01 * ((i + r + k) % 5) as f32)).collect(),
            most: 0.09,
        };
        let place = |i: usize| {
            Some((Vec3::new(i as f32 * 0.09 - 0.3, 0.7, 0.05 * (i % 3) as f32), Quat::from_rotation_z(0.1 * i as f32)))
        };
        ((0..8).map(tube).collect(), (0..8).map(place).collect())
    }

    /// The way out before there was a short way to find it.
    fn slowly(c: &Line, caught: &Touch, hold: f32, touch: impl Fn(&Line) -> Option<Touch>) -> Line {
        let mut best = (caught.deep, *c);
        let mut all = vec![];
        escape(c, caught, hold, |l, _| {
            all.push(*l);
            None
        });
        for line in all {
            let deep = touch(&line).map_or(0.0, |t| t.deep);
            if deep < best.0 {
                best = (deep, line);
            }
            if deep < 0.001 {
                return line;
            }
        }
        best.1
    }

    #[test]
    fn a_caught_club_gets_out_the_same_way_as_ever() {
        let (tubes, at) = body();
        let (mut found, mut stuck) = (0, 0);
        for i in 0..400 {
            let r = |k: f32| ((i as f32 + 1.0) * k).sin();
            let c = Line {
                grip: Vec3::new(r(12.9) * 0.3, 1.0 + r(78.2) * 0.3, r(37.7) * 0.15),
                turn: Quat::from_euler(EulerRot::YXZ, r(3.1) * 3.0, r(5.3) * 1.5, r(7.7) * 1.5),
                long: 1.0,
                toe: 0.08,
                over: 0.02,
                held: [Some(0.06), None],
                near: 0.005,
            };
            let Some(t) = touch(&tubes, &at, &c) else { continue };
            let mut last = (0, 0);
            let quick = escape(&c, &t, 0.06, |c, most| less_deep(&tubes, &at, c, most, &mut last));
            let slow = slowly(&c, &t, 0.06, |c| touch(&tubes, &at, c));
            assert_eq!((quick.grip, quick.turn), (slow.grip, slow.turn), "club {i}");
            found += 1;
            stuck += usize::from(touch(&tubes, &at, &quick).is_some_and(|t| t.deep > 0.001));
        }
        // Clubs that get out and clubs that do not.
        assert!(found > 100 && stuck > 10 && stuck < found, "{found} caught, {stuck} stay caught");
    }
}
