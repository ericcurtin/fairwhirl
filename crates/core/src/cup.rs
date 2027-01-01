// SPDX-License-Identifier: Apache-2.0
//! A cup over three days of nine holes, against a field that only exists on the board.
//!
//! The scores of the others come from a table: how good somebody is, the seed of the cup and the hole. They are shown
//! for as many holes as the player has played, so the board moves with every one. After two days the lower half goes home,
//! and whoever is level at the end plays one more hole, and another, until one is left.

use crate::Rng;
use alloc::{string::String, vec::Vec};
use serde::{Deserialize, Serialize};

pub const NINE: usize = 9;
pub const DAYS: usize = 3;
pub const HOLES: usize = DAYS * NINE;
/// Holes played when the lower half goes home.
pub const CUT: usize = 2 * NINE;
/// So many are on the board, and so many go on to the last day, with all who are level with the last of them.
pub const FIELD: usize = 24;
pub const STAY: usize = 12;

/// Invented, the strongest first.
pub const NAMES: [&str; 22] = [
    "Sterling Vane",
    "Marisela Quintoro",
    "Tobias Wrenfield",
    "Linnea Fjellmark",
    "Aurelio Bastavento",
    "Thandeka Mbulane",
    "Declan Rooksby",
    "Yuki Haranobe",
    "Petronella Vosk",
    "Matteo Cinquefoglia",
    "Nandini Raveshwar",
    "Hamish Dunlochry",
    "Colette Marchevaux",
    "Bogdan Ilievchuk",
    "Oona Vesterlind",
    "Femi Adebright",
    "Isolde Kestrelmann",
    "Gustav Einarholt",
    "Rosalind Overbeek",
    "Desmond Pellingore",
    "Ingvild Sorrentine",
    "Jasper Thistlewick",
];

/// The number of the player on the board. After it come the golfers of the game, and then [`NAMES`].
pub const YOU: usize = 0;

/// Strokes in 18 holes that the first of [`NAMES`] needs more than the player, and one after the last on the board.
const SPREAD: (f64, f64) = (-1.0, 15.0);
/// The same for the golfers of the game: close to the player, so that one of them is often beside them.
const OURS: (f64, f64) = (1.5, 2.0);
/// How much somebody differs from cup to cup.
const FORM: f64 = 1.5;
/// Holes of a play-off after which the table is no longer asked.
const ENOUGH: usize = 60;

/// A score that was played and not taken from the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    pub who: usize,
    pub at: usize,
    pub score: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cup {
    pub seed: u64,
    /// Strokes over par in 18 holes to expect of the player.
    pub level: f64,
    /// Whom the player plays as in this cup.
    pub golfer: String,
    /// The golfers of the game who play against the player, by their names in the files.
    pub ours: Vec<String>,
    /// Of the 18 holes of the course.
    pub pars: Vec<u32>,
    /// What the player had on each hole, and after the last one on the holes of a play-off.
    pub mine: Vec<u32>,
    pub told: Vec<Told>,
    /// Only the last day is played. The two before it came from the table.
    pub late: bool,
    /// It is written down how it ended.
    pub settled: bool,
}

/// One of those on the board.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub who: usize,
    /// From 1. Those with the same score have the same one.
    pub place: usize,
    pub shared: bool,
    pub to_par: i32,
    /// For each day that has begun, over par.
    pub days: Vec<i32>,
    /// Went home after two days.
    pub out: bool,
}

impl Line {
    /// "3", or "T3" when somebody is level.
    pub fn at(&self) -> String {
        alloc::format!("{}{}", if self.shared { "T" } else { "" }, self.place)
    }

    /// The same in a sentence: "3rd", or "T3".
    pub fn words(&self) -> String {
        let end = match (self.place % 10, self.place % 100) {
            _ if self.shared => "",
            (_, 11..=13) => "th",
            (1, _) => "st",
            (2, _) => "nd",
            (3, _) => "rd",
            _ => "th",
        };
        self.at() + end
    }
}

impl Cup {
    pub fn new(seed: u64, level: f64, ours: Vec<String>, pars: Vec<u32>, late: bool) -> Self {
        let mut cup = Self { seed, level: level.clamp(-10.0, 60.0), ours, pars, late, ..Self::default() };
        if late {
            // As good as usual on the first two days, and within reach of the cup.
            for i in 0..500 {
                cup.seed = seed.wrapping_add(i);
                cup.mine = (0..CUT).map(|at| cup.table(YOU, at)).collect();
                if (2..=6).contains(&cup.you().place) {
                    break;
                }
            }
        }
        cup
    }

    /// Hole of the course, from 0: the front nine, the back nine, the front nine, and its last hole for a play-off.
    pub fn hole(at: usize) -> usize {
        if at < CUT { at } else { (at - CUT).min(NINE - 1) }
    }

    pub fn par(&self, at: usize) -> u32 {
        self.pars.get(Self::hole(at)).copied().unwrap_or(4)
    }

    /// Who it is, for those who are not golfers of the game.
    pub fn name(&self, who: usize) -> Option<&'static str> {
        NAMES.get(who.checked_sub(1 + self.ours.len())?).copied()
    }

    /// Which golfer of the game it is.
    pub fn golfer(&self, who: usize) -> Option<&str> {
        self.ours.get(who.checked_sub(1)?).map(String::as_str)
    }

    /// Strokes over par in 18 holes to expect of somebody in this cup.
    pub fn strength(&self, who: usize) -> f64 {
        if who == YOU {
            return self.level;
        }
        let day = Rng::new(self.seed).fork(0xC0B + who as u64).normal() * FORM;
        let off = match who - 1 {
            i if i < self.ours.len() => OURS.0 + (OURS.1 - OURS.0) * i as f64,
            i => {
                let part = (i - self.ours.len()) as f64 / (FIELD - 1 - self.ours.len()) as f64;
                SPREAD.0 + (SPREAD.1 - SPREAD.0) * part
            }
        };
        self.level + off + day
    }

    fn table(&self, who: usize, at: usize) -> u32 {
        let mean = self.strength(who) / 18.0;
        let mut rng = Rng::new(self.seed).fork(0x5C0 + who as u64 * 1009 + at as u64 * 31);
        let over = libm::round(mean + rng.normal() * (0.65 + 0.25 * mean.max(0.0)));
        let par = self.par(at) as i32;
        let least = if par > 3 { par - 2 } else { par - 1 };
        (par + over as i32).clamp(least, par + 6) as u32
    }

    /// On a hole that the player has played, or on any for the others.
    pub fn score(&self, who: usize, at: usize) -> u32 {
        if who == YOU {
            return self.mine.get(at).copied().unwrap_or_else(|| self.par(at));
        }
        let told = self.told.iter().find(|t| t.who == who && t.at == at);
        told.map_or_else(|| self.table(who, at), |t| t.score)
    }

    /// Writes down what the player had. The same hole can come again, a later one only after those before it.
    pub fn play(&mut self, at: usize, score: u32) {
        if at < self.mine.len() {
            self.mine[at] = score;
        } else if at == self.mine.len() {
            self.mine.push(score);
        }
    }

    /// Writes down what somebody had who played beside the player.
    pub fn tell(&mut self, who: usize, at: usize, score: u32) {
        self.told.retain(|t| (t.who, t.at) != (who, at));
        self.told.push(Told { who, at, score });
    }

    /// Holes that everybody has played, without a play-off.
    pub fn played(&self) -> usize {
        self.mine.len().min(HOLES)
    }

    /// The day that is being played or comes next, from 0. None after the last.
    pub fn day(&self) -> Option<usize> {
        Some(self.played() / NINE).filter(|d| *d < DAYS)
    }

    fn over(&self, who: usize, holes: core::ops::Range<usize>) -> i32 {
        holes.map(|at| self.score(who, at) as i32 - self.par(at) as i32).sum()
    }

    /// The most over par after two days that is good enough for the last one. None before.
    pub fn line(&self) -> Option<i32> {
        if self.mine.len() < CUT {
            return None;
        }
        let mut all: Vec<i32> = (0..FIELD).map(|w| self.over(w, 0..CUT)).collect();
        all.sort_unstable();
        Some(all[STAY - 1])
    }

    /// Whether the player went home after two days.
    pub fn out(&self) -> bool {
        self.line().is_some_and(|l| self.over(YOU, 0..CUT) > l)
    }

    /// Everybody, the best first. Whoever went home stands below the others.
    pub fn board(&self) -> Vec<Line> {
        let (n, cut) = (self.played(), self.line());
        let first = self.first();
        let mut all: Vec<Line> = (0..FIELD)
            .map(|who| {
                let out = cut.is_some_and(|c| self.over(who, 0..CUT) > c);
                // The player may finish for the card. It changes nothing on the board.
                let n = if out { CUT } else { n };
                let days = (0..DAYS).filter(|d| d * NINE < n).map(|d| self.over(who, d * NINE..n.min((d + 1) * NINE)));
                let days: Vec<i32> = days.collect();
                Line { who, place: 0, shared: false, to_par: days.iter().sum(), days, out }
            })
            .collect();
        // Level with others the player comes first, and the golfers of the game next to them.
        all.sort_by_key(|l| (l.out, l.to_par, Some(l.who) != first, l.who));
        let same = |a: &Line, b: &Line| (a.out, a.to_par) == (b.out, b.to_par) && Some(a.who) != first && Some(b.who) != first;
        for i in 0..all.len() {
            let level = i > 0 && same(&all[i - 1], &all[i]);
            all[i].place = if level { all[i - 1].place } else { i + 1 };
            all[i].shared = level || all.get(i + 1).is_some_and(|b| same(&all[i], b));
        }
        all
    }

    pub fn you(&self) -> Line {
        self.board().into_iter().find(|l| l.who == YOU).expect("the player is on the board")
    }

    /// Those who are level for the cup after the last hole and after each hole of the play-off that was played.
    fn level(&self) -> Vec<usize> {
        let cut = self.line().unwrap_or(i32::MAX);
        let total = |w: &usize| self.over(*w, 0..HOLES);
        let there: Vec<usize> = (0..FIELD).filter(|w| self.over(*w, 0..CUT) <= cut).collect();
        let best = there.iter().map(total).min().unwrap_or(0);
        let mut left: Vec<usize> = there.into_iter().filter(|w| total(w) == best).collect();
        for at in HOLES..HOLES + ENOUGH {
            if left.len() < 2 || left.contains(&YOU) && at >= self.mine.len() {
                return left;
            }
            let best = left.iter().map(|w| self.score(*w, at)).min().unwrap_or(0);
            left.retain(|w| self.score(*w, at) == best);
        }
        left.truncate(1);
        left
    }

    /// Those who are still in the play-off with the player. Empty when there is none.
    pub fn play_off(&self) -> Vec<usize> {
        if self.mine.len() < HOLES {
            return Vec::new();
        }
        let left = self.level();
        if left.len() > 1 { left.into_iter().filter(|w| *w != YOU).collect() } else { Vec::new() }
    }

    /// Who has won.
    pub fn first(&self) -> Option<usize> {
        if self.mine.len() < HOLES {
            return None;
        }
        match self.level().as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    /// Nothing the player does can change where they stand.
    pub fn decided(&self) -> bool {
        self.out() || self.first().is_some()
    }

    /// The golfer of the game who plays beside the player from here: on the last day if they are next to each other on the
    /// board after two days, and in a play-off.
    pub fn beside(&self) -> Option<usize> {
        let ours = |w: &usize| self.golfer(*w).is_some();
        if self.mine.len() >= HOLES {
            return self.play_off().into_iter().find(ours);
        }
        if self.mine.len() < CUT || self.out() {
            return None;
        }
        let then = Self { mine: self.mine[..CUT].to_vec(), ..self.clone() }.board();
        let i = then.iter().position(|l| l.who == YOU)?;
        let near = [i.checked_sub(1), Some(i + 1)].into_iter().flatten().filter_map(|i| then.get(i));
        near.filter(|l| !l.out).map(|l| l.who).find(ours)
    }

    /// How many holes are to be played in one go: the rest of the day, or one of a play-off. None when all is over.
    pub fn next(&self) -> Option<(usize, usize)> {
        let at = self.mine.len();
        if at >= HOLES {
            return (!self.play_off().is_empty()).then_some((at, 1));
        }
        Some((at, NINE - at % NINE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{string::ToString, vec};

    const PARS: [u32; 18] = [4, 4, 3, 5, 4, 4, 3, 4, 5, 4, 4, 3, 5, 4, 4, 3, 4, 5];

    #[test]
    fn a_place_in_words() {
        let line = |place, shared| Line { who: 0, place, shared, to_par: 0, days: vec![], out: false }.words();
        let all = [1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 24].map(|n| line(n, false));
        assert_eq!(all, ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "23rd", "24th"]);
        assert_eq!(line(3, true), "T3");
    }

    fn cup(seed: u64, level: f64) -> Cup {
        Cup::new(seed, level, vec!["one".to_string(), "two".to_string()], PARS.to_vec(), false)
    }

    /// Goes on as well as the table says of the player, up to so many holes.
    fn on(c: &mut Cup, to: usize) {
        while c.mine.len() < to {
            let at = c.mine.len();
            c.play(at, c.table(YOU, at));
        }
    }

    #[test]
    fn everybody_is_on_the_board_once() {
        let mut c = cup(5, 18.0);
        assert_eq!(FIELD, 1 + 2 + NAMES.len() - 1, "with two golfers of the game the last name stays at home");
        for n in 0..HOLES {
            let b = c.board();
            let mut all: Vec<usize> = b.iter().map(|l| l.who).collect();
            all.sort_unstable();
            assert_eq!(all, (0..FIELD).collect::<Vec<_>>());
            assert!(b.iter().all(|l| l.who == YOU || c.name(l.who).is_some() != c.golfer(l.who).is_some()));
            assert_eq!((b[0].place, c.played(), c.day()), (1, n, Some(n / NINE)));
            assert_eq!(c.next(), Some((n, NINE - n % NINE)));
            assert!(b.windows(2).all(|w| w[0].place <= w[1].place && (w[0].out, w[0].to_par) <= (w[1].out, w[1].to_par)));
            on(&mut c, n + 1);
        }
    }

    #[test]
    fn the_lower_half_goes_home() {
        for seed in 0..50 {
            let mut c = cup(seed, 20.0);
            on(&mut c, CUT - 1);
            assert!(c.line().is_none() && c.board().iter().all(|l| !l.out));
            on(&mut c, CUT);
            let b = c.board();
            let stay = b.iter().filter(|l| !l.out).count();
            assert!((STAY..FIELD).contains(&stay), "{stay}");
            assert_eq!(b.iter().filter(|l| !l.out).map(|l| l.to_par).max(), c.line());
            // For the card only: nobody moves because of it.
            if c.out() {
                let place = c.you().place;
                (0..NINE).for_each(|i| c.play(CUT + i, 1));
                assert_eq!((c.you().place, c.decided(), c.first() == Some(YOU)), (place, true, false));
            }
        }
    }

    #[test]
    fn a_play_off_ends_with_one() {
        let mut seen = 0;
        for seed in 0..400 {
            let mut c = cup(seed, 10.0);
            on(&mut c, HOLES);
            let mut n = 0;
            while !c.play_off().is_empty() {
                assert!(!c.decided() && c.first().is_none());
                assert_eq!(c.next(), Some((HOLES + n, 1)));
                assert_eq!((c.you().place, c.you().shared), (1, true));
                on(&mut c, HOLES + n + 1);
                n += 1;
                assert!(n < 30, "it has to end");
            }
            seen += (n > 0) as u32;
            assert!(c.decided() && c.next().is_none());
            let b = c.board();
            assert_eq!((Some(b[0].who), b[0].shared), (c.first(), false));
        }
        assert!(seen > 5, "{seen} play-offs");
        // One stroke better than everybody on that hole is enough, and one worse is the end.
        let mut c = (0..400).map(|s| cup(s, 10.0)).find_map(|mut c| {
            on(&mut c, HOLES);
            (!c.play_off().is_empty()).then_some(c)
        });
        let c = c.as_mut().unwrap();
        c.play(HOLES, 1);
        assert_eq!((c.first(), c.you().place), (Some(YOU), 1));
        c.play(HOLES, 12);
        assert!(c.first().is_some_and(|w| w != YOU));
        assert!(c.you().place == 2);
    }

    #[test]
    fn what_was_played_counts_and_not_the_table() {
        let mut c = cup(3, 18.0);
        on(&mut c, CUT + 1);
        let was = c.board();
        c.tell(1, CUT, 12);
        c.tell(1, CUT, 11);
        assert_eq!((c.score(1, CUT), c.told.len()), (11, 1));
        assert_ne!(was, c.board());
        c.play(CUT + 5, 3);
        assert_eq!(c.mine.len(), CUT + 1, "no hole is left out");
        c.play(CUT, 9);
        assert_eq!((c.mine.len(), c.score(YOU, CUT)), (CUT + 1, 9), "the same hole once more");
    }

    #[test]
    fn only_the_last_day_begins_near_the_top() {
        for seed in 0..60 {
            for level in [-4.0, 9.0, 30.0, 50.0] {
                let c = Cup::new(seed * 7919, level, vec!["one".to_string()], PARS.to_vec(), true);
                assert_eq!((c.next(), c.out()), (Some((CUT, NINE)), false));
                assert!((2..=6).contains(&c.you().place), "{} at {level}", c.you().place);
            }
        }
    }

    /// Somebody who plays as well as ever is there on the last day most of the time, and wins now and then.
    #[test]
    fn the_field_suits_the_player() {
        for (level, golfers) in [0.0, 12.0, 30.0, 48.0].into_iter().flat_map(|l| [2, 4, 9, 15].map(|n| (l, n))) {
            let ours: Vec<_> = (0..golfers).map(|n| std::format!("golfer {n}")).collect();
            let (mut stay, mut won, mut beside, all) = (0, 0, 0, 1000);
            for seed in 0..all {
                let mut c = Cup::new(seed, level, ours.clone(), PARS.to_vec(), false);
                on(&mut c, CUT);
                stay += !c.out() as u32;
                beside += c.beside().is_some() as u32;
                on(&mut c, HOLES);
                while !c.play_off().is_empty() {
                    let n = c.mine.len() + 1;
                    on(&mut c, n);
                }
                won += (c.first() == Some(YOU)) as u32;
            }
            let share = |n: u32| n * 100 / all as u32;
            std::println!("{level}, {golfers} golfers: {}% stay, {}% win, {}% beside", share(stay), share(won), share(beside));
            assert!((70..=97).contains(&share(stay)), "{}% at {level}", share(stay));
            assert!((6..=25).contains(&share(won)), "{}% at {level}", share(won));
        }
    }
}
