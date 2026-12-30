// SPDX-License-Identifier: Apache-2.0
//! The games and drills of the range, on top of a round there: what a ball is aimed at, what it is worth and who comes next.
//! The rules themselves are in `fairwhirl_core::games`.

use super::{Feeling, Game, Live, Moment, Stage};
use crate::app::{Player, Profile, Round, Toast, ToastKind};
use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, block_on, poll_once},
};
use fairwhirl_content::{
    HoleMap,
    bot::{self, Bag},
};
use fairwhirl_core::{
    Club, Sim, Surface,
    bag::CLUBS,
    flight::Air,
    games::{Best, Contest, Drill, FULL, Grade, SHORE, Sport, Try},
    ground::Ground,
    round::{HolePlay, Outcome},
};
use glam::{DVec2, DVec3};
use std::sync::Arc;

/// What a game needs beside its sheets while it is played.
#[derive(Default)]
pub struct Bout {
    /// Who plays the next ball, and none of them once it is over. Only set in a game.
    pub next: Option<Option<usize>>,
    /// The boat somebody aims at.
    pub boat: Option<u32>,
    /// Where it is, and the heading to it.
    pub goal: Option<DVec2>,
    base: f64,
    /// There is no hole for a ball to fall into.
    pub open: bool,
    /// Seconds of the game when the ball left.
    left: f64,
    /// What the ball in the air has hit, once it is down.
    hit: Option<Option<u32>>,
    /// Club and line of everybody's last ball, where all of them go to the same place.
    held: Vec<Option<(Club, f64)>>,
}

/// The game of a round that has just begun.
pub fn begin(what: Option<(Sport, Grade)>, players: &[Player], with_sensor: bool, seed: u64, step: f64) -> Option<Contest> {
    let real: Vec<bool> = players.iter().map(|p| with_sensor && p.real).collect();
    what.map(|(sport, grade)| Contest::new(sport, grade, &real, seed, step))
}

/// Where this player aims at next. None if they aim there already.
fn mark(map: &HoleMap, c: &Contest, turn: usize) -> Option<DVec2> {
    let ball = c.sheets[turn].balls.len();
    let at = match c.sport {
        Sport::Rings => c.rings(ball).mid,
        Sport::Boats => {
            let (near, far) = c.grade.boats();
            SHORE - DVec2::X * (near + far) * 0.5
        }
        // Their flags are those of the range.
        Sport::Pin | Sport::Drive => return None,
        Sport::Approach | Sport::Zone | Sport::Chips | Sport::Putts => {
            let d = c.drill(ball)?;
            map.place_on(d.green, d.spot)
        }
    };
    (map.pin.distance(at) > 0.01).then_some(at)
}

/// Where the ball of a drill lies, on a map with its flag.
fn lies(map: &HoleMap, d: &Drill) -> (DVec3, Surface) {
    let back = -map.pin.normalize_or(DVec2::NEG_Y);
    let on = |s: Surface, more: usize| map.lie_near(back, d.far, d.turn, s, more);
    let p = on(d.on, 14).or_else(|| on(Surface::Fairway, 14)).unwrap_or(map.pin + back * d.far);
    (DVec3::new(p.x, map.height(p.x, p.y), p.y), map.surface(p.x, p.y))
}

/// Club, power and line for a ball that is to come down on a place that lies much lower. Real balls are hit in full.
fn plan(map: &HoleMap, ball: DVec3, bag: &Bag, air: Air, goal: DVec2, full: bool) -> bot::Plan {
    let straight = bot::heading(ball, goal);
    let want = goal.distance(ball.xz());
    let land = |club: Club, power: f64, heading: f64| {
        let mut sim = Sim::new(ball, bag.launch(club, power, Surface::Tee, default()), heading, air, None);
        while sim.landed.is_none() && !sim.ball.phase.done() {
            sim.step(map, &mut |_| {});
        }
        let at = sim.landed.unwrap_or(sim.ball.pos).xz() - ball.xz();
        let to = DVec2::new(straight.sin(), -straight.cos());
        (at.dot(to), at.dot(DVec2::new(-to.y, to.x)))
    };
    let clubs: Vec<(Club, f64)> =
        Club::ALL[..CLUBS].iter().rev().filter(|c| bag.carries(**c)).map(|c| (*c, land(*c, 1.0, straight).0)).collect();
    let near = |a: &&(Club, f64), b: &&(Club, f64)| (a.1 - want).abs().total_cmp(&(b.1 - want).abs());
    let enough = if full { None } else { clubs.iter().find(|c| c.1 >= want) };
    let club = enough.or_else(|| clubs.iter().min_by(near)).map_or(Club::Sand, |c| c.0);
    let (mut low, mut high) = (0.05, 1.0);
    for _ in 0..if full { 0 } else { 9 } {
        let mid = (low + high) * 0.5;
        if land(club, mid, straight).0 < want { low = mid } else { high = mid }
    }
    let (far, off) = land(club, high, straight);
    let target = DVec3::new(goal.x, map.height(goal.x, goal.y).max(0.0), goal.y);
    bot::Plan { club, power: high, heading: straight - off.atan2(far.max(1.0)), target }
}

/// The advice for the next ball of a player: like that of any hole, but for the boats.
pub fn advice(map: &HoleMap, play: (DVec3, Surface), bag: &Bag, air: Air, goal: Option<DVec2>, full: bool) -> bot::Plan {
    match goal {
        Some(goal) => plan(map, play.0, bag, air, goal, full),
        None => bot::plan(map, play.0, play.1, bag, air, full),
    }
}

impl Bout {
    fn aim(&mut self, c: &Contest, play: &mut HolePlay) {
        if c.sport != Sport::Boats {
            return;
        }
        let far = |n: u32| c.fleet.iter().find(|b| b.number == n).map_or(f64::MAX, |b| c.boat(*b).0.distance(SHORE));
        if !self.boat.is_some_and(|n| c.afloat().any(|b| b.number == n)) {
            self.boat = c.afloat().map(|b| b.number).min_by(|a, b| far(*a).total_cmp(&far(*b)));
        }
        if let Some(b) = c.fleet.iter().find(|b| Some(b.number) == self.boat) {
            let at = c.boat(*b).0;
            (self.goal, play.facts.pin) = (Some(at), at);
            self.base = bot::heading(play.ball, at);
        }
    }
    /// How far the boat has gone to a side since the caddie began to think about this.
    pub fn sailed(&self, ball: DVec3, p: &bot::Plan) -> f64 {
        self.goal.map_or(0.0, |_| self.base - bot::heading(ball, p.target.xz()))
    }
    /// The ball leaves now, at this time of the game.
    pub fn leaves(&mut self, round: &mut Round, club: Club, heading: f64) {
        let Some(c) = &mut round.contest else { return };
        (self.left, self.hit) = (c.time, None);
        c.sheets[round.turn].begun = true;
        self.held.resize(c.sheets.len(), None);
        self.held[round.turn] = matches!(c.sport, Sport::Pin | Sport::Drive).then_some((club, heading));
    }
    /// The boats sail on for as long as the ball flies, and one of them may be where it comes down.
    fn fly(&mut self, c: &mut Contest, l: &Live) {
        if self.hit.is_none() && (l.sim.landed.is_some() || l.sim.ball.phase.done()) {
            c.pass((self.left + l.land_time.min(l.sim.time) - c.time).max(0.0));
            self.hit = Some(c.splash(l.sim.landed.unwrap_or(l.sim.ball.pos).xz()));
        }
        c.pass((self.left + l.sim.time - c.time).max(0.0));
    }
}

impl Game {
    /// Where somebody plays to: the flag, the rings or a boat.
    pub fn goal(&self) -> DVec3 {
        let p = self.bout.goal.unwrap_or(self.map.pin);
        let y = self.map.height(p.x, p.y);
        DVec3::new(p.x, if self.bout.goal.is_some() { y.max(0.0) } else { y }, p.y)
    }

    /// How much higher that lies.
    pub fn rise(&self, play: &HolePlay) -> f64 {
        self.goal().y - play.ball.y
    }

    /// A new ball for a player of a game.
    fn tee_up(&mut self, c: &Contest, turn: usize) {
        let mut facts = self.plays[turn].facts;
        if c.sport == Sport::Boats {
            facts.tee = DVec3::new(SHORE.x, self.map.height(SHORE.x, SHORE.y), SHORE.y);
        } else {
            facts.pin = self.map.pin;
        }
        let mut play = HolePlay::new(facts);
        if let Some(d) = c.drill(c.sheets[turn].balls.len()) {
            (play.ball, play.lie) = lies(&self.map, &d);
        }
        self.bout.aim(c, &mut play);
        self.plays[turn] = play;
    }

    /// The first ball of a game, on the ground as it was made.
    pub fn enter(&mut self, c: &Contest) {
        let turn = c.turn().unwrap_or(0);
        if let Some(at) = mark(&self.map, c, turn) {
            self.map = Arc::new(self.map.aimed(at));
        }
        self.bout = Bout { next: Some(c.turn()), open: c.sport != Sport::Pin && !c.sport.is_drill(), ..default() };
        (0..self.plays.len()).for_each(|i| self.tee_up(c, i));
    }

    /// Who plays after the ball in the air, for real balls that are hit before it lies still.
    pub fn foresee_game(&mut self, round: &Round) {
        let Some(mut c) = round.contest.clone() else { return };
        c.sheets[round.turn].balls.push(Try::default());
        self.after = Some(c.turn().map(|t| {
            let next = c.drill(c.sheets[t].balls.len());
            let (far, lie) = next.map_or((self.plays[t].to_pin(), Surface::Tee), |d| (d.far, d.on));
            (t, lie, self.bag(t).club_for(far, lie))
        }));
    }

    /// Time goes on for the boats, and for whoever shoots at them.
    pub fn sail(&mut self, round: &mut Round, dt: f64) {
        let Some(c) = round.contest.as_mut().filter(|c| c.sport == Sport::Boats) else { return };
        let turn = round.turn;
        match (self.stage, &self.live) {
            (Stage::Flight, Some(l)) => self.bout.fly(c, l),
            _ => c.pass(dt),
        }
        let sheet = &mut c.sheets[turn];
        if matches!(self.stage, Stage::Aim | Stage::Swing) && sheet.begun {
            sheet.left = (sheet.left - dt).max(0.0);
        }
        if self.stage == Stage::Aim {
            // The line stays as far beside the boat as the player has turned it.
            let (was, boat) = (self.bout.base, self.bout.boat);
            self.bout.aim(c, &mut self.plays[turn]);
            self.heading += if boat == self.bout.boat { self.bout.base - was } else { 0.0 };
            if boat != self.bout.boat {
                self.heading = self.bout.base;
            }
        }
    }

    /// Another boat, to the left or to the right of this one.
    pub fn other_boat(&mut self, round: &Round, by: i32) {
        let Some(c) = &round.contest else { return };
        let mut all: Vec<_> = c.afloat().map(|b| (b.number, bot::heading(self.plays[round.turn].ball, c.boat(b).0))).collect();
        all.sort_by(|a, b| a.1.total_cmp(&b.1));
        let Some(i) = all.iter().position(|b| Some(b.0) == self.bout.boat) else { return };
        self.bout.boat = Some(all[(i as i32 + by).rem_euclid(all.len() as i32) as usize].0);
        self.bout.aim(c, &mut self.plays[round.turn]);
        self.heading = self.bout.base;
        (self.chosen, self.advice, self.far) = (None, None, 0.0);
        self.ask_caddie(round);
        self.go(Stage::Aim);
    }

    /// The caddie thinks about the boat that was chosen.
    fn ask_caddie(&mut self, round: &Round) {
        if round.plan.house.bare {
            return;
        }
        let (map, bag, air, full) = (self.map.clone(), self.bag(round.turn).clone(), self.air, round.real());
        let (play, goal) = (self.play(round.turn), self.bout.goal);
        let at = (play.ball, play.lie);
        self.thinking = Some(AsyncComputeTaskPool::get().spawn(async move { (advice(&map, at, &bag, air, goal, full), None) }));
    }

    /// The ball has stopped: what it is worth goes on the sheet. Says how that feels.
    pub fn judge(&mut self, round: &mut Round, l: &Live, outcome: Outcome) -> Feeling {
        let turn = round.turn;
        let Some(c) = &mut round.contest else { return Feeling::Calm };
        let end = l.sim.ball.pos.xz();
        let land = l.sim.landed.map_or(end, |p| p.xz());
        let lost = matches!(outcome, Outcome::Water | Outcome::OutOfBounds);
        if c.sport == Sport::Boats {
            self.bout.fly(c, l);
        }
        let ball = match c.sport {
            Sport::Rings => Try { points: c.rings(c.sheets[turn].balls.len()).points(land, end), metres: None },
            Sport::Boats => Try { points: self.bout.hit.flatten().is_some() as u32, metres: None },
            Sport::Drive => Try { points: 0, metres: (!lost && c.lane().holds(end)).then(|| end.distance(l.before.xz())) },
            Sport::Pin if outcome == Outcome::Holed => Try { points: 0, metres: Some(0.0) },
            Sport::Pin => Try { points: 0, metres: (!lost).then(|| end.distance(self.map.pin)) },
            Sport::Approach | Sport::Zone | Sport::Chips | Sport::Putts => {
                let left = end.distance(self.map.pin);
                match c.drill(c.sheets[turn].balls.len()) {
                    _ if outcome == Outcome::Holed => Try { points: FULL, metres: Some(0.0) },
                    Some(d) if !lost => Try { points: d.points(left), metres: Some(left) },
                    _ => Try::default(),
                }
            }
        };
        let before = c.score(turn);
        c.sheets[turn].balls.push(ball);
        c.sheets[turn].helped |= l.helped;
        let first = c.places().iter().filter(|p| p.1 == 1).count() == 1 && c.places()[0].0 == turn;
        let feeling = match (c.sport, ball.points, ball.metres) {
            (Sport::Rings, 50, _) | (Sport::Boats, 1.., _) => Feeling::Thrilled,
            (Sport::Rings, 25, _) => Feeling::Pleased,
            (Sport::Rings, 0, _) => Feeling::Cross,
            (Sport::Rings | Sport::Boats, ..) => Feeling::Calm,
            (s, points, _) if s.is_drill() => match points {
                0 => Feeling::Cross,
                80.. => Feeling::Thrilled,
                50.. => Feeling::Pleased,
                _ => Feeling::Calm,
            },
            (_, _, None) => Feeling::Cross,
            _ if c.score(turn) == before => Feeling::Calm,
            _ if first && before.is_some() => Feeling::Thrilled,
            _ => Feeling::Pleased,
        };
        let next = c.turn();
        self.bout.next = Some(next);
        if let Some(map) = next.and_then(|t| ground_later(&self.map, c, t)) {
            self.turning = Some(map);
        }
        feeling
    }

    /// The next ball, once it is time for it. False while the ground for it is not ready, or nobody has one left.
    pub fn next_ball<'a>(
        &mut self,
        round: &mut Round,
        who: impl Fn(u64) -> Option<&'a Profile>,
        moments: &mut MessageWriter<Moment>,
    ) -> bool {
        if let Some(t) = &mut self.turning {
            let Some(map) = block_on(poll_once(t)) else { return false };
            (self.turning, self.map) = (None, map);
        }
        let Some(c) = &mut round.contest else { return false };
        let turn = c.turn();
        self.bout.next = Some(turn);
        let Some(turn) = turn else { return false };
        if c.sport == Sport::Boats && turn != round.turn {
            c.sail();
            self.bout.boat = None;
        }
        self.tee_up(&c.clone(), turn);
        self.next_shot(round, who, moments);
        let held = self.bout.held.get(turn).copied().flatten();
        self.kept = held.is_some();
        if let Some((club, heading)) = held {
            (self.club, self.heading) = (club, heading);
            self.same = (club != Club::Putter).then_some(club);
        }
        true
    }
}

fn ground_later(map: &Arc<HoleMap>, c: &Contest, turn: usize) -> Option<bevy::tasks::Task<Arc<HoleMap>>> {
    let (map, at) = (map.clone(), mark(map, c, turn)?);
    Some(AsyncComputeTaskPool::get().spawn(async move { Arc::new(map.aimed(at)) }))
}

/// It is over: whoever was never better has a new best mark.
pub fn finish(round: &mut Round, profile: &mut Profile, roster: &mut crate::roster::Roster, toasts: &mut MessageWriter<Toast>) {
    let Some(c) = &mut round.contest else { return };
    for (i, p) in round.players.iter().enumerate() {
        let (score, sheet) = (c.score(i), &mut c.sheets[i]);
        let Some(score) = score.filter(|_| !sheet.helped) else { continue };
        let Some(who) = roster.edit(profile, p.who).filter(|p| !p.guest) else { continue };
        if who.games.add(Best { sport: c.sport, grade: c.grade, real: sheet.real, score }) {
            sheet.best = true;
            let title = if round.players.len() > 1 { format!("{}: a new best", p.name) } else { "Your new best".into() };
            toasts.write(Toast { kind: ToastKind::Record, title, text: format!("{}, {}", c.sport.label(), c.grade.label()) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::steps::{
            advance,
            tests::{app, numbers, real, stage, to_rest},
            think,
        },
        *,
    };
    use crate::app::{Act, Book, Hud, Mode, Screen};
    use fairwhirl_content::course::{RANGE_AT, the_range};
    use fairwhirl_core::{Rng, help::Power, round::Tees};

    fn land() -> HoleMap {
        HoleMap::new(&the_range().holes[0], 3, 0)
    }

    /// A game on the range with so many players.
    fn game(sport: Sport, grade: Grade, n: u64, sensor: bool) -> App {
        let mut a = app(sensor, None);
        a.add_systems(Update, think.before(advance));
        a.insert_state(Screen::Play);
        (1..n)
            .for_each(|i| a.world_mut().resource_mut::<crate::roster::Roster>().others.push(Profile { id: 5 + i, ..default() }));
        let bag = Bag::new(a.world().resource::<Book>().golfers[0].skill(1));
        let mut round = a.world_mut().resource_mut::<Round>();
        (round.plan.mode, round.plan.course, round.plan.contest) = (Mode::Range, RANGE_AT, Some((sport, grade)));
        let me = round.players[0].clone();
        (1..n).for_each(|i| round.players.push(Player { who: 5 + i, ..me.clone() }));
        round.contest = begin(Some((sport, grade)), &round.players, sensor, 11, 5.0);
        let c = round.contest.clone().unwrap();
        let map = Arc::new(if sport == Sport::Drive { land().toward(6) } else { land().toward(grade.flag().0) });
        let n = n as usize;
        let mut g = Game::new(map, vec![bag; n], &vec![Tees::Back; n], Air::default(), Rng::new(3));
        g.enter(&c);
        a.insert_resource(g);
        to_aim(&mut a);
        a
    }
    /// Until somebody can hit, or it is over.
    fn to_aim(a: &mut App) -> bool {
        for _ in 0..4000 {
            a.update();
            // The tasks work beside it.
            std::thread::sleep(std::time::Duration::from_micros(200));
            if *a.world().resource::<State<Screen>>().get() == Screen::Results {
                return false;
            }
            if stage(a) != Stage::Aim {
                continue;
            }
            // On a busy computer the caddie takes longer, but no time of the game.
            while let Some(t) = &a.world().resource::<Game>().thinking
                && !t.is_finished()
            {
                std::thread::sleep(std::time::Duration::from_micros(200));
            }
            if a.world().resource::<Game>().thinking.is_none() {
                return true;
            }
        }
        panic!("{:?}", stage(a));
    }
    /// As the caddie says, and exactly so.
    fn swing(a: &mut App) {
        let mut g = a.world_mut().resource_mut::<Game>();
        g.bags.iter_mut().for_each(|b| b.skill.control = 1.0);
        let power = g.guide(0);
        g.commit(fairwhirl_core::swing::Strike { power, ..default() }, None, fairwhirl_content::golfers::SwingStyle::Smooth);
        to_rest(a);
    }
    fn contest(a: &App) -> Contest {
        a.world().resource::<Round>().contest.clone().unwrap()
    }

    #[test]
    fn ten_rings_one_after_the_other_and_then_the_sum() {
        let mut a = game(Sport::Rings, Grade::Easy, 1, false);
        let mut mids = Vec::new();
        for ball in 0..10 {
            let g = a.world().resource::<Game>();
            let mid = contest(&a).rings(ball).mid;
            assert_eq!(
                (g.map.pin, g.play(0).facts.pin, g.play(0).ball.xz()),
                (mid, mid, g.play(0).facts.tee.xz()),
                "ball {ball}"
            );
            assert!(mids.iter().all(|m: &DVec2| m.distance(mid) > 1.0));
            mids.push(mid);
            swing(&mut a);
            assert_eq!(contest(&a).sheets[0].balls.len(), ball + 1);
            assert!(!a.world().resource::<Game>().can_undo(a.world().resource::<Round>()), "nothing is taken back");
            assert_eq!(to_aim(&mut a), ball < 9);
        }
        let c = contest(&a);
        let sum = c.score(0).unwrap();
        assert!(sum > 100.0, "the caddie knows the way: {sum}");
        assert!(c.sheets[0].best);
        assert_eq!(a.world().resource::<Profile>().games.of(Sport::Rings, Grade::Easy, false), Some(sum));
    }

    /// Each ball of a drill lies on what was asked for, as far from the flag as it should, and everybody can hit it there.
    #[test]
    fn the_balls_of_a_drill_lie_well() {
        let land = land();
        let (mut all, mut on) = (0, 0);
        for sport in Sport::DRILLS {
            for grade in Grade::ALL {
                for seed in 0..6 {
                    let c = Contest::new(sport, grade, &[false], seed, 5.0);
                    for i in 0..10 {
                        let d = c.drill(i).unwrap();
                        let map = land.aimed(land.place_on(d.green, d.spot));
                        assert_eq!(map.surface(map.pin.x, map.pin.y), Surface::Green, "{sport:?} {grade:?} {seed} {i}");
                        let (at, lie) = lies(&map, &d);
                        let far = at.xz().distance(map.pin);
                        assert!((far - d.far).abs() < 14.5, "{sport:?} {grade:?} {seed} {i}: {far} for {}", d.far);
                        assert!(!matches!(lie, Surface::Water | Surface::Path | Surface::Rock), "{lie:?}");
                        assert!(!map.out_of_bounds(at.x, at.z) && (sport == Sport::Putts) == (lie == Surface::Green), "{lie:?}");
                        all += 1;
                        on += (lie == d.on) as usize;
                    }
                }
            }
        }
        assert!(on * 20 > all * 19, "{on} of {all} on the ground they are meant for");
    }

    #[test]
    fn they_take_turns_and_everybody_keeps_club_and_line() {
        let mut a = game(Sport::Pin, Grade::Medium, 2, false);
        for ball in 0..10 {
            let turn = a.world().resource::<Round>().turn;
            assert_eq!(turn, ball % 2);
            let mut g = a.world_mut().resource_mut::<Game>();
            let mine = [(Club::Iron8, 0.02), (Club::Iron6, -0.03)][turn];
            if ball < 2 {
                (g.club, g.heading) = mine;
            }
            assert_eq!((g.club, g.heading), mine, "ball {ball}");
            swing(&mut a);
            assert_eq!(to_aim(&mut a), ball < 9);
        }
        let c = contest(&a);
        let best = |i: usize| c.sheets[i].balls.iter().filter_map(|b| b.metres).fold(f64::MAX, f64::min);
        assert_eq!([c.score(0), c.score(1)], [Some(best(0)), Some(best(1))]);
        // Each into their own book.
        let of = |p: &Profile| p.games.of(Sport::Pin, Grade::Medium, false);
        let r = a.world().resource::<crate::roster::Roster>();
        let me = a.world().resource::<Profile>();
        for i in 0..2 {
            let p = r.find(me, 5 + i as u64).unwrap();
            assert_eq!(of(p), c.score(i));
        }
    }

    #[test]
    fn a_long_drive_counts_on_the_painted_fairway_only() {
        let mut a = game(Sport::Drive, Grade::Hard, 1, false);
        for ball in 0..5 {
            let mut g = a.world_mut().resource_mut::<Game>();
            assert_eq!(g.club, Club::Driver);
            // The first one far to the side.
            g.heading = if ball == 0 { 0.4 } else { 0.0 };
            swing(&mut a);
            let t = contest(&a).sheets[0].balls[ball];
            assert_eq!(t.metres.is_some(), ball > 0, "{t:?}");
            to_aim(&mut a);
        }
        assert!(contest(&a).score(0).unwrap() > 150.0);
    }

    #[test]
    fn boats_are_sunk_until_the_time_is_up() {
        for grade in Grade::ALL {
            let mut a = game(Sport::Boats, grade, 1, false);
            assert_eq!(a.world().resource::<Game>().play(0).ball.xz(), SHORE);
            // The time begins with the first ball.
            (0..60).for_each(|_| a.update());
            assert_eq!(contest(&a).sheets[0].left, 90.0);
            let mut balls = 0;
            loop {
                swing(&mut a);
                balls += 1;
                if !to_aim(&mut a) {
                    break;
                }
                // Somebody takes five seconds for each.
                (0..300).for_each(|_| a.update());
                if stage(&a) != Stage::Aim && !to_aim(&mut a) {
                    break;
                }
            }
            let c = contest(&a);
            let hit = c.score(0).unwrap();
            assert!((15..=19).contains(&balls), "{balls} balls");
            assert!(grade == Grade::Hard || hit >= balls as f64 * 0.7, "{grade:?}: {hit} of {balls}");
            let me = a.world().resource::<Profile>();
            assert_eq!(me.games.of(Sport::Boats, grade, false), (hit > 0.0).then_some(hit));
            assert!(a.world().resource::<Round>().shots.is_empty(), "no club flies as far down there as on the range");
        }
    }

    #[test]
    fn another_boat_is_one_press_away() {
        let mut a = game(Sport::Boats, Grade::Medium, 1, false);
        let mut seen = vec![a.world().resource::<Game>().bout.boat.unwrap()];
        for _ in 0..3 {
            a.world_mut().write_message(Act::Hole(1));
            to_aim(&mut a);
            let g = a.world().resource::<Game>();
            let boat = g.bout.boat.unwrap();
            let c = contest(&a);
            let at = c.boat(*c.fleet.iter().find(|b| b.number == boat).unwrap()).0;
            assert!(g.goal().xz().distance(at) < 0.1);
            assert!((g.heading - bot::heading(g.play(0).ball, at)).abs() < 0.05);
            seen.push(boat);
        }
        assert_eq!(seen[0], seen[3], "round and round");
        seen.pop();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 3);
    }

    /// However long the caddie thinks, the line is as far beside the boat as it was meant to be.
    #[test]
    fn a_slow_caddie_aims_at_where_the_boat_is_now() {
        let mut a = game(Sport::Boats, Grade::Hard, 1, false);
        a.world_mut().write_message(Act::Hole(1));
        a.update();
        let slow = a.world_mut().resource_mut::<Game>().thinking.take();
        assert!(slow.is_some());
        let before = a.world().resource::<Game>().bout.base;
        (0..120).for_each(|_| a.update());
        a.world_mut().resource_mut::<Game>().thinking = slow;
        to_aim(&mut a);
        let g = a.world().resource::<Game>();
        let (p, ball) = (g.advice.unwrap(), g.play(0).ball);
        assert!((g.bout.base - before).abs() > 0.004, "it has sailed on");
        assert!((g.heading - g.bout.base - (p.heading - bot::heading(ball, p.target.xz()))).abs() < 1e-9);
    }

    /// Wherever a boat is, it is at sea, the caddie knows the way to it, and nothing but air lies between.
    #[test]
    fn every_boat_can_be_hit() {
        let map = land();
        let ball = DVec3::new(SHORE.x, map.height(SHORE.x, SHORE.y), SHORE.y);
        assert_eq!(map.surface(SHORE.x, SHORE.y), Surface::Tee);
        for q in [DVec2::X * 9.0, DVec2::X * -4.0, DVec2::Y * 6.0, DVec2::Y * -6.0] {
            let y = map.height(SHORE.x + q.x, SHORE.y + q.y);
            assert!((y - ball.y).abs() < 0.3, "room for whoever stands there, {q}: {y}");
        }
        let bag = Bag::new(fairwhirl_content::golfers()[0].skill(1));
        for grade in Grade::ALL {
            for seed in 0..12 {
                let mut c = Contest::new(Sport::Boats, grade, &[false], seed, 5.0);
                c.pass(seed as f64 * 3.7);
                for b in c.fleet.clone() {
                    let at = c.boat(b).0;
                    for turn in 0..8 {
                        let q = at + DVec2::from_angle(turn as f64 * 0.785) * 6.0;
                        assert!(map.water(q.x, q.y).is_some(), "{grade:?} {seed}: {q}");
                    }
                    let p = plan(&map, ball, &bag, Air::default(), at, false);
                    let mut sim =
                        Sim::new(ball, bag.launch(p.club, p.power, Surface::Tee, default()), p.heading, Air::default(), None);
                    sim.finish(&map);
                    let off = sim.landed.unwrap().xz().distance(at);
                    assert!(off < grade.hull() * 0.4, "{grade:?} {seed}: {off} with {:?} {}", p.club, p.power);
                }
            }
        }
    }

    /// No edge of the ground hides a boat from whoever plays, on the screen or with a monitor.
    #[test]
    fn every_boat_can_be_seen() {
        use crate::{director, eyes};
        let map = land();
        let ball = DVec3::new(SHORE.x, map.height(SHORE.x, SHORE.y), SHORE.y).as_vec3();
        for grade in Grade::ALL {
            for seed in 0..12 {
                let mut c = Contest::new(Sport::Boats, grade, &[false], seed, 5.0);
                c.pass(seed as f64 * 3.7);
                for b in c.fleet.clone() {
                    let at = c.boat(b).0;
                    let at = Vec3::new(at.x as f32, 0.8, at.y as f32);
                    let f = (at - ball).with_y(0.0).normalize();
                    let shapes = [16.0 / 9.0, 20.0 / 9.0, 4.0 / 3.0, 9.0 / 19.5];
                    let views = shapes.iter().flat_map(|w| {
                        let screen = [false, true].map(|left| director::behind(&map, ball, f, left, false, *w));
                        screen.into_iter().chain([eyes::address(&map, ball, at, f, false)]).map(|v| (*w, v))
                    });
                    for (wide, v) in views {
                        let on = v.sees(at, wide).is_some_and(|p| p.abs().max_element() < 0.95);
                        assert!(on && director::sees(&map, v.eye, at), "{grade:?} {seed}, {wide}: {at} from {}", v.eye);
                    }
                }
            }
        }
    }

    /// A real ball is hit as soon as somebody is ready, while the one before still flies: it belongs to whoever is next.
    #[test]
    fn a_real_ball_goes_to_whoever_is_next() {
        let mut a = game(Sport::Pin, Grade::Easy, 2, true);
        for ball in 0..10 {
            real(&mut a, numbers(70.0, 30.0, 7000.0, 60.0));
            (0..40).for_each(|_| a.update());
            assert_eq!(contest(&a).sheets.iter().map(|s| s.balls.len()).sum::<usize>(), ball, "one flies");
        }
        to_rest(&mut a);
        // One too many is not played any more.
        assert!(!to_aim(&mut a));
        let c = contest(&a);
        assert!(c.sheets.iter().all(|s| s.balls.len() == 5 && s.real));
        assert!(a.world().resource::<Profile>().games.of(Sport::Pin, Grade::Easy, true).is_some());
    }

    #[test]
    fn a_ball_with_help_is_marked_and_no_record() {
        let run = |power: Power, bare: bool| {
            let mut a = game(Sport::Pin, Grade::Medium, 1, true);
            a.world_mut().resource_mut::<Profile>().settings.help.power = power;
            a.world_mut().resource_mut::<Round>().plan.house.bare = bare;
            for _ in 0..5 {
                real(&mut a, numbers(100.0, 20.0, 6500.0, 80.0));
                (0..10).for_each(|_| a.update());
                to_rest(&mut a);
                to_aim(&mut a);
            }
            let (c, r) = (contest(&a), a.world().resource::<Round>());
            let me = a.world().resource::<Profile>();
            let marks = me.progress.bests.sensor.carry.len() + me.games.0.len();
            (c.sheets[0].helped, r.balls().count(), r.shots[0].shot.carry, marks, r.log.due.len())
        };
        let (own, more, all) = (run(Power::Off, false), run(Power::More, false), run(Power::More, true));
        assert_eq!((own.0, own.1, own.4), (false, 5, 5));
        assert!(own.3 > 0);
        assert_eq!((more.0, more.1, more.3, more.4), (true, 0, 0, 0));
        assert!(more.2 > own.2 * 1.1);
        // One switch for everybody.
        assert_eq!((all.0, all.2), (false, own.2));
    }

    #[test]
    fn nothing_is_heavy_while_somebody_aims_at_a_boat() {
        let mut a = game(Sport::Boats, Grade::Hard, 1, false);
        assert!(a.world().resource::<Hud>().left.is_none(), "report does not run here");
        let before = a.world().resource::<Game>().heading;
        swing(&mut a);
        to_aim(&mut a);
        let g = a.world().resource::<Game>();
        let (boat, from) = (g.bout.boat, g.heading);
        (0..60).for_each(|_| a.update());
        let g = a.world().resource::<Game>();
        assert!(g.bout.boat == boat && g.heading != from && g.heading != before, "the line goes with it");
    }
}
