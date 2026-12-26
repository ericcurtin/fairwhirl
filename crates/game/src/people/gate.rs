// SPDX-License-Identifier: Apache-2.0
//! Does a golfer stand at the ball like a golfer? Measured on the skinned models and told in words.
//!
//! Where the limits come from. They are never taken from what our golfers do today.
//! - PGA norms: PGA norms for the posture at address, pelvis bent 12 to 27 degrees and trunk 34 to 45,
//!   as listed in PMC11642117 (2024).
//!   The hips may tip as far as the chest: the best posture is 45 degrees of trunk with a neutral spine, all of it
//!   from the hips (review PMC9219256, 2020).
//! - Knee study: PMC9805371 (2022), at address: lead shin leans inwards by 5.6 +- 2.4 degrees, foot
//!   turned out by 15.0 +- 5.8, toes 49 +- 4 cm apart. Limits are three deviations wide.
//! - Weight: 53 +- 5 % on the lead foot, twenty professionals, in the review PMC13198453 (2026). Three deviations.
//! - Joint ranges: American Academy of Orthopaedic Surgeons, as in [`super::joints`].
//! - Body parts and their weights: Winter, "Biomechanics and Motor Control of Human Movement".
//! - Teaching (golfdistillery.com, setup): weight in the middle of the feet, knees bent slightly,
//!   arms hang straight down with plenty of room between hands and knees, face directly behind the ball.
//!   HackMotion, wrist position at address: lead wrist bent back by 0 to 20 degrees, 30 is too much.
//! - Own judgement, no number found: room before the legs (a fist, 8 cm, for the butt), knees up to 35 degrees,
//!   trail wrist up to 40, more lean when putting, and the slack on slopes.

use super::{
    drill::{dressed, everybody, missing, raw, stances},
    joints::{self, Body, Raw},
    moves::{Make, Stance},
    rig::{Pose, Skeleton, Solved},
    swing_pose,
};
use crate::play::Motion;
use bevy::{math::Affine3A, prelude::*};
use fairwhirl_core::Club;
use std::collections::{BTreeMap, BTreeSet};

/// Known faults of today. A new fault fails the test, and so does a line here that is repaired: strike it out.
const KNOWN: &str = include_str!("gate/known.txt");
/// Crappy's address on the public picture of 26 December 2026, 02:30, which nobody should have let through.
const BAD: [(&str, &str); 2] =
    [("iron", include_str!("gate/crappy_iron.txt")), ("driver", include_str!("gate/crappy_driver.txt"))];

/// Radius of a ball.
const BALL: f32 = 0.02135;
/// Rise of the ground towards the own left and ahead: level, uphill, downhill, ball above and below the feet.
const SLOPES: [(&str, Vec2); 5] = [
    ("level", Vec2::ZERO),
    ("uphill", Vec2::new(0.1, 0.0)),
    ("downhill", Vec2::new(-0.1, 0.0)),
    ("ball above the feet", Vec2::new(0.0, 0.1)),
    ("ball below the feet", Vec2::new(0.0, -0.1)),
];

/// A person with a club at a ball.
struct Still {
    now: Vec<Affine3A>,
    grip: Vec3,
    club: Quat,
    make: Make,
    ball: Vec3,
    left: bool,
    slope: Vec2,
}

/// One thing measured: what it is, how much, and between what it should be.
struct Measure {
    what: &'static str,
    now: f32,
    low: f32,
    high: f32,
    unit: &'static str,
    /// In words, when it is too little and when it is too much.
    says: [&'static str; 2],
}

impl Measure {
    fn over(&self) -> f32 {
        (self.low - self.now).max(self.now - self.high)
    }

    fn words(&self) -> String {
        let (low, high) = (self.now < self.low, self.now > self.high || self.now.is_nan());
        let why = self.says[usize::from(high && !low)];
        let limit = if low { format!("at least {:.0}", self.low) } else { format!("at most {:.0}", self.high) };
        format!("{}: {why} ({:.0} {}, {limit})", self.what, self.now, self.unit)
    }
}

/// So little past a limit is neither a new fault nor a repaired one: computers round differently.
const EDGE: f32 = 0.5;

/// A model and what the gate needs to know of it.
struct Sitter {
    raw: Raw,
    skel: Skeleton,
    body: Body,
    rest: Vec<Affine3A>,
    most: Vec<usize>,
}

impl Sitter {
    fn new(name: &str) -> Option<Self> {
        let raw = raw(name)?;
        let (skel, body) = (dressed(&raw)?, Body::new(&raw)?);
        let rest = raw.whole(raw.bones.iter().map(|b| b.2));
        let most = (0..raw.at.len()).map(|i| raw.most(i)).collect();
        Some(Self { raw, skel, body, rest, most })
    }

    fn id(&self, name: &str) -> usize {
        self.raw.bones.iter().position(|b| b.0 == name).unwrap_or_else(|| panic!("no bone {name}"))
    }

    fn two(&self, name: &str) -> [usize; 2] {
        ["l", "r"].map(|s| self.id(&format!("{name}_{s}")))
    }

    /// The skin that goes with some bones, where the pose takes it.
    fn skin(&self, now: &[Affine3A], bones: impl Fn(&str) -> bool) -> Vec<Vec3> {
        let want: Vec<bool> = self.raw.bones.iter().map(|b| bones(&b.0)).collect();
        let turn: Vec<Affine3A> = now.iter().zip(&self.rest).map(|(n, r)| *n * r.inverse()).collect();
        (0..self.raw.at.len())
            .filter(|i| want[self.most[*i]])
            .map(|i| (0..4).map(|k| turn[self.raw.joint[i][k]].transform_point3(self.raw.at[i]) * self.raw.weight[i][k]).sum())
            .collect()
    }

    fn still(&self, st: &Stance, s: &mut Solved, left: bool, slope: Vec2) -> Still {
        let ball = st.ball * st.size * Vec3::new(if left { -1.0 } else { 1.0 }, 1.0, 1.0) + Vec3::Y * (st.tee + BALL);
        Still { now: joints::solved(&self.raw, &self.skel, s), grip: s.grip, club: s.club, make: st.make, ball, left, slope }
    }

    /// Everything about an address.
    fn measure(&self, p: &Still) -> Vec<Measure> {
        let now = &p.now;
        let at = |i: usize| Vec3::from(now[i].translation);
        let turn = |i: usize| (Quat::from_mat3a(&now[i].matrix3) * Quat::from_mat3a(&self.rest[i].matrix3).inverse()).normalize();
        let lead = usize::from(p.left);
        // Where the target is.
        let aim = if p.left { Vec3::NEG_X } else { Vec3::X };
        let mut all = vec![];
        let mut add = |what, now: f32, low: f32, high: f32, unit, says| all.push(Measure { what, now, low, high, unit, says });

        // The face and the ball.
        let hand = Vec3::new(1.0, 1.0, if p.left { -1.0 } else { 1.0 });
        let face = p.grip + p.club * (p.make.in_club() * hand);
        let loft = p.make.loft.to_radians();
        // Straight out of the face, without its loft.
        let flat = (p.club * Vec3::X).with_y(0.0).normalize_or(aim);
        let to = p.ball - face;
        // Air between the ball and the face, which leans back by its loft, along the ground.
        let (up, out) = p.make.lie.to_radians().sin_cos();
        let normal = p.club * (Vec3::X * loft.cos() + Vec3::new(0.0, up, out * hand.z) * loft.sin());
        let gap = (to.dot(normal) - BALL) / normal.dot(flat);
        let far = ["the head is in front of the ball or in it", "the head is well behind the ball"];
        add("gap from face to ball", gap * 1000.0, -3.0, 40.0, "mm", far);
        let past = ["the ball is at the heel", "the ball is past the toe"];
        add("ball off the middle of the face", to.dot(Vec3::Z) * 1000.0, -12.0, 12.0, "mm", past);
        let open = flat.angle_between(aim).to_degrees();
        add("face off the line to the target", open, 0.0, 4.0, "degrees", ["", "the face does not look at the target"]);

        // Hands, and the butt of the club, before legs and lap.
        let legs = self.skin(now, |b| b.starts_with("thigh") || b.starts_with("calf") || b == "pelvis" || b.starts_with("hem"));
        let near = |points: &[Vec3]| {
            let d = points.iter().flat_map(|a| legs.iter().map(move |b| a.distance_squared(*b))).fold(f32::MAX, f32::min);
            d.sqrt() * 1000.0
        };
        let butt = [0.0, 0.02].map(|y| p.grip + p.club * Vec3::NEG_Y * y);
        add("butt of the club to the legs", near(&butt) - 13.0, 80.0, 1e3, "mm", ["it is in the lap", ""]);
        // Hands hang in front of the knees. A man who squats has them over his thighs, in the picture in his lap.
        let front = legs.iter().map(|v| v.z).fold(f32::MIN, f32::max);
        let says = ["the hands are over the thighs, in the lap, not in front of the legs", ""];
        add("butt of the club ahead of the knees", (p.grip.z - front) * 1000.0, 0.0, 1e3, "mm", says);
        let fingers = ["hand", "index", "middle", "ring", "pinky", "thumb"];
        for s in [lead, 1 - lead] {
            let side = ["_l", "_r"][s];
            let skin = self.skin(now, |b| b.ends_with(side) && fingers.iter().any(|f| b.starts_with(f)));
            let what = if s == lead { "top hand to the legs" } else { "lower hand to the legs" };
            add(what, near(&skin), 50.0, 1e3, "mm", ["it lies on the leg or in the lap", ""]);
        }

        // Back and neck.
        let bend = |q: Quat| {
            let (up, ahead) = (q * Vec3::Y, (q * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z));
            up.dot(ahead).atan2(up.y).to_degrees()
        };
        let (thigh, calf, foot, ball) = (self.two("thigh"), self.two("calf"), self.two("foot"), self.two("ball"));
        let (upper, lower, wrist) = (self.two("upperarm"), self.two("lowerarm"), self.two("hand"));
        // Ground that rises or falls before the feet tips the whole body.
        let side = p.slope.y.atan().to_degrees().abs();
        // Eyes over the ball: nobody measured it, so there is more room when putting.
        let putt = p.make.loft < 5.0;
        let low = if putt { 13.0 } else { 0.0 };
        let hips = bend(turn(self.id("pelvis")));
        let chest = bend(turn(self.id("spine_03")));
        let says = ["the hips do not tip forward: he sits", "the hips tip too far"];
        add("lean of the hips", hips, 12.0 - side, 45.0 + side, "degrees", says);
        let says = ["too upright", "folded over"];
        add("lean of the chest", chest, 34.0 - side, 45.0 + side + low, "degrees", says);
        let says = ["hollow back", "humped back: he bends in the back, not in the hips"];
        add("bend of the back from hips to chest", chest - hips, 0.0, 25.0, "degrees", says);
        let mid = |i: [usize; 2]| at(i[0]).midpoint(at(i[1]));
        let (hip, neck) = (mid(thigh), at(self.id("neck_01")));
        let line = neck - hip;
        let fold = mid(calf) - hip;
        let says = ["the chest lies on the thighs", ""];
        add("angle between trunk and thighs", line.angle_between(fold).to_degrees(), 105.0, 180.0, "degrees", says);
        let nod = (turn(self.id("spine_03")).inverse() * turn(self.id("head"))).normalize();
        let says = ["the head is thrown back", "the chin is on the chest"];
        let nod = bend(nod);
        add("nod of the head", nod, -45.0, 45.0, "degrees", says);

        // Knees and feet.
        let soles = ["l", "r"].map(|s| self.skin(now, |b| b == format!("foot_{s}") || b == format!("ball_{s}")));
        let ways = [0, 1].map(|s| (at(ball[s]) - at(foot[s])).with_y(0.0).normalize_or(Vec3::Z));
        let shoe = [0, 1].map(|s| {
            soles[s].iter().map(|v| (*v - at(foot[s])).dot(ways[s])).fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)))
        });
        for s in [lead, 1 - lead] {
            let l = s == lead;
            let shin = at(calf[s]) - at(foot[s]);
            let out = if s == 0 { Vec3::X } else { Vec3::NEG_X };
            // On a slope the legs lean with the body.
            let tip = p.slope.x.atan().to_degrees().abs();
            let lean = shin.dot(out).atan2(shin.y).to_degrees();
            let what = if l { "lean of the lead shin outwards" } else { "lean of the trail shin outwards" };
            let says = ["knock-kneed: the knee falls inwards", "the knee falls outwards, away from the other"];
            add(what, lean, -12.8 - tip, 1.7 + tip, "degrees", says);
            let across = shin.dot(ways[s].cross(Vec3::Y)).abs().atan2(shin.y).to_degrees();
            let what = if l { "lead knee beside the line of its foot" } else { "trail knee beside the line of its foot" };
            add(what, across, 0.0, 12.0 + tip, "degrees", ["", "the knee is not over its own foot"]);
            let what = if l { "lead knee before the ankle" } else { "trail knee before the ankle" };
            let says = ["the knee is behind the ankle", "the knee is far past the ball of the foot"];
            let over = (at(ball[s]) - at(foot[s])).dot(ways[s]) + 0.05;
            add(what, shin.dot(ways[s]) * 1000.0, -20.0, over * 1000.0, "mm", says);
            let flex = (at(calf[s]) - at(thigh[s])).angle_between(at(foot[s]) - at(calf[s])).to_degrees();
            let what = if l { "bend of the lead knee" } else { "bend of the trail knee" };
            // The upper leg bends more on a slope, and both do for a ball below the feet.
            let more = tip * 2.0 + if p.slope.y < 0.0 { 15.0 } else { 0.0 };
            add(what, flex, 5.0, 35.0 + more, "degrees", ["the leg is locked", "he squats, half sitting"]);
            let yaw = ways[s].dot(out).atan2(ways[s].z).to_degrees();
            let what = if l { "lead foot turned out" } else { "trail foot turned out" };
            add(what, yaw, -5.0, 32.5, "degrees", ["pigeon-toed", "the foot is turned out like a dancer's"]);
        }

        // Weight between the feet, and between heel and toes.
        let shoulder = mid(upper);
        let mut sum = at(self.id("head")) * 0.081 + hip.lerp(shoulder, 0.5) * 0.497;
        for s in 0..2 {
            sum += at(upper[s]).lerp(at(lower[s]), 0.436) * 0.028 + at(lower[s]).lerp(at(wrist[s]), 0.682) * 0.022;
            sum += at(thigh[s]).lerp(at(calf[s]), 0.433) * 0.100 + at(calf[s]).lerp(at(foot[s]), 0.433) * 0.0465;
            sum += at(foot[s]).midpoint(at(ball[s])) * 0.0145;
        }
        let under = |s: usize| at(foot[s]) + ways[s] * (shoe[s].0 + shoe[s].1) * 0.5;
        let (a, b) = (under(1 - lead), under(lead));
        let share = (sum - a).with_y(0.0).dot((b - a).with_y(0.0)) / (b - a).with_y(0.0).length_squared() * 100.0;
        let slack = if p.slope.x == 0.0 { 0.0 } else { 15.0 };
        let says = ["he hangs back on the trail foot", "he hangs over the lead foot"];
        add("weight on the lead foot", share, 37.0 - slack, 69.0 + slack, "%", says);
        let long = (shoe[0].1 - shoe[0].0 + shoe[1].1 - shoe[1].0) * 0.5;
        let along = 50.0 + (sum - a.lerp(b, share / 100.0)).dot(Vec3::Z) / long * 100.0;
        let says = ["he falls over backwards: the seat is too far behind", "he falls on his face"];
        add("weight from heel to toe", along, 25.0, 75.0, "%", says);
        let rest = |i: usize| Vec3::from(self.rest[i].translation);
        let broad = rest(upper[0]).distance(rest(upper[1]));
        let wide = (b - a).with_y(0.0).length() / broad;
        let says = ["the feet are too close", "the feet are too far apart"];
        add("feet apart, in widths of the shoulders", wide * 100.0, if putt { 50.0 } else { 80.0 }, 190.0, "%", says);

        // Arms. Shoulders come forward a little, but the chest between them stays as broad as it is.
        let says = ["the shoulders are squeezed together", ""];
        let squeezed = at(upper[0]).distance(at(upper[1])) / broad * 100.0;
        add("width of the shoulders, of what it is at rest", squeezed, 80.0, 120.0, "%", says);
        let hang = mid(wrist) - shoulder;
        let says = ["the hands are pulled in under the body", "he reaches for the ball"];
        add("arms ahead of hanging straight down", hang.z.atan2(-hang.y).to_degrees(), -10.0, 25.0, "degrees", says);
        // With the hands apart the upper one is nearer to the shoulder and its elbow has to bend.
        let apart = at(wrist[0]).distance(at(wrist[1])) > 0.16;
        for s in [lead, 1 - lead] {
            let l = s == lead;
            let flex = (at(lower[s]) - at(upper[s])).angle_between(at(wrist[s]) - at(lower[s])).to_degrees();
            let what = if l { "bend of the lead elbow" } else { "bend of the trail elbow" };
            add(
                what,
                flex,
                0.0,
                if putt {
                    80.0
                } else if apart && l {
                    70.0
                } else {
                    45.0
                },
                "degrees",
                ["", "the arm is folded"],
            );
            let Some(shape) = self.skel.shape(s) else { continue };
            let fore = (at(wrist[s]) - at(lower[s])).normalize_or(Vec3::NEG_Y);
            let [fingers, thumb, palm] = shape.axes.map(|x| turn(wrist[s]) * x);
            let all = fore.angle_between(fingers).to_degrees();
            let (back, up) = (fore.dot(palm), -fore.dot(thumb));
            let part = all / back.hypot(up).max(1e-5);
            let what = if l { "lead wrist bent back" } else { "trail wrist bent back" };
            let says = ["the wrist is bent sharply towards the palm", "the wrist is bent back sharply"];
            add(what, back * part, -20.0, if l { 30.0 } else { 40.0 }, "degrees", says);
            let what = if l { "lead wrist sideways, to the thumb" } else { "trail wrist sideways, to the thumb" };
            let says = ["the wrist is bent sharply to the little finger", "the wrist is bent sharply to the thumb"];
            add(what, up * part, -35.0, 20.0, "degrees", says);
        }
        for a in self.body.angles(&self.skel, now) {
            let left = a.joint.starts_with("left");
            let l = left != p.left;
            let what = match a.joint.trim_start_matches("left ").trim_start_matches("right ") {
                "wrist bend" | "wrist sideways" | "elbow" => continue,
                "neck" => {
                    add("turn of the neck", a.now, 0.0, 80.0, "degrees", ["", "the head is wrung round"]);
                    continue;
                }
                "forearm turn" if l => "turn of the lead forearm, past its range",
                "forearm turn" => "turn of the trail forearm, past its range",
                _ if l => "lead shoulder, past its range",
                _ => "trail shoulder, past its range",
            };
            add(what, a.over.max(0.0), 0.0, 0.5, "degrees", ["", "no joint does that"]);
        }
        all
    }
}

/// The settled address as the game shows it: some seconds with every small move in it.
fn settled(w: &Sitter, st: &Stance, left: bool, slope: Vec2) -> Vec<(f32, Still)> {
    let mut st = *st;
    // For a left-handed player the target is on the other side.
    let own = Vec2::new(if left { -slope.x } else { slope.x }, slope.y);
    st.ball.y = slope.dot(st.ball.xz());
    let mut now: Option<Pose> = None;
    let mut all = vec![];
    for i in 0..240 {
        let t = i as f32 / 30.0;
        let (want, rate) = swing_pose(&st, st.style, Motion::Address, t);
        let want = if left { want.mirror() } else { want };
        let mut pose = now.map_or(want, |old| old.follow(&want, rate, 1.0 / 30.0));
        let whole = pose.with(|p| (p.long, p.toe) = (st.make.len, if left { -st.make.toe } else { st.make.toe }));
        let under = pose.feet.map(|f| own.dot(f.at.xz()) * w.skel.size);
        let mut s = w.skel.go_on(&whole, &mut pose, under, [own; 2], [Vec2::ZERO; 2], rate, 1.0 / 30.0);
        now = Some(pose);
        if i >= 60 && i % 45 == 0 {
            all.push((t, w.still(&st, &mut s, left, own)));
        }
    }
    all
}

/// A pose kept in a file, so that no later change of the rig can improve it.
fn keep(w: &Sitter, p: &Still) -> String {
    let mut out = String::from("# A bad pose, kept to test the gate. Bone, turn (x y z w), place in its parent.\n");
    let mut line = |name: &str, n: &[f32]| {
        out += name;
        for x in n {
            out += &format!(" {x:.4}");
        }
        out += "\n";
    };
    for (i, (name, up, _)) in w.raw.bones.iter().enumerate() {
        let own = up.map_or(p.now[i], |u| p.now[u].inverse() * p.now[i]);
        let (_, q, t) = own.to_scale_rotation_translation();
        line(name, &[q.x, q.y, q.z, q.w, t.x, t.y, t.z]);
    }
    line("=grip", &p.grip.to_array());
    line("=club", &p.club.to_array());
    line("=ball", &p.ball.to_array());
    let m = &p.make;
    line("=make", &[m.len, m.lie, m.loft, m.face.x, m.face.y, m.face.z, m.toe]);
    out
}

fn kept(w: &Sitter, text: &str) -> Still {
    let rows: BTreeMap<&str, Vec<f32>> = text
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once(' '))
        .map(|(name, n)| (name, n.split(' ').map(|x| x.parse().expect("a number")).collect()))
        .collect();
    let now = w.raw.whole(w.raw.bones.iter().map(|(name, _, rest)| {
        rows.get(name.as_str()).map_or(*rest, |n| Transform {
            translation: Vec3::new(n[4], n[5], n[6]),
            rotation: Quat::from_xyzw(n[0], n[1], n[2], n[3]).normalize(),
            ..default()
        })
    }));
    let v = |name: &str| Vec3::from_slice(&rows[name]);
    let (q, m) = (&rows["=club"], &rows["=make"]);
    Still {
        now,
        grip: v("=grip"),
        club: Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize(),
        make: Make { len: m[0], lie: m[1], loft: m[2], face: Vec3::new(m[3], m[4], m[5]), toe: m[6] },
        ball: v("=ball"),
        left: false,
        slope: Vec2::ZERO,
    }
}

fn faults(w: &Sitter, p: &Still) -> Vec<Measure> {
    w.measure(p).into_iter().filter(|m| m.over() > 0.0 || m.now.is_nan()).collect()
}

fn kind(club: Club) -> &'static str {
    match club {
        Club::Driver => "driver",
        Club::Putter => "putter",
        c if c.is_wedge() => "wedge",
        _ => "iron",
    }
}

/// Every golfer, outfit, kind of club, hand and slope: worst size of each fault, and where.
fn look(see: impl Fn(&str, &Measure) + Sync) -> BTreeMap<String, (f32, String, BTreeSet<String>)> {
    let all = std::sync::Mutex::new(BTreeMap::new());
    everybody(|g, name, skel| {
        let w = Sitter::new(name).expect("a model");
        for st in stances(g, skel).iter().skip(1) {
            for left in [false, true] {
                for (ground, slope) in SLOPES {
                    for (t, p) in settled(&w, st, left, slope) {
                        let hand = if left { "left-handed" } else { "right-handed" };
                        for m in w.measure(&p) {
                            see(&format!("{name} {} {hand} {ground} {t:.0}", kind(st.club)), &m);
                            if m.over() <= 0.0 {
                                continue;
                            }
                            let mut all = all.lock().expect("faults");
                            let key = format!("{name} {}: {}", kind(st.club), m.what);
                            let f: &mut (f32, String, BTreeSet<String>) = all.entry(key).or_default();
                            f.2.insert(format!("{hand}, {ground}"));
                            if m.over() > f.0 {
                                (f.0, f.1) = (m.over(), format!("{}, {hand}, {ground}, {t:.0} s", m.words()));
                            }
                        }
                    }
                }
            }
        }
    });
    all.into_inner().expect("faults")
}

/// Everybody stands at the ball like a golfer, apart from what is known and still to be repaired.
#[test]
fn everybody_stands_like_a_golfer() {
    if raw("juno_v2").is_none() {
        return missing("juno_v2");
    }
    let now = look(|_, _| ());
    let known: BTreeSet<&str> = KNOWN.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let new: Vec<_> = now
        .iter()
        .filter(|(k, f)| f.0 > EDGE && !known.contains(k.as_str()))
        .map(|(k, f)| format!("  {k}\n    {}", f.1))
        .collect();
    let done: Vec<_> = known.iter().filter(|k| !now.contains_key(**k)).map(|k| format!("  {k}")).collect();
    assert!(new.is_empty(), "{} new faults at address. Repair the pose, do not add to the list:\n{}", new.len(), new.join("\n"));
    assert!(done.is_empty(), "repaired, well done. Strike these from people/gate/known.txt:\n{}", done.join("\n"));
}

/// The gate itself: it has to refuse the pose of the public picture, for the reasons a person sees.
#[test]
fn the_gate_refuses_the_bad_picture() {
    let Some(w) = Sitter::new("crappy_v4") else { return missing("crappy_v4") };
    for (club, text) in BAD {
        let all = faults(&w, &kept(&w, text));
        let said = all.iter().map(Measure::words).collect::<Vec<_>>().join("\n");
        println!("crappy_v4 {club}, picture of 02:30:\n{said}\n");
        for what in [
            "butt of the club ahead of the knees",
            "angle between trunk and thighs",
            "bend of the back from hips to chest",
            "bend of the lead knee",
            "bend of the trail knee",
            "trail wrist sideways, to the thumb",
        ] {
            assert!(all.iter().any(|m| m.what == what), "{club}: the gate does not see \"{what}\". It says:\n{said}");
        }
    }
}

/// For whoever repairs a pose: all numbers. `GATE=crappy_v4` shows one model, `KEEP=FOLDER` keeps Crappy's address.
#[test]
#[ignore = "a table to read, not a test"]
fn what_the_gate_sees() {
    let only = std::env::var("GATE").unwrap_or_default();
    if let Ok(folder) = std::env::var("KEEP") {
        let w = Sitter::new("crappy_v4").expect("a model");
        let g = fairwhirl_content::golfers::golfers().into_iter().find(|g| g.id == "crappy").expect("Crappy");
        for st in stances(&g, &w.skel).iter().skip(1).take(2) {
            let (_, p) = settled(&w, st, false, Vec2::ZERO).remove(1);
            std::fs::write(format!("{folder}/crappy_{}.txt", kind(st.club)), keep(&w, &p)).expect("written");
        }
    }
    let rows = std::sync::Mutex::new(BTreeMap::<String, (f32, f32)>::new());
    let all = look(|who, m| {
        if who.starts_with(&only) && who.contains("right-handed level") {
            let who = who.split(" right").next().unwrap_or_default();
            let key = format!("{who:<22} {:<44} {:>6.0} to {:<6.0}", m.what, m.low, m.high);
            let mut rows = rows.lock().expect("rows");
            let r = rows.entry(key).or_insert((f32::MAX, f32::MIN));
            *r = (r.0.min(m.now), r.1.max(m.now));
        }
    });
    for (k, (a, b)) in rows.into_inner().expect("rows") {
        println!("{k} | {a:.0} .. {b:.0}");
    }
    for (k, f) in &all {
        println!("FAULT {k} | {} | {} of 10", f.1, f.2.len());
    }
}
