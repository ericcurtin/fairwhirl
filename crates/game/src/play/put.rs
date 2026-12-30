// SPDX-License-Identifier: Apache-2.0
//! Practice with the ball and the flag wherever somebody wants them, on the range and on any hole.

use super::{Game, HoleMap, Stage};
use crate::app::{Mode, Round};
use fairwhirl_content::course::RANGE_AT;
use fairwhirl_core::{
    Club, Ground, Surface,
    range::{Goal, Target},
    round::HolePlay,
    units::Units,
};
use glam::{DVec2, DVec3, Vec3Swizzles};
use std::f64::consts::PI;

/// Where the next ball lies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Then {
    #[default]
    Again,
    /// Where the last one stopped, until it is in.
    On,
    /// Somewhere else round the same green, or at another flag of the range.
    Chance,
}

impl Then {
    pub const ALL: [Then; 3] = [Then::Again, Then::On, Then::Chance];
}

/// What somebody has moved. None is the tee, and the place where the flag always stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Put {
    pub ball: Option<DVec2>,
    pub flag: Option<DVec2>,
    /// Which part of the green the flag is on, one of `PARTS`.
    pub part: Option<usize>,
    pub then: Then,
}

impl Put {
    pub fn new(then: Then) -> Self {
        Put { then, ..Default::default() }
    }
}

/// The parts of a green as somebody sees them who comes from the tee: ahead and to the right of its middle.
pub const PARTS: [(&str, DVec2); 6] = [
    ("where it always stands", DVec2::ZERO),
    ("in front", DVec2::new(-0.85, 0.0)),
    ("on the left", DVec2::new(0.0, -0.85)),
    ("at the back", DVec2::new(0.85, 0.0)),
    ("on the right", DVec2::new(0.0, 0.85)),
    ("in the middle", DVec2::ZERO),
];

/// How far from the flag a ball can be put, in yards or metres.
const FAR: [f64; 16] = [2.0, 5.0, 10.0, 15.0, 20.0, 30.0, 40.0, 50.0, 60.0, 80.0, 100.0, 120.0, 150.0, 180.0, 200.0, 250.0];
/// What it can lie on.
const ON: [Surface; 5] = [Surface::Fairway, Surface::Rough, Surface::Sand, Surface::Fringe, Surface::Green];
/// So many metres it may be nearer or farther for that.
const ABOUT: usize = 14;
/// How far beside the green the first ball of chipping lies, in metres.
const CHIP: (f64, f64) = (12.0, 24.0);

/// What to put, and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Where the player aims.
    Ball,
    Flag,
    /// Farther from the flag, or nearer.
    Far(i32),
    On(i32),
    Part(i32),
    Then(i32),
    /// Both where they always are.
    Back,
}

type Why = (&'static str, &'static str);

impl Round {
    /// Ball and flag can be moved.
    pub fn puts(&self) -> bool {
        let flag = self.plan.course != RANGE_AT || self.plan.field.goal == Goal::Flag;
        self.contest.is_none() && self.fitting.is_none() && self.plan.mode.free() && flag
    }
    /// One ball after the other, and no hole to finish.
    pub fn loose(&self) -> bool {
        let alone = self.players.len() == 1 && self.put.then != Then::On;
        self.contest.is_none() && (self.plan.mode == Mode::Range || self.plan.mode == Mode::Practice && alone)
    }
    /// The ball is played from where it is.
    pub fn goes_on(&self, p: &HolePlay) -> bool {
        self.put.then == Then::On && p.finished.is_none()
    }
    /// The first ball of chipping has no place of its own.
    pub fn chips(&self) -> bool {
        self.plan.chip && self.put.ball.is_none()
    }
}

fn on_the_ground(map: &HoleMap, p: DVec2) -> (DVec3, Surface) {
    (DVec3::new(p.x, map.height(p.x, p.y), p.y), map.surface(p.x, p.y))
}

impl Game {
    /// What the flag is to be at.
    pub fn wants(&self, round: &Round, u: Units) -> Target {
        let own = if round.plan.course == RANGE_AT { round.plan.field.target(u) } else { Target::Place(self.home) };
        round.put.flag.map_or(own, Target::Place)
    }

    /// A hole that has just come up, as it was left.
    pub(super) fn put_up(&mut self, put: Put, chips: bool) {
        if let Some(p) = put.flag {
            self.map = std::sync::Arc::new(self.map.aimed(p));
            self.target = Target::Place(p);
            self.plays.iter_mut().for_each(|b| b.facts.pin = p);
        }
        (0..self.plays.len()).for_each(|i| self.lay(i, Put { then: Then::Again, ..put }, chips));
    }

    /// A new ball for this player.
    pub(super) fn lay(&mut self, i: usize, put: Put, chips: bool) {
        let mut play = HolePlay::new(self.plays[i].facts);
        let (pin, tee) = (self.map.pin, play.facts.tee.xz());
        let ball = put.ball.or_else(|| chips.then_some(pin));
        if let Some(ball) = ball {
            let at = if chips || put.then == Then::Chance { self.elsewhere(ball, tee, chips) } else { ball };
            (play.ball, play.lie) = on_the_ground(&self.map, at);
        }
        self.plays[i] = play;
    }

    /// Another place round the same green, about as far from the flag and with the same under it.
    fn elsewhere(&mut self, ball: DVec2, tee: DVec2, chips: bool) -> DVec2 {
        let pin = self.map.pin;
        let back = (tee - pin).normalize_or(DVec2::Y);
        let was = ball.distance(pin);
        let far = if chips { self.rng.range(CHIP.0, CHIP.1) } else { was * self.rng.range(0.7, 1.3) };
        // A long shot comes from the side of the tee.
        let turn = self.rng.range(-1.0, 1.0) * if far > 60.0 { 0.6 } else { PI };
        let grass = [Surface::Fairway, Surface::Rough, Surface::Fringe];
        let on = match self.map.surface(ball.x, ball.y) {
            _ if chips => grass,
            s @ (Surface::Green | Surface::Sand) => [s, grass[0], grass[1]],
            _ => [grass[self.rng.below(2)], grass[0], grass[1]],
        };
        // Not every ball of a short game lies well.
        let on = if chips && self.rng.below(2) == 0 { [on[1], on[0], on[2]] } else { on };
        on.into_iter().find_map(|s| self.map.lie_near(back, far, turn, s, ABOUT)).unwrap_or(if chips {
            pin + back * far
        } else {
            ball
        })
    }

    /// The ball after this one, for the club that a real shot is taken for: what it lies on, and with what it is hit.
    pub fn next_free(&self, round: &Round, ball: &HolePlay) -> (Surface, Club) {
        let bag = self.bag(round.turn);
        let of = |lie, far| if lie == Surface::Green { Club::Putter } else { bag.club_for(far, lie) };
        if round.goes_on(ball) {
            return (ball.lie, of(ball.lie, ball.to_pin()));
        }
        match round.put.ball {
            Some(p) => {
                let lie = self.map.surface(p.x, p.y);
                (lie, of(lie, p.distance(self.map.pin)))
            }
            None if round.chips() => (Surface::Fairway, of(Surface::Fairway, CHIP.0)),
            None => (Surface::Tee, self.club),
        }
    }

    /// Where the player aims, on the ground.
    fn shown(&self, turn: usize) -> DVec2 {
        let play = self.play(turn);
        match self.reach.filter(|_| self.club != Club::Putter) {
            Some(r) => r.land.xz(),
            None => {
                let ahead = DVec2::new(self.heading.sin(), -self.heading.cos());
                play.ball.xz() + ahead * (play.to_pin() + self.far).max(1.0)
            }
        }
    }

    /// Moves ball or flag. Whether there is a new ball now, or why not.
    pub(super) fn put(&mut self, what: Place, round: &mut Round, u: Units) -> Result<bool, Why> {
        let (turn, pin) = (round.turn, self.map.pin);
        let (ball, lie) = (self.play(turn).ball.xz(), self.play(turn).lie);
        let tee = self.play(turn).facts.tee.xz();
        let back = (tee - pin).normalize_or(DVec2::Y);
        let away = if ball.distance(pin) > 0.1 { back.angle_to(ball - pin) } else { 0.0 };
        let near = |on: Surface, far: f64, more: usize| self.map.lie_near(back, far, away, on, more);
        match what {
            Place::Ball => {
                // Aimed at the flag itself it is a short putt.
                let at = Some(self.shown(turn)).filter(|p| p.distance(pin) > 0.5).unwrap_or(pin + back);
                let lost = matches!(self.map.surface(at.x, at.y), Surface::Water | Surface::Path | Surface::Rock);
                if lost || self.map.out_of_bounds(at.x, at.y) {
                    return Err(("Not there", "The ball needs grass or sand under it. Aim at another place."));
                }
                round.put.ball = Some(at);
            }
            Place::Flag => {
                let at = self.shown(turn);
                let Some(p) = self.map.flag_near(at) else {
                    return Err(("Not there", "A flag stands on a green, and not at its edge. Aim at another place."));
                };
                (round.put.flag, round.put.part) = (Some(p), None);
                return Ok(false);
            }
            Place::Far(by) => {
                let (one, now) = (1.0 / u.distance(1.0), u.distance(ball.distance(pin)));
                let next =
                    if by > 0 { FAR.into_iter().find(|f| *f > now + 0.5) } else { FAR.into_iter().rfind(|f| *f < now - 0.5) };
                let far = next.unwrap_or(if by > 0 { f64::MAX } else { FAR[0] }) * one;
                if far >= tee.distance(pin) {
                    // That is the tee, but the short game has none.
                    if round.plan.chip {
                        return Ok(false);
                    }
                    round.put.ball = None;
                } else {
                    let on = [lie, Surface::Fairway, Surface::Green, Surface::Fringe, Surface::Rough];
                    let at = on.into_iter().find_map(|s| near(s, far, 0));
                    round.put.ball = Some(at.unwrap_or(pin + back * far));
                }
            }
            Place::On(by) => {
                let far = ball.distance(pin);
                let now = ON.iter().position(|s| *s == lie).unwrap_or(0) as i32;
                let n = ON.len() as i32;
                // Not every kind of ground is there.
                let others = (1..n).map(|k| ON[(now + by.signum() * k).rem_euclid(n) as usize]);
                let Some(at) = others.into_iter().find_map(|s| near(s, far, ABOUT)) else {
                    return Err(("Nothing else there", "At this distance there is no other ground."));
                };
                round.put.ball = Some(at);
            }
            Place::Part(by) => {
                let n = PARTS.len() as i32;
                let part = (round.put.part.unwrap_or(0) as i32 + by).rem_euclid(n) as usize;
                let green = if round.plan.course == RANGE_AT { round.plan.field.flag } else { self.map.hole.targets.len() };
                let mid = self.map.place_on(green, DVec2::ZERO);
                let ahead = (mid - tee).normalize_or(DVec2::NEG_Y);
                let at = PARTS[part].1;
                round.put.part = (part > 0).then_some(part);
                round.put.flag = (part > 0).then(|| self.map.place_on(green, ahead * at.x + ahead.perp() * at.y));
                return Ok(false);
            }
            Place::Then(by) => {
                let now = Then::ALL.iter().position(|t| *t == round.put.then).unwrap_or(0) as i32;
                round.put.then = Then::ALL[(now + by).rem_euclid(3) as usize];
                return Ok(false);
            }
            Place::Back => round.put = Put::new(round.put.then),
        }
        let put = Put { then: Then::Again, ..round.put };
        for i in 0..self.plays.len() {
            if self.plays[i].finished.is_none() {
                self.lay(i, put, round.chips());
            }
        }
        Ok(true)
    }

    /// Whether ball and flag can be moved now.
    pub fn puts(&self, round: &Round) -> bool {
        self.stage == Stage::Aim && self.pending.is_none() && round.puts()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Bag,
        steps::tests::{app, stage, to_rest},
    };
    use super::*;
    use crate::app::{Act, Book, Profile, Toast};
    use bevy::prelude::*;
    use fairwhirl_core::{Rng, flight::Air, round::Tees, swing::Strike, units::YARD};
    use std::sync::Arc;

    /// Free practice: on the range, there also for the short game, or on the first hole.
    fn free(range: bool, chip: bool) -> App {
        let mut a = app(false, None);
        let bag = Bag::new(a.world().resource::<Book>().golfers[0].skill(1));
        let mut r = a.world_mut().resource_mut::<Round>();
        r.plan.mode = if range { Mode::Range } else { Mode::Practice };
        r.plan.chip = chip;
        r.put = Put::new(if range && !chip { Then::Again } else { Then::On });
        if range {
            r.plan.course = RANGE_AT;
            r.plan.field.flag = 3;
            let map = HoleMap::new(&fairwhirl_content::course::the_range().holes[0], 3, 0).toward(3);
            let mut g = Game::new(Arc::new(map), vec![bag], &[Tees::Back], Air::default(), Rng::new(3));
            g.target = Target::Flag(3);
            g.put_up(Put::default(), chip);
            a.insert_resource(g);
        }
        settle(&mut a);
        a
    }
    /// Until somebody can hit and the flag stands.
    fn settle(a: &mut App) {
        let mut still = 0;
        for _ in 0..4000 {
            a.update();
            let g = a.world().resource::<Game>();
            while g.turning.as_ref().is_some_and(|t| !t.is_finished()) {
                std::thread::sleep(std::time::Duration::from_micros(200));
            }
            // A flag begins to move one frame after the ball lies there.
            still = if g.stage == Stage::Aim && g.turning.is_none() { still + 1 } else { 0 };
            if still == 3 {
                return;
            }
        }
        panic!("{:?}", stage(a));
    }
    fn put(a: &mut App, what: Place) {
        a.world_mut().write_message(Act::Put(what));
        settle(a);
    }
    fn ball(a: &App) -> (DVec2, Surface, f64) {
        let p = a.world().resource::<Game>().play(0);
        (p.ball.xz(), p.lie, p.to_pin())
    }
    fn pin(a: &App) -> DVec2 {
        a.world().resource::<Game>().map.pin
    }
    /// So hard, straight at the flag.
    fn hit(a: &mut App, power: f64) {
        let mut g = a.world_mut().resource_mut::<Game>();
        g.bags.iter_mut().for_each(|b| b.skill.control = 1.0);
        g.commit(Strike { power, ..default() }, None, fairwhirl_content::golfers::SwingStyle::Smooth);
        to_rest(a);
    }

    #[test]
    fn a_ball_can_lie_anywhere_on_the_range() {
        let mut a = free(true, false);
        let tee = ball(&a);
        assert_eq!(tee.1, Surface::Tee);
        // Nearer step by step, and all the way back to the tee.
        let mut far = vec![tee.2];
        while far.len() < 30 && ball(&a).2 > 2.5 {
            put(&mut a, Place::Far(-1));
            let (at, lie, now) = ball(&a);
            assert!(now < far[far.len() - 1] - 0.5, "{far:?} {now}");
            let ground = a.world().resource::<Game>().map.surface(at.x, at.y);
            assert_eq!(lie, ground);
            far.push(now);
        }
        assert!(far.len() > 8 && far.len() < 20, "{far:?}");
        assert!(far.iter().any(|f| (f - 50.0 * YARD).abs() < 0.5), "{far:?}");
        for _ in 0..far.len() {
            put(&mut a, Place::Far(1));
        }
        assert_eq!((ball(&a), a.world().resource::<Round>().put.ball), (tee, None));
        // Every kind of ground there is about so far from the flag.
        while ball(&a).2 > 28.0 {
            put(&mut a, Place::Far(-1));
        }
        let was = ball(&a).2;
        let mut seen = vec![];
        for _ in 0..ON.len() {
            put(&mut a, Place::On(1));
            seen.push(ball(&a).1);
            assert!((ball(&a).2 - was).abs() < 3.0 * ABOUT as f64);
        }
        assert!(seen.contains(&Surface::Rough) && seen.contains(&Surface::Fairway), "{seen:?}");
    }

    #[test]
    fn ball_and_flag_go_where_somebody_aims() {
        let mut a = free(true, false);
        let home = pin(&a);
        // Towards the green, but short of it.
        let to = home * 0.7;
        let aim = |a: &mut App, at: DVec2| {
            let mut g = a.world_mut().resource_mut::<Game>();
            g.club = Club::Putter;
            let ball = g.play(0).ball.xz();
            g.heading = fairwhirl_content::bot::heading(g.play(0).ball, at);
            g.far = at.distance(ball) - g.play(0).to_pin();
        };
        aim(&mut a, to);
        put(&mut a, Place::Ball);
        assert!(ball(&a).0.distance(to) < 0.01 && ball(&a).1 != Surface::Tee, "{:?}", ball(&a));
        let home = pin(&a);
        aim(&mut a, home);
        put(&mut a, Place::Ball);
        assert!((ball(&a).2 - 1.0).abs() < 0.01 && ball(&a).1 == Surface::Green, "{:?}", ball(&a));
        aim(&mut a, to);
        put(&mut a, Place::Ball);
        // A flag stands on a green only.
        let was = pin(&a);
        aim(&mut a, home * 0.8);
        a.world_mut().write_message(Act::Put(Place::Flag));
        a.update();
        assert_eq!(a.world_mut().resource_mut::<Messages<Toast>>().drain().count(), 1);
        settle(&mut a);
        assert_eq!(pin(&a), was);
        let other = home + DVec2::new(3.0, 2.0);
        aim(&mut a, other);
        put(&mut a, Place::Flag);
        assert!(pin(&a).distance(other) < 1.5 && pin(&a) != was);
        assert!((ball(&a).2 - ball(&a).0.distance(pin(&a))).abs() < 0.01, "the ball knows where the flag is");
        // And there it stays, ball after ball, for the ball too.
        let (at, flag) = (ball(&a).0, pin(&a));
        for _ in 0..3 {
            hit(&mut a, 0.4);
            settle(&mut a);
            assert_eq!((ball(&a).0, pin(&a)), (at, flag));
        }
        let r = a.world().resource::<Round>();
        assert_eq!((r.shots.len(), r.balls().count()), (3, 0), "these are no full shots from the tee");
        assert!(a.world().resource::<Profile>().flags.iter().flatten().all(|f| f.is_none()), "and no marks of a flag");
        put(&mut a, Place::Back);
        assert_eq!((ball(&a).1, pin(&a)), (Surface::Tee, home));
        assert_eq!(a.world().resource::<Game>().target, Target::Flag(3));
    }

    #[test]
    fn a_flag_stands_on_every_part_of_its_green() {
        for range in [true, false] {
            let mut a = free(range, false);
            let home = pin(&a);
            let mut seen = vec![home];
            for i in 1..PARTS.len() {
                put(&mut a, Place::Part(1));
                let at = pin(&a);
                assert_eq!(a.world().resource::<Game>().map.surface(at.x, at.y), Surface::Green, "{range} {}", PARTS[i].0);
                let tee = a.world().resource::<Game>().play(0).facts.tee.xz();
                seen.push(at);
                if i == 3 {
                    assert!(at.distance(tee) > seen[1].distance(tee) + 2.0, "the back is farther than the front");
                }
            }
            assert!((1..6).all(|i| (1..i).all(|k| seen[i].distance(seen[k]) > 1.0)), "{seen:?}");
            put(&mut a, Place::Part(1));
            assert_eq!((pin(&a), a.world().resource::<Round>().put.flag), (home, None), "round and round");
        }
    }

    #[test]
    fn a_short_game_goes_on_until_the_ball_is_in() {
        let mut a = free(true, true);
        let first = ball(&a);
        assert!((CHIP.0 - 1.0 - ABOUT as f64..CHIP.1 + 1.0 + ABOUT as f64).contains(&first.2), "{first:?}");
        assert!(!matches!(first.1, Surface::Tee | Surface::Green | Surface::Water), "{first:?}");
        hit(&mut a, 0.3);
        settle(&mut a);
        let second = ball(&a);
        assert!(second.0 != first.0 && a.world().resource::<Game>().play(0).strokes == 1, "it is played on");
        // In: the next one lies somewhere else.
        a.world_mut().resource_mut::<Game>().plays[0].finished = Some(fairwhirl_core::round::Outcome::Holed);
        a.world_mut().resource_mut::<Game>().go(Stage::Rest);
        settle(&mut a);
        let next = ball(&a);
        let g = a.world().resource::<Game>();
        assert!(g.play(0).strokes == 0 && next.0.distance(first.0) > 0.5 && next.1 != Surface::Tee, "{next:?}");
        // Another place after every ball.
        put(&mut a, Place::Then(1));
        assert_eq!(a.world().resource::<Round>().put.then, Then::Chance);
        let mut seen = vec![next.0];
        for _ in 0..4 {
            hit(&mut a, 0.2);
            settle(&mut a);
            let at = ball(&a).0;
            assert!(seen.iter().all(|s| s.distance(at) > 0.1), "{seen:?}");
            seen.push(at);
        }
    }

    #[test]
    fn another_flag_for_every_ball() {
        let mut a = free(true, false);
        put(&mut a, Place::Then(-1));
        let mut was = pin(&a);
        for _ in 0..4 {
            hit(&mut a, 0.8);
            settle(&mut a);
            let (at, lie, _) = ball(&a);
            assert_eq!((at, lie), (a.world().resource::<Game>().play(0).facts.tee.xz(), Surface::Tee));
            assert_ne!(pin(&a), was);
            was = pin(&a);
        }
        assert_eq!(a.world().resource::<Profile>().settings.field.flag, 3, "what was chosen stays as it was");
    }

    #[test]
    fn a_hole_is_practised_from_any_place() {
        let mut a = free(false, false);
        assert_eq!(ball(&a).1, Surface::Tee);
        while ball(&a).2 > 101.0 * YARD {
            put(&mut a, Place::Far(-1));
        }
        let (at, ..) = ball(&a);
        put(&mut a, Place::Then(-1));
        assert_eq!(a.world().resource::<Round>().put.then, Then::Again);
        for _ in 0..2 {
            hit(&mut a, 0.6);
            settle(&mut a);
            assert_eq!(ball(&a).0, at, "from the same place again");
        }
        let me = a.world().resource::<Profile>();
        assert!(me.progress.bests.screen.courses.is_empty() && me.history.is_empty(), "practice sets no marks");
    }
}
