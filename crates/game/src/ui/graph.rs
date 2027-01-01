// SPDX-License-Identifier: Apache-2.0
//! Goes through every page with a controller and nothing else: every control can be reached and
//! left again, the way back works everywhere, and what is chosen is always in view.

use super::{
    fits::{go, hud, phone, round, struck},
    focus::Board,
    *,
};
use crate::{
    finger::{self, Finger},
    pilot::{self, Pilot},
    world::{Loaded, Order, sky::Weather},
};
use bevy::app::AppExit;
use fairwhirl_core::{Club, Ground, Surface, progress::Metric, round::Putting, swing::ShotKind};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    path::Path,
    time::Duration,
};

/// A page with everything that answers to a controller.
fn table(size: UVec2) -> App {
    let mut app = phone(size, 1.0, default());
    app.init_resource::<Pilot>()
        .init_resource::<Line>()
        .insert_resource(Folder(None))
        .add_message::<crate::sensor::Fire>()
        .init_resource::<Finger>()
        .add_systems(PreUpdate, (pilot::fly, finger::act).before(bevy::input::InputSystems))
        .add_systems(PreUpdate, (pad::read, typing, focus::back, focus::nav).chain().after(bevy::input::InputSystems).after(fit))
        .add_systems(Update, (unplugged, serve, hints::show).chain().before(pages));
    focus::follow(&mut app);
    round(&mut app, 18, 4, false, Mode::Stroke);
    order(&mut app, "plug");
    app
}

/// Orders for the hands, until they are done.
fn order(app: &mut App, words: &str) {
    let words: Vec<_> = words.split(' ').collect();
    assert!(app.world_mut().resource_mut::<Pilot>().order(&words), "{words:?}");
    for _ in 0..2000 {
        app.update();
        if !app.world().resource::<Pilot>().busy() {
            (0..2).for_each(|_| app.update());
            return;
        }
    }
    panic!("{words:?} never ended");
}

/// A place of the selection that stays the same when the page is built again: the control and
/// which one of its kind, or a list and how far down.
type Node = (String, usize);

fn items(app: &mut App) -> Vec<focus::Item> {
    app.world_mut().run_system_cached(|b: Board| b.items()).expect("a system")
}

/// The name of a control. Values and pictures of it may change.
fn kind(t: Tap) -> String {
    match t {
        Tap::Letter(c) => format!("Letter({})", c.to_lowercase()),
        t => format!("{t:?}"),
    }
}

fn name(items: &[focus::Item], e: Entity) -> Option<Node> {
    let x = items.iter().find(|x| x.e == e)?;
    let n = items.iter().filter(|o| kind(o.tap) == kind(x.tap)).position(|o| o.e == e)?;
    Some((kind(x.tap), n))
}

fn here(app: &mut App) -> Option<Node> {
    let all = items(app);
    let f = app.world().resource::<Focus>();
    assert!(f.on, "nothing is chosen");
    match (f.button, f.reads) {
        (Some(e), _) => {
            let x = all.iter().find(|x| x.e == e).expect("the chosen control is on the page");
            assert!(x.seen(), "{:?} is chosen but not in view", x.tap);
            name(&all, e)
        }
        (_, Some(l)) => {
            let y = app.world().resource::<Places>().0.get(l).copied().unwrap_or_default();
            Some((format!("list {l}"), (y / 20.0).round() as usize * 20))
        }
        _ => None,
    }
}

/// From the start of a page with the four directions to everything there is.
fn explore(app: &mut App, at: &str, open: &dyn Fn(&mut App), bad: &mut Vec<String>) {
    let fresh = |app: &mut App| {
        // Another page first, so that this one is new.
        go(app, Screen::Loading);
        app.world_mut().resource_mut::<Hud>().paused = false;
        (0..2).for_each(|_| app.update());
        *app.world_mut().resource_mut::<Focus>() = default();
        open(app);
        (0..4).for_each(|_| app.update());
    };
    order(app, "up");
    fresh(app);
    let Some(first) = here(app) else {
        bad.push(format!("{at}: nothing is chosen at the start"));
        return;
    };
    let mut ways: BTreeMap<Node, Vec<(&str, Node)>> = BTreeMap::new();
    let mut todo = VecDeque::from([first.clone()]);
    let mut known = BTreeSet::from([first.clone()]);
    let mut all = BTreeSet::new();
    let picture = app.world().resource::<Desk>().picture;
    let rules = |app: &App| (app.world().resource::<Profile>().settings.house, app.world().resource::<Profile>().settings.rule);
    let before = rules(app);
    while let Some(n) = todo.pop_front() {
        for dir in ["up", "down", "left", "right"] {
            // Sideways goes on to the next picture of the clubs, which is a page of its own.
            if app.world().resource::<Desk>().picture != picture {
                app.world_mut().resource_mut::<Desk>().picture = picture;
                (0..3).for_each(|_| app.update());
            }
            // And it changes the rules, some of which have more to choose from.
            if rules(app) != before {
                let mut me = app.world_mut().resource_mut::<Profile>();
                (me.settings.house, me.settings.rule) = before;
                (0..3).for_each(|_| app.update());
            }
            // What was chosen before may have changed the page.
            if !stand(app, &n) {
                fresh(app);
                if !stand(app, &n) {
                    ways.entry(n.clone()).or_default().push(("", first.clone()));
                    break;
                }
            }
            let list = items(app);
            all.extend(list.iter().filter_map(|x| name(&list, x.e)));
            if let Some(now) = here(app).filter(|now| *now != n) {
                bad.push(format!("{at}: {n:?} became {now:?}"));
                break;
            }
            order(app, dir);
            let Some(to) = here(app) else {
                bad.push(format!("{at}: {dir} of {n:?} loses the selection"));
                continue;
            };
            if to != n {
                ways.entry(n.clone()).or_default().push((dir, to.clone()));
            }
            if known.insert(to.clone()) {
                todo.push_back(to);
            }
        }
        assert!(known.len() < 500, "{at} has no end: {known:?}");
    }
    let missing: Vec<_> = all.iter().filter(|n| !known.contains(*n)).collect();
    if !missing.is_empty() {
        bad.push(format!("{at}: never reached {missing:?}"));
    }
    // And back to the start from everywhere.
    let mut back = BTreeSet::from([first]);
    while let Some(n) =
        known.iter().find(|n| !back.contains(*n) && ways.get(*n).is_some_and(|w| w.iter().any(|w| back.contains(&w.1))))
    {
        back.insert(n.clone());
    }
    let stuck: Vec<_> = known.iter().filter(|n| !back.contains(*n)).collect();
    if !stuck.is_empty() {
        bad.push(format!("{at}: no way back from {stuck:?}"));
    }
    println!("{at}: {} places, {} controls", known.len(), all.len());
}

/// Puts the selection on a place that was found before.
fn stand(app: &mut App, n: &Node) -> bool {
    if let Some(l) = n.0.strip_prefix("list ") {
        app.world_mut().run_system_cached_with(focus::reading, (l.to_string(), n.1 as f32)).expect("a system");
        (0..3).for_each(|_| app.update());
        // With somebody else in the picture the same words may fit without scrolling.
        return app.world().resource::<Focus>().reads == Some(l);
    } else {
        let all = items(app);
        let Some(x) = all.iter().filter(|x| kind(x.tap) == n.0).nth(n.1).cloned() else { return false };
        app.world_mut().run_system_cached_with(focus::choose, x).expect("a system");
    }
    (0..3).for_each(|_| app.update());
    true
}

/// A page, and one of its tabs, or something else that lies over it.
#[derive(Clone, Copy, Debug)]
enum Page {
    Tab(Screen, u8),
    Keyboard,
    /// The last one asks whether to delete.
    One(u8),
    Pause,
    /// The balls of the range, more than have room.
    Balls,
    /// What the clubs do.
    Clubs(bag::Picture),
    Over,
    /// The first page with a round to carry on with.
    Left,
}

/// Those that are the same whatever the size, and take as long as all others together.
fn long(p: &Page) -> bool {
    matches!(p, Page::Keyboard | Page::Tab(Screen::Progress, 1 | 2))
}

fn of_clubs(p: &Page) -> bool {
    matches!(p, Page::Clubs(_) | Page::Tab(Screen::Progress, 3))
}

fn all_pages() -> Vec<Page> {
    use Screen::*;
    let one = [Title, Home, Golfers, Who, Name, Players, Courses, Shelf, Rules, Games, Drills, Friends, Results, Sensor]
        .map(|s| Page::Tab(s, 0));
    let tabs = (0..4).map(|t| Page::Tab(Progress, t)).chain((0..5).map(|t| Page::Tab(Settings, t)));
    let more = (0..4).map(Page::One).chain([Page::Keyboard, Page::Pause, Page::Over, Page::Left, Page::Balls]);
    let clubs = bag::Picture::ALL.map(Page::Clubs);
    one.into_iter().chain(tabs).chain(more).chain(clubs).collect()
}

fn open(app: &mut App, page: Page, size: UVec2) {
    let who = app.world().resource::<Profile>().id;
    let mut d = app.world_mut().resource_mut::<Desk>();
    (d.tab, d.look, d.keys, d.letters, d.typed) = (0, None, false, 0, String::new());
    // The one with the longest story.
    d.golfer = 1;
    let left = matches!(page, Page::Left).then(|| crate::play::kept::tests::sample(1).into());
    let to = match page {
        Page::Left => Screen::Home,
        Page::Tab(s, tab) => {
            d.tab = tab;
            if s == Screen::Rules {
                let set = &mut app.world_mut().resource_mut::<Profile>().settings;
                (set.house.clock, set.rule.putting) = (45, Putting::Gimme(3.0));
            }
            s
        }
        Page::Keyboard => {
            d.keys = true;
            Screen::Name
        }
        Page::One(tab) => {
            (d.tab, d.look, d.sure) = (tab, Some(who), (tab == 3).then_some(who));
            Screen::Players
        }
        Page::Balls => {
            round(app, 1, 1, true, Mode::Range);
            app.world_mut().resource_mut::<Round>().shots = (0..14).map(|i| struck(Club::Driver, i)).collect();
            app.insert_resource(Hud { paused: true, balls: true, ..hud(Stage::Aim, size.as_vec2(), false, true) });
            Screen::Play
        }
        Page::Clubs(picture) => {
            let times = bag::made_up(&mut app.world_mut().resource_mut::<Profile>());
            let mut d = app.world_mut().resource_mut::<Desk>();
            (d.picture, d.times) = (picture, Some(times));
            round(app, 1, 1, true, Mode::Range);
            app.insert_resource(Hud { paused: true, clubs: true, ..hud(Stage::Aim, size.as_vec2(), false, true) });
            Screen::Play
        }
        Page::Pause | Page::Over => {
            let paused = matches!(page, Page::Pause);
            let stage = if paused { Stage::Aim } else { Stage::HoleOver };
            app.insert_resource(Hud { paused, ..hud(stage, size.as_vec2(), false, false) });
            Screen::Play
        }
    };
    app.insert_resource(Unfinished(left));
    go(app, to);
}

fn reach(size: UVec2, pages: impl Fn(&Page) -> bool) {
    let mut app = table(size);
    let mut bad = vec![];
    for page in all_pages().into_iter().filter(pages) {
        explore(&mut app, &format!("{size} {page:?}"), &|app| open(app, page, size), &mut bad);
    }
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
}

// Several tests, so that they run side by side.
#[test]
fn a_controller_reaches_everything() {
    reach(UVec2::new(1280, 720), |p| !long(p) && !of_clubs(p));
}

#[test]
fn a_controller_reaches_every_picture_of_the_clubs() {
    reach(UVec2::new(1280, 720), of_clubs);
}

#[test]
fn a_controller_reaches_every_picture_of_the_clubs_on_large_screens() {
    reach(UVec2::new(1920, 1080), of_clubs);
}

#[test]
fn a_controller_reaches_every_picture_of_the_clubs_on_wide_screens() {
    reach(UVec2::new(2560, 1080), of_clubs);
}

#[test]
fn a_controller_reaches_everything_in_long_lists() {
    reach(UVec2::new(1280, 720), long);
}

#[test]
fn a_controller_reaches_everything_on_large_screens() {
    reach(UVec2::new(1920, 1080), |p| !long(p) && !of_clubs(p));
}

#[test]
fn a_controller_reaches_everything_on_wide_screens() {
    reach(UVec2::new(2560, 1080), |p| !long(p) && !of_clubs(p));
}

/// Another golfer while a story is read that has to be scrolled: on to the button that chooses.
#[test]
fn the_next_golfer_leaves_no_story_half_read() {
    let mut app = table(UVec2::new(1280, 800));
    order(&mut app, "up");
    open(&mut app, Page::Tab(Screen::Golfers, 0), UVec2::new(1280, 800));
    (0..4).for_each(|_| app.update());
    assert!(stand(&mut app, &("list golfer".into(), 0)), "nothing to scroll in the longest story");
    order(&mut app, "r");
    assert_eq!((app.world().resource::<Desk>().golfer, here(&mut app)), (2, Some((format!("{:?}", Tap::Take), 0))));
}

/// The button on the right goes back from everywhere, and the selection is where it was.
#[test]
fn the_way_back_is_always_open() {
    let mut app = table(UVec2::new(1280, 720));
    let at = |app: &App| *app.world().resource::<State<Screen>>().get();
    go(&mut app, Screen::Home);
    order(&mut app, "up");
    for (words, to) in [("Settings", Screen::Settings), ("Players", Screen::Players), ("Progress", Screen::Progress)] {
        order(&mut app, &format!("go {words}"));
        assert_eq!(at(&app), to, "{words}");
        order(&mut app, "down");
        order(&mut app, "east");
        assert_eq!(at(&app), Screen::Home, "{words}");
        let chosen = here(&mut app).expect("a selection").0;
        assert_eq!(chosen, format!("{:?}", Tap::Go(to)), "{words}");
    }
    order(&mut app, "east");
    assert_eq!(at(&app), Screen::Title);
}

/// To walk over the holes chooses none. A press does, and the next one goes on to the first tee.
#[test]
fn walking_over_the_holes_chooses_none() {
    let mut app = table(UVec2::new(1280, 720));
    go(&mut app, Screen::Courses);
    order(&mut app, "up");
    let hole = |app: &App| app.world().resource::<Desk>().hole;
    let on = |app: &mut App| here(app).expect("a selection").0;
    app.world_mut().resource_mut::<Desk>().hole = 4;
    assert!(stand(&mut app, &(format!("{:?}", Tap::Hole(4)), 0)));
    let mut seen = BTreeSet::new();
    for dir in ["right", "right", "down", "left", "left", "down", "right", "up", "up"] {
        order(&mut app, dir);
        seen.insert(on(&mut app));
        assert_eq!(hole(&app), 4, "{dir} has chosen a hole");
    }
    assert!(seen.iter().filter(|n| n.starts_with("Hole(")).count() >= 5, "{seen:?}");
    assert!(stand(&mut app, &(format!("{:?}", Tap::Hole(13)), 0)));
    order(&mut app, "south");
    assert_eq!((hole(&app), on(&mut app)), (13, format!("{:?}", Tap::Hole(13))));
    order(&mut app, "south");
    assert_eq!((hole(&app), on(&mut app)), (13, format!("{:?}", Tap::Start)));
}

/// A controller that goes away in the middle of a round stops it, and may come back.
#[test]
fn unplugged_in_the_middle() {
    let mut app = table(UVec2::new(1280, 720));
    app.insert_resource(hud(Stage::Aim, Vec2::new(1280.0, 720.0), false, false));
    go(&mut app, Screen::Play);
    order(&mut app, "up");
    order(&mut app, "unplug");
    let asked = app.world().resource::<Messages<Act>>().iter_current_update_messages().any(|a| *a == Act::Pause);
    assert!(asked);
    app.world_mut().resource_mut::<Hud>().paused = true;
    (0..3).for_each(|_| app.update());
    assert!(!app.world().resource::<Pads>().lost);
    order(&mut app, "plug");
    assert!(!app.world().resource::<Pads>().gone);
    order(&mut app, "down");
    assert!(here(&mut app).is_some());
}

/// The land of the next hole, without anything to see.
fn land(mut commands: Commands, order: Option<Res<Order>>, old: Option<Res<Loaded>>) {
    let Some(order) = order.map(|o| *o).filter(|o| old.is_none_or(|l| l.order != *o)) else { return };
    let course = &fairwhirl_content::course::place(order.course).unwrap();
    let seed = fairwhirl_content::hole_seed(course, order.hole);
    let map = std::sync::Arc::new(fairwhirl_content::HoleMap::new(&course.holes[order.hole], seed, order.pin));
    let weather = Weather::new(map.hole.sky, 0.0);
    commands.insert_resource(Loaded { order, map, root: Entity::PLACEHOLDER, weather, fields: default() });
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum With {
    Hand(finger::By),
    Pad(Scheme),
}

/// The first three holes with one thing only, with the real physics. Now and then a boost and spin in the air.
fn plays(by: With, frame: f32) {
    let holes = 3;
    let mut app = table(UVec2::new(1280, 720));
    app.init_resource::<crate::pipes::Pipes>()
        .init_resource::<crate::play::lesson::Lesson>()
        .add_message::<crate::party::Cheer>()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(frame)))
        .add_systems(PostUpdate, land);
    crate::play::round(&mut app);
    app.world_mut().remove_resource::<Round>();
    let players = vec![Seat { who: app.world().resource::<Profile>().id, golfer: "saige".into() }];
    app.insert_resource(Plan { course: 0, first: 0, holes, players, mode: Mode::Stroke, seed: 7, ..default() });
    go(&mut app, Screen::Play);
    match by {
        With::Pad(with) => {
            app.world_mut().resource_mut::<Profile>().settings.with = with;
            order(&mut app, "play");
        }
        With::Hand(by) => assert!(app.world_mut().resource_mut::<Finger>().order(by, &["play"], 0.32)),
    }
    let (mut frames, mut seen) = (0, [0; 3]);
    while *app.world().resource::<State<Screen>>().get() != Screen::Results {
        app.update();
        frames += 1;
        let moments = app.world().resource::<Messages<crate::play::Moment>>();
        for m in moments.iter_current_update_messages() {
            match m {
                crate::play::Moment::Strike { .. } => seen[0] += 1,
                crate::play::Moment::Boost => seen[1] += 1,
                crate::play::Moment::Twist => seen[2] += 1,
                _ => {}
            }
        }
        let hud = app.world().resource::<Hud>();
        assert!(frames < 90_000, "still on hole {} after {} shots, {:?}", hud.hole, hud.strokes, hud.stage);
    }
    let card = &app.world().resource::<Round>().players[0].card;
    println!("{by:?}: {} to par, shots, boosts, turns {seen:?}, {frames} frames", card.to_par());
    assert_eq!(card.holes.len(), holes);
    // As good as the caddie's advice: the hand does what was meant.
    assert!(card.to_par() <= 4, "{}", card.to_par());
    assert!(seen[1] > 0 && seen[2] > 0, "{seen:?}");
}

/// A hole of one kind of play, ready for hands.
fn hole(mode: Mode, with: Scheme) -> App {
    let mut app = table(UVec2::new(1280, 720));
    app.init_resource::<crate::pipes::Pipes>()
        .init_resource::<crate::play::lesson::Lesson>()
        .add_message::<crate::party::Cheer>()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(1.0 / 60.0)))
        .add_systems(PostUpdate, land);
    crate::play::round(&mut app);
    app.world_mut().remove_resource::<Round>();
    let mut me = app.world_mut().resource_mut::<Profile>();
    me.settings.with = with;
    let players = vec![Seat { who: me.id, golfer: "saige".into() }];
    let course = if mode == Mode::Range { RANGE_AT } else { 0 };
    app.insert_resource(Plan { course, first: 0, holes: 1, players, mode, seed: 7, ..default() });
    go(&mut app, Screen::Play);
    (0..2).for_each(|_| app.update());
    app
}

fn wait(app: &mut App, s: Stage) {
    for _ in 0..4000 {
        if app.world().get_resource::<Game>().is_some_and(|g| g.stage == s) {
            return;
        }
        app.update();
    }
    panic!("never {s:?}");
}

fn hand(app: &mut App, by: finger::By, words: &str) {
    let words: Vec<_> = words.split(' ').collect();
    assert!(app.world_mut().resource_mut::<Finger>().order(by, &words, 0.32), "{words:?}");
    while app.world().resource::<Finger>().busy() {
        app.update();
    }
    (0..3).for_each(|_| app.update());
}

/// A finger that goes to a side turns the aim, and one that goes down does not. From above it moves the target.
#[test]
fn a_finger_aims_and_swings() {
    let mut app = hole(Mode::Stroke, Scheme::Left);
    let look = |app: &App| {
        let g = app.world().resource::<Game>();
        (g.stage, g.heading.to_degrees(), g.guide(0))
    };
    wait(&mut app, Stage::Aim);
    (0..100).for_each(|_| app.update());
    let from = look(&app).1;
    hand(&mut app, finger::By::Finger, "aim 0.2");
    let (stage, to, power) = look(&app);
    assert!(stage == Stage::Aim && (5.0..10.0).contains(&(to - from)), "{from:.1} {to:.1}");
    app.world_mut().write_message(Act::View);
    app.update();
    hand(&mut app, finger::By::Finger, "aim 0 -0.2");
    let (stage, _, nearer) = look(&app);
    assert!(stage == Stage::Aim && nearer < power - 0.03, "{power:.2} {nearer:.2}");
    (0..2).for_each(|_| _ = app.world_mut().write_message(Act::View));
    app.update();
    hand(&mut app, finger::By::Finger, "swing 0.7 line=8");
    wait(&mut app, Stage::Flight);
    assert!((look(&app).1 - to).abs() < 2.0, "a slanted swing does not turn it");
}

/// With three clicks a drag aims and never swings, and a click that stays where it is starts the bar.
#[test]
fn a_drag_aims_with_three_clicks_too() {
    for by in [finger::By::Finger, finger::By::Mouse] {
        let mut app = hole(Mode::Stroke, Scheme::Clicks);
        let look = |app: &App| {
            let g = app.world().resource::<Game>();
            (g.stage, g.heading.to_degrees(), g.guide(0))
        };
        wait(&mut app, Stage::Aim);
        (0..100).for_each(|_| app.update());
        let from = look(&app).1;
        hand(&mut app, by, "aim 0.2");
        let (stage, to, power) = look(&app);
        assert!(stage == Stage::Aim && (5.0..10.0).contains(&(to - from)), "{by:?}: {from:.1} {to:.1}");
        hand(&mut app, by, "aim 0 -0.3");
        (0..30).for_each(|_| app.update());
        assert_eq!((look(&app).0, look(&app).1), (Stage::Aim, to), "{by:?}: down is neither a swing nor a turn");
        app.world_mut().write_message(Act::View);
        app.update();
        hand(&mut app, by, "aim 0 -0.2");
        assert!(look(&app).0 == Stage::Aim && look(&app).2 < power - 0.03, "{by:?}: the target comes nearer");
        hand(&mut app, by, "tap");
        assert_eq!(look(&app).0, Stage::Swing, "{by:?}");
        (0..20).for_each(|_| app.update());
        hand(&mut app, by, "tap");
        wait(&mut app, Stage::Flight);
    }
}

/// On the range every ball lies on the tee again, with the same club and line, and all of them are listed.
#[test]
fn the_range_goes_on_and_on() {
    use finger::By::Keys;
    let mut app = hole(Mode::Range, Scheme::Left);
    wait(&mut app, Stage::Aim);
    (0..100).for_each(|_| app.update());
    hand(&mut app, Keys, "key ArrowDown");
    hand(&mut app, Keys, "key ArrowRight 0.4");
    let see = |app: &App| {
        let g = app.world().resource::<Game>();
        (g.club, g.heading, g.plays[0].ball, g.plays[0].strokes)
    };
    let first = see(&app);
    for n in 1..=3 {
        for _ in 0..3 {
            hand(&mut app, Keys, "key Space");
            (0..20).for_each(|_| app.update());
        }
        wait(&mut app, Stage::Rest);
        wait(&mut app, Stage::Aim);
        (0..60).for_each(|_| app.update());
        assert_eq!(see(&app), first, "ball {n}");
        let r = app.world().resource::<Round>();
        assert_eq!((r.shots.len(), r.pattern(first.0).balls), (n, n));
        // A trail from the tee to where the ball came down, as far as the numbers say.
        let s = &r.shots[n - 1];
        let far = s.path[0].xz().distance(s.land().expect("it flew").xz()) as f64;
        assert!(s.path.len() == 20 && (far - s.shot.carry).abs() < 3.0, "{far} {:?}", s.shot);
    }
}

/// Every flag of the range can be chosen, and the first one again. Only its own nearest ball is kept for each.
#[test]
fn every_flag_of_the_range() {
    use finger::By::Keys;
    let mut app = hole(Mode::Range, Scheme::Left);
    wait(&mut app, Stage::Aim);
    let see = |app: &App| {
        let (g, r) = (app.world().resource::<Game>(), app.world().resource::<Round>());
        (r.plan.field.flag, g.map.pin, g.plays[0].to_pin(), g.club, g.heading)
    };
    let settled = |app: &mut App| {
        let began = std::time::Instant::now();
        while began.elapsed().as_secs() < 60 {
            app.update();
            std::thread::sleep(Duration::from_millis(1));
            // The flag first, then what the caddie says about it.
            let g = app.world().resource::<Game>();
            if g.turning.is_none() && g.thinking.is_none() {
                return see(app);
            }
        }
        panic!("never turned");
    };
    let first = settled(&mut app);
    let step = |app: &mut App, by: i32| {
        app.world_mut().write_message(Act::Hole(by));
        settled(app)
    };
    let all: Vec<_> = (0..7).map(|_| step(&mut app, 1)).collect();
    assert_eq!(all[6], first, "round and back again");
    let mut far: Vec<_> = all.iter().map(|x| (x.0, (x.2 / 0.9144).round() as u32)).collect();
    far.sort();
    let signs = [50, 75, 100, 125, 150, 200, 250];
    assert!(far.iter().zip(signs).enumerate().all(|(i, (a, b))| a.0 == i && a.1.abs_diff(b) <= 1), "{far:?}");
    assert!(all.iter().any(|x| x.3 != first.3), "the caddie takes another club");
    assert_eq!(step(&mut app, -1).0, first.0 - 1);
    assert_eq!(app.world().resource::<Profile>().settings.field.flag, first.0 - 1, "the next visit begins here");
    let mut best = f32::MAX;
    for _ in 0..2 {
        for _ in 0..3 {
            hand(&mut app, Keys, "key Space");
            (0..20).for_each(|_| app.update());
        }
        wait(&mut app, Stage::Rest);
        let near = app.world().resource::<Round>().near.expect("it lies on the field");
        best = best.min(near);
        let me = app.world().resource::<Profile>();
        let kept: Vec<_> = me.flags[0].iter().enumerate().filter_map(|(i, v)| v.map(|v| (i, v))).collect();
        assert_eq!((kept, me.flags[1].len()), (vec![(first.0 - 1, best)], 0));
        let id = &fairwhirl_content::course::the_range().id;
        assert!(!me.progress.bests.screen.courses.contains_key(id), "no marks of a course");
        wait(&mut app, Stage::Aim);
    }
    step(&mut app, 1);
    assert_eq!(app.world().resource::<Round>().near, None);
}

/// A painted ring or fairway instead of the flags: the arrows move it, the balls at it are counted, no flag gets a mark,
/// and if wanted the ring goes somewhere else by itself.
#[test]
fn painted_targets_of_the_range() {
    use fairwhirl_core::range::{Goal, Target};
    use finger::By::Keys;
    let mut app = hole(Mode::Range, Scheme::Left);
    wait(&mut app, Stage::Aim);
    let units = app.world().resource::<Profile>().settings.units;
    let settled = |app: &mut App| {
        let began = std::time::Instant::now();
        while began.elapsed().as_secs() < 60 {
            app.update();
            std::thread::sleep(Duration::from_millis(1));
            let g = app.world().resource::<Game>();
            if g.turning.is_none() && g.thinking.is_none() {
                return (g.target, g.plays[0].to_pin(), app.world().resource::<Hud>().target);
            }
        }
        panic!("never turned");
    };
    let choose = |app: &mut App, goal: Goal, every: u8| {
        hand(app, Keys, "key Escape");
        let f = &mut app.world_mut().resource_mut::<Profile>().settings.field;
        (f.goal, f.every, f.short, f.long) = (goal, every, 60, 100);
        hand(app, Keys, "key Escape");
        wait(app, Stage::Aim);
        settled(app)
    };
    let hit = |app: &mut App| {
        for _ in 0..3 {
            hand(app, Keys, "key Space");
            (0..20).for_each(|_| app.update());
        }
        wait(app, Stage::Rest);
        let r = app.world().resource::<Round>();
        let seen = (r.near, r.shots.last().and_then(|s| s.aimed));
        wait(app, Stage::Aim);
        seen
    };
    let place = app.world().resource::<Loaded>().order;
    let (at, far, told) = choose(&mut app, Goal::Ring, 0);
    assert_eq!((at, told), (Target::ring(150, units), at));
    assert!((far - 150.0 * 0.9144).abs() < 1.0, "the caddie and the camera go by the ring: {far}");
    app.world_mut().write_message(Act::Hole(-1));
    app.update();
    let (at, ..) = settled(&mut app);
    assert_eq!((at, app.world().resource::<Profile>().settings.field.far), (Target::ring(145, units), 145));
    let (near, aimed) = hit(&mut app);
    let (near, (played, good)) = (near.expect("it lies on the field"), aimed.expect("it was played at the ring"));
    let Target::Ring(ring) = at else { panic!() };
    assert_eq!((played, good), (at, near as f64 <= ring.radius));
    let r = app.world().resource::<Round>();
    assert_eq!((r.good(at, None), r.row(at)), ((good as usize, 1), 1));
    // Several quick steps: only the last one counts.
    (0..3).for_each(|_| _ = app.world_mut().write_message(Act::Hole(1)));
    app.update();
    app.world_mut().write_message(Act::Hole(1));
    assert_eq!(settled(&mut app).0, Target::ring(165, units));
    // A fairway: how far the ball lies from something says nothing there.
    assert_eq!(choose(&mut app, Goal::Lane, 0).0, Target::lane(30, units));
    app.world_mut().write_message(Act::Hole(1));
    app.update();
    let (at, ..) = settled(&mut app);
    assert_eq!(at, Target::lane(35, units));
    let (near, aimed) = hit(&mut app);
    assert!(near.is_none() && aimed.is_some_and(|a| a.0 == at));
    // By itself, always between the two and never the same again. What was chosen stays as it was.
    let mut at = choose(&mut app, Goal::Ring, 1).0;
    assert_eq!(at, Target::ring(100, units), "no farther than the longest");
    for _ in 0..3 {
        let (_, aimed) = hit(&mut app);
        assert_eq!(aimed.map(|a| a.0), Some(at));
        let new = settled(&mut app).0;
        assert!(new != at && (60..=100).step_by(5).any(|f| new == Target::ring(f, units)), "{at:?} {new:?}");
        at = new;
    }
    assert_eq!(app.world().resource::<Profile>().settings.field.far, 165);
    assert_eq!(choose(&mut app, Goal::Flag, 0).0, Target::Flag(3));
    assert!(app.world().resource::<Profile>().flags.iter().flatten().all(|f| f.is_none()), "nothing was played at a flag");
    assert!(app.world().resource::<Loaded>().order == place, "the place was never made anew");
}

/// Light and wind are chosen on the pause page. The place is made anew, and the balls stay in the list.
#[test]
fn light_and_wind_of_the_range() {
    use finger::By::Keys;
    let mut app = hole(Mode::Range, Scheme::Left);
    wait(&mut app, Stage::Aim);
    for _ in 0..3 {
        hand(&mut app, Keys, "key Space");
        (0..20).for_each(|_| app.update());
    }
    wait(&mut app, Stage::Rest);
    wait(&mut app, Stage::Aim);
    let calm = app.world().resource::<Loaded>().order;
    assert_eq!((calm.wind, calm.sky), (Vec2::ZERO, Some(LIGHTS[0].0)));
    app.world_mut().write_message(Act::Hole(1));
    (0..5).for_each(|_| app.update());
    let flag = app.world().resource::<Round>().plan.field.flag;
    hand(&mut app, Keys, "key Escape");
    // The list of balls lies over the pause page, and leads back there.
    app.world_mut().write_message(Tapped(Tap::Act(Act::Balls)));
    (0..3).for_each(|_| app.update());
    let open = |app: &App| (app.world().resource::<Hud>().paused, app.world().resource::<Hud>().balls);
    assert_eq!(open(&app), (true, true));
    app.world_mut().write_message(Tapped(Tap::Act(Act::Out(0))));
    (0..3).for_each(|_| app.update());
    assert_eq!(app.world().resource::<Round>().balls().count(), 0);
    hand(&mut app, Keys, "key Escape");
    (0..3).for_each(|_| app.update());
    assert_eq!(open(&app), (true, false));
    // Three steps of wind, from the tee to the right, in the evening.
    for (o, n) in [(Opt::FieldWind, 3), (Opt::FieldTo, 2), (Opt::Light, 1)] {
        for _ in 0..n {
            app.world_mut().write_message(Tapped(Tap::Set(o, 1)));
            app.update();
        }
    }
    assert!(app.world().resource::<Loaded>().order == calm, "not while it is still being chosen");
    hand(&mut app, Keys, "key Escape");
    (0..5).for_each(|_| app.update());
    wait(&mut app, Stage::Aim);
    let new = app.world().resource::<Loaded>().order;
    assert!(new.wind.x > 2.6 && new.wind.y.abs() < 0.01 && new.sky == Some(LIGHTS[1].0), "{new:?}");
    let (g, r) = (app.world().resource::<Game>(), app.world().resource::<Round>());
    assert_eq!((r.shots.len(), r.plan.field.flag, g.map.pin), (1, flag, g.map.toward(flag).pin));
    // Real balls have the wind of the range as well, whatever was set for the courses.
    app.world_mut().resource_mut::<crate::app::Monitor>().kind = SensorKind::Simulated;
    app.world_mut().resource_mut::<Profile>().settings.conditions.wind = Some(9.0);
    go(&mut app, Screen::Home);
    (0..2).for_each(|_| app.update());
    app.world_mut().write_message(Tapped(Tap::Range));
    (0..4).for_each(|_| app.update());
    wait(&mut app, Stage::Aim);
    let (g, r) = (app.world().resource::<Game>(), app.world().resource::<Round>());
    assert!(r.real() && r.plan.field.flag == flag && (g.air.wind.x - new.wind.x as f64).abs() < 0.01, "{:?}", g.air.wind);
}

/// From the range one walks straight to the first tee, with everybody who was going to play, and nothing of the range counts.
#[test]
fn from_the_range_to_the_first_tee() {
    use finger::By::Keys;
    let mut app = hole(Mode::Range, Scheme::Left);
    let me = app.world().resource::<Profile>().clone();
    let guest = app.world_mut().resource_mut::<Roster>().guest(&me, "saige");
    let mut desk = app.world_mut().resource_mut::<Desk>();
    (desk.mode, desk.length, desk.hole) = (Mode::Range, 2, 0);
    desk.line = [me.id, guest].map(|who| Seat { who, golfer: "juno".into() }).to_vec();
    wait(&mut app, Stage::Aim);
    (0..100).for_each(|_| app.update());
    // The camera that stays is chosen on the pause page.
    hand(&mut app, Keys, "key Escape");
    app.world_mut().write_message(Tapped(Tap::Set(Opt::Stays, 1)));
    (0..3).for_each(|_| app.update());
    let words: Vec<_> = {
        let w = app.world_mut();
        w.query::<&Text>().iter(w).map(|t| t.0.clone()).collect()
    };
    assert!(["Camera: stays at the ball", "To the first tee"].iter().all(|w| words.iter().any(|x| x == w)), "{words:?}");
    hand(&mut app, Keys, "key Escape");
    for _ in 0..3 {
        hand(&mut app, Keys, "key Space");
        (0..20).for_each(|_| app.update());
    }
    wait(&mut app, Stage::Rest);
    let old = app.world().resource::<Round>().id;
    app.world_mut().write_message(Tapped(Tap::Tee));
    (0..4).for_each(|_| app.update());
    wait(&mut app, Stage::Aim);
    let (r, g) = (app.world().resource::<Round>(), app.world().resource::<Game>());
    assert!(r.id > old && r.plan.mode == Mode::Stroke && r.plan.holes == 3 && r.shots.is_empty());
    assert_eq!((r.hole, r.players.len(), g.plays.len()), (0, 2, 2));
    assert!(g.plays.iter().all(|p| p.strokes == 0) && r.players.iter().all(|p| p.card.holes.is_empty()));
}

/// One of two hits real balls and sees with their own eyes, the other one swings on the screen, golfer and all.
#[test]
fn everybody_plays_their_own_way() {
    let mut app = hole(Mode::Stroke, Scheme::Left);
    app.world_mut().resource_mut::<crate::app::Monitor>().kind = SensorKind::Simulated;
    let golfer = "juno".to_string();
    let who = app.world_mut().resource_scope(|w, mut crew: Mut<Roster>| {
        let mut me = w.resource_mut::<Profile>();
        let who = crew.guest(&me, &golfer);
        crew.edit(&mut me, who).unwrap().settings.thumb = true;
        who
    });
    let me = app.world().resource::<Profile>().id;
    let players = vec![Seat { who: me, golfer: "saige".into() }, Seat { who, golfer }];
    go(&mut app, Screen::Home);
    (0..2).for_each(|_| app.update());
    app.insert_resource(Plan { course: 0, first: 0, holes: 1, players, mode: Mode::Stroke, seed: 7, ..default() });
    go(&mut app, Screen::Play);
    (0..2).for_each(|_| app.update());
    wait(&mut app, Stage::Aim);
    let see = |app: &mut App, turn: usize| {
        app.world_mut().resource_mut::<Round>().turn = turn;
        (0..2).for_each(|_| app.update());
        let r = app.world().resource::<Round>();
        (r.real(), r.bare(), app.world().resource::<Hud>().by_club)
    };
    assert_eq!(see(&mut app, 0), (true, true, true));
    assert_eq!(see(&mut app, 1), (false, false, false));
    let r = app.world().resource::<Round>();
    assert!(r.with_sensor && r.players[0].real && !r.players[1].real);
    // A real ball that is hit now waits for the turn of a real player, and is played then.
    let measured = fairwhirl_sensors::Measurements { ball_speed: Some(60.0), angle: Some(12.0), ..default() };
    let shot = fairwhirl_sensors::Shot { id: 5, source: "t", device: "t".into(), putt: false, ball_speed: 60.0, measured };
    app.world_mut().resource_mut::<crate::app::Monitor>().waiting.push_back(shot);
    app.add_systems(PreUpdate, crate::sensor::deliver);
    (0..30).for_each(|_| app.update());
    assert_eq!(app.world().resource::<crate::app::Monitor>().waiting.len(), 1);
    assert_eq!(app.world().resource::<Game>().stage, Stage::Aim);
    app.world_mut().resource_mut::<Round>().turn = 0;
    (0..3).for_each(|_| app.update());
    assert_eq!(app.world().resource::<Game>().live.as_ref().map(|l| l.launch.speed), Some(60.0));
    // What is chosen for one stays with them when the turn goes to and fro.
    let thumbs = |app: &mut App, id: u64| {
        app.world_mut().resource_scope(|w, mut crew: Mut<Roster>| {
            let mut me = w.resource_mut::<Profile>();
            crew.turn_to(&mut me, id);
            (me.settings.thumb, me.settings.camera)
        })
    };
    app.world_mut().resource_mut::<Profile>().settings.camera = SensorView::Behind;
    let (a, b) = (app.world().resource::<Profile>().id, if app.world().resource::<Profile>().id == me { who } else { me });
    let first = thumbs(&mut app, b);
    assert_eq!((first.0, first.1), (b == who, SensorView::Eyes));
    assert_eq!(thumbs(&mut app, a), (a == who, SensorView::Behind));
}

/// With a launch monitor one key does each thing between two balls.
#[test]
fn keys_of_the_simulator() {
    use finger::By::Keys;
    let mut app = hole(Mode::Stroke, Scheme::Left);
    wait(&mut app, Stage::Aim);
    app.world_mut().resource_mut::<Round>().with_sensor = true;
    (0..60).for_each(|_| app.update());
    let club = |app: &App| app.world().resource::<Game>().club;
    let first = club(&app);
    hand(&mut app, Keys, "key KeyK");
    assert_eq!(club(&app), first.step(1));
    hand(&mut app, Keys, "key KeyI");
    assert_eq!(club(&app), first);
    hand(&mut app, Keys, "key KeyU");
    assert_eq!(club(&app), Club::Putter);
    hand(&mut app, Keys, "key KeyU");
    assert_ne!(club(&app), Club::Putter);
    let rule = app.world().resource::<Round>().rule().putting;
    hand(&mut app, Keys, "key KeyU 0.1 shift");
    assert_eq!(app.world().resource::<Round>().rule().putting, rule.next());
    hand(&mut app, Keys, "key KeyJ");
    assert_eq!(app.world().resource::<Game>().view, 2);
    hand(&mut app, Keys, "key F3");
    assert_eq!(app.world().resource::<Game>().view, 0);
    let (now, heading) = (club(&app), app.world().resource::<Game>().heading);
    hand(&mut app, Keys, "key KeyO");
    assert_eq!(app.world().resource::<Game>().stage, Stage::Flyover);
    (0..40).for_each(|_| app.update());
    hand(&mut app, Keys, "key Space");
    wait(&mut app, Stage::Aim);
    assert_eq!((club(&app), app.world().resource::<Game>().heading), (now, heading), "as it was before the look");
    let hud = |app: &App| {
        let h = app.world().resource::<Hud>();
        (h.paused, h.help, h.hide, h.no_sign)
    };
    for (key, want) in [
        ("KeyH", (false, false, true, false)),
        ("KeyH", (false, false, false, false)),
        ("KeyP", (false, false, false, true)),
        ("KeyP", (false, false, false, false)),
        ("F1", (true, true, false, false)),
        ("F1", (false, false, false, false)),
        ("F1", (true, true, false, false)),
        ("Escape", (false, false, false, false)),
        ("KeyT", (true, false, false, false)),
        ("KeyT", (false, false, false, false)),
    ] {
        hand(&mut app, Keys, &format!("key {key}"));
        assert_eq!(hud(&app), want, "{key}");
    }
    // The meter is only there for putts on the screen.
    app.world_mut().resource_mut::<Game>().club = Club::Putter;
    for (putting, want) in [(Putting::OnScreen, false), (Putting::Real, true)] {
        app.world_mut().resource_mut::<Round>().players[0].rule.putting = putting;
        (0..2).for_each(|_| app.update());
        assert_eq!(app.world().resource::<Hud>().by_club, want, "{putting:?}");
    }
}

#[test]
fn keys_move_the_target_and_choose_the_shot() {
    use finger::By::Keys;
    let mut app = hole(Mode::Stroke, Scheme::Left);
    wait(&mut app, Stage::Aim);
    let mut g = app.world_mut().resource_mut::<Game>();
    let pin = g.map.pin;
    let at = |g: &Game, z: f64| glam::DVec3::new(pin.x, g.map.height(pin.x, pin.y + z), pin.y + z);
    (g.plays[0].ball, g.plays[0].lie, g.club, g.advice) = (at(&g, 45.0), Surface::Fairway, Club::Sand, None);
    g.thinking = None;
    (0..3).for_each(|_| app.update());
    let see = |app: &App| {
        let g = app.world().resource::<Game>();
        (g.kind, g.guide(0), g.club)
    };
    let full = see(&app).1;
    hand(&mut app, Keys, "key ArrowUp 0.3 shift");
    assert!(see(&app).1 > full + 0.01 && see(&app).2 == Club::Sand, "further: {full} {:?}", see(&app));
    hand(&mut app, Keys, "key KeyT");
    let (kind, pitch, _) = see(&app);
    assert!(kind == ShotKind::Pitch && pitch > full, "the meter is longer: {full:.2} {pitch:.2}");
    // A club that cannot do it takes a full swing.
    app.world_mut().resource_mut::<Game>().kind = ShotKind::Flop;
    (0..3).for_each(|_| hand(&mut app, Keys, "key ArrowUp"));
    assert_eq!(see(&app).0, ShotKind::Full);
    // The way of a putt, three times and no more.
    let mut g = app.world_mut().resource_mut::<Game>();
    (g.plays[0].ball, g.plays[0].lie, g.club, g.far) = (at(&g, 5.0), Surface::Green, Club::Putter, 0.0);
    for i in 0..5 {
        app.world_mut().resource_mut::<Game>().preview = None;
        hand(&mut app, Keys, "key KeyB");
        let g = app.world().resource::<Game>();
        assert_eq!(g.preview.is_some(), i < 3, "{i}");
        if let Some((path, _)) = &g.preview {
            let end = path.last().unwrap();
            assert!(end.distance(at(g, 5.0).as_vec3()) > 3.0, "{end}");
        }
    }
}

/// What a new player presses first at the ball does something: Enter swings, and the lower button shows how the stick does.
#[test]
fn the_first_press_is_answered() {
    let mut app = hole(Mode::Stroke, Scheme::Left);
    wait(&mut app, Stage::Aim);
    let see = |app: &App| (app.world().resource::<Game>().stage, app.world().resource::<Hud>().nudge > 0.0);
    order(&mut app, "south");
    let mut nudged = false;
    for _ in 0..30 {
        app.update();
        nudged |= see(&app) == (Stage::Aim, true);
    }
    assert!(nudged);
    (0..180).for_each(|_| app.update());
    assert_eq!(see(&app), (Stage::Aim, false), "it stops by itself");
    hand(&mut app, finger::By::Keys, "key Enter");
    assert_eq!(see(&app).0, Stage::Swing);
}

/// Who looks at a launch monitor and goes without one still putts as before.
#[test]
fn a_monitor_that_was_only_tried_leaves_the_putting() {
    use fairwhirl_core::round::Putting;
    let mut app = table(UVec2::new(1280, 720));
    let mut press = |k: SensorKind| {
        app.world_mut().write_message(Tapped(Tap::Sensor(k)));
        (0..2).for_each(|_| app.update());
        let s = &app.world().resource::<Profile>().settings;
        s.rule_with(s.sensor != SensorKind::Off).putting
    };
    assert_eq!(press(SensorKind::OpenConnect), Putting::None);
    assert_eq!(press(SensorKind::Simulated), Putting::None);
    assert_eq!(press(SensorKind::Off), Putting::OnScreen);
}

/// Who presses twice at the end of the last hole sees the results, and can play again from there.
#[test]
fn the_results_are_not_skipped() {
    let mut app = table(UVec2::new(1280, 720));
    round(&mut app, 1, 1, false, Mode::Stroke);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(1.0 / 30.0)));
    go(&mut app, Screen::Results);
    app.update();
    let again = |app: &mut App| {
        app.world_mut().write_message(Tapped(Tap::Again));
        (0..3).for_each(|_| app.update());
        *app.world().resource::<State<Screen>>().get()
    };
    assert_eq!(again(&mut app), Screen::Results);
    (0..45).for_each(|_| app.update());
    assert_eq!(again(&mut app), Screen::Play);
}

/// The Back of a phone: from each page to where its own arrow goes, and in a round to the pause and on again.
#[test]
fn the_back_of_a_phone() {
    let mut app = hole(Mode::Stroke, Scheme::Left);
    let back = |app: &mut App| {
        hand(app, finger::By::Keys, "key BrowserBack");
        let help = app.world().resource::<Hud>().help;
        (*app.world().resource::<State<Screen>>().get(), app.world().resource::<Hud>().paused, help)
    };
    wait(&mut app, Stage::Aim);
    assert_eq!(back(&mut app), (Screen::Play, true, false));
    assert!(!app.world().resource::<Pads>().typed, "it is no keyboard");
    app.world_mut().write_message(Tapped(Tap::Help));
    (0..3).for_each(|_| app.update());
    assert!(app.world().resource::<Hud>().help);
    assert_eq!(back(&mut app), (Screen::Play, true, false), "from the controls to the pause");
    assert_eq!(back(&mut app), (Screen::Play, false, false));
    for (from, to) in [
        (Screen::Settings, Screen::Home),
        (Screen::Golfers, Screen::Home),
        (Screen::Progress, Screen::Home),
        (Screen::Sensor, Screen::Home),
        (Screen::Who, Screen::Home),
        (Screen::Games, Screen::Home),
        (Screen::Drills, Screen::Home),
        (Screen::Cup, Screen::Home),
        (Screen::Courses, Screen::Who),
        (Screen::Home, Screen::Title),
    ] {
        go(&mut app, from);
        (0..3).for_each(|_| app.update());
        assert_eq!(back(&mut app).0, to, "{from:?}");
    }
    // The page of courses has three doors.
    for from in [Screen::Title, Screen::Home, Screen::Courses] {
        go(&mut app, from);
        app.world_mut().write_message(Tapped(Tap::Go(Screen::Shelf)));
        (0..3).for_each(|_| app.update());
        assert_eq!(*app.world().resource::<State<Screen>>().get(), Screen::Shelf);
        assert_eq!(back(&mut app).0, from);
    }
}

/// A finger and a controller get through the lesson, also in the hands of somebody who only ever swings straight.
#[test]
fn the_lesson_can_be_finished_with_everything() {
    use finger::By;
    for (by, with) in [(Some(By::Finger), Scheme::Left), (None, Scheme::Clicks)] {
        let mut app = hole(Mode::Lesson, with);
        app.world_mut().resource_mut::<Profile>().taught = false;
        match by {
            Some(by) => assert!(app.world_mut().resource_mut::<Finger>().order(by, &["play"], 0.32)),
            None => order(&mut app, "play"),
        }
        let (mut frames, mut steps, mut balls) = (0, vec![], 0);
        while *app.world().resource::<State<Screen>>().get() == Screen::Play {
            app.update();
            frames += 1;
            let strikes = app.world().resource::<Messages<crate::play::Moment>>();
            balls += strikes.iter_current_update_messages().filter(|m| matches!(m, crate::play::Moment::Strike { .. })).count();
            // After a ball the card still speaks of its step.
            if let Some(c) = app.world().resource::<crate::play::lesson::Lesson>().card()
                && c.good.is_none()
                && steps.last() != Some(&c.step)
            {
                steps.push(c.step);
            }
            assert!(frames < 40_000, "{by:?} {with:?}: still in step {steps:?} after {balls} balls");
        }
        println!("{by:?} {with:?}: {balls} balls");
        assert_eq!(steps, (1..=crate::play::lesson::STEPS).collect::<Vec<_>>());
        assert!(app.world().resource::<Profile>().taught && balls < 26, "{balls}");
    }
}

/// Whoever does what the card says is told so, and is through each step with one ball. Whoever does not is told why.
#[test]
fn the_lesson_says_what_was_right_and_what_was_not() {
    use crate::play::lesson::{Card, Lesson, STEPS};
    let card = |app: &App| app.world().resource::<Lesson>().card().expect("a card");
    let rest = |app: &mut App| -> Card {
        wait(app, Stage::Rest);
        (0..3).for_each(|_| app.update());
        card(app)
    };
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum With {
        Finger,
        Keys,
        Stick,
    }
    let swing = |app: &mut App, with: With, power: f64, line: f32, boost: bool| match with {
        With::Finger | With::Keys => {
            let by = if with == With::Keys { finger::By::Keys } else { finger::By::Finger };
            let (hold, guide) = (if boost { 0.9 } else { 0.12 }, app.world().resource::<Game>().guide(0));
            hand(app, by, &format!("swing {power} guide={guide} line={line} hold={hold}"));
        }
        With::Stick => {
            let full = app.world().resource::<Game>().guide(0);
            let share = (power / crate::play::input::reach(full) as f64).min(1.0) as f32;
            order(app, &format!("lstick 0 {} 0.45", -crate::play::stick::pull(share)));
            if boost {
                (0..3).for_each(|_| order(app, "hold south 0.05"));
            }
            (0..12).for_each(|_| app.update());
            order(app, &format!("lstick {} 1 0.12", line / 20.0));
            order(app, "lstick 0 0 0.05");
        }
    };
    for with in [With::Stick, With::Keys, With::Finger] {
        let mut app = hole(Mode::Lesson, Scheme::Left);
        if with == With::Stick {
            // As it comes from the menus, in somebody's hands.
            wait(&mut app, Stage::Aim);
            order(&mut app, "hold south 0.05");
        }
        let mut balls = 0;
        // First a slip, a swing far from the mark, and one without what the step is about.
        for step in 1..STEPS {
            for right in [false, true] {
                // One of them shows all that can go wrong.
                if !right && with != With::Finger {
                    continue;
                }
                wait(&mut app, Stage::Aim);
                (0..80).for_each(|_| app.update());
                let now = card(&app);
                assert!(now.step == step && now.shown && now.good.is_none(), "{with:?} {step} {right}: {now:?}");
                assert_eq!(now.text.starts_with("Once more: "), right && with == With::Finger, "{with:?} {step}: {now:?}");
                let g = app.world().resource::<Game>();
                let (guide, club) = (g.guide(0), g.club);
                if step == 2 {
                    assert!((0.4..0.75).contains(&guide), "the mark is in the middle: {guide:.2} with {club:?}");
                }
                match (step, right) {
                    (1, false) => swing(&mut app, with, 0.2, 0.0, false),
                    (2, false) => swing(&mut app, with, guide + 0.25, 0.0, false),
                    (3, true) => swing(&mut app, with, guide, 8.0, false),
                    (4, true) => swing(&mut app, with, 1.0, 0.0, true),
                    (5, true) => {
                        swing(&mut app, with, guide, 0.0, false);
                        wait(&mut app, Stage::Flight);
                        (0..50).for_each(|_| app.update());
                        let air = card(&app);
                        assert!(air.shown && air.text.contains("in the air"), "{air:?}");
                        match with {
                            With::Finger => hand(&mut app, finger::By::Finger, "swipe 0.5 0"),
                            With::Keys => hand(&mut app, finger::By::Keys, "key ArrowRight 0.2"),
                            With::Stick => {
                                order(&mut app, "lstick 1 0 0.1");
                                order(&mut app, "hold south 0.1");
                                order(&mut app, "lstick 0 0 0.05");
                            }
                        }
                        assert_eq!(card(&app).good, Some(true));
                    }
                    (6 | 7, true) => {
                        match (step, with) {
                            (6, With::Finger) => hand(&mut app, finger::By::Finger, "aim 0.12"),
                            (6, With::Keys) => hand(&mut app, finger::By::Keys, "key ArrowLeft 0.5"),
                            (6, With::Stick) => order(&mut app, "hold right 0.5"),
                            (_, With::Finger) => _ = app.world_mut().write_message(Act::Club(-1)),
                            (_, With::Keys) => hand(&mut app, finger::By::Keys, "key ArrowDown"),
                            (_, With::Stick) => order(&mut app, "l"),
                        }
                        (0..3).for_each(|_| app.update());
                        assert_eq!(card(&app).good, Some(true), "{with:?} {step}: told at once");
                        swing(&mut app, with, 0.8, 0.0, false);
                    }
                    _ => swing(&mut app, with, guide.min(1.0), 0.0, false),
                }
                balls += 1;
                let told = rest(&mut app);
                let last = app.world().resource::<Game>().last;
                assert_eq!(
                    (told.step, told.good),
                    (step, Some(right)),
                    "{with:?}, guide {guide:.2} {club:?}: {told:?}, {last:?}"
                );
            }
        }
        println!("{with:?}: {balls} balls and the putts");
        wait(&mut app, Stage::Aim);
        (0..3).for_each(|_| app.update());
        assert_eq!((card(&app).step, app.world().resource::<Game>().club), (STEPS, Club::Putter));
    }
}

#[test]
fn three_holes_with_a_finger() {
    plays(With::Hand(finger::By::Finger), 1.0 / 60.0);
}

#[test]
fn three_holes_with_a_mouse_and_few_frames() {
    plays(With::Hand(finger::By::Mouse), 1.0 / 30.0);
}

#[test]
fn three_holes_with_the_keyboard() {
    plays(With::Hand(finger::By::Keys), 1.0 / 60.0);
}

#[test]
fn three_holes_with_each_way_to_swing_on_a_controller() {
    for with in Scheme::ALL {
        plays(With::Pad(with), 1.0 / 60.0);
    }
}

/// Somebody starts the game for the first time, types a name, picks a golfer, plays all 18 holes,
/// changes a setting and quits, and touches nothing but a controller. The physics are the real ones.
#[test]
fn the_whole_game_with_a_controller() {
    let mut app = table(UVec2::new(1280, 720));
    app.init_resource::<crate::pipes::Pipes>()
        .init_resource::<crate::play::lesson::Lesson>()
        .add_message::<crate::party::Cheer>()
        .add_systems(PostUpdate, land);
    crate::play::round(&mut app);
    app.insert_resource(Roster::default());
    app.insert_resource(Profile { id: 5, ..default() });
    app.world_mut().remove_resource::<Round>();
    let at = |app: &App| *app.world().resource::<State<Screen>>().get();
    go(&mut app, Screen::Title);
    app.update();
    order(&mut app, "south");
    assert_eq!(at(&app), Screen::Name);
    for words in ["type Zoe B", "go Golfer", "go Crappy Gilmoor", "start"] {
        order(&mut app, words);
    }
    assert_eq!(at(&app), Screen::Home);
    let me = app.world().resource::<Profile>();
    assert_eq!((me.name.as_str(), me.golfer.as_str()), ("Zoe B", "crappy"));
    order(&mut app, "go Golfers");
    order(&mut app, "r");
    order(&mut app, "go Choose");
    assert_eq!(app.world().resource::<Profile>().golfer, "saige");
    order(&mut app, "go Play golf");
    order(&mut app, "go To the course");
    // The first round is a short one, and another can be picked.
    let choice =
        |app: &App| (LENGTHS[app.world().resource::<Desk>().length].0, app.world().resource::<Profile>().settings.rule.tees);
    assert_eq!(choice(&app), (3, Tees::Front));
    for words in ["to 3 holes", "left", "left"] {
        order(&mut app, words);
    }
    assert_eq!(choice(&app), (18, Tees::Front));
    order(&mut app, "start");
    assert_eq!(at(&app), Screen::Play);
    order(&mut app, "play");
    let mut frames = 0;
    while at(&app) != Screen::Results {
        app.update();
        frames += 1;
        let hud = app.world().resource::<Hud>();
        assert!(frames < 60_000, "still on hole {} after {} shots, {:?}", hud.hole, hud.strokes, hud.stage);
    }
    order(&mut app, "play off");
    let card = app.world().resource::<Round>().players[0].card.clone();
    assert_eq!(card.holes.len(), 18);
    println!("{} shots, {} frames", card.holes.iter().map(|h| h.score).sum::<u32>(), frames);
    // As good as the caddie's advice: the stick and the button do what was meant.
    assert!(card.to_par() < 12, "{}", card.to_par());
    order(&mut app, "east");
    assert_eq!(at(&app), Screen::Home);
    order(&mut app, "go Settings");
    order(&mut app, "to Units");
    let old = app.world().resource::<Profile>().settings.units;
    order(&mut app, "right");
    assert_ne!(app.world().resource::<Profile>().settings.units, old);
    order(&mut app, "east");
    order(&mut app, "east");
    assert_eq!(at(&app), Screen::Title);
    let gone = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = gone.clone();
    app.add_systems(Last, move |mut exit: MessageReader<AppExit>| {
        if exit.read().next().is_some() {
            seen.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    order(&mut app, "go Quit");
    assert!(gone.load(std::sync::atomic::Ordering::Relaxed));
}

/// A course of nine: the whole of it is a round, chosen, played and written down as one.
#[test]
fn nine_holes_are_a_round_where_there_are_no_more() {
    let mut app = table(UVec2::new(1280, 720));
    app.init_resource::<crate::pipes::Pipes>()
        .init_resource::<crate::play::lesson::Lesson>()
        .add_message::<crate::party::Cheer>()
        .add_systems(PostUpdate, land);
    crate::play::round(&mut app);
    let mut book = app.world_mut().resource_mut::<Book>();
    let course = &mut book.courses[0];
    course.holes.truncate(9);
    let id = course.id.clone();
    app.insert_resource(Roster::default());
    app.insert_resource(Profile { id: 5, name: "Zoe".into(), golfer: "saige".into(), taught: true, ..default() });
    app.world_mut().remove_resource::<Round>();
    go(&mut app, Screen::Home);
    app.update();
    for words in ["go Play golf", "go To the course", "to 3 holes", "left"] {
        order(&mut app, words);
    }
    assert_eq!(app.world().resource::<Desk>().length, 0, "nothing between three holes and all of them");
    order(&mut app, "to 9 holes");
    order(&mut app, "start");
    assert_eq!(app.world().resource::<Plan>().holes, 9);
    order(&mut app, "play");
    let mut frames = 0;
    while *app.world().resource::<State<Screen>>().get() != Screen::Results {
        app.update();
        frames += 1;
        assert!(frames < 60_000, "still on hole {}", app.world().resource::<Hud>().hole);
    }
    let card = app.world().resource::<Round>().players[0].card.clone();
    let me = app.world().resource::<Profile>();
    let marks = &me.progress.bests.screen.courses[&id];
    assert_eq!((card.holes.len(), me.history.len(), me.progress.value(Metric::Rounds)), (9, 1, 1.0));
    assert!(marks.round.values().eq([&card.total()]) && marks.front.is_empty() && marks.back.is_empty());
}

/// The words of the lesson and of the meter are for what was used last, also right after the menus.
#[test]
fn the_words_are_for_what_is_used() {
    use finger::By;
    let mut app = table(UVec2::new(1280, 720));
    (0..4).for_each(|_| app.update());
    let of = |app: &mut App, by, words| {
        hand(app, by, words);
        let p = app.world().resource::<crate::pad::Pads>();
        (p.typed, p.used)
    };
    assert_eq!(of(&mut app, By::Keys, "key ArrowDown"), (true, false));
    assert_eq!(of(&mut app, By::Finger, "tap"), (false, false));
    assert_eq!(of(&mut app, By::Keys, "key ArrowDown"), (true, false));
    order(&mut app, "down");
    let p = app.world().resource::<crate::pad::Pads>();
    assert_eq!((p.typed, p.used), (false, true));
}

/// The game as it starts with this folder, on its first page.
fn started(dir: &Path) -> App {
    let mut app = table(UVec2::new(1280, 720));
    app.init_resource::<crate::pipes::Pipes>()
        .init_resource::<crate::play::lesson::Lesson>()
        .add_message::<crate::party::Cheer>()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)))
        .add_systems(PostUpdate, land);
    crate::play::round(&mut app);
    app.world_mut().remove_resource::<Round>();
    crate::store::open(&mut app, Some(dir.into()));
    go(&mut app, Screen::Home);
    (0..4).for_each(|_| app.update());
    app
}

/// What a disk holds at this moment, whatever is being written.
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for e in std::fs::read_dir(from).expect("a folder").flatten() {
        let (a, b) = (e.path(), to.join(e.file_name()));
        if a.is_dir() {
            copy(&a, &b);
        } else {
            // One that was renamed since the list was made has its new name in it as well.
            std::fs::copy(&a, &b).ok();
        }
    }
}

/// Holes and strokes that count so far, for each player.
fn tally(app: &App) -> Vec<(usize, u32)> {
    let (r, g) = (app.world().resource::<Round>(), app.world().get_resource::<Game>());
    let open = |i: usize| g.map(|g| &g.plays[i]).filter(|p| p.finished.is_none()).map_or(0, |p| p.score());
    let all = r.players.iter().enumerate();
    all.map(|(i, p)| (p.card.holes.len(), p.card.holes.iter().map(|h| h.score).sum::<u32>() + open(i))).collect()
}

/// Waits until the disk knows the round as it is.
fn written(app: &App, dir: &Path) {
    let want = app.world().resource::<Unfinished>().0.as_deref().map(|k| fairwhirl_core::save::pack(k).expect("text"));
    for _ in 0..600 {
        if std::fs::read_to_string(dir.join("round.json")).ok() == want {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the round was never written");
}

/// A round with real balls goes on after the end of the program, too: with the monitor as it was, and without it on the
/// screen. One of two may play by thumb all the time, and for them nothing changes.
#[test]
fn a_round_with_real_balls_is_carried_on_with() {
    use crate::app::Monitor;
    let root = std::env::temp_dir().join(format!("fairwhirl-real-{}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    let fire = |app: &mut App, id: u64, speed: f64| {
        let measured = fairwhirl_sensors::Measurements { ball_speed: Some(speed), angle: Some(13.0), ..default() };
        let shot = fairwhirl_sensors::Shot { id, source: "t", device: "t".into(), putt: false, ball_speed: speed, measured };
        app.world_mut().resource_mut::<Monitor>().waiting.push_back(shot);
    };
    let begin = |dir: &Path, kind: SensorKind| {
        let mut app = started(dir);
        app.add_systems(PreUpdate, crate::sensor::deliver);
        app.world_mut().resource_mut::<Monitor>().kind = kind;
        app
    };
    let (on, off) = (SensorKind::Simulated, SensorKind::Off);
    let cases = [(1, on, on), (1, on, off), (1, off, on), (2, on, on), (2, on, off), (2, off, on)];
    for (n, (people, before, after)) in cases.into_iter().enumerate() {
        let what = format!("{people} players, {before:?} then {after:?}");
        let dir = root.join(n.to_string());
        let mut app = begin(&dir, before);
        let mut me = Profile { id: 5, name: "Eric".into(), golfer: "juno".into(), taught: true, ..default() };
        me.settings.putting_real = Some(Putting::Real);
        app.insert_resource(me.clone());
        let mut players = vec![Seat { who: 5, golfer: "juno".into() }];
        if people == 2 {
            let mut crew = app.world_mut().resource_mut::<Roster>();
            let who = crew.guest(&me, "saige");
            crew.edit(&mut me, who).expect("the guest").settings.thumb = true;
            players.push(Seat { who, golfer: "saige".into() });
        }
        app.insert_resource(Plan { course: 0, first: 0, holes: 3, players, mode: Mode::Stroke, seed: 7, ..default() });
        go(&mut app, Screen::Play);
        (0..2).for_each(|_| app.update());
        wait(&mut app, Stage::Aim);
        if before == on {
            fire(&mut app, 1, 60.0);
            if people == 1 {
                // The second one while the first is in the air: both are strokes, on the disk too.
                wait(&mut app, Stage::Flight);
                (0..20).for_each(|_| app.update());
                fire(&mut app, 2, 45.0);
                (0..8).for_each(|_| app.update());
            }
        } else {
            (0..3).for_each(|_| {
                hand(&mut app, finger::By::Keys, "key Space");
                (0..20).for_each(|_| app.update());
            });
        }
        wait(&mut app, Stage::Rest);
        app.update();
        written(&app, &dir);
        let was = tally(&app);
        assert_eq!(was[0].1, if before == on && people == 1 { 2 } else { 1 }, "{what}");
        let later = root.join(format!("{n}-later"));
        copy(&dir, &later);
        drop(app);

        let mut app = begin(&later, after);
        order(&mut app, "go Carry on");
        while app.world().get_resource::<Game>().is_none() {
            app.update();
        }
        assert_eq!(tally(&app), was, "{what}");
        let r = app.world().resource::<Round>();
        assert_eq!(r.with_sensor, after == on, "{what}");
        let real: Vec<_> = r.players.iter().map(|p| p.real).collect();
        assert_eq!(real, [true, false][..people], "{what}");
        // Only the total of whoever plays another way from here on is no record.
        let whole: Vec<_> = r.players.iter().map(|p| p.whole).collect();
        assert_eq!(whole, [before == after, true][..people], "{what}");
        // It is putted as it was begun, but nobody can putt a real ball without a monitor.
        let real = before == on && after == on;
        assert_eq!(r.players[0].rule.putting, if real { Putting::Real } else { Putting::OnScreen }, "{what}");
        // Everybody goes on in their own way until both have hit once more.
        let mut hits = 0;
        for id in 10..10 + people as u64 * 2 {
            wait(&mut app, Stage::Aim);
            let before = tally(&app);
            if app.world().resource::<Round>().real() {
                fire(&mut app, id, 40.0);
            } else {
                (0..3).for_each(|_| {
                    hand(&mut app, finger::By::Keys, "key Space");
                    (0..20).for_each(|_| app.update());
                });
            }
            wait(&mut app, Stage::Rest);
            app.update();
            hits += (tally(&app) != before) as usize;
        }
        assert_eq!(hits, people * 2, "{what}");
        assert!(app.world().resource::<Unfinished>().open().is_some(), "{what}");
        drop(app);
    }
    std::thread::sleep(Duration::from_secs(1));
    std::fs::remove_dir_all(&root).ok();
}

/// The putter is in the hand and the line leads to the hole, though nobody walked up to this ball.
#[test]
fn a_round_that_ended_on_the_green_goes_on_with_a_putt() {
    let root = std::env::temp_dir().join(format!("fairwhirl-putt-{}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    let (first, second) = (root.join("a"), root.join("b"));
    let mut app = started(&first);
    app.insert_resource(Profile { id: 5, name: "Eric".into(), golfer: "juno".into(), taught: true, ..default() });
    let players = vec![Seat { who: 5, golfer: "juno".into() }];
    app.insert_resource(Plan { course: 0, first: 2, holes: 3, players, mode: Mode::Stroke, seed: 7, ..default() });
    go(&mut app, Screen::Play);
    order(&mut app, "play");
    let putts =
        |app: &App| app.world().get_resource::<Game>().is_some_and(|g| g.stage == Stage::Aim && g.plays[0].lie == Surface::Green);
    let until = |app: &mut App, there: &dyn Fn(&App) -> bool| {
        for _ in 0..30_000 {
            if there(app) {
                return;
            }
            app.update();
        }
        panic!("never came there");
    };
    until(&mut app, &putts);
    app.update();
    written(&app, &first);
    copy(&first, &second);
    let was = app.world().resource::<Game>().plays[0].clone();
    drop(app);
    let mut app = started(&second);
    order(&mut app, "go Carry on");
    until(&mut app, &|app| app.world().get_resource::<Game>().is_some_and(|g| g.stage == Stage::Aim));
    let g = app.world().resource::<Game>();
    let now = &g.plays[0];
    assert_eq!((now.lie, now.strokes, g.club), (Surface::Green, was.strokes, Club::Putter));
    assert!(now.ball.distance(was.ball) < 0.01, "{} became {}", was.ball, now.ball);
    let to = g.map.pin - glam::DVec2::new(now.ball.x, now.ball.z);
    let off = (g.heading - to.x.atan2(-to.y)).sin().abs();
    assert!(off < 0.35, "aims {:.0} degrees past the hole", off.asin().to_degrees());
    std::fs::remove_dir_all(&root).ok();
}

/// A phone ends the game whenever it likes. What it had on the disk is enough to go on.
#[test]
fn a_round_survives_the_end_of_the_program_at_any_moment() {
    let root = std::env::temp_dir().join(format!("fairwhirl-ended-{}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    let dir = |n: usize| root.join(n.to_string());
    let holes = 6;
    let mut rng = fairwhirl_core::Rng::new(23);
    let mut app = started(&dir(0));
    app.insert_resource(Profile { id: 5, name: "Eric".into(), golfer: "juno".into(), taught: true, ..default() });
    let me = app.world().resource::<Profile>().clone();
    let guest = app.world_mut().resource_mut::<Roster>().guest(&me, "saige");
    let players = vec![Seat { who: 5, golfer: "juno".into() }, Seat { who: guest, golfer: "saige".into() }];
    app.insert_resource(Plan { course: 0, first: 16, holes, players, mode: Mode::Stroke, seed: 7, ..default() });
    go(&mut app, Screen::Play);
    order(&mut app, "play");
    let at = |app: &App| *app.world().resource::<State<Screen>>().get();
    let value = |app: &App, m| app.world().resource::<Profile>().progress.value(m);
    // How far a round gets in so many frames depends on how busy the computer is: no cut comes after the last tee.
    let last = |app: &App| app.world().resource::<Round>().players[0].card.holes.len() + 1 == holes;
    let mut seen = BTreeSet::new();
    let mut cuts = 0;
    while cuts < 9 && !last(&app) {
        let n = cuts;
        cuts += 1;
        let mut frames = 300 + rng.below(2600);
        while (frames > 0 && !last(&app)) || app.world().resource::<Unfinished>().open().is_none() {
            app.update();
            frames = frames.saturating_sub(1);
        }
        let calm = n % 2 == 0;
        if calm {
            written(&app, &dir(n));
        }
        copy(&dir(n), &dir(n + 1));
        let (was, stage) = (tally(&app), app.world().get_resource::<Game>().map(|g| g.stage));
        seen.insert(format!("{stage:?}"));
        drop(app);

        app = started(&dir(n + 1));
        let k = app.world().resource::<Unfinished>().open().expect("the round is there").clone();
        // Their own book has every hole that is on the card, and has it once.
        assert_eq!(value(&app, Metric::Holes), k.players[0].card.holes.len() as f64, "{n}");
        order(&mut app, "go Carry on");
        assert_eq!(at(&app), Screen::Play);
        while app.world().get_resource::<Game>().is_none() {
            app.update();
        }
        let now = tally(&app);
        println!("ended in {stage:?} with {was:?}, goes on on hole {} with {now:?}", k.hole + 1);
        if calm {
            assert_eq!(now, was, "{n}");
        }
        // A test plays faster than a disk writes, so some may be missing, but nothing is made up.
        assert!(was.iter().zip(&now).all(|(a, b)| b.0 <= a.0 && b.1 <= a.1), "{n}: {was:?} became {now:?}");
        let r = app.world().resource::<Round>();
        assert_eq!((r.players[1].name.as_str(), r.players[1].who), ("Guest", guest));
        while app.world().resource::<Game>().stage != Stage::Aim {
            app.update();
        }
        let (g, turn) = (app.world().resource::<Game>(), app.world().resource::<Round>().turn);
        let lie = g.plays[turn].lie;
        assert!(lie != Surface::Green || g.club == Club::Putter, "{n}: {:?} on the green", g.club);
        seen.insert(format!("from {lie:?}"));
        order(&mut app, "play");
    }
    println!("{seen:?}");
    assert!(cuts > 4, "ended only {cuts} times");
    assert!(seen.iter().any(|s| s.starts_with("from ")));
    // The last ball is in, and the program ends with the round on the disk but not what it earned.
    let old = root.join("old");
    copy(&dir(cuts), &old);
    while !app.world().resource::<Unfinished>().0.as_ref().is_some_and(|k| k.over) {
        app.update();
    }
    written(&app, &dir(cuts));
    std::fs::copy(dir(cuts).join("round.json"), old.join("round.json")).expect("the round");
    let late = started(&old);
    let past = |app: &App| {
        let me = app.world().resource::<Profile>();
        (me.progress.xp, value(app, Metric::Holes), me.history.iter().map(|h| h.card.clone()).collect::<Vec<_>>())
    };
    assert!(late.world().resource::<Unfinished>().open().is_none());
    // On to the results as usual: the same is in the book, and nothing is left to carry on with.
    while at(&app) != Screen::Results {
        app.update();
    }
    let card = app.world().resource::<Round>().players[0].card.clone();
    let all = past(&app);
    assert_eq!((all.1, &all.2), (holes as f64, &vec![card]));
    assert_eq!(past(&late), all);
    (0..4).for_each(|_| app.update());
    written(&app, &dir(cuts));
    assert!(!dir(cuts).join("round.json.bak").exists());
    // They are dropped without a word, but their files are still being written.
    drop((app, late));
    std::thread::sleep(Duration::from_secs(3));
    for d in [dir(cuts), old] {
        let again = started(&d);
        assert!(again.world().resource::<Unfinished>().0.is_none());
        assert_eq!(past(&again), all);
    }
    std::fs::remove_dir_all(&root).ok();
}

/// With real balls everybody starts with putts that are added, however the monitor came to be there, and what somebody
/// chooses for them on purpose is kept apart from how they putt on the screen.
#[test]
fn whoever_hits_real_balls_has_auto_putt() {
    let root = std::env::temp_dir().join(format!("fairwhirl-auto-{}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    let begin = |dir: &str, kind: SensorKind| {
        let mut app = started(&root.join(dir));
        app.world_mut().resource_mut::<crate::app::Monitor>().kind = kind;
        app
    };
    let rules = |app: &mut App, line: &[u64], mode: Mode| {
        let players = line.iter().map(|who| Seat { who: *who, golfer: "juno".into() }).collect();
        app.insert_resource(Plan { course: 0, first: 0, holes: 3, players, mode, seed: 7, ..default() });
        go(app, Screen::Play);
        (0..2).for_each(|_| app.update());
        app.world().resource::<Round>().players.iter().map(|p| p.rule.putting).collect::<Vec<_>>()
    };
    let (auto, screen, on, off) = (Putting::None, Putting::OnScreen, SensorKind::Simulated, SensorKind::Off);

    // Somebody new, on a device whose monitor has been there for long.
    let mut app = begin("new", on);
    let mut me = Profile { id: 5, name: "Eric".into(), golfer: "juno".into(), taught: true, ..default() };
    me.settings.sensor = on;
    app.insert_resource(me.clone());
    assert_eq!(rules(&mut app, &[5], Mode::Stroke), [auto]);
    assert_eq!(rules(&mut app, &[5], Mode::Practice), [auto]);
    assert_eq!(rules(&mut app, &[5], Mode::Lesson), [screen]);

    // Chosen on purpose, on the page of the monitor: for real balls alone.
    go(&mut app, Screen::Sensor);
    let of = |app: &App, real: bool| app.world().resource::<Profile>().settings.rule_with(real).putting;
    for _ in 0..Putting::CHOICES.len() - 1 {
        app.world_mut().write_message(Tapped(Tap::Rule(1)));
        (0..2).for_each(|_| app.update());
    }
    assert_eq!((of(&app, true), of(&app, false)), (Putting::Real, screen));
    assert_eq!(rules(&mut app, &[5], Mode::Stroke), [Putting::Real]);

    // Who comes in new does not have to know about that: a guest, and a second player who swings on the screen.
    let (guest, thumb) = app.world_mut().resource_scope(|w, mut crew: Mut<Roster>| {
        let mut me = w.resource::<Profile>().clone();
        let (a, b) = (crew.guest(&me, "saige"), crew.guest(&me, "crappy"));
        crew.edit(&mut me, b).expect("the guest").settings.thumb = true;
        (a, b)
    });
    assert_eq!(rules(&mut app, &[5, guest], Mode::Stroke), [Putting::Real, auto]);
    assert_eq!(rules(&mut app, &[thumb, guest, 5], Mode::Stroke), [screen, auto, Putting::Real]);
    assert_eq!(rules(&mut app, &[guest, thumb], Mode::Stroke), [auto, screen]);
    drop(app);

    // On the green it is over for the one, and the other putts.
    let mut app = begin("two", on);
    app.insert_resource(me.clone());
    let thumb = app.world_mut().resource_scope(|w, mut crew: Mut<Roster>| {
        let mut me = w.resource::<Profile>().clone();
        let b = crew.guest(&me, "crappy");
        crew.edit(&mut me, b).expect("the guest").settings.thumb = true;
        b
    });
    assert_eq!(rules(&mut app, &[5, thumb], Mode::Stroke), [auto, screen]);
    wait(&mut app, Stage::Aim);
    let r = app.world().resource::<Round>().clone();
    let mut g = app.world_mut().resource_mut::<Game>();
    let pin = g.map.pin;
    for p in &mut g.plays {
        (p.ball, p.lie, p.strokes) = (glam::DVec3::new(pin.x, p.facts.pin.y, pin.y + 5.0), Surface::Green, 2);
    }
    assert!(g.plays[0].clone().recheck(r.rule_of(0)).is_some() && g.plays[1].clone().recheck(r.rule_of(1)).is_none());
    // Another rule in the middle is for whose turn it is.
    app.world_mut().write_message(Act::OtherRule);
    (0..2).for_each(|_| app.update());
    let now: Vec<_> = app.world().resource::<Round>().players.iter().map(|p| p.rule.putting).collect();
    assert_eq!(now, [auto.next(), screen]);
    drop(app);

    // The next day: the choice is still there, and without the monitor it is the screen again.
    let me = Profile { id: 5, name: "Eric".into(), golfer: "juno".into(), taught: true, last: 9, ..default() };
    let mut chosen = me.clone();
    chosen.settings.putting_real = Some(Putting::Gimme(3.0));
    crate::roster::keep(&root.join("next"), &chosen).expect("written");
    let device = crate::roster::Device { last: 5, ..default() };
    crate::roster::keep_device(&root.join("next"), &device).expect("written");
    for (kind, want) in [(on, Putting::Gimme(3.0)), (off, screen), (on, Putting::Gimme(3.0))] {
        let mut app = begin("next", kind);
        assert_eq!(rules(&mut app, &[5], Mode::Stroke), [want], "{kind:?}");
    }
    std::fs::remove_dir_all(&root).ok();
}

/// A match against the computer, from the first tee to the end of the round. With no rival, the same round alone.
fn match_of(rival: Option<(&str, f64)>, holes: usize) -> (App, f32) {
    let mut app = table(UVec2::new(1280, 720));
    app.init_resource::<crate::pipes::Pipes>()
        .init_resource::<crate::play::lesson::Lesson>()
        .add_message::<crate::party::Cheer>()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)))
        .add_systems(PostUpdate, land);
    crate::play::round(&mut app);
    app.world_mut().remove_resource::<Round>();
    app.insert_resource(Roster::default());
    app.insert_resource(Profile { id: 5, name: "Eric".into(), golfer: "saige".into(), taught: true, ..default() });
    let players = vec![Seat { who: 5, golfer: "saige".into() }];
    let rival = rival.map(|(g, form)| (g.to_string(), crate::app::Bot { form, level: 10 }));
    let duel = rival.is_some();
    app.insert_resource(Plan { holes, players, seed: 7, duel, rival, ..default() });
    go(&mut app, Screen::Play);
    order(&mut app, "play");
    let (mut frames, mut his, mut seen) = (0, 0, false);
    while *app.world().resource::<State<Screen>>().get() != Screen::Results {
        app.update();
        frames += 1;
        // The thoughts of the rival take real time, and a test runs faster than that.
        if app.world().get_resource::<Round>().is_some_and(crate::play::rival::his) {
            his += 1;
            let (h, g) = (app.world().resource::<Hud>(), app.world().get_resource::<Game>());
            let ball = g.is_some_and(|g| matches!(g.stage, Stage::Aim | Stage::Swing));
            seen |= ball && h.watches;
            assert!(!(h.watches && h.stage == Stage::Aim), "a meter for somebody else's shot");
            std::thread::sleep(Duration::from_micros(300));
        }
        let hud = app.world().resource::<Hud>();
        assert!(frames < 400_000, "still on hole {} after {} shots, {:?}", hud.hole, hud.strokes, hud.stage);
    }
    assert_eq!(seen, his > 0, "he was never seen at his ball");
    (app, his as f32 / 60.0)
}

#[test]
fn a_match_against_the_computer() {
    let holes = 3;
    let (app, his) = match_of(Some(("juno", -1.5)), holes);
    let r = app.world().resource::<Round>();
    let ended = r.ended.clone();
    println!("{his:.0} s with him in {holes} holes, {ended:?}");
    for p in &r.players {
        println!("{}: {:?}", p.name, p.card.holes.iter().map(|h| h.score).collect::<Vec<_>>());
    }
    let me = app.world().resource::<Profile>();
    assert_eq!((me.id, me.guest), (5, false), "the menus belong to whoever plays");
    // Nothing of his is in my book, and he is gone. It may be decided before the last hole.
    assert!(r.players.iter().all(|p| p.extra.is_empty()), "a play-off");
    let (alone, _) = match_of(None, me.history.last().map_or(r.players[0].card.holes.len(), |h| h.card.holes.len()));
    let same = alone.world().resource::<Profile>();
    for m in [Metric::Holes, Metric::Swings, Metric::PuttsHoled, Metric::GoodStrikes] {
        assert_eq!(me.progress.value(m), same.progress.value(m), "{m:?}");
    }
    assert_eq!(me.progress.bests, same.progress.bests);
    assert!(app.world().resource::<Roster>().others.is_empty());
    // It is written down once.
    let t = me.duels["juno"];
    assert_eq!(t.won + t.lost + t.halved, 1);
    let up = ended.expect("it is decided").duel.up;
    assert_eq!((t.won == 1, me.progress.value(Metric::MatchWins) == 1.0), (up > 0, up > 0));
    assert!(his < 25.0 * holes as f32, "he takes {his:.0} s in {holes} holes");
}

/// The end of the last day, from the page of the cup to the board and home, with a golfer of the game beside the player.
#[test]
fn the_last_day_of_a_cup() {
    use crate::play::cup;
    use fairwhirl_core::cup::{CUT, HOLES};
    let mut app = table(UVec2::new(1280, 720));
    app.init_resource::<crate::pipes::Pipes>()
        .init_resource::<crate::play::lesson::Lesson>()
        .add_message::<crate::party::Cheer>()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)))
        .add_systems(PostUpdate, land);
    crate::play::round(&mut app);
    app.world_mut().remove_resource::<Round>();
    app.insert_resource(Roster::default());
    let mut me = Profile { id: 5, name: "Eric".into(), golfer: "saige".into(), taught: true, ..default() };
    let book = app.world().resource::<Book>();
    let near = |seed: &u64| cup::new(&me, book, *seed, true).is_some_and(|c| c.beside().is_some());
    let seed = (0..200).find(near).expect("somebody of the game next to the player");
    me.cup = cup::new(&me, book, seed, true);
    let c = me.cup.as_mut().unwrap();
    (CUT..HOLES - 2).for_each(|at| c.play(at, c.par(at)));
    let seed = c.seed;
    app.insert_resource(me);
    go(&mut app, Screen::Cup);
    (0..4).for_each(|_| app.update());
    order(&mut app, "go Go on, day 3");
    order(&mut app, "play");
    let mut n = 0;
    while *app.world().resource::<State<Screen>>().get() != Screen::Results {
        app.update();
        n += 1;
        assert!(n < 200_000, "the day never ended");
        if app.world().get_resource::<Round>().is_some_and(crate::play::rival::his) {
            std::thread::sleep(Duration::from_micros(300));
        }
    }
    let (me, r) = (app.world().resource::<Profile>(), app.world().resource::<Round>());
    let c = me.cup.as_ref().unwrap();
    let who = c.beside().or(c.told.first().map(|t| t.who)).expect("somebody played beside the player");
    assert_eq!((c.seed, c.mine.len(), c.told.len()), (seed, HOLES, 2));
    for i in 0..2 {
        assert_eq!(c.score(0, HOLES - 2 + i), r.players[0].card.holes[i].score);
        assert_eq!(c.score(who, HOLES - 2 + i), r.players[1].card.holes[i].score);
    }
    assert_eq!((me.progress.value(Metric::Holes), me.duels.len(), r.ended.is_some()), (2.0, 0, false));
    assert_eq!(me.progress.value(Metric::TourWins), 0.0, "one day is not enough for a medal");
    assert_eq!((me.cups.len(), c.settled), (usize::from(c.decided()), c.decided()));
    (0..90).for_each(|_| app.update());
    order(&mut app, "go The board");
    assert_eq!(*app.world().resource::<State<Screen>>().get(), Screen::Cup);
}

/// The same seed, the same shots, whatever the others do; and he gets every ball in, on every hole.
#[test]
fn the_rival_knows_nothing_of_the_others() {
    use crate::play::rival::Look;
    let c = &fairwhirl_content::courses()[0];
    let golfers = fairwhirl_content::golfers();
    std::thread::scope(|s| {
        for (i, h) in c.holes.iter().enumerate() {
            let golfers = &golfers;
            s.spawn(move || {
                let map = std::sync::Arc::new(fairwhirl_content::HoleMap::new(h, fairwhirl_content::hole_seed(c, i), 1));
                for (k, g) in golfers.iter().enumerate() {
                    let look = Look {
                        play: fairwhirl_core::round::HolePlay::new(map.facts()),
                        map: map.clone(),
                        bag: fairwhirl_content::bot::Bag::new(g.skill(10)),
                        form: [-2.0, 0.0, 1.0][(i + k) % 3],
                        air: default(),
                        turf: default(),
                        rule: fairwhirl_core::round::PuttRule { putting: Putting::OnScreen, ..default() },
                        hole: i,
                        beyond: 0,
                    };
                    let mut now = look.clone();
                    let mut n = 0;
                    while now.play.finished.is_none() {
                        let (a, b) = (now.shots(7), now.shots(7));
                        let last = a.last().expect("a shot").after.clone();
                        assert_eq!(last, b.last().expect("a shot").after, "hole {} with {}", i + 1, g.id);
                        now.play = last;
                        n += 1;
                        assert!(n < 20, "{} never gets in on hole {}", g.id, i + 1);
                    }
                }
            });
        }
    });
}

/// The game ends in the middle of a match. It goes on with the same rival, the same score and the shots he would have had.
#[test]
fn a_match_goes_on_after_the_game_ended() {
    let root = std::env::temp_dir().join(format!("fairwhirl-match-{}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    let (first, second) = (root.join("a"), root.join("b"));
    let mut app = started(&first);
    app.insert_resource(Profile { id: 5, name: "Eric".into(), golfer: "juno".into(), taught: true, ..default() });
    let players = vec![Seat { who: 5, golfer: "juno".into() }];
    let rival = Some(("saige".to_string(), crate::app::Bot { form: 0.5, level: 10 }));
    app.insert_resource(Plan { first: 3, holes: 3, players, seed: 7, duel: true, rival, ..default() });
    go(&mut app, Screen::Play);
    order(&mut app, "play");
    let state = |app: &App| {
        let r = app.world().resource::<Round>();
        let of = |p: &crate::app::Player| (p.name.clone(), p.card.clone(), p.bot);
        (r.hole, r.players.iter().map(of).collect::<Vec<_>>(), crate::play::rival::Duel::of(r))
    };
    // On the second hole, once both have hit.
    let there = |app: &App| {
        let r = app.world().resource::<Round>();
        let g = app.world().get_resource::<Game>();
        r.hole == 4 && r.turn == 0 && g.is_some_and(|g| g.stage == Stage::Aim && g.plays.iter().all(|p| p.strokes > 0))
    };
    let mut n = 0;
    while !there(&app) {
        app.update();
        std::thread::sleep(Duration::from_micros(200));
        n += 1;
        assert!(n < 60_000, "never came there");
    }
    app.update();
    written(&app, &first);
    copy(&first, &second);
    let was = (state(&app), app.world().resource::<Game>().plays[1].clone());
    let end = |app: &mut App| {
        order(app, "play");
        for _ in 0..200_000 {
            if *app.world().resource::<State<Screen>>().get() == Screen::Results {
                let r = app.world().resource::<Round>();
                return r.players[1].card.clone();
            }
            app.update();
            std::thread::sleep(Duration::from_micros(200));
        }
        panic!("the match never ended");
    };
    let whole = end(&mut app);
    drop(app);
    let mut app = started(&second);
    // His name is nowhere among the players.
    assert!(app.world().resource::<Roster>().others.is_empty());
    order(&mut app, "go Carry on");
    while app.world().get_resource::<Game>().is_none_or(|g| g.stage != Stage::Aim) {
        app.update();
    }
    assert_eq!(state(&app), was.0);
    let now = &app.world().resource::<Game>().plays[1];
    assert_eq!((now.strokes, now.finished), (was.1.strokes, was.1.finished));
    assert_eq!(end(&mut app), whole, "he plays the rest as he would have");
    assert_eq!(
        app.world().resource::<Profile>().duels["saige"].won
            + app.world().resource::<Profile>().duels["saige"].lost
            + app.world().resource::<Profile>().duels["saige"].halved,
        1
    );
    std::fs::remove_dir_all(&root).ok();
}

/// A match that is decided with holes to play: it ends there, or the round goes on alone.
#[test]
fn a_match_that_is_decided_early() {
    for finish in [true, false] {
        let holes = 5;
        let mut app = table(UVec2::new(1280, 720));
        app.init_resource::<crate::pipes::Pipes>()
            .init_resource::<crate::play::lesson::Lesson>()
            .add_message::<crate::party::Cheer>()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 20.0)))
            .add_systems(PostUpdate, land);
        crate::play::round(&mut app);
        app.world_mut().remove_resource::<Round>();
        app.insert_resource(Roster::default());
        app.insert_resource(Profile { id: 5, name: "Eric".into(), golfer: "saige".into(), taught: true, ..default() });
        let players = vec![Seat { who: 5, golfer: "saige".into() }];
        let rival = Some(("crappy".to_string(), crate::app::Bot { form: -2.0, level: 1 }));
        app.insert_resource(Plan { holes, players, seed: 7, duel: true, rival, ..default() });
        go(&mut app, Screen::Play);
        // Three holes are won before: whoever wins this one, nobody catches up in the last.
        app.update();
        let won = |score| fairwhirl_core::round::HoleResult {
            par: 4,
            score,
            putts: 2,
            penalties: 0,
            gir: false,
            fairway: None,
            putting: Putting::OnScreen,
        };
        let mut r = app.world_mut().resource_mut::<Round>();
        (r.players[0].card.holes, r.players[1].card.holes) = (vec![won(4); 3], vec![won(6); 3]);
        order(&mut app, "play");
        let mut n = 0;
        let mut until = |app: &mut App, there: &dyn Fn(&App) -> bool| {
            while !there(app) {
                app.update();
                if app.world().get_resource::<Round>().is_some_and(crate::play::rival::his) {
                    std::thread::sleep(Duration::from_micros(300));
                }
                n += 1;
                assert!(n < 400_000, "never came there");
            }
        };
        let card = |app: &App| app.world().resource::<Round>().players[0].card.holes.len();
        until(&mut app, &|app| {
            let over = app.world().get_resource::<Game>().is_some_and(|g| g.stage == Stage::HoleOver);
            over && app.world().resource::<Round>().ended.is_some()
        });
        let played = card(&app);
        assert!(played < holes, "decided on the last hole: this shows nothing");
        println!("decided after {played} of {holes}: {:?}", app.world().resource::<Round>().ended);
        let kept = app
            .world_mut()
            .run_system_cached(|r: Res<Round>, g: Res<Game>, o: Res<Order>, b: Res<Book>| Kept::of(&r, &g, &o, &b, |_| None, &[]))
            .expect("a system");
        order(&mut app, "play off");
        (0..60).for_each(|_| app.update());
        app.world_mut().write_message(if finish { Act::Enough } else { Act::Next });
        app.update();
        if !finish {
            order(&mut app, "play");
        }
        until(&mut app, &|app| *app.world().resource::<State<Screen>>().get() == Screen::Results);
        let r = app.world().resource::<Round>();
        let me = app.world().resource::<Profile>();
        assert_eq!((card(&app), r.players.len()), if finish { (played, 2) } else { (holes, 1) });
        assert_eq!((me.id, me.duels["crappy"].won, me.history.len()), (5, 1, 1), "won once, one round in the book");
        // Once more is a whole match again, against somebody who knows by now how the player plays.
        let id = r.id;
        // The page takes no press at once.
        (0..45).for_each(|_| app.update());
        app.world_mut().write_message(Tapped(Tap::Again));
        (0..4).for_each(|_| app.update());
        assert_ne!(app.world().resource::<Round>().id, id, "no new round");
        let r = app.world().resource::<Round>();
        assert_eq!((r.plan.holes, r.players.len(), card(&app)), (holes, 2, 0));
        assert!(crate::play::rival::Duel::of(r).is_some(), "the two of them, and no match");
        let form = r.players[1].bot.expect("the computer plays him").form;
        assert!(form > -2.0, "as weak as before: {form}");
        // The game ended while that card was up: the round goes on alone, and the match counts once.
        go(&mut app, Screen::Title);
        app.update();
        let plan = kept.plan(app.world().resource::<Book>()).expect("a round to go on with");
        app.insert_resource(plan);
        app.insert_resource(crate::play::kept::Resume(std::sync::Arc::new(kept)));
        go(&mut app, Screen::Play);
        (0..2).for_each(|_| app.update());
        let r = app.world().resource::<Round>();
        assert_eq!((r.players.len(), card(&app), r.plan.duel, r.ended.is_some()), (1, played, false, true));
    }
}

/// A match over two holes that is level after them, and after `level` more. Then the player says what comes.
fn level_match(level: usize, off: bool) {
    let holes = 2;
    let mut app = table(UVec2::new(1280, 720));
    let even = move |r: Option<ResMut<Round>>| {
        let Some(mut r) = r.filter(|r| r.players.len() == 2 && r.ended.is_none()) else { return };
        let [a, b] = r.players.as_mut_slice() else { return };
        for (x, y) in a.card.holes.iter().zip(&mut b.card.holes).chain(a.extra.iter().zip(&mut b.extra).take(level)) {
            y.score = x.score;
        }
    };
    app.init_resource::<crate::pipes::Pipes>()
        .init_resource::<crate::play::lesson::Lesson>()
        .add_message::<crate::party::Cheer>()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 20.0)))
        .add_systems(PostUpdate, (land, even));
    crate::play::round(&mut app);
    app.world_mut().remove_resource::<Round>();
    app.insert_resource(Roster::default());
    app.insert_resource(Profile { id: 5, name: "Eric".into(), golfer: "saige".into(), taught: true, ..default() });
    let players = vec![Seat { who: 5, golfer: "saige".into() }];
    let rival = Some(("juno".to_string(), crate::app::Bot { form: -2.0, level: 1 }));
    app.insert_resource(Plan { first: 3, holes, players, seed: 7, duel: true, rival, ..default() });
    go(&mut app, Screen::Play);
    app.update();
    let until = |app: &mut App, there: &dyn Fn(&App) -> bool| {
        for _ in 0..400_000 {
            if there(app) {
                return;
            }
            app.update();
            if app.world().get_resource::<Round>().is_some_and(crate::play::rival::his) {
                std::thread::sleep(Duration::from_micros(300));
            }
        }
        panic!("never came there");
    };
    let card = |app: &App| app.world().get_resource::<Game>().is_some_and(|g| g.stage == Stage::HoleOver);
    let on = |app: &App| *app.world().resource::<State<Screen>>().get() == Screen::Results;
    for n in 0..=level {
        order(&mut app, "play");
        until(&mut app, &|app| card(app) && app.world().resource::<Round>().tied());
        order(&mut app, "play off");
        let r = app.world().resource::<Round>();
        assert_eq!((r.players[0].card.holes.len(), r.players[0].extra.len(), r.done()), (holes, n, false));
        // The game may end here, and the play-off goes on where it was.
        let kept = app.world_mut().run_system_cached(|r: Res<Round>, g: Res<Game>, o: Res<Order>, b: Res<Book>| {
            Kept::of(&r, &g, &o, &b, |_| None, &[])
        });
        let kept = kept.expect("a system");
        assert_eq!((kept.over, kept.duel, kept.hole, kept.players.len()), (false, true, 3 + n % holes, 2));
        let (mut me, mut all) = (app.world().resource::<Profile>().clone(), Roster::default());
        assert_eq!(kept.people(&mut me, &mut all)[1].extra.len(), n);
        assert!(me.duels.is_empty(), "settled before it is over");
        (0..60).for_each(|_| app.update());
        app.world_mut().write_message(if off || n < level { Act::Next } else { Act::Enough });
        until(&mut app, &|app| !card(app) || on(app));
    }
    order(&mut app, "play");
    until(&mut app, &on);
    let (r, me) = (app.world().resource::<Round>(), app.world().resource::<Profile>());
    let (e, t) = (r.ended.as_ref().expect("an end"), me.duels["juno"]);
    println!("{}", e.words("Eric"));
    let extra = r.players[0].extra.len();
    assert_eq!((e.duel.up != 0, e.duel.extra, extra > level), (off, extra, off));
    assert_eq!((t.won + t.lost, t.halved), if off { (1, 0) } else { (0, 1) });
    assert_eq!((me.history.len(), me.history[0].card.holes.len()), (1, holes), "the card has no more holes");
    assert_eq!(me.progress.value(Metric::Holes), (holes + extra) as f64);
    assert!(app.world().resource::<crate::play::kept::Unfinished>().open().is_none(), "a round to carry on with");
}

#[test]
fn a_level_match_goes_to_a_play_off() {
    level_match(1, true);
}

#[test]
fn a_level_match_stays_halved_if_they_like() {
    level_match(0, false);
    level_match(1, false);
}

/// From the first page to each of the four games, through all of their balls to the card, and once more.
#[test]
fn the_games_of_the_range_with_a_controller() {
    use fairwhirl_core::games::{Grade, Sport};
    let mut app = table(UVec2::new(1280, 720));
    app.init_resource::<crate::pipes::Pipes>()
        .init_resource::<crate::play::lesson::Lesson>()
        .add_message::<crate::party::Cheer>()
        .add_systems(PostUpdate, land);
    crate::play::round(&mut app);
    app.insert_resource(Roster::default());
    app.insert_resource(Profile { id: 5, name: "Zoe".into(), taught: true, ..default() });
    app.world_mut().remove_resource::<Round>();
    let at = |app: &App| *app.world().resource::<State<Screen>>().get();
    go(&mut app, Screen::Home);
    app.update();
    let mut on = Screen::Home;
    for sport in Sport::GAMES.into_iter().chain(Sport::DRILLS) {
        let (door, page) = if sport.is_drill() { ("go Practice", Screen::Drills) } else { ("go Games", Screen::Games) };
        if on != page {
            go(&mut app, Screen::Home);
            order(&mut app, door);
            on = page;
        }
        assert_eq!(at(&app), page);
        order(&mut app, &format!("go {}", sport.label()));
        order(&mut app, "go Medium");
        order(&mut app, "start");
        assert_eq!(at(&app), Screen::Play);
        let mut seeds = vec![];
        for again in [false, true] {
            order(&mut app, "play");
            let mut frames = 0;
            while at(&app) != Screen::Results {
                app.update();
                frames += 1;
                let hud = app.world().resource::<Hud>();
                assert!(frames < 60_000, "{sport:?} still at {:?}", hud.stage);
            }
            order(&mut app, "play off");
            let c = app.world().resource::<Round>().contest.clone().unwrap();
            println!("{sport:?}: {:?} with {} balls, {frames} frames", c.score(0), c.sheets[0].balls.len());
            assert_eq!((c.sport, c.grade), (sport, Grade::Medium));
            assert!(c.score(0).is_some_and(|s| s > 0.0 || sport == Sport::Pin), "{sport:?}: {:?}", c.sheets[0]);
            seeds.push(c.seed);
            if !again {
                // A press right after the last ball does nothing yet.
                (0..70).for_each(|_| app.update());
                order(&mut app, "start");
                assert_eq!(at(&app), Screen::Play);
            }
        }
        assert_ne!(seeds[0], seeds[1], "the same places again");
        assert!(app.world().resource::<Profile>().games.of(sport, Grade::Medium, false).is_some());
        order(&mut app, door);
    }
    let me = app.world().resource::<Profile>();
    assert!(me.progress.courses.is_empty() && me.history.is_empty(), "a game is no round");
    // Players are chosen on the page for it, and it leads back.
    app.world_mut().write_message(Tapped(Tap::Go(Screen::Who)));
    (0..3).for_each(|_| app.update());
    order(&mut app, "start");
    assert_eq!(at(&app), Screen::Drills);
    order(&mut app, "east");
    assert_eq!(at(&app), Screen::Home);
}
