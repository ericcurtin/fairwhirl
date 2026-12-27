// SPDX-License-Identifier: Apache-2.0
//! Course and options, scorecard, pause, end of a hole and results.

use super::{
    Begin, Ctx, Enter, LENGTHS, Scroll, Style, Tap,
    draw::{Icon, metric_icon},
    kit::*,
    menus::{level_chip, shade, top},
    players::{badge, name_line},
};
use crate::app::{Act, Mode, Player, Scheme, Screen, Seat, SensorKind};
use crate::play::binds::{Do, TABLE};
use bevy::prelude::*;
use fairwhirl_core::{
    bests::{Feat, Kind, What},
    progress::{Gain, Unlock},
    round::{HoleResult, par_text, score_name, tees_for},
};

pub fn courses(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let course = &c.book.courses[0];
    let hole = &course.holes[c.desk.hole];
    let v = if t.small { 14.0 } else { 26.0 };
    let units = c.me.settings.units;
    let far = |i: usize| c.g.lengths.get(i).map_or(0.0, |l| l[c.me.settings.rule.tees as usize]);
    shade(p, t, Side::Top, 0.5, 60.0);
    p.spawn(Node { width: percent(100), height: percent(100), padding: UiRect::axes(px(t.edge), px(v)), ..col(14.0) })
        .with_children(|p| {
            top(p, t, &course.name, |p| level_chip(p, c));
            p.spawn(Node {
                flex_grow: 1.0,
                min_height: px(0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Start,
                ..row(16.0)
            })
            .with_children(|p| {
                // The holes.
                p.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        max_width: px(820),
                        max_height: percent(100),
                        min_height: px(0),
                        padding: UiRect::all(px(if t.small { 12.0 } else { 20.0 })),
                        border_radius: round(26.0),
                        ..col(12.0)
                    },
                    paper(),
                    Solid,
                    Enter(Vec2::new(-80.0, 0.0), 0.04),
                ))
                .with_children(|p| {
                    if !t.small {
                        text(p, t, course.blurb.clone(), BODY, Face::Regular, hue(INK_SOFT));
                    }
                    p.spawn(Node { flex_grow: 1.0, min_height: px(0), align_items: AlignItems::Stretch, ..row(18.0) })
                        .with_children(|p| {
                            p.spawn(Node { flex_shrink: 0.0, ..col(8.0) }).with_children(|p| {
                                let h = if t.small { 250.0 } else { 520.0 };
                                p.spawn((
                                    Node {
                                        width: px(h * 0.577),
                                        height: px(h),
                                        border_radius: round(20.0),
                                        overflow: Overflow::clip(),
                                        ..default()
                                    },
                                    BackgroundColor(hue(0x4F9A3C)),
                                ))
                                .with_children(|p| {
                                    if let Some(i) = c.g.plans.get(c.desk.hole) {
                                        p.spawn((
                                            ImageNode { image: i.clone(), ..default() },
                                            Node {
                                                width: percent(100),
                                                height: percent(100),
                                                border_radius: round(20.0),
                                                ..default()
                                            },
                                        ));
                                    }
                                });
                            });
                            p.spawn(Node {
                                flex_grow: 1.0,
                                flex_basis: px(0),
                                min_width: px(0),
                                ..col(if t.small { 7.0 } else { 12.0 })
                            })
                            .with_children(|p| {
                                text(
                                    p,
                                    t,
                                    format!("{}  {}", c.desk.hole + 1, hole.name),
                                    if t.small { 24.0 } else { 34.0 },
                                    Face::Slant,
                                    hue(INK),
                                );
                                text(
                                    p,
                                    t,
                                    match far(c.desk.hole) {
                                        0.0 => format!("Par {}  \u{b7}  Index {}", hole.par, hole.index),
                                        d => format!(
                                            "Par {}  \u{b7}  {:.0} {}  \u{b7}  Index {}",
                                            hole.par,
                                            units.distance(d),
                                            units.short(),
                                            hole.index
                                        ),
                                    },
                                    BODY,
                                    Face::Bold,
                                    hue(CORAL),
                                );
                                text(p, t, hole.tip.clone(), if t.small { SMALL } else { BODY }, Face::Regular, hue(INK_SOFT));
                                p.spawn(Node {
                                    flex_wrap: FlexWrap::Wrap,
                                    row_gap: px(7),
                                    margin: UiRect::top(px(if t.small { 0.0 } else { 8.0 })),
                                    ..row(7.0)
                                })
                                .with_children(|p| {
                                    for (i, h) in course.holes.iter().enumerate() {
                                        let on = i == c.desk.hole;
                                        let w = if t.small { 42.0 } else { 67.0 };
                                        let n = Node {
                                            width: px(w),
                                            height: px(if t.small { 38.0 } else { 67.0 }),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            border_radius: round(14.0),
                                            ..col(0.0)
                                        };
                                        pad(p, if on { Style::On } else { Style::Off }, n, Tap::Hole(i), |p| {
                                            let ink = if on { Color::WHITE } else { hue(INK) };
                                            text(
                                                p,
                                                t,
                                                (i + 1).to_string(),
                                                if t.small { LEAD - 1.0 } else { LEAD + 2.0 },
                                                Face::Heavy,
                                                ink,
                                            );
                                            if !t.small {
                                                text(p, t, format!("Par {}", h.par), 12.0, Face::Semi, ink.with_alpha(0.7));
                                            }
                                        });
                                    }
                                });
                            });
                        });
                });
                // The round.
                let practice = c.desk.mode == Mode::Practice;
                let alone = [Seat { who: c.me.id, golfer: c.me.golfer.clone() }];
                let line = if c.desk.line.is_empty() { &alone[..] } else { &c.desk.line };
                let line = &line[..line.len().min(if practice { 1 } else { 4 })];
                p.spawn((
                    Node {
                        width: px(if t.small { 392.0 } else { 420.0 }),
                        height: percent(100),
                        max_height: px((if practice { 450.0 } else { 520.0 } + line.len() as f32 * 52.0) * t.text.max(1.0)),
                        min_height: px(0),
                        padding: UiRect::all(px(6)),
                        border_radius: round(26.0),
                        overflow: Overflow::clip(),
                        ..col(0.0)
                    },
                    paper(),
                    Solid,
                    Enter(Vec2::new(80.0, 0.0), 0.04),
                ))
                .with_children(|p| {
                    p.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_shrink: 1.0,
                            flex_basis: px(0),
                            min_height: px(0),
                            overflow: Overflow::scroll_y(),
                            padding: UiRect::all(px(12)),
                            ..col(8.0)
                        },
                        Scroll("options"),
                        ScrollPosition::default(),
                    ))
                    .with_children(|p| {
                        pick(
                            p,
                            t,
                            if practice { "Practice" } else { "Stroke play" },
                            if practice { "One hole, as many balls as you like." } else { "Every shot counts." },
                            Tap::Mode(-1),
                            Tap::Mode(1),
                        );
                        if !practice {
                            let (n, name) = LENGTHS[c.desk.length];
                            let last = (c.desk.hole + n - 1) % course.holes.len();
                            let note = if n == 1 {
                                format!("Hole {}", c.desk.hole + 1)
                            } else {
                                format!("From hole {} to {}", c.desk.hole + 1, last + 1)
                            };
                            pick(p, t, name, &note, Tap::Length(-1), Tap::Length(1));
                        }
                        let rule = c.me.settings.rule.putting;
                        pick(
                            p,
                            t,
                            &format!("Putting: {}", rule.label().to_lowercase()),
                            &rule.rule(units),
                            Tap::Rule(-1),
                            Tap::Rule(1),
                        );
                        let tees = c.me.settings.rule.tees;
                        let long: f64 = c.g.lengths.iter().map(|y| y[tees as usize]).sum();
                        let long =
                            if long > 0.0 { format!("{:.0} {}. ", units.distance(long), units.short()) } else { String::new() };
                        let n = if practice { 1 } else { LENGTHS[c.desk.length].0 };
                        let holes = (c.desk.hole..c.desk.hole + n).map(|i| i % course.holes.len());
                        let holes = holes.filter_map(|i| Some((course.holes[i].par, *c.g.lengths.get(i)?)));
                        // Advice from the player's own measured shots.
                        let reach = c.me.progress.reach().filter(|_| c.monitor.kind != SensorKind::Off && !long.is_empty());
                        let note = match reach.and_then(|r| tees_for(r, holes)) {
                            Some(best) if best == tees => format!("{long}They suit your carries."),
                            Some(best) => format!("{long}{} suit your carries.", best.label()),
                            None => format!("{long}Everyone picks their own."),
                        };
                        pick(p, t, tees.label(), &note, Tap::Tees(-1), Tap::Tees(1));
                        // Who plays.
                        let n = Node {
                            padding: UiRect::axes(px(10), px(9)),
                            border_radius: round(16.0),
                            flex_shrink: 0.0,
                            ..col(8.0)
                        };
                        pad(p, Style::Off, n, Tap::Go(Screen::Who), |p| {
                            for s in line {
                                let Some(o) = c.crew.find(c.me, s.who) else { continue };
                                p.spawn(row(11.0)).with_children(|p| {
                                    badge(p, c, &s.golfer, o.colour, if line.len() > 2 { 34.0 } else { 44.0 });
                                    p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(0.0) })
                                        .with_children(|p| {
                                            name_line(p, t, o.called(), BODY, Face::Heavy, hue(INK));
                                            let g = format!("as {}", c.book.golfer(&s.golfer).name);
                                            name_line(p, t, &g, SMALL, Face::Semi, hue(MUTED));
                                        });
                                });
                            }
                        });
                    });
                    p.spawn(Node { padding: UiRect::all(px(10)), flex_shrink: 0.0, ..row(0.0) }).with_children(|p| {
                        let n = Node {
                            min_height: px(if t.small { 54.0 } else { 68.0 }),
                            flex_grow: 1.0,
                            justify_content: JustifyContent::Center,
                            border_radius: round(20.0),
                            ..row(12.0)
                        };
                        let e = pad(p, Style::Main, n, Tap::Start, |p| {
                            icon(p, t, Icon::Play, 26.0, Color::WHITE);
                            text(p, t, "Tee off", HEAD, Face::Heavy, Color::WHITE);
                        });
                        p.commands_mut().entity(e).insert(Begin);
                    });
                });
            });
        });
}

/// A choice with its explanation below.
fn pick(p: &mut Kids, t: &Theme, value: &str, note: &str, down: Tap, up: Tap) {
    p.spawn((
        Node {
            padding: UiRect::axes(px(8), px(8)),
            border_radius: round(16.0),
            flex_shrink: 0.0,
            justify_content: JustifyContent::SpaceBetween,
            ..row(8.0)
        },
        BackgroundColor(hue(WHITE)),
        Dial { down, up },
    ))
    .with_children(|p| {
        let small = |p: &mut Kids, i, tap| {
            let n = Node {
                width: px(44),
                height: px(46),
                justify_content: JustifyContent::Center,
                border_radius: round(13.0),
                flex_shrink: 0.0,
                ..row(0.0)
            };
            let e = pad(p, Style::Off, n, tap, |p| {
                icon(p, t, i, 19.0, hue(INK));
            });
            p.commands_mut().entity(e).insert(Part);
        };
        small(p, Icon::Left, down);
        p.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, flex_basis: px(0), align_items: AlignItems::Center, ..col(2.0) })
            .with_children(|p| {
                for (s, size, f, ink) in [(value, BODY, Face::Bold, INK), (note, SMALL, Face::Regular, MUTED)] {
                    let e = text(p, t, s, size, f, hue(ink));
                    p.commands_mut().entity(e).insert(TextLayout::justify(Justify::Center));
                }
            });
        small(p, Icon::Right, up);
    });
}

/// A score with its mark: circles under par, squares over.
fn score(p: &mut Kids, t: &Theme, r: Option<&HoleResult>, s: f32) {
    let d = r.map_or(0, |r| r.to_par());
    let (back, ink, rad) = match d {
        _ if r.is_none() => (Color::NONE, MUTED, 0.0),
        i32::MIN..=-2 => (hue(SUN), INK, s),
        -1 => (hue(CORAL), WHITE, s),
        0 => (Color::NONE, INK, 0.0),
        1 => (fade(SKY, 0.20), INK, 5.0),
        _ => (fade(SKY, 0.45), INK, 5.0),
    };
    p.spawn((
        Node { width: px(s), height: px(s), justify_content: JustifyContent::Center, border_radius: round(rad), ..row(0.0) },
        BackgroundColor(back),
    ))
    .with_children(|p| {
        text(p, t, r.map_or("\u{b7}".into(), |r| r.score.to_string()), s * 0.56 / t.text.max(1.0), Face::Heavy, hue(ink));
    });
}

/// The part of a card that scrolls when four players are too many for the screen. The buttons stay.
pub fn scroller(p: &mut Kids, name: &'static str, gap: f32, fill: impl FnOnce(&mut Kids)) {
    p.spawn((
        Node { flex_shrink: 1.0, min_height: px(0), overflow: Overflow::scroll_y(), ..col(gap) },
        Scroll(name),
        ScrollPosition::default(),
    ))
    .with_children(fill);
}

/// What does what, for the thing that is used right now: the buttons of a controller, or mouse, touch and keys.
fn controls(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let with = c.me.settings.with;
    let pad = t.foot > 0.0;
    let line = |p: &mut Kids, cells: [String; 3], face: Face, ink: Color, back: Color| {
        p.spawn((
            Node { padding: UiRect::axes(px(12), px(6)), border_radius: round(12.0), flex_shrink: 0.0, ..row(14.0) },
            BackgroundColor(back),
        ))
        .with_children(|p| {
            let wide = if pad { [270.0, 460.0, 0.0] } else { [230.0, 250.0, 250.0] };
            for ((s, w), f) in cells.into_iter().zip(wide).zip([Face::Bold, face, face]).filter(|x| x.0.1 > 0.0) {
                let w = if t.small { w * 0.92 } else { w };
                p.spawn(Node { width: px(w * t.text.min(1.2)), ..row(0.0) }).with_children(|p| {
                    text(p, t, s, SMALL + 1.0, f, ink);
                });
            }
        });
    };
    let head = if pad { ["", "Controller", ""] } else { ["", "Mouse or touch", "Keyboard"] };
    line(p, head.map(String::from), Face::Bold, hue(MUTED), Color::NONE);
    for r in &TABLE {
        let cells = if pad {
            [r.text.into(), r.buttons(with), String::new()]
        } else {
            // The docs set the names of buttons in bold.
            let clicks = with == Scheme::Clicks && matches!(r.what, Do::Swing | Do::Boost);
            let hand = if clicks { r.key.replace("Space", "Click") } else { r.hand.replace("**", "") };
            [r.text.into(), hand, r.key.into()]
        };
        if cells[1].is_empty() {
            continue;
        }
        line(p, cells, Face::Semi, hue(INK), hue(WHITE));
    }
}

/// Every hole and every player.
pub fn scorecard(p: &mut Kids, c: &Ctx, pars: &[(usize, u32)], players: &[Player]) {
    lines(p, c, pars, players, 0);
}

/// One half below the other, so that whoever played stands beside it.
fn halves(p: &mut Kids, c: &Ctx, pars: &[(usize, u32)], players: &[Player]) {
    pars.chunks(9).enumerate().for_each(|(i, half)| lines(p, c, half, players, i * 9));
}

/// These holes with their scores, from this one of the round on.
fn lines(p: &mut Kids, c: &Ctx, pars: &[(usize, u32)], players: &[Player], from: usize) {
    let t = c.t;
    let cell = if pars.len() > 9 { if t.small { 27.0 } else { 32.0 } } else { 38.0 };
    let cell = if t.small && players.first().is_some_and(|x| x.card.holes.len() > 9) { 27.0 } else { cell };
    let name_w = if t.small { 104.0 } else { 146.0 };
    let line = |p: &mut Kids, back: Color, fill: &dyn Fn(&mut Kids)| {
        p.spawn((
            Node { padding: UiRect::axes(px(8), px(5)), border_radius: round(12.0), flex_shrink: 0.0, ..row(3.0) },
            BackgroundColor(back),
        ))
        .with_children(fill);
    };
    let mid = |p: &mut Kids, w: f32, s: String, size: f32, f: Face, ink: Color| {
        p.spawn(Node { width: px(w), justify_content: JustifyContent::Center, flex_shrink: 0.0, ..row(0.0) }).with_children(
            |p| {
                text(p, t, s, size / t.text.max(1.0), f, ink);
            },
        );
    };
    let left = |p: &mut Kids, s: &str, ink: Color| {
        p.spawn(Node { width: px(name_w), flex_shrink: 0.0, overflow: Overflow::clip(), ..row(0.0) }).with_children(|p| {
            text(p, t, s, SMALL / t.text.max(1.0), Face::Bold, ink);
        });
    };
    line(p, hue(INK), &|p| {
        left(p, "Hole", Color::WHITE);
        pars.iter().for_each(|(h, _)| mid(p, cell, (h + 1).to_string(), SMALL, Face::Bold, Color::WHITE));
        mid(p, 50.0, "Total".into(), SMALL, Face::Bold, Color::WHITE);
        mid(p, 44.0, String::new(), SMALL, Face::Bold, Color::WHITE);
    });
    line(p, hue(SAND), &|p| {
        left(p, "Par", hue(INK));
        pars.iter().for_each(|(_, v)| mid(p, cell, v.to_string(), SMALL, Face::Semi, hue(INK)));
        mid(p, 50.0, pars.iter().map(|x| x.1).sum::<u32>().to_string(), SMALL, Face::Bold, hue(INK));
        mid(p, 44.0, String::new(), SMALL, Face::Bold, hue(INK));
    });
    for pl in players {
        line(p, hue(WHITE), &|p| {
            left(p, &pl.name, hue(INK));
            let part = pl.card.holes.iter().skip(from).take(pars.len());
            for i in from..from + pars.len() {
                score(p, t, pl.card.holes.get(i), cell);
            }
            mid(p, 50.0, part.clone().map(|h| h.score).sum::<u32>().to_string(), LEAD, Face::Heavy, hue(INK));
            let d = part.map(|h| h.to_par()).sum::<i32>();
            mid(p, 44.0, par_text(d), BODY, Face::Heavy, if d < 0 { hue(CORAL) } else { hue(INK) });
        });
    }
}

fn pars(c: &Ctx) -> Vec<(usize, u32)> {
    let Some(r) = c.round else { return vec![] };
    let h = &c.book.courses[r.plan.course].holes;
    (0..r.plan.holes).map(|i| (r.plan.first + i) % h.len()).map(|i| (i, h[i].par)).collect()
}

pub fn pause(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let Some(r) = c.round else { return };
    p.spawn((t.whole(), BackgroundColor(fade(INK, 0.62)), Solid));
    p.spawn(Node {
        width: percent(100),
        height: percent(100),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        padding: UiRect::axes(px(t.edge), px(14)),
        ..col(14.0)
    })
    .with_children(|p| {
        p.spawn((
            Node {
                min_width: px(620),
                max_width: percent(100),
                max_height: percent(100),
                padding: UiRect::all(px(if t.small { 14.0 } else { 26.0 })),
                border_radius: round(28.0),
                ..col(if t.small { 9.0 } else { 14.0 })
            },
            paper(),
            Solid,
            Enter(Vec2::new(0.0, 50.0), 0.0),
        ))
        .with_children(|p| {
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(20.0) }).with_children(|p| {
                text(p, t, if c.desk.help { "Controls" } else { "Paused" }, TITLE, Face::Slant, hue(INK));
                p.spawn(row(10.0)).with_children(|p| {
                    let (icon, words) = if c.desk.help { (Icon::Left, "Back") } else { (Icon::Lesson, "Controls") };
                    button(p, t, Style::Light, Some(icon), words, Tap::Help);
                    if c.desk.help {
                        button(p, t, Style::Light, None, "Manual", Tap::Manual);
                    }
                    let e = button(p, t, Style::Main, Some(Icon::Play), "Carry on", Tap::Act(Act::Resume));
                    p.commands_mut().entity(e).insert(Begin);
                });
            });
            if c.desk.help {
                scroller(p, "controls", 4.0, |p| controls(p, c));
                return;
            }
            scroller(p, "pause", if t.small { 9.0 } else { 14.0 }, |p| {
                if r.plan.mode == Mode::Stroke {
                    scorecard(p, c, &pars(c), &r.players);
                }
                if r.plan.mode != Mode::Lesson {
                    let rule = r.rule.putting;
                    pick(
                        p,
                        t,
                        &format!("Putting: {}", rule.label().to_lowercase()),
                        &rule.rule(c.me.settings.units),
                        Tap::Rule(-1),
                        Tap::Rule(1),
                    );
                }
            });
            let mut all =
                vec![(Icon::Flag, "Pick up", Tap::Act(Act::PickUp)), (Icon::Home, "Leave the round", Tap::Act(Act::Leave))];
            if c.hud.again {
                all.insert(0, (Icon::Replay, "Hit it again", Tap::Act(Act::Mulligan)));
            }
            if !cfg!(any(target_os = "ios", target_os = "android")) {
                all.push((Icon::Close, "Quit the game", Tap::Quit));
            }
            // Lines of our own: one that breaks by itself is not counted in the height, and the putting rule went under.
            for line in all.chunks(if all.len() > 3 || t.text > 1.05 { 2 } else { 3 }) {
                p.spawn(Node { justify_content: JustifyContent::Center, flex_shrink: 0.0, ..row(10.0) }).with_children(|p| {
                    for (i, label, tap) in line {
                        button(p, t, Style::Light, Some(*i), label, *tap);
                    }
                });
            }
        });
    });
}

fn gain_line(p: &mut Kids, t: &Theme, name: Option<&str>, g: &Gain, (level, have, need): (u32, u64, u64)) {
    p.spawn(row(12.0)).with_children(|p| {
        if let Some(n) = name {
            p.spawn(Node { width: px(if t.small { 90.0 } else { 120.0 } * t.text), min_width: px(0), ..default() })
                .with_children(|p| name_line(p, t, n, SMALL + 1.0, Face::Heavy, hue(INK)));
        }
        chip(p, t, Some(Icon::Bolt), &format!("+{} XP", g.xp), hue(SUN), hue(INK));
        let e = text(p, t, format!("Level {level}"), SMALL + 1.0, Face::Bold, hue(INK));
        p.commands_mut().entity(e).insert(TextLayout::no_wrap());
        bar(p, have as f32 / need.max(1) as f32, 0.0, CORAL, fade(INK, 0.10), 9.0);
    });
}

/// Medals, each in the best metal that was won, rings and challenges of a round.
fn earned(p: &mut Kids, c: &Ctx, x: &Player, group: bool) {
    let (t, g) = (c.t, &x.gain);
    let mut best: Vec<&Unlock> = vec![];
    for u in g.unlocks.iter().rev() {
        match best.iter_mut().find(|b| b.id == u.id) {
            Some(b) => {
                if u.tier > b.tier {
                    *b = u;
                }
            }
            None => best.push(u),
        }
    }
    let rings = ["Swings", "Good strikes", "Active minutes"].into_iter().zip(g.ring_closed).filter(|r| r.1);
    let matched = g.feats.iter().filter(|f| f.kind == Kind::Matched).map(|f| format!("Matched: {}", f.what.name(f.hole)));
    let others: Vec<_> = rings
        .map(|r| format!("Ring closed: {}", r.0.to_lowercase()))
        .chain(g.challenge.as_ref().map(|_| "Challenge done".into()))
        .chain(matched)
        .collect();
    // A small screen has the level at the top already, and shows this in its place.
    let short = t.small && !group;
    if best.is_empty() && others.is_empty() && !short {
        return;
    }
    let (disc, gap) = if group || t.small { (28.0, 6.0) } else { (40.0, 10.0) };
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(6), flex_shrink: 0.0, ..row(gap) }).with_children(|p| {
        if group {
            text(p, t, x.name.clone(), SMALL + 1.0, Face::Heavy, hue(INK));
        }
        if short && g.xp > 0 {
            chip(p, t, Some(Icon::Bolt), &format!("+{} XP", g.xp), hue(SUN), hue(INK));
        }
        for u in best {
            let Some(a) = c.book.awards.iter().find(|a| a.id == u.id) else { continue };
            p.spawn((
                Node {
                    padding: UiRect {
                        left: px(5),
                        right: px(if group {
                            5.0
                        } else if disc < 40.0 {
                            9.0
                        } else {
                            14.0
                        }),
                        top: px(3),
                        bottom: px(3),
                    },
                    border_radius: round(16.0),
                    ..row(5.0)
                },
                BackgroundColor(hue(SAND)),
            ))
            .with_children(|p| {
                let i = c.g.medals.get(&(metric_icon(a.metric), super::progress::metal(a, u.tier))).cloned().unwrap_or_default();
                image(p, i, disc, disc);
                // Several people have a line each: only the medals.
                if !group {
                    text(p, t, a.name.clone(), SMALL, Face::Bold, hue(INK));
                }
            });
        }
        for words in others {
            chip(p, t, Some(Icon::Check), &words, hue(TEAL), Color::WHITE);
        }
    });
}

/// Bests that were set, each with the mark it beat. First marks get a quiet line.
fn marks(p: &mut Kids, c: &Ctx, feats: &[Feat]) {
    let t = c.t;
    let u = c.me.settings.units;
    let first = feats.iter().any(|f| f.kind == Kind::First && f.what == What::HoleScore);
    if first {
        text(p, t, "Your first mark on this hole", SMALL + 1.0, Face::Semi, hue(MUTED));
    }
    let set: Vec<&Feat> = feats.iter().filter(|f| f.kind == Kind::Beat).collect();
    if set.is_empty() {
        return;
    }
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(6), ..row(8.0) }).with_children(|p| {
        for f in set {
            chip(p, t, Some(Icon::Star), &f.line(u), hue(SUN), hue(INK));
        }
    });
}

pub fn hole_over(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let (Some(r), Some(o)) = (c.round, &c.hud.over) else { return };
    let low = if t.small { 12.0 } else { 26.0 };
    p.spawn((
        pinned(Node { right: px(t.edge), top: px(0), bottom: px(0), justify_content: JustifyContent::Center, ..col(0.0) }),
        Enter(Vec2::new(120.0, 0.0), 0.05),
        UiTransform::default(),
    ))
    .with_children(|p| {
        p.spawn((
            Node {
                width: px(if t.small { 400.0 } else { 440.0 }),
                margin: UiRect::vertical(px(low)),
                padding: UiRect::all(px(if t.small { 18.0 } else { 26.0 })),
                border_radius: round(28.0),
                ..col(if t.small { 10.0 } else { 15.0 })
            },
            paper(),
            Solid,
        ))
        .with_children(|p| {
            let d = o.score as i32 - o.par as i32;
            text(p, t, format!("Hole {}  \u{b7}  {}", c.hud.hole, c.hud.hole_name), BODY, Face::Bold, hue(MUTED));
            // In the lesson one putt from nowhere is no hole in one.
            let lesson = r.plan.mode == Mode::Lesson;
            if lesson {
                text(p, t, "Well played!", 52.0, Face::Slant, hue(CORAL));
                text(p, t, "That was all you need. The course is yours.", BODY, Face::Semi, hue(INK_SOFT));
            }
            // In a group everybody has a line of their own below.
            if r.players.len() == 1 && !lesson {
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(12.0) }).with_children(|p| {
                    let ink = if d < 0 { CORAL } else { INK };
                    text(p, t, o.name, if o.name.len() > 11 { 38.0 } else { 52.0 }, Face::Slant, hue(ink));
                    p.spawn((
                        Node {
                            min_width: px(74),
                            height: px(74),
                            justify_content: JustifyContent::Center,
                            border_radius: round(if d < 0 { 37.0 } else { 18.0 }),
                            ..row(0.0)
                        },
                        BackgroundColor(if d < 0 { hue(CORAL) } else { hue(SAND) }),
                    ))
                    .with_children(|p| {
                        text(p, t, o.score.to_string(), 44.0, Face::Slant, if d < 0 { Color::WHITE } else { hue(INK) });
                    });
                });
            }
            if let Some(n) = o.given.filter(|_| r.players.len() == 1) {
                let short = r.rule.short && r.rule.putting.given(0.0).is_none();
                let e = if short {
                    "The short putt was given, for one stroke".into()
                } else {
                    format!(
                        "{n} putt{} added by the rule: {}",
                        if n == 1 { "" } else { "s" },
                        r.rule.putting.label().to_lowercase()
                    )
                };
                text(p, t, e, SMALL + 1.0, Face::Semi, hue(INK_SOFT));
            }
            if r.players.len() > 1 {
                for pl in &r.players {
                    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(10.0) }).with_children(|p| {
                        p.spawn(row(10.0)).with_children(|p| {
                            badge(p, c, &pl.golfer, pl.colour, 48.0);
                            p.spawn(col(0.0)).with_children(|p| {
                                text(p, t, pl.name.clone(), LEAD, Face::Heavy, hue(INK));
                                if let Some(h) = pl.card.holes.last() {
                                    text(p, t, score_name(h.score, h.par), SMALL, Face::Semi, hue(MUTED));
                                }
                            });
                        });
                        p.spawn(row(12.0)).with_children(|p| {
                            score(p, t, pl.card.holes.last(), 42.0);
                            text(p, t, par_text(pl.card.to_par()), LEAD, Face::Heavy, hue(INK));
                        });
                    });
                }
            } else if r.plan.mode == Mode::Stroke {
                let card = &r.players[0].card;
                p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(4), ..row(4.0) }).with_children(|p| {
                    for i in 0..r.plan.holes {
                        score(p, t, card.holes.get(i), if t.small { 30.0 } else { 38.0 });
                    }
                });
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(10.0) }).with_children(|p| {
                    text(
                        p,
                        t,
                        format!("After {} hole{}", card.holes.len(), if card.holes.len() == 1 { "" } else { "s" }),
                        BODY,
                        Face::Semi,
                        hue(MUTED),
                    );
                    text(p, t, format!("{}  ({})", par_text(card.to_par()), card.total()), LEAD, Face::Heavy, hue(INK));
                });
            }
            if r.players.len() == 1 {
                marks(p, c, &o.gain.feats);
            }
            if o.gain.xp > 0 {
                gain_line(p, t, None, &o.gain, r.players[r.turn].level);
            }
            p.spawn(row(10.0)).with_children(|p| {
                button(p, t, Style::Light, Some(Icon::Replay), "Replay", Tap::Act(Act::Replay));
                let last = r.players[0].card.holes.len() >= r.plan.holes;
                let words = match r.plan.mode {
                    Mode::Practice => "Play it again",
                    _ if last => "Finish",
                    _ => "Next hole",
                };
                let n = Node { min_height: px(54), flex_grow: 1.0, justify_content: JustifyContent::Center, ..row(10.0) };
                let e = pad(p, Style::Main, n, Tap::Act(Act::Next), |p| {
                    text(p, t, words, LEAD - 1.0, Face::Bold, Color::WHITE);
                    icon(p, t, Icon::Right, 20.0, Color::WHITE);
                });
                p.commands_mut().entity(e).insert(Begin);
            });
            let more = r.plan.mode != Mode::Practice && r.players[0].card.holes.len() < r.plan.holes;
            if more && c.monitor.kind != SensorKind::Off {
                text(p, t, "The next hole starts by itself.", SMALL, Face::Semi, hue(MUTED));
            }
        });
    });
}

pub fn results(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let Some(r) = c.round else { return };
    let v = if t.small { 14.0 } else { 26.0 };
    shade(p, t, Side::Right, 0.5, 70.0);
    p.spawn(Node { width: percent(100), height: percent(100), padding: UiRect::axes(px(t.edge), px(v)), ..col(12.0) })
        .with_children(|p| {
            top(p, t, "Round over", |p| level_chip(p, c));
            p.spawn(Node {
                flex_grow: 1.0,
                min_height: px(0),
                justify_content: JustifyContent::End,
                align_items: AlignItems::Center,
                ..row(0.0)
            })
            .with_children(|p| {
                let wide = match (t.small, r.plan.holes > 9) {
                    (true, true) => 540.0,
                    (true, _) => 600.0,
                    (_, true) => 880.0,
                    _ => 640.0,
                };
                p.spawn((
                    Node {
                        width: px(wide),
                        max_width: percent(100),
                        max_height: percent(100),
                        padding: UiRect::all(px(if t.small { 14.0 } else { 26.0 })),
                        border_radius: round(28.0),
                        ..col(if t.small { 9.0 } else { 15.0 })
                    },
                    paper(),
                    Solid,
                    Enter(Vec2::new(90.0, 0.0), 0.05),
                ))
                .with_children(|p| {
                    // Best score wins.
                    let best = r.players.iter().map(|x| x.card.total()).min().unwrap_or(0);
                    let first = r.players.iter().find(|x| x.card.total() == best).unwrap_or(&r.players[0]);
                    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(16.0) }).with_children(|p| {
                        p.spawn(row(14.0)).with_children(|p| {
                            badge(p, c, &first.golfer, first.colour, if t.small { 54.0 } else { 74.0 });
                            p.spawn(col(1.0)).with_children(|p| {
                                let head = if r.players.len() > 1 { format!("{} wins", first.name) } else { first.name.clone() };
                                text(p, t, head, if t.small { 26.0 } else { 34.0 }, Face::Slant, hue(INK));
                                text(
                                    p,
                                    t,
                                    format!("{}  \u{b7}  {}", c.book.courses[r.plan.course].name, first.card.putting_label()),
                                    SMALL + 1.0,
                                    Face::Semi,
                                    hue(MUTED),
                                );
                            });
                        });
                        p.spawn(Node { align_items: AlignItems::End, ..col(0.0) }).with_children(|p| {
                            let d = first.card.to_par();
                            text(
                                p,
                                t,
                                par_text(d),
                                if t.small { 40.0 } else { 56.0 },
                                Face::Slant,
                                hue(if d < 0 { CORAL } else { INK }),
                            );
                            text(p, t, format!("{} shots", first.card.total()), SMALL + 1.0, Face::Semi, hue(MUTED));
                        });
                    });
                    scroller(p, "results", if t.small { 9.0 } else { 15.0 }, |p| {
                        let card = &first.card;
                        let card_of = if t.small { halves } else { scorecard };
                        card_of(p, c, &pars(c), &r.players);
                        let group = r.players.len() > 1;
                        // How it was done. In a group nobody would know whose fairways these are.
                        if !group {
                            let h = &card.holes;
                            let share = |n: usize, of: usize| if of == 0 { "\u{2013}".into() } else { format!("{n}/{of}") };
                            let fair: Vec<bool> = h.iter().filter_map(|x| x.fairway).collect();
                            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(10.0) }).with_children(|p| {
                                let cells = [
                                    ("Fairways", share(fair.iter().filter(|x| **x).count(), fair.len())),
                                    ("Greens in time", share(h.iter().filter(|x| x.gir).count(), h.len())),
                                    ("Under par", h.iter().filter(|x| x.to_par() < 0).count().to_string()),
                                    ("Putts", h.iter().map(|x| x.putts).sum::<u32>().to_string()),
                                    ("Penalties", h.iter().map(|x| x.penalties).sum::<u32>().to_string()),
                                ];
                                for (name, v) in cells {
                                    p.spawn(Node { align_items: AlignItems::Center, ..col(0.0) }).with_children(|p| {
                                        text(p, t, v, 25.0, Face::Slant, hue(INK));
                                        text(p, t, name, SMALL, Face::Semi, hue(MUTED));
                                    });
                                }
                            });
                        }
                        // On a phone two beside each other, so that four are seen without scrolling.
                        let pairs = if group && t.small { 2 } else { 1 };
                        let gains: Vec<_> = r.players.iter().filter(|x| x.gain.xp > 0 && (group || !t.small)).collect();
                        for line in gains.chunks(pairs) {
                            p.spawn(row(22.0)).with_children(|p| {
                                for x in line {
                                    p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(0.0) })
                                        .with_children(|p| gain_line(p, t, group.then_some(x.name.as_str()), &x.gain, x.level));
                                }
                            });
                        }
                        for x in r.players.iter().filter(|x| x.gain.feats.iter().any(|f| f.kind == Kind::Beat)) {
                            if group {
                                text(p, t, format!("{}\u{2019}s new bests", x.name), BODY, Face::Heavy, hue(INK));
                            }
                            let set: Vec<Feat> = x.gain.feats.iter().filter(|f| f.kind == Kind::Beat).cloned().collect();
                            marks(p, c, &set);
                        }
                        // Everything that was earned, of everybody.
                        for x in &r.players {
                            earned(p, c, x, group);
                        }
                    });
                    p.spawn(Node { justify_content: JustifyContent::End, ..row(12.0) }).with_children(|p| {
                        button(p, t, Style::Light, Some(Icon::Home), "Home", Tap::Go(crate::app::Screen::Home));
                        let e = button(p, t, Style::Main, Some(Icon::Replay), "Play again", Tap::Again);
                        p.commands_mut().entity(e).insert(Begin);
                    });
                });
            });
        });
}
