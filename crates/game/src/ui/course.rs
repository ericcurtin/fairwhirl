// SPDX-License-Identifier: Apache-2.0
//! Course and options, scorecard, pause, end of a hole and results.

use super::{
    Begin, Ctx, Enter, Scroll, Style, Tap,
    draw::{Icon, metric_icon},
    kit::*,
    menus::{level_chip, margins, note, shade, top},
    players::{badge, name_line},
    rules,
};
use crate::app::{Act, LIGHTS, Mode, Player, Round, Scheme, Screen, Seat, SensorKind};
use crate::play::{
    binds::{Do, REAL, Real, TABLE},
    put::{PARTS, Place, Then},
};
use bevy::prelude::*;
use fairwhirl_content::course::RANGE_AT;
use fairwhirl_core::{
    Surface,
    bests::{Feat, Kind, What},
    games::Sport,
    group::{Count, MOST},
    progress::{Gain, Unlock},
    range::Goal,
    round::{HoleResult, par_text, tees_for},
};

/// Upright: the hole, all holes to choose from, and the round as four large buttons. A press takes the next choice.
fn courses_tall(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let course = &c.book.courses[c.desk.course];
    let hole = &course.holes[c.desk.hole];
    let units = c.me.settings.units;
    let far = c.g.lengths.get(c.desk.hole).map_or(0.0, |l| l[c.me.settings.rule.tees as usize]);
    shade(p, t, Side::Top, 0.5, 60.0);
    p.spawn(Node { width: percent(100), height: percent(100), padding: margins(t), ..col(10.0) }).with_children(|p| {
        top(p, t, &course.name, |p| {
            let e = button(p, t, Style::Main, Some(Icon::Play), "Tee off", Tap::Start);
            p.commands_mut().entity(e).insert(Begin);
            fill(p, e);
        });
        super::menus::sheet(p, t, "courses", 640.0, |p| {
            another(p, c);
            p.spawn(Node { align_items: AlignItems::Stretch, flex_shrink: 0.0, ..row(14.0) }).with_children(|p| {
                // Several people have one door more.
                let h = match t.size.y > super::menus::HIGH {
                    true if c.desk.group() => 196.0,
                    true => 232.0,
                    false => 176.0,
                };
                p.spawn((
                    Node {
                        width: px(h * 0.577),
                        height: px(h),
                        border_radius: round(18.0),
                        overflow: Overflow::clip(),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BackgroundColor(hue(0x4F9A3C)),
                ))
                .with_children(|p| {
                    if let Some(i) = c.g.plans.get(c.desk.hole) {
                        let whole = Node { width: percent(100), height: percent(100), border_radius: round(18.0), ..default() };
                        p.spawn((ImageNode { image: i.clone(), ..default() }, whole));
                    }
                });
                p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(6.0) }).with_children(|p| {
                    text(p, t, format!("{}  {}", c.desk.hole + 1, hole.name), HEAD, Face::Slant, hue(INK));
                    let long =
                        if far > 0.0 { format!("{:.0} {}  \u{b7}  ", units.distance(far), units.short()) } else { String::new() };
                    text(p, t, format!("{long}Par {}", hole.par), BODY, Face::Bold, hue(CORAL));
                    text(p, t, hole.tip.clone(), BODY - 1.0, Face::Regular, hue(INK_SOFT));
                });
            });
            let list = c.desk.list(&course.holes);
            let marked = if c.desk.some() { list.clone() } else { vec![c.desk.hole] };
            let holes = Node { flex_wrap: FlexWrap::Wrap, row_gap: px(6), flex_shrink: 0.0, ..row(6.0) };
            p.spawn(holes).with_children(|p| {
                for i in 0..course.holes.len() {
                    let on = marked.contains(&i);
                    let n = Node {
                        width: percent(15),
                        flex_grow: 1.0,
                        height: px(56),
                        justify_content: JustifyContent::Center,
                        border_radius: round(15.0),
                        ..row(0.0)
                    };
                    pad(p, if on { Style::On } else { Style::Off }, n, Tap::Hole(i), |p| {
                        let ink = if on { Color::WHITE } else { hue(INK) };
                        text(p, t, (i + 1).to_string(), LEAD, Face::Heavy, ink);
                    });
                }
            });
            let practice = c.desk.mode.free();
            p.spawn(Node { align_items: AlignItems::Stretch, flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
                let (name, note) = match c.desk.mode {
                    Mode::Practice => ("Practice", "One hole, again and again."),
                    Mode::Range => ("Range", "All balls from the tee."),
                    _ => ("Stroke play", "Every shot counts."),
                };
                next_one(p, t, name, note, Tap::Mode(1));
                let (name, note) = c.desk.stretch(&course.holes);
                next_one(p, t, &name, &note, Tap::Length(1));
            });
            let rule = c.me.settings.rule_with(c.me.settings.hits_real(c.desk.line.len()));
            p.spawn(Node { align_items: AlignItems::Stretch, flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
                let tees = c.me.settings.rule.tees;
                let long: f64 = c.g.lengths.iter().map(|y| y[tees as usize]).sum();
                let holes = list.iter().copied().filter_map(|i| Some((course.holes[i].par, *c.g.lengths.get(i)?)));
                let reach = c.me.progress.reach().filter(|_| c.monitor.kind != SensorKind::Off && long > 0.0);
                let note = match reach.and_then(|r| tees_for(r, holes)) {
                    Some(best) if best == tees => "They suit your carries.".into(),
                    Some(best) => format!("{} suit you.", best.label()),
                    None if long > 0.0 => format!("{:.0} {}", units.distance(long), units.short()),
                    None => String::new(),
                };
                next_one(p, t, tees.label(), &note, Tap::Tees(1));
                next_one(p, t, rule.putting.label(), "Putting", Tap::Rule(1));
            });
            let e = text(p, t, rule.says(units), SMALL, Face::Regular, hue(MUTED));
            p.commands_mut().entity(e).insert(TextLayout::justify(Justify::Center));
            door(p, t, "Your rules", &super::rules::words(&c.me.settings.house), Tap::Go(Screen::Rules));
            let mine = &c.me.settings.friends;
            if c.desk.group() {
                door(p, t, "Playing together", &super::friends::words(mine, c.desk.line.len()), Tap::Go(Screen::Friends));
            }
            // Who plays.
            let alone = [Seat { who: c.me.id, golfer: c.me.golfer.clone() }];
            let line = if c.desk.line.is_empty() { &alone[..] } else { &c.desk.line };
            if c.desk.mode == Mode::Stroke && line.len() < 3 {
                let (who, note) = c.desk.against(c.me, c.book);
                p.spawn(Node { align_items: AlignItems::Stretch, flex_shrink: 0.0, ..row(0.0) })
                    .with_children(|p| next_one(p, t, &who, &note, Tap::Against(1)));
            }
            let n = Node { padding: UiRect::axes(px(12), px(8)), min_height: px(60), border_radius: round(18.0), ..row(10.0) };
            let n = Node { flex_wrap: FlexWrap::Wrap, row_gap: px(6), flex_shrink: 0.0, ..n };
            pad(p, Style::Off, n, Tap::Go(Screen::Who), |p| {
                let line = &line[..line.len().min(if practice { 1 } else { MOST })];
                for s in line {
                    let Some(o) = c.crew.find(c.me, s.who) else { continue };
                    badge(p, c, &s.golfer, o.colour, 44.0);
                    if line.len() == 1 {
                        p.spawn(Node { min_width: px(0), ..col(0.0) }).with_children(|p| {
                            name_line(p, t, o.called(), BODY, Face::Heavy, hue(INK));
                            let g = format!("as {}", c.book.golfer(&s.golfer).name);
                            name_line(p, t, &g, SMALL, Face::Semi, hue(MUTED));
                        });
                    }
                }
                if line.len() > 1 {
                    text(p, t, format!("{} players", line.len()), BODY, Face::Heavy, hue(INK));
                }
            });
            thanks(p, c);
        });
    });
}

/// Whose open data a course is made from. Their licences ask for it.
fn thanks(p: &mut Kids, c: &Ctx) {
    let Some(from) = c.book.courses[c.desk.course].pack.as_ref().map(|p| &p.thanks).filter(|t| !t.is_empty()) else { return };
    let from: Vec<String> =
        from.iter().map(|w| if w.starts_with("OpenStreetMap") { format!("\u{a9} {w}") } else { w.clone() }).collect();
    let said = format!("Made from open data: {}. Not connected with any golf club.", from.join(", "));
    text(p, c.t, said, SMALL - 2.0, Face::Regular, hue(MUTED));
}

/// The way to the other courses.
fn another(p: &mut Kids, c: &Ctx) {
    if c.others() {
        door(p, c.t, &c.book.courses[c.desk.course].name, "More courses", Tap::Go(Screen::Shelf));
    }
}

/// The way to another page.
pub fn door(p: &mut Kids, t: &Theme, name: &str, note: &str, tap: Tap) {
    let n = Node {
        padding: UiRect::axes(px(14), px(9)),
        min_height: px(if t.tall { 60.0 } else { 0.0 }),
        border_radius: round(16.0),
        flex_shrink: 0.0,
        ..row(10.0)
    };
    pad(p, Style::Off, n, tap, |p| {
        p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(0.0) }).with_children(|p| {
            text(p, t, name, BODY, Face::Heavy, hue(INK));
            text(p, t, note, SMALL, Face::Semi, hue(MUTED));
        });
        icon(p, t, Icon::Right, 19.0, hue(INK));
    });
}

/// A choice as one button: what is chosen, and a word about it.
fn next_one(p: &mut Kids, t: &Theme, value: &str, note: &str, tap: Tap) {
    let n = Node {
        flex_grow: 1.0,
        flex_basis: px(0),
        min_width: px(0),
        min_height: px(66),
        padding: UiRect { left: px(14), right: px(10), top: px(9), bottom: px(9) },
        justify_content: JustifyContent::SpaceBetween,
        border_radius: round(18.0),
        ..row(6.0)
    };
    pad(p, Style::Light, n, tap, |p| {
        p.spawn(Node { flex_shrink: 1.0, min_width: px(0), ..col(1.0) }).with_children(|p| {
            text(p, t, value, BODY, Face::Bold, hue(INK));
            text(p, t, note, SMALL, Face::Regular, hue(MUTED));
        });
        icon(p, t, Icon::Swap, 18.0, hue(MUTED));
    });
}

pub fn courses(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    if t.tall {
        return courses_tall(p, c);
    }
    let course = &c.book.courses[c.desk.course];
    let hole = &course.holes[c.desk.hole];
    let units = c.me.settings.units;
    let list = c.desk.list(&course.holes);
    let marked = if c.desk.some() { list.clone() } else { vec![c.desk.hole] };
    let far = |i: usize| c.g.lengths.get(i).map_or(0.0, |l| l[c.me.settings.rule.tees as usize]);
    shade(p, t, Side::Top, 0.5, 60.0);
    p.spawn(Node { width: percent(100), height: percent(100), padding: margins(t), ..col(14.0) }).with_children(|p| {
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
                p.spawn(Node { flex_grow: 1.0, min_height: px(0), align_items: AlignItems::Stretch, ..row(18.0) }).with_children(
                    |p| {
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
                                    let on = marked.contains(&i);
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
                            thanks(p, c);
                        });
                    },
                );
            });
            // The round.
            let practice = c.desk.mode.free();
            let alone = [Seat { who: c.me.id, golfer: c.me.golfer.clone() }];
            let line = if c.desk.line.is_empty() { &alone[..] } else { &c.desk.line };
            let line = &line[..line.len().min(if practice { 1 } else { MOST })];
            p.spawn((
                Node {
                    width: px(if t.small { 392.0 } else { 420.0 }),
                    height: percent(100),
                    max_height: px((if practice { 516.0 } else { 586.0 } + line.len().min(4) as f32 * 52.0) * t.text.max(1.0)),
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
                    another(p, c);
                    pick(
                        p,
                        t,
                        match c.desk.mode {
                            Mode::Practice => "Practice",
                            Mode::Range => "Practice range",
                            _ => "Stroke play",
                        },
                        match c.desk.mode {
                            Mode::Practice => "One hole, as many times as you like.",
                            Mode::Range => "Every ball from the tee, with a list of your shots.",
                            _ => "Every shot counts.",
                        },
                        Tap::Mode(-1),
                        Tap::Mode(1),
                    );
                    if !practice {
                        let (name, note) = c.desk.stretch(&course.holes);
                        pick(p, t, &name, &note, Tap::Length(-1), Tap::Length(1));
                    }
                    if c.desk.mode == Mode::Stroke && line.len() < 3 {
                        let (who, note) = c.desk.against(c.me, c.book);
                        pick(p, t, &who, &note, Tap::Against(-1), Tap::Against(1));
                    }
                    let rule = c.me.settings.rule_with(c.me.settings.hits_real(c.desk.line.len()));
                    pick(
                        p,
                        t,
                        &format!("Putting: {}", rule.putting.label().to_lowercase()),
                        &rule.says(units),
                        Tap::Rule(-1),
                        Tap::Rule(1),
                    );
                    let tees = c.me.settings.rule.tees;
                    let long: f64 = c.g.lengths.iter().map(|y| y[tees as usize]).sum();
                    let long =
                        if long > 0.0 { format!("{:.0} {}. ", units.distance(long), units.short()) } else { String::new() };
                    let holes = list.iter().copied().filter_map(|i| Some((course.holes[i].par, *c.g.lengths.get(i)?)));
                    // Advice from the player's own measured shots.
                    let reach = c.me.progress.reach().filter(|_| c.monitor.kind != SensorKind::Off && !long.is_empty());
                    let note = match reach.and_then(|r| tees_for(r, holes)) {
                        Some(best) if best == tees => format!("{long}They suit your carries."),
                        Some(best) => format!("{long}{} suit your carries.", best.label()),
                        None => format!("{long}Everyone picks their own."),
                    };
                    pick(p, t, tees.label(), &note, Tap::Tees(-1), Tap::Tees(1));
                    door(p, t, "Your rules", &super::rules::words(&c.me.settings.house), Tap::Go(Screen::Rules));
                    let mine = &c.me.settings.friends;
                    if c.desk.group() {
                        door(p, t, "Playing together", &super::friends::words(mine, c.desk.line.len()), Tap::Go(Screen::Friends));
                    }
                    // With a launch monitor not everybody has to use it.
                    for s in line.iter().filter(|_| line.len() > 1 && c.monitor.kind != SensorKind::Off) {
                        let Some(o) = c.crew.find(c.me, s.who) else { continue };
                        let (how, note) = if o.settings.thumb {
                            ("on the screen", "Swings with a finger, mouse, keys or a controller.")
                        } else {
                            ("real balls", "Hits into the launch monitor.")
                        };
                        pick(p, t, &format!("{}: {how}", o.called()), note, Tap::Thumb(s.who), Tap::Thumb(s.who));
                    }
                    // Who plays.
                    let n =
                        Node { padding: UiRect::axes(px(10), px(9)), border_radius: round(16.0), flex_shrink: 0.0, ..col(8.0) };
                    pad(p, Style::Off, n, Tap::Go(Screen::Who), |p| {
                        if line.len() > 4 {
                            return super::players::pairs(p, c, line);
                        }
                        for s in line {
                            let Some(o) = c.crew.find(c.me, s.who) else { continue };
                            p.spawn(row(11.0)).with_children(|p| {
                                badge(p, c, &s.golfer, o.colour, if line.len() > 2 { 34.0 } else { 44.0 });
                                p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(0.0) }).with_children(
                                    |p| {
                                        name_line(p, t, o.called(), BODY, Face::Heavy, hue(INK));
                                        let g = format!("as {}", c.book.golfer(&s.golfer).name);
                                        name_line(p, t, &g, SMALL, Face::Semi, hue(MUTED));
                                    },
                                );
                            });
                        }
                    });
                });
                if t.small {
                    // Above the button.
                    soft(p, t, 0.0, 74.0);
                }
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
pub fn pick(p: &mut Kids, t: &Theme, value: &str, note: &str, down: Tap, up: Tap) {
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
                width: px(t.touch(44.0)),
                height: px(t.touch(46.0)),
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
pub fn score(p: &mut Kids, t: &Theme, r: Option<&HoleResult>, s: f32) {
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
        Node {
            width: px(s),
            height: px(s),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            border_radius: round(rad),
            ..row(0.0)
        },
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

/// The same with a soft edge where it goes on, for phones.
pub fn soft_scroller(p: &mut Kids, t: &Theme, name: &'static str, gap: f32, fill: impl FnOnce(&mut Kids)) {
    if !t.tall && !t.small {
        return scroller(p, name, gap, fill);
    }
    p.spawn(Node { flex_shrink: 1.0, min_height: px(0), ..col(0.0) }).with_children(|p| {
        scroller(p, name, gap, fill);
        soft(p, t, 0.0, 0.0);
    });
}

/// What does what, for the thing that is used right now: the buttons of a controller, or mouse, touch and keys.
fn controls(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let with = c.me.settings.with;
    let pad = t.foot > 0.0;
    let real = c.round.is_some_and(|r| r.real()) && !pad;
    let line = |p: &mut Kids, cells: [String; 3], face: Face, ink: Color, back: Color| {
        p.spawn((
            Node {
                padding: UiRect::axes(px(12), px(if real { 4 } else { 6 })),
                border_radius: round(12.0),
                flex_shrink: 0.0,
                ..row(14.0)
            },
            BackgroundColor(back),
        ))
        .with_children(|p| {
            // Whoever holds the screen upright has a finger on it.
            let wide = match (pad, t.tall) {
                _ if real && !t.tall => [226.0, 166.0, 0.0],
                (_, true) => [138.0, 206.0, 0.0],
                (true, _) => [270.0, 460.0, 0.0],
                _ => [230.0, 250.0, 250.0],
            };
            for ((s, w), f) in cells.into_iter().zip(wide).zip([Face::Bold, face, face]).filter(|x| x.0.1 > 0.0) {
                let w = if t.small { w * 0.92 } else { w };
                p.spawn(Node { width: px(w * t.text.min(1.2)), ..row(0.0) }).with_children(|p| {
                    text(p, t, s, SMALL + 1.0, f, ink);
                });
            }
        });
    };
    if real {
        let cells = |r: &Real| [r.text.into(), r.key.into(), String::new()];
        // Side by side, so that all of them are there without scrolling.
        p.spawn(Node { align_items: AlignItems::Start, flex_shrink: 0.0, ..row(10.0) }).with_children(|p| {
            let columns = if t.size.x < 900.0 { 1 } else { 2 };
            for half in REAL.chunks(REAL.len().div_ceil(columns)) {
                p.spawn(Node { flex_shrink: 0.0, ..col(4.0) })
                    .with_children(|p| half.iter().for_each(|r| line(p, cells(r), Face::Semi, hue(INK), hue(WHITE))));
            }
        });
        return;
    }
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

/// Widths of the last two columns of a card, usually and upright.
const SUM: [f32; 2] = [50.0, 35.0];
const PAR: [f32; 2] = [44.0, 33.0];

/// Every hole and every player.
pub fn scorecard(p: &mut Kids, c: &Ctx, pars: &[(usize, u32)], players: &[Player]) {
    if c.t.tall {
        return halves(p, c, pars, players);
    }
    nine(p, c, pars, players, 0);
}

/// One half below the other, so that whoever played stands beside it.
fn halves(p: &mut Kids, c: &Ctx, pars: &[(usize, u32)], players: &[Player]) {
    pars.chunks(9).enumerate().for_each(|(i, half)| nine(p, c, half, players, i * 9));
}

/// A line of holes with their scores, from this one of the round on.
fn nine(p: &mut Kids, c: &Ctx, pars: &[(usize, u32)], players: &[Player], from: usize) {
    let t = c.t;
    // Where points count they stand at the end.
    let points = c.round.is_some_and(|r| r.group() && r.plan.friends.count == Count::Points);
    let cell = match (t.tall, pars.len() > 9, t.small) {
        // Nine, the name and both sums go from side to side of an upright phone.
        (true, ..) => 25.5,
        (_, true, true) => 27.0,
        // All 18 and the name fit into the card of the results.
        (_, true, false) => 29.0,
        _ if pars.len() > 4 => 33.0,
        _ => 38.0,
    };
    let name_w = match (t.tall, t.small) {
        // A short round leaves room for the whole name.
        (true, _) => {
            if pars.len() > 4 {
                52.0
            } else {
                190.0
            }
        }
        (_, true) => 104.0,
        _ if pars.len() > 9 => 132.0,
        _ => 146.0,
    };
    let cell = if t.small && players.first().is_some_and(|x| x.card.holes.len() > 9) { 27.0 } else { cell };
    let line = |p: &mut Kids, back: Color, fill: &dyn Fn(&mut Kids)| {
        p.spawn((
            Node {
                padding: UiRect::axes(px(if t.tall { 6.0 } else { 8.0 }), px(5)),
                border_radius: round(12.0),
                flex_shrink: 0.0,
                ..row(if t.tall { 2.0 } else { 3.0 })
            },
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
        mid(p, SUM[t.tall as usize], if t.tall { "Sum" } else { "Total" }.into(), SMALL, Face::Bold, Color::WHITE);
        mid(p, PAR[t.tall as usize], if points { "Pts".into() } else { String::new() }, SMALL, Face::Bold, Color::WHITE);
    });
    line(p, hue(SAND), &|p| {
        left(p, "Par", hue(INK));
        pars.iter().for_each(|(_, v)| mid(p, cell, v.to_string(), SMALL, Face::Semi, hue(INK)));
        mid(p, SUM[t.tall as usize], pars.iter().map(|x| x.1).sum::<u32>().to_string(), SMALL, Face::Bold, hue(INK));
        mid(p, PAR[t.tall as usize], String::new(), SMALL, Face::Bold, hue(INK));
    });
    for pl in players {
        line(p, hue(WHITE), &|p| {
            left(p, &pl.name, hue(INK));
            let part = pl.card.holes.iter().skip(from).take(pars.len());
            for i in from..from + pars.len() {
                score(p, t, pl.card.holes.get(i), cell);
            }
            mid(p, SUM[t.tall as usize], part.clone().map(|h| h.score).sum::<u32>().to_string(), LEAD, Face::Heavy, hue(INK));
            let d = part.clone().map(|h| h.to_par()).sum::<i32>();
            let worth = if points { part.map(|h| h.points()).sum::<u32>().to_string() } else { par_text(d) };
            mid(p, PAR[t.tall as usize], worth, BODY, Face::Heavy, if d < 0 { hue(CORAL) } else { hue(INK) });
        });
    }
}

fn pars(c: &Ctx) -> Vec<(usize, u32)> {
    let Some(r) = c.round else { return vec![] };
    let h = &c.book.course(r.plan.course).holes;
    (0..r.plan.holes).map(|i| r.plan.at(i, h.len())).map(|i| (i, h[i].par)).collect()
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
                min_width: px(if t.tall { 0.0 } else { 620.0 }),
                width: if t.tall { percent(100) } else { auto() },
                max_width: percent(100),
                max_height: percent(100),
                padding: UiRect::all(px(if t.small || t.tall { 14.0 } else { 26.0 })),
                border_radius: round(28.0),
                ..col(if t.small { 9.0 } else { 14.0 })
            },
            paper(),
            Solid,
            Enter(Vec2::new(0.0, 50.0), 0.0),
        ))
        .with_children(|p| {
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(20.0) }).with_children(|p| {
                let size = if t.tall { TITLE / t.text.max(1.0) } else { TITLE };
                text(
                    p,
                    t,
                    match () {
                        _ if c.hud.help => "Controls",
                        _ if c.hud.balls => "Your balls",
                        _ if c.hud.clubs => "Your clubs",
                        _ => "Paused",
                    },
                    size,
                    Face::Slant,
                    hue(INK),
                );
                p.spawn(row(10.0)).with_children(|p| {
                    let (icon, words, tap) = match () {
                        _ if c.hud.help => (Icon::Left, "Back", Tap::Help),
                        _ if c.hud.balls => (Icon::Left, "Back", Tap::Act(Act::Balls)),
                        _ if c.hud.clubs => (Icon::Left, "Back", Tap::Act(Act::Clubs)),
                        _ => (Icon::Lesson, "Controls", Tap::Help),
                    };
                    button(p, t, Style::Light, Some(icon), words, tap);
                    if c.hud.help && !t.tall {
                        button(p, t, Style::Light, None, "Manual", Tap::Manual);
                    }
                    if !t.tall {
                        carry_on(p, t);
                    }
                });
            });
            if c.hud.help {
                soft_scroller(p, t, "controls", 4.0, |p| controls(p, c));
                if t.tall {
                    p.spawn(Node { flex_shrink: 0.0, ..row(10.0) }).with_children(|p| {
                        button(p, t, Style::Light, None, "Manual", Tap::Manual);
                        carry_on(p, t);
                    });
                }
                return;
            }
            if c.hud.balls {
                super::range::balls(p, c, r);
                if t.tall {
                    p.spawn(Node { flex_shrink: 0.0, ..row(0.0) }).with_children(|p| carry_on(p, t));
                }
                return;
            }
            if c.hud.clubs {
                soft_scroller(p, t, "bag", 9.0, |p| super::bag::clubs(p, c, 1000.0, true));
                if t.tall {
                    p.spawn(Node { flex_shrink: 0.0, ..row(0.0) }).with_children(|p| carry_on(p, t));
                }
                return;
            }
            soft_scroller(p, t, "pause", if t.small { 9.0 } else { 14.0 }, |p| {
                if r.plan.mode == Mode::Stroke {
                    scorecard(p, c, &pars(c), &r.players);
                }
                if r.bare() && !t.tall {
                    let how = format!("Line: {}", super::line_words(c.me.settings.line).to_lowercase());
                    let note = "Move it until it runs straight away from your ball.";
                    pick(p, t, &how, note, Tap::Set(super::Opt::Line, -1), Tap::Set(super::Opt::Line, 1));
                }
                if r.plan.mode == Mode::Range {
                    if !r.shots.is_empty() && !r.contest.as_ref().is_some_and(|k| k.sport.is_drill()) {
                        button(p, t, Style::Light, Some(Icon::Chart), "Your balls", Tap::Act(Act::Balls));
                    }
                    button(p, t, Style::Light, Some(Icon::Swing), "Your clubs", Tap::Act(Act::Clubs));
                    let (how, note) = if c.me.settings.stays {
                        ("Camera: stays at the ball", "It only looks after it, and the next ball is ready at once.")
                    } else {
                        ("Camera: goes with the ball", "Until the ball lies still.")
                    };
                    let sport = r.contest.as_ref().map(|c| c.sport);
                    if sport != Some(Sport::Boats) {
                        pick(p, t, how, note, Tap::Set(super::Opt::Stays, -1), Tap::Set(super::Opt::Stays, 1));
                    }
                    if let Some(s) = sport {
                        super::menus::note(p, t, s.note());
                    } else if r.plan.course == RANGE_AT {
                        use super::Opt::{FieldEvery, FieldGoal, FieldLong, FieldShort, FieldTo, FieldWind, Light};
                        let (f, u) = (c.me.settings.field, c.me.settings.units.short());
                        let (goal, note) = match f.goal {
                            Goal::Flag => ("Aim at: flags", "The arrows at the upper left choose one."),
                            Goal::Ring => ("Aim at: a painted ring", "The arrows at the upper left move it."),
                            Goal::Lane => {
                                ("Aim at: a painted fairway", "The arrows at the upper left make it wider or narrower.")
                            }
                        };
                        pick(p, t, goal, note, Tap::Set(FieldGoal, -1), Tap::Set(FieldGoal, 1));
                        places(p, c, r);
                        if f.goal == Goal::Ring {
                            let every = match f.every {
                                0 => "Another distance: when you choose it".into(),
                                1 => "Another distance: after each ball".into(),
                                n => format!("Another distance: after {n} balls"),
                            };
                            pick(p, t, &every, "The ring can move by itself.", Tap::Set(FieldEvery, -1), Tap::Set(FieldEvery, 1));
                            if f.every > 0 {
                                let (short, long) = f.reach();
                                let near = format!("Not nearer than {short} {u}");
                                pick(p, t, &near, "", Tap::Set(FieldShort, -1), Tap::Set(FieldShort, 1));
                                let far = format!("Not farther than {long} {u}");
                                pick(p, t, &far, "", Tap::Set(FieldLong, -1), Tap::Set(FieldLong, 1));
                            }
                        }
                        let light = format!("Light: {}", LIGHTS[f.light % LIGHTS.len()].1.to_lowercase());
                        pick(p, t, &light, "The range is made anew for it.", Tap::Set(Light, -1), Tap::Set(Light, 1));
                        let speed = c.me.settings.units.speed(f.wind as f64);
                        let wind = if f.wind < 0.1 { "Wind: none".into() } else { format!("Wind: {speed}") };
                        pick(p, t, &wind, "Real balls feel it, too.", Tap::Set(FieldWind, -1), Tap::Set(FieldWind, 1));
                        if f.wind >= 0.1 {
                            let to = format!("It blows {}", super::wind_words(f.to));
                            pick(p, t, &to, "Seen from the tee.", Tap::Set(FieldTo, -1), Tap::Set(FieldTo, 1));
                        }
                    }
                } else if r.plan.mode != Mode::Lesson {
                    if c.hud.lets {
                        let next = |by| Tap::Act(Act::Let(by));
                        let who = format!("Plays now: {}", r.players[r.turn].name);
                        pick(p, t, &who, "Whoever is ready may play first.", next(-1), next(1));
                    }
                    if let Some(m) = c.hud.teeing {
                        let side = |by| Tap::Act(Act::Side(by));
                        let much = c.me.settings.units.putt(m.abs() as f64);
                        let at = match m {
                            m if m.abs() < 0.1 => "Ball: in the middle of the tee".into(),
                            m => format!("Ball: {much} to the {} on the tee", if m > 0.0 { "right" } else { "left" }),
                        };
                        pick(p, t, &at, "Between the markers, for another line.", side(-1), side(1));
                    }
                    places(p, c, r);
                    let rule = r.rule();
                    pick(
                        p,
                        t,
                        &format!("Putting: {}", rule.putting.label().to_lowercase()),
                        &rule.says(c.me.settings.units),
                        Tap::Rule(-1),
                        Tap::Rule(1),
                    );
                    if r.plan.house != default() {
                        note(p, t, &format!("Your rules: {}", rules::words(&r.plan.house)));
                    }
                }
            });
            let mut all = if let Some(k) = &r.contest {
                let (another, page) = match super::games::page_of(k.sport) {
                    (_, Screen::Drills) => ("Practice", Screen::Drills),
                    (_, page) => ("Another game", page),
                };
                vec![(Icon::Target, another, Tap::Go(page)), (Icon::Home, "Leave the game", Tap::Act(Act::Leave))]
            } else if r.plan.mode == Mode::Range {
                let tee = if c.desk.hole == 0 { "To the first tee" } else { "To the tee" };
                vec![(Icon::Flag, tee, Tap::Tee), (Icon::Home, "Leave the range", Tap::Act(Act::Leave))]
            } else {
                vec![(Icon::Flag, "Pick up", Tap::Act(Act::PickUp)), (Icon::Home, "Leave the round", Tap::Act(Act::Leave))]
            };
            if c.hud.again {
                all.insert(0, (Icon::Replay, "Hit it again", Tap::Act(Act::Mulligan)));
            }
            if !cfg!(any(target_os = "ios", target_os = "android")) {
                all.push((Icon::Close, "Quit the game", Tap::Quit));
            }
            // Lines of our own: one that breaks by itself is not counted in the height, and the putting rule went under.
            let most = match all.len() > 3 || t.text > 1.05 {
                _ if t.tall => 1 + (t.text < 1.05) as usize,
                true => 2,
                _ => 3,
            };
            for line in all.chunks(most) {
                p.spawn(Node { justify_content: JustifyContent::Center, flex_shrink: 0.0, ..row(10.0) }).with_children(|p| {
                    for (i, label, tap) in line {
                        let e = button(p, t, Style::Light, Some(*i), label, *tap);
                        if t.tall {
                            fill(p, e);
                        }
                    }
                });
            }
            if t.tall {
                p.spawn(Node { flex_shrink: 0.0, ..row(0.0) }).with_children(|p| carry_on(p, t));
            }
        });
    });
}

/// Where ball and flag are, and where the next ball comes from.
fn places(p: &mut Kids, c: &Ctx, r: &Round) {
    if !c.hud.puts {
        return;
    }
    let (t, u, h) = (c.t, c.me.settings.units, c.hud);
    let to = |f: fn(i32) -> Place, by| Tap::Act(Act::Put(f(by)));
    let tee = h.lie == Surface::Tee;
    let far = if h.lie == Surface::Green { u.putt(h.to_pin) } else { format!("{:.0} {}", u.distance(h.to_pin), u.short()) };
    let ball = if tee { format!("Distance: on the tee, {far} from the flag") } else { format!("Distance: {far} from the flag") };
    pick(p, t, &ball, "Or look from above, and put it where the mark is.", to(Place::Far, -1), to(Place::Far, 1));
    if !tee {
        let on = format!("It lies on: {}", h.lie.label().to_lowercase());
        pick(p, t, &on, "At the nearest place that has such ground.", to(Place::On, -1), to(Place::On, 1));
    }
    let at = match (r.put.flag, r.put.part) {
        (Some(_), None) => "where you put it",
        (_, part) => PARTS[part.unwrap_or(0)].0,
    };
    let flag = format!("Flag: {at}");
    pick(p, t, &flag, "On its green, as you see it from the tee.", to(Place::Part, -1), to(Place::Part, 1));
    if r.players.len() == 1 {
        let moved = r.put.ball.is_some() || r.plan.chip;
        let (then, note) = match r.put.then {
            Then::Again if r.chips() => ("a new one", "Somewhere beside the green."),
            Then::Again => ("the same place", "One ball after the other from there."),
            Then::On => ("play on", "From where it stops, until it is in."),
            Then::Chance if moved => ("another place", "By chance, about as far from the flag."),
            Then::Chance if r.plan.course == RANGE_AT => ("another flag", "By chance, from the tee."),
            Then::Chance => ("another place", "By chance, once your ball is not on the tee."),
        };
        pick(p, t, &format!("After each ball: {then}"), note, to(Place::Then, -1), to(Place::Then, 1));
    }
    if r.put.ball.is_some() || r.put.flag.is_some() {
        button(p, t, Style::Light, Some(Icon::Replay), "Ball and flag back", Tap::Act(Act::Put(Place::Back)));
    }
}

fn carry_on(p: &mut Kids, t: &Theme) {
    let e = button(p, t, Style::Main, Some(Icon::Play), "Carry on", Tap::Act(Act::Resume));
    p.commands_mut().entity(e).insert(Begin);
    if t.tall {
        fill(p, e);
    }
}

/// Takes all the width there is in its row.
pub fn fill(p: &mut Kids, e: Entity) {
    p.commands_mut().entity(e).entry::<Node>().and_modify(|mut n| {
        (n.flex_grow, n.padding.left, n.padding.right) = (1.0, px(12), px(12));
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

/// As much of a name as a headline has room for.
pub fn first_name(s: &str) -> &str {
    s.split(' ').next().unwrap_or(s)
}

pub fn hole_over(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let (Some(r), Some(o)) = (c.round, &c.hud.over) else { return };
    let low = if t.small || t.tall { 12.0 } else { 26.0 };
    // On the right, or upright at the bottom with the golfer above it.
    let (place, from) = if t.tall {
        (Node { left: px(t.edge), right: px(t.edge), bottom: px(0), ..col(0.0) }, Vec2::new(0.0, 160.0))
    } else {
        let node = Node { right: px(t.edge), top: px(0), bottom: px(0), justify_content: JustifyContent::Center, ..col(0.0) };
        (node, Vec2::new(120.0, 0.0))
    };
    p.spawn((pinned(place), Enter(from, 0.05), UiTransform::default())).with_children(|p| {
        p.spawn((
            Node {
                width: match (t.tall, t.small) {
                    (true, _) => auto(),
                    (_, true) => px(400),
                    _ => px(440),
                },
                margin: UiRect::vertical(px(low)),
                padding: UiRect::all(px(if t.small || t.tall { 18.0 } else { 26.0 })),
                border_radius: round(28.0),
                ..col(if t.small || t.tall { 10.0 } else { 15.0 })
            },
            paper(),
            Solid,
        ))
        .with_children(|p| {
            let d = o.score as i32 - o.par as i32;
            let mut head = format!("Hole {}  \u{b7}  {}", c.hud.hole, c.hud.hole_name);
            if r.special() && !r.in_teams() && r.players.len() > 4 {
                head += &format!("  \u{b7}  {}", r.plan.friends.count.label());
            }
            text(p, t, head, BODY, Face::Bold, hue(MUTED));
            // In the lesson one putt from nowhere is no hole in one.
            let lesson = r.plan.mode == Mode::Lesson;
            if lesson {
                text(p, t, "Well played!", 52.0, Face::Slant, hue(CORAL));
                text(p, t, "That was all you need. The course is yours.", BODY, Face::Semi, hue(INK_SOFT));
            }
            if let Some(d) = c.hud.duel.filter(|_| r.players.len() == 2) {
                // Who won the hole, and how the match stands.
                let [a, b] = [0, 1].map(|i| r.players[i].last().map_or(0, |h| h.score));
                let head = match a.cmp(&b) {
                    std::cmp::Ordering::Equal => "Halved".into(),
                    o => format!("{} wins it", first_name(&r.players[usize::from(o.is_gt())].name)),
                };
                text(p, t, head, if t.small || t.tall { 36.0 } else { 44.0 }, Face::Slant, hue(if a < b { CORAL } else { INK }));
                let words = match &r.ended {
                    Some(e) => e.words(first_name(&r.players[0].name)),
                    None if r.tied() => "All square. The next hole won wins.".into(),
                    None => d.words(),
                };
                text(p, t, words, LEAD, Face::Heavy, hue(INK));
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
                let short = r.rule().short && r.rule().putting.given(0.0).is_none();
                let e = if short {
                    "The short putt was given, for one stroke".into()
                } else {
                    format!(
                        "{n} putt{} added by the rule: {}",
                        if n == 1 { "" } else { "s" },
                        r.rule().putting.label().to_lowercase()
                    )
                };
                text(p, t, e, SMALL + 1.0, Face::Semi, hue(INK_SOFT));
            }
            if r.players.len() > 1 {
                super::friends::hole(p, c, r);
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
            super::cup::stands(p, c, r);
            if r.players.len() == 1 {
                marks(p, c, &o.gain.feats);
            }
            if o.gain.xp > 0 {
                gain_line(p, t, None, &o.gain, r.players[r.turn].level);
            }
            p.spawn(row(10.0)).with_children(|p| {
                let (last, tied) = (r.done(), r.tied());
                let decided = !last && !tied && r.ended.is_some() && c.hud.duel.is_some();
                if decided {
                    // The rest of the holes is for the card alone.
                    button(p, t, Style::Light, None, "Play on", Tap::Act(Act::Next));
                } else if tied {
                    button(p, t, Style::Light, None, "Halve it", Tap::Act(Act::Enough));
                } else {
                    button(p, t, Style::Light, Some(Icon::Replay), "Replay", Tap::Act(Act::Replay));
                }
                let words = match r.plan.mode {
                    Mode::Practice | Mode::Range => "Play it again",
                    _ if last || decided => "Finish",
                    _ if tied => "Play-off",
                    _ => "Next hole",
                };
                let n =
                    Node { min_height: px(t.touch(54.0)), flex_grow: 1.0, justify_content: JustifyContent::Center, ..row(10.0) };
                let on = if decided { Act::Enough } else { Act::Next };
                let e = pad(p, Style::Main, n, Tap::Act(on), |p| {
                    text(p, t, words, LEAD - 1.0, Face::Bold, Color::WHITE);
                    icon(p, t, Icon::Right, 20.0, Color::WHITE);
                });
                p.commands_mut().entity(e).insert(Begin);
            });
            let more = !r.plan.mode.free() && !r.done();
            if more && c.monitor.kind != SensorKind::Off {
                text(p, t, "The next hole starts by itself.", SMALL, Face::Semi, hue(MUTED));
            }
        });
    });
}

/// The main button after a round: the same again, or the board of the cup.
fn once_more(p: &mut Kids, t: &Theme, r: &Round) -> Entity {
    let e = if r.plan.cup.is_some() {
        button(p, t, Style::Main, Some(Icon::Trophy), "The board", Tap::Go(Screen::Cup))
    } else {
        button(p, t, Style::Main, Some(Icon::Replay), "Play again", Tap::Again)
    };
    p.commands_mut().entity(e).insert(Begin);
    e
}

pub fn results(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let Some(r) = c.round else { return };
    if r.contest.is_some() {
        return super::games::results(p, c, r);
    }
    shade(p, t, Side::Right, 0.5, 70.0);
    p.spawn(Node { width: percent(100), height: percent(100), padding: margins(t), ..col(12.0) }).with_children(|p| {
        top(p, t, "Round over", |p| {
            if t.tall {
                let e = once_more(p, t, r);
                fill(p, e);
            } else {
                level_chip(p, c);
            }
        });
        p.spawn(Node {
            flex_grow: 1.0,
            min_height: px(0),
            // Upright the golfer is above the card.
            justify_content: if t.tall { JustifyContent::Center } else { JustifyContent::End },
            align_items: if t.tall { AlignItems::End } else { AlignItems::Center },
            ..row(0.0)
        })
        .with_children(|p| {
            let wide = match (t.tall, t.small, r.plan.holes > 9) {
                (true, ..) => 620.0,
                (_, true, true) => 540.0,
                (_, true, _) => 600.0,
                (_, _, true) => 880.0,
                _ => 640.0,
            };
            p.spawn((
                Node {
                    width: px(wide),
                    max_width: percent(100),
                    // Upright the winner keeps the upper third, however many play.
                    max_height: percent(if t.tall { 66 } else { 100 }),
                    padding: UiRect::all(px(if t.small || t.tall { 14.0 } else { 26.0 })),
                    border_radius: round(28.0),
                    ..col(if t.small || t.tall { 9.0 } else { 15.0 })
                },
                paper(),
                Solid,
                Enter(Vec2::new(90.0, 0.0), 0.05),
            ))
            .with_children(|p| {
                let first = &r.players[r.winner()];
                let tally = r.tally().filter(|_| r.plan.cup.is_none());
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(16.0) }).with_children(|p| {
                    let rest = |n: Node| Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..n };
                    p.spawn(rest(row(14.0))).with_children(|p| {
                        badge(p, c, &first.golfer, first.colour, if t.small || t.tall { 54.0 } else { 74.0 });
                        p.spawn(rest(col(1.0))).with_children(|p| {
                            let head = match &r.ended {
                                Some(e) if e.duel.up == 0 => "Halved".into(),
                                Some(e) if e.duel.up < 0 => format!("{} wins {}", first_name(&e.name), e.duel.result()),
                                Some(e) => format!("{} wins {}", first_name(&r.players[0].name), e.duel.result()),
                                None => tally.as_ref().map_or(first.name.clone(), |y| super::friends::head(r, y)),
                            };
                            let size = if t.small || t.tall { 26.0 } else { 34.0 };
                            // Upright a long line turns over beside the score.
                            if t.tall {
                                let e = text(p, t, head, size, Face::Slant, hue(INK));
                                p.commands_mut().entity(e).insert(TextLayout::linebreak(LineBreak::WordOrCharacter));
                            } else if r.ended.is_some() {
                                text(p, t, head, size, Face::Slant, hue(INK));
                            } else {
                                name_line(p, t, &head, size, Face::Slant, hue(INK));
                            }
                            text(
                                p,
                                t,
                                format!("{}  \u{b7}  {}", c.book.course(r.plan.course).name, first.card.putting_label()),
                                SMALL + 1.0,
                                Face::Semi,
                                hue(MUTED),
                            );
                        });
                    });
                    p.spawn(Node { align_items: AlignItems::End, flex_shrink: 0.0, ..col(0.0) }).with_children(|p| {
                        let d = first.card.to_par();
                        let special = tally.as_ref().filter(|_| r.special());
                        text(
                            p,
                            t,
                            special.map_or(par_text(d), |y| y.count.short(y.worth[y.side(r.winner())])),
                            if t.small || t.tall { 40.0 } else { 56.0 },
                            Face::Slant,
                            hue(if d < 0 { CORAL } else { INK }),
                        );
                        let words = if r.in_teams() { "best ball".into() } else { format!("{} shots", first.card.total()) };
                        text(p, t, words, SMALL + 1.0, Face::Semi, hue(MUTED));
                    });
                });
                soft_scroller(
                    p,
                    t,
                    "results",
                    if t.small {
                        5.0
                    } else if t.tall {
                        9.0
                    } else {
                        15.0
                    },
                    |p| {
                        let card = &first.card;
                        super::cup::stands(p, c, r);
                        super::friends::table(p, c, r);
                        let card_of = if t.small { halves } else { scorecard };
                        card_of(p, c, &pars(c), &r.players);
                        if r.players.iter().any(|x| !x.extra.is_empty()) {
                            let line = |x: &Player| {
                                let all: Vec<_> = x.extra.iter().map(|h| h.score.to_string()).collect();
                                format!("{} {}", first_name(&x.name), all.join(" "))
                            };
                            let all: Vec<_> = r.players.iter().map(line).collect();
                            text(p, t, format!("Play-off  \u{b7}  {}", all.join("  \u{b7}  ")), BODY, Face::Bold, hue(INK));
                        }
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
                                // Without a par 4 or 5 there was no fairway to hit.
                                for (name, v) in cells.into_iter().skip(fair.is_empty() as usize) {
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
                    },
                );
                if t.tall {
                    return;
                }
                p.spawn(Node { justify_content: JustifyContent::End, ..row(12.0) }).with_children(|p| {
                    button(p, t, Style::Light, Some(Icon::Home), "Home", Tap::Go(Screen::Home));
                    once_more(p, t, r);
                });
            });
        });
    });
}
