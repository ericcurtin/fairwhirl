// SPDX-License-Identifier: Apache-2.0
//! Title, home, golfers, settings and launch monitor.

use super::{Begin, Ctx, Enter, Opt, Scroll, Style, Tap, course::scroller, draw::Icon, kit::*, numbers};
use crate::{
    app::{Colours, MeterSide, Scheme, Screen, SensorKind, SensorView, Short, Updates, today},
    play::kept::Kept,
    sensor, splash,
    turn::{Hold, OPEN},
    update::News,
};
use bevy::prelude::*;
use fairwhirl_content::golfers::{Golfer, MAX_LEVEL};
use fairwhirl_core::{
    Shown, Value,
    progress::weekday,
    round::SHORT_PUTT,
    swing::{Assist, Skill},
    units::Units,
};

/// Whole screen with free edges.
pub fn full(p: &mut Kids, t: &Theme, n: Node, fill: impl FnOnce(&mut Kids)) {
    p.spawn(Node { width: percent(100), height: percent(100), padding: margins(t), ..n }).with_children(fill);
}

/// Free edges of a page. Upright there is a bar at the bottom, see [`top`].
pub fn margins(t: &Theme) -> UiRect {
    let v = match (t.tall, t.small) {
        (true, _) => 12.0,
        (_, true) => 14.0,
        _ => 26.0,
    };
    UiRect { bottom: px(if t.tall { BAR } else { v }), ..UiRect::axes(px(t.edge), px(v)) }
}

/// Height of the bar at the bottom with the space around it.
pub const BAR: f32 = 88.0;

/// Darkens one side of the picture so light text can be read on it.
pub fn shade(p: &mut Kids, t: &Theme, from: Side, a: f32, to: f32) {
    let across = matches!(from, Side::Left | Side::Right);
    let back = matches!(from, Side::Right | Side::Bottom);
    let node = pinned(Node {
        left: if back && across { Val::Auto } else { px(0) },
        right: if back { px(0) } else { Val::Auto },
        top: if back && !across { Val::Auto } else { px(0) },
        bottom: if back && !across { px(0) } else { Val::Auto },
        width: percent(if across { to } else { 100.0 }),
        height: percent(if across { 100.0 } else { to }),
        ..default()
    });
    let dark = t.shades.get(&(from, (a * 100.0).round() as u32)).cloned();
    debug_assert!(dark.is_some(), "{from:?} {a} is not among the shades");
    p.spawn(t.whole()).with_child((node, MaterialNode(dark.unwrap_or_default())));
}

const PHONE: bool = cfg!(any(target_os = "android", target_os = "ios"));

/// Full screen has no frame with a cross, so there is one here.
fn quit(p: &mut Kids, t: &Theme) {
    if !cfg!(any(target_os = "ios", target_os = "android")) {
        knob(p, t, Icon::Close, t.touch(46.0), Tap::Quit);
    }
}

/// Back button, name of the screen and something on the right. Upright only the name is at the top,
/// and the rest in a bar at the bottom, where a thumb gets to.
pub fn top(p: &mut Kids, t: &Theme, name: &str, right: impl FnOnce(&mut Kids)) {
    if t.tall {
        p.spawn((Node { min_height: px(52), flex_shrink: 0.0, ..row(0.0) }, Enter(Vec2::new(0.0, -40.0), 0.0)))
            .with_children(|p| _ = over(p, t, name, TITLE - 4.0, Face::Slant, Color::WHITE));
        let bar = Node { left: px(t.edge), right: px(t.edge), bottom: px(14), ..row(10.0) };
        p.spawn((pinned(bar), ZIndex(1))).with_children(|p| {
            knob(p, t, Icon::Left, 60.0, Tap::Back);
            let rest = Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..row(10.0) };
            p.spawn(Node { justify_content: JustifyContent::End, ..rest }).with_children(right);
        });
        return;
    }
    p.spawn((
        Node {
            width: percent(100),
            justify_content: JustifyContent::SpaceBetween,
            flex_shrink: 0.0,
            min_height: px(56),
            ..row(16.0)
        },
        Enter(Vec2::new(0.0, -40.0), 0.0),
    ))
    .with_children(|p| {
        p.spawn(row(16.0)).with_children(|p| {
            knob(p, t, Icon::Left, 54.0, Tap::Back);
            over(p, t, name, TITLE, Face::Slant, Color::WHITE);
        });
        p.spawn(row(12.0)).with_children(|p| {
            right(p);
            quit(p, t);
        });
    });
}

pub fn loading(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    // Android shows the same blue and the same mark in the same place before, see `splash.rs`. What
    // bars and holes take away is only known a little later, so this goes by the whole screen.
    let side = splash::MARK / t.unit;
    p.spawn((t.whole(), BackgroundColor(hue(splash::BLUE)))).with_children(|p| {
        let half = Node { left: percent(0), width: percent(100), align_items: AlignItems::Center, ..default() };
        p.spawn(pinned(Node {
            top: percent(50),
            margin: UiRect::top(px(-side / 2.0)),
            justify_content: JustifyContent::Center,
            ..half.clone()
        }))
        .with_children(|p| _ = image(p, t.emblem.clone(), side, side));
        p.spawn(pinned(Node {
            top: percent(50),
            margin: UiRect::top(px(side / 2.0 + 8.0)),
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            ..half
        }))
        .with_children(|p| {
            text(p, t, "Fairwhirl", 56.0, Face::Slant, Color::WHITE);
            let e = text(p, t, "Cutting the grass", BODY, Face::Semi, fade(WHITE, 0.75));
            p.commands_mut().entity(e).insert(crate::opening::Note);
            p.spawn((
                Node { width: px(320), height: px(8), border_radius: round(8.0), overflow: Overflow::clip(), ..default() },
                BackgroundColor(fade(WHITE, 0.18)),
            ))
            .with_child((
                crate::opening::Bar,
                Node { height: percent(100), border_radius: round(8.0), ..default() },
                BackgroundColor(hue(SUN)),
            ));
        });
    });
    p.spawn(pinned(Node { right: px(t.edge), top: px(14), ..default() })).with_children(|p| quit(p, t));
}

const NAME: &str = "Fairwhirl";
const WORDS: &str = "Big swings. Real physics. Sea views.";

fn name_size(t: &Theme) -> f32 {
    if t.tall {
        82.0 / t.text.max(1.0)
    } else if t.small {
        78.0
    } else {
        116.0
    }
}

fn words_size(t: &Theme) -> f32 {
    if t.tall { LEAD } else { LEAD + 3.0 }
}

/// Letters that only the title has, so that they are drawn before it comes, a few at a time.
pub fn title_letters(t: &Theme) -> Vec<(TextFont, String)> {
    let name = t.font(Face::Slant, name_size(t));
    let words = t.font(Face::Semi, words_size(t));
    let parts = |s: &str, n: usize| s.chars().collect::<Vec<_>>().chunks(n).map(|c| c.iter().collect()).collect::<Vec<String>>();
    let all = parts(NAME, 3).into_iter().map(|s| (name.clone(), s));
    all.chain(parts(WORDS, 18).into_iter().map(|s| (words.clone(), s))).collect()
}

fn version(p: &mut Kids, c: &Ctx) {
    let next = if let News::Ready(v) | News::Asks(v) = c.news { format!(", {v} is ready") } else { default() };
    over(p, c.t, format!("Version {}{next}", crate::VERSION), SMALL, Face::Semi, fade(WHITE, 0.85));
}

/// Upright: the name in the sky, and the button for the thumb.
fn title_tall(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    shade(p, t, Side::Top, 0.5, 55.0);
    let middle = Node { left: px(t.edge), right: px(t.edge), align_items: AlignItems::Center, ..col(8.0) };
    p.spawn((pinned(Node { top: percent(9), ..middle.clone() }), Enter(Vec2::new(0.0, -60.0), 0.05))).with_children(|p| {
        image(p, t.emblem.clone(), 128.0, 128.0);
        over(p, t, NAME, name_size(t), Face::Slant, Color::WHITE);
        let e = over(p, t, WORDS, words_size(t), Face::Semi, Color::WHITE);
        p.commands_mut().entity(e).insert(TextLayout::justify(Justify::Center));
    });
    p.spawn((pinned(Node { bottom: px(24), row_gap: px(16), ..middle }), Enter(Vec2::new(0.0, 60.0), 0.05))).with_children(|p| {
        let n = Node {
            min_height: px(88),
            width: percent(100),
            max_width: px(460),
            justify_content: JustifyContent::Center,
            border_radius: round(26.0),
            ..row(14.0)
        };
        let e = pad(p, Style::Main, n, Tap::Go(Screen::Home), |p| {
            icon(p, t, Icon::Play, 32.0, Color::WHITE);
            text(p, t, "Play", 34.0, Face::Heavy, Color::WHITE);
        });
        p.commands_mut().entity(e).insert(Begin);
        if c.others() {
            button(p, t, Style::Dark, Some(Icon::Flag), "Courses", Tap::Go(Screen::Shelf));
        }
        p.spawn(row(16.0)).with_children(|p| {
            version(p, c);
            quit(p, t);
        });
    });
}

pub fn title(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    if t.tall {
        return title_tall(p, c);
    }
    shade(p, t, Side::Left, 0.62, 62.0);
    full(p, t, Node { justify_content: JustifyContent::Center, align_items: AlignItems::Start, ..col(14.0) }, |p| {
        p.spawn((
            Node { margin: UiRect::left(px(if t.small { 6.0 } else { 40.0 })), align_items: AlignItems::Start, ..col(10.0) },
            Enter(Vec2::new(-60.0, 0.0), 0.05),
        ))
        .with_children(|p| {
            p.spawn(row(20.0)).with_children(|p| {
                let s = if t.small { 92.0 } else { 128.0 };
                image(p, t.emblem.clone(), s, s);
                over(p, t, NAME, name_size(t), Face::Slant, Color::WHITE);
            });
            over(p, t, WORDS, LEAD + 3.0, Face::Semi, Color::WHITE);
            gap(p, 18.0);
            p.spawn(row(14.0)).with_children(|p| {
                let n = Node {
                    min_height: px(66),
                    min_width: px(230),
                    padding: UiRect::axes(px(30), px(10)),
                    justify_content: JustifyContent::Center,
                    ..row(12.0)
                };
                let e = pad(p, Style::Main, n, Tap::Go(Screen::Home), |p| {
                    icon(p, t, Icon::Play, 28.0, Color::WHITE);
                    text(p, t, "Play", HEAD, Face::Heavy, Color::WHITE);
                });
                p.commands_mut().entity(e).insert(Begin);
                if c.others() {
                    button(p, t, Style::Dark, Some(Icon::Flag), "Courses", Tap::Go(Screen::Shelf));
                }
                if !cfg!(any(target_os = "ios", target_os = "android")) {
                    button(p, t, Style::Dark, None, "Quit", Tap::Quit);
                }
            });
        });
    });
    p.spawn(pinned(Node { right: px(t.edge), bottom: px(14), ..default() })).with_children(|p| {
        version(p, c);
    });
}

pub fn level_chip(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let (level, have, need) = c.me.progress.level_bar();
    p.spawn((
        Node {
            padding: UiRect { left: px(8), right: px(18), top: px(7), bottom: px(7) },
            border_radius: round(24.0),
            ..row(12.0)
        },
        glass(),
    ))
    .with_children(|p| {
        p.spawn((
            Node {
                min_width: px(42),
                height: px(42),
                padding: UiRect::horizontal(px(6)),
                justify_content: JustifyContent::Center,
                border_radius: round(21.0),
                ..row(0.0)
            },
            slope(0xFFD75E, 0xFFB51F),
        ))
        .with_children(|p| {
            text(p, t, level.to_string(), LEAD, Face::Slant, hue(INK));
        });
        p.spawn(Node { width: px(if t.tall { 72.0 } else { 150.0 }), ..col(5.0) }).with_children(|p| {
            text(p, t, format!("Level {level}"), SMALL, Face::Heavy, Color::WHITE);
            p.spawn(row(0.0)).with_children(|p| {
                bar(p, have as f32 / need.max(1) as f32, 0.0, SUN, fade(WHITE, 0.22), 8.0);
            });
        });
        if !t.tall {
            text(p, t, format!("{} XP to go", need.saturating_sub(have)), SMALL, Face::Semi, fade(WHITE, 0.8));
        }
    });
}

/// Who plays now. A press changes it.
fn playing(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let g = c.book.golfer(&c.me.golfer);
    let words = format!("as {}", g.name);
    p.spawn((
        Node {
            padding: UiRect { left: px(8), right: px(if t.tall { 14 } else { 20 }), top: px(7), bottom: px(7) },
            border_radius: round(30.0),
            min_width: px(0),
            min_height: px(t.touch(0.0)),
            ..row(if t.tall { 9.0 } else { 12.0 })
        },
        glass(),
        Press { tap: Tap::Go(Screen::Players), grow: 1.03 },
        UiTransform::default(),
    ))
    .with_children(|p| {
        super::players::badge(p, c, &c.me.golfer, c.me.colour, 44.0);
        if t.tall {
            p.spawn(Node { min_width: px(0), ..col(0.0) }).with_children(|p| {
                super::players::name_line(p, t, c.me.called(), LEAD, Face::Slant, Color::WHITE);
                super::players::name_line(p, t, &g.name, SMALL / t.text.max(1.0), Face::Semi, fade(WHITE, 0.85));
            });
        } else {
            text(p, t, c.me.called(), LEAD, Face::Slant, Color::WHITE);
            text(p, t, words, BODY, Face::Semi, fade(WHITE, 0.8));
        }
    });
}

/// Upright: the player and today above the golfer, everything to press below.
fn home_tall(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    shade(p, t, Side::Top, 0.45, 30.0);
    shade(p, t, Side::Bottom, 0.5, 45.0);
    let doubt = c.me.progress.clubs_in_doubt();
    let page = Node { justify_content: JustifyContent::SpaceBetween, ..col(10.0) };
    p.spawn(Node { width: percent(100), height: percent(100), padding: UiRect::axes(px(t.edge), px(14)), ..page }).with_children(
        |p| {
            p.spawn((Node { flex_shrink: 0.0, ..col(10.0) }, Enter(Vec2::new(0.0, -40.0), 0.0))).with_children(|p| {
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(8.0) }).with_children(|p| {
                    playing(p, c);
                    p.spawn(Node { flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
                        level_chip(p, c);
                        quit(p, t);
                    });
                });
                if doubt {
                    let n = Node { padding: UiRect::all(px(16)), border_radius: round(24.0), ..col(10.0) };
                    p.spawn((n, paper())).with_children(|p| clubs_card(p, t));
                } else if t.size.y > HIGH {
                    today_strip(p, c);
                }
            });
            // Closer on a short screen, or large letters leave the golfer too little.
            let gap = if t.size.y > HIGH { 10.0 } else { 8.0 };
            p.spawn((Node { flex_shrink: 0.0, ..col(gap) }, Enter(Vec2::new(0.0, 60.0), 0.04))).with_children(|p| {
                play_golf(p, c, 88.0);
                ways(p, c, 62.0);
            });
        },
    );
}

/// Units that an upright screen has to be high for what is nice to have but not needed.
pub const HIGH: f32 = 860.0;

/// The rings of the day and the streak in one line. A press has the rest.
fn today_strip(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let (pr, day) = (&c.me.progress, today());
    let (log, g) = (pr.day(day), &pr.goals);
    p.spawn((
        Node {
            padding: UiRect { left: px(8), right: px(16), top: px(7), bottom: px(7) },
            border_radius: round(26.0),
            ..row(14.0)
        },
        paper(),
        Press { tap: Tap::Go(Screen::Progress), grow: 1.02 },
        UiTransform::default(),
    ))
    .with_children(|p| {
        image(p, c.g.ring(log.rings(g), true), 66.0, 66.0);
        let all = [(log.swings, g.swings), (log.good, g.good), (log.minutes(), g.minutes)];
        p.spawn(Node { flex_grow: 1.0, justify_content: JustifyContent::SpaceBetween, ..row(6.0) }).with_children(|p| {
            for (i, (have, goal)) in all.into_iter().enumerate() {
                p.spawn(col(1.0)).with_children(|p| {
                    text(p, t, format!("{have} / {goal}"), BODY + 1.0, Face::Heavy, hue(INK));
                    p.spawn(row(5.0)).with_children(|p| {
                        let n = Node { width: px(9), height: px(9), border_radius: round(5.0), flex_shrink: 0.0, ..default() };
                        p.spawn((n, BackgroundColor(hue([CORAL, SUN, TEAL][i]))));
                        text(p, t, ["Swings", "Good", "Minutes"][i], SMALL, Face::Semi, hue(MUTED));
                    });
                });
            }
        });
        if pr.streak > 0 {
            chip(p, t, Some(Icon::Flame), &pr.streak.to_string(), hue(SUN), hue(INK));
        }
    });
}

/// Somebody new is offered the lesson first, and the round in its place.
fn new(c: &Ctx) -> bool {
    !c.me.taught && c.me.novice()
}

fn play_golf(p: &mut Kids, c: &Ctx, high: f32) {
    let t = c.t;
    if let Some(k) = c.open {
        return carry_on(p, c, k, high);
    }
    let big = Node { min_height: px(high), padding: UiRect::axes(px(24), px(12)), border_radius: round(24.0), ..row(18.0) };
    let (tap, i, title, below) = if new(c) {
        (Tap::Lesson, Icon::Lesson, "Learn", format!("{} short steps", crate::play::lesson::STEPS))
    } else {
        (Tap::Go(Screen::Who), Icon::Flag, "Play golf", c.book.courses[c.desk.course].name.clone())
    };
    let e = pad(p, Style::Main, big, tap, |p| {
        icon(p, t, i, if t.small { 44.0 } else { 56.0 }, Color::WHITE);
        p.spawn(col(2.0)).with_children(|p| {
            text(p, t, title, 34.0, Face::Slant, Color::WHITE);
            text(p, t, below, BODY, Face::Semi, fade(WHITE, 0.92));
        });
    });
    p.commands_mut().entity(e).insert(Begin);
}

/// A round that is not over comes first, and beside it the way out of it.
fn carry_on(p: &mut Kids, c: &Ctx, k: &Kept, high: f32) {
    let t = c.t;
    let sure = c.desk.sure == Some(super::ROUND);
    p.spawn(Node { align_items: AlignItems::Stretch, ..row(if t.small { 8.0 } else { 10.0 }) }).with_children(|p| {
        let node = |x: f32, grow: f32| Node {
            min_height: px(high),
            padding: UiRect::axes(px(x), px(10)),
            border_radius: round(24.0),
            flex_grow: grow,
            ..row(12.0)
        };
        let e = pad(p, Style::Main, node(20.0, 1.0), Tap::CarryOn, |p| {
            if t.tall {
                icon(p, t, Icon::Play, 44.0, Color::WHITE);
            }
            p.spawn(col(2.0)).with_children(|p| {
                for (words, size, face) in [("Carry on".into(), 32.0, Face::Slant), (k.words(), BODY, Face::Semi)] {
                    let e = text(p, t, words, size, face, Color::WHITE);
                    p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                }
            });
        });
        p.commands_mut().entity(e).insert(Begin);
        // The question is shorter: upright nothing moves away under the thumb.
        let least = if t.tall { px(90.0 * t.text.max(1.0)) } else { auto() };
        let n = Node { justify_content: JustifyContent::Center, min_width: least, ..node(12.0, 0.0) };
        pad(p, Style::Light, n, Tap::LeaveIt, |p| {
            let e = text(p, t, if sure { "Sure?" } else { "Leave it" }, BODY, Face::Bold, hue(if sure { CORAL } else { INK }));
            p.commands_mut().entity(e).insert(TextLayout::no_wrap());
        });
    });
}

/// Everything else, two in a row.
fn ways(p: &mut Kids, c: &Ctx, high: f32) {
    let t = c.t;
    let gap = if t.tall { 10.0 } else { 12.0 };
    let small = Node {
        min_height: px(high),
        padding: UiRect::axes(px(if t.tall { 14.0 } else { 18.0 }), px(8)),
        flex_grow: 1.0,
        flex_basis: px(0),
        ..row(12.0)
    };
    let item = |p: &mut Kids, i, s: &str, tap| {
        pad(p, Style::Light, small.clone(), tap, |p| {
            icon(p, t, i, 27.0, hue(INK));
            let e = text(p, t, s, BODY + 1.0, Face::Bold, hue(INK));
            p.commands_mut().entity(e).insert(TextLayout::no_wrap());
        });
    };
    p.spawn(row(gap)).with_children(|p| {
        if new(c) || c.open.is_some() {
            item(p, Icon::Flag, "Play golf", Tap::Go(Screen::Who));
        } else {
            item(p, Icon::Lesson, if c.me.taught { "Lesson" } else { "Learn" }, Tap::Lesson);
        }
        item(p, Icon::Swing, "Practice", Tap::Go(Screen::Drills));
    });
    p.spawn(row(gap)).with_children(|p| {
        item(p, Icon::Target, "Games", Tap::Go(Screen::Games));
        item(p, Icon::Star, "Golfers", Tap::Go(Screen::Golfers));
    });
    // On a short upright screen it waits until the question about the clubs is answered.
    let room = if t.tall { t.size.y > HIGH || !c.me.progress.clubs_in_doubt() } else { !t.small };
    if room {
        super::cup::door(p, c, Node { flex_basis: auto(), ..small.clone() });
    }
    p.spawn(row(gap)).with_children(|p| {
        item(p, Icon::Person, "Players", Tap::Go(Screen::Players));
        item(p, Icon::Chart, "Progress", Tap::Go(Screen::Progress));
    });
    p.spawn(Node { align_items: AlignItems::Stretch, ..row(gap) }).with_children(|p| {
        item(p, Icon::Gear, "Settings", Tap::Go(Screen::Settings));
        // Two short lines are as high as the others.
        pad(p, Style::Light, small.clone(), Tap::Go(Screen::Sensor), |p| {
            let on = c.me.settings.sensor != SensorKind::Off;
            icon(p, t, Icon::Radar, 27.0, hue(if on { t.good() } else { INK }));
            text(p, t, "Launch monitor", if t.tall { BODY } else { SMALL + 1.0 }, Face::Bold, hue(INK));
        });
    });
}

pub fn home(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    if t.tall {
        return home_tall(p, c);
    }
    shade(p, t, Side::Left, 0.55, 45.0);
    shade(p, t, Side::Right, 0.35, 45.0);
    full(p, t, Node { justify_content: JustifyContent::SpaceBetween, ..col(if t.small { 6.0 } else { 12.0 }) }, |p| {
        p.spawn((
            Node { width: percent(100), justify_content: JustifyContent::SpaceBetween, flex_shrink: 0.0, ..row(16.0) },
            Enter(Vec2::new(0.0, -40.0), 0.0),
        ))
        .with_children(|p| {
            p.spawn(row(14.0)).with_children(|p| {
                image(p, t.emblem.clone(), 58.0, 58.0);
                over(p, t, "Fairwhirl", TITLE, Face::Slant, Color::WHITE);
            });
            p.spawn(row(12.0)).with_children(|p| {
                level_chip(p, c);
                quit(p, t);
            });
        });
        p.spawn(Node {
            flex_grow: 1.0,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..row(20.0)
        })
        .with_children(|p| {
            // Ways to play.
            p.spawn((
                Node { width: px(if t.small { 300.0 } else { 340.0 }), ..col(if t.small { 8.0 } else { 12.0 }) },
                Enter(Vec2::new(-80.0, 0.0), 0.04),
            ))
            .with_children(|p| {
                play_golf(p, c, if t.small { 84.0 } else { 112.0 });
                ways(p, c, if t.small { 50.0 } else { 62.0 });
            });
            // Today.
            p.spawn((
                Node {
                    width: px(if t.small { 290.0 } else { 330.0 }),
                    padding: UiRect::all(px(if t.small { 14.0 } else { 20.0 })),
                    border_radius: round(26.0),
                    ..col(if t.small { 9.0 } else { 14.0 })
                },
                paper(),
                Enter(Vec2::new(80.0, 0.0), 0.08),
            ))
            .with_children(|p| if c.me.progress.clubs_in_doubt() { clubs_card(p, t) } else { today_card(p, c) });
        });
        p.spawn((
            Node { width: percent(100), justify_content: JustifyContent::Center, ..row(12.0) },
            Enter(Vec2::new(0.0, 30.0), 0.12),
        ))
        .with_children(|p| {
            // There is no room for another row above.
            if t.small {
                let pad = UiRect::axes(px(18), px(3));
                super::cup::door(p, c, Node { width: px(300), min_height: px(50), padding: pad, flex_shrink: 0.0, ..row(12.0) });
            }
            p.spawn(Node { flex_grow: 1.0, justify_content: JustifyContent::Center, ..row(0.0) })
                .with_children(|p| playing(p, c));
        });
    });
}

pub const RING_NAMES: [&str; 3] = ["Swings", "Good strikes", "Active minutes"];

/// Asked once, of whoever hit real balls with a version that did not know the club.
fn clubs_card(p: &mut Kids, t: &Theme) {
    text(p, t, "Your clubs", HEAD, Face::Slant, hue(INK));
    let why = "Measured shots were kept under the club on the screen, even if you hit another. \
        Clear the numbers for each club? Scores, records and your longest carry stay.";
    text(p, t, why, BODY, Face::Regular, hue(INK));
    button(p, t, Style::Main, None, "Clear them", Tap::Clubs(true));
    button(p, t, Style::Light, None, "Keep them", Tap::Clubs(false));
}

fn today_card(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let pr = &c.me.progress;
    let day = today();
    let log = pr.day(day);
    let g = &pr.goals;
    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(8.0) }).with_children(|p| {
        text(p, t, "Today", HEAD, Face::Slant, hue(INK));
        if pr.streak > 0 {
            chip(
                p,
                t,
                Some(Icon::Flame),
                &format!("{} week{}", pr.streak, if pr.streak == 1 { "" } else { "s" }),
                hue(SUN),
                hue(INK),
            );
        }
    });
    p.spawn(row(16.0)).with_children(|p| {
        let s = if t.small { 96.0 } else { 124.0 };
        image(p, c.g.ring(log.rings(g), true), s, s);
        p.spawn(col(9.0))
            .with_children(|p| ring_list(p, t, [log.swings, log.good, log.minutes()], [g.swings, g.good, g.minutes]));
    });
    // The week.
    let monday = day - weekday(day) as i32;
    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(2.0) }).with_children(|p| {
        for (i, name) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
            let d = monday + i as i32;
            p.spawn(Node { align_items: AlignItems::Center, ..col(3.0) }).with_children(|p| {
                let e = image(p, c.g.ring(if d > day { [0.0; 3] } else { pr.day(d).rings(g) }, false), 32.0, 32.0);
                if d > day {
                    p.commands_mut().entity(e).insert(ImageNode {
                        image: c.g.ring([0.0; 3], false),
                        color: fade(WHITE, 0.55),
                        ..default()
                    });
                }
                text(
                    p,
                    t,
                    *name,
                    SMALL,
                    if d == day { Face::Heavy } else { Face::Semi },
                    if d == day { hue(CORAL) } else { hue(MUTED) },
                );
            });
        }
    });
    if t.small {
        return;
    }
    p.spawn((Node { height: px(1), ..default() }, BackgroundColor(fade(INK, 0.12))));
    text(p, t, "This week", BODY, Face::Heavy, hue(INK));
    for (ch, have, done) in pr.challenge_progress(day) {
        challenge(p, t, &ch.text(), have, ch.goal, done);
    }
}

pub fn ring_list(p: &mut Kids, t: &Theme, have: [u32; 3], goal: [u32; 3]) {
    for i in 0..3 {
        p.spawn(col(0.0)).with_children(|p| {
            p.spawn(row(6.0)).with_children(|p| {
                p.spawn((
                    Node { width: px(10), height: px(10), border_radius: round(5.0), ..default() },
                    BackgroundColor(hue([CORAL, SUN, TEAL][i])),
                ));
                text(p, t, RING_NAMES[i], SMALL, Face::Semi, hue(MUTED));
                if have[i] >= goal[i] {
                    icon(p, t, Icon::Check, 14.0, hue(t.good()));
                }
            });
            text(p, t, format!("{} / {}", have[i], goal[i]), LEAD, Face::Heavy, hue(INK));
        });
    }
}

pub fn challenge(p: &mut Kids, t: &Theme, words: &str, have: f64, goal: f64, done: bool) {
    p.spawn(col(5.0)).with_children(|p| {
        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(8.0) }).with_children(|p| {
            text(p, t, words, SMALL + 1.0, Face::Semi, hue(INK));
            if done {
                icon(p, t, Icon::Check, 17.0, hue(t.good()));
            } else {
                text(p, t, format!("{:.0}/{goal:.0}", have.min(goal)), SMALL, Face::Bold, hue(MUTED));
            }
        });
        p.spawn(row(0.0)).with_children(|p| {
            bar(p, (have / goal.max(1.0)) as f32, 0.0, TEAL, fade(INK, 0.10), 7.0);
        });
    });
}

/// Upright: the golfer above, who it is and what they can do below, and everybody else in a row for the thumb.
fn golfers_tall(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let g = &c.book.golfers[c.desk.golfer];
    let level = c.me.progress.golfer_level(&g.id);
    shade(p, t, Side::Bottom, 0.5, 55.0);
    full(p, t, Node { justify_content: JustifyContent::SpaceBetween, ..col(10.0) }, |p| {
        top(p, t, "Golfers", |p| {
            let mine = c.me.golfer == g.id;
            let e = button(p, t, Style::Main, Some(Icon::Check), if mine { "Keep" } else { "Choose" }, Tap::Take);
            p.commands_mut().entity(e).insert(Begin);
            super::course::fill(p, e);
        });
        // The golfer keeps the upper part, and long words scroll.
        let lower = Node { min_height: px(0), max_height: percent(66), ..col(10.0) };
        p.spawn((lower, Enter(Vec2::new(0.0, 80.0), 0.05))).with_children(|p| {
            let card = Node { min_height: px(0), padding: UiRect::all(px(16)), border_radius: round(26.0), ..col(10.0) };
            p.spawn((card, paper())).with_children(|p| {
                let line = Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Start, ..row(8.0) };
                p.spawn(line).with_children(|p| {
                    p.spawn(col(1.0)).with_children(|p| {
                        text(p, t, g.title.clone(), BODY, Face::Heavy, hue(CORAL));
                        text(p, t, g.name.clone(), 32.0, Face::Slant, hue(INK));
                    });
                    chip(p, t, None, &format!("Level {level}"), hue(SUN), hue(INK));
                });
                super::course::soft_scroller(p, t, "golfer", 8.0, |p| {
                    text(p, t, two_sentences(&g.bio), BODY - 1.0, Face::Regular, hue(INK_SOFT));
                });
                marks(p, t, &g.skill(level), &g.peak);
                outfits(p, c, g);
            });
            // Names while there is room for them. Many golfers take a second line.
            let named = c.book.golfers.len() < 5;
            let line = Node { justify_content: JustifyContent::Center, flex_shrink: 0.0, ..row(if named { 10.0 } else { 8.0 }) };
            p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(8), ..line }).with_children(|p| {
                for (i, g) in c.book.golfers.iter().enumerate() {
                    let on = i == c.desk.golfer;
                    let n = Node {
                        flex_grow: if c.book.golfers.len() < 7 { 1.0 } else { 0.0 },
                        flex_basis: px(if named { 0 } else { 60 }),
                        min_width: px(0),
                        justify_content: if named { JustifyContent::Start } else { JustifyContent::Center },
                        padding: UiRect::axes(px(if named { 7 } else { 4 }), px(6)),
                        border_radius: round(24.0),
                        ..row(8.0)
                    };
                    pad(p, if on { Style::On } else { Style::Light }, n, Tap::Golfer(i), |p| {
                        face(p, c, &g.id, 48.0);
                        if named {
                            let first = g.name.split(' ').next().unwrap_or_default();
                            let ink = if on { Color::WHITE } else { hue(INK) };
                            super::players::name_line(p, t, first, BODY / t.text.max(1.0), Face::Bold, ink);
                        }
                    });
                }
            });
        });
    });
}

/// As much as a phone has room for.
fn two_sentences(s: &str) -> &str {
    s.match_indices(". ").nth(1).map_or(s, |(i, _)| &s[..=i])
}

/// The five numbers of a golfer beside each other.
fn marks(p: &mut Kids, t: &Theme, now: &Skill, peak: &Skill) {
    p.spawn(Node { flex_shrink: 0.0, ..row(6.0) }).with_children(|p| {
        for (name, i, a, b) in skills(now, peak) {
            p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), align_items: AlignItems::Center, ..col(3.0) }).with_children(|p| {
                p.spawn(row(4.0)).with_children(|p| {
                    icon(p, t, i, 17.0, hue(INK));
                    text(p, t, format!("{:.0}", a.max(0.0) * 100.0), LEAD, Face::Heavy, hue(INK));
                });
                p.spawn(Node { width: percent(88), ..row(0.0) })
                    .with_children(|p| _ = bar(p, a.max(0.03), b, TEAL, fade(INK, 0.09), 8.0));
                text(p, t, name, SMALL / t.text.max(1.0), Face::Semi, hue(MUTED));
            });
        }
    });
}

pub fn golfers(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    if t.tall {
        return golfers_tall(p, c);
    }
    let g = &c.book.golfers[c.desk.golfer];
    shade(p, t, Side::Right, 0.55, 60.0);
    full(p, t, Node { justify_content: JustifyContent::SpaceBetween, ..col(if t.small { 6.0 } else { 10.0 }) }, |p| {
        top(p, t, "Golfers", |p| level_chip(p, c));
        let place = Node { min_height: px(0), justify_content: JustifyContent::End, align_items: AlignItems::Center, ..row(0.0) };
        p.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, ..place }).with_children(|p| {
            let wide = if t.small { 490.0 } else { 570.0 };
            p.spawn((
                Node {
                    width: px(wide),
                    max_height: percent(100),
                    padding: UiRect::axes(px(if t.small { 14.0 } else { 26.0 }), px(if t.small { 14.0 } else { 20.0 })),
                    border_radius: round(28.0),
                    ..col(if t.small { 6.0 } else { 11.0 })
                },
                paper(),
                Enter(Vec2::new(90.0, 0.0), 0.05),
            ))
            .with_children(|p| {
                let level = c.me.progress.golfer_level(&g.id);
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Start, ..row(8.0) })
                    .with_children(|p| {
                        p.spawn(col(1.0)).with_children(|p| {
                            text(p, t, g.title.clone(), BODY, Face::Heavy, hue(CORAL));
                            // A long name stays on one line, the words below need the room.
                            let size = if !t.small {
                                40.0
                            } else if g.name.chars().count() > 18 {
                                25.0
                            } else {
                                28.0
                            };
                            text(p, t, g.name.clone(), size, Face::Slant, hue(INK));
                            if !t.small {
                                text(p, t, format!("From {}", g.home), SMALL + 1.0, Face::Semi, hue(MUTED));
                            }
                        });
                        chip(p, t, None, &format!("Level {level} of {MAX_LEVEL}"), hue(SUN), hue(INK));
                    });
                // A phone has room for two sentences.
                let (bio, size) = if t.small { (two_sentences(&g.bio), SMALL) } else { (g.bio.as_str(), BODY) };
                // With large letters the words scroll, and the buttons stay.
                scroller(p, "golfer", if t.small { 6.0 } else { 11.0 }, |p| {
                    text(p, t, bio, size, Face::Regular, hue(INK_SOFT));
                    if !t.small {
                        text(p, t, g.story.clone(), BODY, Face::Regular, hue(MUTED));
                    }
                });
                stats(p, t, &g.skill(level), &g.peak);
                if !t.small {
                    outfits(p, c, g);
                }
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(12.0) }).with_children(|p| {
                    // On a phone the clothes take the place of the favourite club.
                    if t.small && !g.outfits.is_empty() {
                        outfits(p, c, g);
                    } else {
                        p.spawn(row(10.0)).with_children(|p| {
                            icon(p, t, Icon::Heart, 20.0, hue(CORAL));
                            text(p, t, format!("Favourite: {}", g.favourite.name()), BODY, Face::Semi, hue(INK));
                        });
                    }
                    let mine = c.me.golfer == g.id;
                    let e = button(p, t, Style::Main, Some(Icon::Check), if mine { "Keep" } else { "Choose" }, Tap::Take);
                    p.commands_mut().entity(e).insert(Begin);
                });
            });
        });
        p.spawn((
            Node { justify_content: JustifyContent::Center, flex_shrink: 0.0, ..row(14.0) },
            Enter(Vec2::new(0.0, 60.0), 0.08),
        ))
        .with_children(|p| {
            for (i, g) in c.book.golfers.iter().enumerate() {
                let on = i == c.desk.golfer;
                // Names while there is room for them.
                let named = c.book.golfers.len() < 6;
                let n = Node {
                    padding: UiRect { left: px(6), right: px(if named { 20 } else { 6 }), top: px(6), bottom: px(6) },
                    border_radius: round(36.0),
                    ..row(12.0)
                };
                pad(p, if on { Style::On } else { Style::Light }, n, Tap::Golfer(i), |p| {
                    face(p, c, &g.id, if t.small { 36.0 } else { 58.0 });
                    if named {
                        text(p, t, g.name.clone(), BODY, Face::Bold, if on { Color::WHITE } else { hue(INK) });
                    }
                });
            }
        });
    });
}

/// What to wear: one press each.
fn outfits(p: &mut Kids, c: &Ctx, g: &Golfer) {
    if g.outfits.is_empty() {
        return;
    }
    let (t, worn) = (c.t, c.me.settings.worn(g));
    p.spawn(row(8.0)).with_children(|p| {
        for (i, o) in g.outfits.iter().enumerate() {
            let on = o.model == worn;
            let n = Node {
                padding: UiRect { left: px(8), right: px(if on || !t.small { 13 } else { 8 }), top: px(6), bottom: px(6) },
                border_radius: round(20.0),
                min_height: if t.tall { px(60) } else { auto() },
                flex_grow: t.tall as u8 as f32,
                justify_content: if t.tall { JustifyContent::Center } else { JustifyContent::Start },
                ..row(7.0)
            };
            pad(p, if on { Style::On } else { Style::Light }, n, Tap::Outfit(i as u8), |p| {
                let (r, g, b) = o.colour;
                p.spawn((
                    Node { width: px(16), height: px(16), border_radius: round(8.0), border: UiRect::all(px(2)), ..default() },
                    BackgroundColor(Color::srgb_u8(r, g, b)),
                    BorderColor::all(Color::WHITE),
                ));
                // On a phone only the one being worn is named.
                if on || !t.small {
                    text(p, t, o.name.clone(), SMALL + 1.0, Face::Bold, if on { Color::WHITE } else { hue(INK) });
                }
            });
        }
    });
}

/// Round portrait.
pub fn face(p: &mut Kids, c: &Ctx, id: &str, s: f32) {
    let (r, g, b) = c.book.golfers.iter().find(|g| g.id == id).map_or((90, 170, 230), |g| g.colour);
    let base = Color::srgb_u8(r, g, b);
    p.spawn((
        Node { width: px(s), height: px(s), border_radius: round(s), overflow: Overflow::clip(), flex_shrink: 0.0, ..default() },
        BackgroundGradient(vec![Gradient::Linear(LinearGradient::new(
            LinearGradient::TO_BOTTOM,
            vec![ColorStop::from(base.mix(&Color::WHITE, 0.6)), ColorStop::from(base)],
        ))]),
    ))
    .with_children(|p| {
        let worn = c.book.golfers.iter().find(|g| g.id == id).map_or(id, |g| c.me.settings.worn(g));
        if let Some(i) = c.g.faces.get(worn).or(c.g.faces.get(id)) {
            p.spawn((
                ImageNode { image: i.clone(), ..default() },
                Node { width: px(s), height: px(s), border_radius: round(s), ..default() },
            ));
        }
    });
}

type Mark = (&'static str, Icon, f32, f32);

fn skills(now: &Skill, peak: &Skill) -> [Mark; 5] {
    let power = |s: f64| ((s - 0.80) / 0.40) as f32;
    [
        ("Power", Icon::Bolt, power(now.strength), power(peak.strength)),
        ("Accuracy", Icon::Target, now.control as f32, peak.control as f32),
        ("Spin", Icon::Replay, now.spin as f32, peak.spin as f32),
        ("Recovery", Icon::Wedge, now.recovery as f32, peak.recovery as f32),
        ("Putting", Icon::Putter, now.putting as f32, peak.putting as f32),
    ]
}

fn stats(p: &mut Kids, t: &Theme, now: &Skill, peak: &Skill) {
    p.spawn(col(if t.small { 3.0 } else { 9.0 })).with_children(|p| {
        for (name, i, a, b) in skills(now, peak) {
            p.spawn(row(10.0)).with_children(|p| {
                icon(p, t, i, 19.0, hue(INK));
                p.spawn(Node { width: px(88.0 * t.text), ..default() }).with_children(|p| {
                    text(p, t, name, SMALL + 1.0, Face::Bold, hue(INK));
                });
                bar(p, a.max(0.03), b, TEAL, fade(INK, 0.09), 11.0);
                p.spawn(Node { width: px(34.0 * t.text), justify_content: JustifyContent::End, ..row(0.0) }).with_children(|p| {
                    text(p, t, format!("{:.0}", a.max(0.0) * 100.0), SMALL + 1.0, Face::Heavy, hue(INK));
                });
            });
        }
    });
}

/// Tabs across the top.
pub fn tabs(p: &mut Kids, t: &Theme, now: u8, names: &[&str]) {
    // Upright they share the bar at the bottom.
    let (whole, one) = if t.tall {
        let part = Node {
            flex_grow: 1.0,
            min_height: px(60),
            min_width: px(60),
            padding: UiRect::axes(px(3), px(8)),
            justify_content: JustifyContent::Center,
            border_radius: round(16.0),
            ..row(0.0)
        };
        (Node { border_radius: round(18.0), flex_grow: 1.0, ..row(0.0) }, part)
    } else {
        let part =
            Node { padding: UiRect::axes(px(if t.small { 14.0 } else { 20.0 }), px(10)), border_radius: round(15.0), ..row(0.0) };
        (Node { padding: UiRect::all(px(5)), border_radius: round(20.0), flex_shrink: 0.0, ..row(5.0) }, part)
    };
    let size = if t.tall { (SMALL + 1.0) / t.text.max(1.0) } else { BODY };
    p.spawn((whole, glass(), Tabs(now, names.len() as u8), Enter(Vec2::new(0.0, if t.tall { 40.0 } else { -40.0 }), 0.03)))
        .with_children(|p| {
            for (i, s) in names.iter().enumerate() {
                let on = i as u8 == now;
                let e = p
                    .spawn((
                        one.clone(),
                        BackgroundColor(if on { hue(WHITE) } else { Color::NONE }),
                        Press { tap: Tap::Tab(i as u8), grow: 1.0 },
                        UiTransform::default(),
                    ))
                    .with_children(|p| {
                        text(p, t, *s, size, Face::Bold, if on { hue(INK) } else { Color::WHITE });
                    })
                    .id();
                if on {
                    p.commands_mut().entity(e).insert(Begin);
                }
            }
        });
}

/// A panel with a list that scrolls.
pub fn sheet(p: &mut Kids, t: &Theme, name: &'static str, wide: f32, fill: impl FnOnce(&mut Kids)) {
    p.spawn((
        Node {
            width: px(wide),
            max_width: percent(100),
            flex_shrink: 1.0,
            min_height: px(0),
            padding: UiRect::all(px(8)),
            border_radius: round(26.0),
            overflow: Overflow::clip(),
            align_self: AlignSelf::Center,
            ..col(0.0)
        },
        paper(),
        Solid,
        Enter(Vec2::new(0.0, 70.0), 0.05),
    ))
    .with_children(|p| {
        let v = if t.small { 10.0 } else { 14.0 };
        p.spawn((
            Node {
                flex_shrink: 1.0,
                min_height: px(0),
                overflow: Overflow::scroll_y(),
                padding: UiRect::axes(px(v), px(v)),
                ..col(9.0)
            },
            Scroll(name),
            ScrollPosition::default(),
        ))
        .with_children(fill);
        if t.tall {
            soft(p, t, 26.0, 0.0);
        }
    });
}

pub fn section(p: &mut Kids, t: &Theme, s: &str) {
    p.spawn(Node { margin: UiRect { left: px(6), top: px(8), ..default() }, flex_shrink: 0.0, ..default() }).with_children(|p| {
        text(p, t, s, LEAD, Face::Slant, hue(INK));
    });
}

pub fn note(p: &mut Kids, t: &Theme, s: &str) {
    p.spawn(Node { margin: UiRect::left(px(6)), flex_shrink: 0.0, ..default() }).with_children(|p| {
        text(p, t, s, SMALL + 1.0, Face::Semi, hue(MUTED));
    });
}

pub fn yes(b: bool) -> &'static str {
    if b { "On" } else { "Off" }
}
fn share(v: f32) -> String {
    if v < 0.05 { "Off".into() } else { format!("{:.0}%", v * 100.0) }
}

pub fn settings(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let s = &c.me.settings;
    shade(p, t, Side::Top, 0.5, 60.0);
    full(p, t, Node { ..col(14.0) }, |p| {
        top(p, t, "Settings", |p| tabs(p, t, c.desk.tab, &["Play", "Picture", "Sound", "Comfort", "Goals"]));
        sheet(p, t, "settings", 860.0, |p| {
            let mut one = |label: &str, note: &str, value: &str, o: Opt| {
                stepper(p, t, label, note, value, Tap::Set(o, -1), Tap::Set(o, 1));
            };
            match c.desk.tab {
                0 => {
                    if c.crew.list(c.me).len() > 1 {
                        note(p, t, &format!("Swing help, units, hand and putting are {}'s own.", c.me.called()));
                    }
                    let mut one = |label: &str, note: &str, value: &str, o: Opt| {
                        stepper(p, t, label, note, value, Tap::Set(o, -1), Tap::Set(o, 1));
                    };
                    let help = match s.assist {
                        Assist::Relaxed => ("Relaxed", "Small mistakes are forgiven."),
                        Assist::Standard => ("Standard", "A crooked swing misses twice as far as with Relaxed."),
                        Assist::Expert => ("Expert", "Every degree counts: almost four times as far as with Relaxed."),
                        Assist::Bare => ("No help", "As with Expert, and no caddie, no marks and no slope."),
                    };
                    one("Swing help", help.1, help.0, Opt::Assist);
                    one("Units", "", if s.units == Units::Yards { "Yards, mph" } else { "Metres, m/s" }, Opt::Units);
                    one("Hand", "Which way your golfer stands.", if s.left_handed { "Left" } else { "Right" }, Opt::Hand);
                    one(
                        "Full swing length",
                        &format!(
                            "How far to pull for 100%, as a share of the screen {}.",
                            if t.tall { "width" } else { "height" }
                        ),
                        &format!("{:.0}%", s.reach * 100.0),
                        Opt::Reach,
                    );
                    let (way, how) = match s.with {
                        Scheme::Left => ("Left stick", "On a controller. The right one shapes the shot."),
                        Scheme::Right => ("Right stick", "On a controller. The left one aims."),
                        Scheme::Clicks => ("Three clicks", "Start, power, strike. Mouse, touch and controller."),
                    };
                    one("Swing with", how, way, Opt::Scheme);
                    let (side, which) = match s.meter {
                        MeterSide::Hand => ("Beside the ball", "On the free side of the golfer."),
                        MeterSide::Left => ("Left", "Your finger may go down anywhere."),
                        MeterSide::Right => ("Right", "Your finger may go down anywhere."),
                    };
                    one("Swing meter", which, side, Opt::Meter);
                    let rule = s.rule_with(s.hits_real(c.desk.line.len()));
                    stepper(p, t, "Putting", &rule.says(s.units), rule.putting.label(), Tap::Rule(-1), Tap::Rule(1));
                    let short = match s.short {
                        Short::Off => "Off",
                        Short::Screen => "On",
                        Short::Always => "On, real clubs too",
                    };
                    let how = format!("Inside {}, for one stroke. Records count the same.", s.units.putt(SHORT_PUTT));
                    stepper(p, t, "Short putts given", &how, short, Tap::Set(Opt::Short, -1), Tap::Set(Opt::Short, 1));
                    if s.sensor != SensorKind::Off {
                        stepper(p, t, "Shot tips", TIPS, yes(s.tips), Tap::Set(Opt::Tips, -1), Tap::Set(Opt::Tips, 1));
                        super::games::help(p, c);
                    }
                }
                1 => {
                    one(
                        "Quality",
                        &format!("Automatic measures your {} and picks one.", if PHONE { "phone" } else { "computer" }),
                        s.quality.map_or("Automatic", |q| q.label()),
                        Opt::Quality,
                    );
                    if OPEN && (PHONE || t.turns) {
                        let (word, how) = match s.hold {
                            Hold::Auto => ("Automatic", crate::turn::AUTO),
                            Hold::Upright => ("Upright", "Always, for one hand."),
                            Hold::Sideways => ("Sideways", "Always. Turn it to either side."),
                            Hold::Free => ("As you hold it", "Turns with the phone."),
                        };
                        one("Screen", how, word, Opt::Hold);
                    }
                    // A phone has one screen, always full, that keeps its own beat.
                    if !PHONE {
                        one("Full screen", if t.foot > 0.0 { "" } else { crate::display::KEYS }, yes(!s.windowed), Opt::Window);
                        one("Wait for the screen", "Stops tearing. Off gives the shortest delay.", yes(s.vsync), Opt::Vsync);
                        one(
                            "Handheld",
                            "Small picture, 30 frames a second and little memory. From the next start on.",
                            yes(s.handheld),
                            Opt::Handheld,
                        );
                    }
                }
                2 => {
                    one("Music", "", &share(s.music), Opt::Music);
                    one("Effects", "", &share(s.effects), Opt::Effects);
                    one("Sea, wind and crowd", "", &share(s.ambience), Opt::Ambience);
                    one("Controller rumble", "", yes(s.rumble), Opt::Rumble);
                }
                3 => {
                    one("Text size", "", &format!("{:.0}%", s.text * 100.0), Opt::Text);
                    one("Less motion", "No flyovers, shaking or sliding panels.", yes(s.calm), Opt::Calm);
                    one("Shot effects", "How crazy it gets when you hit a good one.", s.wild.label(), Opt::Wild);
                    one(
                        "Colours",
                        "Blue and orange in place of green and red.",
                        if s.colours == Colours::Safe { "Colour-blind safe" } else { "Standard" },
                        Opt::Colours,
                    );
                    let mode = match s.updates {
                        Updates::Automatic => "Automatic",
                        Updates::Ask => "Ask me",
                        Updates::Off => "Off",
                    };
                    one("Updates", &c.news.line(s.updates), mode, Opt::Updates);
                    if cfg!(target_os = "android") {
                        one("Only on Wi-Fi", "For new versions.", yes(s.wifi_only), Opt::Wifi);
                    }
                    if let Some(b) = c.news.button() {
                        button(p, t, Style::Light, None, b, Tap::Update);
                    }
                }
                _ => {
                    let g = &c.me.progress.goals;
                    one("Swings a day", "", &g.swings.to_string(), Opt::Goal(0));
                    one("Good strikes a day", "", &g.good.to_string(), Opt::Goal(1));
                    one("Active minutes a day", "", &g.minutes.to_string(), Opt::Goal(2));
                }
            }
        });
    });
}

pub fn kind_name(k: SensorKind) -> &'static str {
    match k {
        SensorKind::Off => "None",
        SensorKind::Simulated => "Simulated monitor",
        k => sensor::source(k, 0, false).map_or("", |s| s.name()),
    }
}

const KINDS: [(SensorKind, &str); 7] = [
    (SensorKind::Off, "Mouse, touch, keyboard or controller"),
    (SensorKind::R10, "Straight over Bluetooth. Pair it with this computer first."),
    (SensorKind::OpenConnect, "Any monitor with a program for Open Connect v1."),
    (SensorKind::FlightScope, "Join the monitor's own Wi-Fi first."),
    (SensorKind::SquareOmni, "Over Bluetooth. Do not pair it."),
    (SensorKind::ExPutt, "Putting mat on your Wi-Fi."),
    (SensorKind::Simulated, "Made-up shots, to try things out."),
];

const TIPS: &str = "One thing to try after a real shot that did not go well.";

/// How the monitor is doing.
fn link(p: &mut Kids, c: &Ctx) {
    let (t, s, st) = (c.t, &c.me.settings, &c.monitor.status);
    p.spawn((
        Node { padding: UiRect::axes(px(18), px(14)), border_radius: round(18.0), flex_shrink: 0.0, ..row(14.0) },
        slope(0x2A3E66, INK),
    ))
    .with_children(|p| {
        p.spawn((
            Node { width: px(20), height: px(20), border_radius: round(10.0), flex_shrink: 0.0, ..default() },
            BackgroundColor(hue(super::hud::state_ink(t, st.state))),
        ));
        p.spawn(Node { flex_shrink: 1.0, flex_grow: 1.0, flex_basis: px(0), ..col(2.0) }).with_children(|p| {
            let word = if s.sensor == SensorKind::Off { "Playing on screen".into() } else { format!("{:?}", st.state) };
            text(p, t, word, LEAD, Face::Heavy, Color::WHITE);
            let line = if s.sensor == SensorKind::Off {
                "Pick a monitor to play with your real clubs.".into()
            } else {
                st.message.clone()
            };
            text(p, t, line, SMALL + 1.0, Face::Regular, fade(WHITE, 0.85));
            if let Some(h) = &st.hint {
                text(p, t, h.to_string(), SMALL + 1.0, Face::Semi, hue(SUN));
            }
        });
        if let Some(b) = st.battery {
            chip(p, t, Some(Icon::Bolt), &format!("{b}%"), fade(WHITE, 0.18), Color::WHITE);
        }
    });
}

pub fn sensor(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let s = &c.me.settings;
    let m = c.monitor;
    shade(p, t, Side::Top, 0.5, 60.0);
    full(p, t, Node { ..col(14.0) }, |p| {
        top(p, t, "Launch monitor", |_| {});
        // Upright all of it is one list, with the state at the top.
        let sides = Node { justify_content: JustifyContent::Center, align_items: AlignItems::Start, ..row(16.0) };
        let whole = |p: &mut Kids, fill: &mut dyn FnMut(&mut Kids)| {
            if t.tall {
                sheet(p, t, "monitor", 640.0, |p| fill(p));
            } else {
                p.spawn(Node { flex_grow: 1.0, min_height: px(0), ..sides }).with_children(|p| fill(p));
            }
        };
        whole(p, &mut |p| {
            if t.tall {
                link(p, c);
            }
            // Which one.
            let node = |w: f32| Node {
                width: if t.tall { percent(100) } else { px(w) },
                min_height: px(0),
                max_height: if t.tall { auto() } else { percent(100) },
                flex_shrink: if t.tall { 0.0 } else { 1.0 },
                padding: UiRect::all(px(8)),
                border_radius: round(26.0),
                overflow: Overflow::clip(),
                ..col(0.0)
            };
            let list = Node {
                flex_shrink: 1.0,
                min_height: px(0),
                overflow: if t.tall { Overflow::DEFAULT } else { Overflow::scroll_y() },
                padding: UiRect::all(px(12)),
                ..col(8.0)
            };
            p.spawn((node(if t.small { 400.0 } else { 470.0 }), paper(), Solid, Enter(Vec2::new(-80.0, 0.0), 0.04)))
                .with_children(|p| {
                    let mut kinds = p.spawn(list.clone());
                    if !t.tall {
                        kinds.insert((Scroll("kinds"), ScrollPosition::default()));
                    }
                    kinds.with_children(|p| {
                        for (k, note) in KINDS {
                            let on = s.sensor == k;
                            let can = sensor::source(k, 0, false).is_none_or(|x| x.supported());
                            let n = Node {
                                padding: UiRect::axes(px(16), px(10)),
                                min_height: px(58),
                                justify_content: JustifyContent::SpaceBetween,
                                flex_shrink: 0.0,
                                ..row(12.0)
                            };
                            let ink = if on { hue(WHITE) } else { hue(INK) };
                            let e = pad(p, if on { Style::On } else { Style::Off }, n, Tap::Sensor(k), |p| {
                                p.spawn(Node { flex_shrink: 1.0, ..col(1.0) }).with_children(|p| {
                                    text(p, t, kind_name(k), BODY, Face::Bold, ink);
                                    let note = if can { note } else { "Not on this device yet. Use Open Connect." };
                                    text(p, t, note, SMALL, Face::Regular, if on { fade(WHITE, 0.8) } else { hue(MUTED) });
                                });
                                if on {
                                    icon(p, t, Icon::Check, 22.0, hue(SUN));
                                }
                            });
                            if on {
                                p.commands_mut().entity(e).insert(Begin);
                            }
                        }
                    });
                });
            // How it is doing.
            let more = Node { flex_grow: if t.tall { 0.0 } else { 1.0 }, max_width: px(640), ..node(0.0) };
            p.spawn((more, paper(), Solid, Enter(Vec2::new(80.0, 0.0), 0.04))).with_children(|p| {
                let mut state = p.spawn(list);
                if !t.tall {
                    state.insert((Scroll("state"), ScrollPosition::default()));
                }
                state.with_children(|p| {
                    if !t.tall {
                        link(p, c);
                    }
                    if s.sensor == SensorKind::Off {
                        for (i, head, note) in [
                            (Icon::Swing, "Hit real balls", "Your shot flies in the game exactly as it was measured. No boosts, no luck."),
                            (Icon::Flag, "Putting is optional", "On the green the hole ends by itself and fair putts are added. Change it any time."),
                            (Icon::Check, "Everything counts", "Rings, medals, levels and streaks all work without a single putt."),
                            (Icon::Radar, "Yours is not listed?", "Open Connect takes shots from the connector programs of many other monitors."),
                        ] {
                            p.spawn((Node { padding: UiRect::axes(px(16), px(13)), border_radius: round(16.0), flex_shrink: 0.0, ..row(15.0) }, BackgroundColor(hue(WHITE)))).with_children(|p| {
                                p.spawn((Node { width: px(46), height: px(46), justify_content: JustifyContent::Center, border_radius: round(15.0), flex_shrink: 0.0, ..row(0.0) }, slope(0x2FCDBF, 0x0F9C8F))).with_children(|p| {
                                    icon(p, t, i, 26.0, Color::WHITE);
                                });
                                p.spawn(Node { flex_shrink: 1.0, ..col(1.0) }).with_children(|p| {
                                    text(p, t, head, BODY + 1.0, Face::Heavy, hue(INK));
                                    text(p, t, note, SMALL + 1.0, Face::Regular, hue(MUTED));
                                });
                            });
                        }
                    }
                    if let Some((why, _)) = &m.refused {
                        p.spawn((Node { padding: UiRect::axes(px(14), px(9)), border_radius: round(12.0), flex_shrink: 0.0, ..row(10.0) }, BackgroundColor(fade(SUN, 0.35)))).with_children(|p| {
                            text(p, t, why.clone(), SMALL + 1.0, Face::Semi, hue(INK));
                        });
                    }
                    if s.sensor == SensorKind::Simulated {
                        button(p, t, Style::Main, Some(Icon::Swing), "Send a shot", Tap::Fire);
                    }
                    if let Some(shot) = m.last.as_ref().filter(|_| s.sensor != SensorKind::Off) {
                        last_shot(p, t, c, shot);
                        section(p, t, "Settings");
                    }
                    if let Some(port) = m.status.free_port {
                        button(p, t, Style::Gold, None, &format!("Use port {port}"), Tap::Port(port));
                    }
                    if s.sensor == SensorKind::OpenConnect {
                        let port = m.status.port.unwrap_or(s.port);
                        stepper(p, t, "Port", "The connector program must use the same.", &port.to_string(), Tap::Port(port.saturating_sub(1).max(1)), Tap::Port(port.saturating_add(1)));
                        stepper(p, t, "Other computers", "Lets anyone on your network send shots.", yes(s.lan), Tap::Set(Opt::Lan, -1), Tap::Set(Opt::Lan, 1));
                    }
                    if s.sensor != SensorKind::Off {
                        let r = s.rule_with(true);
                        stepper(p, t, "Putting", &r.says(s.units), r.putting.label(), Tap::Rule(-1), Tap::Rule(1));
                        stepper(p, t, "Fringe counts as green", "", yes(s.rule.fringe), Tap::Fringe, Tap::Fringe);
                        let d = s.tee_distance.map_or("As set".into(), |d| if s.units == Units::Yards { format!("{:.1} ft", d / 0.3048) } else { format!("{d:.1} m") });
                        stepper(p, t, "Monitor to ball", "", &d, Tap::Set(Opt::Distance, -1), Tap::Set(Opt::Distance, 1));
                        let a = if s.units == Units::Yards { format!("{:.0} ft", s.altitude / 0.3048) } else { format!("{:.0} m", s.altitude) };
                        stepper(p, t, "Height above the sea", "Where you are, for the monitor.", &a, Tap::Set(Opt::Altitude, -1), Tap::Set(Opt::Altitude, 1));
                        stepper(p, t, "Hand", "", if s.left_handed { "Left" } else { "Right" }, Tap::Set(Opt::Hand, -1), Tap::Set(Opt::Hand, 1));
                        let camera = if s.camera == SensorView::Eyes { "First person" } else { "Behind the golfer" };
                        stepper(p, t, "Camera with sensor", "What you would see at the ball, then the ball. From the next round on.", camera, Tap::Set(Opt::Camera, -1), Tap::Set(Opt::Camera, 1));
                        stepper(p, t, "Shot tips", TIPS, yes(s.tips), Tap::Set(Opt::Tips, -1), Tap::Set(Opt::Tips, 1));
                    }
                    if s.sensor != SensorKind::Off && !t.tall {
                        stepper(p, t, "Line on the screen", "For whoever does not stand before its middle. Also on the pause page.", &super::line_words(s.line), Tap::Set(Opt::Line, -1), Tap::Set(Opt::Line, 1));
                    }
                    if s.sensor != SensorKind::Off {
                        choice(p, t, c);
                        conditions(p, t, s);
                    }
                    if s.sensor == SensorKind::R10 {
                        text(p, t, "Worked with a real R10 on Windows, how exact it is was not checked. Close the phone app, switch the R10 on, then wait for Ready.", SMALL + 1.0, Face::Regular, hue(MUTED));
                    }
                });
            });
        });
    });
}

/// The day that measured shots are played on.
fn conditions(p: &mut Kids, t: &Theme, s: &crate::app::Settings) {
    let yd = s.units == Units::Yards;
    let d = &s.conditions;
    section(p, t, "Realistic ball flight");
    text(
        p,
        t,
        "Your shot flies as it was measured. Golfer, level and outfit change nothing. This is the day it is played on.",
        SMALL + 1.0,
        Face::Regular,
        hue(MUTED),
    );
    let mut row = |name: &str, note: &str, v: &str, o: Opt| stepper(p, t, name, note, v, Tap::Set(o, -1), Tap::Set(o, 1));
    let wind = d.wind.map_or("As on the course".into(), |v| if v < 0.5 { "None".into() } else { s.units.speed(v) });
    row("Wind", "Stronger higher up.", &wind, Opt::AirWind);
    let warm = if yd { format!("{:.0} \u{b0}F", d.celsius * 1.8 + 32.0) } else { format!("{:.0} \u{b0}C", d.celsius) };
    row("Temperature", "Warm air is thinner, so the ball flies further.", &warm, Opt::AirWarm);
    let high = if yd { format!("{:.0} ft", d.altitude / 0.3048) } else { format!("{:.0} m", d.altitude) };
    row("Altitude", "Of the course you want to feel like.", &high, Opt::AirHigh);
    row("Humidity", "Matters very little.", &format!("{:.0}%", d.humidity * 100.0), Opt::AirDamp);
    let firm = ["Soaked", "Soft", "Normal", "Firm", "Baked hard"][(d.firm * 4.0).round().clamp(0.0, 4.0) as usize];
    row("Ground", "How far the ball runs.", firm, Opt::Firm);
    row("Green speed", "On the stimpmeter.", &format!("{:.1}", d.stimp), Opt::Stimp);
    let note = match d.lies {
        fairwhirl_core::ground::Lies::Realistic => "Rough costs 10% of ball speed, sand 20%. Always the same.",
        fairwhirl_core::ground::Lies::Light => "Half the usual loss from rough and sand.",
        fairwhirl_core::ground::Lies::Off => "Every lie plays like a fairway.",
    };
    row("Bad lies", note, d.lies.label(), Opt::Lies);
    button(p, t, Style::Light, Some(Icon::Replay), "Standard day", Tap::Set(Opt::StandardDay, 1));
}

/// Which numbers stand on the screen after a shot, in the order they were chosen.
fn choice(p: &mut Kids, t: &Theme, c: &Ctx) {
    let s = &c.me.settings;
    section(p, t, "Numbers after a shot");
    let note = format!("Up to {}, in the order you choose them. The first four stand large.", Shown::MOST);
    text(p, t, note, SMALL + 1.0, Face::Regular, hue(MUTED));
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(8), flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
        let last = c.monitor.last.as_ref().map(|x| x.numbers());
        for v in Value::ALL {
            let at = s.numbers.iter().position(|x| x == v);
            let there = last.is_some_and(|l| l.get(*v).is_some());
            if at.is_none() && !there && !numbers::sent(s.sensor, *v) {
                continue;
            }
            let n = Node {
                padding: UiRect::axes(px(14), px(6)),
                min_height: px(t.touch(44.0)),
                border_radius: round(14.0),
                flex_shrink: 0.0,
                ..row(7.0)
            };
            let style = if at.is_some() { Style::On } else { Style::Off };
            pad(p, style, n, Tap::Number(Some(*v)), |p| {
                if let Some(i) = at {
                    text(p, t, (i + 1).to_string(), SMALL, Face::Heavy, hue(SUN));
                }
                text(p, t, numbers::name(*v).0, SMALL + 1.0, Face::Bold, hue(if at.is_some() { WHITE } else { INK }));
            });
        }
    });
    if s.numbers != Shown::default() {
        button(p, t, Style::Light, Some(Icon::Replay), "Usual numbers", Tap::Number(None));
    }
}

/// Everything the monitor said about it.
fn last_shot(p: &mut Kids, t: &Theme, c: &Ctx, shot: &fairwhirl_sensors::Shot) {
    let all = shot.numbers();
    let u = c.me.settings.units;
    section(p, t, "Last shot");
    p.spawn((
        Node {
            padding: UiRect::all(px(12)),
            border_radius: round(16.0),
            flex_wrap: FlexWrap::Wrap,
            flex_shrink: 0.0,
            row_gap: px(12),
            ..row(6.0)
        },
        BackgroundColor(hue(WHITE)),
    ))
    .with_children(|p| {
        // What only the flight can tell is not known here.
        let flown = [Value::Carry, Value::Total, Value::Offline, Value::Apex, Value::Landing];
        for v in Value::ALL.iter().filter(|v| !flown.contains(v)) {
            if all.get(*v).is_none() && !numbers::sent(c.me.settings.sensor, *v) {
                continue;
            }
            p.spawn(Node { min_width: px(128), align_items: AlignItems::Center, ..col(1.0) }).with_children(|p| {
                text(p, t, numbers::say(&all, *v, |v, x| numbers::whole(v, x, u)), LEAD + 1.0, Face::Slant, hue(INK));
                text(p, t, numbers::name(*v).0, SMALL, Face::Semi, hue(MUTED));
            });
        }
    });
    let note = format!("{} was worked out, not measured. {} was not sent.", numbers::ABOUT, numbers::MISSING);
    text(p, t, note, SMALL, Face::Regular, hue(MUTED));
}
