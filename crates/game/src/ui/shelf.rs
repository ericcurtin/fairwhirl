// SPDX-License-Identifier: Apache-2.0
//! All courses: those that are here, and those that can be fetched.

use super::{
    Ctx, Tap,
    kit::*,
    menus::{shade, sheet, top},
    players::{frame, name_line},
};
use crate::shop::{Item, State};
use bevy::prelude::*;
use fairwhirl_core::units::Units;

fn size(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(1_000_000).max(1))
}

/// How large the course is, as on a scorecard.
fn card(x: &Item, units: Units) -> String {
    let holes = if x.holes == 18 { String::new() } else { format!("{} holes, ", x.holes) };
    let long = if x.long > 0.0 { format!(", {:.0} {}", units.distance(x.long), units.short()) } else { String::new() };
    format!("{holes}par {}{long}", x.par)
}

/// What is said about a course, and how much of it is here in percent, if that is of interest.
fn words(x: &Item) -> (String, Option<u64>) {
    match &x.state {
        State::Here if x.newer => (format!("There is a newer version, {}", size(x.bytes)), None),
        State::Here if x.fetched && x.bytes > 0 => (format!("On this device, {}", size(x.bytes)), None),
        State::Here => ("On this device".into(), None),
        State::Away => (size(x.bytes), None),
        State::Waiting(p) => ("Comes next".into(), Some(*p)),
        State::Coming(p) => (format!("{p}% of {}", size(x.bytes)), Some(*p)),
        State::Stopped(p) => (format!("Stopped at {p}% of {}", size(x.bytes)), Some(*p)),
        State::Later(p) => ("No connection. It goes on by itself.".into(), (*p > 0).then_some(*p)),
        State::Trouble(s) => (s.clone(), None),
        State::TooNew => ("Needs a newer version of the game".into(), None),
    }
}

pub fn shelf(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    shade(p, t, Side::Top, 0.5, 60.0);
    frame(p, t, |p| {
        top(p, t, "Courses", |_| {});
        p.spawn(Node {
            flex_grow: 1.0,
            min_height: px(0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Start,
            ..row(16.0)
        })
        .with_children(|p| {
            p.spawn(Node { width: px(800), max_width: percent(100), max_height: percent(100), min_height: px(0), ..col(0.0) })
                .with_children(|p| {
                    sheet(p, t, "shelf", 800.0, |p| {
                        for (i, x) in c.shop.items.iter().enumerate() {
                            line(p, c, i, x);
                        }
                        if !c.shop.note.is_empty() {
                            text(p, t, c.shop.note.clone(), BODY, Face::Semi, hue(MUTED));
                        }
                    });
                });
        });
    });
}

fn line(p: &mut Kids, c: &Ctx, i: usize, x: &Item) {
    let t = c.t;
    let here = matches!(x.state, State::Here) || x.newer;
    let on = c.book.courses.get(c.desk.course).is_some_and(|c| c.id == x.id);
    let sure = c.desk.doubt == Some(i);
    // Upright two buttons stand below the name, or nothing would be left of it.
    let drop = x.fetched || matches!(x.state, State::Stopped(_));
    let below = t.tall && (sure || matches!(x.state, State::Later(_)) || drop && (x.newer || !matches!(x.state, State::Here)));
    p.spawn(Node { flex_shrink: 0.0, ..if below { col(8.0) } else { row(8.0) } }).with_children(|p| {
        let node = Node {
            flex_grow: 1.0,
            flex_basis: if below { auto() } else { px(0) },
            min_width: px(0),
            min_height: px(76),
            padding: UiRect::axes(px(16), px(9)),
            border_radius: round(18.0),
            ..row(12.0)
        };
        let ink = if here && on { Color::WHITE } else { hue(INK) };
        let fill = |p: &mut Kids| {
            p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(2.0) }).with_children(|p| {
                // Upright a long name goes on in the next line, beside its button.
                let say = |p: &mut Kids, s: &str, size: f32, f: Face, ink: Color| {
                    if t.tall { _ = text(p, t, s, size, f, ink) } else { name_line(p, t, s, size, f, ink) }
                };
                say(p, &x.name, LEAD - 1.0, Face::Heavy, ink);
                if !t.small {
                    say(p, &x.place, SMALL, Face::Semi, ink.with_alpha(0.72));
                }
                let (say, part) = words(x);
                // Short words stand behind the card if there is room.
                p.spawn(Node { flex_wrap: FlexWrap::Wrap, ..row(10.0) }).with_children(|p| {
                    if x.par > 0 {
                        let card = card(x, c.me.settings.units);
                        let card = card[..1].to_uppercase() + &card[1..];
                        text(p, t, card, SMALL, Face::Semi, ink.with_alpha(0.86));
                    }
                    text(p, t, say, SMALL, Face::Bold, ink.with_alpha(0.86));
                });
                if let Some(part) = part {
                    p.spawn(Node { width: percent(100), margin: UiRect::top(px(3)), ..row(0.0) }).with_children(|p| {
                        bar(p, part as f32 / 100.0, 0.0, CORAL, fade(INK, 0.12), 8.0);
                    });
                }
            });
        };
        if here {
            pad(p, if on { Style::On } else { Style::Light }, node, Tap::Pick(i), fill);
        } else {
            p.spawn((node, BackgroundColor(fade(INK, 0.05)))).with_children(fill);
        }
        if below {
            p.spawn(Node { justify_content: JustifyContent::End, ..row(8.0) }).with_children(|p| buttons(p, t, i, x, sure));
        } else {
            buttons(p, t, i, x, sure);
        }
    });
}

fn buttons(p: &mut Kids, t: &Theme, i: usize, x: &Item, sure: bool) {
    if sure {
        button(p, t, Style::Main, None, "Delete it", Tap::ReallyDrop(i));
        button(p, t, Style::Light, None, "Keep it", Tap::Drop(i));
        return;
    }
    match x.state {
        State::Coming(_) | State::Waiting(_) => _ = button(p, t, Style::Light, None, "Stop", Tap::Halt(i)),
        State::Later(_) => {
            button(p, t, Style::Main, None, "Try now", Tap::Fetch(i));
            button(p, t, Style::Light, None, "Stop", Tap::Halt(i));
        }
        State::Stopped(_) => _ = button(p, t, Style::Main, None, "Go on", Tap::Fetch(i)),
        State::Trouble(_) => _ = button(p, t, Style::Main, None, "Try again", Tap::Fetch(i)),
        State::Away => _ = button(p, t, Style::Main, None, "Get", Tap::Fetch(i)),
        State::Here if x.newer => _ = button(p, t, Style::Main, None, "Get", Tap::Fetch(i)),
        _ => {}
    }
    if x.fetched || matches!(x.state, State::Stopped(_)) {
        button(p, t, Style::Light, None, "Delete", Tap::Drop(i));
    }
}
