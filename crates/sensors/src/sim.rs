// SPDX-License-Identifier: Apache-2.0
use crate::link::{Link, State};
use crate::shot::Measurements;
use fairwhirl_core::{Club, Measured, Rng, Value};
use std::time::{Duration, Instant};

/// A made-up monitor. Shot `n` depends only on the seed, `n` and the club.
#[derive(Clone, Debug, PartialEq)]
pub struct Simulation {
    pub seed: u64,
    /// Time from arming, or from the last shot, to the next shot.
    pub every: Duration,
    /// Full-swing ball speed as a share of a tour player's.
    pub strength: f64,
    /// Play exactly these, then stop. Empty: make shots up.
    pub script: Vec<Measurements>,
    /// Now and then a practice swing, a misread or a repeated message comes first.
    pub faults: bool,
}

impl Default for Simulation {
    fn default() -> Self {
        Self { seed: 1, every: Duration::from_secs(4), strength: 0.85, script: Vec::new(), faults: false }
    }
}

/// A believable amateur shot with every value filled in.
pub fn simulate(rng: &mut Rng, club: Club, strength: f64) -> Measurements {
    let usual = club.usual(strength);
    let mut n = |spread: f64| rng.normal() * spread;
    if club == Club::Putter {
        let speed = (2.6 + n(0.5)).max(0.6);
        let face = n(0.7);
        return Measurements {
            ball_speed: Some(speed),
            angle: Some(2.0 + n(0.4)),
            direction: Some(face),
            club_speed: Some(speed / club.smash()),
            path: Some(n(1.0)),
            face: Some(face),
            ..Default::default()
        };
    }
    // Poor contact only ever costs speed.
    let contact = 1.0 - n(0.035).abs();
    let club_speed = usual.speed * (1.0 + n(0.015)) / club.smash();
    let (face, path) = (n(1.7), n(2.0));
    let attack = if club == Club::Driver { n(1.5) } else { -3.5 + n(1.0) };
    let angle = (usual.angle + n(1.4)).max(4.0);
    let axis = ((face - path) * if club.is_wedge() { 1.4 } else { 2.6 }).clamp(-35.0, 35.0);
    let spin = usual.spin * (1.0 + n(0.07));
    let mut more = Measured::default();
    // Three to one or a little less, as with most who play well.
    let down = 0.27 + n(0.02);
    for (v, x) in [
        (Value::Backswing, down * (2.9 + n(0.25))),
        (Value::Downswing, down),
        (Value::FollowThrough, 0.4 + n(0.04)),
        (Value::Marked, 1.0),
    ] {
        more.set(v, x);
    }
    Measurements {
        ball_speed: Some(club_speed * club.smash() * contact),
        angle: Some(angle),
        direction: Some(0.8 * face + 0.2 * path),
        spin: Some(spin),
        axis: Some(axis),
        club_speed: Some(club_speed),
        path: Some(path),
        face: Some(face),
        attack: Some(attack),
        more,
        ..Default::default()
    }
}

pub(crate) fn run(link: &Link, sim: Simulation) {
    let name = "Simulated monitor";
    link.state(State::Searching, "Looking for the simulated monitor.");
    link.state(State::Connecting, "Connecting.");
    link.connected();
    link.update(|s| (s.device, s.battery) = (Some(name.into()), Some(90)));
    let root = Rng::new(sim.seed);
    let mut armed_at = None;
    let mut n = 0u64;
    loop {
        if !sim.script.is_empty() && n as usize >= sim.script.len() {
            link.state(State::Asleep, "The scripted shots are finished.");
            while link.wait(Duration::from_secs(1)) {}
            return;
        }
        let setup = link.setup();
        if !setup.armed {
            armed_at = None;
            link.state(State::Connected, "Waiting for your turn.");
        } else if armed_at.get_or_insert_with(Instant::now).elapsed() >= sim.every {
            let mut rng = root.fork(n + 1);
            let shot = sim.script.get(n as usize).copied();
            let shot = shot.unwrap_or_else(|| simulate(&mut rng, setup.club, sim.strength));
            let key = sim.seed.rotate_left(32) ^ (2 * n);
            match if sim.faults { rng.below(6) } else { 9 } {
                0 => link.shot(name, key + 1, Measurements { club_speed: shot.club_speed.or(Some(30.0)), ..Default::default() }),
                1 => link.shot(name, key + 1, Measurements { angle: Some(170.0), ..shot }),
                2 => {
                    link.shot(name, key, shot);
                    link.connected();
                }
                _ => {}
            }
            link.shot(name, key, shot);
            n += 1;
            link.update(|s| s.battery = Some(90 - (n / 5).min(80) as u8));
            armed_at = Some(Instant::now());
        } else {
            link.state(State::Ready, "Ready. Hit away.");
        }
        if !link.wait(Duration::from_millis(5)) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::testing::{shot, state, until};
    use crate::{Event, Reject, Sensor, Setup, Source};

    fn fast(sim: Simulation) -> Sensor {
        let sim = Simulation { every: Duration::ZERO, ..sim };
        Sensor::start(Source::Simulated(sim), Setup { club: Club::Iron7, ..Default::default() })
    }

    #[test]
    fn same_seed_same_shots() {
        let run = |seed| {
            let mut s = fast(Simulation { seed, ..Default::default() });
            (0..20).map(|_| shot(&mut s)).collect::<Vec<_>>()
        };
        assert_eq!(run(7), run(7));
        assert_ne!(run(7), run(8));
    }

    #[test]
    fn shots_suit_the_club() {
        for club in Club::ALL {
            let spec = club.spec();
            let mut rng = Rng::new(3);
            let mut mean = 0.0;
            for _ in 0..400 {
                let m = simulate(&mut rng, club, 0.85);
                let (speed, m) = m.check(club == Club::Putter).unwrap();
                assert!(m.club_speed.is_some() && m.angle.unwrap() > 0.0, "{club:?} {m:?}");
                mean += speed / 400.0;
            }
            if club != Club::Putter {
                let share = mean / (spec.speed * fairwhirl_core::units::MPH);
                assert!((0.79..0.86).contains(&share), "{club:?} {share}");
            }
        }
    }

    #[test]
    fn script_plays_once_in_order() {
        let ball = |v| Measurements { ball_speed: Some(v), ..Default::default() };
        let mut s = fast(Simulation { script: vec![ball(40.0), ball(50.0)], ..Default::default() });
        assert_eq!([shot(&mut s).ball_speed, shot(&mut s).ball_speed], [40.0, 50.0]);
        state(&mut s, State::Asleep);
    }

    #[test]
    fn faults_never_count_twice() {
        let mut s = fast(Simulation { faults: true, seed: 4, ..Default::default() });
        let (mut ids, mut why) = (std::collections::HashSet::new(), Vec::new());
        while ids.len() < 60 {
            until(&mut s, |e| {
                match e {
                    Event::Shot(x) => assert!(ids.insert(x.id)),
                    Event::Rejected(r) => why.push(*r),
                    _ => {}
                }
                Some(())
            });
        }
        for r in [Reject::PracticeSwing, Reject::Implausible("launch angle"), Reject::Duplicate] {
            assert!(why.contains(&r), "{r:?} missing in {why:?}");
        }
    }
}
