// SPDX-License-Identifier: Apache-2.0
//! What golfers do after a shot, in the menus and with the flagstick is measured on the skinned models, frame by frame:
//! no joint past its range, no elbow that turns over, no hand in the neck.

use super::{
    drill::{DT, Script, asides, dressed, everybody, missing, raw, stances, step, turns},
    joints::{self, Body},
    moves::Stance,
    pals,
    rig::Skeleton,
};
use bevy::{math::Affine3A, prelude::*};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// Known faults of today. A new fault fails the test, and so does a line here that is repaired: strike it out.
const KNOWN: &str = include_str!("gate/feelings.txt");

/// Degrees an elbow may turn about the line from shoulder to hand in one frame of a sixtieth: 720 a second.
const ELBOW: f32 = 12.0;
/// Metres an elbow may be above the shoulder with the hand below it.
const WING: f32 = 0.02;
/// Degrees past the range of a joint before it is a fault: the ranges are averages.
const PAST: f32 = 8.0;
/// A hand that carries the club alone holds it loosely: the club turns in the fingers by that much, and the wrist less.
const LOOSE: f32 = 20.0;
/// Metres of a hand or forearm that may lie in the head, trunk or a leg: skin and cloth give way. Nothing goes into the neck.
const PRESS: f32 = 0.020;
const NECK: f32 = 0.004;
/// Degrees or millimetres a known fault may grow before it counts as a new one: computers round differently.
const SAME: f32 = 2.0;

type Found = BTreeMap<String, (f32, u32, String)>;

/// Which way an elbow points off the line from shoulder to hand. None for an arm that is nearly straight.
struct Elbow {
    line: Vec3,
    way: Option<Vec3>,
    /// Metres it is above the shoulder while the hand is below: a wing.
    wing: f32,
}

fn elbows(ids: [[usize; 3]; 2], now: &[Affine3A]) -> [Elbow; 2] {
    ids.map(|id| {
        let [a, b, c] = id.map(|i| Vec3::from(now[i].translation));
        let line = (c - a).normalize_or(Vec3::NEG_Y);
        let off = (b - a).reject_from(line);
        let wing = if c.y < a.y { b.y - a.y } else { 0.0 };
        Elbow { line, way: (off.length() > 0.035).then(|| off.normalize()), wing }
    })
}

/// Degrees an elbow turned over since the last frame, apart from what the arm as a whole did.
fn turned(old: &Elbow, new: &Elbow) -> Option<f32> {
    let was = Quat::from_rotation_arc(old.line, new.line) * old.way?;
    Some(was.angle_between(new.way?).to_degrees())
}

fn look(only: &str) -> Found {
    let all = Mutex::new(Found::new());
    everybody(|g, name, skel| {
        if !name.starts_with(only) {
            return;
        }
        // The same moves in every outfit.
        let who = name.split('_').next().unwrap_or(name);
        let st = stances(g, skel)[0];
        let scripts: Vec<Script> = turns(&st, DT).into_iter().chain(asides(&st)).collect();
        measure(who, name, skel, &st, &scripts, &all);
    });
    // And what the caddies do beside them.
    let all_golfers = fairwhirl_content::golfers::golfers();
    let caddies: std::collections::BTreeSet<_> = all_golfers.iter().map(|g| g.caddie.as_str()).collect();
    for name in caddies.into_iter().filter(|n| n.starts_with(only)) {
        let Some(skel) = raw(name).and_then(|r| dressed(&r)) else {
            missing(name);
            continue;
        };
        let mut st = stances(&all_golfers[0], &skel)[0];
        st.make.len = 0.001;
        measure(name.split('_').next().unwrap_or(name), name, &skel, &st, &pals::scripts(&skel, name.starts_with("bruno")), &all);
    }
    all.into_inner().expect("faults")
}

/// Every fault of somebody in some moves.
fn measure(who: &str, name: &str, skel: &Skeleton, st: &Stance, scripts: &[Script], all: &Mutex<Found>) {
    let raw = raw(name).expect("a model");
    let body = Body::new(&raw).expect("a body");
    let bone = |n: &str| raw.bones.iter().position(|b| b.0 == n).expect("a bone");
    let ids = ["l", "r"].map(|s| ["upperarm", "lowerarm", "hand"].map(|n| bone(&format!("{n}_{s}"))));
    let mut found = Found::new();
    for (script, left) in scripts.iter().flat_map(|s| [(s, false), (s, true)]) {
        let (mut now, mut last) = (None, None::<[Elbow; 2]>);
        for frame in script {
            let (what, t) = (frame.0, frame.1);
            let mut s = step(skel, st, &mut now, frame, DT, left);
            let bones = joints::solved(&raw, skel, &mut s);
            let arms = elbows(ids, &bones);
            if ["finish", "address", "to the ball", "pulled out of it"].contains(&what) {
                last = Some(arms);
                continue;
            }
            let mut add = |part: String, size: f32, unit: &str| {
                let f = found.entry(format!("{who} {what}: {part}")).or_default();
                f.1 += 1;
                if size > f.0 {
                    (f.0, f.2) = (size, format!("{unit}, left {left}, {t:.2}"));
                }
            };
            // For a left-handed player the same hand is on the other side.
            let hand = |side: usize| if (side == 1) != left { "free" } else { "club" };
            if let Some(last) = &last {
                for side in 0..2 {
                    if let Some(a) = turned(&last[side], &arms[side]).filter(|a| *a > ELBOW) {
                        add(format!("{} elbow turns over", hand(side)), a, "degrees in a frame");
                    }
                }
            }
            for side in (0..2).filter(|s| arms[*s].wing > WING) {
                add(format!("{} elbow like a wing", hand(side)), arms[side].wing * 1000.0, "mm");
            }
            let alone = frame.2.hands[0].lock > 0.5 && frame.2.hands[1].lock < 0.5;
            for a in &body.angles(skel, &bones) {
                let (side, joint) = a.joint.split_once(' ').unwrap_or(("", &a.joint));
                let which = hand(usize::from(side == "right"));
                let loose = if alone && which == "club" && joint.starts_with("wrist") { LOOSE } else { 0.0 };
                if a.over > PAST + loose {
                    let part = if side.is_empty() { joint.into() } else { format!("{which} {joint}") };
                    add(part, a.over, "degrees too far");
                }
            }
            for i in body.inside(&bones).iter().filter(|i| i.into != "hair" && i.into != "hem") {
                if i.limb != "upper arm" && i.long > if i.into == "neck" { NECK } else { PRESS } {
                    add(format!("{} {} in the {}", hand(i.side), i.limb, i.into), i.long * 1000.0, "mm");
                }
            }
            last = Some(arms);
        }
    }
    let mut all = all.lock().expect("faults");
    for (key, f) in found {
        let worst = all.entry(key).or_default();
        *worst = if f.0 > worst.0 { (f.0, f.1 + worst.1, f.2) } else { (worst.0, f.1 + worst.1, worst.2.clone()) };
    }
}

/// Nobody feels anything with an arm inside out, apart from what is known and still to be repaired.
#[test]
fn everybody_feels_like_a_person() {
    if raw("juno_v2").is_none() {
        return missing("juno_v2");
    }
    let now = look("");
    let known: BTreeMap<&str, f32> = KNOWN
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split_once(" | ").expect("a fault and its size"))
        .map(|(k, size)| (k, size.parse().expect("a number")))
        .collect();
    let say = |k: &String, f: &(f32, u32, String)| format!("  {k} | {:.0}\n    {}, {} frames", f.0.ceil(), f.2, f.1);
    let as_known = |k: &String, size: f32| known.get(k.as_str()).is_some_and(|most| size <= most + SAME);
    let new: Vec<_> = now.iter().filter(|(k, f)| !as_known(k, f.0)).map(|(k, f)| say(k, f)).collect();
    let done: Vec<_> = known.keys().filter(|k| !now.contains_key(**k)).map(|k| format!("  {k}")).collect();
    assert!(new.is_empty(), "{} new or bigger faults. Repair the move, do not add to the list:\n{}", new.len(), new.join("\n"));
    assert!(done.is_empty(), "repaired, well done. Strike these from people/gate/feelings.txt:\n{}", done.join("\n"));
}

/// For whoever repairs a move: all numbers. `FEEL=crappy` shows the models that begin so.
#[test]
#[ignore = "prints a list"]
fn feelings_in_full() {
    for (k, (size, n, note)) in look(&std::env::var("FEEL").unwrap_or_default()) {
        println!("FEEL {k} | {:.0} {note}, {n} frames", size.ceil());
    }
}
