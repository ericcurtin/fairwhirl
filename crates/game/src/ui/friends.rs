// SPDX-License-Identifier: Apache-2.0
//! Several people in one round: what counts between them, their teams, and how it stands.

use super::{
    Begin, Ctx, Desk, Opt, Style, Tap,
    course::{fill, score},
    draw::Icon,
    first_name,
    kit::*,
    menus::{full, note, section, shade, sheet, top, yes},
    players::{badge, name_line},
};
use crate::{
    app::{CREW, Mode, Player, Round},
    play::friends::measure,
};
use bevy::prelude::*;
use fairwhirl_core::{
    group::{Count, Friends, Small, Tally},
    units::Units,
};

/// What is not as usual, in a few words.
pub fn words(f: &Friends, players: usize) -> String {
    let mut out: Vec<String> = Vec::new();
    if f.count != Count::Strokes {
        out.push(f.count.label().into());
    }
    match f.sides(players) {
        0 => {}
        n => out.push(format!("{n} teams")),
    }
    if f.small {
        out.push("small contests".into());
    }
    if f.stake > 0 {
        out.push(format!("{} at stake", points(f.stake as i32)));
    }
    match out.as_slice() {
        [] => "Everybody for themselves".into(),
        [one] if f.small => format!("{}{}", one[..1].to_uppercase(), &one[1..]),
        _ => out.join(", "),
    }
}

fn points(n: i32) -> String {
    format!("{n} point{}", if n.abs() == 1 { "" } else { "s" })
}

/// What is won and lost, with its sign.
fn gain(n: i32) -> String {
    match n {
        0 => "0".into(),
        n if n > 0 => format!("+{n}"),
        n => format!("\u{2212}{}", -n),
    }
}

impl Desk {
    /// Several who play for the same thing next, and not a match.
    pub fn group(&self) -> bool {
        self.mode == Mode::Stroke && self.line.len() > 1 && !(self.line.len() == 2 && self.against == Some(0))
    }
    /// The team of everybody in the line-up, by turns until somebody is moved.
    pub fn sorted(&self, f: &Friends) -> Vec<u8> {
        let sides = f.sides(self.line.len());
        if sides == 0 {
            return vec![];
        }
        let usual = |i: usize| (i % sides as usize) as u8;
        let of = |(i, who): (usize, u64)| self.teams.iter().find(|t| t.0 == who).map_or(usual(i), |t| t.1);
        let all: Vec<u8> = self.line.iter().map(|s| s.who).enumerate().map(of).collect();
        // A team without anybody is none.
        if (0..sides).all(|t| all.contains(&t)) && all.iter().all(|t| *t < sides) {
            all
        } else {
            (0..all.len()).map(usual).collect()
        }
    }
    /// Into the next team. The last one of a team stays, and then nothing happens.
    pub fn send(&mut self, who: u64, f: &Friends) -> bool {
        let (sides, mut all) = (f.sides(self.line.len()), self.sorted(f));
        let Some(i) = self.line.iter().position(|s| s.who == who).filter(|_| sides > 1) else { return false };
        if all.iter().filter(|t| **t == all[i]).count() < 2 {
            return false;
        }
        all[i] = (all[i] + 1) % sides;
        self.teams = self.line.iter().map(|s| s.who).zip(all).collect();
        true
    }
}

pub fn friends(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let f = &c.me.settings.friends;
    let many = c.desk.line.len();
    shade(p, t, Side::Top, 0.5, 60.0);
    full(p, t, Node { ..col(14.0) }, |p| {
        top(p, t, "Playing together", |p| {
            let e = button(p, t, Style::Main, Some(Icon::Play), "Tee off", Tap::Start);
            p.commands_mut().entity(e).insert(Begin);
            if t.tall {
                fill(p, e);
            }
        });
        sheet(p, t, "friends", 860.0, |p| {
            section(p, t, "What you play for");
            note(p, t, "It holds for rounds with two or more people until you change it, but not for a match.");
            let mut one = |label: &str, note: &str, value: &str, o: Opt| {
                stepper(p, t, label, note, value, Tap::Set(o, -1), Tap::Set(o, 1));
            };
            one("What counts", f.count.note(), f.count.label(), Opt::Count);
            let how = "On par 3s the ball on the green nearest to the pin, on par 5s the longest drive on the fairway.";
            one("Small contests", how, yes(f.small), Opt::Small);
            let how = match f.count {
                Count::Skins => "Only points, never money. For each skin the winner gets them from every other side.",
                _ => "Only points, never money. The winner of the round gets them from every other side.",
            };
            let how = if f.small { format!("{how} The same for each small contest.") } else { how.into() };
            let stake = if f.stake == 0 { "Nothing".into() } else { points(f.stake as i32) };
            one("Points at stake", &how, &stake, Opt::Stake);
            let sides = f.sides(many);
            let how = if Friends::most(many) == 0 {
                "For three people or more."
            } else {
                "On each hole the best score of a team counts."
            };
            let value = if sides == 0 { "None".into() } else { sides.to_string() };
            one("Teams", how, &value, Opt::Sides);
            if sides > 0 {
                note(p, t, "Press a player to move them to the next team.");
            }
            let of = c.desk.sorted(f);
            for i in 0..sides {
                team(p, c, i, &of);
            }
        });
    });
}

/// One team: its colour and name, and who is in it.
fn team(p: &mut Kids, c: &Ctx, i: u8, of: &[u8]) {
    let t = c.t;
    let team = c.me.settings.friends.team(i as usize);
    let n = Node { padding: UiRect::all(px(12)), border_radius: round(18.0), flex_shrink: 0.0, ..col(10.0) };
    p.spawn((n, BackgroundColor(hue(WHITE)))).with_children(|p| {
        let n = Node { padding: UiRect::axes(px(12), px(8)), min_height: px(t.touch(48.0)), ..row(10.0) };
        pad(p, Style::Off, n, Tap::Team(i), |p| {
            dot(p, team.colour, 22.0);
            p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..row(0.0) })
                .with_children(|p| name_line(p, t, &team.name, LEAD, Face::Heavy, hue(INK)));
            icon(p, t, Icon::Right, 19.0, hue(MUTED));
        });
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(8), ..row(8.0) }).with_children(|p| {
            for (s, _) in c.desk.line.iter().zip(of).filter(|x| *x.1 == i) {
                let Some(o) = c.crew.find(c.me, s.who) else { continue };
                let n = Node {
                    padding: UiRect { left: px(6), right: px(14), top: px(5), bottom: px(5) },
                    min_height: px(t.touch(46.0)),
                    max_width: percent(100),
                    border_radius: round(23.0),
                    ..row(8.0)
                };
                pad(p, Style::Light, n, Tap::Move(s.who), |p| {
                    badge(p, c, &s.golfer, team.colour, 36.0);
                    name_line(p, t, o.called(), BODY, Face::Bold, hue(INK));
                });
            }
        });
    });
}

fn dot(p: &mut Kids, colour: u8, s: f32) {
    p.spawn((
        Node { width: px(s), height: px(s), border_radius: round(s), flex_shrink: 0.0, ..default() },
        BackgroundColor(hue(CREW[colour as usize % CREW.len()])),
    ));
}

/// Everybody's score on the hole that is over, and how it stands.
pub fn hole(p: &mut Kids, c: &Ctx, r: &Round) {
    let t = c.t;
    // In teams the sum of each player says little. How the teams stand is below.
    let tally = r.tally().filter(|_| r.special());
    let many = r.players.len();
    let stands = |i: usize, pl: &Player| match &tally {
        // Of eight the names need the room, and the headline says what it is.
        Some(y) if !r.in_teams() && many > 4 => y.worth[y.side(i)].to_string(),
        Some(y) if !r.in_teams() => y.count.short(y.worth[y.side(i)]),
        _ => fairwhirl_core::round::par_text(pl.card.to_par()),
    };
    // Eight have to fit on a phone: smaller, and sideways two beside each other.
    let pairs = if many > 4 && t.small { 2 } else { 1 };
    let all: Vec<_> = r.players.iter().enumerate().collect();
    p.spawn(col(if many > 4 { 5.0 } else { 10.0 })).with_children(|p| {
        for line in all.chunks(pairs) {
            p.spawn(row(14.0)).with_children(|p| {
                for (i, pl) in line {
                    let n =
                        Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..row(if many > 4 { 7.0 } else { 10.0 }) };
                    p.spawn(n).with_children(|p| {
                        badge(p, c, &pl.golfer, pl.colour, if many > 4 { 32.0 } else { 48.0 });
                        p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(0.0) }).with_children(|p| {
                            let size = if many > 4 { BODY } else { LEAD };
                            name_line(p, t, if many > 4 { first_name(&pl.name) } else { &pl.name }, size, Face::Heavy, hue(INK));
                            if let Some(h) = pl.last().filter(|_| many < 5) {
                                text(p, t, fairwhirl_core::round::score_name(h.score, h.par), SMALL, Face::Semi, hue(MUTED));
                            }
                        });
                        score(p, t, pl.last(), if many > 4 { 30.0 } else { 42.0 });
                        let n = Node { min_width: px(30), justify_content: JustifyContent::End, flex_shrink: 0.0, ..row(0.0) };
                        p.spawn(n).with_children(|p| {
                            let size = if many > 4 { BODY } else { LEAD };
                            let e = text(p, t, stands(*i, pl), size, Face::Heavy, hue(INK));
                            p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                        });
                    });
                }
            });
        }
    });
    let Some(tally) = r.tally() else { return };
    if r.in_teams() {
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(4), ..row(14.0) }).with_children(|p| {
            for (s, side) in tally.sides.iter().enumerate() {
                p.spawn(row(6.0)).with_children(|p| {
                    dot(p, r.players[side[0]].colour, 13.0);
                    let said = format!("{}  {}", r.side_name(side), tally.count.short(tally.worth[s]));
                    text(p, t, said, BODY, Face::Heavy, hue(INK));
                });
            }
        });
    }
    let last = tally.holes >= r.plan.holes;
    for said in [skin(r, &tally, last), small(r, tally.holes, c.me.settings.units)].into_iter().flatten() {
        p.spawn(row(8.0)).with_children(|p| {
            icon(p, t, Icon::Star, 17.0, hue(CORAL));
            text(p, t, said, BODY, Face::Bold, hue(INK_SOFT));
        });
    }
}

/// Who won the skin, or what the next hole is worth.
fn skin(r: &Round, y: &Tally, last: bool) -> Option<String> {
    (y.count == Count::Skins && y.holes > 0).then(|| match y.skin {
        Some((s, n)) => {
            let who = r.side_name(&y.sides[s]);
            let win = if r.in_teams() { "win" } else { "wins" };
            if n == 1 { format!("{who} {win} the skin") } else { format!("{who} {win} {n} skins") }
        }
        None if last => "Shared, so nobody gets the skin".into(),
        None => format!("Shared. The next hole is worth {} skins", y.riding),
    })
}

/// Who won the small contest of the last hole.
fn small(r: &Round, holes: usize, units: Units) -> Option<String> {
    let won = r.small_ones().pop().filter(|w| w.hole + 1 == holes)?;
    Some(format!("{}: {}", won.small.label(), by(r, won.small, won.by, units)))
}

fn by(r: &Round, small: Small, by: Option<(usize, f64)>, units: Units) -> String {
    by.map_or("nobody".into(), |(i, far)| format!("{}, {}", first_name(&r.players[i].name), measure(small, far, units)))
}

/// Who has won, for a headline.
pub fn head(r: &Round, tally: &Tally) -> String {
    let first = tally.first();
    let name = |s: &usize| r.side_name(&tally.sides[*s]);
    match first.as_slice() {
        [] => "Nobody has won".into(),
        [one] => format!("{} {}", name(one), if r.in_teams() { "win" } else { "wins" }),
        [a, b] => format!("{} and {} are level", name(a), name(b)),
        more => format!("{} are level", more.len()),
    }
}

/// After the round: the place of each side, what they have, and what they won or lost.
pub fn table(p: &mut Kids, c: &Ctx, r: &Round) {
    let t = c.t;
    let Some(tally) = r.tally() else { return };
    let stakes = r.stakes();
    if r.special() || stakes.is_some() {
        let mut order: Vec<usize> = (0..tally.sides.len()).collect();
        order.sort_by_key(|s| tally.place(*s));
        let n = Node { flex_shrink: 0.0, padding: UiRect::axes(px(12), px(8)), border_radius: round(16.0), ..col(5.0) };
        p.spawn((n, BackgroundColor(hue(WHITE)))).with_children(|p| {
            for s in order {
                let side = &tally.sides[s];
                p.spawn(row(9.0)).with_children(|p| {
                    text(p, t, tally.place(s).to_string(), BODY, Face::Slant, hue(MUTED));
                    dot(p, r.players[side[0]].colour, 14.0);
                    p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..row(0.0) })
                        .with_children(|p| name_line(p, t, &r.side_name(side), BODY, Face::Heavy, hue(INK)));
                    let e = text(p, t, tally.count.short(tally.worth[s]), BODY, Face::Heavy, hue(INK));
                    p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                    if let Some(all) = &stakes {
                        let n = Node { min_width: px(56), justify_content: JustifyContent::End, flex_shrink: 0.0, ..row(0.0) };
                        p.spawn(n).with_children(|p| {
                            let ink = if all[s] > 0 { CORAL } else { MUTED };
                            text(p, t, gain(all[s]), BODY, Face::Heavy, hue(ink));
                        });
                    }
                });
            }
            if stakes.is_some() {
                text(p, t, "On the right the points that were at stake.", SMALL, Face::Semi, hue(MUTED));
            }
        });
    }
    let all = r.small_ones();
    if !all.is_empty() {
        let holes = c.book.course(r.plan.course).holes.len();
        p.spawn(Node { flex_shrink: 0.0, ..col(3.0) }).with_children(|p| {
            for w in all {
                let hole = r.plan.at(w.hole, holes) + 1;
                let said = format!("{}, hole {hole}: {}", w.small.label(), by(r, w.small, w.by, c.me.settings.units));
                text(p, t, said, BODY, Face::Bold, hue(INK_SOFT));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Seat;

    #[test]
    fn the_door_says_what_you_play_for() {
        let mut f = Friends::default();
        assert_eq!(words(&f, 4), "Everybody for themselves");
        f.small = true;
        assert_eq!(words(&f, 4), "Small contests");
        (f.count, f.sides, f.stake) = (Count::Points, 2, 5);
        assert_eq!(words(&f, 4), "Stableford, 2 teams, small contests, 5 points at stake");
        assert_eq!(words(&f, 2), "Stableford, small contests, 5 points at stake");
    }

    #[test]
    fn nobody_is_without_a_team_and_no_team_without_players() {
        let seat = |who| Seat { who, golfer: "juno".into() };
        let mut d = Desk { line: (1..=5).map(seat).collect(), ..default() };
        let f = Friends { sides: 2, ..default() };
        assert_eq!(d.sorted(&f), [0, 1, 0, 1, 0]);
        assert!(d.send(2, &f));
        assert_eq!(d.sorted(&f), [0, 0, 0, 1, 0]);
        assert!(!d.send(4, &f), "the last one stays");
        // Whoever comes later is sorted in, and those who were moved stay where they are.
        d.line.push(seat(6));
        assert_eq!(d.sorted(&f), [0, 0, 0, 1, 0, 1]);
        d.line.retain(|s| s.who != 4 && s.who != 6);
        assert_eq!(d.sorted(&f), [0, 1, 0, 1], "or a team would be empty");
        assert!(d.sorted(&Friends::default()).is_empty());
    }
}
