// SPDX-License-Identifier: Apache-2.0
//! Connects the launch monitor to the round.

use crate::{
    app::{Act, Book, Mode, Monitor, Profile, Round, SensorKind, Stage},
    play::{Game, Guess, Reading},
};
use bevy::prelude::*;
use fairwhirl_core::{
    Club, Rng, Surface,
    likely::{Clues, USUAL_PACE},
    round::Putting,
    swing::Strike,
    units::MPH,
};
use fairwhirl_sensors::{Driver, Event, Hand, Link, Measurements, Origin, Sensor, Setup, Shot, Source, State, simulate};
use std::{
    sync::mpsc::{Receiver, Sender, channel},
    time::Duration,
};

/// Asks the simulated monitor for a shot: exactly this one, or any.
#[derive(Message, Clone, Copy, Debug, Default)]
pub struct Fire(pub Option<Measurements>);

/// What the running sensor was started with.
type Key = (SensorKind, u16, bool);

#[derive(Resource, Default)]
struct Running {
    key: Option<Key>,
    sensor: Option<Sensor>,
    fire: Option<std::sync::Mutex<Sender<Option<Measurements>>>>,
    seen: Option<u64>,
}

pub struct SensorPlugin;

impl Plugin for SensorPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Fire>().init_resource::<Running>().add_systems(PreUpdate, (manage, poll, deliver).chain());
    }
}

/// A monitor that shoots when a button is pressed.
struct Button(Receiver<Option<Measurements>>);

impl Driver for Button {
    fn run(self, link: &Link) {
        link.state(State::Connecting, "Connecting.");
        link.connected();
        link.update(|s| (s.device, s.battery) = (Some("Simulated monitor".into()), Some(90)));
        let mut rng = Rng::new(std::process::id() as u64);
        let mut n = 0;
        while link.wait(Duration::from_millis(15)) {
            let s = link.setup();
            if s.armed {
                link.state(State::Ready, "Ready. Press the button to send a shot.");
            } else {
                link.state(State::Connected, "Connected.");
            }
            if let Ok(m) = self.0.try_recv() {
                n += 1;
                link.shot("Simulated monitor", n, m.unwrap_or_else(|| simulate(&mut rng, s.club, 0.86)));
            }
        }
    }
}

pub fn source(kind: SensorKind, port: u16, lan: bool) -> Option<Source> {
    Some(match kind {
        SensorKind::Off | SensorKind::Simulated => return None,
        SensorKind::R10 => Source::R10,
        SensorKind::OpenConnect => Source::OpenConnect { port, lan },
        SensorKind::FlightScope => Source::FlightScope { outdoors: false },
        SensorKind::SquareOmni => Source::SquareOmni,
        SensorKind::ExPutt => Source::ExPutt { address: None },
    })
}

/// Starts, stops and informs the monitor.
fn manage(
    mut run: ResMut<Running>,
    mut monitor: ResMut<Monitor>,
    me: Res<Profile>,
    game: Option<Res<Game>>,
    round: Option<Res<Round>>,
    book: Res<Book>,
    mut fire: MessageReader<Fire>,
) {
    let s = &me.settings;
    let key = (s.sensor, s.port, s.lan);
    if run.key != Some(key) {
        run.key = Some(key);
        // The old one lets go before the new one starts.
        run.sensor = None;
        run.fire = None;
        *monitor = Monitor { kind: s.sensor, ..default() };
        let setup = Setup::default();
        if s.sensor == SensorKind::Simulated {
            let (tx, rx) = channel();
            run.fire = Some(std::sync::Mutex::new(tx));
            run.sensor = Some(Sensor::with_driver("Simulated monitor", Button(rx), setup));
        } else if let Some(src) = source(s.sensor, s.port, s.lan) {
            run.sensor = Some(Sensor::start(src, setup));
        }
    }
    for f in fire.read() {
        if let Some(Ok(tx)) = run.fire.as_ref().map(|f| f.lock()) {
            _ = tx.send(f.0);
        }
    }
    let Some(sensor) = &run.sensor else { return };
    let (armed, club, putting) = match (&round, &game) {
        (Some(r), g) => ready(g.as_deref(), r),
        // In the menus every shot is a test.
        _ => (true, Club::Iron7, false),
    };
    let want = Setup {
        armed,
        club,
        putting,
        hand: if s.left_handed { Hand::Left } else { Hand::Right },
        altitude_m: s.altitude,
        temperature_c: book.courses[round.as_deref().map_or(0, |r| r.plan.course)].celsius,
        tee_distance_m: s.tee_distance,
        to_pin_m: game.as_deref().zip(round.as_deref()).and_then(|(g, r)| left(g, r)),
    };
    if sensor.setup() != want {
        sensor.update(|x| *x = want);
    }
}

fn poll(mut run: ResMut<Running>, mut monitor: ResMut<Monitor>, round: Option<Res<Round>>, time: Res<Time<Real>>) {
    let mut events = Vec::new();
    if let Some(s) = &mut run.sensor {
        while let Some(e) = s.poll() {
            events.push(e);
        }
    }
    if let Some(r) = &monitor.refused {
        let next = (r.0.clone(), r.1 + time.delta_secs());
        monitor.bypass_change_detection().refused = (next.1 < 8.0).then_some(next);
    }
    for e in events {
        match e {
            Event::Status(s) => monitor.status = s,
            Event::Rejected(why) => monitor.refused = Some((why.to_string(), 0.0)),
            Event::Shot(shot) => {
                // A last guard: one id, one stroke.
                if run.seen == Some(shot.id) {
                    continue;
                }
                run.seen = Some(shot.id);
                monitor.refused = None;
                if round.is_some() {
                    monitor.waiting = Some((shot.clone(), 0.0));
                }
                monitor.last = Some(shot);
            }
        }
    }
}

/// Plays the shot that came in. A real ball never waits for a celebration, a scorecard
/// or a flyover: they give way to it.
pub fn deliver(
    mut monitor: ResMut<Monitor>,
    mut game: Option<ResMut<Game>>,
    round: Option<Res<Round>>,
    book: Res<Book>,
    mut profile: ResMut<Profile>,
    time: Res<Time>,
    mut acts: MessageWriter<Act>,
) {
    let Some((shot, waited)) = monitor.bypass_change_detection().waiting.take() else { return };
    let Some(r) = &round else { return };
    if let Some(g) = &mut game
        && g.stage == Stage::Aim
    {
        let style = book.golfer(&r.players[r.turn].golfer).style;
        let guess = guess(&shot, g, r.turn, profile.progress.pace);
        let (strike, reading) = convert(&shot, &guess);
        if guess.club != Club::Putter {
            profile.progress.pace_from(guess.share);
        }
        // The golfer on the screen swings what fits the shot.
        g.club = guess.club;
        g.guess = Some(guess);
        g.commit(strike, Some(reading), style);
        acts.write(Act::Resume);
    } else if waited < 30.0 {
        acts.write(Act::Hurry);
        monitor.waiting = Some((shot, waited + time.delta_secs()));
    } else {
        monitor.refused = Some(("The game was not ready for that shot. Please hit it again.".into(), 0.0));
    }
}

/// The club this shot was most likely hit with. A club chosen by hand counts, unless the
/// numbers cannot be its.
fn guess(shot: &Shot, g: &Game, turn: usize, pace: Option<f64>) -> Guess {
    let play = g.play(turn);
    let green = matches!(play.lie, Surface::Green | Surface::Fringe);
    let clues = Clues { pace, lie: Some(play.lie), drive: play.lie == Surface::Tee && play.facts.par > 3 };
    let likely = shot.likely(&clues);
    let told = g.chosen.filter(|c| match c {
        Club::Putter => shot.putt,
        c => !shot.putt && likely.chances[*c as usize] > 0.02,
    });
    let club = told.unwrap_or(if shot.putt && green { Club::Putter } else { likely.club().0 });
    let share = match told {
        Some(c) => shot.ball_speed / (c.spec().speed * MPH),
        // How fast they swing must not follow from how fast they are thought to swing.
        None => shot.likely(&Clues::default()).share,
    };
    Guess {
        turn,
        club,
        told: told.is_some(),
        clear: likely.clear() == Some(club),
        share,
        speed: shot.ball_speed,
        pace,
        filed: None,
    }
}

/// Whether a real shot would be played now, the club to suggest, and whether it is a putt.
/// Between shots it is, so nobody has to wait for the game.
fn ready(g: Option<&Game>, r: &Round) -> (bool, Club, bool) {
    let more = r.plan.mode == Mode::Practice || r.players[0].card.holes.len() < r.plan.holes;
    let Some(g) = g else { return (more, Club::Driver, false) };
    let real = r.rule.putting == Putting::Real;
    let at = |turn: usize, club: Club| {
        let lie = g.play(turn).lie;
        // On the green only the putts on the screen are not hit with a real club.
        let waits = real || lie != Surface::Green || club != Club::Putter;
        (waits, club, real && matches!(lie, Surface::Green | Surface::Fringe))
    };
    match g.stage {
        Stage::Aim => at(r.turn, g.club),
        Stage::Rest | Stage::Replay | Stage::Flyover if g.over.is_none() => match g.up_next() {
            Some(t) => at(t, g.first_club(t)),
            None => (more, Club::Driver, false),
        },
        Stage::HoleOver | Stage::Replay | Stage::Loading => (more, Club::Driver, false),
        _ => (false, g.club, false),
    }
}

/// How far the next shot has to the flag, once the ball it is played from lies still.
fn left(g: &Game, r: &Round) -> Option<f64> {
    let turn = match g.stage {
        Stage::Aim | Stage::Swing | Stage::Flight => Some(r.turn),
        _ => g.up_next(),
    };
    turn.map(|t| g.play(t).to_pin())
}

/// The measured shot, unchanged, in the game's terms.
pub fn convert(shot: &Shot, guess: &Guess) -> (Strike, Reading) {
    let r = shot.reading();
    // Only for the size of the swing on the screen.
    let full = if guess.club == Club::Putter { 1.0 } else { guess.pace.unwrap_or(USUAL_PACE) };
    let power = (shot.ball_speed / (guess.club.spec().speed * MPH * full)).clamp(0.15, 1.05);
    let guess = |o: Origin| o == Origin::Estimated;
    let guessed = [guess(r.angle), guess(r.spin), guess(r.axis), guess(r.club), guess(r.direction)];
    let m = &shot.measured;
    (
        Strike { power, ..default() },
        Reading { launch: r.launch, club_speed: Some(r.club_speed), path: m.path, face: m.face, guessed },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_button_press_gives_one_shot_and_none_when_not_armed() {
        let (tx, rx) = channel();
        let mut s = Sensor::with_driver("Test button", Button(rx), Setup { armed: false, ..default() });
        let wait = |s: &mut Sensor| {
            let end = Instant::now() + Duration::from_secs(5);
            while Instant::now() < end {
                match s.poll() {
                    Some(Event::Status(_)) => {}
                    Some(e) => return Some(e),
                    None => std::thread::sleep(Duration::from_millis(2)),
                }
            }
            None
        };
        tx.send(None).unwrap();
        assert!(matches!(wait(&mut s), Some(Event::Rejected(_))));
        s.update(|x| x.armed = true);
        tx.send(None).unwrap();
        assert!(matches!(wait(&mut s), Some(Event::Shot(_))));
    }

    #[test]
    fn a_real_shot_is_not_changed() {
        let m = Measurements {
            ball_speed: Some(60.0),
            angle: Some(14.0),
            direction: Some(-2.0),
            spin: Some(3100.0),
            axis: Some(5.0),
            ..default()
        };
        let shot = Shot { id: 1, source: "t", device: "t".into(), putt: false, ball_speed: 60.0, measured: m };
        let shown = |club| Guess { club, ..default() };
        let (_, r) = convert(&shot, &shown(Club::Driver));
        assert_eq!(convert(&shot, &shown(Club::Lob)).1.launch, r.launch);
        assert_eq!(
            (r.launch.speed, r.launch.angle, r.launch.direction, r.launch.spin, r.launch.axis),
            (60.0, 14.0, -2.0, 3100.0, 5.0)
        );
        assert_eq!(r.guessed, [false, false, false, true, false]);
    }
}
