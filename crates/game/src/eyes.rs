// SPDX-License-Identifier: Apache-2.0
//! Play with a launch monitor, seen as the real golfer sees it: from their own eyes at the ball, then after the ball
//! in one move until it lies still. Nobody stands in the picture between a hit and its result.

use crate::{
    app::{Round, Stage},
    director::View,
    play::{Feeling, Game},
};
use bevy::prelude::*;
use fairwhirl_content::HoleMap;
use fairwhirl_core::{Club, Ground, bests::Size};
use std::{sync::Mutex, time::Instant};

/// Eyes of somebody who stands, metres above the ground, and how far behind the ball: a real shot, and a putt.
const TALL: f32 = 1.65;
const BACK: [f32; 2] = [0.4, 2.0];
pub const FOV: [f32; 2] = [0.82, 0.86];
/// Down from the way to the target, so that the ball comes into the picture at once.
const DOWN: f32 = 0.10;

/// How far the camera stays behind the ball in the air, where the ball stops, and behind a putt.
const AIR: f32 = 9.0;
const END: f32 = 3.8;
const PUTT: f32 = 1.7;
/// How high above the ground it goes after a ball that rolls, and after a putt.
const HIGH: f32 = 1.45;
/// And above the ball in front of it while that comes down.
const FALL: f32 = 2.4;
const LOW: f32 = 0.60;

/// Seconds between two places of the way round leaves.
const TICK: f32 = 0.1;
/// How much of the picture lies below the horizon at least, radians, and how far the picture opens for it.
const LAND: f32 = 0.09;
const WIDEST: f32 = 1.35;

fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn ground(map: &HoleMap, p: Vec3) -> f32 {
    let sea = if map.land.has_sea() { 0.0 } else { f32::MIN };
    (map.height(p.x as f64, p.z as f64) as f32).max(sea)
}

/// How much of the picture leaves fill, 0 to 1, for a camera at `eye` that looks along `way`. A tree some steps away counts
/// half, those further off are scenery.
pub fn leafy(map: &HoleMap, eye: Vec3, way: Vec3) -> f32 {
    if map.twigs(eye.as_dvec3()) > 0.0 {
        return 1.0;
    }
    let ahead = way.normalize_or(Vec3::NEG_Z);
    let side = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = side.cross(ahead);
    let (mut full, mut all) = (0.0, 0.0);
    for x in [-0.66, -0.33, 0.0, 0.33, 0.66] {
        for y in [-0.3, 0.0, 0.3] {
            let ray = (ahead + side * x + up * y).normalize_or(ahead);
            // The middle, where the ball is, counts more.
            let much = if x == 0.0 { 2.0 } else { 1.0 };
            all += much;
            let at =
                [0.3, 0.6, 1.0, 1.5, 2.1, 2.9, 3.9, 5.2].iter().position(|far| map.twigs((eye + ray * *far).as_dvec3()) > 0.0);
            full += at.map_or(0.0, |i| if i < 5 { much } else { much * 0.5 });
        }
    }
    full / all
}

/// More than this and one sees nothing but leaves.
pub const SHUT: f32 = 0.45;

/// What the player at `ball` sees who looks along `f`: level, and the line in the middle of the picture.
pub fn address(map: &HoleMap, ball: Vec3, pin: Vec3, f: Vec3, putt: bool) -> View {
    let r = Vec3::new(-f.z, 0.0, f.x);
    let at = |up: f32, back: f32, side: f32| {
        let p = ball - f * back + r * side;
        p.with_y(ground(map, p).max(ball.y - 0.3) + up)
    };
    let back = BACK[putt as usize];
    let first = at(TALL, back, 0.0);
    let blocked = |eye: Vec3| map.wall((ball + Vec3::Y * 0.9).as_dvec3(), eye.as_dvec3()).is_some() as u8 as f32 * 20.0;
    let cost = |eye: Vec3| (leafy(map, eye, f) - 0.15).max(0.0) * 12.0 + blocked(eye);
    let mut eye = first;
    let mut least = cost(first);
    let mut look = |all: &[f32], back_by: &[f32], sides: &[f32], dear: f32| {
        for (up, by, side) in all.iter().flat_map(|u| back_by.iter().flat_map(move |b| sides.iter().map(move |s| (*u, *b, *s)))) {
            let p = at(up, back + by, side);
            let much = cost(p) + ((up - TALL).abs() * 0.5 + by.abs() * 0.4 + side.abs() * 0.9) * dear;
            if much < least {
                (eye, least) = (p, much);
            }
        }
        least
    };
    // In a bush: bent down, a step back or a step aside, as anybody would.
    if cost(first) > 0.0 && look(&[TALL, 1.35, 1.1, 0.8, 2.0], &[0.0, 0.5, 1.0], &[0.0, 0.35, -0.35, 0.8, -0.8], 1.0) > 2.0 {
        // In the middle of a tree: in front of the leaves, beside them or over them.
        let sides = [0.0, 1.5, -1.5, 2.5, -2.5, 4.0, -4.0];
        look(&[TALL, 2.6, 4.0, 6.0, 8.0], &[-5.0, -3.5, -2.0, -1.0, 0.0, 1.5, 3.0], &sides, 0.25);
    }
    let aside = eye.distance(first) > 1.6;
    let far = (pin - ball).with_y(0.0).length();
    let down = |p: Vec3| (eye.y - p.y).atan2((p - eye).with_y(0.0).length().max(0.1));
    let pitch = if putt {
        // From the ball to the hole all of the line is in the picture, and the ball low in it.
        let (near, away) = (down(ball), down(ball + f * far + Vec3::Y * (pin.y - ball.y)));
        (near - 0.33).max((near + away) * 0.5).min(near)
    } else {
        // Towards the land where the ball goes, uphill and downhill.
        let p = ball + f * far.clamp(8.0, 150.0);
        down(p.with_y(ground(map, p) + 0.8)).clamp(-0.22, 0.22) + DOWN
    };
    // From further aside it still looks to where the line goes.
    let f = if aside { (ball + f * far.max(30.0) - eye).with_y(0.0).normalize_or(f) } else { f };
    View { eye, look: eye + f * pitch.cos() * 10.0 - Vec3::Y * pitch.sin() * 10.0, fov: FOV[putt as usize] }
}

/// Somebody who stays where they stand and looks after the ball: the picture is still for as long as the ball is well inside
/// of it, and turns no further than it takes to keep it there. Down it does not turn, there the ball only sets off.
pub fn watch(base: View, ball: Vec3, wide: f32) -> View {
    let way = (base.look - base.eye).normalize_or(Vec3::NEG_Z);
    let to = (ball - base.eye).normalize_or(way);
    let turn = |v: Vec3| (v.x.atan2(-v.z), v.y.clamp(-1.0, 1.0).asin());
    let ((yaw, pitch), (to_yaw, to_pitch)) = (turn(way), turn(to));
    let high = crate::director::lens(base.fov, wide) * 0.5;
    let across = (high.tan() * wide).atan();
    // Right under the eyes a direction says nothing.
    let near = ((ball - base.eye).with_y(0.0).length() / 6.0).clamp(0.0, 1.0);
    let past = |v: f32, room: f32| v - v.clamp(-room, room);
    let aside = (to_yaw - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let (yaw, pitch) = (yaw + past(aside, across * 0.6) * near, pitch + past(to_pitch - pitch, high * 0.5).max(0.0) * near);
    let look = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos());
    View { look: base.eye + look * 10.0, ..base }
}

/// The way of the camera after one ball, laid out when it leaves.
pub struct Rail {
    /// Where the camera is when it has come so far, every `step` metres of the way of the ball.
    eyes: Vec<Vec3>,
    /// Where the ball is then, and when it comes there.
    ball: Vec<Vec3>,
    when: Vec<f32>,
    /// When it lies still.
    end: f32,
    step: f32,
    /// How much of the way lies before the ball sets off.
    lead: f32,
    land: f32,
    from: View,
    /// A better place to see it lie, where leaves are in the way of the usual one.
    rest: Option<Vec3>,
    /// How far it goes round leaves, every `TICK` seconds. Empty where none are near.
    round: Vec<Vec3>,
    pub putt: bool,
}

impl Rail {
    /// `way` and `when` are the ball on its way, `land` the time it comes down, `from` what is seen now.
    pub fn new(map: &HoleMap, way: &[Vec3], when: &[f32], land: f32, f: Vec3, from: View, putt: bool) -> Self {
        let step = if putt { 0.10 } else { 1.0 };
        let lead = if putt { BACK[1] } else { 0.0 };
        let (mut ball, mut times) = (vec![way[0]], vec![0.0]);
        let mut left = step;
        for i in 1..way.len() {
            let (a, b) = (way[i - 1], way[i]);
            // Over the ground: a ball that falls steeply is no further away for that.
            let long = (b - a).with_y(0.0).length() + (b.y - a.y).abs() * 0.15;
            let mut on = left;
            while on <= long {
                let k = on / long.max(1e-6);
                ball.push(a.lerp(b, k));
                times.push(when[i - 1] + (when[i] - when[i - 1]) * k);
                on += step;
            }
            left = on - long;
        }
        // The last bit is shorter than the others: it is laid out as long as they are, and the ball stops on it.
        let end = *when.last().unwrap_or(&0.0);
        let (a, b) = (ball[ball.len() - 1], way[way.len() - 1]);
        let k = (step / (step - left).max(step * 0.02)).max(1.0);
        ball.push(a + (b - a) * k);
        times.push(times[times.len() - 1] + (end - times[times.len() - 1]) * k);
        let n = (lead / step).round() as usize;
        ball.splice(0..0, (1..=n).rev().map(|i| way[0] - f * (i as f32 * step)));
        times.splice(0..0, std::iter::repeat_n(0.0, n));
        let total = ball.len();
        // The bounces are the ball's own. In the leaves of a tree it goes lower or higher.
        let mut high: Vec<f32> = (0..total)
            .map(|i| {
                let (p, g) = (ball[i], ground(map, ball[i]));
                let up = if putt { LOW } else { HIGH };
                let y = if times[i] < land { (p.y + up).max(g + up) } else { g + up };
                // On the way down not much higher than the ball before it: the land ahead stays in the picture.
                let next = ball[(i + (AIR / step) as usize).min(total - 1)].y + FALL;
                let y = if putt { y } else { y.min(next).max(g + up) };
                let ahead = (ball[(i + 1).min(total - 1)] - ball[i.saturating_sub(1)]).with_y(0.0).normalize_or(f);
                if putt {
                    return y;
                }
                // Free of leaves, or where the fewest are.
                let other = [0.0, -0.5, -1.0, 0.8, 1.6, 2.6, 4.0, 6.0, 8.5, 11.0].map(|d| y + d);
                // Where it looks from there: at the ball, which is some metres ahead.
                let ball = ball[(i + (if i + 12 > total { END } else { AIR } / step) as usize).min(total - 1)];
                let to = |y: f32| if ball.distance(p) > 1.5 { ball - p.with_y(y) } else { ahead };
                let cost = |y: f32| if y > g + 0.35 { (leafy(map, p.with_y(y), to(y)) - 0.12).max(0.0) } else { 9.0 };
                let (mut best, mut least) = (y, f32::MAX);
                for y in other {
                    let much = cost(y);
                    if much < least - 0.02 {
                        (best, least) = (y, much);
                    }
                    if much == 0.0 {
                        break;
                    }
                }
                best
            })
            .collect();
        // At the end it must see the ball: over the lip of a bunker it goes higher.
        if !putt {
            let (last, end) = (total - 1, b);
            let i = last.saturating_sub((END / step).round() as usize);
            let seen = |y: f32| crate::director::sees(map, ball[i].with_y(y), end);
            let more = (0..12).map(|k| k as f32 * 0.4).find(|by| seen(high[i] + by)).unwrap_or(0.0);
            for (j, y) in high.iter_mut().enumerate() {
                *y += more * ease(1.0 - (i as f32 - j as f32).max(0.0) * step / 14.0);
            }
        }
        let wide = if putt { 4 } else { 8 };
        let smooth = |v: &[f32]| -> Vec<f32> {
            (0..v.len())
                .map(|i| {
                    let (a, b) = (i.saturating_sub(wide), (i + wide).min(v.len() - 1));
                    v[a..=b].iter().sum::<f32>() / (b - a + 1) as f32
                })
                .collect()
        };
        let high = smooth(&smooth(&high));
        let eyes = ball.iter().zip(high).map(|(p, y)| p.with_y(y.max(ground(map, *p) + 0.35))).collect();
        let mut rail = Self { eyes, ball, when: times, end, step, lead, land, from, rest: None, round: vec![], putt };
        rail.rest = rail.open(map, b);
        rail.round = rail.past(map, f);
        rail
    }

    /// A way round the leaves that the camera would go through: beside them, over them or under them, whatever is least
    /// all in all, and smooth.
    fn past(&self, map: &HoleMap, f: Vec3) -> Vec<Vec3> {
        if self.putt {
            return vec![];
        }
        let r = Vec3::new(-f.z, 0.0, f.x);
        let n = ((self.end + 1.2) / TICK).ceil() as usize + 1;
        let seen: Vec<(Vec3, Vec3)> = (0..n)
            .map(|i| {
                let t = i as f32 * TICK;
                let ball = self.at(&self.ball, self.gone(t));
                (self.view(t, ball).eye, ball)
            })
            .collect();
        let look = |i: usize| if seen[i].1.distance(seen[i].0) > 1.0 { seen[i].1 - seen[i].0 } else { f };
        let plain: Vec<f32> = (0..n).map(|i| leafy(map, seen[i].0, look(i))).collect();
        if plain.iter().all(|x| *x < 0.35) {
            return vec![];
        }
        let sides = [0.0, 1.6, -1.6, 3.6, -3.6, 6.0, -6.0];
        let all: Vec<Vec3> =
            [0.0, -0.8, 1.6, 3.6, 6.5, 10.0].iter().flat_map(|y| sides.iter().map(move |x| r * *x + Vec3::Y * *y)).collect();
        // Cheapest way through all of them, one after the other.
        let mut sum: Vec<f32> = all.iter().map(|o| o.length() * 4.0).collect();
        let mut from: Vec<Vec<usize>> = vec![];
        for i in 1..n {
            let near = plain[i.saturating_sub(8)..(i + 9).min(n)].iter().any(|x| *x > 0.12);
            let (mut next, mut back) = (vec![], vec![]);
            for (j, o) in all.iter().enumerate() {
                let eye = seen[i].0 + *o;
                let low = (eye.y < ground(map, eye) + 0.45) as u8 as f32 * 5.0;
                let much = match (near, j) {
                    (false, _) => 0.0,
                    (_, 0) => plain[i],
                    _ => leafy(map, eye, seen[i].1 - eye),
                };
                let own = (much - 0.12).max(0.0) * 1.5 + o.length() * 0.012 + low;
                let step = |k: usize| sum[k] + all[k].distance(*o) * 0.10;
                let best = (0..all.len()).min_by(|a, b| step(*a).total_cmp(&step(*b))).unwrap_or(0);
                next.push(step(best) + own);
                back.push(best);
            }
            sum = next;
            from.push(back);
        }
        let mut at = (0..all.len()).min_by(|a, b| sum[*a].total_cmp(&sum[*b])).unwrap_or(0);
        let mut way = vec![all[at]; n];
        for i in (1..n).rev() {
            way[i] = all[at];
            at = from[i - 1][at];
        }
        way[0] = Vec3::ZERO;
        let smooth = |v: &[Vec3]| -> Vec<Vec3> {
            (0..n)
                .map(|i| {
                    let part = &v[i.saturating_sub(3)..(i + 4).min(n)];
                    part.iter().sum::<Vec3>() / part.len() as f32
                })
                .collect()
        };
        let mut way = smooth(&smooth(&way));
        // It begins in the eyes of the player.
        for (i, o) in way.iter_mut().enumerate() {
            *o *= ease(i as f32 * TICK / 0.5);
        }
        way
    }

    fn aside(&self, t: f32) -> Vec3 {
        if self.round.is_empty() {
            return Vec3::ZERO;
        }
        let k = (t / TICK).clamp(0.0, (self.round.len() - 1) as f32);
        let i = (k as usize).min(self.round.len() - 2);
        let (a, b) = (self.round[i], self.round[i + 1]);
        let (z, c) = (self.round[i.saturating_sub(1)], self.round[(i + 2).min(self.round.len() - 1)]);
        curve(z, a, b, c, k - i as f32)
    }

    /// Where to look at a ball at `end` from, if the usual place shows little but leaves.
    fn open(&self, map: &HoleMap, end: Vec3) -> Option<Vec3> {
        let usual = self.view(self.end + 1.0, end).eye;
        let cost = |eye: Vec3| {
            let hidden = !crate::director::sees(map, eye, end) as u8 as f32;
            (leafy(map, eye, end - eye) - 0.12).max(0.0) * 3.0 + hidden * 0.5
        };
        let was = cost(usual);
        if self.putt || was < 0.35 {
            return None;
        }
        let from = (usual - end).with_y(0.0).normalize_or(Vec3::Z);
        let mut best = (was - 0.2, None);
        for turn in [0.0f32, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6, 2.3, -2.3, 3.1] {
            for far in [2.6, 4.0, 6.0, 8.5] {
                let p = end + Quat::from_rotation_y(turn) * from * far;
                let g = ground(map, p);
                for up in [0.6, 1.45, 2.6, 4.5, 7.5] {
                    let eye = p.with_y(g.max(end.y - 0.5) + up);
                    let blocked = map.wall((end + Vec3::Y * 0.2).as_dvec3(), eye.as_dvec3()).is_some();
                    let much = cost(eye) + turn.abs() * 0.06 + (far - 4.0).abs() * 0.03 + up * 0.03 + blocked as u8 as f32 * 5.0;
                    if much < best.0 {
                        best = (much, Some(eye));
                    }
                }
            }
        }
        best.1
    }

    fn long(&self) -> f32 {
        (self.ball.len() - 1) as f32 * self.step
    }

    /// How far the ball has come `t` seconds after it was hit.
    fn gone(&self, t: f32) -> f32 {
        let t = t.min(self.end);
        let j = self.when.partition_point(|x| *x <= t).min(self.when.len() - 1).max(1);
        let span = (self.when[j] - self.when[j - 1]).max(1e-5);
        ((j - 1) as f32 + ((t - self.when[j - 1]) / span).clamp(0.0, 1.0)) * self.step
    }

    fn at(&self, line: &[Vec3], far: f32) -> Vec3 {
        let k = (far / self.step).clamp(0.0, (line.len() - 1) as f32);
        let i = (k as usize).min(line.len() - 2);
        // Round the corners between two points, or the camera shakes.
        let (a, b) = (line[i], line[i + 1]);
        let (z, c) = (line[i.saturating_sub(1)], line[(i + 2).min(line.len() - 1)]);
        curve(z, a, b, c, k - i as f32)
    }

    /// What is seen then. `ball` is where the ball is drawn.
    pub fn view(&self, t: f32, ball: Vec3) -> View {
        let gone = self.gone(t);
        let end = self.end;
        let (k, back, turn) = if self.putt {
            (ease(t / 1.1), PUTT, ease(t / 0.7))
        } else {
            let whole = self.long();
            let (air, rest) = (AIR.min(whole * 0.4), END.min(whole * 0.35));
            let down = ease((t - self.land + 0.6) / (end - self.land + 0.6).clamp(0.8, 3.0));
            let start = (self.land * 0.45).clamp(0.7, 1.7);
            (ease(t / start), air + (rest - air) * down, ease(t / (start * 0.7)))
        };
        // Of a ball that has hardly set off nothing is behind it yet.
        let behind = gone - back;
        let along = if self.putt {
            // It has stood that far behind already.
            gone - (self.lead + (back - self.lead) * k)
        } else {
            k * 0.5 * (behind + (behind * behind + 1.0).sqrt())
        };
        let eye = self.from.eye.lerp(self.at(&self.eyes, along), k);
        let eye = match self.rest {
            Some(p) => eye.lerp(p, ease((t - (end - 1.4).max(end * 0.35)) / 1.8)),
            None => eye,
        };
        let eye = eye + self.aside(t);
        // Where it is on the whole: the eyes do not jump with every bounce.
        let near = [-0.24, -0.16, -0.08, 0.0, 0.08, 0.16, 0.24].map(|d| self.at(&self.ball, self.gone((t + d).max(0.0))));
        let calm = near.into_iter().sum::<Vec3>() / near.len() as f32;
        let ball = ball.lerp(calm, ease(t * 3.0 - 0.5));
        let to = if self.putt { ball + (ball - eye).with_y(0.0).normalize_or(Vec3::Z) * 1.6 } else { ball };
        let was = (self.from.look - self.from.eye).normalize_or(Vec3::NEG_Z);
        let now = (to - eye).normalize_or(was);
        // First the eyes follow, then the feet.
        let way = Quat::IDENTITY.slerp(Quat::from_rotation_arc(was, now), turn) * was;
        // It lies still: a longer look at it, or nobody finds it from three metres away.
        let near = if self.putt { 0.62 } else { 0.52 };
        let fov = self.from.fov + (near - self.from.fov) * ease((t - end + 0.9) / 1.5);
        if self.putt {
            return View { eye, look: eye + way * 10.0, fov };
        }
        // Never only sky: the land stays at the lower edge. A ball that goes up steeply stays below the upper edge, and the
        // picture opens where both would not fit.
        let (up, high) = (way.y.clamp(-1.0, 1.0).asin(), (ball - eye).normalize_or(way).y.clamp(-1.0, 1.0).asin());
        let fov = fov.max(high + LAND + 0.08).min(WIDEST);
        // Not at once, or the eyes jerk after it.
        let up = up + (high - fov * 0.5 + 0.08 - up).max(0.0) * ease(t / 0.4);
        let up = up.min(fov * 0.5 - LAND);
        let flat = way.with_y(0.0).normalize_or(Vec3::NEG_Z);
        View { eye, look: eye + (flat * up.cos() + Vec3::Y * up.sin()) * 10.0, fov }
    }
}

/// Between `a` and `b`, on a curve that also fits the points before and after them.
fn curve(z: Vec3, a: Vec3, b: Vec3, c: Vec3, k: f32) -> Vec3 {
    let (k2, k3) = (k * k, k * k * k);
    0.5 * (a * 2.0 + (b - z) * k + (z * 2.0 - a * 5.0 + b * 4.0 - c) * k2 + (a * 3.0 - z - b * 3.0 + c) * k3)
}

/// Seconds after the ball has stopped until the golfer may be seen.
pub const LOOK: f32 = 1.2;

/// Whether the golfer comes into the picture: only after the ball has stopped, and only when there is a reason.
pub fn comes(g: &Game, round: &Round) -> bool {
    let much = g.cheer.is_some_and(|s| s > Size::Short)
        || matches!(g.feeling, Feeling::Thrilled | Feeling::Furious | Feeling::Record)
        || g.play(round.turn).finished.is_some();
    match g.stage {
        Stage::HoleOver | Stage::Replay => true,
        Stage::Rest => much && g.clock > LOOK,
        _ => false,
    }
}

/// How long the picture stays with a ball that has stopped, and with the golfer after it.
pub fn stay(g: &Game, round: &Round) -> f32 {
    let strong = matches!(g.feeling, Feeling::Thrilled | Feeling::Furious);
    // Time to read the numbers from where the ball was hit. The next ball cuts it short.
    let read: f32 = if g.live.as_ref().is_some_and(|l| l.measured.is_some() && l.club != Club::Putter) { 4.5 } else { 1.6 };
    if strong && g.play(round.turn).finished.is_none() { read.max(LOOK + 2.6) } else { read }
}

/// When a script sent a shot, to tell how long it takes until something moves.
pub static SENT: Mutex<Option<Instant>> = Mutex::new(None);

/// The ball is on its way and in the picture that is drawn next.
#[derive(Resource, Clone, Copy, Default, bevy::render::extract_resource::ExtractResource)]
#[extract_app(bevy::render::RenderApp)]
pub struct Moves(pub bool);

pub fn moves(game: Option<Res<Game>>, d: Res<crate::director::Director>, mut m: ResMut<Moves>) {
    let seen = |g: &Game| {
        let l = g.live.as_ref()?;
        let p = d.shown().sees(l.pos(), d.aspect)?;
        // Not the ball before it, if one was still on its way.
        let this = SENT.lock().is_ok_and(|s| s.is_none_or(|at| at.elapsed().as_secs_f64() + 0.03 > l.sim.time));
        Some(l.sim.time > 0.0 && this && p.abs().max_element() < 1.0)
    };
    let on = game.is_some_and(|g| g.stage == Stage::Flight && seen(&g) == Some(true));
    if m.0 != on {
        m.0 = on;
    }
}

/// After that picture was given to the screen.
pub fn told(m: Option<Res<Moves>>) {
    if m.is_some_and(|m| m.0)
        && let Ok(mut sent) = SENT.lock()
        && let Some(at) = sent.take()
    {
        info!(
            "from the message of the shot to the picture in which the ball moves: {:.0} ms",
            at.elapsed().as_secs_f64() * 1000.0
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::Live;
    use fairwhirl_content::{courses, hole_seed};
    use fairwhirl_core::{Air, Rng, Sim};

    const WIDE: f32 = 16.0 / 9.0;

    fn holes() -> impl Iterator<Item = (usize, HoleMap)> {
        let c = courses().into_iter().next().unwrap();
        (0..c.holes.len()).map(move |h| (h, HoleMap::new(&c.holes[h], hole_seed(&c, h), 0)))
    }

    fn pin(map: &HoleMap) -> Vec3 {
        Vec3::new(map.pin.x as f32, map.height(map.pin.x, map.pin.y) as f32, map.pin.y as f32)
    }

    /// From every place on the course the player looks level along the line, out of the ground and out of the leaves.
    /// Whoever stays at the ball has it in the picture from its first metres until it lies still, and the picture never jumps.
    #[test]
    fn who_stays_does_not_lose_the_ball() {
        let base = View { eye: Vec3::new(0.0, 1.65, 0.4), look: Vec3::new(0.0, 0.65, -9.55), fov: FOV[0] };
        for wide in [16.0 / 9.0, 2.2, 0.46] {
            for (angle, aside, far) in
                [(12.0f32, 0.0f32, 230.0f32), (30.0, 5.0, 100.0), (50.0, -12.0, 60.0), (20.0, 40.0, 180.0), (3.0, 2.0, 90.0)]
            {
                let (a, s) = (angle.to_radians(), aside.to_radians());
                let mut last: Option<View> = None;
                for i in 0..=400 {
                    let x = far * i as f32 / 400.0;
                    let high = x * a.tan() * (1.0 - x / far);
                    let v = watch(base, Vec3::new(s.sin() * x, high, -s.cos() * x), wide);
                    let on = v.sees(Vec3::new(s.sin() * x, high, -s.cos() * x), wide);
                    assert!(
                        x < 6.0 || on.is_some_and(|p| p.x.abs() < 0.8 && p.y < 0.8 && p.y > -1.0),
                        "{wide} {angle} {aside} at {x}: {on:?}"
                    );
                    let turned = last.map_or(0.0, |l| (l.look - l.eye).angle_between(v.look - v.eye));
                    assert!(turned < 0.12, "{wide} {angle} {aside} at {x}: {turned}");
                    last = Some(v);
                }
            }
        }
        // A straight one leaves the picture as it is.
        let v = watch(base, Vec3::new(1.0, 14.0, -120.0), 1.78);
        assert!((v.look - base.eye).angle_between(base.look - base.eye) < 0.001);
    }

    #[test]
    fn eyes_see_the_line_everywhere() {
        let (mut all, mut shut, mut aside) = (0, 0, 0);
        for (h, map) in holes() {
            let mut rng = Rng::new(h as u64);
            let tee = map.facts_from(0).tee;
            for i in 0..160 {
                let k = rng.unit() * 1.02;
                let to = tee.xz().lerp(map.pin, if i == 0 { 0.0 } else { k });
                let p = to + if i == 0 { glam::DVec2::ZERO } else { glam::DVec2::new(rng.normal(), rng.normal()) * 18.0 };
                if map.water(p.x, p.y).is_some() {
                    continue;
                }
                let ball = Vec3::new(p.x as f32, map.height(p.x, p.y) as f32, p.y as f32);
                let f = (pin(&map) - ball).with_y(0.0).normalize_or(Vec3::NEG_Z);
                let v = address(&map, ball, pin(&map), f, false);
                all += 1;
                assert!(v.eye.y > ground(&map, v.eye) + 0.5, "hole {}: in the ground at {p}", h + 1);
                let way = (v.look - v.eye).normalize();
                let near = (v.eye - ball).with_y(0.0).length() < 1.6;
                assert!(
                    way.with_y(0.0).normalize().dot(f) > if near { 0.9999 } else { 0.98 },
                    "hole {}: not along the line",
                    h + 1
                );
                assert!((-0.45..0.2).contains(&way.y), "hole {}: {} at {p}", h + 1, way.y);
                shut += (leafy(&map, v.eye, way) > SHUT) as u32;
                aside += ((v.eye - ball).with_y(0.0).length() > 0.45) as u32;
            }
        }
        println!("{all} places: {aside} a step aside, {shut} in leaves");
        assert!(shut * 100 <= all, "{shut} of {all} in leaves");
    }

    /// Under trees and in bushes, at address and after a shank into them: never a picture of nothing but leaves.
    #[test]
    fn there_is_always_a_free_place_to_look_from() {
        let (mut lies, mut shut, mut shots, mut frames, mut dim) = (0, vec![], 0, 0, vec![]);
        for (h, map) in holes() {
            let mut rng = Rng::new(77 + h as u64);
            let tee = map.facts_from(0).tee.xz();
            let mut n = 0;
            for _ in 0..4000 {
                let p = tee.lerp(map.pin, rng.unit()) + glam::DVec2::new(rng.normal(), rng.normal()) * 32.0;
                let ball = glam::DVec3::new(p.x, map.height(p.x, p.y), p.y);
                let under = [0.5, 1.5, 3.0].iter().any(|y| map.twigs(ball + glam::DVec3::Y * *y) > 0.0);
                if !under || map.water(p.x, p.y).is_some() || n >= 14 {
                    continue;
                }
                n += 1;
                lies += 1;
                let f = (pin(&map) - ball.as_vec3()).with_y(0.0).normalize_or(Vec3::NEG_Z);
                let v = address(&map, ball.as_vec3(), pin(&map), f, false);
                assert!(v.eye.y > ground(&map, v.eye) + 0.5, "hole {}: in the ground at {p}", h + 1);
                let much = leafy(&map, v.eye, v.look - v.eye);
                if much > 0.65 {
                    shut.push(format!("hole {} at {p:.0}: {much:.2}", h + 1));
                }
                // From some way off right into this tree.
                let from = p - glam::DVec2::from_angle(rng.unit() * std::f64::consts::TAU) * (6.0 + rng.unit() * 20.0);
                if map.water(from.x, from.y).is_some() {
                    continue;
                }
                shots += 1;
                let to = (p - from).normalize();
                let start = glam::DVec3::new(from.x, map.height(from.x, from.y), from.y);
                let l = fairwhirl_core::Launch {
                    speed: 25.0 + rng.unit() * 30.0,
                    angle: 8.0 + rng.unit() * 14.0,
                    spin: 3500.0,
                    ..default()
                };
                let heading = to.x.atan2(-to.y);
                let mut live = Live::new(Sim::new(start, l, heading, Air::default(), Some(map.pin)), &map);
                let f = Vec3::new(to.x as f32, 0.0, to.y as f32);
                let seen = address(&map, start.as_vec3(), pin(&map), f, false);
                let rail = Rail::new(&map, &live.way, &live.when, live.land_time as f32, f, seen, false);
                let (mut t, mut run) = (0.0f32, 0.0f32);
                while t < live.end_time as f32 + 1.5 {
                    while live.sim.time as f32 <= t && !live.sim.ball.phase.done() {
                        live.sim.step(&map, &mut |_| {});
                    }
                    let v = rail.view(t, live.sim.ball.pos.as_vec3());
                    frames += 1;
                    run = if leafy(&map, v.eye, v.look - v.eye) > 0.8 { run + 1.0 / 30.0 } else { 0.0 };
                    if (run - 0.4).abs() < 0.017 {
                        dim.push(format!("hole {} from {from:.0} to {p:.0} at {t:.1} of {:.1}", h + 1, live.end_time));
                    }
                    t += 1.0 / 30.0;
                }
            }
        }
        println!("{lies} lies, {} shut; {shots} shots, {frames} frames, {} dim for 0.4 s", shut.len(), dim.len());
        shut.iter().chain(&dim).take(30).for_each(|s| println!("  {s}"));
        assert!(shut.is_empty() && dim.len() * 100 <= shots * 3, "{} and {}", shut.len(), dim.len());
    }

    /// The ball leaves at the bottom, in the middle, and the camera follows it without a jump until it lies still.
    #[test]
    fn one_move_from_the_eyes_to_the_ball() {
        let shots = [
            (Club::Driver, 1.0, None),
            (Club::Iron7, 1.0, None),
            (Club::Sand, 0.9, None),
            (Club::Lob, 0.4, None),
            (Club::Iron7, 0.25, None),
            (Club::Putter, 0.4, None),
            // A flop, and out of a bunker at the green: high, and low into the lip.
            (Club::Lob, 0.6, Some(58.0)),
            (Club::Sand, 0.5, Some(40.0)),
            (Club::Iron8, 0.8, Some(19.0)),
        ];
        let (mut far, mut turned, mut hidden, mut frames, mut widest) = (0.0f32, 0.0f32, 0, 0, 0.0f32);
        for (h, map) in holes() {
            for (i, (club, power, angle)) in shots.into_iter().enumerate() {
                let putt = club == Club::Putter;
                let tee = map.facts_from(0).tee.xz();
                let sand = || {
                    let at = |i: usize| map.pin + glam::DVec2::from_angle(i as f64 * 2.4) * (6.0 + i as f64 * 0.008);
                    (0..3000).map(at).find(|p| map.surface(p.x, p.y) == fairwhirl_core::Surface::Sand)
                };
                let from = match i {
                    5 => map.pin + glam::DVec2::new(0.6, 5.0),
                    6 => tee.lerp(map.pin, 0.86),
                    7 | 8 => sand().unwrap_or(tee),
                    _ => tee.lerp(map.pin, i as f64 * 0.16),
                };
                // Over the sea there is no place to hit from.
                if map.water(from.x, from.y).is_some() {
                    continue;
                }
                let ball = glam::DVec3::new(from.x, map.height(from.x, from.y), from.y);
                let to = (map.pin - from).normalize();
                let heading = to.x.atan2(-to.y);
                let l = fairwhirl_core::Launch {
                    speed: club.spec().speed * fairwhirl_core::units::MPH * power,
                    angle: angle.unwrap_or(if putt { 1.0 } else { club.spec().angle }),
                    spin: if putt { 0.0 } else { club.spec().spin },
                    direction: 2.0,
                    ..default()
                };
                let mut live = Live::new(Sim::new(ball, l, heading, Air::default(), Some(map.pin)), &map);
                live.club = club;
                let speed = l.speed;
                let f = Vec3::new(to.x as f32, 0.0, to.y as f32);
                let start = address(&map, ball.as_vec3(), pin(&map), f, putt);
                let rail = Rail::new(&map, &live.way, &live.when, live.land_time as f32, f, start, putt);
                let dt = 1.0 / 60.0;
                let mut last: Option<(View, Vec3)> = None;
                let mut entered = None;
                let end = live.end_time as f32 + 1.0;
                let mut t = 0.0f32;
                let what = format!("hole {}, {club:?} {power}", h + 1);
                while t < end {
                    while live.sim.time as f32 <= t && !live.sim.ball.phase.done() {
                        live.sim.step(&map, &mut |_| {});
                    }
                    let p = live.sim.ball.pos.as_vec3();
                    let v = rail
                        .view(live.sim.time as f32 + if live.sim.ball.phase.done() { t - live.end_time as f32 } else { 0.0 }, p);
                    assert!(v.eye.is_finite() && v.look.is_finite(), "{what}");
                    let seat = v.sees(p, WIDE);
                    let up = (v.look - v.eye).normalize().y.asin();
                    assert!(
                        putt || up - v.fov * 0.5 < -0.05,
                        "{what}: only sky at {t:.2} of {end:.1}, up {up:.2}, fov {:.2}",
                        v.fov
                    );
                    widest = widest.max(v.fov);
                    let inside = seat.is_some_and(|q| q.abs().max_element() < 1.0);
                    if entered.is_none() && inside {
                        entered = Some((t, seat.unwrap()));
                    }
                    if t > 0.5 {
                        assert!(inside, "{what}: the ball is out of the picture at {t:.2} of {end:.1}, {seat:?}");
                        assert!(v.eye.y > ground(&map, v.eye) + 0.2, "{what}: in the ground at {t:.2}");
                        frames += 1;
                        hidden += !crate::director::sees(&map, v.eye, p) as u32;
                    }
                    if let Some((was, before)) = last {
                        // Against the pace of the ball itself.
                        let pace = p.distance(before).max(0.02);
                        let step = v.eye.distance(was.eye);
                        far = far.max(step / (pace * 2.2 + 0.25));
                        let turn = (v.look - v.eye).normalize().angle_between((was.look - was.eye).normalize());
                        turned = turned.max(turn);
                        assert!(step < pace * 2.2 + 0.25, "{what}: a jump of {step:.2} m at {t:.2}, the ball goes {pace:.2}");
                        assert!(turn < 0.11, "{what}: turns {turn:.3} in one frame at {t:.2}");
                    }
                    last = Some((v, p));
                    t += dt;
                }
                let (when, seat) = entered.expect("never seen");
                let near = live.way[live.way.len().min(60) - 1];
                if when > 0.2 {
                    println!("{what}: {:?}, {start:?}, {:?} to {near:?}", map.surface(from.x, from.y), live.way[0]);
                }
                assert!(
                    (when as f64) < 0.05 + 1.6 / speed && (putt || seat.y < -0.3 && seat.x.abs() < 0.25),
                    "{what}: seen after {when:.3} s at {seat}"
                );
                let (v, p) = last.unwrap();
                assert!(v.eye.distance(p) < 11.0, "{what}: {:.1} m from the ball at the end", v.eye.distance(p));
            }
        }
        println!(
            "steps up to {far:.2} of what is allowed, turns up to {turned:.3}, widest {widest:.2}, ball hidden in {hidden} of {frames} frames"
        );
        assert!(hidden * 25 < frames, "hidden in {hidden} of {frames}");
    }
}
