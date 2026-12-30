// SPDX-License-Identifier: Apache-2.0
//! The cup: the board, the way to the next day, and those that are over.

use super::{
    Begin, Ctx, Style, Tap,
    bag::date,
    course::{door as way, fill},
    draw::Icon,
    first_name,
    kit::*,
    menus::{full, note, section, shade, sheet, top},
    players::{badge, name_line},
};
use crate::{
    app::{CREW, Round, Screen},
    play::cup::{NAME, Past, course, of},
};
use bevy::prelude::*;
use fairwhirl_core::{
    cup::{CUT, Cup, DAYS, FIELD, HOLES, Line, NINE, STAY, YOU},
    round::par_text,
};

/// Something was played in it that a new one would throw away.
pub fn going(cup: &Cup) -> bool {
    !cup.settled && cup.mine.len() > if cup.late { CUT } else { 0 }
}

/// What the main button does.
fn next(c: &Ctx) -> (String, Tap) {
    let Some(cup) = &c.me.cup else { return ("Start".into(), Tap::NewCup(false)) };
    if c.open.is_some_and(|k| k.cup.is_some_and(|l| l.seed == cup.seed)) {
        return ("Carry on".into(), Tap::CarryOn);
    }
    match cup.next() {
        Some((at, _)) if !cup.out() => (part(at), Tap::Cup),
        _ => ("New cup".into(), Tap::NewCup(false)),
    }
}

/// What is played from this hole on.
fn part(at: usize) -> String {
    match at {
        HOLES.. => "Play-off".into(),
        _ if at.is_multiple_of(NINE) => format!("Play day {}", at / NINE + 1),
        _ => format!("Go on, day {}", at / NINE + 1),
    }
}

/// How it stands, in a few words.
fn words(cup: &Cup) -> String {
    let you = cup.you();
    match cup.day() {
        _ if cup.out() => format!("Went home after two days, {}", you.words()),
        _ if cup.first() == Some(YOU) => "You have won".into(),
        _ if cup.decided() => format!("Over, you are {}", you.words()),
        None => "Play-off for the cup".into(),
        Some(0) if cup.mine.is_empty() => "Three days, nine holes each".into(),
        Some(d) => format!("Day {} of {DAYS}, you are {}", d + 1, you.words()),
    }
}

/// The way here from the first page, with the day the last one was won.
pub fn door(p: &mut Kids, c: &Ctx, n: Node) {
    let t = c.t;
    if course(c.book).is_none() {
        return;
    }
    let won = c.me.cups.iter().find(|x| x.won).map(|x| format!("Won on {}", date(x.day)));
    let note = match &c.me.cup {
        Some(cup) if !cup.settled => words(cup),
        _ => won.unwrap_or_else(|| "Three days against a field".into()),
    };
    pad(p, Style::Light, n, Tap::Go(Screen::Cup), |p| {
        icon(p, t, Icon::Trophy, 27.0, hue(INK));
        p.spawn(Node { min_width: px(0), ..col(0.0) }).with_children(|p| {
            for (s, size, face, ink) in [(NAME, BODY + 1.0, Face::Bold, INK), (&note, SMALL, Face::Semi, MUTED)] {
                let e = text(p, t, s, size, face, hue(ink));
                p.commands_mut().entity(e).insert(TextLayout::no_wrap());
            }
        });
    });
}

pub fn cup(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    shade(p, t, Side::Top, 0.5, 60.0);
    full(p, t, Node { ..col(14.0) }, |p| {
        top(p, t, NAME, |p| {
            let (words, tap) = next(c);
            let e = button(p, t, Style::Main, Some(Icon::Play), &words, tap);
            p.commands_mut().entity(e).insert(Begin);
            if t.tall {
                fill(p, e);
            }
        });
        sheet(p, t, "cup", 860.0, |p| {
            if let Some(cup) = &c.me.cup {
                section(p, t, &words(cup));
                if cup.mine.len() < CUT {
                    note(p, t, "After two days the first twelve go on, with all who are level with the last of them.");
                } else if cup.out() && cup.next().is_some() {
                    way(p, t, "Finish for your card", "The last nine holes, though the board stays as it is", Tap::Cup);
                } else if let Some(who) = cup.beside().filter(|_| !cup.decided()) {
                    let name = c.book.golfer(cup.golfer(who).unwrap_or_default()).name.as_str();
                    note(p, t, &format!("{} is next to you on the board and plays beside you.", first_name(name)));
                }
                board(p, c, cup);
                section(p, t, "Another cup");
            } else {
                section(p, t, "Three days, nine holes each");
                note(p, t, &format!("You against {} others who play about as well as you, stroke by stroke.", FIELD - 1));
                note(p, t, "The front nine, the back nine and the front nine again. After two days the lower half goes home.");
                note(p, t, "Play a day whenever you like. The game keeps the board.");
            }
            let sure = c.desk.sure == Some(super::CUP);
            let doubt = |s: &'static str| if sure { "Sure? The one you play now is lost" } else { s };
            way(p, t, "All three days", doubt("From the first tee, with everybody level"), Tap::NewCup(false));
            way(p, t, "Only the last day", doubt("Nine holes, and you are close to the lead"), Tap::NewCup(true));
            if !c.me.cups.is_empty() {
                section(p, t, "Your cups");
                c.me.cups.iter().for_each(|x| old(p, t, x));
            }
        });
    });
}

fn old(p: &mut Kids, t: &Theme, x: &Past) {
    let how = match x {
        x if x.won => "Won".into(),
        x if x.out => format!("Went home, {}", x.place),
        x => x.place.clone(),
    };
    let what = if x.late { "Last day only" } else { "Three days" };
    let n = Node { padding: UiRect::axes(px(12), px(7)), border_radius: round(14.0), flex_shrink: 0.0, ..row(10.0) };
    p.spawn((n, BackgroundColor(hue(WHITE)))).with_children(|p| {
        icon(p, t, if x.won { Icon::Trophy } else { Icon::Flag }, 21.0, hue(if x.won { CORAL } else { MUTED }));
        p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..col(0.0) }).with_children(|p| {
            text(p, t, how, BODY, Face::Heavy, hue(INK));
            text(p, t, format!("{}  \u{b7}  {what}", date(x.day)), SMALL, Face::Semi, hue(MUTED));
        });
        text(p, t, par_text(x.to_par), LEAD, Face::Heavy, hue(if x.to_par < 0 { CORAL } else { INK }));
    });
}

/// What somebody on the board is called.
pub fn name(c: &Ctx, cup: &Cup, who: usize) -> String {
    match (cup.golfer(who), cup.name(who)) {
        (Some(g), _) => c.book.golfer(g).name.clone(),
        (_, Some(n)) => n.into(),
        _ => c.me.called().into(),
    }
}

fn board(p: &mut Kids, c: &Ctx, cup: &Cup) {
    let t = c.t;
    let begun = cup.played() > 0;
    let days = cup.played().div_ceil(NINE).max(1);
    // Upright there is room for the day that is played and the total.
    let shown: Vec<usize> = if t.tall { vec![days - 1] } else { (0..DAYS).collect() };
    let cell = 46.0;
    let line = |p: &mut Kids, back: Color, fill: &dyn Fn(&mut Kids)| {
        let n = Node {
            padding: UiRect::axes(px(if t.tall { 8 } else { 12 }), px(4)),
            min_height: px(38),
            border_radius: round(12.0),
            flex_shrink: 0.0,
            ..row(6.0)
        };
        p.spawn((n, BackgroundColor(back))).with_children(fill);
    };
    let num = |p: &mut Kids, s: String, face: Face, ink: Color| {
        let n = Node { width: px(cell), justify_content: JustifyContent::Center, flex_shrink: 0.0, ..row(0.0) };
        p.spawn(n).with_children(|p| {
            let e = text(p, t, s, BODY / t.text.max(1.0), face, ink);
            p.commands_mut().entity(e).insert(TextLayout::no_wrap());
        });
    };
    let wide = || Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..row(8.0) };
    line(p, hue(INK), &|p| {
        num(p, String::new(), Face::Bold, Color::WHITE);
        p.spawn(wide()).with_children(|p| {
            let s = match cup.played() {
                0 => "The field".into(),
                HOLES => "After the last hole".into(),
                n => format!("After {n} hole{}", if n == 1 { "" } else { "s" }),
            };
            name_line(p, t, &s, SMALL + 1.0, Face::Bold, Color::WHITE);
        });
        shown.iter().for_each(|d| num(p, format!("Day {}", d + 1), Face::Bold, Color::WHITE));
        num(p, "Total".into(), Face::Bold, Color::WHITE);
    });
    let mut cut = false;
    for l in cup.board() {
        let gone = if cup.line().is_some() { l.out } else { begun && l.place > STAY };
        if gone && !cut {
            cut = true;
            let s = if l.out { "Went home after two days" } else { "Would go home after two days" };
            note(p, t, s);
        }
        let you = l.who == YOU;
        let ink = match () {
            _ if you => Color::WHITE,
            _ if l.out => hue(MUTED),
            _ => hue(INK),
        };
        let red = |n: i32| if n < 0 && !you && !l.out { hue(CORAL) } else { ink };
        line(p, hue(if you { TEAL } else { WHITE }), &|p| {
            num(p, if begun { l.at() } else { String::new() }, Face::Heavy, ink);
            p.spawn(wide()).with_children(|p| {
                let of = if you { Some(cup.golfer.as_str()) } else { cup.golfer(l.who) };
                if let Some(g) = of {
                    let colour = if you { c.me.colour } else { (c.me.colour + 1) % CREW.len() as u8 };
                    badge(p, c, g, colour, 30.0);
                }
                name_line(p, t, &name(c, cup, l.who), BODY, if of.is_some() { Face::Heavy } else { Face::Semi }, ink);
            });
            for d in &shown {
                let s = l.days.get(*d).filter(|_| begun);
                num(p, s.map_or("\u{2013}".into(), |n| par_text(*n)), Face::Semi, s.map_or(ink, |n| red(*n)));
            }
            num(p, if begun { par_text(l.to_par) } else { "\u{2013}".into() }, Face::Heavy, red(l.to_par));
        });
    }
}

/// Two lines about it: the player, and who leads or comes next.
pub fn stands(p: &mut Kids, c: &Ctx, r: &Round) {
    let t = c.t;
    let Some(cup) = of(c.me, r) else { return };
    let all = cup.board();
    let Some(i) = all.iter().position(|l| l.who == YOU) else { return };
    let (you, best) = (&all[i], &all[if i == 0 { 1 } else { 0 }]);
    let level = best.to_par == you.to_par;
    let how = match i {
        _ if cup.first() == Some(YOU) => "is next",
        _ if cup.first().is_some() => "has won",
        _ if level => "is level with you",
        0 => "is next",
        _ => "leads",
    };
    let mut line = |a: String, l: &Line, face: Face, size: f32| {
        let n = Node { justify_content: JustifyContent::SpaceBetween, flex_shrink: 0.0, ..row(10.0) };
        p.spawn(n).with_children(|p| {
            p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..row(0.0) })
                .with_children(|p| name_line(p, t, &a, size, face, hue(INK)));
            text(p, t, par_text(l.to_par), size, Face::Heavy, hue(if l.to_par < 0 { CORAL } else { INK }));
        });
    };
    line(format!("The cup: you are {}", you.words()), you, Face::Heavy, LEAD);
    line(format!("{} {how}", name(c, cup, best.who)), best, Face::Semi, BODY);
}
