// SPDX-License-Identifier: Apache-2.0
//! Goes through every page with a controller and nothing else: every control can be reached and
//! left again, the way back works everywhere, and what is chosen is always in view.

use super::{
    fits::{go, hud, phone, round},
    focus::Board,
    *,
};
use crate::pilot::{self, Pilot};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// A page with everything that answers to a controller.
fn table(size: UVec2) -> App {
    let mut app = phone(size, 1.0, default());
    app.init_resource::<Pilot>()
        .init_resource::<Line>()
        .insert_resource(Folder(None))
        .add_message::<crate::sensor::Fire>()
        .add_systems(PreUpdate, pilot::fly.before(bevy::input::InputSystems))
        .add_systems(PreUpdate, (pad::read, typing, focus::nav).chain().after(bevy::input::InputSystems).after(fit))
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
    while let Some(n) = todo.pop_front() {
        for dir in ["up", "down", "left", "right"] {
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
    } else {
        let all = items(app);
        let Some(x) = all.iter().filter(|x| kind(x.tap) == n.0).nth(n.1).cloned() else { return false };
        app.world_mut().run_system_cached_with(focus::choose, x).expect("a system");
    }
    (0..3).for_each(|_| app.update());
    true
}

fn screens(size: UVec2) -> Vec<String> {
    let mut app = table(size);
    let mut bad = vec![];
    use Screen::*;
    let page = |s: Screen, tab: u8| {
        move |app: &mut App| {
            let mut d = app.world_mut().resource_mut::<Desk>();
            (d.tab, d.look, d.keys, d.letters, d.typed) = (tab, None, false, 0, String::new());
            go(app, s);
        }
    };
    for (s, tabs) in [
        (Title, 1),
        (Home, 1),
        (Golfers, 1),
        (Who, 1),
        (Name, 1),
        (Players, 1),
        (Courses, 1),
        (Results, 1),
        (Progress, 4),
        (Settings, 5),
        (Sensor, 1),
    ] {
        for tab in 0..tabs {
            explore(&mut app, &format!("{size} {s:?} {tab}"), &page(s, tab), &mut bad);
        }
    }
    explore(
        &mut app,
        &format!("{size} keyboard"),
        &|app| {
            page(Name, 0)(app);
            app.world_mut().resource_mut::<Desk>().keys = true;
        },
        &mut bad,
    );
    let who = app.world().resource::<Profile>().id;
    for tab in 0..4 {
        let sure = tab == 3;
        explore(
            &mut app,
            &format!("{size} one player {tab}"),
            &|app| {
                page(Players, tab)(app);
                let mut d = app.world_mut().resource_mut::<Desk>();
                (d.look, d.sure) = (Some(who), sure.then_some(who));
            },
            &mut bad,
        );
    }
    let logical = size.as_vec2();
    for (what, stage, paused) in [("pause", Stage::Aim, true), ("end of a hole", Stage::HoleOver, false)] {
        explore(
            &mut app,
            &format!("{size} {what}"),
            &|app| {
                app.insert_resource(Hud { paused, ..hud(stage, logical, false, false) });
                go(app, Play);
            },
            &mut bad,
        );
    }
    bad
}

#[test]
fn a_controller_reaches_everything() {
    let bad = screens(UVec2::new(1280, 720));
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
}

#[test]
#[ignore = "takes a minute, run it after a change of a page"]
fn a_controller_reaches_everything_on_large_screens() {
    let sizes = [UVec2::new(1280, 800), UVec2::new(1920, 1080), UVec2::new(2560, 1080)];
    let bad: Vec<_> = sizes.into_iter().flat_map(screens).collect();
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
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
