// SPDX-License-Identifier: Apache-2.0
//! Where the ball is in the picture from the strike until it lies still.

use super::*;
use crate::{app::Mode, insets::Insets, ui::fits};
use fairwhirl_core::{Air, Launch, Sim, swing::Contact};
use std::collections::BTreeMap;

const FRAME: f32 = 1.0 / 60.0;

/// Upright phones, the same sideways, and a window.
const SCREENS: [(UVec2, f32, [f32; 4]); 3] = [
    (UVec2::new(1080, 2460), 2.75, [0.0, 95.0, 0.0, 0.0]),
    (UVec2::new(2460, 1080), 2.6, [100.0, 0.0, 0.0, 0.0]),
    (UVec2::new(1920, 1080), 1.0, [0.0; 4]),
];

/// The phases of a shot, in the order they come.
const PHASES: [&str; 5] = ["address", "follow", "landing", "rolling", "putt"];

/// A ball on a hole and how it is struck.
#[derive(Clone)]
struct Shot {
    name: String,
    from: glam::DVec2,
    club: Club,
    launch: Launch,
}

/// One frame: the phase, seconds, where the ball is, how far it went over the screen since the last one, in shares of the
/// shorter side, or whether the camera cut, and what it looked like.
struct Frame {
    phase: usize,
    t: f32,
    at: Option<Vec2>,
    step: Option<Vec2>,
    /// Degrees that the camera turned, about which axis.
    turn: Vec3,
    view: View,
    ball: Vec3,
}

/// What a strike does to a club's usual launch.
const STRIKES: [&str; 8] = ["full", "half", "thin", "hook", "slice", "high", "low", "pushed"];

fn struck(club: Club, how: &str) -> Launch {
    let l = club.usual(if how == "half" { 0.5 } else { 1.0 });
    match how {
        "thin" => Launch { angle: 4.0, speed: l.speed * 0.9, spin: l.spin * 0.6, ..l },
        "hook" => Launch { direction: 3.0, axis: -28.0, ..l },
        "slice" => Launch { direction: -3.0, axis: 28.0, ..l },
        "high" => Launch { angle: (l.angle * 1.35 + 4.0).min(62.0), ..l },
        "low" => Launch { angle: (l.angle * 0.55).max(4.0), ..l },
        "pushed" => Launch { direction: 12.0, ..l },
        _ => l,
    }
}

/// Everything that is played on the first hole, and a few of each kind on the others.
fn shots(map: &HoleMap, all: bool) -> Vec<Shot> {
    let (axis, long) = (map.land.axis(), map.length());
    let tee = map.facts().tee;
    let mut out = vec![];
    for (i, club) in Club::ALL.into_iter().filter(|c| *c != Club::Putter).enumerate() {
        let spec = club.usual(1.0).speed;
        // As far from the flag as the club goes, more or less; the longest ones from the tee.
        let far = (spec * spec * 0.052).min(long);
        let from = if i < 4 || far > long - 30.0 { tee.xz() } else { axis.at(long - far) };
        for (k, how) in STRIKES.into_iter().enumerate() {
            if all || (i + k) % 5 == 0 {
                out.push(Shot { name: format!("{} {how}", club.name()), from, club, launch: struck(club, how) });
            }
        }
    }
    // Chips.
    for (far, club) in [(12.0, Club::Lob), (20.0, Club::Sand), (30.0, Club::Pitching), (45.0, Club::Gap)] {
        let full = club.usual(1.0);
        let speed = (far * 9.81 / (2.0 * full.angle.to_radians()).sin()).sqrt() * 0.95;
        let from = map.pin + (axis.at(long - 60.0) - map.pin).normalize() * far;
        out.push(Shot { name: format!("chip {far} m"), from, club, launch: Launch { speed, spin: full.spin * 0.5, ..full } });
    }
    for (k, far) in [1.0f64, 2.0, 3.0, 5.0, 8.0, 12.0, 18.0].into_iter().enumerate() {
        let from = map.pin + glam::DVec2::from_angle(k as f64 * 1.3) * far;
        if map.surface(from.x, from.y) == Surface::Green {
            let launch = Launch { speed: (2.0 * 0.95 * (far + 0.3)).sqrt(), ..default() };
            out.push(Shot { name: format!("putt {far} m"), from, club: Club::Putter, launch });
        }
    }
    out.retain(|s| map.water(s.from.x, s.from.y).is_none());
    out
}

/// Plays it as the game does and looks at every frame.
fn filmed(map: &HoleMap, s: &Shot, wide: f32, frame: f32) -> Vec<Frame> {
    let putt = s.club == Club::Putter;
    let to = if s.from.distance(map.facts().tee.xz()) < 1.0 { map.first_look(0) } else { map.pin } - s.from;
    let heading = to.x.atan2(-to.y);
    let up = if putt { 0.0 } else { 0.02 };
    let start = glam::DVec3::new(s.from.x, map.height(s.from.x, s.from.y) + up, s.from.y);
    let mut l = Live::new(Sim::new(start, s.launch, heading, Air::default(), Some(map.pin)), map);
    (l.club, l.heading) = (s.club, heading);
    let ahead = Vec3::new(heading.sin() as f32, 0.0, -heading.cos() as f32);
    let base = behind(map, start.as_vec3(), ahead, false, putt, wide);
    let mut d = Director { now: base, goal: base, kind: Kind::Address, aspect: wide, ..default() };
    d.ball = Some(l.pos());
    let mut out = vec![];
    let mut last = base.sees(l.pos(), wide);
    while !l.sim.ball.phase.done() && out.len() < 6000 {
        let gone = l.pos();
        l.go_on(map, frame);
        let gone = l.pos() - gone;
        let (was, before) = (d.now, d.kind);
        let (kind, want, speed) = in_flight(&mut d, map, &l, base, false, frame);
        d.now = go_to(&mut d, map, kind, want, speed, Some(l.pos()), frame);
        // The camera stands, turns, or goes with the ball.
        let hop = d.now.eye - was.eye;
        let cut = kind != before || hop.length().min((hop - gone).length()) > 1.0;
        let at = d.now.sees(l.pos(), wide);
        let step = at.zip(last).filter(|_| !cut).map(|(a, b)| (a - b) * 0.5 * Vec2::new(wide, 1.0) / wide.min(1.0));
        last = at;
        let way = |v: View| (v.look - v.eye).normalize_or_zero();
        let turn = if cut { Vec3::ZERO } else { way(was).cross(way(d.now)).clamp_length_max(1.0) };
        let turn = turn.normalize_or_zero() * turn.length().asin().to_degrees();
        let phase = match kind {
            _ if putt => 4,
            _ if l.sim.time > l.land_time => 3,
            Kind::Address => 0,
            Kind::Follow => 1,
            _ => 2,
        };
        out.push(Frame { phase, t: l.sim.time as f32, at, step, turn, view: d.now, ball: l.pos() });
    }
    out
}

/// What stands on the screen while a ball is on its way, as shares of it from -1 to 1: with the word for the strike, later
/// without it, and beside a putt.
fn covered(size: UVec2, scale: f32, insets: [f32; 4]) -> [Vec<Rect>; 3] {
    [(false, true), (false, false), (true, false)].map(|(putting, word)| {
        let mut app = fits::phone(size, scale, Insets::new(insets));
        fits::go(&mut app, Screen::Play);
        fits::round(&mut app, 18, 1, false, Mode::Stroke);
        let mut h = fits::hud(Stage::Flight, size.as_vec2() / scale, putting, false);
        h.twist = (!putting).then_some((default(), 1.0));
        (h.golfer, h.flag, h.mark, h.best_line, h.pole, h.speech, h.face) = (None, None, None, None, None, None, None);
        app.insert_resource(h);
        (0..3).for_each(|_| app.update());
        if word {
            let (club, contact, lie) = (Club::Driver, Contact::Great, Surface::Tee);
            app.world_mut().write_message(Moment::Strike { club, contact, lie, speed: 60.0, at: Vec3::ZERO });
        }
        (0..8).for_each(|_| app.update());
        let w = app.world_mut();
        let mut all = w.query::<(
            &ComputedNode,
            &UiGlobalTransform,
            &InheritedVisibility,
            Option<&Text>,
            Option<&BackgroundColor>,
            Has<ImageNode>,
        )>();
        all.iter(w)
            .filter(|x| x.2.get() && x.0.size.min_element() > 1.0)
            .filter(|x| x.3.is_some_and(|t| !t.is_empty()) || x.4.is_some_and(|b| b.0.alpha() > 0.05) || x.5)
            .map(|x| Rect::from_center_size(x.1.translation, x.0.size))
            .map(|r| (r.min / size.as_vec2() * 2.0 - 1.0, r.max / size.as_vec2() * 2.0 - 1.0))
            // Up is up.
            .map(|(a, b)| Rect::from_corners(Vec2::new(a.x, -a.y), Vec2::new(b.x, -b.y)))
            .filter(|r| r.width() < 1.9)
            .collect()
    })
}

/// What came of all frames of one phase.
#[derive(Clone, Default)]
struct Sum {
    frames: usize,
    lost: usize,
    /// In the outer fifth at the left, right, top and bottom.
    out: [usize; 4],
    texts: usize,
    /// The camera turns faster than 2 degrees in a frame.
    whips: usize,
    cuts: usize,
    far: [(f32, String); 4],
    jump: (f32, String),
    /// How much its way over the screen changes from one frame to the next.
    jerk: (f32, String),
    /// Degrees of the camera in a frame, and how much that changes from one to the next.
    turn: (f32, String),
    jolt: (f32, String),
}

impl Sum {
    fn add(&mut self, f: &Frame, before: Option<&Frame>, texts: &[Vec<Rect>; 3], name: &str) {
        let more = |w: &mut (f32, String), v: f32| {
            if v > w.0 {
                *w = (v, format!("{name} at {:.2} s", f.t));
            }
        };
        self.frames += 1;
        self.cuts += f.step.is_none() as usize;
        if f.step.is_some() {
            more(&mut self.turn, f.turn.length());
            self.whips += (f.turn.length() > 2.0) as usize;
            if let Some(b) = before.filter(|b| b.step.is_some()) {
                more(&mut self.jolt, (f.turn - b.turn).length());
            }
        }
        let Some(p) = f.at.filter(|p| p.abs().max_element() < 1.0) else {
            self.lost += 1;
            return;
        };
        for (i, v) in [-p.x, p.x, p.y, -p.y].into_iter().enumerate() {
            self.out[i] += (v > 0.6) as usize;
            more(&mut self.far[i], v);
        }
        let on = if f.phase == 4 { 2 } else { (f.t > 1.5) as usize };
        self.texts += texts[on].iter().any(|r| r.contains(p)) as usize;
        if let Some(s) = f.step {
            more(&mut self.jump, s.length() * 100.0);
            if let Some(b) = before.and_then(|b| b.step) {
                more(&mut self.jerk, (s - b).length() * 100.0);
            }
        }
    }
    fn with(mut self, o: Sum) -> Sum {
        self.frames += o.frames;
        self.lost += o.lost;
        self.texts += o.texts;
        self.cuts += o.cuts;
        self.whips += o.whips;
        (0..4).for_each(|i| self.out[i] += o.out[i]);
        let max = |a: &mut (f32, String), b: (f32, String)| {
            if b.0 > a.0 {
                *a = b
            }
        };
        self.far.iter_mut().zip(o.far).for_each(|(a, b)| max(a, b));
        max(&mut self.jump, o.jump);
        max(&mut self.jerk, o.jerk);
        max(&mut self.turn, o.turn);
        max(&mut self.jolt, o.jolt);
        self
    }
}

/// From the strike until it lies still the ball is never in the outer fifth of the picture, and the camera never whips round.
#[test]
fn the_ball_stays_well_inside() {
    let c = &fairwhirl_content::courses()[0];
    std::thread::scope(|s| {
        for i in [0, 4, 6, 11] {
            s.spawn(move || {
                let map = HoleMap::new(&c.holes[i], fairwhirl_content::hole_seed(c, i), 0);
                for (size, ..) in SCREENS {
                    let wide = size.x as f32 / size.y as f32;
                    for (n, shot) in shots(&map, i == 0).iter().enumerate() {
                        // Phones are not always fast.
                        for frame in [FRAME, FRAME * 2.0].into_iter().take(1 + (n % 4 == 0) as usize) {
                            for f in filmed(&map, shot, wide, frame) {
                                let what = format!("hole {} {} at {:.2} s, {size}", i + 1, shot.name, f.t);
                                assert!(f.at.is_some_and(|p| p.abs().max_element() < 0.6), "{what}: the ball is at {:?}", f.at);
                                assert!(f.turn.length() < 360.0 * frame, "{what}: the camera turns by {}", f.turn.length());
                            }
                        }
                    }
                }
            });
        }
    });
}

/// It goes round a ball to get to its other side, neither over it nor all at once.
#[test]
fn the_camera_goes_round_the_ball() {
    let to = Vec3::new(0.0, 2.0, 6.0);
    let mut at = Vec3::new(0.5, 4.0, -8.0);
    for _ in 0..600 {
        let next = round(at, to, 0.025, SWING * FRAME);
        assert!(next.xz().length() > 5.9 && next.xz().angle_to(at.xz()).abs() < SWING * FRAME + 1e-4, "{at} to {next}");
        at = next;
    }
    assert!(at.distance(to) < 0.1, "it gets there: {at}");
}

/// Prints how the ball is framed on all holes: `cargo test framing::table -- --ignored --nocapture`, with the frames of
/// the shots named in `SHOW`.
#[test]
#[ignore = "measures, and takes minutes"]
fn table() {
    let c = &fairwhirl_content::courses()[0];
    let show = std::env::var("SHOW").unwrap_or_default();
    for (size, scale, insets) in SCREENS {
        let wide = size.x as f32 / size.y as f32;
        let texts = covered(size, scale, insets);
        let next = std::sync::atomic::AtomicUsize::new(0);
        let runs: Vec<(usize, [Sum; 5], Vec<(f32, String)>)> = std::thread::scope(|s| {
            let work = || {
                let mut out = vec![];
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(h) = c.holes.get(i) else { return out };
                    let map = HoleMap::new(h, fairwhirl_content::hole_seed(c, i), 0);
                    let (mut sums, mut worst) = (<[Sum; 5]>::default(), vec![]);
                    for shot in shots(&map, i == 0) {
                        let film = filmed(&map, &shot, wide, FRAME);
                        let name = format!("hole {} {}", i + 1, shot.name);
                        let mut out = 0.0;
                        let whips = film.iter().filter(|f| f.turn.length() > 2.0).count();
                        if whips > 0 && !show.is_empty() {
                            let first = film.iter().find(|f| f.turn.length() > 2.0).map_or(0.0, |f| f.t);
                            println!("WHIPS {size} {name}: {whips} from {first:.2} s");
                        }
                        if !show.is_empty() && size.x != 1920 && show.split(',').any(|s| s == name) {
                            for f in &film {
                                let (e, b) = (f.view.eye, f.ball);
                                println!(
                                    "{} {name} {:.2} {} at {:.2?} turn {:.2} eye {e:.1} ball {b:.1} fov {:.2} {}",
                                    if size.x < size.y { "U" } else { "S" },
                                    f.t,
                                    PHASES[f.phase],
                                    f.at.unwrap_or_default(),
                                    f.turn.length(),
                                    f.view.fov,
                                    if f.step.is_none() { "CUT" } else { "" }
                                );
                            }
                        }
                        for (n, f) in film.iter().enumerate() {
                            sums[f.phase].add(f, n.checked_sub(1).map(|b| &film[b]), &texts, &name);
                            out += if f.at.is_none_or(|p| p.abs().max_element() > 0.6) { FRAME } else { 0.0 };
                        }
                        worst.push((out, name));
                    }
                    out.push((i, sums, worst));
                }
            };
            let all: Vec<_> = (0..4).map(|_| s.spawn(work)).collect();
            all.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        for (what, first) in [("hole 1", true), ("holes 2 to 18", false)] {
            println!(
                "\n{size}, {what}: share of the time in the outer fifth, outermost place, largest step, in % of the short side"
            );
            println!(
                "phase    frames  left right   top  down  lost  text | left right  top  down | step jerk | turn jolt whips | cuts"
            );
            let mut sums = <[Sum; 5]>::default();
            for r in runs.iter().filter(|r| (r.0 == 0) == first) {
                sums = std::array::from_fn(|i| std::mem::take(&mut sums[i]).with(r.1[i].clone()));
            }
            for (p, s) in PHASES.iter().zip(&sums) {
                let of = |n: usize| 100.0 * n as f32 / s.frames.max(1) as f32;
                let o = s.out.map(of);
                println!(
                    "{p:8} {:6} {:5.1} {:5.1} {:5.1} {:5.1} {:5.2} {:5.1} | {:.2} {:.2} {:.2} {:.2} | {:.1} {:.2} | {:.2} {:.2} {} | {}",
                    s.frames,
                    o[0],
                    o[1],
                    o[2],
                    o[3],
                    of(s.lost),
                    of(s.texts),
                    s.far[0].0,
                    s.far[1].0,
                    s.far[2].0,
                    s.far[3].0,
                    s.jump.0,
                    s.jerk.0,
                    s.turn.0,
                    s.jolt.0,
                    s.whips,
                    s.cuts
                );
            }
            for (p, s) in PHASES.iter().zip(&sums) {
                let far = ["left", "right", "top", "down"].iter().zip(&s.far).filter(|f| f.1.0 > 0.6);
                let far: Vec<_> = far.map(|(n, f)| format!("{n} {:.2} {}", f.0, f.1)).collect();
                println!("  {p}: {}; step {}; jerk {}; turn {}; jolt {}", far.join("; "), s.jump.1, s.jerk.1, s.turn.1, s.jolt.1);
            }
            let mut worst: BTreeMap<u32, &String> = default();
            for w in runs.iter().filter(|r| (r.0 == 0) == first).flat_map(|r| &r.2) {
                worst.insert((w.0 * 1000.0) as u32, &w.1);
            }
            let worst: Vec<_> = worst.iter().rev().take(6).map(|(t, n)| format!("{n} {:.1} s", *t as f32 / 1000.0)).collect();
            println!("  longest outside: {}", worst.join("; "));
        }
    }
}
