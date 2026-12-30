// SPDX-License-Identifier: Apache-2.0
//! The games of the range and the places to practise: which one, how hard and who plays, and the card at the end.

use super::{
    Begin, Ctx, Opt, Style, Tap,
    course::{door, fill, soft_scroller},
    draw::Icon,
    kit::*,
    menus::{full, margins, note, section, shade, sheet, top, yes},
    players::{badge, name_line},
};
use crate::app::{Round, Screen};
use bevy::prelude::*;
use fairwhirl_core::{
    games::{Grade, Sport},
    help::Help,
    units::Units,
};

/// What somebody has done in a game.
pub fn score(u: Units, sport: Sport, v: Option<f64>) -> String {
    match (sport, v) {
        (_, None) => "\u{2013}".into(),
        (Sport::Boats, Some(v)) => format!("{v:.0} boat{}", if v == 1.0 { "" } else { "s" }),
        (Sport::Drive, Some(v)) => format!("{:.0} {}", u.distance(v), u.short()),
        (Sport::Pin, Some(0.0)) => "Holed".into(),
        (Sport::Pin, Some(v)) => u.putt(v),
        (_, Some(v)) => format!("{v:.0} point{}", if v == 1.0 { "" } else { "s" }),
    }
}

/// The help of a player for real balls, in a few words.
pub fn help_words(h: &Help) -> String {
    let mut out: Vec<&str> = Vec::new();
    if h.curve != default() {
        out.push("less curve");
    }
    if h.power != default() {
        out.push("more power");
    }
    if h.putts {
        out.push("straighter putts");
    }
    if h.lies.is_some() {
        out.push("rough and sand of your own");
    }
    if out.is_empty() {
        return "Off. Every ball flies as you hit it.".into();
    }
    let s = out.join(", ");
    format!("{}{}. No records.", s[..1].to_uppercase(), &s[1..])
}

fn sign(s: Sport) -> Icon {
    match s {
        Sport::Rings => Icon::Target,
        Sport::Boats => Icon::Boat,
        Sport::Pin => Icon::Flag,
        Sport::Drive => Icon::Wood,
        Sport::Approach => Icon::Iron,
        Sport::Zone => Icon::Wedge,
        Sport::Chips => Icon::Hybrid,
        Sport::Putts => Icon::Putter,
    }
}

/// The page a game was chosen on, and what the way back to it is called.
pub fn page_of(s: Sport) -> (&'static str, Screen) {
    if s.is_drill() { ("Practice", Screen::Drills) } else { ("Games", Screen::Games) }
}

/// The places to practise that are no drill.
pub const PLACES: [(Icon, &str, &str); 2] = [
    (Icon::Swing, "The range", "As many balls as you like: at flags, at a painted ring or down a fairway."),
    (Icon::Flag, "Chip and putt", "Beside a green. Play until the ball is in, then again from another place."),
];

pub fn games(p: &mut Kids, c: &Ctx) {
    let one = |(i, s): (usize, Sport)| (sign(s), s.label(), s.note(), Tap::Sport(i), c.desk.sport == s);
    page(p, c, "Games", Sport::GAMES.into_iter().enumerate().map(one).collect(), Some(c.desk.sport));
}

pub fn drills(p: &mut Kids, c: &Ctx) {
    let drills = Sport::DRILLS.map(|s| (sign(s), s.label(), s.note()));
    let one = |(i, (icon, label, note))| (icon, label, note, Tap::Place(i), c.desk.place == i);
    page(p, c, "Practice", PLACES.into_iter().chain(drills).enumerate().map(one).collect(), c.desk.drill());
}

/// What can be chosen, and below it all that belongs to a game with points.
fn page(p: &mut Kids, c: &Ctx, title: &str, tiles: Vec<(Icon, &str, &str, Tap, bool)>, sport: Option<Sport>) {
    let t = c.t;
    let s = &c.me.settings;
    let real = s.hits_real(c.desk.line.len());
    shade(p, t, Side::Top, 0.5, 60.0);
    full(p, t, Node { ..col(14.0) }, |p| {
        top(p, t, title, |p| {
            let go = match (sport, c.desk.place) {
                (Some(_), _) => Tap::Contest,
                (None, 0) => Tap::Range,
                _ => Tap::Green,
            };
            let e = button(p, t, Style::Main, Some(Icon::Play), "Play", go);
            p.commands_mut().entity(e).insert(Begin);
            if t.tall {
                fill(p, e);
            }
        });
        sheet(p, t, if title == "Games" { "games" } else { "drills" }, 860.0, |p| {
            let part = |wide: f32| Node {
                width: percent(if t.tall { 100.0 } else { wide }),
                flex_grow: 1.0,
                padding: UiRect::axes(px(14), px(10)),
                border_radius: round(18.0),
                ..row(12.0)
            };
            let wrap = Node { flex_wrap: FlexWrap::Wrap, row_gap: px(8), flex_shrink: 0.0, ..row(8.0) };
            p.spawn(Node { align_items: AlignItems::Stretch, ..wrap }).with_children(|p| {
                for (sign, label, words, tap, on) in tiles {
                    let ink = if on { Color::WHITE } else { hue(INK) };
                    pad(p, if on { Style::On } else { Style::Light }, part(48.0), tap, |p| {
                        icon(p, t, sign, 34.0, ink);
                        p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(1.0) }).with_children(|p| {
                            text(p, t, label, LEAD, Face::Heavy, ink);
                            text(p, t, words, SMALL, Face::Semi, ink.with_alpha(0.78));
                        });
                    });
                }
            });
            let Some(sport) = sport else { return };
            p.spawn(Node { align_items: AlignItems::Stretch, flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
                for (i, grade) in Grade::ALL.into_iter().enumerate() {
                    let on = c.desk.grade == grade;
                    let ink = if on { Color::WHITE } else { hue(INK) };
                    let n = Node {
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        min_width: px(0),
                        min_height: px(60),
                        padding: UiRect::axes(px(8), px(8)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border_radius: round(18.0),
                        ..col(1.0)
                    };
                    pad(p, if on { Style::On } else { Style::Light }, n, Tap::Grade(i), |p| {
                        text(p, t, grade.label(), LEAD, Face::Heavy, ink);
                        let best = c.me.games.of(sport, grade, real);
                        let words = best.map_or("No mark yet".into(), |b| format!("Best {}", score(s.units, sport, Some(b))));
                        let e = text(p, t, words, SMALL, Face::Semi, ink.with_alpha(0.78));
                        p.commands_mut().entity(e).insert(TextLayout::justify(Justify::Center));
                    });
                }
            });
            note(p, t, &differs(s.units, sport, c.desk.grade));
            let n = Node { padding: UiRect::axes(px(12), px(8)), min_height: px(60), border_radius: round(18.0), ..row(10.0) };
            pad(p, Style::Off, Node { flex_shrink: 0.0, ..n }, Tap::Go(Screen::Who), |p| {
                // More than four stand in two rows.
                let n = Node { flex_wrap: FlexWrap::Wrap, row_gap: px(5), max_width: px(180), flex_shrink: 0.0, ..row(5.0) };
                p.spawn(n).with_children(|p| {
                    for s in &c.desk.line {
                        let Some(o) = c.crew.find(c.me, s.who) else { continue };
                        badge(p, c, &s.golfer, o.colour, if c.desk.line.len() > 4 { 34.0 } else { 40.0 });
                    }
                });
                p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(0.0) }).with_children(|p| {
                    let many = c.desk.line.len();
                    let one = c.desk.line.first().and_then(|s| c.crew.find(c.me, s.who)).unwrap_or(c.me);
                    let who = if many > 1 { format!("{many} players") } else { one.called().to_string() };
                    name_line(p, t, &who, BODY, Face::Heavy, hue(INK));
                    text(p, t, format!("Up to {} can play.", fairwhirl_core::group::MOST), SMALL, Face::Semi, hue(MUTED));
                });
                icon(p, t, Icon::Right, 19.0, hue(INK));
            });
            let how = "No caddie, no marks, and nobody's real balls are helped.";
            stepper(p, t, "No help for anybody", how, yes(s.house.bare), Tap::Set(Opt::Bare, -1), Tap::Set(Opt::Bare, 1));
            if real {
                let words = if s.house.bare { "Off for everybody.".into() } else { help_words(&s.help) };
                door(p, t, "Help for real balls", &words, Tap::Go(Screen::Settings));
            }
        });
    });
}

/// What makes this grade harder than the one before.
fn differs(u: Units, sport: Sport, grade: Grade) -> String {
    let far = |m: f64| format!("{:.0} {}", u.distance(m), u.short());
    // The distances of the rings are such numbers, too.
    let five = |m: f64| (u.distance(m) / 5.0).round() * 5.0;
    match sport {
        Sport::Rings => {
            let (near, long) = grade.rings();
            format!("Rings between {} and {} {}.", five(near), five(long), u.short())
        }
        Sport::Drive => format!("A fairway {} wide.", far(grade.lane())),
        Sport::Pin => format!("The flag at {}.", far(grade.flag().1 as f64 * fairwhirl_core::units::YARD)),
        Sport::Boats => match grade {
            Grade::Easy => "Boats that lie still. Come down close enough and they sink.".into(),
            Grade::Medium => "Boats that move slowly, and further out.".into(),
            Grade::Hard => "Fast boats, far out. Aim a little ahead of them.".into(),
        },
        Sport::Approach | Sport::Zone => {
            let (near, long) = grade.way(sport);
            format!("From {} to {} {}.", five(near), five(long), u.short())
        }
        Sport::Chips => {
            let from =
                grade.of("From the fairway", "From the fairway, the rough and the sand", "Mostly from the rough and the sand");
            format!("{from}. {}", worth(u, grade.reach(sport, 0.0)))
        }
        Sport::Putts => {
            let (near, long) = grade.way(sport);
            format!("From {} to {}. {}", u.putt(near), u.putt(long), worth(u, grade.reach(sport, 0.0)))
        }
    }
}

/// How near a ball has to stop for a point.
fn worth(u: Units, m: f64) -> String {
    format!("Points for a ball within {}.", u.putt(m))
}

/// The card at the end of a game.
pub fn results(p: &mut Kids, c: &Ctx, r: &Round) {
    let t = c.t;
    let Some(k) = &r.contest else { return };
    let (other, page) = page_of(k.sport);
    let u = c.me.settings.units;
    let low = t.small || t.tall;
    shade(p, t, Side::Right, 0.5, 70.0);
    p.spawn(Node { width: percent(100), height: percent(100), padding: margins(t), ..col(12.0) }).with_children(|p| {
        top(p, t, k.sport.label(), |p| {
            if t.tall {
                let e = button(p, t, Style::Main, Some(Icon::Replay), "Once more", Tap::Again);
                p.commands_mut().entity(e).insert(Begin);
                fill(p, e);
            } else {
                button(p, t, Style::Light, Some(Icon::Target), other, Tap::Go(page));
            }
        });
        p.spawn(Node {
            flex_grow: 1.0,
            min_height: px(0),
            justify_content: if t.tall { JustifyContent::Center } else { JustifyContent::End },
            align_items: if t.tall { AlignItems::End } else { AlignItems::Center },
            ..row(0.0)
        })
        .with_children(|p| {
            p.spawn((
                Node {
                    width: px(if t.small { 440.0 } else { 540.0 }),
                    max_width: percent(100),
                    max_height: percent(if t.tall { 66 } else { 100 }),
                    padding: UiRect::all(px(if low { 14.0 } else { 26.0 })),
                    border_radius: round(28.0),
                    ..col(if low { 9.0 } else { 15.0 })
                },
                paper(),
                Solid,
                Enter(Vec2::new(90.0, 0.0), 0.05),
            ))
            .with_children(|p| {
                let places = k.places();
                let winners = places.iter().filter(|x| x.1 == 1).count();
                let first = &r.players[r.winner()];
                p.spawn(row(14.0)).with_children(|p| {
                    badge(p, c, &first.golfer, first.colour, if low { 54.0 } else { 74.0 });
                    p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(1.0) }).with_children(|p| {
                        let head = match r.players.len() {
                            1 => first.name.clone(),
                            _ if winners > 1 => "All square".into(),
                            _ => format!("{} wins", first.name),
                        };
                        text(p, t, head, if low { 26.0 } else { 34.0 }, Face::Slant, hue(INK));
                        text(p, t, k.grade.label(), SMALL + 1.0, Face::Semi, hue(MUTED));
                    });
                });
                soft_scroller(p, t, "results", 9.0, |p| {
                    for (i, place) in &places {
                        let (x, sheet) = (&r.players[*i], &k.sheets[*i]);
                        p.spawn((
                            Node {
                                padding: UiRect::axes(px(14), px(9)),
                                border_radius: round(16.0),
                                flex_shrink: 0.0,
                                ..row(12.0)
                            },
                            BackgroundColor(hue(WHITE)),
                        ))
                        .with_children(|p| {
                            if places.len() > 1 {
                                text(p, t, place.to_string(), LEAD, Face::Slant, hue(MUTED));
                                badge(p, c, &x.golfer, x.colour, 40.0);
                            }
                            p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(1.0) }).with_children(
                                |p| {
                                    name_line(p, t, &x.name, BODY, Face::Heavy, hue(INK));
                                    let hits = sheet.balls.iter().filter(|b| b.points > 0 || b.metres.is_some()).count();
                                    let balls = sheet.balls.len();
                                    let words = match k.sport {
                                        Sport::Boats => format!("{balls} ball{}", if balls == 1 { "" } else { "s" }),
                                        Sport::Rings => format!("{hits} of {balls} in the rings"),
                                        Sport::Drive => format!("{hits} of {balls} on the fairway"),
                                        Sport::Pin => format!("{hits} of {balls} on dry land"),
                                        _ => {
                                            let holed = sheet.balls.iter().filter(|b| b.metres == Some(0.0)).count();
                                            format!("{holed} of {balls} holed")
                                        }
                                    };
                                    text(p, t, words, SMALL, Face::Semi, hue(MUTED));
                                    if sheet.helped {
                                        text(p, t, "With help, so it is no best mark.", SMALL, Face::Semi, hue(MUTED));
                                    }
                                },
                            );
                            p.spawn(Node { align_items: AlignItems::End, flex_shrink: 0.0, ..col(3.0) }).with_children(|p| {
                                let e = text(p, t, score(u, k.sport, k.score(*i)), HEAD, Face::Slant, hue(INK));
                                p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                                if sheet.best {
                                    chip(p, t, Some(Icon::Star), "New best", hue(SUN), hue(INK));
                                }
                            });
                        });
                    }
                    // The mark that still stands, for whoever plays alone.
                    let sheet = &k.sheets[0];
                    let best = c.me.games.of(k.sport, k.grade, sheet.real).filter(|_| places.len() == 1 && !sheet.best);
                    if let Some(b) = best {
                        note(p, t, &format!("Your best: {}", score(u, k.sport, Some(b))));
                    }
                });
                let e = p.spawn(Node { justify_content: JustifyContent::End, flex_shrink: 0.0, ..row(12.0) }).id();
                p.commands_mut().entity(e).with_children(|p| {
                    if t.tall {
                        let e = button(p, t, Style::Light, Some(Icon::Target), other, Tap::Go(page));
                        fill(p, e);
                        return;
                    }
                    button(p, t, Style::Light, Some(Icon::Home), "Home", Tap::Go(Screen::Home));
                    let e = button(p, t, Style::Main, Some(Icon::Replay), "Once more", Tap::Again);
                    p.commands_mut().entity(e).insert(Begin);
                });
            });
        });
    });
}

/// The choices of one player for real balls. They are on the first page of the settings.
pub fn help(p: &mut Kids, c: &Ctx) {
    let (t, h) = (c.t, &c.me.settings.help);
    section(p, t, "Help for real balls");
    note(p, t, "Off as it comes. A ball with help is marked, and it never counts for a record.");
    let mut one = |label: &str, note: &str, value: &str, o: Opt| {
        stepper(p, t, label, note, value, Tap::Set(o, -1), Tap::Set(o, 1));
    };
    one("Curve", "How much of a slice or a hook is left.", h.curve.label(), Opt::HelpCurve);
    one("Power", "The ball leaves faster than you hit it.", h.power.label(), Opt::HelpPower);
    let how = format!("Up to {:.0} degrees off line. More than that stays.", fairwhirl_core::help::PULLED);
    one("Putts pulled straight", &how, yes(h.putts), Opt::HelpPutts);
    one("Rough and sand", "What they cost you alone.", h.lies.map_or("As for all", |l| l.label()), Opt::HelpLies);
}

#[cfg(test)]
mod tests {
    use super::*;
    use fairwhirl_core::{ground::Lies, help::Curve};

    #[test]
    fn a_score_is_said_in_the_units_of_the_player() {
        let say = |s, v| score(Units::Metres, s, Some(v));
        assert_eq!(
            [say(Sport::Rings, 125.0), say(Sport::Boats, 1.0), say(Sport::Drive, 210.4)],
            ["125 points", "1 boat", "210 m"]
        );
        assert_eq!(score(Units::Yards, Sport::Drive, Some(210.4)), "230 yd");
        assert_eq!(score(Units::Yards, Sport::Pin, None), "\u{2013}");
        assert_eq!(say(Sport::Pin, 0.0), "Holed");
    }

    #[test]
    fn the_help_of_a_player_is_named_and_that_it_is_no_record() {
        assert_eq!(help_words(&Help::default()), "Off. Every ball flies as you hit it.");
        let h = Help { curve: Curve::Half, putts: true, lies: Some(Lies::Off), ..default() };
        assert_eq!(help_words(&h), "Less curve, straighter putts, rough and sand of your own. No records.");
    }
}
