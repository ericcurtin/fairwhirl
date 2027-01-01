// SPDX-License-Identifier: Apache-2.0
//! Match play, and the golfer whom the computer plays in it.
//!
//! He sits in the round like a guest: same tee, wind and pin, the same flight, and a book that nobody keeps. Each of his
//! shots comes from the seed of the round, the hole and how many he has hit, so it neither knows what the others do nor
//! changes when a round goes on after the game was ended. It is worked out beside the game while somebody else plays.

use super::{Game, tee_lift};
use crate::app::{Bot, Mode, Plan, Profile, Round, SensorKind};
use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use fairwhirl_content::bot::{self, Hands, Swing};
use fairwhirl_core::{
    Club, Ground, Rng, Sim, Surface,
    round::{HolePlay, HoleResult, Outcome, Putting, match_status},
};
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// His number among the players. Nobody else gets one like it.
pub const ID: u64 = u64::MAX - 1;
/// The level at which every rival plays. The rest is form.
pub const LEVEL: u32 = 10;

/// A shot, and how the hole stands after it.
#[derive(Clone, Debug)]
pub struct Shot {
    pub swing: Swing,
    pub after: HolePlay,
}

/// What he has thought of so far.
#[derive(Default)]
pub struct Mind {
    task: Option<Task<Vec<Shot>>>,
    /// The next shot, or all of his putts.
    shots: Vec<Shot>,
    /// Strokes he had when he began to think.
    of: Option<u32>,
}

/// How a match stands, seen by the first player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Duel {
    /// Holes up, or down below 0.
    pub up: i32,
    pub left: usize,
    /// Nobody can change it any more.
    pub over: bool,
    /// Holes of a play-off.
    #[serde(default)]
    pub extra: usize,
}

impl Duel {
    /// None while nobody plays against anybody.
    pub fn of(r: &Round) -> Option<Self> {
        let [a, b] = r.players.as_slice() else { return None };
        let of = |h: &[HoleResult]| h.iter().map(|h| h.score).collect::<Vec<_>>();
        let (x, y) = (of(&a.card.holes), of(&b.card.holes));
        let n = x.len().min(y.len());
        let (mut up, mut over) = match_status(&x[..n], &y[..n], r.plan.holes);
        let extra = a.extra.len().min(b.extra.len());
        if over && up == 0 {
            // The first hole that somebody wins.
            let won = a.extra.iter().zip(&b.extra).map(|(x, y)| (y.score as i32 - x.score as i32).signum()).find(|w| *w != 0);
            (up, over) = (won.unwrap_or(0), won.is_some() || r.agreed);
        }
        r.plan.duel.then_some(Self { up, left: r.plan.holes.saturating_sub(n), over, extra })
    }

    /// For the small tag beside the hole.
    pub fn words(self) -> String {
        if self.plays_off() {
            return "Play-off".into();
        }
        let left = match self.left {
            0 => String::new(),
            n => format!(", {n} to play"),
        };
        match self.up {
            0 => format!("All square{left}"),
            n if n > 0 => format!("{n} up{left}"),
            n => format!("{} down{left}", -n),
        }
    }

    /// The same for a picture held upright.
    pub fn short(self) -> String {
        if self.plays_off() {
            return "Play-off".into();
        }
        let left = if self.left == 0 { String::new() } else { format!(", {} left", self.left) };
        match self.up {
            0 => format!("Square{left}"),
            n => format!("{} {}{left}", n.abs(), if n > 0 { "up" } else { "down" }),
        }
    }

    fn plays_off(self) -> bool {
        self.left == 0 && (!self.over || self.extra > 0 && self.up != 0)
    }

    /// "3 & 2", or "1 up" when it went to the last hole.
    pub fn result(self) -> String {
        if self.extra > 0 {
            return format!("on extra hole {}", self.extra);
        }
        if self.left > 0 { format!("{} & {}", self.up.abs(), self.left) } else { format!("{} up", self.up.abs()) }
    }
}

/// How it ended, kept after the rival has gone home.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ended {
    pub duel: Duel,
    /// How many holes it was to go over.
    pub holes: usize,
    /// The other one.
    pub name: String,
    pub golfer: String,
}

impl Ended {
    pub fn words(&self, me: &str) -> String {
        let how = if self.duel.extra > 0 { " " } else { ", " }.to_string() + &self.duel.result();
        match self.duel.up {
            0 => format!("Halved with {}", self.name),
            n if n > 0 => format!("{me} beats {}{how}", self.name),
            _ => format!("{} beats {me}{how}", self.name),
        }
    }
}

/// The same once more: the whole match, however the last one ended, and a rival as strong as the player is by now.
pub fn again(r: &Round, me: &Profile) -> Plan {
    let mut plan = r.plan.clone();
    let mut golfer = plan.rival.take().map(|(g, _)| g);
    plan.cup = None;
    if let Some(e) = &r.ended {
        (plan.holes, plan.duel) = (e.holes, true);
        golfer = (plan.players.len() == 1).then(|| e.golfer.clone());
    }
    plan.rival = golfer.map(|g| (g.clone(), fit(me, &g, real(me)).0));
    plan
}

/// Who hits first: whoever won a hole last, in a match.
pub fn honour(r: &Round) -> usize {
    let [a, b] = r.players.as_slice() else { return 0 };
    let last = a.card.holes.iter().zip(&b.card.holes).rev().find(|(x, y)| x.score != y.score);
    usize::from(r.plan.duel && last.is_some_and(|(x, y)| y.score < x.score))
}

/// What one of the two says after a hole that somebody won: who, and what. The winner and the loser take turns, and
/// nothing comes twice in a match.
pub fn words<'a>(r: &Round, book: &'a crate::app::Book) -> Option<(&'a str, &'a str)> {
    seat(r)?;
    let [a, b] = r.players.as_slice() else { return None };
    let n = a.card.holes.len() + a.extra.len();
    let (x, y) = (a.last()?.score, b.last()?.score);
    if x == y {
        return None;
    }
    let (winner, loser) = if x < y { (a, b) } else { (b, a) };
    let (who, other, up) = if n % 2 == 1 { (winner, loser, true) } else { (loser, winner, false) };
    let g = book.golfer(&who.golfer);
    let w = g.rivals.get(&other.golfer)?;
    let list = if up { &w.up } else { &w.down };
    Some((g.name.as_str(), list.get((n / 2 + r.plan.seed as usize) % list.len().max(1))?.as_str()))
}

/// Which of the players the computer plays.
pub fn seat(r: &Round) -> Option<usize> {
    r.players.iter().position(|p| p.bot.is_some())
}

/// Whether it is his turn.
pub fn his(r: &Round) -> bool {
    r.players.get(r.turn).is_some_and(|p| p.bot.is_some())
}

/// Whether his next shot is worth the time. The others are only told.
fn shown(g: &Game, r: &Round, i: usize) -> bool {
    let (he, me) = (&g.plays[i], &g.plays[1 - i]);
    if r.with_sensor {
        return false;
    }
    if he.lie != Surface::Green || !r.rule_of(i).putting.played_by_hand() {
        return true;
    }
    // A putt that wins or halves the hole.
    me.finished.is_some() && (he.score() + 1 == me.score() || he.score() + 2 == me.score())
}

/// What became of asking him for his next shot.
pub enum Asked {
    /// It is somebody else's turn.
    No,
    /// He still thinks.
    Waits,
    /// He walks up to his ball, and everybody looks.
    Plays,
    /// He has played beside the picture: what to say about it, and whether the hole is over for him.
    Told(String, bool),
}

impl Mind {
    /// Begins with the next shot as soon as his ball lies still.
    pub fn think(&mut self, g: &Look, seed: u64) {
        if let Some(t) = &mut self.task
            && let Some(shots) = block_on(poll_once(t))
        {
            (self.task, self.shots) = (None, shots);
        }
        if self.of == Some(g.play.strokes) || self.task.is_some() || g.play.finished.is_some() {
            return;
        }
        (self.of, self.shots) = (Some(g.play.strokes), vec![]);
        let look = g.clone();
        self.task = Some(AsyncComputeTaskPool::get().spawn(async move { look.shots(seed) }));
    }

    pub fn ready(&self, play: &HolePlay) -> Option<&Shot> {
        self.shots.first().filter(|_| self.of == Some(play.strokes))
    }
}

/// Everything about the hole that his shot depends on. The others are not in it.
#[derive(Clone)]
pub struct Look {
    pub map: std::sync::Arc<fairwhirl_content::HoleMap>,
    pub play: HolePlay,
    pub bag: bot::Bag,
    pub form: f64,
    pub air: fairwhirl_core::Air,
    pub turf: fairwhirl_core::flight::Turf,
    pub rule: fairwhirl_core::round::PuttRule,
    pub hole: usize,
    /// Which one of a play-off, from 1.
    pub beyond: usize,
}

impl Look {
    /// One shot, or once on the green all putts until he is in.
    pub fn shots(&self, seed: u64) -> Vec<Shot> {
        let (map, mut play, mut out) = (&*self.map, self.play.clone(), vec![]);
        loop {
            let mut rng =
                Rng::new(seed).fork(0x51_1a1 + (self.hole + self.beyond * 100) as u64 * 1009 + play.strokes as u64 * 31);
            let s = bot::swing(map, &play, &self.bag, (self.form, Hands::Calm), self.air, self.turf, self.rule, &mut rng);
            let tee = play.lie == Surface::Tee && s.plan.club != Club::Putter;
            let up = map.height(play.ball.x, play.ball.z) + if tee { tee_lift(s.plan.club) } else { 0.0 };
            let from = DVec3::new(play.ball.x, up, play.ball.z);
            let mut sim = Sim::new(from, s.launch, s.plan.heading, self.air, Some(map.pin));
            sim.turf = self.turf;
            sim.twist = s.strike.spare();
            sim.finish(map);
            play.apply(&sim, s.plan.club, &s.launch, s.plan.heading, map, self.rule);
            out.push(Shot { swing: s, after: play.clone() });
            let putts = play.lie == Surface::Green && self.rule.putting.played_by_hand();
            if play.finished.is_some() || !putts {
                return out;
            }
        }
    }
}

/// Keeps him thinking while others play.
pub fn think(game: Option<ResMut<Game>>, round: Option<Res<Round>>) {
    let (Some(mut g), Some(r)) = (game, round) else { return };
    let Some((i, bot)) = seat(&r).and_then(|i| Some((i, r.players[i].bot?))) else { return };
    // Nothing is worked out while the ball he would think about is still on its way.
    if r.turn == i && matches!(g.stage, super::Stage::Swing | super::Stage::Flight) {
        return;
    }
    let look = Look {
        map: g.map.clone(),
        play: g.plays[i].clone(),
        bag: g.bag(i).clone(),
        form: bot.form,
        air: g.air,
        turf: g.turf,
        rule: r.rule_of(i),
        hole: r.hole,
        beyond: r.players[i].beyond(r.plan.holes),
    };
    g.bypass_change_detection().rival.think(&look, r.plan.seed);
}

impl Game {
    /// Asks whether the next shot is his, and plays it if it is only told.
    pub fn ask(&mut self, r: &Round) -> Asked {
        let Some(i) = seat(r).filter(|i| self.up_next() == Some(*i)) else { return Asked::No };
        let name = r.players[i].name.split(' ').next().unwrap_or_default().to_string();
        let me = &self.plays[1 - i];
        // He cannot even halve the hole any more. Where strokes count he plays on.
        if r.plan.duel && me.finished.is_some() && self.plays[i].score() + 1 > me.score() {
            self.plays[i].strokes = me.score() + 1 - self.plays[i].penalties;
            self.plays[i].finished = Some(Outcome::PickedUp);
            return Asked::Told(format!("{name} picks up"), true);
        }
        let (strokes, before) = (self.plays[i].strokes, self.plays[i].lie);
        if self.rival.ready(&self.plays[i]).is_none() {
            return Asked::Waits;
        }
        if shown(self, r, i) {
            return Asked::Plays;
        }
        let shots = std::mem::take(&mut self.rival.shots);
        let Some(last) = shots.last() else { return Asked::Waits };
        self.plays[i] = last.after.clone();
        let p = &self.plays[i];
        let putts = p.strokes - strokes;
        let words = match p.finished {
            Some(_) if before == Surface::Green => {
                format!("{name}: {putts} putt{}, in for {}", if putts == 1 { "" } else { "s" }, p.score())
            }
            Some(_) => format!("{name} is in for {}", p.score()),
            None => format!("{name}: {}, {}", last.swing.plan.club.name(), p.lie.label().to_lowercase()),
        };
        Asked::Told(words, p.finished.is_some())
    }

    /// He stands at his ball: the club and the line are his, and he hits it. False while he thinks.
    pub fn hits(&mut self, turn: usize, style: fairwhirl_content::golfers::SwingStyle) -> bool {
        let Some(s) = self.rival.ready(&self.plays[turn]).cloned() else { return false };
        (self.club, self.heading) = (s.swing.plan.club, s.swing.plan.heading);
        self.fixed = Some((s.swing.launch, s.swing.contact));
        self.commit(s.swing.strike, None, style);
        true
    }
}

/// Strokes over par in 18 holes for each form, at [`LEVEL`], with putts by hand, measured with `scores_by_form` in bot.rs.
const FORMS: [f64; 5] = [-2.0, -1.0, 0.0, 0.5, 1.0];
const SCORES: [(&str, [f64; 5]); 14] = [
    ("juno", [35.5, 20.5, 0.8, -9.0, -16.8]),
    ("crappy", [35.8, 23.0, 0.5, -9.5, -19.0]),
    ("saige", [39.0, 19.0, 0.5, -10.0, -17.0]),
    ("odalys", [39.2, 23.0, 4.2, -6.5, -16.2]),
    ("pim", [39.0, 20.2, 1.8, -8.5, -16.2]),
    ("marisol", [34.0, 20.0, -2.0, -11.0, -19.2]),
    ("ignatius", [38.2, 23.0, 2.2, -6.0, -16.0]),
    ("xiulan", [36.8, 22.2, 2.8, -7.5, -14.2]),
    ("liger", [35.8, 20.8, 0.2, -10.2, -20.0]),
    ("cory", [32.5, 16.2, -1.5, -12.2, -20.8]),
    ("desmond", [40.2, 23.2, 3.8, -6.5, -15.5]),
    ("baz", [36.2, 22.5, -1.5, -10.0, -17.8]),
    ("anjali", [34.0, 21.0, 2.2, -10.0, -17.2]),
    ("teuvo", [36.0, 21.8, 2.0, -7.5, -16.0]),
];

/// Strokes over a par of 72 to expect of a player, from the last five rounds of at least nine holes of the same kind.
pub fn usual(p: &Profile, sensor: bool) -> Option<f64> {
    let hand = |x: Putting| x.played_by_hand();
    let now = p.settings.rule_with(sensor).putting;
    let same = |x: &&crate::app::Past| {
        x.sensor == sensor && x.card.holes.len() >= 6 && x.card.holes.iter().all(|h| hand(h.putting) == hand(now))
    };
    let last: Vec<f64> = p.history.iter().filter(same).take(5).map(|x| x.card.pace()).collect();
    (!last.is_empty()).then(|| last.iter().sum::<f64>() / last.len() as f64)
}

/// Strokes in 18 holes that he plays worse than the player at first, for each match won one less, for each lost one more.
const KIND: f64 = 1.5;

/// How he will play against this player, and a word for it.
pub fn fit(p: &Profile, golfer: &str, sensor: bool) -> (Bot, &'static str) {
    let table = table(golfer);
    let edge = p.duels.get(golfer).map_or(0.0, |d| d.edge as f64);
    let me = usual(p, sensor);
    // Nobody knows a new player yet: an easy one.
    let goal = me.map_or(30.0, |v| v + KIND - edge).clamp(table[4], table[0]);
    let word = match me.map(|v| goal - v) {
        None => "Easy",
        Some(d) if d > 4.0 => "Easy",
        Some(d) if d < -1.0 => "Tough today",
        _ => "Even match",
    };
    (form(golfer, goal), word)
}

fn table(golfer: &str) -> [f64; 5] {
    SCORES.iter().find(|s| s.0 == golfer).map_or(SCORES[0].1, |s| s.1)
}

/// Somebody who needs so many strokes over par in 18 holes, as near as they can.
pub fn form(golfer: &str, goal: f64) -> Bot {
    let table = table(golfer);
    let i = (0..3).find(|i| goal >= table[i + 1]).unwrap_or(3);
    let part = (table[i] - goal) / (table[i] - table[i + 1]);
    Bot { form: FORMS[i] + (FORMS[i + 1] - FORMS[i]) * part.clamp(0.0, 1.0), level: LEVEL }
}

/// Matches against one golfer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tally {
    pub won: u32,
    pub lost: u32,
    pub halved: u32,
    /// Strokes in 18 holes that he plays better than the player's scores say, or worse.
    pub edge: i32,
}

impl Tally {
    pub fn add(&mut self, up: i32) {
        match up.signum() {
            1 => (self.won, self.edge) = (self.won + 1, self.edge + 1),
            -1 => (self.lost, self.edge) = (self.lost + 1, self.edge - 1),
            _ => self.halved += 1,
        }
        self.edge = self.edge.clamp(-12, 12);
    }
}

/// Whether a rival can come: one player, every shot counts.
pub fn fits(plan: &Plan) -> bool {
    plan.mode == Mode::Stroke && plan.players.len() == 1
}

/// Whether somebody plays with real balls here.
pub fn real(p: &Profile) -> bool {
    p.settings.sensor != SensorKind::Off
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Past;
    use fairwhirl_core::round::{Card, HoleResult};

    fn after(over: i32, holes: usize) -> Past {
        let r = |i: usize| HoleResult {
            par: 4,
            score: (4 + over / holes as i32 + ((i as i32) < over % holes as i32) as i32) as u32,
            putts: 2,
            penalties: 0,
            gir: false,
            fairway: None,
            putting: Putting::OnScreen,
        };
        let card = Card { holes: (0..holes).map(r).collect() };
        Past { day: 0, course: "c".into(), golfer: "juno".into(), card, sensor: false, help: None }
    }

    #[test]
    fn he_plays_about_as_well_as_the_player() {
        let mut me = Profile::default();
        me.settings.rule.putting = Putting::OnScreen;
        assert_eq!(fit(&me, "juno", false).1, "Easy");
        let form = |me: &Profile| fit(me, "juno", false).0.form;
        let mut last = form(&me);
        for over in [27, 18, 9, 0] {
            me.history = vec![after(over, 18); 3];
            assert!(form(&me) >= last, "better scores, a stronger rival");
            last = form(&me);
            assert_eq!(fit(&me, "juno", false).1, "Even match");
        }
        // Nine holes count twice, and rounds with real balls not at all.
        me.history = vec![after(9, 9)];
        assert_eq!(usual(&me, false), Some(18.0));
        assert_eq!(usual(&me, true), None);
        // On a course of par 3 holes only 18 over is more than elsewhere.
        me.history = vec![after(18, 18)];
        me.history[0].card.holes.iter_mut().for_each(|h| (h.par, h.score) = (3, 4));
        assert_eq!(usual(&me, false), Some(24.0));
        me.history = vec![after(9, 9)];
        // Whoever wins meets a stronger one, and the other way round.
        let even = form(&me);
        me.duels.entry("juno".into()).or_default().add(2);
        assert!(form(&me) > even);
        (0..3).for_each(|_| me.duels.get_mut("juno").unwrap().add(1));
        assert_eq!(fit(&me, "juno", false).1, "Tough today");
        (0..8).for_each(|_| me.duels.get_mut("juno").unwrap().add(-1));
        assert!(form(&me) < even);
        assert_eq!(fit(&me, "juno", false).1, "Easy");
    }

    #[test]
    fn a_match_is_told_in_words() {
        let d = |up, left, over| Duel { up, left, over, extra: 0 };
        assert_eq!(d(0, 9, false).words(), "All square, 9 to play");
        assert_eq!(d(2, 7, false).words(), "2 up, 7 to play");
        assert_eq!(d(-1, 0, true).words(), "1 down");
        assert_eq!((d(0, 9, false).short(), d(-2, 7, false).short()), ("Square, 9 left".into(), "2 down, 7 left".into()));
        assert_eq!(d(3, 2, true).result(), "3 & 2");
        assert_eq!(d(-1, 0, true).result(), "1 up");
        let e = Ended { duel: d(-3, 2, true), holes: 9, name: "Juno Abara".into(), golfer: "juno".into() };
        assert_eq!(e.words("Eric"), "Juno Abara beats Eric, 3 & 2");
        // Level after the last hole.
        assert_eq!((d(0, 0, false).words(), d(0, 0, false).short()), ("Play-off".into(), "Play-off".into()));
        assert_eq!(d(0, 0, true).words(), "All square");
        let e = Ended { duel: Duel { extra: 2, ..d(1, 0, true) }, ..e };
        assert_eq!(e.words("Eric"), "Eric beats Juno Abara on extra hole 2");
    }

    /// Everybody has enough to say to everybody else.
    #[test]
    fn nobody_repeats_a_word_in_a_match() {
        let all = fairwhirl_content::golfers();
        for a in &all {
            for b in all.iter().filter(|b| b.id != a.id) {
                let w = a.rivals.get(&b.id).unwrap_or_else(|| panic!("{} says nothing to {}", a.id, b.id));
                // Eighteen holes, and two more if it takes them.
                assert!(w.up.len() > 9 && w.down.len() > 9, "{} to {}", a.id, b.id);
                let all: std::collections::HashSet<_> = w.up.iter().chain(&w.down).collect();
                assert_eq!(all.len(), w.up.len() + w.down.len(), "{} to {}", a.id, b.id);
            }
        }
    }
}
