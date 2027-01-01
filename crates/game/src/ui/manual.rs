// SPDX-License-Identifier: Apache-2.0
//! Holds docs/manual.md against the game: numbers and names of the tables, and what stands on the pages.
//! After a change the test prints the lines as they have to be.

use super::{fits::*, *};
use fairwhirl_content::{HoleMap, bot::Bag, golfers::MAX_LEVEL, hole_seed};
use fairwhirl_core::{
    Air, Club, Rng, Sim, Surface,
    ground::Flat,
    progress::Metric,
    swing::{Intent, ShotKind, Situation, Skill, Stance, Strike, resolve},
    units::YARD,
};
use glam::{DVec2, DVec3};
use std::collections::BTreeSet;

const BOOK: &str = include_str!("../../../../docs/manual.md");

/// Lines that have to begin like this, but do not.
fn missing(want: impl IntoIterator<Item = String>) -> String {
    want.into_iter().filter(|w| !BOOK.lines().any(|l| l.starts_with(w.as_str()))).collect::<Vec<_>>().join("\n")
}

/// The first cell of each row under a heading.
fn names(heading: &str) -> Vec<&'static str> {
    let part = BOOK.split(heading).nth(1).unwrap_or_else(|| panic!("no {heading}"));
    let part = part.split("\n#").next().unwrap_or_default();
    let rows = part.lines().filter_map(|l| l.strip_prefix("| ")?.split(" | ").next());
    rows.map(|n| n.trim_matches('*')).filter(|n| !n.is_empty() && !n.starts_with(['|', '-'])).collect()
}

#[test]
fn the_manual_has_the_numbers_of_the_game() {
    let (golfers, course) = (fairwhirl_content::golfers(), &fairwhirl_content::courses()[0]);
    let mut want = vec![];
    // Four beside each other fit on a phone.
    for four in golfers.chunks(4) {
        want.push(format!("| Club | {} |", four.iter().map(|g| g.name.as_str()).collect::<Vec<_>>().join(" | ")));
        let bags: Vec<Bag> = four.iter().map(|g| Bag::new(g.skill(1))).collect();
        for c in Club::ALL.into_iter().filter(|c| *c != Club::Putter) {
            let far = bags.iter().map(|b| format!("{:.0}", b.carry(c, 1.0) / YARD)).collect::<Vec<_>>();
            want.push(format!("| {} | {} |", c.name(), far.join(" | ")));
        }
    }
    for g in &golfers {
        let shown = |s: Skill| [(s.strength - 0.80) / 0.40, s.control, s.spin, s.recovery, s.putting].map(|v| v as f32 * 100.0);
        let both = shown(g.skill(1)).into_iter().zip(shown(g.skill(MAX_LEVEL)));
        let cells = both.map(|(a, b)| format!("{a:.0} to {b:.0}")).collect::<Vec<_>>();
        want.push(format!("| {} | {} |", g.name, cells.join(" | ")));
        want.push(format!("**{}, {}.**", g.name, g.title));
        want.push(format!("- Favourite: {}. Caddie: {}.", g.favourite.name().to_lowercase(), g.caddie_name()));
    }
    let mut long = [0.0; 3];
    for (i, h) in course.holes.iter().enumerate() {
        let map = HoleMap::new(h, hole_seed(course, i), 0);
        let far @ [back, middle, front] = [0, 1, 2].map(|t| map.length_from(t) / YARD);
        (0..3).for_each(|t| long[t] += far[t]);
        let (n, name, par, index) = (i + 1, &h.name, h.par, h.index);
        want.push(format!("**{n}. {name}** · par {par} · {back:.0} / {middle:.0} / {front:.0} yd · index {index}"));
    }
    let [back, middle, front] = long;
    want.push(format!("- **Back, middle or front tees.** {} is {back:.0}, {middle:.0} or {front:.0} yards long.", course.name));
    for s in [Surface::FirstCut, Surface::Rough, Surface::Sand, Surface::DeepRough] {
        want.push(format!("| {} | {:.0}% |", s.label(), (1.0 - s.feel().speed) * 100.0));
    }
    want.extend(Putting::CHOICES.map(|p| format!("| {} | {} |", p.label(), p.rule(Units::Yards))));
    let never = [Metric::DailyEvents, Metric::Photos];
    let medals = fairwhirl_content::awards::achievements();
    for a in medals.iter().filter(|a| !never.contains(&a.metric)) {
        let tiers = a.tiers.iter().map(|t| progress::amount(a.metric, *t, Units::Yards)).collect::<Vec<_>>();
        want.push(format!("| {} | {} | {} |", a.name, a.text.replace("{}", "…"), tiers.join(", ")));
    }
    want.push(format!("There are {} medals", medals.len()));
    let bad = missing(want);
    assert!(bad.is_empty(), "docs/manual.md needs these lines:\n{bad}");
}

/// The yards in the chapters about the boost and the spin in the air, a driver in Juno's hands.
#[test]
fn the_manual_tells_what_boost_and_spin_bring() {
    let skill = Skill { control: 1.0, ..fairwhirl_content::golfers()[0].skill(1) };
    let still = (Stance::default(), Intent::default(), Assist::Relaxed);
    let hit = |boost: f64, line: f64, push: DVec2| {
        let strike = Strike { power: 1.0, boost, line, ..default() };
        let sit = Situation {
            club: Club::Driver,
            lie: Surface::Tee,
            stance: still.0,
            skill,
            intent: still.1,
            assist: still.2,
            kind: default(),
        };
        let (l, _) = resolve(&strike, &sit, &mut Rng::new(1));
        let (ground, mut n) = (Flat(Surface::Fairway), 0);
        let mut sim = Sim::new(DVec3::Y * 0.035, l, 0.0, Air::default(), None);
        while !sim.ball.phase.done() {
            sim.step(&ground, &mut |_| {});
            n += 1;
            if n == 200 {
                sim.turn(push);
            }
        }
        (sim.total() / YARD, sim.ball.pos.x / YARD)
    };
    let (plain, none) = (hit(0.0, 0.0, DVec2::ZERO).0, DVec2::ZERO);
    let near = |v: f64, told: f64, words: &str| {
        assert!((v - told).abs() < told * 0.2 + 1.0, "{words}: {v:.1} yards");
        assert!(BOOK.contains(words), "docs/manual.md does not say: {words}");
    };
    let boosted = hit(1.0, 0.0, none).0;
    near(boosted - plain, 15.0, "goes about 15 yards further");
    near(plain - hit(0.0, 6.0, none).0, 7.0, "A slant that costs you 7 yards");
    near(boosted - hit(1.0, 6.0, none).0, 40.0, "now costs 40");
    near(hit(0.0, 0.0, DVec2::X).1, 15.0, "| To a side | Bends that way | About 15 yards |");
    near(hit(0.0, 0.0, DVec2::Y).0 - plain, 4.0, "| Forward | Runs on | About 4 yards |");
    near(plain - hit(0.0, 0.0, -DVec2::Y).0, 8.0, "| Back | Stops sooner | About 8 yards |");
}

#[test]
fn the_manual_knows_the_kinds_of_shot() {
    let all = ShotKind::ALL.map(|k| {
        let fit: Vec<Club> = Club::ALL.into_iter().filter(|c| k.fits(*c)).collect();
        let (a, b) = (fit[0], fit[fit.len() - 1]);
        let with = match fit.len() {
            15 => "Every club".into(),
            2 => "Sand and lob wedge".into(),
            4 if a == Club::Pitching && b == Club::Lob => "The four wedges".into(),
            _ => format!("{} to {}", a.name(), b.name().to_lowercase()),
        };
        format!("| {} | {with} |", k.name())
    });
    let bad = missing(all);
    assert!(bad.is_empty(), "docs/manual.md needs these lines:\n{bad}");
    for (golfer, told) in fairwhirl_content::golfers().iter().zip([65.0, 90.0]) {
        let far = Bag::new(golfer.skill(1)).carry(Club::Pitching, ShotKind::Pitch.top()) / YARD;
        assert!((far - told).abs() < 5.0 && BOOK.contains("about 65 yards and less, for Crappy 90"), "{}: {far:.0}", golfer.name);
    }
}

#[test]
fn the_manual_shows_the_pictures_of_the_clubs() {
    let bad = missing(super::bag::Picture::ALL.map(|p| format!("| {} | ", p.words().0)));
    assert!(bad.is_empty(), "docs/manual.md needs these lines:\n{bad}");
    for words in [format!("**Hit {} balls with each club**", crate::app::FIT), "**Enough of measuring**".into()] {
        assert!(BOOK.contains(&words), "docs/manual.md does not say: {words}");
    }
    assert!(BOOK.contains(&format!("your last {} balls with a club", fairwhirl_core::bag::LATEST)));
}

/// The first words in everything of one kind that can be chosen on the page.
fn labels<C: Component>(app: &mut App, keep: impl Fn(&C) -> bool) -> Vec<String> {
    (0..3).for_each(|_| app.update());
    let w = app.world_mut();
    let all: Vec<Entity> = w.query::<(Entity, &C)>().iter(w).filter(|x| keep(x.1)).map(|x| x.0).collect();
    let first = |top: Entity| {
        let mut todo = vec![top];
        while let Some(e) = todo.pop() {
            if let Some(t) = w.get::<Text>(e) {
                return Some(t.0.clone());
            }
            todo.extend(w.get::<Children>(e).into_iter().flat_map(|c| c.iter()).rev());
        }
        None
    };
    all.into_iter().filter_map(first).collect()
}

#[test]
fn the_games_and_the_help_in_the_manual_are_those_of_the_game() {
    use fairwhirl_core::{
        games::{Grade, POINTS, Sport, TIME},
        help::{Curve, PULLED, Power},
    };
    assert_eq!(names("\n## Games on the range")[1..5], Sport::GAMES.map(Sport::label));
    assert_eq!(names("\n**The drills**")[1..5], Sport::DRILLS.map(Sport::label));
    let row = |name: &str, f: &dyn Fn(Grade) -> String| {
        let [a, b, c] = Grade::ALL.map(f);
        format!("| {name} | {a} | {b} | {c} |")
    };
    let five = |m: f64| (m / YARD / 5.0).round() * 5.0;
    let yards = |(near, far): (f64, f64)| format!("{} to {} yd", five(near), five(far));
    let want = [
        row("", &|g| g.label().into()),
        row("Rings", &|g| format!("{} to {} yd", five(g.rings().0), five(g.rings().1))),
        row("Flag", &|g| format!("{} yd", g.flag().1)),
        row("Fairway", &|g| format!("{:.0} yd wide", g.lane() / YARD)),
        row("Approach", &|g| yards(g.way(Sport::Approach))),
        row("Zone", &|g| yards(g.way(Sport::Zone))),
        row("Points, chips", &|g| format!("within {} m", g.reach(Sport::Chips, 0.0))),
        row("Points, putts", &|g| format!("within {} m", g.reach(Sport::Putts, 0.0))),
    ];
    let lost = missing(want.map(|w| w.replace("|  |", "| |")));
    assert!(lost.is_empty(), "docs/manual.md does not have:\n{lost}");
    let [first, second, third] = POINTS;
    let [screen, real] = TIME;
    let [half, most] = [Curve::Half, Curve::Most].map(Curve::label);
    let [some, more] = [Power::Some, Power::More].map(Power::label);
    for words in [
        format!("worth {first} points, then {second} and {third}"),
        format!("{screen} seconds on the screen, {real} with real balls"),
        format!("**{}**, **{half}** or **{most}**", Curve::Off.label()),
        format!("**{}**, **{some}** or **{more}**", Power::Off.label()),
        format!("up to {PULLED} degrees off line"),
    ] {
        assert!(BOOK.contains(&words), "docs/manual.md does not say: {words}");
    }
}

#[test]
fn the_manual_names_what_is_on_the_pages() {
    let mut app = phone(UVec2::new(1920, 1080), 1.0, default());
    app.world_mut().resource_mut::<Profile>().taught = true;
    let check = |heading: &str, seen: Vec<String>| {
        let book: BTreeSet<String> = names(heading).into_iter().map(String::from).collect();
        let seen: BTreeSet<String> = seen.into_iter().collect();
        assert_eq!(book, seen, "docs/manual.md on the left, the game on the right, under {heading}");
    };
    go(&mut app, Screen::Home);
    let menu = |p: &Press| matches!(p.tap, Tap::Lesson | Tap::Go(_));
    // The one at the bottom has the name of the player.
    let seen = labels(&mut app, menu).into_iter().filter(|n| n != "Eric").collect();
    check("\n## The main menu", seen);
    for (tab, name) in ["Play", "Picture", "Sound", "Comfort", "Goals"].into_iter().enumerate() {
        go(&mut app, Screen::Settings);
        app.world_mut().resource_mut::<Desk>().tab = tab as u8;
        check(&format!("\n### {name}"), labels(&mut app, |_: &Dial| true));
    }
    go(&mut app, Screen::Rules);
    check("\n### Your rules", labels(&mut app, |_: &Dial| true));
    go(&mut app, Screen::Friends);
    check("\n### What you play for", labels(&mut app, |_: &Dial| true));
    app.world_mut().resource_mut::<Profile>().settings.sensor = SensorKind::R10;
    go(&mut app, Screen::Sensor);
    check("\n### The monitor page", labels(&mut app, |_: &Dial| true));
}

#[test]
fn the_manual_knows_the_cup() {
    use crate::play::cup::NAME;
    use fairwhirl_core::cup::{DAYS, FIELD, NINE, STAY};
    let others = fairwhirl_content::golfers().len() - 1;
    assert_eq!((DAYS, NINE, FIELD, STAY), (3, 9, 24, 12), "the words below");
    for words in [
        format!("**{NAME}**"),
        "Three days of nine holes".into(),
        "24 on the board".into(),
        format!("{} invented players", FIELD - 1 - others),
        "the first twelve go on".into(),
        "**All three days**".into(),
        "**Only the last day**".into(),
        "**Finish for your card**".into(),
    ] {
        assert!(BOOK.contains(&words), "docs/manual.md does not say: {words}");
    }
}

#[test]
fn the_manual_knows_the_painted_targets() {
    use fairwhirl_core::range::{EVERY, FAR, STEP, WIDE};
    let [never, one, a, b, c] = EVERY;
    assert_eq!((never, one), (0, 1));
    for words in [
        format!("at any distance from {} to {} yards or metres, in steps of {STEP}", FAR.0, FAR.1),
        format!("{} to {} yards or metres wide", WIDE.0, WIDE.1),
        format!("after each ball, or after {a}, {b} or {c} balls"),
    ] {
        assert!(BOOK.contains(&words), "docs/manual.md does not say: {words}");
    }
}
