// SPDX-License-Identifier: Apache-2.0
//! Connects the launch monitor to the round.

use crate::{
    app::{Act, Book, Monitor, Profile, Round, SensorKind, Stage, Toast, ToastKind},
    play::{Game, Guess, Motion, Reading},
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
    if monitor.armed != armed {
        monitor.armed = armed;
    }
    // The monitor hands over what is kept, too.
    let keeps = round.as_ref().is_some_and(|r| r.with_sensor && keeps(game.as_deref(), r));
    let want = Setup {
        armed: armed || keeps,
        club,
        putting,
        hand: if s.left_handed { Hand::Left } else { Hand::Right },
        altitude_m: s.altitude,
        temperature_c: book.course(round.as_deref().map_or(0, |r| r.plan.course)).celsius,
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
                    monitor.waiting.push_back((*shot).clone());
                }
                monitor.last = Some(*shot);
            }
        }
    }
}

/// Plays the shot that came in. A real ball never waits for a celebration, a scorecard, a flyover or the ball before it:
/// they give way to it, and that ball is played to its end at once. None is ever thrown away: more than one are played in
/// their order, and one that is hit when somebody else swings on the screen is kept until it is the turn of a real ball.
pub fn deliver(
    mut monitor: ResMut<Monitor>,
    mut game: Option<ResMut<Game>>,
    round: Option<Res<Round>>,
    book: Res<Book>,
    mut profile: ResMut<Profile>,
    (mut acts, mut toasts): (MessageWriter<Act>, MessageWriter<Toast>),
) {
    let monitor = monitor.bypass_change_detection();
    let Some(r) = &round else {
        monitor.waiting.clear();
        return;
    };
    if monitor.waiting.is_empty() {
        return;
    }
    if let Some(g) = &game
        && !r.real()
        && matches!(g.stage, Stage::Aim | Stage::Swing | Stage::Flight)
    {
        if !std::mem::replace(&mut monitor.kept, true) {
            let text = format!("It counts as the next real shot. Now it is {}'s turn.", r.players[r.turn].name);
            toasts.write(Toast { kind: ToastKind::Note, title: "Ball kept".into(), text });
        }
        return;
    }
    if game.as_ref().is_some_and(|g| g.counts(r)) {
        // The putts are counted by the player, whatever the monitor sees of them. Anything else waits for the number.
        monitor.waiting.retain(|s| !s.putt);
        if !monitor.waiting.is_empty() && !std::mem::replace(&mut monitor.kept, true) {
            let text = "Say how many putts it were, then it is played.".into();
            toasts.write(Toast { kind: ToastKind::Note, title: "Ball kept".into(), text });
        }
        return;
    }
    monitor.kept = false;
    if let Some(g) = &mut game
        && g.stage == Stage::Aim
        && let Some(shot) = monitor.waiting.pop_front()
    {
        let style = book.golfer(&r.players[r.turn].golfer).style;
        let guess = guess(&shot, g, r.turn, profile.progress.pace, r.fitting.is_some());
        let (strike, reading) = convert(&shot, &guess);
        if guess.club != Club::Putter {
            profile.progress.pace_from(guess.share);
        }
        // The golfer on the screen swings what fits the shot.
        g.club = guess.club;
        g.guess = Some(guess);
        g.commit(strike, Some(reading), style);
        if r.bare() {
            // Nobody has to swing first: the ball is on its way in this very frame.
            g.motion = Motion::Down(0.0, 1.0);
        }
        acts.write(Act::Resume);
    } else {
        acts.write(Act::Hurry);
    }
}

/// The club this shot was most likely hit with. A club chosen by hand counts, unless the
/// numbers cannot be its. While the clubs are hit one after the other it is the one that was asked for.
fn guess(shot: &Shot, g: &Game, turn: usize, pace: Option<f64>, asked: bool) -> Guess {
    let play = g.play(turn);
    let green = matches!(play.lie, Surface::Green | Surface::Fringe);
    let out = g.bag(turn).habits().map_or_else(Default::default, |h| h.out);
    let clues = Clues { pace, lie: Some(play.lie), drive: play.lie == Surface::Tee && play.facts.par > 3, out };
    let likely = shot.likely(&clues);
    let told = g.chosen.filter(|c| match c {
        Club::Putter => shot.putt,
        c => !shot.putt && (asked || likely.chances[*c as usize] > 0.02),
    });
    // On the range the same club is hit again and again: it is only another one if that is clearly more likely.
    let most = likely.chances.iter().copied().fold(0.0, f64::max);
    let same = g.same.filter(|c| !shot.putt && likely.chances[*c as usize] > most * 0.35);
    let club = told.or(same).unwrap_or(if shot.putt && green { Club::Putter } else { likely.club().0 });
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

/// Whether a real shot would be played now, the club to suggest, and whether it is a putt. Between shots it is, and while
/// the last ball is still on its way, so nobody has to wait for the game.
fn ready(g: Option<&Game>, r: &Round) -> (bool, Club, bool) {
    let played = r.players[0].card.holes.len();
    let more = |now: usize| r.plan.mode.free() || played + now < r.plan.holes || now == 0 && !r.done();
    let Some(g) = g else { return (more(0), Club::Driver, false) };
    let at = |turn: usize, lie: Surface, club: Club| {
        let rule = r.players[turn].rule.putting;
        let real = rule == Putting::Real;
        // On the green only the putts on the screen are not hit with a real club, and in a group some never use one.
        let counted = rule == Putting::Own && lie == Surface::Green;
        let waits = r.players[turn].real && !counted && (real || lie != Surface::Green || club != Club::Putter);
        (waits, club, real && matches!(lie, Surface::Green | Surface::Fringe))
    };
    let over = (r.contest.is_none() && more(g.booked[0].is_none() as usize), Club::Driver, false);
    match g.stage {
        Stage::Aim => at(r.turn, g.play(r.turn).lie, g.club),
        Stage::Rest if r.loose() => {
            let (lie, club) = g.next_free(r, g.play(r.turn));
            at(r.turn, lie, club)
        }
        Stage::Rest | Stage::Replay | Stage::Flyover if g.over.is_none() => match g.up_next() {
            Some(t) => at(t, g.play(t).lie, g.first_club(t)),
            None => over,
        },
        Stage::HoleOver | Stage::Replay | Stage::Loading => over,
        Stage::Flight => match g.after {
            Some(Some((turn, lie, club))) => at(turn, lie, club),
            Some(None) => over,
            None => (false, g.club, false),
        },
        _ => (false, g.club, false),
    }
}

/// Whether a ball that is hit now is kept, because somebody else swings on the screen first.
fn keeps(g: Option<&Game>, r: &Round) -> bool {
    let Some(g) = g else { return false };
    let aside = !r.real()
        || g.up_next().is_some_and(|t| !r.players[t].real)
        || matches!(g.after, Some(Some((t, ..))) if !r.players[t].real);
    let later = r.players.iter().zip(&g.plays).any(|(p, h)| p.real && h.finished.is_none());
    aside && (later || r.players[0].card.holes.len() + 1 < r.plan.holes)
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
    (Strike { power, ..default() }, Reading { launch: r.launch, club_speed: Some(r.club_speed), guessed, all: shot.numbers() })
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

    /// "Ready" is only said when a shot would be played.
    #[test]
    fn ready_only_when_a_shot_counts() {
        use crate::play::steps::tests::app;
        let mut app = app(true, None);
        app.init_resource::<Running>().add_message::<Fire>();
        app.world_mut().resource_mut::<Profile>().settings.sensor = SensorKind::Simulated;
        for (stage, want) in
            [(Stage::Aim, true), (Stage::Swing, false), (Stage::Flight, false), (Stage::Rest, true), (Stage::Flyover, true)]
        {
            app.world_mut().resource_mut::<Game>().stage = stage;
            app.world_mut().run_system_cached(manage).unwrap();
            assert_eq!(app.world().resource::<Monitor>().armed, want, "{stage:?}");
        }
        // In the air once it is known who plays on: a ball that is hit now counts. After the last ball of the round none does.
        app.world_mut().resource_mut::<Round>().plan.holes = 1;
        for (after, want) in [(Some((0, Surface::Fairway, Club::Iron7)), true), (None, false)] {
            let mut g = app.world_mut().resource_mut::<Game>();
            (g.stage, g.after) = (Stage::Flight, Some(after));
            app.world_mut().run_system_cached(manage).unwrap();
            assert_eq!(app.world().resource::<Monitor>().armed, want, "{after:?}");
        }
    }
}
