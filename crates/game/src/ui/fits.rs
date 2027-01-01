// SPDX-License-Identifier: Apache-2.0
//! Lays out every screen on three phones and looks for text or buttons under the camera hole.

use super::*;
use crate::{
    app::{Field, Here, HoleEnd, LastShot, Player},
    party::{self, Cheer},
    play::{
        Moment,
        put::{Put, Then},
    },
    turn::OPEN,
};
use bevy::{
    camera::{ImageRenderTarget, RenderTarget},
    log::LogPlugin,
    math::DVec2,
    render::{RenderPlugin, render_resource::TextureFormat, settings::WgpuSettings},
    text::LineHeight,
    time::TimeUpdateStrategy,
};
use fairwhirl_core::{
    Club, Measured, Surface, Value,
    games::{Grade, Sport},
    progress::Gain,
    range::Target,
    round::{Card, HoleResult, Outcome},
    tips::{Cause, Fault, Tip},
};
use std::{sync::Arc, time::Duration};

const STAGES: [Stage; 8] =
    [Stage::Loading, Stage::Flyover, Stage::Aim, Stage::Swing, Stage::Flight, Stage::Rest, Stage::HoleOver, Stage::Replay];

/// Upright shapes count only where a phone can be held like that.
pub fn held(s: &(u32, u32, f32)) -> bool {
    OPEN || s.0 > s.1
}

pub fn phone(size: UVec2, scale_factor: f32, insets: Insets) -> App {
    let mut app = App::new();
    let none = WgpuSettings { backends: None, ..default() };
    let plugins = crate::platform::bare(DefaultPlugins.build());
    #[cfg(feature = "desktop")]
    let plugins = plugins.disable::<bevy::audio::AudioPlugin>();
    app.add_plugins(
        plugins
            .set(AssetPlugin { file_path: crate::bundle::folder(), ..default() })
            .set(WindowPlugin { primary_window: None, exit_condition: bevy::window::ExitCondition::DontExit, ..default() })
            .set(RenderPlugin { render_creation: none.into(), ..default() })
            .disable::<LogPlugin>(),
    )
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(50)))
    .insert_resource(insets)
    .init_state::<Screen>()
    .init_resource::<Desk>()
    .init_resource::<Places>()
    .init_resource::<Gallery>()
    .init_resource::<maps::Maps>()
    .init_resource::<Hud>()
    .init_resource::<Monitor>()
    .init_resource::<Roster>()
    .init_resource::<Pads>()
    .init_resource::<crate::update::News>()
    .init_resource::<Waiting>()
    .init_resource::<crate::play::kept::Unfinished>()
    .init_resource::<Finger>()
    .init_resource::<Focus>()
    .init_resource::<Busy>()
    .init_resource::<crate::play::input::Keys>()
    .add_message::<Tapped>()
    .add_message::<Play>()
    .add_message::<Act>()
    .add_message::<Moment>()
    .add_message::<Toast>()
    .add_plugins(hud::HudPlugin)
    .init_asset::<Shade>()
    .add_systems(Startup, theme)
    .add_systems(PreUpdate, fit)
    .add_systems(Update, (pages, maps::sharpen, toasts, hints::show).chain());
    app.insert_resource(Book {
        courses: fairwhirl_content::courses(),
        golfers: fairwhirl_content::golfers(),
        awards: fairwhirl_content::awards::achievements(),
    });
    let shop = Shop::sample(app.world().resource());
    app.insert_resource(shop);
    let mut me = Profile { id: 5, name: "Eric".into(), golfer: "juno".into(), ..default() };
    me.settings.calm = true;
    app.insert_resource(me);
    app.finish();
    app.cleanup();
    let image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
    let handle = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    let target = RenderTarget::Image(ImageRenderTarget { handle, scale_factor });
    app.world_mut().spawn((Camera2d, Front, IsDefaultUiCamera, target));
    app.update();
    crate::studio::crew(app.world_mut(), 8);
    let fonts = app.world().resource::<Theme>().fonts.clone();
    if std::path::Path::new(&crate::bundle::folder()).join("fonts").exists() {
        let started = std::time::Instant::now();
        while !fonts.iter().all(|f| app.world().resource::<Assets<Font>>().contains(f)) {
            assert!(started.elapsed().as_secs() < 60, "the fonts did not load");
            app.update();
        }
    }
    app
}

/// A long ball far to the right, with the longest numbers there are.
pub fn struck(club: Club, i: usize) -> crate::app::Struck {
    let last = crate::app::LastShot {
        club,
        carry: 255.0 + i as f64,
        total: 288.0,
        offline: 104.0 + i as f64,
        ball_speed: 74.0,
        launch: 12.0,
        spin: 2800.0,
        club_speed: Some(50.0),
        measured: None,
        all: default(),
    };
    let to = Vec3::new(104.0 + i as f32, 0.0, -255.0);
    crate::app::Struck {
        shot: last,
        hole: 0,
        path: vec![Vec3::ZERO, to],
        out: false,
        at: None,
        gone: None,
        aimed: None,
        off: false,
    }
}

/// How everybody in the round sees real shots.
fn sees(app: &mut App, view: SensorView) {
    app.world_mut().resource_mut::<Round>().players.iter_mut().for_each(|p| p.view = view);
}

/// Four players after a full round, everything there is to show.
pub fn round(app: &mut App, holes: usize, players: usize, sensor: bool, mode: Mode) {
    let w = app.world_mut();
    let me = w.resource::<Profile>().clone();
    let all: Vec<Profile> = w.resource::<Roster>().list(&me).into_iter().cloned().collect();
    let book = w.resource::<Book>();
    let line = book.courses[0].holes.iter().take(holes);
    let result = |par: u32| HoleResult {
        par,
        score: par + 1,
        putts: 2,
        penalties: 0,
        gir: true,
        fairway: Some(true),
        putting: Putting::OnScreen,
    };
    let card = Card { holes: line.map(|h| result(h.par)).collect() };
    let players: Vec<Player> = all
        .iter()
        .take(players)
        .map(|p| Player {
            who: p.id,
            name: p.name.clone(),
            colour: p.colour,
            golfer: p.golfer.clone(),
            card: card.clone(),
            number: 1,
            gain: Gain { xp: 120, ..default() },
            level: (3, 40, 250),
            whole: true,
            rules: vec![],
            tees: Tees::Back,
            felt: default(),
            previews: 3,
            help: None,
            news: false,
            facts: vec![],
            bot: None,
            extra: vec![],
            team: None,
            tries: vec![],
            view: SensorView::Behind,
            real: true,
            rule: me.settings.rule_with(sensor),
        })
        .collect();
    let seats = players.iter().map(|p| Seat { who: p.who, golfer: p.golfer.clone() }).collect();
    let course = if mode == Mode::Range { RANGE_AT } else { 0 };
    let plan = Plan { course, first: 0, holes, players: seats, mode, seed: 7, ..default() };
    let id = w.get_resource::<Round>().map_or(1, |r| r.id + 1);
    w.insert_resource(Round {
        id,
        players,
        turn: 0,
        hole: 0,
        with_sensor: sensor,
        shots: vec![],
        near: None,
        log: default(),
        fitting: None,
        contest: None,
        put: default(),
        ended: None,
        agreed: false,
        plan,
    });
}

/// A game on the range in the middle of it, with marks as long as they get.
fn contest(app: &mut App, sport: Sport, players: usize, sensor: bool) {
    use fairwhirl_core::games::{Best, Contest, Try};
    round(app, 1, players, sensor, Mode::Range);
    let mut c = Contest::new(sport, Grade::Medium, &vec![sensor; players], 5, 5.0);
    for (i, s) in c.sheets.iter_mut().enumerate() {
        let metres = matches!(sport, Sport::Drive | Sport::Pin).then_some(188.0 + i as f64);
        s.balls = vec![Try { points: if sport == Sport::Rings || sport.is_drill() { 50 } else { 3 }, metres }; 4];
        (s.helped, s.best) = (i % 2 == 1, i % 2 == 0);
    }
    app.world_mut().resource_mut::<Round>().contest = Some(c);
    let mut me = app.world_mut().resource_mut::<Profile>();
    for real in [false, true] {
        me.games.add(Best { sport, grade: Grade::Medium, real, score: 188.0 });
    }
}

pub fn hud(stage: Stage, size: Vec2, putting: bool, sensor: bool) -> Hud {
    Hud {
        stage,
        hole: 18,
        hole_name: "The Long Way Home".into(),
        par: 5,
        length: 512.0,
        to_pin: if putting { 7.0 } else { 187.0 },
        rise: 4.0,
        strokes: if stage == Stage::Aim && !putting { 0 } else { 2 },
        to_par: -3,
        wind: 6.0,
        lie: if putting { Surface::Green } else { Surface::DeepRough },
        lie_keeps: 0.7,
        club: Some(if putting { Club::Putter } else { Club::Driver }),
        carry: 231.0,
        guide: 0.9,
        slope: (6.0, 4.0),
        shape: 0.5,
        spin: -0.5,
        putting,
        by_club: sensor && !putting,
        putt_break: 4.0,
        putt_rise: 20.0,
        flown: 201.0,
        apex: 31.0,
        ball_speed: 70.0,
        last: Some(LastShot {
            club: Club::Driver,
            carry: 231.0,
            total: 251.0,
            offline: -12.0,
            ball_speed: 70.0,
            launch: 12.1,
            spin: 2600.0,
            club_speed: Some(47.0),
            measured: sensor.then_some([true; 5]),
            all: {
                // As wide as they get, some of them guessed and one missing.
                let mut all = Measured::default();
                for v in Value::ALL.iter().filter(|v| **v != Value::Attack) {
                    let x = match v {
                        Value::Carry | Value::Total | Value::OwnCarry => 251.0,
                        Value::Offline => -112.0,
                        Value::BallSpeed | Value::ClubSpeed => 70.0,
                        Value::Spin | Value::BackSpin => 10_600.0,
                        Value::SideSpin => -2_600.0,
                        Value::Launch | Value::Landing => 44.4,
                        Value::Backswing | Value::Downswing | Value::FollowThrough | Value::Smash => 1.05,
                        Value::Tempo => 3.1,
                        _ => -14.4,
                    };
                    // Nobody guesses how far it flew here.
                    let sure = matches!(v, Value::Carry | Value::Total | Value::Offline | Value::BallSpeed | Value::Tempo);
                    if sure { all.set(*v, x) } else { all.guess(*v, x) }
                }
                all
            },
        }),
        // Things in the world may be right at the edge.
        flag: Some(Vec2::new(4.0, size.y * 0.4)),
        mark: Some((Vec2::new(size.x - 4.0, size.y * 0.5), 231.0)),
        best_line: Some((Vec2::new(size.x * 0.4, size.y - 2.0), 240.0, Some(251.0))),
        speech: Some(("Bruno".into(), "It is uphill and into the wind, so take one more club than you think you need.".into())),
        over: Some(HoleEnd { score: 4, par: 5, name: "Birdie", given: Some(2), gain: Gain { xp: 60, ..default() } }),
        here: Here { score: Some(4), drive: Some(240.0) },
        again: true,
        drop: Some(true),
        advice: sensor,
        // The longest there is.
        tip: (sensor && !putting && stage == Stage::Rest).then(|| {
            Arc::new(Tip {
                fault: Fault::Slice,
                cause: Cause::Path(12),
                what: "Off to the right, and then still more right.".into(),
                why: Some("Your club moved 12 degrees to the left through the ball.".into()),
                cure: Some("Swing a little easier and look for the middle of the face."),
            })
        }),
        settled: true,
        guess: sensor.then_some((Club::Pitching, false)),
        ..default()
    }
}

/// Text and buttons that reach outside the free part, by more than a hair.
fn outside(app: &mut App, size: UVec2, at: &str, bad: &mut Vec<String>) {
    (0..3).for_each(|_| app.update());
    let w = app.world_mut();
    let i = *w.resource::<Insets>();
    let free = Rect::from_corners(Vec2::new(i.left, i.top), size.as_vec2() - Vec2::new(i.right, i.bottom)).inflate(1.0);
    let mut all = w.query::<(
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
        Option<&CalculatedClip>,
        Option<(&Text, &TextFont, &LineHeight)>,
        Option<&Press>,
    )>();
    let mut seen = 0;
    for (n, g, visible, clip, text, press) in all.iter(w) {
        if !visible.get() || (text.is_none() && press.is_none()) || n.size.min_element() < 1.0 {
            continue;
        }
        let mut r = Rect::from_center_size(g.translation, n.size);
        match clip {
            Some(CalculatedClip::FullyClipped) => continue,
            Some(CalculatedClip::Rects(list)) => {
                for c in list {
                    let back = c.world_to_clip_local.inverse();
                    // A part that only scrolls up and down has no end to the sides.
                    let [a, b] =
                        [c.rect.min, c.rect.max].map(|p| back.transform_point2(p.clamp(Vec2::splat(-1e5), Vec2::splat(1e5))));
                    r = r.intersect(Rect::from_corners(a, b));
                }
            }
            None => {}
        }
        if r.is_empty() {
            continue;
        }
        seen += 1;
        // A thumb needs 48 points. What scrolls may be cut.
        if let (Some(press), None, true) = (press, clip, OPEN && size.x < size.y) {
            let s = n.size * n.inverse_scale_factor * w.resource::<Theme>().unit;
            // Ten keys of a keyboard have to share the width, as they do on every phone.
            let key = matches!(press.tap, Tap::Letter(_));
            if (if key { s.y } else { s.min_element() }) < 47.9 {
                bad.push(format!("{size} {at}: {:?} is only {:.0} points large", press.tap, s));
            }
        }
        // Small screens in the hands and large ones far away have 720 lines.
        if let (Some((s, f, LineHeight::RelativeToFont(k))), 720) = (text, size.y)
            && let FontSize::Px(px) = f.font_size
            && !s.is_empty()
            && px * k / n.inverse_scale_factor < 17.9
        {
            bad.push(format!("{size} {at}: {:?} has lines of {:.1}", s.0, px * k / n.inverse_scale_factor));
        }
        if !(free.contains(r.min) && free.contains(r.max)) {
            let what = text.map_or_else(|| format!("{:?}", press.map(|p| p.tap)), |t| t.0.0.clone());
            let (a, b) = (r.min.round(), r.max.round());
            bad.push(format!("{size} {at}: {what:?} from {a} to {b}, free is {} to {}", free.min, free.max));
        }
    }
    assert!(seen > 0, "{at} is empty");
    // Upright everything is close together: no button under another one.
    // What the pause page and those behind it cover does not count.
    let paused = w.get_resource::<Hud>().is_some_and(|h| h.paused);
    if OPEN && size.x < size.y && !paused {
        let mut all = w.query::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility, Option<&CalculatedClip>, &Press)>();
        let all: Vec<_> = all
            .iter(w)
            .filter(|x| x.2.get() && x.3.is_none() && x.0.size.min_element() > 1.0)
            .map(|x| (Rect::from_center_size(x.1.translation, x.0.size), x.4.tap))
            .collect();
        for (i, a) in all.iter().enumerate() {
            for b in all[..i].iter().filter(|b| a.0.intersect(b.0).size().min_element() > 1.0) {
                bad.push(format!("{size} {at}: {:?} lies on {:?}", a.1, b.1));
            }
        }
    }
}

pub fn go(app: &mut App, s: Screen) {
    app.world_mut().resource_mut::<NextState<Screen>>().set(s);
}

fn every_screen(size: UVec2, scale: f32, insets: Insets) -> Vec<String> {
    every_screen_with(size, scale, insets, 1.0)
}

fn every_screen_with(size: UVec2, scale: f32, insets: Insets, letters: f32) -> Vec<String> {
    let mut app = phone(size, scale, insets);
    app.world_mut().resource_mut::<Profile>().settings.text = letters;
    // With the line about the buttons at the bottom.
    app.world_mut().resource_mut::<Pads>().used = size.y == 720;
    let mut bad = vec![];
    round(&mut app, 18, 4, false, Mode::Stroke);
    app.world_mut().write_message(Toast {
        kind: ToastKind::Record,
        title: "Longest drive".into(),
        text: "262 yd, was 255 yd".into(),
    });
    use Screen::*;
    for (s, tabs) in [
        (Loading, 1),
        (Title, 1),
        (Home, 1),
        (Golfers, 1),
        (Who, 1),
        (Name, 1),
        (Players, 1),
        (Courses, 1),
        (Shelf, 1),
        (Rules, 1),
        (Games, 1),
        (Drills, 1),
        (Cup, 1),
        (Results, 1),
        (Progress, 4),
        (Settings, 5),
        (Sensor, 1),
    ] {
        go(&mut app, s);
        for tab in 0..tabs {
            app.world_mut().resource_mut::<Desk>().tab = tab;
            outside(&mut app, size, &format!("{s:?} {tab}"), &mut bad);
        }
    }
    // What the clubs do, from the menu and in the middle of the range.
    let before = app.world().resource::<Profile>().clone();
    let times = bag::made_up(&mut app.world_mut().resource_mut::<Profile>());
    app.world_mut().resource_mut::<Desk>().tab = 3;
    for there in [false, true] {
        round(&mut app, 1, 1, true, Mode::Range);
        app.insert_resource(Hud { paused: there, clubs: there, ..hud(Stage::Aim, size.as_vec2(), false, true) });
        go(&mut app, if there { Play } else { Progress });
        for picture in bag::Picture::ALL {
            let mut d = app.world_mut().resource_mut::<Desk>();
            (d.picture, d.times) = (picture, Some(times.clone()));
            outside(&mut app, size, &format!("{picture:?} of the clubs, {there}"), &mut bad);
        }
    }
    app.world_mut().remove_resource::<Round>();
    app.insert_resource(Hud::default());
    app.insert_resource(before);
    for (n, sure) in [(1, false), (4, false), (4, true), (8, false)] {
        go(&mut app, Loading);
        (0..2).for_each(|_| app.update());
        app.insert_resource(Unfinished(Some(crate::play::kept::tests::sample(n).into())));
        go(&mut app, Home);
        (0..2).for_each(|_| app.update());
        app.world_mut().resource_mut::<Desk>().sure = sure.then_some(ROUND);
        outside(&mut app, size, &format!("Home with a round of {n}, {sure}"), &mut bad);
    }
    app.insert_resource(Unfinished::default());
    (1..app.world().resource::<Book>().golfers.len()).for_each(|i| {
        go(&mut app, Golfers);
        app.world_mut().resource_mut::<Desk>().golfer = i;
        outside(&mut app, size, &format!("golfer {i}"), &mut bad);
    });
    app.world_mut().resource_mut::<Desk>().golfer = 0;
    let mut me = app.world_mut().resource_mut::<Profile>();
    let usual = std::mem::take(&mut me.progress);
    me.progress.counts.insert(fairwhirl_core::progress::Metric::SensorSwings, 9.0);
    me.progress.bests.sensor.carry.insert(Club::Driver, 200.0);
    assert!(me.progress.clubs_in_doubt());
    go(&mut app, Home);
    outside(&mut app, size, "clear the clubs", &mut bad);
    app.world_mut().resource_mut::<Profile>().progress = usual;
    // One person's numbers, and a name typed on the screen.
    let who = app.world().resource::<Profile>().id;
    (0..4).for_each(|tab| {
        go(&mut app, Players);
        let mut d = app.world_mut().resource_mut::<Desk>();
        (d.look, d.tab) = (Some(who), tab);
        outside(&mut app, size, &format!("one player {tab}"), &mut bad);
    });
    go(&mut app, Name);
    app.world_mut().resource_mut::<Desk>().keys = true;
    outside(&mut app, size, "keyboard", &mut bad);
    go(&mut app, Play);
    let logical = size.as_vec2() / scale;
    let ways = [(false, SensorView::Behind), (true, SensorView::Behind), (true, SensorView::Eyes)];
    for (sensor, view) in ways {
        let mut m = app.world_mut().resource_mut::<Monitor>();
        (m.kind, m.armed) = (if sensor { SensorKind::Simulated } else { SensorKind::Off }, true);
        m.status.message = "Looking for the monitor. Switch it on and keep it close.".into();
        // Eight share the screen as they are, whatever hits the balls.
        for players in [1, 4, 8].into_iter().filter(|n| *n < 8 || !sensor) {
            round(&mut app, 18, players, sensor, Mode::Stroke);
            sees(&mut app, view);
            for stage in STAGES {
                for putting in [false, true] {
                    app.insert_resource(hud(stage, logical, putting, sensor));
                    let at = format!("{stage:?}, {players} players, putting {putting}, sensor {sensor}, {view:?}");
                    outside(&mut app, size, &at, &mut bad);
                }
            }
            // Rules of one's own: a clock, putts to count, a mulligan for everybody and nothing that helps.
            use fairwhirl_core::house::{Again, House, Turns};
            let house = House { again: Again::Everybody, clock: 90, bare: true, turns: Turns::Honour, ..default() };
            app.world_mut().resource_mut::<Round>().plan.house = house;
            for (stage, count) in [(Stage::Aim, None), (Stage::Aim, Some(9)), (Stage::Rest, None)] {
                let more = Hud {
                    left: Some(88.0),
                    count,
                    alone: true,
                    again: true,
                    lets: players > 1,
                    ..hud(stage, logical, count.is_some(), sensor)
                };
                app.insert_resource(more);
                outside(
                    &mut app,
                    size,
                    &format!("own rules, {stage:?}, {players} players, {count:?}, {sensor}, {view:?}"),
                    &mut bad,
                );
            }
            let mut h = app.world_mut().resource_mut::<Hud>();
            (h.paused, h.stage, h.teeing) = (true, Stage::Aim, Some(-2.5));
            outside(&mut app, size, &format!("pause, {players} players, {sensor}"), &mut bad);
        }
    }
    a_cup(&mut app, size, logical, &mut bad);
    several(&mut app, size, logical, &mut bad);
    // A match: who against whom, how it stands, every hole and the end.
    use crate::play::rival::{Duel, Ended, Tally};
    for (i, n) in [(1, 0), (2, 12)] {
        app.world_mut().resource_mut::<Desk>().line.clear();
        app.world_mut().resource_mut::<Desk>().against = Some(i);
        let id = app.world().resource::<Book>().golfers[i].id.clone();
        app.world_mut().resource_mut::<Profile>().duels.insert(id, Tally { won: n, lost: n, halved: 1, edge: 0 });
        go(&mut app, Courses);
        outside(&mut app, size, &format!("a rival to choose {i}"), &mut bad);
    }
    go(&mut app, Play);
    for (up, left, over, extra) in
        [(0, 18, false, 0), (-3, 12, false, 0), (10, 8, true, 0), (-1, 0, true, 0), (0, 0, false, 0), (-1, 0, true, 4)]
    {
        round(&mut app, 18, 2, false, Mode::Stroke);
        let duel = Duel { up, left, over, extra };
        let mut r = app.world_mut().resource_mut::<Round>();
        r.plan.duel = true;
        r.players.iter_mut().for_each(|p| {
            p.card.holes.truncate(18 - left);
            p.extra = p.card.holes.iter().take(extra).cloned().collect();
        });
        r.players[1].name = "Crappy Gilmoor".into();
        r.ended = over.then(|| Ended { duel, holes: 9, name: "Crappy Gilmoor".into(), golfer: "crappy".into() });
        for (stage, turn) in [(Stage::Aim, 0), (Stage::Flyover, 1), (Stage::Flight, 1), (Stage::HoleOver, 0)] {
            app.world_mut().resource_mut::<Round>().turn = turn;
            app.insert_resource(Hud { duel: Some(duel), watches: stage == Stage::Flyover, ..hud(stage, logical, false, false) });
            outside(&mut app, size, &format!("{stage:?} in a match, {up} up with {left} left, {extra} extra"), &mut bad);
            // Beside the tag is the wind.
            let w = app.world_mut();
            let mut all = w.query::<(&Text, &ComputedNode, &UiGlobalTransform, &InheritedVisibility)>();
            let tag = all.iter(w).find(|a| a.3.get() && a.0.ends_with(if left == 0 { "down" } else { " left" }));
            if let Some((t, n, g, _)) = tag.filter(|_| size.x < size.y && stage != Stage::HoleOver) {
                let end = g.translation.x + n.size.x * 0.5;
                if end > size.x as f32 * 0.72 {
                    bad.push(format!("{size}, letters {letters}: {:?} runs into the wind, to {end:.0}", t.0));
                }
            }
        }
        if over {
            app.insert_resource(Hud::default());
            go(&mut app, Results);
            outside(&mut app, size, &format!("results of a match, {up} up, {extra} extra"), &mut bad);
            go(&mut app, Play);
        }
    }
    for sensor in [false, true] {
        round(&mut app, 1, 1, sensor, Mode::Range);
        let mut r = app.world_mut().resource_mut::<Round>();
        r.shots = (0..40).map(|i| struck(if i < 20 { Club::Driver } else { Club::Hybrid4 }, i)).collect();
        for stage in [Stage::Aim, Stage::Rest] {
            app.insert_resource(hud(stage, logical, false, sensor));
            for near in [None, Some(123.4)] {
                app.world_mut().resource_mut::<Round>().near = near;
                app.world_mut().resource_mut::<Profile>().flags = [vec![Some(98.7); 7], vec![Some(98.7); 7]];
                outside(&mut app, size, &format!("range, {stage:?}, monitor {sensor}, near {near:?}"), &mut bad);
            }
        }
        // A painted ring and a painted fairway, before the first ball at them and after some.
        let units = app.world().resource::<Profile>().settings.units;
        for target in [Target::ring(280, units), Target::lane(60, units)] {
            for (stage, near) in [(Stage::Aim, None), (Stage::Rest, Some(123.4)), (Stage::Aim, Some(123.4))] {
                let mut r = app.world_mut().resource_mut::<Round>();
                r.near = near;
                r.shots.iter_mut().for_each(|s| s.aimed = near.map(|_| (target, true)));
                app.insert_resource(Hud { target, ..hud(stage, logical, false, sensor) });
                outside(&mut app, size, &format!("range, {target:?}, {stage:?}, monitor {sensor}, near {near:?}"), &mut bad);
            }
        }
        // All clubs on the whole field from above.
        let on = |i: usize| logical * Vec2::new(0.5, 0.2 + 0.04 * i as f32);
        let patches = (0..14).map(|i| (Club::ALL[i], on(i), if i % 2 == 0 { 1.0 } else { -1.0 }, 210.0)).collect();
        app.insert_resource(Hud { above: true, puts: true, patches, ..hud(Stage::Aim, logical, false, sensor) });
        outside(&mut app, size, &format!("range, from above, monitor {sensor}"), &mut bad);
        // Ball and flag where somebody put them.
        let was = app.world().resource::<Round>().put;
        app.world_mut().resource_mut::<Round>().put =
            Put { ball: Some(DVec2::ONE), flag: Some(DVec2::ZERO), then: Then::Chance, ..was };
        for (near, paused) in [(None, false), (Some(123.4), false), (None, true)] {
            app.world_mut().resource_mut::<Round>().near = near;
            app.insert_resource(Hud { above: !paused, puts: true, paused, ..hud(Stage::Aim, logical, false, sensor) });
            outside(&mut app, size, &format!("range, ball put, {near:?}, paused {paused}, monitor {sensor}"), &mut bad);
        }
        app.world_mut().resource_mut::<Round>().put = was;
        app.insert_resource(hud(Stage::Aim, logical, false, sensor));
        // The clubs one after the other, before the first ball and after some.
        for from in [20, 40] {
            app.world_mut().resource_mut::<Round>().fitting = Some(from);
            outside(&mut app, size, &format!("range, clubs from {from}, monitor {sensor}"), &mut bad);
        }
        app.world_mut().resource_mut::<Round>().fitting = None;
        // Light, wind and where it blows to are chosen on the pause page.
        app.world_mut().resource_mut::<Profile>().settings.field = Field { flag: 6, light: 3, wind: 8.0, to: 3, ..default() };
        app.world_mut().resource_mut::<Hud>().paused = true;
        for (goal, every) in [(Goal::Flag, 0), (Goal::Lane, 0), (Goal::Ring, 0), (Goal::Ring, 10)] {
            let f = &mut app.world_mut().resource_mut::<Profile>().settings.field;
            (f.goal, f.every) = (goal, every);
            outside(&mut app, size, &format!("range, pause, {goal:?}, {every}, monitor {sensor}"), &mut bad);
        }
        app.world_mut().resource_mut::<Round>().shots[39].out = true;
        app.world_mut().resource_mut::<Hud>().balls = true;
        for of in [None, Some(Club::Hybrid4)] {
            let mut d = app.world_mut().resource_mut::<Desk>();
            (d.of, d.saved) = (of, "Saved as /home/somebody/Documents/Fairwhirl range 12.csv".into());
            outside(&mut app, size, &format!("range, balls of {of:?}, monitor {sensor}"), &mut bad);
        }
        app.world_mut().resource_mut::<Desk>().saved.clear();
    }
    for (sport, players, sensor) in
        Sport::GAMES.into_iter().chain(Sport::DRILLS).flat_map(|s| [(s, 1, false), (s, 1, true), (s, 4, false), (s, 4, true)])
    {
        contest(&mut app, sport, players, sensor);
        for stage in [Stage::Aim, Stage::Flight, Stage::Rest] {
            app.insert_resource(Hud { helped: true, left: Some(188.0), ..hud(stage, logical, false, sensor) });
            outside(&mut app, size, &format!("{sport:?}, {stage:?}, {players} players, monitor {sensor}"), &mut bad);
        }
        app.world_mut().resource_mut::<Hud>().paused = true;
        outside(&mut app, size, &format!("{sport:?}, pause, monitor {sensor}"), &mut bad);
        app.insert_resource(Hud::default());
        go(&mut app, Results);
        outside(&mut app, size, &format!("{sport:?}, results of {players}, monitor {sensor}"), &mut bad);
        app.world_mut().resource_mut::<Desk>().sport = sport;
        app.world_mut().resource_mut::<Profile>().settings.sensor = if sensor { SensorKind::R10 } else { SensorKind::Off };
        go(&mut app, Games);
        outside(&mut app, size, &format!("{sport:?} to choose, monitor {sensor}"), &mut bad);
        go(&mut app, Play);
    }
    app.world_mut().resource_mut::<Profile>().settings.sensor = SensorKind::Off;
    round(&mut app, 1, 1, false, Mode::Lesson);
    let mut h = hud(Stage::Aim, logical, false, false);
    let long = "That was only a touch. Take the club back much further. Let's go on, you can come back to it.";
    for (stage, good) in [(Stage::Aim, None), (Stage::Flight, None), (Stage::Rest, Some(false)), (Stage::Rest, Some(true))] {
        h.stage = stage;
        h.lesson = Some(crate::play::lesson::Card { text: long.into(), step: 2, good, shown: true });
        app.insert_resource(h.clone());
        outside(&mut app, size, &format!("lesson, {stage:?}"), &mut bad);
    }
    for feat in [Size::Short, Size::Biggest] {
        let line = |a: &str| party::Line { title: a.into(), new: "262 yd".into(), old: "was 255 yd".into(), size: feat };
        let c =
            Cheer { who: Some(("Sam".into(), 2)), lines: vec![line("Longest drive"), line("New best on hole 18")], late: false };
        let t = app.world().resource::<Theme>().clone();
        party::build(&mut app.world_mut().commands(), &t, &c, feat == Size::Short);
        outside(&mut app, size, &format!("banner {feat:?}"), &mut bad);
    }
    bad
}

/// The cup before, during and after it, and where it shows in play.
fn a_cup(app: &mut App, size: UVec2, logical: Vec2, bad: &mut Vec<String>) {
    use crate::play::cup;
    let before = app.world().resource::<Profile>().clone();
    for (holes, over) in [(0, 0), (5, 1), (18, 0), (18, 9), (26, 0), (27, -1), (27, 0), (27, 9)] {
        let name = format!("the cup after {holes} holes, {over}");
        app.world_mut().resource_scope(|w, mut me: Mut<Profile>| {
            me.name = "WWWWWWWWWWWW".into();
            cup::made_up(&mut me, w.resource::<Book>(), 3, holes, over);
        });
        for s in [Screen::Home, Screen::Cup] {
            go(app, s);
            outside(app, size, &format!("{s:?}, {name}"), bad);
        }
        app.world_mut().resource_mut::<Desk>().sure = Some(CUP);
        outside(app, size, &format!("another one, {name}"), bad);
        app.world_mut().resource_mut::<Desk>().sure = None;
        round(app, 9, 1, false, Mode::Stroke);
        let mut r = app.world_mut().resource_mut::<Round>();
        r.plan.cup = Some(cup::Leg { seed: 3, from: 0 });
        let (me, r) = (app.world().resource::<Profile>(), app.world().resource::<Round>());
        let stand = cup::stand(me, r, None);
        assert_eq!(stand.is_some(), holes > 0);
        go(app, Screen::Play);
        for stage in [Stage::Flyover, Stage::Aim, Stage::Flight, Stage::HoleOver] {
            app.insert_resource(Hud { cup: stand.clone(), ..hud(stage, logical, false, false) });
            outside(app, size, &format!("{stage:?}, {name}"), bad);
        }
        app.insert_resource(Hud::default());
        go(app, Screen::Results);
        outside(app, size, &format!("results, {name}"), bad);
    }
    go(app, Screen::Play);
    let t = app.world().resource::<Theme>().clone();
    let c = Cheer { who: None, lines: vec![cup::banner(-11)], late: true };
    party::build(&mut app.world_mut().commands(), &t, &c, false);
    outside(app, size, "the banner of the cup", bad);
    app.insert_resource(before);
}

/// Up to eight people: the line-up, their teams, and all that is said between them.
fn several(app: &mut App, size: UVec2, logical: Vec2, bad: &mut Vec<String>) {
    use fairwhirl_core::group::{Count, Friends, MOST, Team};
    let before = app.world().resource::<Profile>().settings.friends.clone();
    let me = app.world().resource::<Profile>().clone();
    let seats: Vec<Seat> =
        app.world().resource::<Roster>().list(&me).iter().map(|p| Seat { who: p.id, golfer: p.golfer.clone() }).collect();
    assert_eq!(seats.len(), MOST);
    let long = |i: u8| Team { name: "WWWWWWWWWWWW".into(), colour: i };
    let of = |count, sides, small, stake| Friends { count, sides, teams: (0..4).map(long).collect(), small, stake };
    for (n, f) in [
        (2, Friends::default()),
        (3, of(Count::Strokes, 2, false, 0)),
        (5, of(Count::Points, 2, true, 5)),
        (MOST, of(Count::Skins, 0, true, 20)),
        (MOST, of(Count::Skins, 4, true, 20)),
    ] {
        app.world_mut().resource_mut::<Profile>().settings.friends = f.clone();
        for s in [Screen::Who, Screen::Friends, Screen::Courses, Screen::Games] {
            let mut d = app.world_mut().resource_mut::<Desk>();
            (d.line, d.teams, d.team, d.mode) = (seats[..n].to_vec(), vec![], None, Mode::Stroke);
            go(app, s);
            outside(app, size, &format!("{s:?} for {n}, {} teams", f.sides), bad);
        }
        go(app, Screen::Name);
        app.world_mut().resource_mut::<Desk>().team = Some(1);
        for keys in [false, true] {
            app.world_mut().resource_mut::<Desk>().keys = keys;
            outside(app, size, &format!("the name of a team, keys {keys}"), bad);
        }
        let mut d = app.world_mut().resource_mut::<Desk>();
        (d.team, d.keys) = (None, false);
        go(app, Screen::Play);
        round(app, 18, n, false, Mode::Stroke);
        let mut r = app.world_mut().resource_mut::<Round>();
        r.plan.friends = f.clone();
        for (i, p) in r.players.iter_mut().enumerate() {
            p.team = (f.sides > 0).then(|| (i % f.sides as usize) as u8);
            p.tries = (0..18).map(|h| (h, 188.0 + i as f64)).collect();
            // Somebody wins the holes.
            p.card.holes.iter_mut().skip(i).step_by(n).for_each(|h| h.score -= 1);
        }
        let tally = r.tally();
        assert!(tally.is_some());
        for stage in [Stage::Flyover, Stage::Aim, Stage::Flight, Stage::Rest, Stage::HoleOver] {
            let small = Some("Nearest: Theodore, 12 ft 6 in".into());
            app.insert_resource(Hud { tally: tally.clone(), small, ..hud(stage, logical, false, false) });
            outside(app, size, &format!("{stage:?} with {n} for {:?} in {} teams", f.count, f.sides), bad);
        }
        app.world_mut().resource_mut::<Hud>().paused = true;
        outside(app, size, &format!("pause with {n} for {:?} in {} teams", f.count, f.sides), bad);
        app.insert_resource(Hud::default());
        go(app, Screen::Results);
        outside(app, size, &format!("results of {n} for {:?} in {} teams", f.count, f.sides), bad);
        go(app, Screen::Play);
    }
    app.world_mut().resource_mut::<Profile>().settings.friends = before;
    app.world_mut().resource_mut::<Desk>().line.clear();
}

#[test]
fn a_press_counts_though_the_page_is_built_again() {
    let mut app = phone(UVec2::new(1280, 720), 1.0, default());
    app.add_systems(PreUpdate, point.after(fit));
    let window = app.world_mut().spawn((Window { resolution: (1280, 720).into(), ..default() }, PrimaryWindow)).id();
    go(&mut app, Screen::Home);
    (0..12).for_each(|_| app.update());
    let play = |app: &mut App| {
        let mut all = app.world_mut().query::<(Entity, &Press, &UiGlobalTransform)>();
        let (e, p, g) = all.iter(app.world()).find(|(_, p, _)| matches!(p.tap, Tap::Go(_))).expect("a button");
        (e, p.tap, g.translation)
    };
    let (before, tap, position) = play(&mut app);
    let finger = |app: &mut App, phase| {
        app.world_mut().write_message(TouchInput { phase, position, window, force: None, id: 7 });
        app.update();
    };
    finger(&mut app, TouchPhase::Started);
    app.world_mut().resource_mut::<Profile>().settings.measured = Some(crate::quality::Tier::Lowest);
    (0..3).for_each(|_| app.update());
    assert_ne!(play(&mut app).0, before, "the page was not built again, so this shows nothing");
    finger(&mut app, TouchPhase::Ended);
    let told: Vec<Tap> = app.world_mut().resource_mut::<Messages<Tapped>>().drain().map(|t| t.0).collect();
    assert_eq!(told, [tap]);
}

/// The card of a short round leaves room for the putting rule.
#[test]
fn the_pause_page_shows_the_putting_rule() {
    for (x, y, scale) in
        [(1920, 1080, 1.0), (1280, 720, 1.0), (1280, 800, 1.0), (2400, 1080, 2.6), (1080, 1920, 2.6)].into_iter().filter(held)
    {
        let size = UVec2::new(x, y);
        let mut app = phone(size, scale, Insets::default());
        go(&mut app, Screen::Play);
        for (holes, again) in [(1, false), (3, false), (3, true), (18, true)] {
            round(&mut app, holes, 1, false, Mode::Stroke);
            app.insert_resource(Hud { paused: true, again, ..hud(Stage::HoleOver, size.as_vec2() / scale, false, false) });
            (0..4).for_each(|_| app.update());
            let w = app.world_mut();
            let mut all = w.query::<(&Text, &ComputedNode, &UiGlobalTransform, Option<&CalculatedClip>)>();
            let (_, n, g, clip) = all.iter(w).find(|a| a.0.starts_with("Putting:")).expect("the rule");
            let r = Rect::from_center_size(g.translation, n.size);
            let Some(CalculatedClip::Rects(list)) = clip else { panic!("{size}, {holes} holes: out of sight") };
            for c in list {
                let foot =
                    c.world_to_clip_local.inverse().transform_point2(c.rect.max.clamp(Vec2::splat(-1e5), Vec2::splat(1e5)));
                assert!(r.max.y <= foot.y + 1.0, "{size}, {holes} holes: {r:?} is cut at {foot}");
            }
        }
    }
}

/// A score stands under the number of its hole, and the line ends inside its card.
#[test]
fn a_score_stands_under_its_hole() {
    for (x, y, scale) in [
        (1920, 1080, 1.0),
        (1280, 720, 1.0),
        (1280, 800, 1.0),
        (2460, 1080, 2.6),
        (1080, 2460, 2.6),
        (1080, 1920, 2.6),
        (1080, 2340, 3.0),
        (1600, 2560, 2.0),
    ]
    .into_iter()
    .filter(held)
    {
        let size = UVec2::new(x, y);
        let mut app = phone(size, scale, Insets::default());
        for (screen, holes, text) in [
            (Screen::Results, 3, 1.0),
            (Screen::Results, 9, 1.0),
            (Screen::Results, 18, 1.0),
            (Screen::Results, 18, 1.3),
            (Screen::Play, 18, 1.0),
        ] {
            app.world_mut().resource_mut::<Profile>().settings.text = text;
            go(&mut app, screen);
            round(&mut app, holes, 4, false, Mode::Stroke);
            app.insert_resource(Hud { paused: true, ..hud(Stage::Aim, size.as_vec2() / scale, false, false) });
            (0..6).for_each(|_| app.update());
            let w = app.world_mut();
            let mut all = w.query::<(&Children, &ComputedNode, &UiGlobalTransform)>();
            let place = |w: &World, e: Entity| {
                let (n, g) = (w.get::<ComputedNode>(e)?, w.get::<UiGlobalTransform>(e)?);
                Some(Rect::from_center_size(g.translation, n.size))
            };
            // Name, holes, sum and how it stands to par: nothing else has so many parts beside each other.
            // On small screens 18 holes are two halves, one below the other.
            let whole = all.iter(w).any(|(c, ..)| c.len() == holes + 3);
            let part = if whole { holes } else { holes.min(9) };
            let lines: Vec<Vec<Rect>> = all
                .iter(w)
                .filter(|(c, ..)| c.len() == part + 3)
                .map(|(c, n, g)| {
                    let own = Rect::from_center_size(g.translation, n.size);
                    let cells: Vec<_> = c.iter().filter_map(|e| place(w, e)).collect();
                    assert!(cells.iter().all(|r| r.max.x <= own.max.x + 1.0), "{size} {screen:?} {holes}: a line is too long");
                    cells
                })
                .collect();
            assert!(lines.len() >= 6, "{size} {screen:?} {holes}: {} lines", lines.len());
            for l in &lines {
                for (a, b) in l.iter().zip(&lines[0]) {
                    let off = (a.center().x - b.center().x).abs();
                    assert!(off < 1.5, "{size} {screen:?} {holes} holes, letters {text}: {off:.0} dots beside its hole");
                }
            }
        }
    }
}

#[test]
fn nothing_to_read_or_press_is_under_the_camera_hole() {
    let wide = UVec2::new(2400, 1080);
    let mut bad = every_screen(wide, 2.6, Insets::new([110.0, 0.0, 32.0, 0.0]));
    bad.extend(every_screen(wide, 2.6, Insets::new([32.0, 0.0, 110.0, 48.0])));
    bad.extend(every_screen(UVec2::new(1280, 720), 1.0, Insets::new([60.0, 0.0, 20.0, 0.0])));
    bad.extend(every_screen(UVec2::new(1920, 1080), 1.0, default()));
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
}

/// The Redmi 13, 16:9, 21:9, a narrow phone and a tablet, all held upright.
#[cfg(feature = "upright")]
const UPRIGHT: [(UVec2, f32, [f32; 4]); 5] = [
    (UVec2::new(1080, 2460), 2.75, [0.0, 95.0, 0.0, 0.0]),
    (UVec2::new(1080, 1920), 2.6, [0.0; 4]),
    (UVec2::new(1080, 2520), 2.75, [0.0, 90.0, 0.0, 48.0]),
    (UVec2::new(1080, 2340), 3.0, [0.0, 110.0, 0.0, 0.0]),
    (UVec2::new(1600, 2560), 2.0, [0.0, 48.0, 0.0, 0.0]),
];

#[cfg(feature = "upright")]
#[test]
fn upright_everything_is_in_reach_and_nothing_under_the_camera_hole() {
    let mut bad: Vec<_> = UPRIGHT.into_iter().flat_map(|(size, scale, i)| every_screen(size, scale, Insets::new(i))).collect();
    // With large letters, too.
    let (size, scale, i) = UPRIGHT[0];
    bad.extend(every_screen_with(size, scale, Insets::new(i), 1.3).into_iter().map(|b| format!("letters 1.3: {b}")));
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
}

/// Whatever the monitor says, the hole, the wind and the menu button stay in view.
#[test]
fn the_monitor_covers_nothing() {
    use fairwhirl_sensors::State;
    let long = "No R10 found. Switch it on, close the Garmin Golf app on your phone, and check that the R10 is paired in this computer's Bluetooth settings.";
    let states = [State::Off, State::Searching, State::Connecting, State::Connected, State::Ready, State::Asleep, State::Error];
    let mut bad = vec![];
    for (x, y, scale) in [
        (1280, 800, 1.0),
        (1920, 1080, 1.0),
        (1920, 1200, 1.5),
        (1024, 640, 1.0),
        (800, 600, 1.0),
        (640, 900, 1.0),
        (3440, 1440, 1.0),
        (2400, 1080, 2.6),
    ] {
        let size = UVec2::new(x, y);
        let mut app = phone(size, scale, Insets::default());
        go(&mut app, Screen::Play);
        round(&mut app, 18, 1, true, Mode::Stroke);
        app.insert_resource(hud(Stage::Aim, size.as_vec2() / scale, false, true));
        for (state, view) in states.into_iter().flat_map(|s| [(s, SensorView::Behind), (s, SensorView::Eyes)]) {
            sees(&mut app, view);
            for (message, late) in [(long, 9.0), ("The R10 is checking its surroundings.", 9.0), (long, 0.0)] {
                let mut m = app.world_mut().resource_mut::<Monitor>();
                (m.kind, m.armed, m.status.state, m.status.message) = (SensorKind::R10, true, state, message.into());
                m.status.battery = Some(100);
                m.refused =
                    Some(("That shot had no ball data. Please check where the monitor stands and hit it again.".into(), late));
                (0..3).for_each(|_| app.update());
                let w = app.world_mut();
                let mut all =
                    w.query::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility, Option<&Text>, Option<&Press>)>();
                let seen: Vec<_> = all
                    .iter(w)
                    .filter(|a| a.2.get() && a.0.size.min_element() > 1.0 && (a.3.is_some() || a.4.is_some()))
                    .map(|(n, g, _, text, press)| {
                        let name = text.map_or_else(|| format!("{:?}", press.map(|p| p.tap)), |t| t.0.clone());
                        (Rect::from_center_size(g.translation, n.size), name)
                    })
                    .collect();
                let w = app.world().resource::<Monitor>();
                let word = super::hud::brief(&w.status);
                let far = super::hud::from_afar(w.status.state);
                let mine = |n: &str| n.starts_with("Ready") || n == word || n == far || n.starts_with("That shot");
                assert!(seen.iter().filter(|s| mine(&s.1)).count() == 1, "{state:?} {seen:?}");
                for a in seen.iter().filter(|s| mine(&s.1)) {
                    let hit = seen.iter().filter(|b| !mine(&b.1) && !a.0.intersect(b.0).is_empty());
                    bad.extend(hit.map(|b| format!("{size} {state:?} {view:?}: {:?} covers {:?}", a.1, b.1)));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
}

/// The flag goes past behind a golfer who waves: no tag on the golfer, the flag, a panel or another tag, and no jumps.
#[test]
fn tags_keep_clear_of_the_golfer() {
    let mut bad = vec![];
    for (x, y, scale) in
        [(1280, 800, 1.0), (1024, 768, 1.0), (2400, 1080, 2.6), (1080, 2460, 2.75), (1080, 1920, 2.6)].into_iter().filter(held)
    {
        let size = UVec2::new(x, y);
        let mut app = phone(size, scale, Insets::default());
        go(&mut app, Screen::Play);
        round(&mut app, 18, 1, false, Mode::Stroke);
        let s = size.as_vec2() / scale;
        let step = |app: &mut App, flag: Vec2, wave: f32, putting: bool| {
            let mut h = hud(Stage::Aim, s, putting, false);
            let body = if s.x < s.y {
                Rect::new(s.x * 0.06, s.y * 0.34, s.x * (0.46 + 0.02 * wave), s.y * 0.69)
            } else {
                Rect::new(s.x * 0.24 - s.y * 0.16 * wave, s.y * 0.27, s.x * 0.24 + s.y * 0.15, s.y * 0.9)
            };
            h.golfer = Some(body);
            h.flag = Some(flag);
            h.mark = (!putting).then_some((flag + Vec2::new(s.y * 0.04, s.y * 0.03), 231.0));
            h.best_line = None;
            let tall = if putting { 0.5 } else { 0.02 } * s.y;
            h.pole = Some(Rect::new(flag.x - tall * 0.27, flag.y + tall * 0.1, flag.x + tall * 0.27, flag.y + tall));
            let mut things: Vec<Rect> = h.golfer.into_iter().chain(h.pole).collect();
            app.insert_resource(h);
            app.update();
            let unit = app.world().resource::<Theme>().unit;
            things.iter_mut().for_each(|r| *r = Rect { min: r.min / unit, max: r.max / unit });
            let (tags, firm) = hud::tags(app.world_mut());
            things.extend(firm);
            (tags, things)
        };
        for at in 0..9 {
            // Upright the flag is beside the golfer.
            let across = if s.x < s.y { 0.54 + at as f32 * 0.04 } else { 0.20 + at as f32 * 0.083 };
            let flag = Vec2::new(s.x * across, s.y * 0.36);
            for putting in [false, true] {
                let flag = if putting { flag.with_y(s.y * 0.12) } else { flag };
                (0..25).for_each(|_| _ = step(&mut app, flag, 0.0, putting));
                let mut last: Option<Vec<Rect>> = None;
                for n in 0..40 {
                    let wave = (n as f32 * 0.12).sin().max(0.0);
                    let (tags, things) = step(&mut app, flag, wave, putting);
                    assert!(tags.len() == 1 || tags.len() == 2 && !putting);
                    last = last.filter(|l| l.len() == tags.len());
                    for (i, t) in tags.iter().enumerate() {
                        let hit = things.iter().chain(&tags[..i]).find(|o| {
                            let both = t.intersect(**o);
                            both.width() > 3.0 && both.height() > 3.0
                        });
                        bad.extend(hit.map(|o| format!("{size} flag at {flag}: {t:?} on {o:?}")));
                        let jump = last.as_ref().map_or(0.0, |l| l[i].center().distance(t.center()));
                        if jump > 40.0 {
                            bad.push(format!("{size} flag at {flag}: jumps {jump:.0}"));
                        }
                    }
                    last = Some(tags);
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} times\n{}", bad.len(), bad[..bad.len().min(12)].join("\n"));
}

/// Upright: how far the ball has flown stands between what turns it and the button, on nothing, with three digits too.
#[cfg(feature = "upright")]
#[test]
fn upright_the_distance_has_its_own_place() {
    let mut bad = vec![];
    for (size, scale, i) in UPRIGHT {
        for text in [1.0, 1.3, 1.6] {
            for (far, units) in [(196.0, Units::Yards), (320.0, Units::Yards), (238.0, Units::Metres)] {
                let mut app = phone(size, scale, Insets::new(i));
                app.world_mut().resource_mut::<Profile>().settings.text = text;
                app.world_mut().resource_mut::<Profile>().settings.units = units;
                go(&mut app, Screen::Play);
                round(&mut app, 18, 1, false, Mode::Stroke);
                let mut h = hud(Stage::Flight, size.as_vec2() / scale, false, false);
                (h.flown, h.twist, h.speech) = (far, Some((default(), 1.0)), None);
                (h.golfer, h.flag, h.mark, h.best_line, h.pole) = (None, None, None, None, None);
                app.insert_resource(h);
                (0..6).for_each(|_| app.update());
                let word = format!("{:.0} {}", units.distance(far), units.short());
                let w = app.world_mut();
                let mut all = w.query::<(
                    &ComputedNode,
                    &UiGlobalTransform,
                    &InheritedVisibility,
                    Option<&Text>,
                    Option<&BackgroundColor>,
                    Has<ImageNode>,
                    Has<BackgroundGradient>,
                )>();
                let seen: Vec<_> = all
                    .iter(w)
                    .filter(|x| x.2.get() && x.0.size.min_element() > 1.0)
                    .filter(|x| x.3.is_some_and(|t| !t.is_empty()) || x.4.is_some_and(|b| b.0.alpha() > 0.05) || x.5 || x.6)
                    .map(|x| (Rect::from_center_size(x.1.translation, x.0.size), x.3.map(|t| t.0.clone())))
                    .collect();
                let own = seen.iter().find(|s| s.1.as_ref() == Some(&word)).expect("the distance").0;
                // A little air on both sides, or it looks like one thing.
                let air = Rect { min: own.min - Vec2::X * 8.0 * scale, max: own.max + Vec2::X * 8.0 * scale };
                let hit = seen.iter().find(|s| s.1.as_ref() != Some(&word) && !s.0.intersect(air).is_empty());
                bad.extend(hit.map(|b| format!("{size} letters {text}: {word} at {own:?} on {b:?}")));
            }
        }
    }
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
}

/// Nobody talks over the golfer's face: not at address, not after a shot, not beside the card of the hole.
#[test]
fn words_leave_the_face_free() {
    let mut bad = vec![];
    let long = "It is uphill and into the wind, so take one more club than you think you need.";
    for (x, y, scale) in
        [(1280, 720, 1.0), (1920, 1080, 1.0), (1024, 768, 1.0), (3440, 1440, 1.0), (2460, 1080, 2.6), (1080, 1920, 1.0)]
    {
        let size = UVec2::new(x, y);
        let logical = size.as_vec2() / scale;
        let mut app = phone(size, scale, Insets { left: if scale > 1.0 { 100.0 } else { 0.0 }, ..default() });
        go(&mut app, Screen::Play);
        round(&mut app, 18, 1, false, Mode::Stroke);
        // Where heads are: the middle of the picture and of its height, right- and left-handed.
        let heads = [
            (Stage::Aim, false, 0.345),
            (Stage::Aim, false, 0.62),
            (Stage::Aim, true, 0.33),
            (Stage::Aim, true, 0.64),
            (Stage::Rest, false, 0.5),
            (Stage::HoleOver, false, 0.40),
        ];
        // Upright heads are lower and smaller, see `director::behind`.
        let tall = crate::director::upright(logical.x / logical.y);
        let highs = if tall { [0.33, 0.33, 0.36] } else { [0.15, 0.15, 0.23] };
        for (stage, putting, across) in heads {
            for (line, high) in ["Quiet, please.", long, long].into_iter().zip(highs) {
                let mut h = hud(stage, logical, putting, false);
                h.speech = Some(("Bruno".into(), line.into()));
                let head = Vec2::new(0.11, 0.15) * logical.y * if tall { 0.5 } else { 1.0 };
                let face = Rect::from_center_size(Vec2::new(across, high) * logical, head);
                h.face = Some(face);
                app.insert_resource(h);
                app.world_mut().write_message(crate::play::Moment::Rest {
                    outcome: fairwhirl_core::round::Outcome::Holed,
                    left: 0.0,
                    feeling: crate::play::Feeling::Thrilled,
                });
                (0..12).for_each(|_| app.update());
                let unit = app.world().resource::<Theme>().unit;
                let face = Rect { min: face.min / unit, max: face.max / unit };
                let words = hud::said(app.world_mut());
                // Upright the word comes first, then what is said.
                assert!(words[1].is_some() && (tall || words[0].is_some()), "{size} {stage:?}: nothing is said");
                for r in words.into_iter().flatten() {
                    let on = |o: Rect| !r.intersect(o).is_empty();
                    if on(face) || r.min.x < 0.0 || r.max.x > logical.x / unit {
                        bad.push(format!("{size} {stage:?} putt {putting} at {across} {high}: {r:?} on {face:?}"));
                    }
                }
                if let [Some(a), Some(b)] = words
                    && !a.intersect(b).is_empty()
                {
                    bad.push(format!("{size} {stage:?} at {across} {high}: {b:?} on the words {a:?}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} times\n{}", bad.len(), bad.join("\n"));
}

/// Who presses once more than needed to go on must not press something else: where the buttons for that are, there is
/// none at the ball. Upright the ball for curve and height is there, but not in the first moment.
#[test]
fn a_late_press_for_going_on_does_nothing_else() {
    let mut bad = vec![];
    for (size, scale) in [
        (UVec2::new(2460, 1080), 2.6),
        (UVec2::new(1280, 720), 1.0),
        (UVec2::new(1920, 1080), 1.0),
        (UVec2::new(1280, 960), 1.0),
        (UVec2::new(1080, 2460), 2.75),
        (UVec2::new(1080, 1920), 2.6),
    ] {
        for left in [false, true] {
            // A tall window has a layout of its own only in builds that can be held upright.
            if size.x < size.y && !crate::turn::OPEN {
                continue;
            }
            let mut app = phone(size, scale, default());
            app.world_mut().resource_mut::<Profile>().settings.left_handed = left;
            round(&mut app, 1, 1, false, Mode::Stroke);
            go(&mut app, Screen::Play);
            let mut at = |stage: Stage, putting: bool, fresh: bool| {
                app.insert_resource(Hud { drop: None, again: false, fresh, ..hud(stage, size.as_vec2(), putting, false) });
                (0..4).for_each(|_| app.update());
                let w = app.world_mut();
                let mut all = w.query::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility, &Press)>();
                let all = all.iter(w).filter(|x| x.2.get() && x.0.size.min_element() > 1.0);
                all.map(|x| (Rect::from_center_size(x.1.translation, x.0.size), x.3.tap)).collect::<Vec<_>>()
            };
            let ball: Vec<_> = [false, true].into_iter().flat_map(|putting| at(Stage::Aim, putting, true)).collect();
            assert!(ball.iter().any(|b| b.1 == Tap::Spin) == (size.x > size.y), "{size}");
            assert!(at(Stage::Aim, false, false).iter().any(|b| b.1 == Tap::Spin));
            for stage in [Stage::Flyover, Stage::Flight, Stage::Rest, Stage::Replay] {
                let on: Vec<_> =
                    at(stage, false, false).into_iter().filter(|b| matches!(b.1, Tap::Act(Act::Next | Act::Replay))).collect();
                assert!(!on.is_empty(), "{size} {stage:?}");
                for (r, tap) in on {
                    for b in ball.iter().filter(|b| r.intersect(b.0).size().min_element() > 1.0) {
                        bad.push(format!("{size} left {left}, {stage:?}: {tap:?} lies where {:?} comes", b.1));
                    }
                }
            }
        }
    }
    bad.dedup();
    assert!(bad.is_empty(), "{bad:#?}");
}

/// "Your longest" passes the big number of the flight and the notices, and stays readable.
#[test]
fn the_longest_drive_keeps_clear_of_numbers_and_notices() {
    let mut bad = vec![];
    for (x, y, scale) in [(1280, 720, 1.0), (1920, 1080, 1.0), (1920, 1200, 1.5), (3440, 1440, 1.0), (2400, 1080, 2.6)] {
        let size = UVec2::new(x, y);
        let logical = size.as_vec2() / scale;
        let mut app = phone(size, scale, Insets::default());
        go(&mut app, Screen::Play);
        round(&mut app, 18, 1, false, Mode::Stroke);
        for i in 0..2 {
            let title = format!("Notice {i}");
            app.world_mut().write_message(Toast { kind: ToastKind::Level, title, text: "You reached a new level.".into() });
        }
        let mut seen = 0;
        for stage in [Stage::Flight, Stage::Rest] {
            for n in 0..36 {
                let at = Vec2::new([0.03, 0.12, 0.3, 0.5, 0.56, 0.9][n / 6], [0.2, 0.3, 0.6, 0.8, 0.9, 1.0][n % 6]);
                let mut h = hud(stage, logical, false, false);
                (h.golfer, h.pole, h.flag, h.mark) = (None, None, None, None);
                h.best_line = Some((at * logical, 220.0, Some(187.0)));
                app.insert_resource(h);
                (0..12).for_each(|_| app.update());
                let (tags, firm) = hud::tags(app.world_mut());
                seen += tags.len();
                for t in &tags {
                    let over = firm.iter().map(|f| t.intersect(*f)).find(|r| r.width() > 1.0 && r.height() > 1.0);
                    bad.extend(over.map(|r| format!("{size} {stage:?} at {at}: {t:?} hidden by {:?}", r.size())));
                }
            }
        }
        assert!(seen > 30, "{size}: only seen {seen} times");
    }
    assert!(bad.is_empty(), "{} times\n{}", bad.len(), bad[..bad.len().min(12)].join("\n"));
}

/// The numbers of the last shot leave the tags in the world readable, wherever those are.
#[test]
fn tags_and_numbers_do_not_share_a_place() {
    let mut bad = vec![];
    for (x, y, scale) in [(1280, 720, 1.0), (1920, 1080, 1.0), (1920, 1200, 1.5), (3440, 1440, 1.0), (2400, 1080, 2.6)] {
        let size = UVec2::new(x, y);
        let logical = size.as_vec2() / scale;
        let mut app = phone(size, scale, Insets::default());
        go(&mut app, Screen::Play);
        round(&mut app, 18, 1, true, Mode::Stroke);
        let mut m = app.world_mut().resource_mut::<Monitor>();
        (m.kind, m.armed, m.status.state) = (SensorKind::R10, true, fairwhirl_sensors::State::Ready);
        let flags = [(0.5, 0.05), (0.48, 0.28), (0.3, 0.33), (0.7, 0.36), (0.5, 0.5)];
        for ((fx, fy), view) in flags.into_iter().flat_map(|f| [(f, SensorView::Behind), (f, SensorView::Eyes)]) {
            sees(&mut app, view);
            for (mx, my) in [(0.0, 0.0), (0.02, 0.1), (0.05, 0.2)] {
                let mut h = hud(Stage::Aim, logical, false, true);
                h.strokes = 3;
                let flag = Vec2::new(fx, fy);
                h.flag = Some(flag * logical);
                let there = view == SensorView::Behind;
                h.golfer = there
                    .then_some(Rect::new(0.32, 0.38, 0.47, 0.95))
                    .map(|r| Rect { min: r.min * logical, max: r.max * logical });
                h.pole = Some(Rect::from_center_size((flag + Vec2::new(0.0, 0.01)) * logical, Vec2::splat(logical.y * 0.02)));
                h.mark = Some(((flag + Vec2::new(mx, my)) * logical, 50.0));
                h.best_line = None;
                app.insert_resource(h);
                (0..40).for_each(|_| app.update());
                let w = app.world_mut();
                let mut all = w.query::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility, &Text)>();
                let seen: Vec<_> = all
                    .iter(w)
                    .filter(|a| a.2.get() && a.0.size.min_element() > 1.0 && !a.3.is_empty())
                    .map(|(n, g, _, text)| (Rect::from_center_size(g.translation, n.size), text.0.clone()))
                    .collect();
                for s in [" up", "estimated", "Carry"] {
                    assert!(seen.iter().any(|x| x.1.contains(s)), "{s} is missing in {seen:?}");
                }
                for (i, a) in seen.iter().enumerate() {
                    for b in seen[..i].iter().filter(|b| !a.0.intersect(b.0).is_empty()) {
                        bad.push(format!("{size} {view:?} flag {flag}: {:?} on {:?}, {}", a.1, b.1, a.0.intersect(b.0).size()));
                    }
                }
                // The wind shows an arrow, which has no words.
                let mut arrows = w.query_filtered::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<hud::Turn>>();
                let mut panels = w.query_filtered::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<hud::Firm>>();
                for (n, g, _) in arrows.iter(w).filter(|a| a.2.get()) {
                    let arrow = Rect::from_center_size(g.translation, n.size);
                    let over =
                        panels.iter(w).filter(|a| a.2.get()).map(|(n, g, _)| Rect::from_center_size(g.translation, n.size));
                    for r in over.filter(|r| !r.intersect(arrow).is_empty() && !(r.contains(arrow.min) && r.contains(arrow.max)))
                    {
                        bad.push(format!("{size}: {r:?} on the wind at {arrow:?}"));
                    }
                }
            }
        }
        // After the shot: the numbers and the buttons beside them.
        app.insert_resource(hud(Stage::Rest, logical, false, true));
        (0..4).for_each(|_| app.update());
        let w = app.world_mut();
        let mut all = w.query::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility, Option<&Text>, Option<&Press>)>();
        let seen: Vec<_> = all.iter(w).filter(|a| a.2.get() && a.0.size.min_element() > 1.0).collect();
        let area = |n: &ComputedNode, g: &UiGlobalTransform| Rect::from_center_size(g.translation, n.size);
        for (n, g, _, _, press) in seen.iter().filter(|a| a.4.is_some()) {
            let button = area(n, g);
            for (n, g, _, text, _) in seen.iter().filter(|a| a.3.is_some_and(|t| !t.is_empty())) {
                let text_area = area(n, g);
                if !button.intersect(text_area).is_empty() && !(button.contains(text_area.min) && button.contains(text_area.max))
                {
                    bad.push(format!("{size}: {:?} covers {:?}", press.map(|p| p.tap), text.map(|t| &t.0)));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn a_name_can_be_typed_and_kept_above_the_keyboard_of_a_phone() {
    // What two phones say while their own keyboard is open.
    for (x, y, scale, insets) in [(2460, 1080, 2.75, [121.0, 0.0, 130.0, 639.0]), (1600, 720, 2.0, [60.0, 0.0, 96.0, 430.0])] {
        for text in [1.0, 1.6] {
            let size = UVec2::new(x, y);
            let mut app = phone(size, scale, Insets::new(insets));
            go(&mut app, Screen::Title);
            app.update();
            let mut me = app.world_mut().resource_mut::<Profile>();
            (me.name, me.settings.text) = (String::new(), text);
            go(&mut app, Screen::Name);
            let mut bad = vec![];
            outside(&mut app, size, "name", &mut bad);
            assert!(bad.is_empty() || text > 1.0 && y < 1000, "{}", bad.join("\n"));
            let w = app.world_mut();
            let mut all = w.query::<(&Press, &InheritedVisibility)>();
            for tap in [Tap::SaveName, Tap::BeGuest, Tap::Back] {
                assert!(all.iter(w).any(|(p, seen)| p.tap == tap && seen.get()), "{size}: {tap:?} is missing");
            }
            assert!(!all.iter(w).any(|(p, _)| matches!(p.tap, Tap::Letter(_))), "{size}: two keyboards");
        }
    }
}

/// Things on the display that lie on each other.
fn clash(app: &mut App) -> Vec<String> {
    let w = app.world_mut();
    let mut all = w.query_filtered::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<hud::Firm>>();
    let all: Vec<_> = all.iter(w).filter(|a| a.2.get() && a.0.size.min_element() > 1.0).collect();
    let all: Vec<_> = all.into_iter().map(|(n, g, _)| Rect::from_center_size(g.translation, n.size)).collect();
    let mut out = vec![];
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            let on = a.intersect(*b);
            // One within the other belongs to it.
            let own = |r: &Rect| (on.size() - r.size()).abs().max_element() < 2.0;
            if on.size().min_element() > 3.0 && !own(a) && !own(b) {
                out.push(format!("{a:?} on {b:?}"));
            }
        }
    }
    out
}

/// First person: the ball leaves through the middle of the picture, flies there and lies there. Nothing stands over it.
#[test]
fn the_middle_is_free_for_a_real_ball() {
    let mut bad = vec![];
    for (x, y, scale) in [
        (1280, 720, 1.0),
        (1280, 800, 1.0),
        (1920, 1080, 1.0),
        (3440, 1440, 1.0),
        (2400, 1080, 2.6),
        (2460, 1080, 2.6),
        (1080, 2460, 2.75),
        (1080, 1920, 2.6),
        (1600, 2560, 2.0),
    ]
    .into_iter()
    .filter(held)
    {
        for (text, line) in [
            (1.0, 0.0),
            (1.3, 0.0),
            (1.0, -0.20),
            (1.0, -0.12),
            (1.0, -0.04),
            (1.0, 0.04),
            (1.0, 0.10),
            (1.0, 0.14),
            (1.0, 0.20),
            (1.3, -0.12),
            (1.3, 0.14),
            (1.3, 0.20),
        ] {
            if line != 0.0 && x < y {
                continue;
            }
            let size = UVec2::new(x, y);
            let logical = size.as_vec2() / scale;
            let mut app = phone(size, scale, Insets::default());
            app.world_mut().resource_mut::<Profile>().settings.text = text;
            app.world_mut().resource_mut::<Profile>().settings.line = line;
            go(&mut app, Screen::Play);
            round(&mut app, 18, 1, true, Mode::Stroke);
            sees(&mut app, SensorView::Eyes);
            let mut m = app.world_mut().resource_mut::<Monitor>();
            (m.kind, m.armed, m.status.state) = (SensorKind::R10, true, fairwhirl_sensors::State::Ready);
            for stage in [Stage::Aim, Stage::Flight, Stage::Rest] {
                for club in [Club::Driver, Club::Pitching, Club::Putter] {
                    let mut h = hud(stage, logical, club == Club::Putter, true);
                    (h.club, h.golfer, h.flag, h.mark, h.best_line, h.pole) = (Some(club), None, None, None, None, None);
                    // The line is only moved for real balls, putts too.
                    h.by_club = x < y || line != 0.0;
                    app.insert_resource(h);
                    (0..6).for_each(|_| app.update());
                    let middle = Rect::new((0.45 + line) * x as f32, 0.40 * y as f32, (0.55 + line) * x as f32, y as f32);
                    // At rest the ball is in the middle, and the ground below it says little.
                    let middle =
                        if stage == Stage::Rest { Rect { max: middle.max.with_y(0.60 * y as f32), ..middle } } else { middle };
                    // Upright the numbers stand below the way of the ball, and it flies away upwards.
                    let low = match stage {
                        // With the button for a drop, on 16:9.
                        Stage::Aim if x * 16 == y * 9 => 0.62,
                        Stage::Aim => 0.70,
                        Stage::Flight => 0.85,
                        _ => 0.56,
                    };
                    let middle = if x < y { Rect { max: middle.max.with_y(low * y as f32), ..middle } } else { middle };
                    let w = app.world_mut();
                    let mut all =
                        w.query::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility, Option<&Text>, Has<hud::Firm>)>();
                    for (n, g, _, text, _) in all.iter(w).filter(|a| a.2.get() && (a.4 || a.3.is_some_and(|t| !t.is_empty()))) {
                        let r = Rect::from_center_size(g.translation, n.size);
                        // Whole rows are as wide as the picture and empty.
                        let over = r.intersect(middle);
                        // The flag may stand up to the upper edge while the player aims.
                        let pole = Rect::new((0.475 + line) * x as f32, 0.0, (0.525 + line) * x as f32, y as f32);
                        let over = if over.is_empty() && stage == Stage::Aim && x > y { r.intersect(pole) } else { over };
                        if !over.is_empty() && n.size.min_element() > 1.0 && n.size.x < 0.95 * x as f32 {
                            bad.push(format!("{size} line {line} text {text:?} {stage:?} {club:?}: {:?} {:?}", over.size(), r));
                        }
                    }
                    if x > y {
                        // Without the meter of somebody who swings on the screen.
                        app.world_mut().resource_mut::<Hud>().by_club = true;
                        (0..3).for_each(|_| app.update());
                        bad.extend(clash(&mut app).into_iter().map(|c| format!("{size} line {line} {stage:?} {club:?}: {c}")));
                    }
                }
            }
            if x > y {
                // The list of the range is there as well.
                round(&mut app, 1, 1, true, Mode::Range);
                sees(&mut app, SensorView::Eyes);
                app.world_mut().resource_mut::<Round>().shots = (0..9).map(|i| struck(Club::Hybrid4, i)).collect();
                for (stage, fitting) in [(Stage::Aim, None), (Stage::Rest, None), (Stage::Aim, Some(0))] {
                    app.world_mut().resource_mut::<Round>().fitting = fitting;
                    let mut h = hud(stage, logical, false, true);
                    (h.club, h.golfer, h.flag, h.mark, h.best_line, h.pole) = (Some(Club::Hybrid4), None, None, None, None, None);
                    h.by_club = true;
                    app.insert_resource(h);
                    (0..6).for_each(|_| app.update());
                    bad.extend(clash(&mut app).into_iter().map(|c| format!("{size} line {line} {stage:?} on the range: {c}")));
                }
                for (sport, stage) in
                    Sport::GAMES.into_iter().chain(Sport::DRILLS).flat_map(|s| [(s, Stage::Aim), (s, Stage::Rest)])
                {
                    contest(&mut app, sport, 4, true);
                    sees(&mut app, SensorView::Eyes);
                    let mut h =
                        Hud { left: (sport == Sport::Boats).then_some(188.0), helped: true, ..hud(stage, logical, false, true) };
                    (h.club, h.golfer, h.flag, h.mark, h.best_line, h.pole) = (Some(Club::Hybrid4), None, None, None, None, None);
                    h.by_club = true;
                    if sport == Sport::Boats {
                        h.tip = None;
                    }
                    app.insert_resource(h);
                    (0..6).for_each(|_| app.update());
                    bad.extend(clash(&mut app).into_iter().map(|c| format!("{size} line {line} {stage:?} {sport:?}: {c}")));
                }
                if line == 0.0 {
                    // And with a golfer on the screen, who speaks beside it.
                    round(&mut app, 1, 1, false, Mode::Range);
                    let mut r = app.world_mut().resource_mut::<Round>();
                    r.shots = (0..9).map(|i| struck(Club::Hybrid4, i)).collect();
                    app.world_mut().resource_mut::<Profile>().flags = [vec![Some(98.7); 7], vec![Some(98.7); 7]];
                    let mut h = hud(Stage::Aim, logical, false, false);
                    (h.flag, h.mark, h.best_line, h.pole) = (None, None, None, None);
                    app.insert_resource(h);
                    (0..6).for_each(|_| app.update());
                    bad.extend(
                        clash(&mut app).into_iter().map(|c| format!("{size} line {line} text {text} the golfer's range: {c}")),
                    );
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
}

/// What a ball of a game was worth does not stand on the score.
#[test]
fn the_word_in_a_game_is_not_on_the_score() {
    let mut bad = vec![];
    for (x, y, scale) in [(1280, 720, 1.0), (2460, 1080, 2.6), (1024, 768, 1.0), (1080, 2460, 2.75), (1080, 1920, 2.6)] {
        let size = UVec2::new(x, y);
        // A tall window has a layout of its own only in builds that can be held upright.
        if x < y && !crate::turn::OPEN {
            continue;
        }
        for (sport, players) in Sport::GAMES.into_iter().chain(Sport::DRILLS).flat_map(|s| [(s, 1), (s, 4)]) {
            let mut app = phone(size, scale, default());
            go(&mut app, Screen::Play);
            contest(&mut app, sport, players, false);
            let left = (sport == Sport::Boats).then_some(88.0);
            let speech = None;
            app.insert_resource(Hud { left, speech, ..hud(Stage::Rest, size.as_vec2() / scale, false, false) });
            let feeling = crate::play::Feeling::Calm;
            app.world_mut().write_message(crate::play::Moment::Rest { outcome: Outcome::InPlay, left: 9.0, feeling });
            (0..12).for_each(|_| app.update());
            let word = hud::said(app.world_mut())[1].expect("a word");
            let firm = hud::tags(app.world_mut()).1;
            bad.extend(
                firm.iter()
                    .filter(|f| !f.intersect(word).is_empty())
                    .map(|f| format!("{size} {sport:?} {players}: {word:?} on {f:?}")),
            );
        }
    }
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
}

/// What became of one real ball is not written over the flight of the next.
#[test]
fn a_word_about_a_ball_ends_with_the_next_one() {
    use crate::play::Moment;
    let mut app = phone(UVec2::new(1920, 1080), 1.0, default());
    go(&mut app, Screen::Play);
    round(&mut app, 18, 1, true, Mode::Stroke);
    sees(&mut app, SensorView::Eyes);
    app.insert_resource(hud(Stage::Rest, Vec2::new(1920.0, 1080.0), false, true));
    (0..4).for_each(|_| app.update());
    let said = |app: &mut App| {
        (0..3).for_each(|_| app.update());
        let w = app.world_mut();
        w.query::<&Text>().iter(w).any(|t| t.0 == "In the water")
    };
    let feeling = crate::play::Feeling::Cross;
    app.world_mut().write_message(Moment::Rest { outcome: Outcome::Water, left: 50.0, feeling });
    assert!(said(&mut app));
    let (club, contact, lie) = (Club::Iron7, fairwhirl_core::swing::Contact::Good, Surface::Fairway);
    app.world_mut().write_message(Moment::Strike { club, contact, lie, speed: 50.0, at: Vec3::ZERO });
    assert!(!said(&mut app));
}

/// Upright the list of the range is close to what is said, to the word after a shot, the monitor and its numbers.
#[cfg(feature = "upright")]
#[test]
fn upright_nothing_lies_on_the_list_of_the_range() {
    let mut bad = vec![];
    let shows = |app: &mut App, word: &str| {
        let w = app.world_mut();
        w.query::<(&Text, &InheritedVisibility, &ComputedNode)>().iter(w).any(|t| {
            (t.0.0 == word || t.0.0 == format!("{word}, hit when you like")) && t.1.get() && t.2.size.min_element() > 1.0
        })
    };
    for ((size, scale, i), letters) in UPRIGHT.into_iter().flat_map(|s| [(s, 1.0), (s, 1.3)]) {
        let mut app = phone(size, scale, Insets::new(i));
        app.world_mut().resource_mut::<Profile>().settings.text = letters;
        app.world_mut().resource_mut::<Profile>().flags = [vec![Some(98.7); 7], vec![Some(98.7); 7]];
        go(&mut app, Screen::Play);
        for (sensor, view) in [(false, SensorView::Behind), (true, SensorView::Behind), (true, SensorView::Eyes)] {
            let mut m = app.world_mut().resource_mut::<Monitor>();
            (m.kind, m.armed) = (if sensor { SensorKind::Simulated } else { SensorKind::Off }, true);
            m.status.state = fairwhirl_sensors::State::Ready;
            round(&mut app, 1, 1, sensor, Mode::Range);
            sees(&mut app, view);
            app.world_mut().resource_mut::<Round>().shots = (0..9).map(|i| struck(Club::Hybrid4, i)).collect();
            let units = app.world().resource::<Profile>().settings.units;
            // The flags, a painted ring and a painted fairway.
            let targets = [Target::default(), Target::ring(280, units), Target::lane(60, units)];
            let states = [(Stage::Aim, false), (Stage::Aim, true), (Stage::Rest, false), (Stage::Rest, true)];
            for (target, (stage, speaks)) in targets.into_iter().flat_map(|t| states.map(|s| (t, s))) {
                let mut r = app.world_mut().resource_mut::<Round>();
                r.near = Some(123.4);
                r.shots.iter_mut().for_each(|s| s.aimed = Some((target, true)));
                let mut h = hud(stage, size.as_vec2() / scale, false, sensor);
                (h.club, h.flag, h.mark, h.best_line, h.pole) = (Some(Club::Hybrid4), None, None, None, None);
                h.speech = h.speech.filter(|_| speaks);
                (h.hole_name, h.target) = ("Practice Range".into(), target);
                app.insert_resource(h);
                (0..6).for_each(|_| app.update());
                let at = format!(
                    "{size}, letters {letters}, monitor {sensor}, {view:?}, {target:?}, {stage:?}, somebody speaks {speaks}"
                );
                bad.extend(clash(&mut app).into_iter().map(|c| format!("{at}: {c}")));
                let list = if sensor { stage == Stage::Aim } else { !speaks };
                assert_eq!(shows(&mut app, "Club"), list, "{at}: the list");
                assert_eq!(shows(&mut app, "Ready"), sensor, "{at}: the monitor");
            }
        }
        // From above, with the buttons that put ball and flag, and the green to practise on.
        for (sensor, view) in [(false, SensorView::Behind), (true, SensorView::Behind), (true, SensorView::Eyes)] {
            let kind = if sensor { SensorKind::Simulated } else { SensorKind::Off };
            app.world_mut().resource_mut::<Monitor>().kind = kind;
            round(&mut app, 1, 1, sensor, Mode::Range);
            sees(&mut app, view);
            app.world_mut().resource_mut::<Round>().put = Put { ball: Some(DVec2::ONE), flag: Some(DVec2::ZERO), ..default() };
            for (above, putting) in [(true, false), (true, true), (false, true)] {
                let mut h = hud(Stage::Aim, size.as_vec2() / scale, putting, sensor);
                (h.flag, h.mark, h.best_line, h.pole, h.speech) = (None, None, None, None, None);
                (h.puts, h.above, h.lie) = (true, above, if putting { Surface::Green } else { Surface::Rough });
                app.insert_resource(h);
                (0..6).for_each(|_| app.update());
                let at = format!("{size}, letters {letters}, monitor {sensor}, {view:?}, above {above}, putting {putting}");
                bad.extend(clash(&mut app).into_iter().map(|c| format!("{at}: {c}")));
                assert_eq!(shows(&mut app, "Ball\nhere"), above, "{at}: the button for the ball");
                assert_eq!(shows(&mut app, "Flag\nhere"), above, "{at}: the button for the flag");
            }
        }
        // The word after a good shot, and then the list.
        round(&mut app, 1, 1, false, Mode::Range);
        app.world_mut().resource_mut::<Monitor>().kind = SensorKind::Off;
        app.world_mut().resource_mut::<Round>().shots = vec![struck(Club::Hybrid4, 0)];
        app.insert_resource(Hud { speech: None, ..hud(Stage::Rest, size.as_vec2() / scale, false, false) });
        (0..6).for_each(|_| app.update());
        assert!(shows(&mut app, "Club"));
        let feeling = crate::play::Feeling::Thrilled;
        app.world_mut().write_message(crate::play::Moment::Rest { outcome: Outcome::InPlay, left: 50.0, feeling });
        (0..3).for_each(|_| app.update());
        assert!(shows(&mut app, "What a shot!") && !shows(&mut app, "Club"));
    }
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
}

/// Upright nothing lies on each other in a game of the range, and under rules of one's own: not the word about a ball,
/// not whoever speaks, and the clock is there once.
#[cfg(feature = "upright")]
#[test]
fn upright_games_and_own_rules_have_room_for_everything() {
    use fairwhirl_core::house::{Again, House, Turns};
    let mut bad = vec![];
    // How many clocks there are, and words that lie on one.
    let clocks = |app: &mut App| {
        let w = app.world_mut();
        let mut all = w.query::<(&Text, &InheritedVisibility, &ComputedNode, &UiGlobalTransform)>();
        let all = all.iter(w).filter(|t| t.1.get() && t.2.size.min_element() > 1.0 && !t.0.0.is_empty());
        let all = all.map(|t| (t.0.0.clone(), Rect::from_center_size(t.3.translation, t.2.size)));
        let (clocks, rest): (Vec<_>, Vec<_>) = all.partition(|t| t.0 == "88 s");
        let on = rest.into_iter().filter(|t| clocks.iter().any(|c| !c.1.intersect(t.1).is_empty())).map(|t| t.0);
        (clocks.len(), on.collect::<Vec<_>>())
    };
    let games = Sport::GAMES.into_iter().chain(Sport::DRILLS).map(Some).chain([None]);
    let all: Vec<_> = games.flat_map(|g| [(g, 1), (g, 4)]).collect();
    for ((size, scale, i), letters) in UPRIGHT.into_iter().flat_map(|s| [(s, 1.0), (s, 1.3)]) {
        let mut app = phone(size, scale, Insets::new(i));
        app.world_mut().resource_mut::<Profile>().settings.text = letters;
        go(&mut app, Screen::Play);
        for (sensor, view) in [(false, SensorView::Behind), (true, SensorView::Behind), (true, SensorView::Eyes)] {
            let mut m = app.world_mut().resource_mut::<Monitor>();
            (m.kind, m.armed) = (if sensor { SensorKind::Simulated } else { SensorKind::Off }, true);
            m.status.state = fairwhirl_sensors::State::Ready;
            for &(sport, players) in &all {
                match sport {
                    Some(sport) => contest(&mut app, sport, players, sensor),
                    None => round(&mut app, 18, players, sensor, Mode::Stroke),
                }
                sees(&mut app, view);
                let house = House { again: Again::Everybody, clock: 90, turns: Turns::Honour, ..default() };
                app.world_mut().resource_mut::<Round>().plan.house = house;
                for (stage, speaks) in [(Stage::Aim, false), (Stage::Aim, true), (Stage::Rest, false), (Stage::Rest, true)] {
                    let mut h = hud(stage, size.as_vec2() / scale, false, sensor);
                    (h.club, h.flag, h.mark, h.best_line, h.pole) = (Some(Club::Hybrid4), None, None, None, None);
                    h.speech = h.speech.filter(|_| speaks);
                    (h.helped, h.lets) = (sport.is_some() && sensor, sport.is_none() && players > 1 && stage == Stage::Aim);
                    // A mulligan is not for a game, and only there the clock stands in view beside a ball that lies still.
                    (h.drop, h.again) = (None, sport.is_none());
                    let runs = sport.map_or(stage == Stage::Aim, |s| s == Sport::Boats);
                    h.left = runs.then_some(88.0);
                    let clock = h.left.is_some() as usize;
                    app.insert_resource(h);
                    (0..6).for_each(|_| app.update());
                    let at = format!(
                        "{size}, letters {letters}, {sport:?}, {players} players, monitor {sensor}, {view:?}, {stage:?}, \
                         somebody speaks {speaks}"
                    );
                    bad.extend(clash(&mut app).into_iter().map(|c| format!("{at}: {c}")));
                    let (n, on) = clocks(&mut app);
                    if n != clock || !on.is_empty() {
                        bad.push(format!("{at}: {n} clocks, {on:?} on one"));
                    }
                    if stage != Stage::Rest || speaks {
                        continue;
                    }
                    let feeling = crate::play::Feeling::Cross;
                    app.world_mut().write_message(Moment::Rest { outcome: Outcome::Water, left: 9.0, feeling });
                    (0..12).for_each(|_| app.update());
                    let word = hud::said(app.world_mut())[1].expect("a word");
                    let firm = hud::tags(app.world_mut()).1;
                    let on = firm.iter().filter(|f| !f.intersect(word).is_empty());
                    bad.extend(on.map(|f| format!("{at}: the word {word:?} on {f:?}")));
                    // It is over before the next one.
                    (0..30).for_each(|_| app.update());
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
}

/// A hole at that stage, for what asks the game itself.
fn game(app: &mut App, stage: Stage) {
    let book = app.world().resource::<Book>();
    let map = Arc::new(fairwhirl_content::HoleMap::new(&book.courses[0].holes[0], 3, 0));
    let bag = fairwhirl_content::bot::Bag::new(book.golfers[0].skill(1));
    let mut g = Game::new(map, vec![bag], &[Tees::Back], default(), fairwhirl_core::Rng::new(3));
    (g.stage, g.clock) = (stage, 2.0);
    app.insert_resource(g);
}

/// The notices in sight.
fn notices(app: &mut App) -> Vec<Rect> {
    let w = app.world_mut();
    let mut all = w.query_filtered::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<Note>>();
    let all = all.iter(w).filter(|n| n.2.get() && !n.0.is_empty());
    all.map(|(n, g, _)| Rect::from_center_size(g.translation, n.size)).collect()
}

/// Upright nothing lies on each other with eight people, in teams, in a match and in the cup: not whoever speaks, and
/// no notice.
#[cfg(feature = "upright")]
#[test]
fn upright_eight_and_a_notice_have_room() {
    use crate::play::{cup, rival::Duel};
    use fairwhirl_core::group::{Count, Friends, MOST, Team};
    let (mut bad, mut seen) = (vec![], [0; 2]);
    let long = |i: u8| Team { name: "WWWWWWWWWWWW".into(), colour: i };
    let of = |count, sides| Friends { count, sides, teams: (0..4).map(long).collect(), small: true, stake: 5 };
    for ((size, scale, i), letters) in UPRIGHT.into_iter().flat_map(|s| [(s, 1.0), (s, 1.3)]) {
        let mut app = phone(size, scale, Insets::new(i));
        app.world_mut().resource_mut::<Profile>().settings.text = letters;
        app.world_mut().resource_scope(|w, mut me: Mut<Profile>| cup::made_up(&mut me, w.resource::<Book>(), 3, 26, -1));
        game(&mut app, Stage::Aim);
        go(&mut app, Screen::Play);
        for (what, n, friends) in [
            ("skins", MOST, of(Count::Skins, 0)),
            ("two teams", MOST, of(Count::Points, 2)),
            ("four teams", MOST, of(Count::Skins, 4)),
            ("a match", 2, Friends::default()),
            ("the cup", 1, Friends::default()),
        ] {
            round(&mut app, 18, n, false, Mode::Stroke);
            let mut r = app.world_mut().resource_mut::<Round>();
            r.plan.friends = friends.clone();
            r.plan.duel = what == "a match";
            r.plan.cup = (what == "the cup").then_some(cup::Leg { seed: 3, from: 0 });
            for (i, p) in r.players.iter_mut().enumerate() {
                p.team = (friends.sides > 0).then(|| (i % friends.sides as usize) as u8);
                p.tries = (0..18).map(|h| (h, 188.0 + i as f64)).collect();
                p.card.holes.iter_mut().skip(i).step_by(n).for_each(|h| h.score -= 1);
            }
            let (me, r) = (app.world().resource::<Profile>(), app.world().resource::<Round>());
            let (tally, stand) = (r.tally(), cup::stand(me, r, None));
            for (stage, speaks) in
                [Stage::Aim, Stage::Flight, Stage::Rest, Stage::HoleOver].into_iter().flat_map(|s| [(s, false), (s, true)])
            {
                app.world_mut().resource_mut::<Game>().stage = stage;
                let mut h = hud(stage, size.as_vec2() / scale, false, false);
                (h.flag, h.mark, h.best_line, h.pole) = (None, None, None, None);
                h.speech = h.speech.filter(|_| speaks);
                (h.tally, h.small) = (tally.clone(), tally.is_some().then(|| "Nearest: Theodore, 12 ft 6 in".into()));
                h.cup = stand.clone().filter(|_| what == "the cup");
                h.duel = (what == "a match").then_some(Duel { up: -3, left: 12, over: false, extra: 0 });
                app.insert_resource(h);
                let over = stage == Stage::HoleOver;
                let kind = if over { ToastKind::Level } else { ToastKind::Note };
                app.world_mut().resource_mut::<Waiting>().0 =
                    vec![Toast { kind, title: "Nearest so far".into(), text: "Theodore, 12 ft 6 in".into() }];
                (0..12).for_each(|_| app.update());
                let at = format!("{size}, letters {letters}, {what}, {stage:?}, somebody speaks {speaks}");
                bad.extend(clash(&mut app).into_iter().map(|c| format!("{at}: {c}")));
                let notes = notices(&mut app);
                let k = app.world().resource::<Theme>().unit * scale;
                let words = hud::said(app.world_mut())[0].map(|r| Rect { min: r.min * k, max: r.max * k });
                assert!(words.is_some() == speaks || stage == Stage::Flight, "{at}");
                bad.extend(
                    notes
                        .iter()
                        .filter(|n| words.is_some_and(|w| !w.intersect(**n).is_empty()))
                        .map(|n| format!("{at}: the notice {n:?} on what is said {words:?}")),
                );
                seen[over as usize] += notes.len();
            }
        }
    }
    assert!(bad.is_empty(), "{} places\n{}", bad.len(), bad.join("\n"));
    assert!(seen[0] > 100 && seen[1] > 30, "notices seen: {seen:?}");
}

/// The banner of the cup is there first, then what else there is to tell.
#[test]
fn notices_wait_for_the_banner_of_the_cup() {
    for (x, y, scale) in [(924, 416, 1.0), (1280, 720, 1.0), (1080, 2460, 2.75)].into_iter().filter(held) {
        let size = UVec2::new(x, y);
        let mut app = phone(size, scale, default());
        app.init_resource::<party::Party>();
        game(&mut app, Stage::HoleOver);
        go(&mut app, Screen::Play);
        round(&mut app, 9, 1, false, Mode::Stroke);
        app.insert_resource(hud(Stage::HoleOver, size.as_vec2() / scale, false, false));
        let c = Cheer { who: None, lines: vec![crate::play::cup::banner(-11)], late: true };
        app.world_mut().resource_mut::<party::Party>().show = Some(c);
        for (kind, title) in [(ToastKind::Level, "Level 20"), (ToastKind::Award, "Trophy Shelf")] {
            app.world_mut().write_message(Toast { kind, title: title.into(), text: "Bronze".into() });
        }
        for _ in 0..60 {
            app.update();
            assert!(notices(&mut app).is_empty(), "{size}: a notice beside the banner");
        }
        let tall = app.world().resource::<Theme>().tall;
        assert_eq!(hud::said(app.world_mut())[0].is_some(), !tall, "{size}: what is said, and the banner");
        app.world_mut().resource_mut::<party::Party>().end();
        app.world_mut().resource_mut::<Hud>().speech = None;
        (0..12).for_each(|_| app.update());
        assert!(!notices(&mut app).is_empty(), "{size}: the notices are lost");
    }
}

/// The card of a hole never lies on what is said, wherever the golfer's face is, even behind the card.
#[test]
fn the_card_of_a_hole_is_beside_what_is_said() {
    let mut bad = vec![];
    for (x, y) in [(924, 416), (1280, 720), (1920, 1080)] {
        let size = Vec2::new(x as f32, y as f32);
        for at in [None, Some((0.8, 0.1)), Some((0.95, 0.2)), Some((0.5, 0.1)), Some((0.55, 0.4)), Some((0.2, 0.1))] {
            let mut app = phone(UVec2::new(x, y), 1.0, default());
            game(&mut app, Stage::HoleOver);
            go(&mut app, Screen::Play);
            round(&mut app, 9, 1, false, Mode::Stroke);
            let face = at.map(|(a, b)| Rect::from_center_size(size * Vec2::new(a, b), Vec2::splat(size.y * 0.12)));
            app.insert_resource(Hud { face, ..hud(Stage::HoleOver, size, false, false) });
            (0..60).for_each(|_| app.update());
            let said = hud::said(app.world_mut())[0].expect("somebody speaks");
            let w = app.world_mut();
            let mut all = w.query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Solid>>();
            let place = |(n, g): (&ComputedNode, &UiGlobalTransform)| {
                Rect::from_center_size(g.translation * n.inverse_scale_factor, n.size * n.inverse_scale_factor)
            };
            let cards: Vec<_> = all.iter(w).filter(|c| !c.0.is_empty()).map(place).collect();
            assert!(!cards.is_empty(), "{size}: no card");
            if cards.iter().any(|c| c.intersect(said).size().min_element() > 1.0) || said.min.x < 0.0 {
                bad.push(format!("{size}, face at {at:?}: {said:?} and {cards:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} places:\n{}", bad.len(), bad.join("\n"));
}

/// Upright the name of who has won is there in full, however long.
#[cfg(feature = "upright")]
#[test]
fn upright_the_headline_of_the_results_is_whole() {
    use fairwhirl_core::group::{Count, Friends, MOST, Team};
    for ((size, scale, i), letters) in UPRIGHT.into_iter().flat_map(|s| [(s, 1.0), (s, 1.3)]) {
        let mut app = phone(size, scale, Insets::new(i));
        app.world_mut().resource_mut::<Profile>().settings.text = letters;
        for name in ["Long Shots", "WWWWWWWWWWWW"] {
            round(&mut app, 18, MOST, false, Mode::Stroke);
            let mut r = app.world_mut().resource_mut::<Round>();
            let teams = (0..4).map(|i| Team { name: name.into(), colour: i }).collect();
            r.plan.friends = Friends { count: Count::Skins, sides: 2, teams, small: true, stake: 5 };
            for (i, p) in r.players.iter_mut().enumerate() {
                p.team = Some((i % 2) as u8);
                p.card.holes[0].score -= (i == 0) as u32;
            }
            go(&mut app, Screen::Results);
            (0..4).for_each(|_| app.update());
            let w = app.world_mut();
            let mut all = w.query::<(&Text, &bevy::text::TextLayoutInfo, &ChildOf)>();
            let (wide, up) =
                all.iter(w).find(|t| t.0.0 == format!("{name} win")).map(|t| (t.1.size.x, t.2.0)).expect("a headline");
            let room = w.get::<ComputedNode>(up).unwrap().size.x;
            assert!(wide > 1.0 && wide <= room + 1.0, "{size}, letters {letters}: {name} needs {wide} of {room}");
            go(&mut app, Screen::Play);
            (0..2).for_each(|_| app.update());
        }
    }
}
