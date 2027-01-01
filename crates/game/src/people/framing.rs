// SPDX-License-Identifier: Apache-2.0
//! The picture at address on every tee, for every golfer and shape of the window: golfer, caddie, bags
//! and tee markers are whole in it or not in it at all, under no panel, and nobody stands in anything.

use super::{caddie, drill::missing, flesh, moves::*, rig::Pose, swing_pose};
use crate::{
    app::{Screen, Stage},
    director::{View, behind},
    fx::tee_markers,
    insets::Insets,
    play::Motion,
    ui::fits,
};
use bevy::prelude::*;
use fairwhirl_content::{HoleMap, golfers::Golfer};
use fairwhirl_core::{Club, Ground, Surface};
use glam::DVec2;

/// Pixels, scale, and the hole of the camera on the left with round corners.
const SHAPES: [(u32, u32, f32, f32); 13] = [
    (1024, 768, 1.0, 0.0),
    (1280, 720, 1.0, 0.0),
    (1920, 1080, 1.0, 0.0),
    (1920, 1200, 1.0, 0.0),
    (2160, 1080, 1.0, 0.0),
    (2560, 1080, 1.0, 0.0),
    (3440, 1440, 1.0, 0.0),
    (2460, 1080, 1.0, 100.0),
    (2460, 1080, 2.6, 100.0),
    (720, 1280, 1.0, 0.0),
    (1080, 1920, 1.0, 0.0),
    (1080, 2340, 2.6, 0.0),
    (900, 900, 1.0, 0.0),
];

struct Screens {
    name: String,
    wide: f32,
    /// Panels on the tee, on a slope and for a putt, -1 to 1 to the right and up, for each hand.
    panels: [[Vec<Rect>; 3]; 2],
}

fn screens() -> Vec<Screens> {
    let one = |(x, y, scale, hole): (u32, u32, f32, f32)| {
        let size = UVec2::new(x, y);
        let logical = size.as_vec2() / scale;
        let mut app = fits::phone(size, scale, Insets { left: hole, ..default() });
        fits::go(&mut app, Screen::Play);
        fits::round(&mut app, 18, 1, false, crate::app::Mode::Stroke);
        let panels = [false, true].map(|left| {
            app.world_mut().resource_mut::<crate::app::Profile>().settings.left_handed = left;
            [0, 1, 2].map(|kind| {
                let mut h = fits::hud(Stage::Aim, logical, kind == 2, false);
                if kind == 0 {
                    (h.lie, h.lie_keeps, h.slope) = (Surface::Tee, 1.0, (0.0, 0.0));
                }
                (h.flag, h.mark, h.best_line, h.drop) = (None, None, None, None);
                app.insert_resource(h);
                (0..4).for_each(|_| app.update());
                let mut all = drawn(app.world_mut(), size.as_vec2());
                if crate::director::upright(logical.x / logical.y) {
                    // The numbers of a launch monitor have their place there, too.
                    let before = app.world().resource::<crate::app::Hud>().clone();
                    app.insert_resource(crate::app::Hud { last: fits::hud(Stage::Aim, logical, false, true).last, ..before });
                    app.world_mut().resource_mut::<crate::app::Round>().with_sensor = true;
                    app.world_mut().resource_mut::<crate::app::Monitor>().kind = crate::app::SensorKind::R10;
                    (0..4).for_each(|_| app.update());
                    all.extend(drawn(app.world_mut(), size.as_vec2()));
                    app.world_mut().resource_mut::<crate::app::Round>().with_sensor = false;
                    app.world_mut().resource_mut::<crate::app::Monitor>().kind = crate::app::SensorKind::Off;
                }
                all
            })
        });
        Screens { name: format!("{x}x{y}@{scale}"), wide: x as f32 / y as f32, panels }
    };
    SHAPES.into_iter().map(one).collect()
}

/// Every text, picture and plate of the interface.
fn drawn(w: &mut World, size: Vec2) -> Vec<Rect> {
    let mut all = w
        .query::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility, Has<Text>, Has<ImageNode>, Option<&BackgroundColor>)>(
        );
    let to = |p: Vec2| (p / size * 2.0 - 1.0) * Vec2::new(1.0, -1.0);
    all.iter(w)
        .filter(|(n, _, seen, text, image, back)| {
            let some = n.size.min_element() > 1.0 && n.size.x < size.x * 0.7;
            seen.get() && some && (*text || *image || back.is_some_and(|b| b.0.alpha() > 0.05))
        })
        .map(|(n, g, ..)| Rect::from_center_size(g.translation, n.size))
        .map(|r| Rect::from_corners(to(r.min), to(r.max)))
        .collect()
}

/// The points furthest out in many directions: what they show, the whole shows.
fn hull(all: &[Vec3]) -> Vec<Vec3> {
    let ways = (0..160).map(|i| {
        let (y, a) = (1.0 - (i as f32 + 0.5) / 80.0, i as f32 * 2.399_963);
        Vec3::new(a.sin() * (1.0 - y * y).sqrt(), y, a.cos() * (1.0 - y * y).sqrt())
    });
    let mut out: Vec<Vec3> = ways.filter_map(|w| all.iter().copied().max_by(|a, b| a.dot(w).total_cmp(&b.dot(w)))).collect();
    out.dedup();
    out
}

fn person(m: &flesh::Model, pose: &Pose) -> Vec<Vec3> {
    let base =
        Transform::from_translation(pose.root * m.skel.size).with_rotation(Quat::from_rotation_y(pose.root_yaw.to_radians()));
    hull(&flesh::posed(m, pose).into_iter().map(|p| base.transform_point(p)).collect::<Vec<_>>())
}

fn prop(name: &str) -> Option<Vec<Vec3>> {
    let file = std::path::Path::new(&crate::bundle::folder()).join(format!("props/{name}.glb"));
    let gltf::Gltf { document, blob } = gltf::Gltf::from_slice(&std::fs::read(file).ok()?).ok()?;
    let blob = blob?;
    let mut all = vec![];
    let mut todo: Vec<_> = document.scenes().flat_map(|s| s.nodes()).map(|n| (n, Mat4::IDENTITY)).collect();
    while let Some((n, over)) = todo.pop() {
        let now = over * Mat4::from_cols_array_2d(&n.transform().matrix());
        for p in n.mesh().into_iter().flat_map(|m| m.primitives()) {
            let at = p.reader(|_| Some(&blob)).read_positions();
            all.extend(at.into_iter().flatten().map(|p| now.transform_point3(p.into())));
        }
        todo.extend(n.children().map(|c| (c, now)));
    }
    Some(hull(&all))
}

/// Where things are for one shot.
#[derive(Clone, Copy)]
struct Places {
    post: fn(f32, bool) -> Vec2,
    wait: Vec2,
    markers: Option<DVec2>,
    /// A golfer's own bag, if it can be seen.
    bag: Option<Vec2>,
}

const NOW: Places = Places { post: caddie::post, wait: caddie::WAIT, markers: None, bag: None };
/// As it was when the caddie lost his head at the edge of the picture.
const BEFORE: Places = Places {
    post: |_, _| Vec2::new(1.7, -0.3),
    wait: Vec2::new(3.3, -0.8),
    markers: Some(DVec2::new(2.6, 0.1)),
    bag: Some(Vec2::new(-2.25, -0.45)),
};

/// As it was when half a tee marker stood out beside his knee.
const KNEE: Places =
    Places { post: |_, _| Vec2::new(1.58, -0.3), wait: caddie::WAIT, markers: Some(DVec2::new(2.5, 2.2)), bag: None };

struct Cast {
    /// Name, club, left-handed: the points round where the golfer stands, and that place seen from the ball.
    golfers: Vec<(String, Club, bool, Vec<Vec3>)>,
    /// Name, pointing right- and left-handed, waiting.
    caddies: Vec<(String, [Vec<Vec3>; 2], Vec<Vec3>)>,
    /// Legs of whoever points, right- and left-handed.
    legs: [Vec<Vec3>; 2],
    bag: Vec<Vec3>,
    marker: Vec<Vec3>,
}

/// The model as it is published. Without it nothing is looked at, so that is a fault too.
fn model(name: &str) -> Option<flesh::Model> {
    let m = flesh::load(name);
    if m.is_none() {
        missing(name);
    }
    m
}

fn worn(g: &Golfer) -> Vec<&str> {
    if g.outfits.is_empty() { vec![g.worn(0)] } else { g.outfits.iter().map(|o| o.model.as_str()).collect() }
}

fn cast(all: &[Golfer]) -> Option<Cast> {
    let mut golfers = vec![];
    for (g, name) in all.iter().flat_map(|g| worn(g).into_iter().map(move |w| (g, w))) {
        let m = model(name)?;
        let k = m.skel.size;
        for club in [Club::Driver, Club::Iron7, Club::Sand, Club::Putter] {
            let mut st = Stance::new(club, &g.putter, k, g.style);
            st.suit(&m.skel);
            let (pose, _) = swing_pose(&st, g.style, Motion::Address, 0.0);
            for left in [false, true] {
                let flip = Vec3::new(if left { -1.0 } else { 1.0 }, 1.0, 1.0);
                let body = person(&m, &if left { pose.mirror() } else { pose });
                // From the ball, x ahead and z to the side the golfer looks to.
                let from = st.ball.with_y(0.0) * flip * k;
                let body = body.into_iter().map(|p| (p - from) * flip).collect();
                golfers.push((name.to_string(), club, left, body));
            }
        }
    }
    let mut names: Vec<_> = all.iter().map(|g| g.caddie.clone()).collect();
    names.sort();
    names.dedup();
    let (mut caddies, mut legs) = (vec![], [vec![], vec![]]);
    for n in names {
        let m = model(&n)?;
        let look = Vec3::new(0.3, -0.1, 0.95).normalize();
        let points = [1.0, -1.0].map(|k| {
            let l = caddie::Line { ball: Vec3::ZERO, ahead: Vec3::X, side: Vec3::Z * k, left: k < 0.0 };
            let turn = facing(&l);
            super::beside_bag(Watch::Point, 0.0, look, turn.inverse() * l.ahead, false, m.skel.size)
        });
        for (legs, pose) in legs.iter_mut().zip(&points) {
            legs.extend(hull(&flesh::posed(&m, pose).into_iter().filter(|p| p.y < 0.95).collect::<Vec<_>>()));
        }
        let points = points.map(|p| person(&m, &p));
        let wait = person(&m, &super::beside_bag(Watch::Idle, 0.0, look, Vec3::X, true, m.skel.size));
        caddies.push((n, points, wait));
    }
    let thing = |name: &str| {
        let p = prop(name);
        if p.is_none() {
            missing(name);
        }
        p
    };
    Some(Cast { golfers, caddies, legs, bag: thing("golf_bag")?, marker: thing("tee_marker")? })
}

fn facing(l: &caddie::Line) -> Quat {
    let to = -l.side * 0.8 - l.ahead * 0.62;
    Quat::from_rotation_y(to.x.atan2(to.z))
}

/// What is wrong with a thing in the picture: cut by the edge, or under a panel.
fn wrong(v: &View, s: &Screens, panels: &[Rect], points: &[Vec3], must: bool) -> Option<String> {
    let seen: Vec<Option<Vec2>> = points.iter().map(|p| v.sees(*p, s.wide)).collect();
    let is_in = |p: &Option<Vec2>| p.is_some_and(|p| p.x.abs() < 1.0 && p.y.abs() < 1.0);
    let n = seen.iter().filter(|p| is_in(p)).count();
    if n == 0 {
        return must.then(|| "out of the picture".into());
    }
    let all = seen.iter().flatten().fold(Rect::EMPTY, |r, p| r.union_point(*p));
    let at = format!("x {:.2} to {:.2}, y {:.2} to {:.2}", all.min.x, all.max.x, all.min.y, all.max.y);
    if n < seen.len() {
        return Some(format!("cut by the edge, {at}"));
    }
    let under = panels.iter().find(|r| seen.iter().flatten().any(|p| r.contains(*p)));
    under.map(|r| format!("under a panel at {:.2} {:.2}, {at}", r.center().x, r.center().y))
}

/// How far to the left and to the right something goes in the picture.
fn across(v: &View, s: &Screens, points: &[Vec3]) -> (f32, f32) {
    let all = points.iter().filter_map(|p| v.sees(*p, s.wide));
    all.fold((f32::MAX, f32::MIN), |r, p| (r.0.min(p.x), r.1.max(p.x)))
}

/// The smallest gap between two things on the ground, seen from above, as boxes along the line of play.
fn gap(l: &caddie::Line, a: &[Vec3], b: &[Vec3]) -> f32 {
    let on = |all: &[Vec3]| {
        all.iter().fold(Rect::EMPTY, |r, p| r.union_point(Vec2::new((*p - l.ball).dot(l.side), (*p - l.ball).dot(l.ahead))))
    };
    let (a, b) = (on(a), on(b));
    (a.min - b.max).max(b.min - a.max).max_element()
}

struct Shot {
    name: String,
    tee: Option<usize>,
    ball: Vec3,
    ahead: Vec3,
    putt: bool,
}

fn shots(map: &HoleMap, hole: usize) -> Vec<Shot> {
    let at = |p: DVec2| Vec3::new(p.x as f32, map.height(p.x, p.y) as f32 + 0.02, p.y as f32);
    let mut out = vec![];
    for tee in 0..3 {
        let from = map.land.tees()[tee].at;
        for by in [0.0f32, 0.12, -0.12] {
            let way = at(map.first_look(tee)) - at(from);
            let ahead = Quat::from_rotation_y(by) * way.with_y(0.0).normalize();
            let name = format!("hole {}, tee {tee}, turned {by}", hole + 1);
            out.push(Shot { name, tee: Some(tee), ball: at(from), ahead, putt: false });
        }
    }
    let mut from = 110.0;
    while from < map.length() - 25.0 {
        let p = map.land.fairway().at(from);
        if map.surface(p.x, p.y) == Surface::Fairway {
            let ahead = (at(map.pin) - at(p)).with_y(0.0).normalize();
            out.push(Shot { name: format!("hole {} at {from} m", hole + 1), tee: None, ball: at(p), ahead, putt: false });
        }
        from += 45.0;
    }
    for i in 0..4 {
        let p = map.pin + DVec2::from_angle(i as f64 * 1.57 + 0.4) * (2.0 + i as f64 * 2.0);
        if map.surface(p.x, p.y) == Surface::Green {
            let ahead = (at(map.pin) - at(p)).with_y(0.0).normalize();
            out.push(Shot { name: format!("hole {}, putt {i}", hole + 1), tee: None, ball: at(p), ahead, putt: true });
        }
    }
    out
}

/// Everything wrong, and how often the caddie came on a tee where there is width for him.
fn look(holes: &[usize], places: &Places, screens: &[Screens], cast: &Cast) -> (Vec<String>, usize, usize) {
    let (mut bad, mut came, mut wide) = (vec![], 0, 0);
    let course = &fairwhirl_content::courses()[0];
    for &hole in holes {
        let map = HoleMap::new(&course.holes[hole], fairwhirl_content::hole_seed(course, hole), 0);
        let ground = |p: Vec3| p.with_y(map.height(p.x as f64, p.z as f64) as f32);
        for shot in shots(&map, hole) {
            for left in [false, true] {
                let l = caddie::Line::new(shot.ball, shot.ahead, left);
                let put =
                    |points: &[Vec3], at: Vec3, turn: Quat| -> Vec<Vec3> { points.iter().map(|p| at + turn * *p).collect() };
                // The golfer's own points are along the line of play.
                let golfers: Vec<_> = cast
                    .golfers
                    .iter()
                    .filter(|g| g.2 == left && (g.1 == Club::Putter) == shot.putt)
                    .map(|(id, club, _, body)| {
                        let foot = ground(l.at(Vec2::new(-0.75, 0.0))).y;
                        let all: Vec<_> =
                            body.iter().map(|p| (l.ball + l.side * p.z + l.ahead * p.x).with_y(foot + p.y)).collect();
                        (format!("{id} with {club:?}"), all)
                    })
                    .collect();
                let markers: Vec<_> = shot
                    .tee
                    .into_iter()
                    .flat_map(|t| {
                        let old = places.markers.map(|m| {
                            let t = &map.land.tees()[t];
                            [-1.0, 1.0].map(|k| t.at + t.ahead.perp() * m.x * k + t.ahead * m.y)
                        });
                        old.unwrap_or_else(|| tee_markers(&map, t))
                    })
                    .map(|p| put(&cast.marker, ground(Vec3::new(p.x as f32, 0.0, p.y as f32)), Quat::IDENTITY))
                    .collect();
                let wait = ground(l.at(places.wait));
                let bag = put(&cast.bag, wait + facing(&l) * super::BAG.translation, facing(&l));
                let own = places.bag.map(|p| put(&cast.bag, ground(l.at(p)), Quat::IDENTITY));
                for s in screens {
                    let v = behind(&map, shot.ball, shot.ahead, left, shot.putt, s.wide);
                    let panels = &s.panels[left as usize][if shot.putt { 2 } else { shot.tee.is_none() as usize }];
                    let mut say = |what: &str, w: Option<String>| {
                        if let Some(w) = w {
                            bad.push(format!("{}, left {left}, {}: {what} {w}", shot.name, s.name));
                        }
                    };
                    for (name, body) in &golfers {
                        say(name, wrong(&v, s, panels, body, true));
                    }
                    for m in &markers {
                        say("tee marker", wrong(&v, s, panels, m, false));
                    }
                    say("bag of the caddie", wrong(&v, s, panels, &bag, false));
                    if let Some(own) = &own {
                        say("bag of the golfer", wrong(&v, s, panels, own, false));
                    }
                    let comes = !shot.putt && (places.markers.is_some() || caddie::room(&map, &l, &v, s.wide));
                    let post = match places.markers {
                        Some(_) => (places.post)(s.wide, left),
                        None => caddie::stand(&map, &l, &v, s.wide).unwrap_or_default(),
                    };
                    let may = shot.tee.is_some() && s.wide > 1.3 && !(left && s.wide > 2.0);
                    (came, wide) = (came + (comes && may) as usize, wide + may as usize);
                    // Half a marker beside his legs looks as if it grew out of them.
                    if comes {
                        let legs = put(&cast.legs[left as usize], ground(l.at(post)), facing(&l));
                        for m in &markers {
                            let (a, b) = (across(&v, s, &legs), across(&v, s, m));
                            let shows = b.0 < a.1 + 0.01 && b.1 > a.0 - 0.01 && !(b.0 > a.0 && b.1 < a.1);
                            say("tee marker", shows.then(|| "half behind his legs".into()));
                        }
                    }
                    for (name, points, waits) in &cast.caddies {
                        say(&format!("{name} waiting"), wrong(&v, s, panels, &put(waits, wait, facing(&l)), false));
                        if comes {
                            let here = put(&points[left as usize], ground(l.at(post)), facing(&l));
                            say(&format!("{name} pointing"), wrong(&v, s, panels, &here, true));
                            for m in &markers {
                                say(name, (gap(&l, &here, m) < 0.15).then(|| "in a tee marker".into()));
                            }
                            for (who, body) in &golfers {
                                say(name, (gap(&l, &here, body) < 0.25).then(|| format!("in {who}")));
                            }
                        }
                    }
                }
                let still: Vec<_> = cast.caddies.iter().map(|c| put(&c.2, wait, facing(&l))).chain([bag]).chain(own).collect();
                for m in &markers {
                    if still.iter().any(|b| gap(&l, b, m) < 0.10) {
                        bad.push(format!("{}, left {left}: somebody or a bag in a tee marker", shot.name));
                    }
                }
            }
        }
    }
    (bad, came, wide)
}

fn tell(bad: &[String]) -> String {
    let mut kinds: Vec<(String, usize, &String)> = vec![];
    for b in bad {
        let key = |s: &str| {
            let (_, rest) = s.split_once("left ").unwrap_or(("", s));
            rest.split(", x ").next().unwrap_or(rest).to_string()
        };
        match kinds.iter_mut().find(|k| k.0 == key(b)) {
            Some(k) => k.1 += 1,
            None => kinds.push((key(b), 1, b)),
        }
    }
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
    kinds.iter().take(60).map(|(_, n, first)| format!("{n:5} x {first}\n")).collect()
}

#[test]
fn everybody_is_whole_in_the_picture_or_not_in_it() {
    let Some(cast) = cast(&fairwhirl_content::golfers()) else { return };
    let screens = screens();
    let (bad, _, _) = look(&[0, 6], &BEFORE, &screens, &cast);
    for hole in ["hole 1,", "hole 7,"] {
        assert!(bad.iter().any(|b| b.starts_with(hole) && b.contains("waiting cut")), "the caddie cut in half is not found");
        assert!(bad.iter().any(|b| b.starts_with(hole) && b.contains("golfer cut")), "the bag cut in half is not found");
    }
    let (bad, _, _) = look(&[0, 6], &KNEE, &screens, &cast);
    assert!(bad.iter().any(|b| b.contains("half behind")), "half a tee marker at his knee is not found");
    for s in screens.iter().filter(|_| std::env::var("PANELS").is_ok()) {
        s.panels[0][0]
            .iter()
            .for_each(|r| println!("{}: {:.2} {:.2} to {:.2} {:.2}", s.name, r.min.x, r.min.y, r.max.x, r.max.y));
    }
    println!("before: {}\n{}", bad.len(), tell(&bad));
    let (mut bad, mut came, mut wide) = (vec![], 0, 0);
    let three = |h: usize| look(&[h, h + 1, h + 2], &NOW, &screens, &cast);
    std::thread::scope(|s| {
        let all: Vec<_> = (0..18).step_by(3).map(|h| s.spawn(move || three(h))).collect();
        for one in all {
            let (b, c, w) = one.join().unwrap();
            (came, wide) = (came + c, wide + w);
            bad.extend(b);
        }
    });
    println!("now: {}, the caddie comes {came} of {wide} times\n{}", bad.len(), tell(&bad));
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), tell(&bad));
    assert!(came * 100 > wide * 85, "the caddie comes only {came} of {wide} times");
}

/// Everything somebody on show in the menus reaches with body, hair and club once they have come, from the front.
fn on_show(g: &Golfer, model: &str) -> Option<Vec<Vec3>> {
    use crate::ui::stage::SHOW;
    let m = self::model(model)?;
    let k = m.skel.size;
    let long = Stance::new(g.favourite, &g.putter, k, g.style).make.len / k;
    let after = super::show::entrance(g.style).long;
    let (mut all, mut club) = (vec![], vec![]);
    for i in 0..36 {
        let (pose, _) = super::show::on_show(g.style, after + i as f32 * 0.35, false);
        all.extend(person(&m, &pose));
        let turn = Quat::from_rotation_y(pose.root_yaw.to_radians());
        let way = pose.shaft.normalize_or(Vec3::NEG_Y) * long;
        // A club that stands on the ground says where its head is.
        let grip = pose.grip.lerp(pose.grip.with_y(0.02) - way, pose.stands.clamp(0.0, 1.0));
        club.push((pose.root + turn * (grip + way)) * k);
    }
    // A club may be held up high, and swing past behind the page, but not rest there. Nearer things look larger.
    let near = |p: &Vec3| (p - Vec3::Y) * 2.9 / (2.9 - p.z) + Vec3::Y;
    let out = |p: &Vec3| near(p).x > 0.90 || near(p).x < -0.75;
    for part in club.chunk_by(|a, b| out(a) == out(b)) {
        if !out(&part[0]) || part.len() > 3 {
            all.extend(part.iter().filter(|p| p.y.max(near(p).y) < SHOW.high));
        }
    }
    Some(hull(&all))
}

/// On every page somebody stands on they are whole, from head to shoes and with the club, beside the card and the
/// name of the page: on every shape, with large letters and with the keyboard of a phone in view.
#[test]
fn nobody_on_show_is_behind_the_page() {
    use crate::{
        app::{Mode, Profile},
        room::{Room, measure, seen},
        ui::{
            Desk,
            stage::{MIDDLE, SHOW, place, shown},
        },
    };
    let golfers = fairwhirl_content::golfers();
    // All that a golfer can wear, at once.
    let all = |g: &Golfer| worn(g).into_iter().map(|w| on_show(g, w)).collect::<Option<Vec<_>>>().map(|v| v.concat());
    let Some(bodies) = golfers.iter().map(all).collect::<Option<Vec<_>>>() else { return };
    let ends = |body: &Vec<Vec3>| body.iter().fold((Vec3::MAX, Vec3::MIN), |r, p| (r.0.min(*p), r.1.max(*p)));
    for (g, all) in golfers.iter().zip(bodies.iter().map(ends)) {
        println!("{}: x {:.2} to {:.2}, up to {:.2}", g.id, all.0.x, all.1.x, all.1.y);
    }
    for (g, all) in golfers.iter().zip(bodies.iter().map(ends)) {
        assert!(
            all.0.x > -SHOW.left && all.1.x < SHOW.right && all.1.y < SHOW.high,
            "{} reaches from {:.2} to {:.2} and up to {:.2}",
            g.id,
            all.0,
            all.1,
            all.1.y
        );
    }
    let shapes = [
        (2460, 1080, 2.6, [100.0, 0.0, 32.0, 0.0]),
        (2640, 1080, 2.75, [110.0, 0.0, 110.0, 48.0]),
        (1600, 720, 2.0, [60.0, 0.0, 0.0, 0.0]),
        (1920, 1080, 2.6, [0.0; 4]),
        (2048, 1536, 2.0, [0.0; 4]),
        (1024, 768, 1.0, [0.0; 4]),
        (1280, 720, 1.0, [0.0; 4]),
        (1280, 800, 1.0, [0.0; 4]),
        (1920, 1080, 1.0, [0.0; 4]),
        (2560, 1080, 1.0, [0.0; 4]),
        (3440, 1440, 1.0, [0.0; 4]),
        // With the keyboard of the phone.
        (2460, 1080, 2.75, [121.0, 0.0, 130.0, 639.0]),
        (1600, 720, 2.0, [60.0, 0.0, 96.0, 430.0]),
        // Upright, the last one with the keyboard.
        (1080, 2460, 2.75, [0.0, 95.0, 0.0, 0.0]),
        (1080, 1920, 2.6, [0.0; 4]),
        (1080, 2520, 2.75, [0.0, 90.0, 0.0, 48.0]),
        (1600, 2560, 2.0, [0.0, 48.0, 0.0, 0.0]),
        (1080, 2460, 2.75, [0.0, 95.0, 0.0, 900.0]),
    ];
    let mut bad = vec![];
    let mut least = f32::MAX;
    for (x, y, scale, insets) in shapes.into_iter().filter(|s| fits::held(&(s.0, s.1, s.2))) {
        let (size, wide) = (UVec2::new(x, y), x as f32 / y as f32);
        let mut app = fits::phone(size, scale, Insets::new(insets));
        app.init_resource::<Room>();
        for text in [1.0, 1.3, 1.6] {
            app.world_mut().resource_mut::<Profile>().settings.text = text;
            let keyboard = insets[3] > 200.0;
            let pages: &[(&str, Screen)] = if keyboard {
                &[("welcome", Screen::Name), ("new player", Screen::Name)]
            } else {
                &[
                    ("welcome", Screen::Name),
                    ("new player", Screen::Name),
                    ("keys", Screen::Name),
                    ("home", Screen::Home),
                    ("golfers", Screen::Golfers),
                    ("three holes", Screen::Results),
                    ("results", Screen::Results),
                    ("four results", Screen::Results),
                ]
            };
            for (name, page) in pages {
                fits::go(&mut app, Screen::Title);
                app.update();
                let w = app.world_mut();
                w.resource_mut::<Profile>().name = if *name == "welcome" { String::new() } else { "Eric".into() };
                w.resource_mut::<Desk>().keys = *name == "keys";
                match *name {
                    "three holes" => fits::round(&mut app, 3, 1, false, Mode::Stroke),
                    "results" => fits::round(&mut app, 18, 1, false, Mode::Stroke),
                    "four results" => fits::round(&mut app, 18, 4, false, Mode::Stroke),
                    _ => {}
                }
                fits::go(&mut app, *page);
                for (i, body) in bodies.iter().enumerate() {
                    app.world_mut().resource_mut::<Desk>().golfer = i;
                    (0..3).for_each(|_| app.update());
                    app.world_mut().run_system_cached(measure).expect("a system");
                    let room = app.world().resource::<Room>().clone();
                    assert!(!room.panels.is_empty(), "{name} is empty");
                    let at = place(*page, default()).expect("somebody stands there");
                    let at = (if wide < 0.8 { MIDDLE } else { at.0 }, at.1);
                    let foot = Vec3::new(at.0, 0.0, 0.0);
                    let v = room.clone().fit(shown(*page, at, 0.0, 0.0), foot, SHOW, wide, 0.0);
                    let r = seen(&v, foot, SHOW, wide).expect("before the camera");
                    let turn = Quat::from_rotation_y(-at.0 * 0.16 + 0.12);
                    let what = format!("{size} letters {text}, {name}, {}", golfers[i].id);
                    least = least.min(r.height());
                    let on = |p: &Vec3| v.sees(foot + turn * *p, wide).map(|q| (q * Vec2::new(1.0, -1.0) + 1.0) * 0.5);
                    let points: Vec<Vec2> = body.iter().filter_map(on).collect();
                    let all = points.iter().fold(Rect::EMPTY, |r, p| r.union_point(*p));
                    if points.len() < body.len()
                        || !room.free.inflate(0.002).contains(all.min)
                        || !room.free.inflate(0.002).contains(all.max)
                    {
                        bad.push(format!("{what}: cut by the edge, {all:?} in {:?}", room.free));
                    }
                    let under = points.iter().filter(|p| room.panels.iter().any(|q| q.contains(**p))).count();
                    if under > 0 {
                        bad.push(format!(
                            "{what}: {under} of {} points under {:?}",
                            points.len(),
                            room.panels.iter().find(|q| points.iter().any(|p| q.contains(*p)))
                        ));
                    }
                    // Upright they have less: a phone that shows a keyboard is full.
                    let least = match (wide < 0.8, *name == "keys" || keyboard) {
                        (true, true) => 0.10,
                        (true, _) => 0.20,
                        _ => 0.36,
                    };
                    if r.height() < least * room.free.height() {
                        bad.push(format!("{what}: only {:.2} of the picture, among {:?}", r.height(), room.panels));
                    }
                }
            }
        }
    }
    println!("the smallest has {least:.2} of the height");
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad[..bad.len().min(60)].join("\n"));
}

/// At the end of a hole the golfer stands whole beside the card, whoever it is and however many play.
#[test]
fn the_card_of_a_hole_hides_nobody() {
    use crate::{
        app::Mode,
        director::{close, for_the_card, glad, turned},
        room::{Room, measure, seen},
    };
    let course = &fairwhirl_content::courses()[0];
    let map = HoleMap::new(&course.holes[0], fairwhirl_content::hole_seed(course, 0), 0);
    let ground = |p: DVec2| Vec3::new(p.x as f32, map.height(p.x, p.y) as f32, p.y as f32);
    let foot = ground(map.pin + DVec2::new(1.0, 5.0));
    let mut bad = vec![];
    for (x, y, scale, hole) in [
        (2460, 1080, 2.6, 100.0),
        (2640, 1080, 2.75, 110.0),
        (1920, 1080, 2.6, 0.0),
        (2048, 1536, 2.0, 0.0),
        (1024, 768, 1.0, 0.0),
        (1280, 720, 1.0, 0.0),
        (1280, 800, 1.0, 0.0),
        (1920, 1080, 1.0, 0.0),
        (3440, 1440, 1.0, 0.0),
        (1080, 2460, 2.75, 95.0),
        (1080, 1920, 2.6, 0.0),
        (1600, 2560, 2.0, 0.0),
    ]
    .into_iter()
    .filter(|s| fits::held(&(s.0, s.1, s.2)))
    {
        let (size, wide) = (UVec2::new(x, y), x as f32 / y as f32);
        for (text, players) in [(1.0, 1), (1.0, 4), (1.6, 1), (1.6, 4)] {
            let mut app =
                fits::phone(size, scale, Insets::new(if wide < 0.8 { [0.0, hole, 0.0, 0.0] } else { [hole, 0.0, 0.0, 0.0] }));
            app.init_resource::<Room>();
            app.world_mut().resource_mut::<crate::app::Profile>().settings.text = text;
            fits::go(&mut app, Screen::Play);
            fits::round(&mut app, 18, players, false, Mode::Stroke);
            // Upright the numbers of a measured shot count as well.
            for told in [false, true].into_iter().take(1 + (wide < 0.8 && players == 1) as usize) {
                if told {
                    app.world_mut().resource_mut::<crate::app::Monitor>().kind = crate::app::SensorKind::R10;
                    app.world_mut().resource_mut::<crate::app::Round>().with_sensor = true;
                }
                let stage = if told { Stage::Rest } else { Stage::HoleOver };
                app.insert_resource(fits::hud(stage, size.as_vec2() / scale, false, told));
                (0..4).for_each(|_| app.update());
                app.world_mut().run_system_cached(measure).expect("a system");
                let room = app.world().resource::<Room>().clone();
                assert!(!room.panels.is_empty(), "no card");
                for tall in [1.68, 1.88] {
                    for angle in [turned(false, 0.5), turned(false, 6.0), turned(true, 0.5)] {
                        let v = close(&map, foot, (Vec3::NEG_Z, Vec3::X), angle, tall, wide);
                        let v = if told { v } else { for_the_card(v, wide) };
                        let v = room.clone().fit(v, foot, glad(tall), wide, 0.0);
                        let r = seen(&v, foot, glad(tall), wide).expect("before the camera");
                        let hit = room.panels.iter().find(|p| !p.intersect(r).is_empty());
                        let out = !room.free.contains(r.min) || !room.free.contains(r.max);
                        if hit.is_some() || out || r.height() < if wide < 0.8 { 0.19 } else { 0.3 } {
                            bad.push(format!(
                                "{size} letters {text}, {players} players, numbers {told}, {tall} m: {r:?} under {hit:?}"
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
}
