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

/// Where the club is deepest inside the body.
pub fn touch(tubes: &[Tube], at: &[Option<Placed>], c: &Line) -> Option<Touch> {
    let whole = c.long + c.over;
    let n = (whole / 0.03).ceil().max(1.0) as usize;
    let points = (0..=n)
        .map(|i| (whole * i as f32 / n as f32 - c.over, 0.0, SHAFT))
        .chain([(c.long, c.toe * 0.5, HEAD), (c.long, c.toe, HEAD)])
        .map(|(d, z, thick)| (d, c.grip + c.turn * Vec3::new(0.0, -d, z), thick));
    let mut worst: Option<Touch> = None;
    for (down, p, thick) in points {
        for (i, (t, at)) in tubes.iter().zip(at).enumerate() {
            // An arm may touch the club where its own hand holds it, but its middle stays out of the wrist.
            let near = matches!(t.part, Part::Arm(s, _) if c.held[s].is_some_and(|h| (down - h).abs() < 0.10));
            let thick = if near { c.near } else { thick };
            let Some((pos, turn)) = at else { continue };
            let Some((deep, out)) = t.depth(turn.inverse() * (p - *pos), thick) else { continue };
            if worst.is_none_or(|w| deep > w.deep) {
                worst = Some(Touch { deep, out: *turn * out, down, tube: i });
            }
        }
    }
    worst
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
        *c = escape(c, &t, hold, |c| touch(tubes, at, c));
    }
    moved
}

/// The nearest way for a caught club that is free, or the best there is.
pub fn escape(c: &Line, caught: &Touch, hold: f32, touch: impl Fn(&Line) -> Option<Touch>) -> Line {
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
                let deep = touch(&line).map_or(0.0, |t| t.deep);
                if deep < best.0 {
                    best = (deep, line);
                }
                if deep < 0.001 {
                    return line;
                }
            }
        }
    }
    best.1
}
