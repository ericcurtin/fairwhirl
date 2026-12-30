// SPDX-License-Identifier: Apache-2.0
//! The rules of the next rounds, for everybody in them.

use super::{
    Begin, Ctx, Opt, Style, Tap,
    course::fill,
    draw::Icon,
    kit::*,
    menus::{full, note, section, shade, sheet, top, yes},
};
use bevy::prelude::*;
use fairwhirl_core::{
    house::{Again, Blow, Flag, House, Soil},
    round::{Limit, Putting},
};

/// What is not as usual, in a few words.
pub fn words(h: &House) -> String {
    let mut out: Vec<String> = Vec::new();
    let usual = House::default();
    if h.bare {
        out.push("No help".into());
    }
    if h.turns != usual.turns {
        out.push(h.turns.label().into());
    }
    if h.clock > 0 {
        out.push(format!("{} s a shot", h.clock));
    }
    if h.limit != Limit::Usual {
        let most = h.limit.label();
        out.push(if h.limit == Limit::Never { "No limit".into() } else { format!("At most {}", most.to_lowercase()) });
    }
    if h.flag != Flag::Chance {
        out.push(format!("Flag of {}", h.flag.label()));
    }
    if h.blow != Blow::Course {
        out.push(if h.blow == Blow::Calm { "No wind".into() } else { format!("{} wind", h.blow.label()) });
    }
    for (soil, name) in [(h.fairway, "fairways"), (h.green, "greens")] {
        if soil != Soil::Usual {
            out.push(format!("{} {name}", soil.label()));
        }
    }
    match h.again {
        Again::Real => {}
        Again::Everybody => out.push("Mulligans".into()),
        Again::Nobody => out.push("No mulligans".into()),
    }
    let more = out.len().saturating_sub(3);
    out.truncate(3);
    for w in out.iter_mut().skip(1) {
        w[..1].make_ascii_lowercase();
    }
    match (out.is_empty(), more) {
        (true, _) => "As usual".into(),
        (_, 0) => out.join(", "),
        _ => format!("{} and {more} more", out.join(", ")),
    }
}

pub fn rules(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let s = &c.me.settings;
    let (h, u) = (&s.house, s.units);
    shade(p, t, Side::Top, 0.5, 60.0);
    full(p, t, Node { ..col(14.0) }, |p| {
        top(p, t, "Your rules", |p| {
            let e = button(p, t, Style::Main, Some(Icon::Play), "Tee off", Tap::Start);
            p.commands_mut().entity(e).insert(Begin);
            if t.tall {
                fill(p, e);
            }
        });
        sheet(p, t, "rules", 860.0, |p| {
            section(p, t, "For everybody");
            note(p, t, "They hold for each new round until you change them. A match keeps its own order.");
            let mut one = |label: &str, note: &str, value: &str, o: Opt| {
                stepper(p, t, label, note, value, Tap::Set(o, -1), Tap::Set(o, 1));
            };
            one("Order of play", h.turns.note(), h.turns.label(), Opt::Turns);
            let clock = if h.clock == 0 { "No clock".into() } else { format!("{} s", h.clock) };
            one("Time for a shot", "One stroke more when it is over.", &clock, Opt::Clock);
            one("A hole is over at", "Then it is picked up.", h.limit.label(), Opt::Limit);
            let days = "Thursday is the easiest place on the green, Sunday the hardest.";
            one("Flag", days, h.flag.label(), Opt::Flag);
            one("Wind", "It still comes from where it always does there.", h.blow.label(), Opt::Blow);
            one("Fairways", "On firm ground the ball rolls on, on soft ground it stops.", h.fairway.label(), Opt::Fairway);
            one("Greens", "Soft ones hold a high shot.", h.green.label(), Opt::Green);
            one("Mulligans", "Hit the last shot again. It is no record then.", h.again.label(), Opt::Again);
            one("No help for anybody", "No caddie, no marks, no slope, and every degree counts.", yes(h.bare), Opt::Bare);
            section(p, t, "On the green");
            let rule = s.rule_with(s.hits_real(c.desk.line.len()));
            stepper(p, t, "Putting", &rule.says(u), rule.putting.label(), Tap::Rule(-1), Tap::Rule(1));
            let mut one = |label: &str, note: &str, value: &str, o: Opt| {
                stepper(p, t, label, note, value, Tap::Set(o, -1), Tap::Set(o, 1));
            };
            if rule.putting == Putting::None {
                one("One putt inside", "", &u.putt(rule.one()), Opt::One);
                one("Two putts inside", "", &u.putt(rule.two()), Opt::Two);
            }
            if rule.putting.added() {
                one("Last chip added too", "The game adds it from close by, and then the putts.", yes(rule.chip), Opt::Chip);
            }
            if let Putting::Gimme(d) = rule.putting {
                stepper(p, t, "Given inside", "", &u.putt(d), Tap::Gimme(-1), Tap::Gimme(1));
                let how = "A ring round the hole, as wide as that.";
                stepper(p, t, "Ring on the green", how, h.circle.label(), Tap::Set(Opt::Circle, -1), Tap::Set(Opt::Circle, 1));
            }
            let how = "For putts on the screen. You only choose how hard.";
            stepper(p, t, "The game aims your putts", how, yes(s.aims), Tap::Set(Opt::Aims, -1), Tap::Set(Opt::Aims, 1));
            if *h != House::default() {
                button(p, t, Style::Light, Some(Icon::Replay), "Back to the usual rules", Tap::Set(Opt::Usual, 1));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use fairwhirl_core::house::Turns;

    #[test]
    fn the_course_page_says_what_is_not_as_usual() {
        assert_eq!(words(&House::default()), "As usual");
        let h = House { clock: 45, blow: Blow::Calm, ..House::default() };
        assert_eq!(words(&h), "45 s a shot, no wind");
        let all = House { turns: Turns::Through, bare: true, flag: Flag::Sunday, green: Soil::Firm, again: Again::Nobody, ..h };
        assert_eq!(words(&all), "No help, whole hole each, 45 s a shot and 4 more");
    }
}
