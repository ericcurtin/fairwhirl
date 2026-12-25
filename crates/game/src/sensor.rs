// SPDX-License-Identifier: Apache-2.0
//! Connects the launch monitor to the round.

use crate::{
    app::{Act, Book, Monitor, Profile, Round, SensorKind, Stage},
    play::{Game, Reading},
};
use bevy::prelude::*;
use fairwhirl_core::{Club, Rng, round::Putting, swing::Strike, units::MPH};
use fairwhirl_sensors::{Driver, Event, Hand, Link, Origin, Sensor, Setup, Shot, Source, State, simulate};
use std::{
    sync::mpsc::{Receiver, Sender, channel},
    time::Duration,
};

/// Asks the simulated monitor for a shot.
#[derive(Message, Clone, Copy, Debug)]
pub struct Fire;

/// What the running sensor was started with.
type Key = (SensorKind, u16, bool);

#[derive(Resource, Default)]
struct Running {
    key: Option<Key>,
    sensor: Option<Sensor>,
    fire: Option<std::sync::Mutex<Sender<()>>>,
    seen: Option<u64>,
}

pub struct SensorPlugin;

impl Plugin for SensorPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Fire>().init_resource::<Running>().add_systems(PreUpdate, (manage, poll).chain());
    }
}

/// A monitor that shoots when a button is pressed.
struct Button(Receiver<()>);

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
            if self.0.try_recv().is_ok() {
                n += 1;
                link.shot("Simulated monitor", n, simulate(&mut rng, s.club, 0.86));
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
    for _ in fire.read() {
        if let Some(Ok(tx)) = run.fire.as_ref().map(|f| f.lock()) {
            _ = tx.send(());
        }
    }
    let Some(sensor) = &run.sensor else { return };
    let playing = game.as_ref().zip(round.as_ref());
    let armed = playing.is_none_or(|(g, r)| g.stage == Stage::Aim && (g.club != Club::Putter || r.rule.putting == Putting::Real));
    let want = Setup {
        armed,
        club: game.as_ref().map_or(Club::Iron7, |g| g.club),
        hand: if s.left_handed { Hand::Left } else { Hand::Right },
        altitude_m: s.altitude,
        temperature_c: book.courses[0].celsius,
        tee_distance_m: s.tee_distance,
    };
    if sensor.setup() != want {
        sensor.update(|x| *x = want);
    }
}

fn poll(
    mut run: ResMut<Running>,
    mut monitor: ResMut<Monitor>,
    mut game: Option<ResMut<Game>>,
    round: Option<Res<Round>>,
    book: Res<Book>,
    time: Res<Time<Real>>,
    mut acts: MessageWriter<Act>,
) {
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
                if let (Some(g), Some(r)) = (&mut game, &round)
                    && g.stage == Stage::Aim
                {
                    let style = book.golfer(&r.players[r.turn].golfer).style;
                    let (strike, reading) = convert(&shot);
                    g.commit(strike, Some(reading), style);
                    acts.write(Act::Resume);
                }
                monitor.last = Some(shot);
            }
        }
    }
}

/// The measured shot, unchanged, in the game's terms.
pub fn convert(shot: &Shot) -> (Strike, Reading) {
    let r = shot.reading();
    let spec = shot.club.spec();
    let power = (shot.ball_speed / (spec.speed * MPH)).clamp(0.15, 1.05);
    let guess = |o: Origin| o == Origin::Estimated;
    let guessed = [guess(r.angle), guess(r.spin), guess(r.axis), guess(r.club)];
    (Strike { power, ..default() }, Reading { launch: r.launch, club_speed: Some(r.club_speed), guessed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fairwhirl_sensors::Measurements;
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
        tx.send(()).unwrap();
        assert!(matches!(wait(&mut s), Some(Event::Rejected(_))));
        s.update(|x| x.armed = true);
        tx.send(()).unwrap();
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
        let shot =
            Shot { id: 1, source: "t", device: "t".into(), club: Club::Driver, putt: false, ball_speed: 60.0, measured: m };
        let (_, r) = convert(&shot);
        assert_eq!(
            (r.launch.speed, r.launch.angle, r.launch.direction, r.launch.spin, r.launch.axis),
            (60.0, 14.0, -2.0, 3100.0, 5.0)
        );
        assert_eq!(r.guessed, [false, false, false, true]);
    }
}
