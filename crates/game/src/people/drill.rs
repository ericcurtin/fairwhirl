// SPDX-License-Identifier: Apache-2.0
//! Every golfer in every outfit goes through every move, frame by frame, with the real models.

use super::{
    moves::{self, Stance},
    rig::{Pose, Skeleton, Solved},
    show, swing_pose,
};
use crate::play::{Feeling, Motion, SLAP};
use bevy::prelude::*;
use fairwhirl_content::golfers::{Golfer, SwingStyle, golfers};
use fairwhirl_core::Club;

const DT: f32 = 1.0 / 60.0;
const FEELINGS: [Feeling; 6] =
    [Feeling::Record, Feeling::Thrilled, Feeling::Pleased, Feeling::Calm, Feeling::Cross, Feeling::Furious];

/// The skeleton and the size of a model. None without the bundle.
fn model(name: &str) -> Option<Skeleton> {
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
    let mut skel = Skeleton::new(&list)?;
    skel.wear(&skin);
    Some(skel)
}

/// What is wanted in each frame, and how fast.
type Script = Vec<(&'static str, f32, Pose, f32)>;

fn add(to: &mut Script, name: &'static str, long: f32, f: impl Fn(f32) -> (Pose, f32)) {
    to.extend((0..(long / DT) as usize).map(|i| {
        let t = i as f32 * DT;
        let (p, rate) = f(t);
        (name, t, p, rate)
    }));
}

/// One shot from waiting to the mood after it.
fn shot(st: &Stance, power: f32, f: Feeling, n: u32) -> Script {
    let mut s = vec![];
    let style = st.style;
    let long = match st.club {
        _ if st.slaps() => SLAP,
        Club::Putter => 0.14,
        _ => 0.09,
    };
    let mut go = |name, long, m: &dyn Fn(f32) -> Motion| add(&mut s, name, long, |t| swing_pose(st, style, m(t), t));
    go("wait", 0.5, &|_| Motion::Wait);
    go("address", 0.8, &|_| Motion::Address);
    // Half way back, and a change of mind.
    go("back", 0.5, &|t| Motion::Back(power * t * 1.2));
    go("again", 0.5, &|_| Motion::Address);
    go("back", 0.9, &|t| Motion::Back(power * (t / 0.8).min(1.0)));
    if !st.slaps() {
        go("flick", 0.18, &|t| Motion::Flick(t / 0.18, power));
    }
    go("down", long + DT, &|t| Motion::Down((long - t).max(0.0), power));
    go("through", 3.6, &|t| Motion::Through(t, power));
    add(&mut s, "mood", 5.0, |t| (moves::feel(style, f, t, n).with(|p| p.root_yaw += 38.0), 4.0 + 12.0 * t.min(0.5)));
    s
}

/// Moves before a shot and for the camera.
fn turns(st: &Stance) -> Vec<Script> {
    let mut all: Vec<Script> = vec![];
    let mut one = |name, long, f: &dyn Fn(f32) -> Pose| {
        let mut s = vec![];
        add(&mut s, name, long, |t| (f(t), 14.0));
        add(&mut s, "address", 0.8, |t| swing_pose(st, st.style, Motion::Address, t));
        all.push(s);
    };
    match st.style {
        SwingStyle::Elegant => {
            one("juggle", show::JUGGLE, &|t| show::juggle(t).0);
            one("dribble", show::JUGGLE, &|t| show::dribble(t).0);
            one("hair", 2.1, &show::hair_flick);
            one("autograph", 4.0, &|t| show::autograph(t).0);
        }
        SwingStyle::SlapShot => one("nose", 3.5, &|t| {
            show::nose_to_nose(t + 0.40).with(|p| p.root = Vec3::new(st.ball.x - 0.02, 0.0, st.ball.z - 0.80))
        }),
        _ => {}
    }
    all
}

/// Plays a script as the game does.
fn run(skel: &Skeleton, st: &Stance, script: &Script, left: bool, mut see: impl FnMut(&str, f32, &Solved)) {
    let mut now: Option<Pose> = None;
    for (name, t, want, rate) in script {
        let want = if left { want.mirror() } else { *want };
        let mut pose = now.filter(|_| *rate < 90.0).map_or(want, |old| old.follow(&want, *rate, DT));
        let whole = pose.with(|p| (p.long, p.toe) = (st.make.len, if left { -st.make.toe } else { st.make.toe }));
        let s = skel.solve(&whole, [0.0; 2], [Vec2::ZERO; 2]);
        pose.keep(&s, skel.size);
        now = Some(pose);
        see(name, *t, &s);
    }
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
                        None => println!("no model of {name} here, not checked"),
                    }
                }
            });
        }
    });
}

/// The club never enters the body, hair or clothes, and never jumps from one place to another.
#[test]
fn clubs_stay_outside() {
    everybody(|g, name, skel| {
        let clubs = [g.favourite, Club::Driver, Club::Iron7, Club::Sand, Club::Putter];
        for (i, club) in clubs.into_iter().enumerate() {
            let mut st = Stance::new(club, &g.putter, skel.size, g.style);
            st.suit(skel);
            let mut scripts = vec![];
            if i == 0 {
                let mut menu = vec![];
                add(&mut menu, "menu", 34.0, |t| (show::on_show(g.style, t), 8.0));
                scripts.push(menu);
                scripts.extend(turns(&st));
            }
            for (j, f) in FEELINGS.into_iter().enumerate() {
                // Every mood with the first club, two with each of the others.
                for n in (0..2).filter(|n| i == 0 || (j + n * 2) % 4 == i - 1) {
                    scripts.push(shot(&st, if (j + n).is_multiple_of(3) { 0.6 } else { 1.0 }, f, n as u32));
                }
            }
            for (script, left) in scripts.iter().flat_map(|s| [(s, false), (s, true)]) {
                let mut last: Option<Quat> = None;
                run(skel, &st, script, left, |what, t, s| {
                    if let Some(touch) = s.touch {
                        let part = &skel.tubes()[touch.tube].name;
                        assert!(
                            touch.deep < DEEP,
                            "{name}, {club:?}, left {left}, {what} {t:.2}: club {:.0} mm in the {part}, {:.2} m down",
                            touch.deep * 1000.0,
                            touch.down
                        );
                    }
                    // A thrown club has left the hand.
                    let flies = what == "mood" && t > 0.7 && g.style == SwingStyle::SlapShot;
                    let calm = !["flick", "down", "through"].contains(&what) && !flies;
                    if let Some(q) = last.filter(|_| calm) {
                        let turn = q.angle_between(s.club).to_degrees();
                        assert!(
                            turn < JUMP,
                            "{name}, {club:?}, left {left}, {what} {t:.2}: club turns {turn:.0} degrees in a frame"
                        );
                    }
                    last = Some(s.club);
                });
            }
        }
    });
}

/// Metres the club may press into cloth, and degrees it may turn in one frame between swings.
const DEEP: f32 = 0.012;
const JUMP: f32 = 48.0;

/// Whoever is chosen in the menu stands still at first, club in hand.
#[test]
fn shows_start_calmly() {
    for g in golfers() {
        let (a, b) = (show::on_show(g.style, 0.0), show::on_show(g.style, 0.4));
        let far = |a: Vec3, b: Vec3| a.distance(b);
        let moved = (0..2)
            .map(|s| far(a.hands[s].at, b.hands[s].at).max(far(a.feet[s].at, b.feet[s].at)))
            .fold(far(a.grip, b.grip).max(far(a.hips, b.hips)), f32::max);
        assert!(moved < 0.03, "{} moves {moved:.2} m at once", g.id);
        assert!(
            a.feet.iter().all(|f| f.at.y < 0.01) && a.hands.iter().any(|h| h.lock > 0.99),
            "{} is in the middle of something",
            g.id
        );
    }
}
