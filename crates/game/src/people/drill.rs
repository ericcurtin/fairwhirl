// SPDX-License-Identifier: Apache-2.0
//! Every golfer in every outfit goes through every move, frame by frame, with the real models.

use super::{
    BAG, POLE, beside_bag,
    body::{Part, air},
    grip,
    moves::{self, Stance, THROW, Watch},
    rig::{Limb, Pose, Skeleton, Solved},
    show, swing_pose,
};
use crate::play::{Feeling, Motion, SLAP};
use bevy::{math::Affine3A, prelude::*};
use fairwhirl_content::golfers::{Golfer, SwingStyle, golfers};
use fairwhirl_core::Club;

const DT: f32 = 1.0 / 60.0;
/// Slow and fast computers.
const RATES: [f32; 3] = [20.0, 30.0, 144.0];
const FEELINGS: [Feeling; 6] =
    [Feeling::Record, Feeling::Thrilled, Feeling::Pleased, Feeling::Calm, Feeling::Cross, Feeling::Furious];

/// The bones of a model, and each point of its skin with the bone it follows most.
type Raw = (Vec<(String, Option<usize>, Transform)>, Vec<(Vec3, usize)>);

/// The skeleton and the size of a model. None without the bundle.
fn model(name: &str) -> Option<Skeleton> {
    let (list, skin) = raw(name)?;
    let mut skel = Skeleton::new(&list)?;
    skel.wear(&skin);
    Some(skel)
}

fn raw(name: &str) -> Option<Raw> {
    let file = std::path::Path::new(&crate::bundle::folder()).join(format!("people/{name}.glb"));
    let gltf::Gltf { document, blob } = gltf::Gltf::from_slice(&std::fs::read(file).ok()?).ok()?;
    let blob = blob?;
    let (mut list, mut ids) = (vec![], std::collections::HashMap::new());
    let mut todo = vec![(document.nodes().find(|n| n.name() == Some("pelvis"))?, None)];
    while let Some((n, parent)) = todo.pop() {
        let (t, r, _) = n.transform().decomposed();
        let me = list.len();
        ids.insert(n.index(), me);
        let at = Transform { translation: t.into(), rotation: Quat::from_array(r), ..default() };
        list.push((n.name().unwrap_or_default().to_string(), parent, at));
        todo.extend(n.children().map(|c| (c, Some(me))));
    }
    let joints: Vec<_> = document.skins().next()?.joints().map(|j| ids.get(&j.index()).copied()).collect();
    let mut skin = vec![];
    for p in document.meshes().flat_map(|m| m.primitives()) {
        let r = p.reader(|_| Some(&blob));
        let (Some(at), Some(j), Some(w)) = (r.read_positions(), r.read_joints(0), r.read_weights(0)) else { continue };
        for ((at, j), w) in at.zip(j.into_u16()).zip(w.into_f32()) {
            let most = (0..4).max_by(|a, b| w[*a].total_cmp(&w[*b])).unwrap_or(0);
            skin.extend(joints[j[most] as usize].map(|b| (Vec3::from(at), b)));
        }
    }
    Some((list, skin))
}

/// What is wanted in each frame, and how fast.
type Script = Vec<(&'static str, f32, Pose, f32)>;

fn add(to: &mut Script, dt: f32, name: &'static str, long: f32, f: impl Fn(f32) -> (Pose, f32)) {
    to.extend((0..(long / dt).ceil() as usize).map(|i| {
        let t = i as f32 * dt;
        let (p, rate) = f(t);
        (name, t, p, rate)
    }));
}

/// One shot from waiting to the mood after it.
fn shot(st: &Stance, dt: f32, power: f32, f: Feeling, n: u32) -> Script {
    let mut s = vec![];
    let style = st.style;
    let long = match st.club {
        _ if st.slaps() => SLAP,
        Club::Putter => 0.14,
        _ => 0.09,
    };
    let mut go = |name, long, m: &dyn Fn(f32) -> Motion| add(&mut s, dt, name, long, |t| swing_pose(st, style, m(t), t));
    go("wait", 0.5, &|_| Motion::Wait);
    go("address", 0.8, &|_| Motion::Address);
    // Half way back, and a change of mind.
    go("back", 0.5, &|t| Motion::Back(power * t * 1.2));
    go("again", 0.5, &|_| Motion::Address);
    go("back", 0.9, &|t| Motion::Back(power * (t / 0.8).min(1.0)));
    if !st.slaps() {
        go("flick", 0.18, &|t| Motion::Flick(t / 0.18, power));
    }
    go("down", long + dt, &|t| Motion::Down((long - t).max(0.0), power));
    go("through", 3.6, &|t| Motion::Through(t, power));
    add(&mut s, dt, "mood", 5.0, |t| (moves::feel(style, f, t, n).with(|p| p.root_yaw += 38.0), moves::settle(t)));
    if moves::hurls(style, f, n) {
        // From here the club flies by itself.
        for f in s.iter_mut().filter(|f| f.0 == "mood" && f.1 > THROW.0) {
            f.0 = "hurled";
        }
    }
    s
}

/// Moves before a shot and for the camera.
fn turns(st: &Stance, dt: f32) -> Vec<Script> {
    let mut all: Vec<Script> = vec![];
    let mut one = |name, long, f: &dyn Fn(f32) -> Pose| {
        let mut s = vec![];
        add(&mut s, dt, name, long, |t| (f(t), 14.0));
        add(&mut s, dt, "address", 0.8, |t| swing_pose(st, st.style, Motion::Address, t));
        all.push(s);
    };
    match st.style {
        SwingStyle::Elegant => {
            one("juggle", show::JUGGLE, &|t| show::juggle(t).0);
            one("dribble", show::JUGGLE, &|t| show::dribble(t).0);
            one("hair", 2.1, &show::hair_flick);
            one("autograph", 4.0, &|t| show::autograph(t).0);
        }
        SwingStyle::SlapShot => {
            one("nose", 3.5, &|t| {
                show::nose_to_nose(t + 0.40).with(|p| p.root = Vec3::new(st.ball.x - 0.02, 0.0, st.ball.z - 0.80))
            });
            // Here the flagstick is in his hands, not a club.
            let mut s = vec![];
            add(&mut s, dt, "wrestle", 5.0, |t| (show::wrestle(t).with(|p| p.root_yaw += 38.0), moves::settle(t)));
            all.push(s);
        }
        _ => {}
    }
    all
}

/// One frame as the game does it.
fn step(
    skel: &Skeleton,
    st: &Stance,
    now: &mut Option<Pose>,
    frame: &(&'static str, f32, Pose, f32),
    dt: f32,
    left: bool,
) -> Solved {
    let (name, _, want, rate) = frame;
    let want = if left { want.mirror() } else { *want };
    let mut pose = now.filter(|_| *rate < 90.0).map_or(want, |old| old.follow(&want, *rate, dt));
    let whole = pose.with(|p| {
        (p.long, p.toe) = (st.make.len, if left { -st.make.toe } else { st.make.toe });
        if *name == "wrestle" {
            (p.long, p.toe, p.over) = (POLE, 0.05, POLE);
        } else if *name == "hurled" {
            p.long = 0.0;
        }
    });
    let s = skel.solve(&whole, [0.0; 2], [Vec2::ZERO; 2]);
    pose.keep(&s, skel.size);
    // Whatever comes next starts afresh once the club is out of the hands.
    *now = (whole.long > 0.0).then_some(pose);
    s
}

/// Plays a script as the game does.
fn run(skel: &Skeleton, st: &Stance, script: &Script, dt: f32, left: bool, mut see: impl FnMut(&str, f32, &Solved)) {
    let mut now = None;
    for frame in script {
        let s = step(skel, st, &mut now, frame, dt, left);
        see(frame.0, frame.1, &s);
    }
}

/// Only a copy of the code without the models may skip a test.
fn missing(name: &str) {
    assert!(
        std::env::var_os("FAIRWHIRL_NO_ASSETS").is_some(),
        "no model of {name} in {}: fetch them with `cargo xtask assets`, or set FAIRWHIRL_NO_ASSETS=1",
        crate::bundle::folder()
    );
}

fn everybody(check: impl Fn(&Golfer, &str, &Skeleton) + Sync) {
    let all = golfers();
    std::thread::scope(|s| {
        for g in &all {
            let check = &check;
            s.spawn(move || {
                let mut worn: Vec<&str> = g.outfits.iter().map(|o| o.model.as_str()).collect();
                if worn.is_empty() {
                    worn.push(&g.id);
                }
                for name in worn {
                    match model(name) {
                        Some(skel) => check(g, name, &skel),
                        None => missing(name),
                    }
                }
            });
        }
    });
}

/// Clubs in bodies: for each move how deep, how often and where first.
#[derive(Default)]
struct Faults(std::sync::Mutex<std::collections::BTreeMap<String, (f32, u32, String)>>);

impl Faults {
    fn look(&self, skel: &Skeleton, s: &Solved, key: impl Fn() -> String, note: impl Fn() -> String) {
        let Some(touch) = s.touch.filter(|t| t.deep > DEEP) else { return };
        let mut all = self.0.lock().expect("faults");
        let f = all.entry(key()).or_default();
        f.1 += 1;
        if touch.deep > f.0 {
            let tube = &skel.tubes()[touch.tube];
            let part = match tube.part {
                Part::Arm(s, _) => format!("{} {}", ["left", "right"][s], tube.name),
                Part::Bone(_) => tube.name.clone(),
            };
            (f.0, f.2) = (touch.deep, format!("{}, {part}, {:.2} m down", note(), touch.down));
        }
    }

    fn none(self) {
        let mut all: Vec<_> = self.0.into_inner().expect("faults").into_iter().collect();
        all.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        let list: Vec<_> =
            all.iter().map(|(k, (deep, n, note))| format!("{k}: {:.0} mm, {n} frames, {note}", deep * 1000.0)).collect();
        assert!(list.is_empty(), "clubs in bodies:\n{}", list.join("\n"));
    }
}

/// Between swings the club turns at an even pace.
fn calm(what: &str) -> bool {
    !["flick", "down", "through", "hurled"].contains(&what)
}

/// Everything somebody does with some clubs.
fn scripts(st: &Stance, i: usize, dt: f32) -> Vec<Script> {
    let mut all = vec![];
    if i == 0 {
        for quiet in [false, true] {
            let mut menu = vec![];
            add(&mut menu, dt, "menu", if quiet { 3.0 } else { 34.0 }, |t| show::on_show(st.style, t, quiet));
            all.push(menu);
        }
        all.extend(turns(st, dt));
    }
    for (j, f) in FEELINGS.into_iter().enumerate() {
        // Every mood with the first club, two with each of the others.
        for n in (0..2).filter(|n| i == 0 || (j + n * 2) % 4 == i - 1) {
            all.push(shot(st, dt, if (j + n).is_multiple_of(3) { 0.6 } else { 1.0 }, f, n as u32));
        }
    }
    all
}

fn stances(g: &Golfer, skel: &Skeleton) -> Vec<Stance> {
    let clubs = [g.favourite, Club::Driver, Club::Iron7, Club::Sand, Club::Putter];
    let stance = |club| {
        let mut st = Stance::new(club, &g.putter, skel.size, g.style);
        st.suit(skel);
        st
    };
    clubs.into_iter().map(stance).collect()
}

/// The club never enters the body, hair or clothes, and never jumps from one place to another.
#[test]
fn clubs_stay_outside() {
    let bad = Faults::default();
    everybody(|g, name, skel| {
        for (i, st) in stances(g, skel).iter().enumerate() {
            for (script, left) in scripts(st, i, DT).iter().flat_map(|s| [(s, false), (s, true)]) {
                let mut last: Option<Quat> = None;
                run(skel, st, script, DT, left, |what, t, s| {
                    let note = || format!("{name}, {:?}, left {left}, {what} {t:.2}", st.club);
                    bad.look(skel, s, || format!("{name} {what}"), note);
                    if let Some(q) = last.filter(|_| calm(what)) {
                        let turn = q.angle_between(s.club).to_degrees();
                        assert!(turn < JUMP, "{}: club turns {turn:.0} degrees in a frame", note());
                    }
                    last = Some(s.club);
                });
            }
        }
    });
    bad.none();
}

/// The same on slow and fast computers.
#[test]
fn clubs_stay_outside_at_any_rate() {
    let bad = Faults::default();
    everybody(|g, name, skel| {
        let all = stances(g, skel);
        for (n, fps) in RATES.into_iter().enumerate() {
            for (i, st) in all.iter().enumerate() {
                for (k, script) in scripts(st, i, 1.0 / fps).iter().enumerate() {
                    let left = (k + i + n) % 2 == 1;
                    run(skel, st, script, 1.0 / fps, left, |what, t, s| {
                        let note = || format!("{:?}, left {left}, {fps} fps, {t:.2}", st.club);
                        bad.look(skel, s, || format!("{name} {what}"), note);
                    });
                }
            }
        }
    });
    bad.none();
}

/// Any move may be cut short: by the next shot, with another club, or by somebody new who appears in the middle of it.
#[test]
fn clubs_stay_outside_when_cut_short() {
    let bad = Faults::default();
    everybody(|g, name, skel| {
        let all = stances(g, skel);
        for (i, st) in all.iter().enumerate() {
            for (k, script) in scripts(st, i, DT).iter().enumerate() {
                let left = (k + i) % 2 == 1;
                let mut now = None;
                for (n, frame) in script.iter().enumerate() {
                    step(skel, st, &mut now, frame, DT, left);
                    // A prime number: each time another moment.
                    if (n + k) % 13 != 0 {
                        continue;
                    }
                    let note = |how: &str, t: f32| {
                        format!("{name}, {:?}, left {left}, {} {:.2}, {how} {t:.2}", st.club, frame.0, frame.1)
                    };
                    let s = step(skel, st, &mut None, frame, DT, left);
                    bad.look(skel, &s, || format!("{name} new in {}", frame.0), || note("starts here", 0.0));
                    let next = all[(i + n) % all.len()];
                    let mut after = vec![];
                    let mut go = |name, m: &dyn Fn(f32) -> Motion| {
                        add(&mut after, DT, name, 0.6, |t| swing_pose(&next, next.style, m(t), t))
                    };
                    match (n / 13) % 3 {
                        0 => go("then waits", &|_| Motion::Wait),
                        1 => go("then address", &|_| Motion::Address),
                        _ => go("then swings", &|t| Motion::Back(t * 1.6)),
                    }
                    let mut from = now.filter(|_| frame.0 != "wrestle");
                    for f in &after {
                        let s = step(skel, &next, &mut from, f, DT, left);
                        bad.look(
                            skel,
                            &s,
                            || format!("{name} {} {}", frame.0, f.0),
                            || format!("{} with {:?}", note(f.0, f.1), next.club),
                        );
                    }
                }
            }
        }
    });
    bad.none();
}

/// Shoes stand on the ground, also where it rises: never in it, and in the stance not above it, nor do they slide.
#[test]
fn feet_stand_on_the_ground() {
    everybody(|g, name, skel| {
        let (list, skin) = raw(name).expect("a model");
        let rest: Vec<Affine3A> = list.iter().fold(vec![], |mut all: Vec<Affine3A>, (_, up, t)| {
            all.push(up.map_or(Affine3A::IDENTITY, |u| all[u]) * t.compute_affine());
            all
        });
        let shoes = ["_l", "_r"].map(|side| {
            let on = |b: usize| ["foot", "ball"].iter().any(|n| list[b].0 == format!("{n}{side}"));
            let points = skin.iter().filter(|(p, b)| on(*b) && p.y < 0.03);
            points.map(|(p, b)| (rest[*b].inverse().transform_point3(*p), *b)).collect::<Vec<_>>()
        });
        assert!(shoes.iter().all(|s| s.len() > 20), "{name} has no shoes");
        let mut worst = std::collections::BTreeMap::<String, (f32, String)>::new();
        let mut note = |what: String, size: f32, most: f32, when: String| {
            let w = worst.entry(what).or_default();
            if size > most && size > w.0 {
                *w = (size, when);
            }
        };
        for (i, st) in stances(g, skel).iter().enumerate().filter(|(i, _)| [0, 1, 4].contains(i)) {
            for (k, slope) in [(0.0, 0.0), (0.08, 0.0), (-0.08, 0.0), (0.0, 0.08), (0.0, -0.08), (0.2, 0.1), (-0.2, -0.1)]
                .into_iter()
                .enumerate()
            {
                let slope = Vec2::from(slope);
                let mut st = *st;
                st.ball.y = slope.dot(st.ball.xz());
                let feeling = FEELINGS[(i + k) % 6];
                for left in [false, true] {
                    let mut now: Option<Pose> = None;
                    let mut stood: Option<[Vec3; 2]> = None;
                    for (what, t, want, rate) in shot(&st, DT, 1.0, feeling, k as u32) {
                        let want = if left { want.mirror() } else { want };
                        let mut pose = now.filter(|_| rate < 90.0).map_or(want, |old| old.follow(&want, rate, DT));
                        let slope = if left { Vec2::new(-slope.x, slope.y) } else { slope };
                        let yaw = Quat::from_rotation_y(pose.root_yaw.to_radians());
                        let root = pose.root * skel.size;
                        let base = |p: Vec3| root + yaw * p;
                        let rise = |v: Vec3| slope.dot(v.xz());
                        let s = skel.solve_on(
                            &pose.with(|p| (p.long, p.toe) = (st.make.len, if left { -st.make.toe } else { st.make.toe })),
                            pose.feet.map(|f| rise(base(f.at * skel.size))),
                            [Vec2::new(rise(yaw * Vec3::X), rise(yaw * Vec3::Z)); 2],
                            [Vec2::ZERO; 2],
                        );
                        pose.keep(&s, skel.size);
                        now = Some(pose);
                        let bones = s.bones.iter().zip(&list).fold(vec![], |mut all: Vec<Affine3A>, (t, (_, up, _))| {
                            all.push(up.map_or(Affine3A::IDENTITY, |u| all[u]) * t.compute_affine());
                            all
                        });
                        let when = |side: usize| format!("{:?}, left {left}, slope {slope}, {what} {t:.2}, foot {side} {feeling:?} root {} {:?} hips {} ankle {} at {}", st.club, pose.root, pose.feet[side], pose.hips, bones[list.iter().position(|b| b.0 == format!("foot{}", ["_l", "_r"][side])).unwrap()].translation, bones[0].translation);
                        let feet = [0, 1].map(|side| {
                            let at = |(p, b): &(Vec3, usize)| base(bones[*b].transform_point3(*p));
                            let low = shoes[side].iter().map(|p| at(p).y - rise(at(p))).fold(f32::MAX, f32::min);
                            note(format!("{name} {what} in the ground"), -low * 1000.0, 8.0, when(side));
                            if ["address", "again"].contains(&what) && t > 0.6 || st.club == Club::Putter && what == "back" {
                                note(format!("{name} {what} above the ground"), low * 1000.0, 8.0, when(side));
                            }
                            shoes[side].iter().map(at).sum::<Vec3>() / shoes[side].len() as f32
                        });
                        if ["address", "again", "back"].contains(&what) && st.club == Club::Putter {
                            // Once the stance is taken nothing moves.
                            if what == "address" && t < 0.7 {
                                continue;
                            }
                            let from = *stood.get_or_insert(feet);
                            for side in 0..2 {
                                note(format!("{name} {what} slides"), feet[side].distance(from[side]) * 1000.0, 6.0, when(side));
                            }
                        }
                    }
                }
            }
        }
        let list: Vec<_> =
            worst.iter().filter(|w| w.1.0 > 0.0).map(|(k, (mm, when))| format!("{k}: {mm:.0} mm, {when}")).collect();
        assert!(list.is_empty(), "shoes:\n{}", list.join("\n"));
    });
}

/// The bag stands beside the caddie, whatever he does.
#[test]
fn bags_stand_beside_caddies() {
    let mut caddies: Vec<String> = golfers().into_iter().map(|g| g.caddie).filter(|c| c != "moss").collect();
    caddies.sort();
    caddies.dedup();
    let moods = [Watch::Idle, Watch::Point, Watch::Track, Watch::Clap, Watch::Cheer, Watch::Groan];
    for name in caddies {
        let Some(skel) = model(&name) else {
            missing(&name);
            continue;
        };
        let parts: Vec<_> = skel.tubes().iter().map(|t| t.name.as_str()).collect();
        let mut now = None;
        for (i, watch) in moods.into_iter().chain(moods.into_iter().rev()).enumerate() {
            for n in 0..240 {
                let t = i as f32 * 4.0 + n as f32 * DT;
                // Half towards the golfer, half towards the camera, as `act` turns him.
                let want = beside_bag(watch, t, Vec3::new(0.3, -0.1, 0.95).normalize(), Vec3::new(0.79, 0.0, -0.61));
                let pose = now.map_or(want, |old: Pose| old.follow(&want, 8.0, DT));
                now = Some(pose);
                let s = skel.solve(&pose, [0.0; 2], [Vec2::ZERO; 2]);
                let turn = Quat::from_rotation_y(pose.root_yaw.to_radians());
                let ring = (0..8).map(|a| Quat::from_rotation_y(a as f32 * 0.785) * Vec3::X * 0.12);
                let bag = ring.flat_map(|p| (1..10).map(move |h| p + Vec3::Y * h as f32 * 0.09));
                let bag = bag.map(|p| (turn.inverse() * (BAG.transform_point(p) - pose.root * skel.size), 0.01));
                let air = air(skel.tubes(), &s.placed, &parts, bag) * 1000.0;
                assert!(air > -12.0, "{name}, {watch:?} {t:.2}: {:.0} mm in the bag", -air);
            }
        }
    }
}

/// Metres the club may press into cloth, and degrees it may turn in one frame between swings.
const DEEP: f32 = 0.012;
const JUMP: f32 = 48.0;

/// Whoever is chosen in the menus arrives at once, lively, and in an own way.
#[test]
fn entrances_are_lively() {
    let far = |a: &Pose, b: &Pose| {
        let place = |p: &Pose, x: Vec3| p.root + Quat::from_rotation_y(p.root_yaw.to_radians()) * x;
        let feet = (0..2).map(|s| place(a, a.feet[s].at).distance(place(b, b.feet[s].at)));
        let hands = (0..2).map(|s| a.hands[s].at.distance(b.hands[s].at) * (1.0 - a.hands[s].lock.max(b.hands[s].lock)));
        feet.chain(hands)
            .fold((a.root + a.grip).distance(b.root + b.grip), f32::max)
            .max((a.root + a.hips).distance(b.root + b.hips))
    };
    let mut seen: Vec<SwingStyle> = golfers().iter().map(|g| g.style).collect();
    seen.dedup();
    for (i, style) in seen.iter().enumerate() {
        let come = show::entrance(*style);
        let at = |t: f32| show::on_show(*style, t, false).0;
        assert!((1.0..=2.5).contains(&come.long), "{style:?}: takes {:.1} s", come.long);
        let first = (0..=18).map(|n| far(&at(0.0), &at(n as f32 / 60.0))).fold(0.0, f32::max);
        assert!(first > 0.06, "{style:?}: moves only {first:.2} m in 0.3 s");
        // It is all there from the first moment, and goes over into waiting.
        assert!(far(&at(0.0), &(come.pose)(0.0)) < 1e-4, "{style:?}: does not begin at the beginning");
        let ends = far(&(come.pose)(come.long), &at(come.long + 0.01));
        assert!(ends < 0.9, "{style:?}: jumps {ends:.2} m at the end");
        for other in &seen[..i] {
            let same =
                (0..12).map(|n| n as f32 * 0.1).map(|t| far(&at(t), &show::on_show(*other, t, false).0)).fold(0.0, f32::max);
            assert!(same > 0.15, "{style:?} arrives like {other:?}");
        }
        // Less motion: on the spot from the start.
        let quiet = |t: f32| show::on_show(*style, t, true).0;
        let walked = (0..=60).map(|n| quiet(n as f32 / 30.0).root.distance(quiet(0.0).root)).fold(0.0, f32::max);
        assert!(walked < 0.10, "{style:?}: the quiet version wanders {walked:.2} m");
    }
}

/// Both hands close on every club, for everybody, left- and right-handed: millimetres.
#[test]
fn hands_hold_the_club() {
    everybody(|g, name, skel| {
        for club in Club::ALL {
            let mut st = Stance::new(club, &g.putter, skel.size, g.style);
            st.suit(skel);
            for left in [false, true] {
                let who = format!("{name}, {club:?}, left {left}");
                let side = |p: Pose| if left { p.mirror() } else { p };
                let (lead, trail) = if left { (1, 0) } else { (0, 1) };
                let at = side(st.address());
                let holds = [lead, trail].map(|s| skel.hold(&at, s).expect("hands"));
                let shapes = [lead, trail].map(|s| skel.shape(s).expect("hands"));
                let apart = at.spread > 0.001;
                let mut hands = vec![];
                for (i, (hold, shape)) in holds.iter().zip(shapes).enumerate() {
                    let hand = ["lead", "trail"][i];
                    let parts = shape.parts(hold, &[0, 1, 2, 3, 4]);
                    for (n, part) in parts.iter().enumerate() {
                        // The root of the thumb is part of the palm. The little finger of the trail hand lies on the other hand.
                        let laps = i == 1 && !apart && n >= 12;
                        let air = shape.air(*part) * 1000.0;
                        let most = if n == 0 || laps {
                            48.0
                        } else if club == Club::Putter && n >= 12 {
                            8.0
                        } else {
                            4.0
                        };
                        assert!(
                            (-4.0..most).contains(&air),
                            "{who}: {hand} finger {} part {}: {air:.1} from the grip",
                            n / 3,
                            n % 3
                        );
                    }
                    for f in 1..4 {
                        // A finger bends like a trigger, a little away from the others.
                        let most = if i == 1 && f == 1 { 9.0 } else { 5.0 };
                        for j in 1..3 {
                            let gap = grip::gap(parts[f * 3 + j], parts[f * 3 + 3 + j]) * 1000.0;
                            assert!(gap < most, "{who}: {hand} fingers {f} and {} are {gap:.1} apart", f + 1);
                        }
                    }
                    hands.push(parts);
                }
                let between = hands[0].iter().flat_map(|a| hands[1].iter().map(|b| grip::gap(*a, *b))).fold(f32::MAX, f32::min);
                assert!(apart || between < 0.002, "{who}: hands are {:.1} apart", between * 1000.0);
                let top = hands[0].iter().map(|p| -p.0.y.max(p.1.y) - p.2).fold(f32::MAX, f32::min) * 1000.0;
                assert!((-6.0..14.0).contains(&top), "{who}: {top:.0} of the club show above the hands");

                // The face behind the ball, and both hands where the club is, through the whole swing.
                let hit = if st.slaps() { st.slap_down(1.0, 1.0) } else { st.down(1.0, 1.0) };
                for (what, pose, near) in [("address", st.address(), st.behind() + 0.008), ("strike", hit, 0.022)] {
                    let s = skel.solve(&side(pose), [0.0; 2], [Vec2::ZERO; 2]);
                    let mirror = Vec3::new(1.0, 1.0, if left { -1.0 } else { 1.0 });
                    let face = s.grip + s.club * ((st.make.in_club()) * mirror);
                    let ball = st.ball * Vec3::new(if left { -1.0 } else { 1.0 }, 1.0, 1.0) * skel.size + Vec3::Y * BALL;
                    let off = ball - face;
                    let (out, wide, up) = (off.x.abs() - BALL, off.z.abs(), off.y.abs());
                    assert!(
                        out.abs() < near && wide < 0.006 && up < if st.make.toe > 0.2 { 0.025 } else { 0.014 },
                        "{who}, {what}: face to ball {:.0} along, {:.0} to the toe, {:.0} up",
                        out * 1000.0,
                        wide * 1000.0,
                        up * 1000.0
                    );
                }
                let mut swing = vec![st.address(), hit];
                swing.extend([0.3, 0.6, 1.0].map(|k| st.back(k)));
                swing.extend([0.4, 0.8].map(|k| if st.slaps() { st.slap_down(k, 1.0) } else { st.down(k, 1.0) }));
                swing.extend([0.05, 0.2].map(|t| st.through(t, 1.0)));
                for (i, p) in swing.into_iter().enumerate() {
                    let p = side(p);
                    let s = skel.solve(&p, [0.0; 2], [Vec2::ZERO; 2]);
                    for h in [lead, trail] {
                        let hold = skel.hold(&p, h).expect("hands");
                        let off = (s.grip + s.club * hold.wrist).distance(s.hands[h]) * 1000.0;
                        assert!(off < 6.0, "{who}, moment {i}: hand {h} is {off:.0} from the club");
                    }
                }
            }
        }
    });
}

/// Shoulders, elbows, forearms and wrists stay where a golfer can have them, all the way through a swing: degrees.
#[test]
fn arms_look_natural() {
    everybody(|g, name, skel| {
        for club in Club::ALL {
            let mut st = Stance::new(club, &g.putter, skel.size, g.style);
            st.suit(skel);
            let putt = club == Club::Putter;
            for power in [1.0, 0.7] {
                let mut swing = vec![("address".to_string(), st.address())];
                swing.extend((1..=20).map(|i| i as f32 * 0.05 * power).map(|k| (format!("back {k:.2}"), st.back(k))));
                let down = |k: f32| if st.slaps() { st.slap_down(k, power) } else { st.down(k, power) };
                swing.extend((0..=20).map(|i| i as f32 * 0.05).map(|k| (format!("down {k:.2}"), down(k))));
                swing.extend((1..=30).map(|i| i as f32 * 0.02).map(|t| (format!("through {t:.2}"), st.through(t, power))));
                for (left, (when, pose)) in [false, true].into_iter().flat_map(|l| swing.iter().map(move |p| (l, p))) {
                    let pose = if left { pose.mirror() } else { *pose };
                    if pose.hands.iter().any(|h| h.lock < 0.99) {
                        continue;
                    }
                    let s = skel.solve(&pose, [0.0; 2], [Vec2::ZERO; 2]);
                    let who = format!("{name}, {club:?}, left {left}, {when} of {power}");
                    let (lead, trail) = if left { (1, 0) } else { (0, 1) };
                    let [l, t] = [lead, trail].map(|h| skel.limb(&s, h));
                    // The hockey player holds his stick another way, and swings it so.
                    let hockey = st.style == SwingStyle::SlapShot;
                    let wrist = |a: &Limb| a.bend.hypot(a.cock);
                    assert!(wrist(&l) < if hockey { 70.0 } else { 62.0 }, "{who}: lead wrist {l:?}");
                    assert!(wrist(&t) < if hockey { 100.0 } else { 92.0 }, "{who}: trail wrist {t:?}");
                    if hockey {
                        continue;
                    }
                    assert!(l.twist.abs() < 115.0 && t.twist.abs() < 100.0, "{who}: forearms {l:?} {t:?}");
                    // A straight arm points nowhere.
                    for (hand, a) in [("lead", l), ("trail", t)] {
                        assert!(a.flex < 32.0 || a.down < 80.0, "{who}: {hand} elbow points up, {a:?}");
                    }
                    if when == "address" {
                        assert!(l.flex < 45.0 && t.flex < 45.0, "{who}: arms do not hang, {l:?} {t:?}");
                        assert!(wrist(&l) < 50.0 && wrist(&t) < 55.0, "{who}: wrists {l:?} {t:?}");
                        let mid = s.shoulders[0].midpoint(s.shoulders[1]) - s.hands[0].midpoint(s.hands[1]);
                        let hang = (-mid.z).atan2(mid.y).to_degrees();
                        assert!((0.0..18.0).contains(&hang), "{who}: arms reach out {hang:.0} degrees");
                    } else if when.starts_with("back") && !putt {
                        assert!(l.flex < 30.0, "{who}: lead arm folds, {l:?}");
                    }
                }
            }
        }
    });
}

/// Hands hang in front of the thighs, and ball and club lie clear of the shoes, on level and sloping ground.
#[test]
fn stance_leaves_room() {
    everybody(|g, name, skel| {
        // Wide trousers and a stick held low.
        let stroke_room = if g.style == SwingStyle::SlapShot { 3.0 } else { 12.0 };
        for club in Club::ALL {
            let mut flat = Stance::new(club, &g.putter, skel.size, g.style);
            flat.suit(skel);
            for (x, z) in [(0.0, 0.0), (0.05, 0.0), (-0.05, 0.0), (0.0, 0.05), (0.0, -0.05)] {
                let mut st = flat;
                st.ball.y = x * st.ball.x + z * st.ball.z;
                let mut stroke = vec![("address".to_string(), st.address())];
                if club == Club::Putter {
                    stroke.extend((0..=22).map(|i| i as f32 * 0.05).map(|k| (format!("back {k:.2}"), st.back(k))));
                    stroke.extend((0..=21).map(|i| i as f32 * 0.02).map(|t| (format!("through {t:.2}"), st.through(t, 1.0))));
                }
                for (left, (when, pose)) in [false, true].into_iter().flat_map(|l| stroke.iter().map(move |p| (l, p))) {
                    let pose = if left { pose.mirror() } else { *pose };
                    let x = if left { -x } else { x };
                    let ground = pose.feet.map(|f| (x * f.at.x + z * f.at.z) * skel.size);
                    let s = skel.solve(&pose, ground, [Vec2::ZERO; 2]);
                    let toe = if left { -st.make.toe } else { st.make.toe };
                    let [hands, shoes] = skel.room(&pose, &s, st.make.len, toe).map(|r| r * 1000.0);
                    let who = format!("{name}, {club:?}, left {left}, slope {x} {z}, {when}");
                    let least = if (x, z) != (0.0, 0.0) {
                        0.0
                    } else if when == "address" {
                        25.0
                    } else {
                        stroke_room
                    };
                    assert!(hands > least, "{who}: hands {hands:.0} mm from the legs");
                    assert!(shoes > least + 5.0, "{who}: club {shoes:.0} mm from the shoes");
                }
            }
        }
    });
}

const BALL: f32 = 0.02135;
