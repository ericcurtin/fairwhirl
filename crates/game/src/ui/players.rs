// SPDX-License-Identifier: Apache-2.0
//! Who's playing, naming a player, and everybody's numbers.

use super::{
    Begin, Ctx, Enter, Style, Tap,
    course::fill,
    draw::Icon,
    kit::*,
    menus::{face, margins, section, shade, sheet, tabs, top},
};
use crate::app::{CREW, Past, Profile, Screen, Seat, today};
use crate::display::PHONE;
use bevy::prelude::*;
use fairwhirl_core::{
    Club,
    bests::{HoleMarks, Marks, What, rule_name},
    group::MOST,
    progress::{Day, Metric},
    round::par_text,
};

/// The golfer's face in the player's colour.
pub fn badge(p: &mut Kids, c: &Ctx, golfer: &str, colour: u8, s: f32) {
    let edge = (s * 0.075).max(3.0);
    p.spawn((
        Node { padding: UiRect::all(px(edge)), border_radius: round(s), flex_shrink: 0.0, ..default() },
        BackgroundColor(hue(CREW[colour as usize % CREW.len()])),
    ))
    .with_children(|p| face(p, c, golfer, s - edge * 2.0));
}

/// A name on one line, cut off where the room ends.
pub fn name_line(p: &mut Kids, t: &Theme, s: &str, size: f32, f: Face, ink: Color) {
    p.spawn(Node { min_width: px(0), overflow: Overflow::clip(), ..default() }).with_children(|p| {
        let e = text(p, t, s, size, f, ink);
        p.commands_mut().entity(e).insert(TextLayout::no_wrap());
    });
}

pub fn ago(day: Day) -> String {
    match today() - day {
        ..=0 => "Today".into(),
        1 => "Yesterday".into(),
        n @ 2..=13 => format!("{n} days ago"),
        n @ 14..=60 => format!("{} weeks ago", n / 7),
        n => format!("{} months ago", n / 30),
    }
}

pub fn frame(p: &mut Kids, t: &Theme, fill: impl FnOnce(&mut Kids)) {
    p.spawn(Node { width: percent(100), height: percent(100), padding: margins(t), ..col(if t.tall { 10.0 } else { 14.0 }) })
        .with_children(fill);
}

fn small_button(p: &mut Kids, t: &Theme, i: Icon, tap: Tap) {
    let n = Node {
        width: px(t.touch(46.0)),
        height: px(t.touch(46.0)),
        justify_content: JustifyContent::Center,
        border_radius: round(14.0),
        flex_shrink: 0.0,
        ..row(0.0)
    };
    pad(p, Style::Off, n, tap, |p| {
        icon(p, t, i, 19.0, hue(INK));
    });
}

pub fn who(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    // They may be chosen for a round, or for a game on the range.
    let (on, to) = match c.desk.game {
        Some(Screen::Drills) => ("To practice", Screen::Drills),
        Some(s) => ("To the games", s),
        None => ("To the course", Screen::Courses),
    };
    shade(p, t, Side::Top, 0.5, 60.0);
    frame(p, t, |p| {
        top(p, t, "Who's playing?", |p| {
            if t.tall {
                let e = button(p, t, Style::Main, Some(Icon::Right), on, Tap::Go(to));
                p.commands_mut().entity(e).insert(Begin);
                fill(p, e);
            } else {
                button(p, t, Style::Light, Some(Icon::Chart), "Everybody's numbers", Tap::Go(Screen::Players));
            }
        });
        // Upright everybody is above those who play.
        let sides = if t.tall {
            col(10.0)
        } else {
            Node { justify_content: JustifyContent::Center, align_items: AlignItems::Start, ..row(16.0) }
        };
        p.spawn(Node { flex_grow: 1.0, min_height: px(0), ..sides }).with_children(|p| {
            let wide = match (t.tall, t.small) {
                (true, _) => 620.0,
                (_, true) => 540.0,
                _ => 760.0,
            };
            let node = Node { width: if t.tall { percent(100) } else { px(wide) }, ..col(0.0) };
            let node = Node { max_height: percent(if t.tall { 62 } else { 100 }), min_height: px(0), ..node };
            p.spawn(node).with_children(|p| {
                sheet(p, t, "who", wide, |p| {
                    p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(10), flex_shrink: 0.0, ..row(10.0) }).with_children(
                        |p| {
                            let cell = Node {
                                width: match (t.tall, t.small) {
                                    (true, _) => percent(100),
                                    (_, true) => px(244),
                                    _ => px(232),
                                },
                                min_height: px(if t.small || t.tall { 68.0 } else { 88.0 }),
                                padding: UiRect::axes(px(12), px(8)),
                                border_radius: round(20.0),
                                ..row(12.0)
                            };
                            for o in c.crew.list(c.me) {
                                let at = c.desk.line.iter().position(|s| s.who == o.id);
                                let on = at.is_some();
                                let ink = if on { Color::WHITE } else { hue(INK) };
                                pad(p, if on { Style::On } else { Style::Light }, cell.clone(), Tap::Seat(o.id), |p| {
                                    badge(p, c, &o.golfer, o.colour, if t.small || t.tall { 48.0 } else { 60.0 });
                                    p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(1.0) })
                                        .with_children(|p| {
                                            name_line(p, t, &o.name, LEAD - 2.0, Face::Heavy, ink);
                                            let when =
                                                if o.last == 0 { "New".to_string() } else { ago((o.last / 86_400) as Day) };
                                            let level = format!("Level {}", o.progress.level());
                                            let line = if on { level } else { when };
                                            name_line(p, t, &line, SMALL, Face::Semi, ink.with_alpha(0.72));
                                        });
                                    if let Some(i) = at {
                                        order(p, t, i);
                                    }
                                });
                            }
                            let wash = |p: &mut Kids, i, a: &str, b: &str, tap| {
                                pad(p, Style::Off, cell.clone(), tap, |p| {
                                    p.spawn((
                                        Node {
                                            width: px(48),
                                            height: px(48),
                                            justify_content: JustifyContent::Center,
                                            border_radius: round(24.0),
                                            flex_shrink: 0.0,
                                            ..row(0.0)
                                        },
                                        BackgroundColor(fade(INK, 0.10)),
                                    ))
                                    .with_children(|p| {
                                        icon(p, t, i, 24.0, hue(INK));
                                    });
                                    p.spawn(Node { flex_shrink: 1.0, ..col(1.0) }).with_children(|p| {
                                        text(p, t, a, BODY, Face::Heavy, hue(INK));
                                        text(p, t, b, SMALL, Face::Semi, hue(MUTED));
                                    });
                                });
                            };
                            wash(p, Icon::Plus, "New player", "Type a name", Tap::NewPlayer);
                            wash(p, Icon::Person, "Guest", "Nothing is saved", Tap::AddGuest);
                            if t.tall {
                                wash(p, Icon::Chart, "Everybody's numbers", "Rounds, records, clubs", Tap::Go(Screen::Players));
                            }
                        },
                    );
                });
            });
            // The line-up.
            p.spawn((
                Node {
                    width: match (t.tall, t.small) {
                        (true, _) => percent(100),
                        (_, true) => px(350),
                        _ => px(400),
                    },
                    flex_shrink: if t.tall { 0.0 } else { 1.0 },
                    max_height: percent(100),
                    padding: UiRect::all(px(if t.small || t.tall { 12.0 } else { 18.0 })),
                    border_radius: round(26.0),
                    ..col(if t.small { 6.0 } else { 10.0 })
                },
                paper(),
                Solid,
                Enter(Vec2::new(80.0, 0.0), 0.05),
            ))
            .with_children(|p| {
                let n = c.desk.line.len();
                if !t.small {
                    text(p, t, if n == 1 { "One player" } else { "Taking turns" }, LEAD, Face::Slant, hue(INK));
                }
                if n > 4 {
                    lined(p, c);
                }
                for (i, s) in c.desk.line.iter().enumerate().filter(|_| n < 5) {
                    let Some(o) = c.crew.find(c.me, s.who) else { continue };
                    p.spawn(row(8.0)).with_children(|p| {
                        let node = Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            min_width: px(0),
                            padding: UiRect::axes(px(9), px(if t.small { 4.0 } else { 7.0 })),
                            border_radius: round(16.0),
                            ..row(11.0)
                        };
                        pad(p, Style::Off, node, Tap::Swap(i), |p| {
                            badge(p, c, &s.golfer, o.colour, if t.small { 40.0 } else { 50.0 });
                            p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(0.0) }).with_children(
                                |p| {
                                    name_line(p, t, &format!("{}  {}", i + 1, o.called()), BODY, Face::Heavy, hue(INK));
                                    let g = format!("as {}", c.book.golfer(&s.golfer).name);
                                    name_line(p, t, &g, SMALL, Face::Semi, hue(MUTED));
                                },
                            );
                            icon(p, t, Icon::Swap, 19.0, hue(MUTED));
                        });
                        if n > 1 {
                            small_button(p, t, Icon::Close, Tap::Seat(s.who));
                        }
                    });
                }
                let words = if n < MOST {
                    format!("Press a name to add or remove it. Up to {MOST} can play.")
                } else {
                    format!("{MOST} are a full group.")
                };
                text(p, t, words, SMALL, Face::Regular, hue(MUTED));
                if t.tall {
                    return;
                }
                let node = Node {
                    min_height: px(if t.small { 52.0 } else { 66.0 }),
                    justify_content: JustifyContent::Center,
                    border_radius: round(20.0),
                    ..row(12.0)
                };
                let e = pad(p, Style::Main, node, Tap::Go(to), |p| {
                    text(p, t, on, HEAD - 4.0, Face::Heavy, Color::WHITE);
                    icon(p, t, Icon::Right, 22.0, Color::WHITE);
                });
                p.commands_mut().entity(e).insert(Begin);
            });
        });
    });
}

/// More than four, two beside each other. Whoever is pressed gets another golfer.
fn lined(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(6), ..row(6.0) }).with_children(|p| {
        for (i, s) in c.desk.line.iter().enumerate() {
            let Some(o) = c.crew.find(c.me, s.who) else { continue };
            let n = Node {
                width: percent(48),
                flex_grow: 1.0,
                min_height: px(t.touch(46.0)),
                padding: UiRect::axes(px(8), px(5)),
                border_radius: round(15.0),
                ..row(8.0)
            };
            pad(p, Style::Off, n, Tap::Swap(i), |p| {
                badge(p, c, &s.golfer, o.colour, 34.0);
                name_line(p, t, &format!("{}  {}", i + 1, o.called()), BODY, Face::Heavy, hue(INK));
            });
        }
    });
}

/// More than four on the page of the course: only faces and names, two beside each other.
pub fn pairs(p: &mut Kids, c: &Ctx, line: &[Seat]) {
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(7), ..row(0.0) }).with_children(|p| {
        for s in line {
            let Some(o) = c.crew.find(c.me, s.who) else { continue };
            p.spawn(Node { width: percent(50), padding: UiRect::right(px(6)), ..row(8.0) }).with_children(|p| {
                badge(p, c, &s.golfer, o.colour, 34.0);
                name_line(p, c.t, o.called(), BODY, Face::Heavy, hue(INK));
            });
        }
    });
}

/// The place in the order of play.
fn order(p: &mut Kids, t: &Theme, i: usize) {
    p.spawn((
        Node {
            width: px(30),
            height: px(30),
            justify_content: JustifyContent::Center,
            border_radius: round(15.0),
            flex_shrink: 0.0,
            ..row(0.0)
        },
        BackgroundColor(hue(SUN)),
    ))
    .with_children(|p| {
        text(p, t, (i + 1).to_string(), BODY / t.text.max(1.0), Face::Heavy, hue(INK));
    });
}

/// Pages of the keyboard on screen. A real keyboard can type anything else.
const LETTERS: [&[&str]; 5] = [
    &["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM-'"],
    &["qwertyuiop", "asdfghjkl", "zxcvbnm-'"],
    &[
        "\u{e1}\u{e0}\u{e2}\u{e4}\u{e3}\u{e5}\u{e6}\u{e7}\u{10d}\u{107}",
        "\u{e9}\u{e8}\u{ea}\u{eb}\u{119}\u{11b}\u{ed}\u{ee}\u{ef}\u{142}",
        "\u{f1}\u{144}\u{f3}\u{f6}\u{f4}\u{f8}\u{159}\u{161}\u{15f}\u{df}",
        "\u{fa}\u{fc}\u{fb}\u{16f}\u{fd}\u{17e}\u{17c}\u{17a}\u{111}\u{f0}",
    ],
    &[
        "\u{c1}\u{c0}\u{c2}\u{c4}\u{c3}\u{c5}\u{c6}\u{c7}\u{10c}\u{106}",
        "\u{c9}\u{c8}\u{ca}\u{cb}\u{118}\u{11a}\u{cd}\u{ce}\u{cf}\u{141}",
        "\u{d1}\u{143}\u{d3}\u{d6}\u{d4}\u{d8}\u{158}\u{160}\u{15e}\u{de}",
        "\u{da}\u{dc}\u{db}\u{16e}\u{dd}\u{17d}\u{17b}\u{179}\u{110}\u{d0}",
    ],
    &["1234567890", "&.!?+#*@_~"],
];

pub fn name(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let team = c.desk.team;
    let first = c.me.name.is_empty();
    // Whoever is new in the line-up can play under a name without being kept.
    let guest = team.is_none() && (first || c.desk.edit.is_none() && c.desk.from == Screen::Who);
    // The keyboard of a phone covers more than half of it.
    let low = !t.tall && t.size.y < 400.0;
    let short = t.tall && t.size.y < 640.0;
    // Large letters take the room of what can be done without.
    let tight = t.tall && t.size.y < 700.0 * t.text;
    shade(p, t, Side::Right, 0.55, 60.0);
    frame(p, t, |p| {
        let done = if team.is_some() { "That's it" } else { "That's me" };
        let head = if team.is_some() {
            "Your team"
        } else if first && c.me.progress.xp == 0 {
            "Welcome"
        } else if c.desk.edit.is_some() {
            "Your player"
        } else {
            "New player"
        };
        top(p, t, head, |p| {
            if guest && (low || t.tall) {
                let e = button(p, t, Style::Light, None, if t.tall { "As guest" } else { "Play as guest" }, Tap::BeGuest);
                if t.tall {
                    fill(p, e);
                }
            }
            if t.tall {
                let e = button(p, t, Style::Main, Some(Icon::Check), done, Tap::SaveName);
                p.commands_mut().entity(e).insert(Begin);
                fill(p, e);
            }
        });
        // On the right, or upright above the buttons and the keyboard of the phone.
        let place = if t.tall {
            Node { justify_content: JustifyContent::End, ..col(0.0) }
        } else {
            Node { justify_content: JustifyContent::End, align_items: AlignItems::Center, ..row(0.0) }
        };
        p.spawn(Node { flex_grow: 1.0, min_height: px(0), ..place }).with_children(|p| {
            p.spawn((
                Node {
                    width: match (t.tall, t.small) {
                        (true, _) => percent(100),
                        (_, true) => px(600),
                        _ => px(640),
                    },
                    max_height: percent(100),
                    padding: UiRect::all(px(if t.small || t.tall { 14.0 } else { 26.0 })),
                    border_radius: round(28.0),
                    ..col(match (t.tall, t.small) {
                        (true, _) => 11.0,
                        (_, true) => 7.0,
                        _ => 14.0,
                    })
                },
                paper(),
                Solid,
                Enter(Vec2::new(90.0, 0.0), 0.05),
            ))
            .with_children(|p| {
                if !low && !short && !tight && !((t.small || t.tall) && c.desk.keys) {
                    let note = if team.is_some() {
                        "A name and a colour. The players of the team wear it during the round."
                    } else if first && c.me.progress.xp > 0 {
                        "Players have names now. Everything you have done so far stays yours."
                    } else {
                        "Your records, medals and rounds are kept under this name, on this device only."
                    };
                    text(p, t, note, BODY, Face::Regular, hue(INK_SOFT));
                }
                // The name.
                let save = |p: &mut Kids| {
                    let e = button(p, t, Style::Main, Some(Icon::Check), done, Tap::SaveName);
                    p.commands_mut().entity(e).insert(Begin);
                };
                p.spawn(row(10.0)).with_children(|p| {
                    let mut field = p.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            min_width: px(0),
                            min_height: px(if t.small { 52.0 } else { 66.0 }),
                            padding: UiRect::axes(px(18), px(6)),
                            border: UiRect::all(px(3)),
                            border_radius: round(18.0),
                            overflow: Overflow::clip(),
                            ..row(2.0)
                        },
                        BackgroundColor(hue(WHITE)),
                        BorderColor::all(hue(if c.desk.wrong.is_some() { t.bad() } else { SKY })),
                    ));
                    if PHONE {
                        field.insert((Press { tap: Tap::Type, grow: 1.0 }, UiTransform::default()));
                    }
                    field.with_children(|p| {
                        let size = 30.0 / t.text.max(1.0);
                        let blank = c.desk.typed.is_empty();
                        if !blank {
                            let e = text(p, t, c.desk.typed.replace(' ', "\u{a0}"), size, Face::Heavy, hue(INK));
                            p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                        }
                        p.spawn((Node { width: px(3), height: px(34), ..default() }, BackgroundColor(hue(CORAL)), Caret));
                        if blank {
                            text(
                                p,
                                t,
                                if team.is_some() { "Type a name" } else { "Type your name" },
                                size,
                                Face::Semi,
                                fade(INK, 0.30),
                            );
                        }
                    });
                    if low {
                        save(p);
                    } else if !PHONE || c.desk.keys {
                        small_button(p, t, if c.desk.keys { Icon::Down } else { Icon::Grid }, Tap::ShowKeys);
                    }
                });
                if let Some(w) = c.desk.wrong {
                    text(p, t, w, BODY, Face::Bold, hue(t.bad()));
                }
                if c.desk.keys {
                    keys(p, c);
                }
                // Colours as long as there is room, and the golfers without the keyboard.
                if !(t.small && c.desk.keys && t.size.y < 500.0)
                    && !(low && t.size.y < 310.0)
                    && !(short && t.size.y < 460.0 * t.text)
                {
                    let rows =
                        Node { flex_wrap: if t.tall { FlexWrap::Wrap } else { FlexWrap::NoWrap }, row_gap: px(8), ..row(8.0) };
                    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..rows }).with_children(|p| {
                        for (i, ink) in CREW.iter().enumerate() {
                            let on = i as u8 == c.desk.colour;
                            p.spawn((
                                Node {
                                    // Upright two rows of four.
                                    width: if t.tall { percent(23) } else { px(52) },
                                    height: px(t.touch(52.0)),
                                    justify_content: JustifyContent::Center,
                                    border_radius: round(26.0),
                                    border: UiRect::all(px(4)),
                                    ..row(0.0)
                                },
                                BackgroundColor(hue(*ink)),
                                BorderColor::all(if on { hue(INK) } else { Color::NONE }),
                                Press { tap: Tap::Colour(i as u8), grow: 1.08 },
                                UiTransform::default(),
                            ))
                            .with_children(|p| {
                                if on {
                                    icon(p, t, Icon::Check, 24.0, Color::WHITE);
                                }
                            });
                        }
                    });
                }
                // Upright the chosen one takes the room of two, or of more in large letters.
                let wide = if t.text > 1.0 { 6 } else { 1 };
                let beside = ((t.size.x - 80.0) / 54.0).max(1.0) as usize;
                let faces = 54.0 * (c.book.golfers.len() + wide).div_ceil(beside) as f32;
                if team.is_none() && !((t.small || t.tall) && c.desk.keys) && !(t.tall && t.size.y < (535.0 + faces) * t.text) {
                    // Their faces, and the name of the chosen one.
                    p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(6), ..row(6.0) }).with_children(|p| {
                        for (i, g) in c.book.golfers.iter().enumerate() {
                            let on = i == c.desk.golfer;
                            let n = Node {
                                padding: UiRect::all(px(5)),
                                min_width: px(t.touch(48.0)),
                                min_height: px(t.touch(48.0)),
                                justify_content: JustifyContent::Center,
                                border_radius: round(24.0),
                                ..row(8.0)
                            };
                            pad(p, if on { Style::On } else { Style::Off }, n, Tap::Favourite(i), |p| {
                                badge(p, c, &g.id, c.desk.colour, 38.0);
                                if on {
                                    let first = g.name.split(' ').next().unwrap_or_default().to_string();
                                    text(
                                        p,
                                        t,
                                        if t.tall { first } else { g.name.clone() },
                                        SMALL + 1.0,
                                        Face::Bold,
                                        Color::WHITE,
                                    );
                                }
                            });
                        }
                    });
                }
                if low || t.tall {
                    return;
                }
                p.spawn(Node { justify_content: JustifyContent::End, ..row(12.0) }).with_children(|p| {
                    if t.small && c.desk.keys {
                        button(p, t, Style::Light, Some(Icon::Person), "Golfer", Tap::ShowKeys);
                    }
                    if guest {
                        button(p, t, Style::Light, None, "Play as guest", Tap::BeGuest);
                    }
                    save(p);
                });
            });
        });
    });
}

/// Blinks where the next letter goes.
#[derive(Component)]
pub struct Caret;

pub fn blink(mut list: Query<&mut Visibility, With<Caret>>, time: Res<Time<Real>>) {
    let on = time.elapsed_secs().fract() < 0.55;
    for mut v in &mut list {
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn keys(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let h = match (t.tall, t.small) {
        (true, _) => 60.0,
        (_, true) => 42.0,
        _ => 50.0,
    };
    let key = |p: &mut Kids, w: f32, s: Style, tap, fill: &dyn Fn(&mut Kids, Color)| {
        let n = Node {
            flex_grow: w,
            flex_basis: px(0),
            max_width: px(62.0 * w),
            height: px(h),
            justify_content: JustifyContent::Center,
            border_radius: round(12.0),
            ..row(0.0)
        };
        let ink = hue(face_of(s).2);
        pad(p, s, n, tap, |p| fill(p, ink))
    };
    let now = c.desk.letters.min(4);
    p.spawn(col(6.0)).with_children(|p| {
        for (n, line) in LETTERS[now as usize].iter().enumerate() {
            p.spawn(Node { justify_content: JustifyContent::Center, ..row(if t.tall { 3.0 } else { 5.0 }) }).with_children(|p| {
                for (i, ch) in line.chars().enumerate() {
                    let e = key(p, 1.0, Style::Light, Tap::Letter(ch), &|p, ink| {
                        text(p, t, ch.to_string(), LEAD / t.text.max(1.0), Face::Bold, ink);
                    });
                    if (n, i) == (0, 0) {
                        p.commands_mut().entity(e).insert(Lead);
                    }
                }
            });
        }
        p.spawn(Node { justify_content: JustifyContent::Center, ..row(5.0) }).with_children(|p| {
            let word = |s: &'static str| {
                move |p: &mut Kids, ink: Color| {
                    text(p, t, s, BODY / t.text.max(1.0), Face::Bold, ink);
                }
            };
            let flip = [1, 0, 3, 2, 1][now as usize];
            key(p, 1.6, Style::Off, Tap::Letters(flip), &|p, ink| {
                icon(p, t, Icon::Up, 20.0, ink);
            });
            let (more, label) = if now == 2 || now == 3 {
                (4, "123")
            } else if now == 4 {
                (1, "abc")
            } else {
                (2, "\u{e4}\u{e9}\u{f8}")
            };
            key(p, 1.6, Style::Off, Tap::Letters(more), &word(label));
            key(p, 4.0, Style::Light, Tap::Letter(' '), &word("space"));
            key(p, 1.6, Style::Off, Tap::Erase, &|p, ink| {
                icon(p, t, Icon::Left, 20.0, ink);
            });
        });
    });
}

/// What somebody's rounds add up to.
#[derive(Default)]
pub struct Tally {
    pub rounds: usize,
    pub holes: usize,
    /// Over par for a par of 72, on average, and the same for the last five rounds.
    pub average: Option<f64>,
    pub recent: Option<f64>,
    pub fairways: Option<f64>,
    pub greens: Option<f64>,
}

pub fn tally(o: &Profile, sensor: bool) -> Tally {
    let list: Vec<&Past> = o.history.iter().filter(|r| r.sensor == sensor && !r.card.holes.is_empty()).collect();
    let holes: Vec<_> = list.iter().flat_map(|r| &r.card.holes).collect();
    let mean = |v: Vec<f64>| (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64);
    let share = |v: Vec<bool>| mean(v.into_iter().map(|b| b as u8 as f64).collect());
    let long: Vec<f64> = list.iter().filter(|r| r.card.holes.len() >= 9).map(|r| r.card.pace()).collect();
    Tally {
        rounds: list.len(),
        holes: holes.len(),
        recent: mean(long.iter().take(5).copied().collect()),
        average: mean(long),
        fairways: share(holes.iter().filter_map(|h| h.fairway).collect()),
        greens: share(holes.iter().map(|h| h.gir).collect()),
    }
}

pub fn players(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    shade(p, t, Side::Top, 0.5, 60.0);
    frame(p, t, |p| {
        if let Some(o) = c.desk.look.and_then(|id| c.crew.find(c.me, id)) {
            top(p, t, o.called(), |p| tabs(p, t, c.desk.tab.min(1), &["On screen", "Launch monitor"]));
            person(p, c, o);
            return;
        }
        top(p, t, "Players", |p| tabs(p, t, c.desk.tab.min(2), &["Everybody", "Records", "With a monitor"]));
        if c.desk.tab == 0 { everybody(p, c) } else { boards(p, c, c.desk.tab == 2) }
    });
}

fn white(n: Node) -> impl Bundle {
    (Node { padding: UiRect::all(px(16)), border_radius: round(20.0), flex_shrink: 0.0, ..n }, BackgroundColor(hue(WHITE)))
}

fn dash(v: Option<String>) -> String {
    v.unwrap_or("\u{2013}".into())
}

/// Over par with one decimal, as a golfer says it.
fn over(v: f64) -> String {
    if v.abs() < 0.05 { "E".into() } else { format!("{}{:.1}", if v > 0.0 { "+" } else { "\u{2212}" }, v.abs()) }
}

fn everybody(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let u = c.me.settings.units;
    sheet(p, t, "everybody", 1000.0, |p| {
        for o in c.crew.list(c.me) {
            let n = Node {
                padding: UiRect::axes(px(14), px(9)),
                border_radius: round(20.0),
                flex_shrink: 0.0,
                ..row(if t.small { 10.0 } else { 18.0 })
            };
            let me = o.id == c.me.id;
            // Upright the numbers have a line of their own.
            let n = if t.tall { Node { flex_wrap: FlexWrap::Wrap, row_gap: px(6), ..n } } else { n };
            let e = pad(p, Style::Light, n, Tap::Look(o.id), |p| {
                badge(p, c, &o.golfer, o.colour, 58.0);
                let basis = if t.tall { percent(70) } else { px(0) };
                p.spawn(Node { flex_grow: 1.0, flex_basis: basis, min_width: px(0), ..col(1.0) }).with_children(|p| {
                    name_line(p, t, &o.name, LEAD, Face::Heavy, hue(INK));
                    let mine = if me { "Playing now  \u{b7}  " } else { "" };
                    let when = match o.last {
                        // Upright the line is short, and the number of rounds below says it.
                        0 if t.tall => String::new(),
                        0 => "  \u{b7}  Has not played yet".into(),
                        last => format!("  \u{b7}  {}", ago((last / 86_400) as Day)),
                    };
                    name_line(p, t, &format!("{mine}Level {}{when}", o.progress.level()), SMALL, Face::Semi, hue(MUTED));
                });
                let (a, b) = (tally(o, false), tally(o, true));
                let (a_holes, b_holes) = (a.holes, b.holes);
                let v = if b.holes > a.holes { b } else { a };
                let best = o.progress.bests.book(b_holes > a_holes).drive.unwrap_or(0.0);
                for (name, v) in [
                    ("rounds", o.history.len().to_string()),
                    ("average", dash(v.average.map(over))),
                    ("best drive", dash((best > 0.0).then(|| format!("{:.0} {}", u.distance(best), u.short())))),
                ] {
                    let n = if t.tall {
                        Node { flex_grow: 1.0, flex_basis: px(0), align_items: AlignItems::Center, ..col(0.0) }
                    } else {
                        Node { width: px(100.0 * t.text), align_items: AlignItems::End, ..col(0.0) }
                    };
                    p.spawn(n).with_children(|p| {
                        text(p, t, v, LEAD, Face::Slant, hue(INK));
                        text(p, t, name, SMALL, Face::Semi, hue(MUTED));
                    });
                }
                if !t.tall {
                    icon(p, t, Icon::Right, 19.0, hue(MUTED));
                }
            });
            if me {
                p.commands_mut().entity(e).insert(Begin);
            }
        }
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(10), flex_shrink: 0.0, ..row(10.0) }).with_children(|p| {
            button(p, t, Style::Main, Some(Icon::Plus), "New player", Tap::NewPlayer);
        });
        if !c.desk.files.is_empty() {
            section(p, t, "Players in files");
            for (i, f) in c.desk.files.iter().enumerate() {
                let name = f.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
                let from = f.parent().map_or(String::new(), |d| d.display().to_string());
                line(p, t, &name, &from, "Add", Tap::Import(i));
            }
        }
        let gone = c.crew.gone(c.me);
        if !gone.is_empty() {
            section(p, t, "Deleted");
            for o in gone {
                let left = crate::app::KEPT - (today() - o.gone.unwrap_or(0));
                let note = format!("Gone for good in {} day{}", left.max(0), if left == 1 { "" } else { "s" });
                line(p, t, o.called(), &note, "Bring back", Tap::Restore(o.id));
            }
        }
        text(
            p,
            t,
            "Players stay on this device. To move one to another device, open it and save it to a file, then drop the file on the game there.",
            SMALL,
            Face::Regular,
            hue(MUTED),
        );
    });
}

fn line(p: &mut Kids, t: &Theme, a: &str, b: &str, act: &str, tap: Tap) {
    p.spawn((
        Node { padding: UiRect::axes(px(16), px(8)), border_radius: round(16.0), flex_shrink: 0.0, ..row(14.0) },
        BackgroundColor(hue(WHITE)),
    ))
    .with_children(|p| {
        p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(1.0) }).with_children(|p| {
            name_line(p, t, a, BODY, Face::Bold, hue(INK));
            name_line(p, t, b, SMALL, Face::Semi, hue(MUTED));
        });
        button(p, t, Style::Off, None, act, tap);
    });
}

/// One player's numbers, alone or beside somebody else's.
fn person(p: &mut Kids, c: &Ctx, o: &Profile) {
    let t = c.t;
    let sensor = c.desk.tab == 1;
    let rival = c.desk.versus.and_then(|id| c.crew.find(c.me, id));
    sheet(p, t, "person", 1040.0, |p| {
        let known = c.crew.list(c.me);
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(8), flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
            if o.id != c.me.id {
                button(p, t, Style::Main, Some(Icon::Play), &format!("Play as {}", o.called()), Tap::PlayAs(o.id));
            }
            button(p, t, Style::Light, Some(Icon::Person), "Name and colour", Tap::Edit(o.id));
            button(p, t, Style::Light, Some(Icon::Down), "Save to a file", Tap::Export(o.id));
            if c.desk.sure == Some(o.id) {
                button(p, t, Style::Main, Some(Icon::Close), "Yes, delete", Tap::ReallyDelete(o.id));
                let e = button(p, t, Style::Light, None, "No, keep", Tap::Delete(o.id));
                p.commands_mut().entity(e).insert(Begin);
            } else {
                button(p, t, Style::Light, Some(Icon::Close), "Delete", Tap::Delete(o.id));
            }
        });
        if c.desk.sure == Some(o.id) {
            text(p, t, "You can bring a deleted player back for 30 days.", BODY, Face::Semi, hue(INK));
        }
        if known.len() > 1 {
            p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(6), flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
                text(p, t, "Beside", BODY, Face::Semi, hue(MUTED));
                for r in known.iter().filter(|r| r.id != o.id) {
                    let on = c.desk.versus == Some(r.id);
                    let n = Node {
                        padding: UiRect { left: px(5), right: px(14), top: px(4), bottom: px(4) },
                        border_radius: round(24.0),
                        ..row(8.0)
                    };
                    pad(p, if on { Style::On } else { Style::Off }, n, Tap::Versus(r.id), |p| {
                        badge(p, c, &r.golfer, r.colour, 36.0);
                        text(p, t, r.name.clone(), BODY, Face::Bold, if on { Color::WHITE } else { hue(INK) });
                    });
                }
            });
        }
        let sides = if t.tall { col(12.0) } else { Node { align_items: AlignItems::Stretch, ..row(12.0) } };
        p.spawn(Node { flex_shrink: 0.0, ..sides }).with_children(|p| {
            for x in std::iter::once(o).chain(rival) {
                let basis = if t.tall { auto() } else { px(0) };
                p.spawn(white(Node { flex_grow: 1.0, flex_basis: basis, min_width: px(0), ..col(9.0) }))
                    .with_children(|p| numbers(p, c, x, rival.map(|r| if r.id == x.id { o } else { r }), sensor));
            }
        });
    });
}

fn numbers(p: &mut Kids, c: &Ctx, o: &Profile, beside: Option<&Profile>, sensor: bool) {
    let t = c.t;
    let u = c.me.settings.units;
    let a = tally(o, sensor);
    p.spawn(row(14.0)).with_children(|p| {
        badge(p, c, &o.golfer, o.colour, 64.0);
        p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(0.0) }).with_children(|p| {
            name_line(p, t, o.called(), HEAD, Face::Slant, hue(INK));
            let won = c.book.awards.iter().filter(|x| o.progress.tier(&x.id) > 0).count();
            let s = format!("Level {}  \u{b7}  {won} of {} medals", o.progress.level(), c.book.awards.len());
            name_line(p, t, &s, SMALL + 1.0, Face::Semi, hue(MUTED));
        });
    });
    // Each round as a bar, better ones lower.
    let last: Vec<&Past> = o.history.iter().filter(|r| r.sensor == sensor && r.card.holes.len() >= 3).take(24).collect();
    if last.len() > 1 {
        let v: Vec<f64> = last.iter().map(|r| r.card.pace()).collect();
        let (lo, hi) = v.iter().fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
        p.spawn(Node { height: px(74), align_items: AlignItems::End, ..row(4.0) }).with_children(|p| {
            for (r, x) in last.iter().zip(&v).rev() {
                let share = 0.16 + 0.84 * (x - lo) / (hi - lo).max(1.0);
                let good = r.card.to_par() < 0;
                p.spawn((
                    Node {
                        flex_grow: 1.0,
                        max_width: px(20),
                        height: percent(share * 100.0),
                        border_radius: BorderRadius::top(px(5)),
                        ..default()
                    },
                    BackgroundColor(hue(if good { CORAL } else { TEAL })),
                ));
            }
        });
        let s = "Rounds, oldest first. Lower is better, red is under par.";
        text(p, t, s, SMALL, Face::Regular, hue(MUTED));
    }
    let pct = |v: Option<f64>| dash(v.map(|v| format!("{:.0}%", v * 100.0)));
    let far = |v: f64| dash((v > 0.0).then(|| format!("{:.0} {}", u.distance(v), u.short())));
    let b = beside.map(|b| tally(b, sensor));
    // More is better, fewer is better, or neither.
    let win = |mine: Option<f64>, theirs: Option<f64>, high: bool| match (mine, theirs) {
        (Some(m), Some(x)) if m != x => (m > x) == high,
        _ => false,
    };
    let get = |f: fn(&Tally) -> Option<f64>, high| win(f(&a), b.as_ref().and_then(f), high);
    let drive = |x: &Profile| x.progress.bests.book(sensor).drive;
    let trend = a.recent.zip(a.average).map(|(r, v)| r - v).filter(|d| a.rounds > 5 && d.abs() > 0.05);
    let rows = [
        ("Rounds", a.rounds.to_string(), false),
        ("Average for 18 holes", dash(a.average.map(over)), get(|x| x.average, false)),
        (
            "Last five rounds",
            {
                let v = dash(a.recent.map(over));
                trend.map_or(v.clone(), |d| format!("{v}, {}", if d < 0.0 { "getting better" } else { "a little worse" }))
            },
            get(|x| x.recent, false),
        ),
        ("Fairways hit", pct(a.fairways), get(|x| x.fairways, true)),
        ("Greens in time", pct(a.greens), get(|x| x.greens, true)),
        ("Longest drive", far(drive(o).unwrap_or(0.0)), win(drive(o), beside.and_then(drive), true)),
        ("Birdies or better", format!("{:.0}", o.progress.value(Metric::Birdies)), false),
    ];
    for (name, v, best) in rows {
        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(8.0) }).with_children(|p| {
            text(p, t, name, BODY, Face::Regular, hue(INK_SOFT));
            p.spawn(row(6.0)).with_children(|p| {
                if best {
                    icon(p, t, Icon::Star, 16.0, hue(SUN));
                }
                text(p, t, v, BODY, Face::Heavy, hue(INK));
            });
        });
    }
    let sure = Club::ALL.into_iter().filter(|x| *x != Club::Putter).filter_map(|x| Some((x.name(), o.progress.trends.get(&x)?)));
    let clubs: Vec<_> = sure
        .chain([("Any club", &o.progress.loose)])
        .filter(|x| !x.1.is_empty())
        .map(|(name, v)| (name, v.iter().map(|s| s.carry as f64).sum::<f64>() / v.len() as f64))
        .collect();
    if !clubs.is_empty() {
        text(p, t, "Carry with each club", BODY, Face::Heavy, hue(INK));
        let most = clubs.iter().map(|x| x.1).fold(60.0, f64::max);
        for (name, v) in clubs {
            p.spawn(row(10.0)).with_children(|p| {
                p.spawn(Node { width: px(112.0 * t.text), ..default() }).with_children(|p| {
                    text(p, t, name, SMALL + 1.0, Face::Semi, hue(INK));
                });
                bar(p, (v / most) as f32, 0.0, TEAL, fade(INK, 0.08), 10.0);
                p.spawn(Node { width: px(64.0 * t.text), justify_content: JustifyContent::End, ..row(0.0) }).with_children(|p| {
                    text(p, t, far(v), SMALL + 1.0, Face::Heavy, hue(INK));
                });
            });
        }
    }
}

/// Who holds what. One book at a time: on screen or with real clubs.
fn boards(p: &mut Kids, c: &Ctx, sensor: bool) {
    let t = c.t;
    let u = c.me.settings.units;
    let all = c.crew.list(c.me);
    let book = |o: &Profile| o.progress.bests.book(sensor).clone();
    // Under the rule most of them play.
    let mut rules: Vec<(String, usize)> = Vec::new();
    for o in &all {
        for k in book(o).courses.values().flat_map(|c| c.round.keys().chain(c.holes.values().flat_map(|h| h.score.keys()))) {
            match rules.iter_mut().find(|r| r.0 == *k) {
                Some(r) => r.1 += 1,
                None => rules.push((k.clone(), 1)),
            }
        }
    }
    rules.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let at = (c.desk.rule as usize).min(rules.len().saturating_sub(1));
    sheet(p, t, "boards", 1000.0, |p| {
        let Some((rule, _)) = rules.get(at) else {
            text(p, t, "Nobody has set a mark in this book yet. Go and play.", BODY, Face::Regular, hue(MUTED));
            return;
        };
        if rules.len() > 1 {
            stepper(
                p,
                t,
                "Putting",
                "Scores are kept apart for each rule.",
                &rule_name(rule, c.me.settings.units),
                Tap::Board(-1),
                Tap::Board(1),
            );
        }
        type List<'a> = (String, Vec<(&'a Profile, f64)>, bool, Box<dyn Fn(f64) -> String>);
        let mut lists: Vec<List> = Vec::new();
        let of = |f: &dyn Fn(&Marks) -> Option<f64>| -> Vec<(&Profile, f64)> {
            all.iter().filter_map(|o| Some((*o, f(o.progress.bests.book(sensor))?))).collect()
        };
        let score = |v: f64| format!("{v:.0}");
        for course in &c.book.courses {
            let par: u32 = course.holes.iter().map(|h| h.par).sum();
            let v = of(&|m| m.courses.get(&course.id)?.round.get(rule).map(|v| *v as f64));
            let say = move |v: f64| format!("{v:.0}  ({})", par_text(v as i32 - par as i32));
            lists.push((course.name.clone(), v, false, Box::new(say)));
            if course.holes.len() == 18 {
                lists.push((
                    "Front nine".into(),
                    of(&|m| m.courses.get(&course.id)?.front.get(rule).map(|v| *v as f64)),
                    false,
                    Box::new(score),
                ));
                lists.push((
                    "Back nine".into(),
                    of(&|m| m.courses.get(&course.id)?.back.get(rule).map(|v| *v as f64)),
                    false,
                    Box::new(score),
                ));
            }
        }
        let far = move |v: f64| format!("{:.0} {}", u.distance(v), u.short());
        lists.push(("Longest drive".into(), of(&|m| m.drive), true, Box::new(far)));
        lists.push(("Closest to the pin".into(), of(&|m| m.pin), false, Box::new(move |v| What::Pin.value(v, u, false))));
        lists.push(("Fastest ball".into(), of(&|m| m.ball_speed), true, Box::new(move |v| u.speed(v))));
        p.spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Stretch,
            row_gap: px(12),
            flex_shrink: 0.0,
            ..row(12.0)
        })
        .with_children(|p| {
            for (name, mut v, high, say) in lists {
                if v.is_empty() {
                    continue;
                }
                v.sort_by(|a, b| if high { b.1.total_cmp(&a.1) } else { a.1.total_cmp(&b.1) });
                p.spawn(white(Node { flex_grow: 1.0, flex_basis: px(290), min_width: px(270), ..col(8.0) })).with_children(|p| {
                    text(p, t, name, LEAD, Face::Slant, hue(INK));
                    for (i, (o, x)) in v.iter().take(5).enumerate() {
                        p.spawn(row(10.0)).with_children(|p| {
                            text(p, t, (i + 1).to_string(), BODY, Face::Heavy, hue(if i == 0 { CORAL } else { MUTED }));
                            badge(p, c, &o.golfer, o.colour, 34.0);
                            p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..default() })
                                .with_children(|p| name_line(p, t, &o.name, BODY, Face::Bold, hue(INK)));
                            text(p, t, say(*x), BODY + 1.0, Face::Heavy, hue(INK));
                        });
                    }
                });
            }
        });
        // Who holds each hole.
        for course in &c.book.courses {
            section(p, t, &format!("{}, hole by hole", course.name));
            for (i, h) in course.holes.iter().enumerate() {
                let best = |high: bool, f: &dyn Fn(&HoleMarks) -> Option<f64>| {
                    all.iter()
                        .filter_map(|o| Some((*o, f(o.progress.bests.book(sensor).hole(&course.id, i as u32)?)?)))
                        .reduce(|a, b| if (b.1 > a.1) == high && b.1 != a.1 { b } else { a })
                };
                let cells = [
                    (best(false, &|h| h.score.get(rule).map(|v| *v as f64)), What::HoleScore, "score"),
                    (best(true, &|h| h.drive), What::HoleDrive, "drive"),
                    (best(false, &|h| h.pin), What::HolePin, "closest"),
                ];
                if cells.iter().all(|x| x.0.is_none()) {
                    continue;
                }
                hole_line(p, t, i, h.par, |p| {
                    for (x, what, name) in &cells {
                        p.spawn(Node { width: cell_width(t, if t.small { 176.0 } else { 220.0 }), min_width: px(0), ..row(8.0) })
                            .with_children(|p| {
                                let Some((o, v)) = x else { return };
                                badge(p, c, &o.golfer, o.colour, 34.0);
                                p.spawn(Node { min_width: px(0), ..col(0.0) }).with_children(|p| {
                                    text(p, t, what.value(*v, u, false), BODY + 1.0, Face::Heavy, hue(INK));
                                    name_line(p, t, &format!("{name}, {}", o.name), SMALL, Face::Semi, hue(MUTED));
                                });
                            });
                    }
                });
            }
        }
    });
}

/// How wide a cell of [`hole_line`] is. Upright three of them share a line under the number of the hole.
pub fn cell_width(t: &Theme, usual: f32) -> Val {
    if t.tall { percent(31) } else { px(usual) }
}

/// A row for one hole: number, par, and whatever goes beside them.
pub fn hole_line(p: &mut Kids, t: &Theme, i: usize, par: u32, fill: impl FnOnce(&mut Kids)) {
    p.spawn((
        Node {
            padding: UiRect::axes(px(12), px(6)),
            border_radius: round(14.0),
            flex_shrink: 0.0,
            flex_wrap: if t.tall { FlexWrap::Wrap } else { FlexWrap::NoWrap },
            row_gap: px(6),
            ..row(if t.tall { 8.0 } else { 14.0 })
        },
        BackgroundColor(hue(WHITE)),
    ))
    .with_children(|p| {
        p.spawn((
            Node {
                width: px(40),
                height: px(40),
                justify_content: JustifyContent::Center,
                border_radius: round(12.0),
                flex_shrink: 0.0,
                ..row(0.0)
            },
            slope(0xFF7467, 0xF2463A),
        ))
        .with_children(|p| {
            text(p, t, (i + 1).to_string(), LEAD / t.text.max(1.0), Face::Slant, Color::WHITE);
        });
        p.spawn(Node { flex_grow: 1.0, flex_basis: if t.tall { percent(75) } else { auto() }, ..default() }).with_children(|p| {
            text(p, t, format!("Par {par}"), BODY, Face::Semi, hue(MUTED));
        });
        fill(p);
    });
}
