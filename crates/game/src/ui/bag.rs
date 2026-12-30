// SPDX-License-Identifier: Apache-2.0
//! What somebody's own clubs do, in pictures: on the page of the clubs and in the middle of the range.

use super::{
    Ctx, Desk, Style, Tap,
    draw::Icon,
    kit::*,
    numbers::{bare, label, sided},
};
use crate::{
    app::{Act, FIT, Hud, Profile, Screen, club_ink, zone},
    roster,
    store::Folder,
};
use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use fairwhirl_core::{
    Air, Club, Value,
    bag::{Between, Own, SETS, Span, between, calendar, earlier, latest, over_time},
    flight::curve,
    progress::{ClubShot, Day, Progress},
    shots,
};
use std::{collections::BTreeMap, sync::Arc};

/// Balls of a club inside its ellipse: two of three.
const HOLDS: f64 = 1.5;
/// So many weeks or months have room beside each other.
const SPANS: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Picture {
    #[default]
    Gaps,
    Above,
    Side,
    Two,
    Time,
    Numbers,
    Sets,
}

impl Picture {
    pub const ALL: [Self; 7] = [Self::Gaps, Self::Above, Self::Side, Self::Two, Self::Time, Self::Numbers, Self::Sets];

    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Gaps => ("Gaps", "How far each club carries, and what lies between it and the next one."),
            Self::Above => ("From above", "Two of three balls come down in the patch of their club."),
            Self::Side => ("From the side", "The usual flight of each club."),
            Self::Two => ("Two clubs", "Beside each other, or a club beside itself as it was before."),
            Self::Time => ("Over time", "One club, week by week or month by month."),
            Self::Numbers => ("Numbers", "Every number of the last shots."),
            Self::Sets => ("Your bag", "What you leave out is not suggested, and not guessed."),
        }
    }
}

/// All weeks or months of the clubs, from the book of real shots.
pub type Times = Arc<BTreeMap<Club, Vec<Span>>>;

/// The clubs of a player there is something to say about, the longest first. Real balls count as soon as there are any.
pub struct Known {
    pub real: bool,
    pub clubs: Vec<(Club, Own)>,
}

pub fn known(me: &Profile) -> Known {
    let all = &me.progress.trends;
    let real = all.values().flatten().any(|s| s.real);
    let clubs = me.settings.sets.clubs().filter_map(|c| Some((c, Own::of(latest(all.get(&c)?, real))?))).collect();
    Known { real, clubs }
}

/// What the second of two clubs can be: the first one as it was before, or any other.
pub fn others(pr: &Progress, k: &Known, first: Club) -> Vec<(Club, bool)> {
    let before = pr.trends.get(&first).is_some_and(|all| Own::of(earlier(all, k.real)).is_some());
    let rest = k.clubs.iter().map(|c| c.0).filter(|c| *c != first).map(|c| (c, false));
    before.then_some((first, true)).into_iter().chain(rest).collect()
}

/// The clubs that are chosen, or what comes closest to them.
pub fn pair(pr: &Progress, k: &Known, desk: &Desk) -> Option<(Club, Option<(Club, bool)>)> {
    let clubs = || k.clubs.iter().map(|c| c.0);
    let first = desk.first.filter(|c| clubs().any(|x| x == *c)).or(clubs().next())?;
    let all = others(pr, k, first);
    let next = || all.iter().find(|c| !c.1 && c.0 > first).or(all.last()).copied();
    Some((first, desk.second.filter(|c| all.contains(c)).or_else(next)))
}

pub fn step_first(me: &Profile, desk: &mut Desk, by: i32) {
    let k = known(me);
    let Some((first, _)) = pair(&me.progress, &k, desk) else { return };
    let all: Vec<_> = k.clubs.iter().map(|c| c.0).collect();
    desk.first = Some(super::step(&all, first, by));
}

pub fn step_second(me: &Profile, desk: &mut Desk, by: i32) {
    let k = known(me);
    if let Some((first, Some(second))) = pair(&me.progress, &k, desk) {
        desk.second = Some(super::step(&others(&me.progress, &k, first), second, by));
    }
}

/// Reads the book of real shots beside the game, as soon as somebody wants to see how it went over time.
pub fn look_back(
    (mut desk, me, folder): (ResMut<Desk>, Res<Profile>, Res<Folder>),
    (screen, hud): (Res<State<Screen>>, Res<Hud>),
    mut task: Local<Option<Task<Times>>>,
) {
    let open = hud.paused && hud.clubs || *screen.get() == Screen::Progress && desk.tab == 3;
    if !open || desk.picture != Picture::Time {
        *task = None;
        if desk.times.is_some() {
            desk.bypass_change_detection().times = None;
        }
        return;
    }
    if desk.times.is_some() {
        return;
    }
    let work = task.get_or_insert_with(|| {
        let file = folder.0.as_ref().map(|d| roster::book(d, me.id));
        let zone = zone();
        AsyncComputeTaskPool::get().spawn(async move {
            let text = file.and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
            let all = shots::read(&text).unwrap_or_default();
            Arc::new(over_time(all.iter(), zone))
        })
    });
    if let Some(done) = block_on(poll_once(work)) {
        (desk.times, *task) = (Some(done), None);
    }
}

/// How wide the pictures are, in the page `most` wide.
fn width(t: &Theme, most: f32) -> f32 {
    let edge = if t.small || t.tall { 2.0 * (8.0 + 10.0) } else { 2.0 * (8.0 + 14.0) };
    (t.size.x - 2.0 * t.edge).min(most) - edge
}

/// `there`: it lies over the range.
pub fn clubs(p: &mut Kids, c: &Ctx, most: f32, there: bool) {
    let t = c.t;
    let k = known(c.me);
    let w = width(t, most);
    let (name, note) = c.desk.picture.words();
    let fitting = c.round.filter(|_| there).is_some_and(|r| r.fitting.is_some());
    let (words, tap) = match (there, fitting) {
        (true, true) => ("Enough of measuring".into(), Tap::Act(Act::Fit)),
        (true, false) => (format!("Hit {FIT} balls with each club"), Tap::Act(Act::Fit)),
        _ => (format!("Hit {FIT} balls with each club"), Tap::Fit),
    };
    stepper(p, t, name, note, &count(c), Tap::Picture(-1), Tap::Picture(1));
    let empty = k.clubs.is_empty();
    match c.desk.picture {
        Picture::Numbers => super::progress::numbers(p, c),
        Picture::Sets => sets(p, c),
        _ if empty => {
            let s = "Nothing is known about your clubs yet. Hit some balls with each one, and their pictures are here.";
            text(p, t, s, BODY, Face::Regular, hue(MUTED));
        }
        Picture::Gaps => gaps(p, c, &k),
        Picture::Above => above(p, c, &k, w),
        Picture::Side => side(p, c, &k, w),
        Picture::Two => two(p, c, &k),
        Picture::Time => time(p, c, &k),
    }
    if !empty && !matches!(c.desk.picture, Picture::Numbers | Picture::Sets | Picture::Time) {
        let from = if k.real { "From your last real shots, in still air." } else { "From your last swings on the screen." };
        text(p, t, from, SMALL, Face::Regular, hue(MUTED));
    }
    p.spawn(Node { justify_content: JustifyContent::Center, flex_shrink: 0.0, ..row(10.0) }).with_children(|p| {
        button(p, t, Style::Light, Some(Icon::Swing), &words, tap);
    });
}

fn count(c: &Ctx) -> String {
    let at = Picture::ALL.iter().position(|x| *x == c.desk.picture).unwrap_or(0);
    format!("{} of {}", at + 1, Picture::ALL.len())
}

fn white() -> impl Bundle {
    (Node { padding: UiRect::all(px(14)), border_radius: round(18.0), flex_shrink: 0.0, ..col(2.0) }, BackgroundColor(hue(WHITE)))
}

/// Steps of a scale with at most so many lines on it, in the player's unit.
fn stride(span: f64, most: f64) -> f64 {
    [5.0, 10.0, 20.0, 25.0, 50.0, 100.0].into_iter().find(|s| span / s <= most).unwrap_or(200.0)
}

fn gaps(p: &mut Kids, c: &Ctx, k: &Known) {
    let (t, u) = (c.t, c.me.settings.units);
    let low = k.clubs.iter().map(|(_, o)| o.carry - 1.5 * o.carry_off).fold(f64::MAX, f64::min).max(0.0) * 0.95;
    let high = k.clubs.iter().map(|(_, o)| o.carry + 1.5 * o.carry_off).fold(1.0, f64::max) * 1.02;
    let at = |x: f64| percent((((x - low) / (high - low)).clamp(0.0, 1.0) * 100.0) as f32);
    let (first, last) = (if t.tall { 44.0 } else { 132.0 } * t.text, if t.tall { 104.0 } else { 236.0 } * t.text);
    p.spawn(white()).with_children(|p| {
        for (i, (club, own)) in k.clubs.iter().enumerate() {
            p.spawn(Node { min_height: px(30), flex_shrink: 0.0, ..row(10.0) }).with_children(|p| {
                p.spawn(Node { width: px(first), flex_shrink: 0.0, ..row(0.0) }).with_children(|p| {
                    text(p, t, if t.tall { club.code() } else { club.name() }, BODY, Face::Bold, hue(INK));
                });
                // Where its balls come down, and the usual one among them.
                p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), height: px(26), ..default() }).with_children(|p| {
                    let line = Node { left: px(0), right: px(0), top: px(12.5), height: px(1), ..default() };
                    p.spawn((pinned(line), BackgroundColor(hue(SAND))));
                    let (a, b) = (own.carry - own.carry_off, own.carry + own.carry_off);
                    let Val::Percent(from) = at(a) else { return };
                    let Val::Percent(to) = at(b) else { return };
                    let band = Node { left: percent(from), width: percent(to - from), top: px(8), height: px(10), ..default() };
                    p.spawn((pinned(Node { border_radius: round(5.0), ..band }), BackgroundColor(fade(TEAL, 0.35))));
                    let mark = Node { left: at(own.carry), margin: UiRect::left(px(-3)), top: px(3), width: px(6), ..default() };
                    let mark = Node { height: px(20), border_radius: round(3.0), ..mark };
                    p.spawn((pinned(mark), BackgroundColor(hue(TEAL))));
                });
                p.spawn(Node { width: px(last), flex_shrink: 0.0, ..row(10.0) }).with_children(|p| {
                    p.spawn(Node { width: px(42.0 * t.text), justify_content: JustifyContent::End, ..row(0.0) }).with_children(
                        |p| {
                            text(p, t, format!("{:.0}", u.distance(own.carry)), LEAD, Face::Slant, hue(INK));
                        },
                    );
                    let Some((next, o)) = k.clubs.get(i + 1) else { return };
                    let far = format!("{:.0} {}", u.distance((own.carry - o.carry).max(0.0)), u.short());
                    let (words, ink, face) = match (between(own.carry, o.carry), t.tall) {
                        (Between::Fine, true) => (far, MUTED, Face::Semi),
                        (Between::Fine, _) => (format!("{far} to the next"), MUTED, Face::Semi),
                        (Between::Same, true) => (format!("= {}", next.code()), INK, Face::Bold),
                        (Between::Same, _) => (format!("Like the {}", next.name().to_lowercase()), INK, Face::Bold),
                        (Between::Hole, true) => (format!("{far}!"), INK, Face::Bold),
                        (Between::Hole, _) => (format!("Gap of {far}"), INK, Face::Bold),
                    };
                    text(p, t, words, SMALL, face, hue(ink));
                });
            });
        }
    });
    let odd = |b: Between| k.clubs.windows(2).filter(|w| between(w[0].1.carry, w[1].1.carry) == b).count();
    let note = match (odd(Between::Same), odd(Between::Hole)) {
        (0, 0) if k.clubs.len() > 1 => "No two clubs do the same, and no distance is missing.",
        (0, 0) => return,
        (_, 0) => "Two clubs that carry equally far do the same work: one of them could stay at home.",
        (0, _) => "For what lies in a gap you have no full swing: a softer one, or another club.",
        _ => "Two clubs that carry equally far do the same work, and for what lies in a gap you have no full swing.",
    };
    text(p, t, note, SMALL, Face::Regular, hue(MUTED));
}

/// A piece of grass, dark enough for the colours the clubs have on the range.
fn lawn(w: f32, h: f32) -> impl Bundle {
    let node = Node { width: px(w), height: px(h), border_radius: round(18.0), flex_shrink: 0.0, ..default() };
    (Node { overflow: Overflow::clip(), align_self: AlignSelf::Center, ..node }, BackgroundColor(hue(INK_SOFT)))
}

fn at_px(x: f32, y: f32, w: f32, h: f32) -> Node {
    pinned(Node { left: px(x), top: px(y), width: px(w), height: px(h), ..default() })
}

/// Words with their middle at a place, on a drop of the colour of their club.
fn tag(p: &mut Kids, t: &Theme, x: f32, y: f32, s: &str, back: Color, ink: Color) {
    let (w, h) = (34.0 * t.text, 19.0 * t.text);
    let node = Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..at_px(x - w / 2.0, y - h / 2.0, w, h)
    };
    p.spawn((Node { border_radius: round(h / 2.0), ..node }, BackgroundColor(back))).with_children(|p| {
        text(p, t, s, SMALL, Face::Bold, ink);
    });
}

fn above(p: &mut Kids, c: &Ctx, k: &Known, w: f32) {
    let (t, u) = (c.t, c.me.settings.units);
    let edge = |f: &dyn Fn(&Own) -> f64| k.clubs.iter().map(|c| f(&c.1)).fold(0.0, f64::max);
    let far = edge(&|o| o.carry + HOLDS * o.carry_off) + 8.0;
    let near = k.clubs.iter().map(|(_, o)| o.carry - HOLDS * o.carry_off).fold(f64::MAX, f64::min);
    let near = (near - 12.0).max(0.0);
    let wide = edge(&|o| o.offline.abs() + HOLDS * o.offline_off).max(10.0) + 4.0;
    // Lying down the shots go to the right, upright they go up. Both ways of the ground have the same scale.
    let long = (far - near) as f32;
    let (w, h, scale) = if t.tall {
        let scale = (w / (2.0 * wide as f32)).min(460.0 / long);
        (w, long * scale, scale)
    } else {
        let scale = (w / long).min(400.0 / (2.0 * wide as f32));
        (w, (2.0 * wide as f32 * scale).max(150.0), scale)
    };
    let place = |d: f64, side: f64| {
        let (d, side) = ((d - near) as f32 * scale, side as f32 * scale);
        if t.tall { (w / 2.0 + side, h - d) } else { (d + (w - long * scale) / 2.0, h / 2.0 + side) }
    };
    p.spawn(lawn(w, h)).with_children(|p| {
        let step = stride(u.distance(far - near), if t.tall { 7.0 } else { 9.0 });
        let one = u.distance(1.0);
        let mut line = (u.distance(near) / step).ceil() * step;
        while line / one < far {
            let (x, y) = place(line / one, 0.0);
            let (n, words) =
                if t.tall { (at_px(0.0, y, w, 1.0), (22.0, y - 11.0)) } else { (at_px(x, 0.0, 1.0, h), (x + 20.0, 13.0)) };
            p.spawn((n, BackgroundColor(fade(WHITE, 0.16))));
            tag(p, t, words.0, words.1, &format!("{line:.0}"), Color::NONE, fade(WHITE, 0.75));
            line += step;
        }
        let middle = if t.tall { at_px(w / 2.0, 0.0, 1.0, h) } else { at_px(0.0, h / 2.0, w, 1.0) };
        p.spawn((middle, BackgroundColor(fade(WHITE, 0.4))));
        for (club, o) in &k.clubs {
            let (x, y) = place(o.carry, o.offline);
            let half = |off: f64| (HOLDS * off) as f32 * scale;
            let (along, across) = (half(o.carry_off).max(5.0), half(o.offline_off).max(5.0));
            let size = if t.tall { Vec2::new(across, along) } else { Vec2::new(along, across) };
            // A round thing drawn out: corners alone make no ellipse.
            let r = size.max_element();
            let shape = Node { border_radius: round(r), ..at_px(x - r, y - r, 2.0 * r, 2.0 * r) };
            let flat = UiTransform { scale: size / r, ..default() };
            p.spawn((shape, flat, BackgroundColor(club_ink(*club).with_alpha(0.62))));
        }
        let mut names: Vec<(f32, f32)> = Vec::new();
        for (club, o) in &k.clubs {
            let (x, mut y) = place(o.carry, o.offline);
            // Two clubs that do the same still have both their names.
            while names.iter().any(|n| (n.0 - x).abs() < 35.0 * t.text && (n.1 - y).abs() < 20.0 * t.text) {
                y += 1.0;
            }
            names.push((x, y));
            tag(p, t, x, y, club.code(), club_ink(*club), hue(INK));
        }
    });
}

/// In which row each name stands: the first one where nothing lies closer than this.
fn rows(at: &[f32], room: f32) -> Vec<usize> {
    let mut on: Vec<usize> = Vec::new();
    for (i, x) in at.iter().enumerate() {
        let free = |r: &usize| !(0..i).any(|k| on[k] == *r && (at[k] - x).abs() < room);
        let row = (0..=i).find(free).unwrap_or(0);
        on.push(row);
    }
    on
}

fn side(p: &mut Kids, c: &Ctx, k: &Known, w: f32) {
    const PARTS: usize = 22;
    let (t, u) = (c.t, c.me.settings.units);
    let paths: Vec<_> = k
        .clubs
        .iter()
        .map(|(club, own)| {
            let mut path = curve(own.launch.unwrap_or(club.usual(1.0)), Air::default(), PARTS);
            // Swings on the screen have no numbers of the ball: the usual flight of the club, as long as theirs.
            let k = own.carry / path[PARTS].0.max(1.0);
            path.iter_mut().for_each(|p| *p = (p.0 * k, p.1 * k));
            (*club, path)
        })
        .collect();
    let most = |f: fn(&(f64, f64)) -> f64| paths.iter().flat_map(|x| &x.1).map(f).fold(1.0, f64::max);
    let (far, high) = (most(|p| p.0) * 1.04, most(|p| p.1));
    let scale = (w - 20.0) / far as f32;
    // Neighbours lie close together: their names stand below each other.
    let edge = 18.0 * t.text;
    let names: Vec<f32> = paths.iter().map(|x| (8.0 + x.1[PARTS].0 as f32 * scale).clamp(edge, w - edge)).collect();
    let rows = rows(&names, 38.0 * t.text);
    let foot = (4.0 + 23.0 * (rows.iter().max().unwrap_or(&0) + 1) as f32) * t.text;
    let h = high as f32 * scale + foot + 34.0;
    let place = |d: f64, y: f64| Vec2::new(8.0 + d as f32 * scale, h - foot - y as f32 * scale);
    p.spawn(lawn(w, h)).with_children(|p| {
        let one = u.distance(1.0);
        let step = stride(u.distance(far), if t.tall { 6.0 } else { 9.0 });
        let mut line = step;
        while line / one < far {
            let x = place(line / one, 0.0).x;
            p.spawn((at_px(x, 0.0, 1.0, h - foot), BackgroundColor(fade(WHITE, 0.12))));
            tag(p, t, x, 13.0, &format!("{line:.0}"), Color::NONE, fade(WHITE, 0.75));
            line += step;
        }
        p.spawn((at_px(0.0, h - foot, w, 2.0), BackgroundColor(fade(WHITE, 0.5))));
        for (club, path) in &paths {
            for s in path.windows(2) {
                let (a, b) = (place(s[0].0, s[0].1), place(s[1].0, s[1].1));
                let (m, d) = ((a + b) / 2.0, b - a);
                let long = d.length() + 1.0;
                let turn = UiTransform { rotation: Rot2::radians(d.to_angle()), ..default() };
                let node = Node { border_radius: round(1.2), ..at_px(m.x - long / 2.0, m.y - 1.2, long, 2.4) };
                p.spawn((node, turn, BackgroundColor(club_ink(*club))));
            }
        }
        for (((club, _), x), row) in paths.iter().zip(&names).zip(&rows) {
            tag(p, t, *x, h - foot + (13.0 + 23.0 * *row as f32) * t.text, club.code(), club_ink(*club), hue(INK));
        }
    });
    let top = paths.iter().map(|x| x.1.iter().map(|p| p.1).fold(0.0, f64::max));
    if let Some((club, high)) = paths.iter().map(|x| x.0).zip(top).max_by(|a, b| a.1.total_cmp(&b.1)) {
        let s = format!("The {} goes highest: {}.", club.name().to_lowercase(), super::numbers::whole(Value::Apex, high, u));
        text(p, t, s, SMALL, Face::Regular, hue(MUTED));
    }
}

/// One line of the table of two clubs.
pub fn beside(v: Value, shots: &[&ClubShot], u: fairwhirl_core::units::Units) -> String {
    let all: Vec<f64> = shots.iter().filter_map(|s| s.get(v).map(|x| x.0)).collect();
    if all.is_empty() {
        return super::numbers::MISSING.into();
    }
    bare(v, all.iter().sum::<f64>() / all.len() as f64, u)
}

fn two(p: &mut Kids, c: &Ctx, k: &Known) {
    let (t, u, pr) = (c.t, c.me.settings.units, &c.me.progress);
    let Some((first, second)) = pair(pr, k, c.desk) else { return };
    let title = |(club, old): (Club, bool)| if old { format!("{}, before", club.name()) } else { club.name().to_string() };
    stepper(p, t, "First club", "", first.name(), Tap::First(-1), Tap::First(1));
    let Some(second) = second else {
        text(p, t, "There is only one club to look at so far.", BODY, Face::Regular, hue(MUTED));
        return;
    };
    stepper(p, t, "Second club", "", &title(second), Tap::Second(-1), Tap::Second(1));
    let of = |(club, old): (Club, bool)| {
        let all = pr.trends.get(&club).map_or(&[][..], |v| v);
        let shots: Vec<&ClubShot> = if old { earlier(all, k.real).collect() } else { latest(all, k.real).collect() };
        (Own::of(shots.iter().copied()), shots)
    };
    let (a, b) = (of((first, false)), of(second));
    let line = |p: &mut Kids, name: String, a: String, b: String, strong: bool| {
        p.spawn(Node { min_height: px(28), flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
            for (i, s) in [name, a, b].into_iter().enumerate() {
                let to = if i == 0 { JustifyContent::Start } else { JustifyContent::End };
                let n = Node { flex_grow: 1.0, flex_basis: px(0), justify_content: to, ..row(0.0) };
                let (face, ink) = match (i, strong) {
                    (_, true) => (Face::Heavy, INK),
                    (0, _) => (Face::Semi, MUTED),
                    _ => (Face::Bold, INK),
                };
                p.spawn(n).with_children(|p| _ = text(p, t, s, BODY, face, hue(ink)));
            }
        });
    };
    let own = |o: &Option<Own>, f: &dyn Fn(&Own) -> String| o.as_ref().map_or(super::numbers::MISSING.into(), f);
    let far = |x: f64| u.distance(x);
    p.spawn(white()).with_children(|p| {
        line(p, String::new(), first.name().into(), title(second), true);
        let carry = |o: &Own| format!("{:.0} \u{b1} {:.0}", far(o.carry), far(o.carry_off));
        line(p, label(Value::Carry, u, false), own(&a.0, &carry), own(&b.0, &carry), false);
        let off = |o: &Own| format!("{} \u{b1} {:.0}", sided(far(o.offline), 0), far(o.offline_off));
        line(p, label(Value::Offline, u, false), own(&a.0, &off), own(&b.0, &off), false);
        for v in [Value::BallSpeed, Value::ClubSpeed, Value::Smash, Value::Launch, Value::Spin, Value::Apex, Value::Landing] {
            let (x, y) = (beside(v, &a.1, u), beside(v, &b.1, u));
            if [&x, &y].into_iter().any(|s| *s != super::numbers::MISSING) {
                line(p, label(v, u, false), x, y, false);
            }
        }
        let steady = |o: &Own| o.steady().map_or(super::numbers::MISSING.into(), |s| s.to_string());
        line(p, "Steadiness, 0 to 100".into(), own(&a.0, &steady), own(&b.0, &steady), false);
        let best = |c: Club| pr.steady.get(&c).map_or(super::numbers::MISSING.into(), |s| s.to_string());
        if k.real {
            line(p, "Best steadiness".into(), best(first), best(second.0), false);
        }
        line(p, "Balls".into(), own(&a.0, &|o| o.balls.to_string()), own(&b.0, &|o| o.balls.to_string()), false);
    });
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// "3 Nov 2026"
pub fn date(day: Day) -> String {
    let (y, m) = calendar(day);
    format!("{} {} {y}", day - fairwhirl_core::bag::month_of(day) + 1, MONTHS[(m as usize - 1) % 12])
}

/// The day of a week or the name of a month.
fn called(from: Day, months: bool) -> String {
    let (_, m) = calendar(from);
    let name = MONTHS[(m as usize - 1) % 12];
    if months { name.into() } else { format!("{} {name}", from - fairwhirl_core::bag::month_of(from) + 1) }
}

fn time(p: &mut Kids, c: &Ctx, k: &Known) {
    let (t, u) = (c.t, c.me.settings.units);
    let Some((club, _)) = pair(&c.me.progress, k, c.desk) else { return };
    stepper(p, t, "Club", "", club.name(), Tap::First(-1), Tap::First(1));
    let Some(all) = &c.desk.times else {
        text(p, t, "Your book of real shots is being read.", BODY, Face::Regular, hue(MUTED));
        return;
    };
    let spans = all.get(&club).map_or(&[][..], |v| v);
    let spans = &spans[spans.len().saturating_sub(if t.tall { SPANS / 2 } else { SPANS })..];
    if spans.is_empty() {
        let s = "There are no real shots with this club in your book. Those of a launch monitor are kept there, week by week.";
        text(p, t, s, BODY, Face::Regular, hue(MUTED));
        return;
    }
    // Months all begin with their first day, weeks hardly ever do.
    let every = all.values().flatten().map(|s| s.from);
    let months = every.clone().all(|d| fairwhirl_core::bag::month_of(d) == d);
    let low = spans.iter().map(|s| s.own.carry - s.own.carry_off).fold(f64::MAX, f64::min);
    let high = spans.iter().map(|s| s.own.carry + s.own.carry_off).fold(f64::MIN, f64::max);
    // Half a yard up and down is no trend: the picture is never narrower than this.
    let room = (24.0 - (high - low)).max(4.0) / 2.0;
    let (low, high) = (low - room, high + room);
    let up = |x: f64| ((x - low) / (high - low) * 100.0) as f32;
    p.spawn(white()).with_children(|p| {
        p.spawn(Node { align_items: AlignItems::Stretch, ..row(4.0) }).with_children(|p| {
            for s in spans {
                let o = &s.own;
                let n =
                    Node { flex_grow: 1.0, flex_basis: px(0), max_width: px(150), align_items: AlignItems::Center, ..col(2.0) };
                p.spawn(n).with_children(|p| {
                    p.spawn(Node { width: percent(100), height: px(190), ..default() }).with_children(|p| {
                        let (a, b) = (up(o.carry - o.carry_off), up(o.carry + o.carry_off));
                        let across = Node { left: percent(50), margin: UiRect::left(px(-6)), width: px(12), ..default() };
                        let band = Node { bottom: percent(a), height: percent((b - a).max(1.0)), ..across };
                        p.spawn((pinned(Node { border_radius: round(6.0), ..band }), BackgroundColor(fade(TEAL, 0.35))));
                        let mark = Node { left: percent(50), margin: UiRect::left(px(-13)), width: px(26), ..default() };
                        let mark = Node { bottom: percent(up(o.carry)), height: px(5), border_radius: round(2.5), ..mark };
                        p.spawn((pinned(mark), BackgroundColor(hue(TEAL))));
                    });
                    text(p, t, format!("{:.0}", u.distance(o.carry)), LEAD, Face::Slant, hue(INK));
                    text(p, t, called(s.from, months), SMALL, Face::Semi, hue(MUTED));
                    let balls = if o.balls == 1 { "1 ball".into() } else { format!("{} balls", o.balls) };
                    text(p, t, balls, SMALL, Face::Regular, hue(MUTED));
                });
            }
        });
    });
    let change = match spans {
        [a, .., b] => {
            let d = u.distance(b.own.carry - a.own.carry).round();
            let (n, unit) = (d.abs(), u.short());
            match () {
                _ if d >= 1.0 => format!("{n:.0} {unit} longer than at the left."),
                _ if d <= -1.0 => format!("{n:.0} {unit} shorter than at the left."),
                _ => "As long as at the left.".into(),
            }
        }
        _ => "Come back next week, and there is something to compare.".into(),
    };
    let s = format!("Carry in {}, each {} on its own. {change}", u.short(), if months { "month" } else { "week" });
    text(p, t, s, SMALL, Face::Regular, hue(MUTED));
}

fn sets(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let sets = &c.me.settings.sets;
    let n = sets.clubs().count() + 1;
    let note = format!("With the putter it holds {n} clubs. A round allows 14.");
    stepper(p, t, "Bag", &note, &format!("Bag {} of {SETS}", sets.now % SETS + 1), Tap::Bag(-1), Tap::Bag(1));
    let wrap = Node { flex_wrap: FlexWrap::Wrap, row_gap: px(8), flex_shrink: 0.0, ..row(8.0) };
    p.spawn(wrap).with_children(|p| {
        for club in Club::ALL.into_iter().filter(|c| *c != Club::Putter) {
            let on = sets.carries(club);
            let node = Node {
                min_width: px(if t.tall { 104.0 } else { 128.0 } * t.text),
                min_height: px(t.touch(46.0)),
                padding: UiRect::axes(px(12), px(6)),
                justify_content: JustifyContent::Center,
                border_radius: round(14.0),
                ..row(6.0)
            };
            pad(p, if on { Style::On } else { Style::Off }, node, Tap::Carried(club), |p| {
                let ink = hue(face_of(if on { Style::On } else { Style::Off }).2);
                if on {
                    icon(p, t, Icon::Check, 16.0, ink);
                }
                text(p, t, club.name(), BODY, Face::Bold, ink);
            });
        }
    });
}

/// Clubs of somebody who does not exist, for pictures and tests, and how they came on over the weeks.
pub fn made_up(me: &mut Profile) -> Times {
    use fairwhirl_core::{Measured, Rng, flight::yardage};
    let mut rng = Rng::new(11);
    let mut times = BTreeMap::new();
    for (i, club) in Club::ALL.into_iter().filter(|c| *c != Club::Putter).enumerate() {
        // The 5 wood goes hardly farther than the hybrid of this bag, and a wedge is missing.
        let share = 0.78 - 0.002 * i as f64 - if club == Club::Wood5 { 0.05 } else { 0.0 };
        let mut ball = |share: f64| {
            let l = club.usual(share * (1.0 + 0.025 * rng.normal()));
            let mut all = Measured::default();
            let carry = yardage(l, Air::default()).0;
            let apex = curve(l, Air::default(), 22).iter().map(|p| p.1).fold(0.0, f64::max);
            let smash = 1.48 - 0.018 * i as f64;
            for (v, x) in [
                (Value::BallSpeed, l.speed),
                (Value::ClubSpeed, l.speed / smash),
                (Value::Smash, smash),
                (Value::Launch, l.angle),
                (Value::Spin, l.spin),
                (Value::Apex, apex),
            ] {
                all.set(v, x);
            }
            let offline = (carry * (0.02 + 0.05 * rng.normal())) as f32;
            ClubShot { day: 20_000, carry: carry as f32, offline, good: offline.abs() < 12.0, real: true, all }
        };
        let shots: Vec<_> = (0..34).map(|_| ball(share)).collect();
        let week = |n: Day| {
            let all: Vec<_> = (0..12).map(|_| ball(share - 0.006 * (9 - n) as f64)).collect();
            Some(Span { from: 20_454 + 7 * n, own: Own::of(all.iter())? })
        };
        times.insert(club, (0..10).filter_map(week).collect());
        me.progress.steady.insert(club, 84);
        me.progress.trends.insert(club, shots);
    }
    me.settings.sets.out[me.settings.sets.now % SETS] = vec![Club::Gap];
    Arc::new(times)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn me(clubs: &[(Club, f32, usize)]) -> Profile {
        let mut me = Profile::default();
        for (c, carry, n) in clubs {
            let shot =
                |i| ClubShot { day: 1, carry: carry + (i % 3) as f32, offline: 2.0, good: true, real: true, all: default() };
            me.progress.trends.insert(*c, (0..*n).map(shot).collect());
        }
        me
    }

    /// Also where three clubs carry equally far.
    #[test]
    fn no_name_covers_another() {
        assert_eq!(rows(&[300.0, 200.0, 100.0], 40.0), [0, 0, 0], "one row is enough");
        let at = [320.0, 300.0, 290.0, 285.0, 250.0, 249.0, 249.0, 249.0, 10.0];
        let on = rows(&at, 40.0);
        for i in 0..at.len() {
            assert!((0..i).all(|k| on[i] != on[k] || (at[i] - at[k]).abs() >= 40.0), "{on:?}");
        }
        // Five of them lie within 40 of each other.
        assert_eq!(on.iter().max(), Some(&4), "no more rows than needed: {on:?}");
    }

    #[test]
    fn two_clubs_are_never_the_same_one_twice() {
        let mut m = me(&[(Club::Driver, 200.0, 9), (Club::Iron7, 130.0, 30), (Club::Iron8, 120.0, 9)]);
        let mut desk = Desk::default();
        let now = |m: &Profile, d: &Desk| pair(&m.progress, &known(m), d);
        assert_eq!(now(&m, &desk), Some((Club::Driver, Some((Club::Iron7, false)))));
        // The iron with many balls can be held against itself.
        step_first(&m, &mut desk, 1);
        step_second(&m, &mut desk, 1);
        step_second(&m, &mut desk, 1);
        assert_eq!(now(&m, &desk), Some((Club::Iron7, Some((Club::Driver, false)))));
        step_second(&m, &mut desk, -1);
        step_second(&m, &mut desk, -1);
        assert_eq!(now(&m, &desk), Some((Club::Iron7, Some((Club::Iron8, false)))));
        step_second(&m, &mut desk, 1);
        assert_eq!(now(&m, &desk), Some((Club::Iron7, Some((Club::Iron7, true)))));
        // What stays at home is not in the pictures.
        m.settings.sets.turn(Club::Iron7);
        assert_eq!(now(&m, &desk).unwrap().0, Club::Driver);
        assert!(now(&me(&[]), &desk).is_none());
        assert_eq!(now(&me(&[(Club::Iron5, 9.0, 1)]), &desk), Some((Club::Iron5, None)));
    }

    #[test]
    fn weeks_and_months_have_names() {
        // The first of January 1970 was a Thursday.
        assert_eq!(called(20_454, false), "1 Jan");
        assert_eq!(called(20_454, true), "Jan");
        assert_eq!(called(20_453, false), "31 Dec");
    }
}
