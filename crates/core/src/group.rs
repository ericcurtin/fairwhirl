// SPDX-License-Identifier: Apache-2.0
//! Several people in one round: what counts between them, teams, small contests and what is at stake.
//! A side is a team, or one player where there are no teams.

use crate::round::HoleResult;
use alloc::{format, string::String, vec, vec::Vec};
use serde::{Deserialize, Serialize};

/// So many can play together.
pub const MOST: usize = 8;
/// What can be put in: points, never money.
pub const STAKES: [u32; 6] = [0, 1, 2, 5, 10, 20];

/// What the one who invites has chosen. As it comes out of the box everybody plays for themselves.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Friends {
    pub count: Count,
    /// How many teams, 0 for none.
    pub sides: u8,
    /// Their names and colours, where something was chosen.
    pub teams: Vec<Team>,
    /// Nearest to the pin on par 3s, longest drive on par 5s.
    pub small: bool,
    pub stake: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Team {
    pub name: String,
    pub colour: u8,
}

/// How teams are called and coloured until somebody changes it.
const TEAMS: [(&str, u8); 4] = [("Paper Boats", 0), ("Long Shots", 1), ("Last Putts", 2), ("Sandcastles", 3)];

impl Friends {
    pub fn team(&self, i: usize) -> Team {
        let usual = || TEAMS.get(i).map(|(n, c)| Team { name: (*n).into(), colour: *c }).unwrap_or_default();
        self.teams.get(i).cloned().unwrap_or_else(usual)
    }
    /// Writes a team down. A colour belongs to one team: the other one gets what this one had.
    pub fn name(&mut self, i: usize, team: Team) {
        let mut all: Vec<Team> = (0..TEAMS.len()).map(|n| self.team(n)).collect();
        let Some(old) = all.get(i).cloned() else { return };
        all.iter_mut().filter(|t| t.colour == team.colour).for_each(|t| t.colour = old.colour);
        all[i] = team;
        self.teams = all;
    }
    /// How many teams there can be with so many people.
    pub fn most(players: usize) -> u8 {
        // In one of them there are at least two.
        if players < 3 { 0 } else { TEAMS.len().min(players - 1) as u8 }
    }
    /// As many teams as there are people for.
    pub fn sides(&self, players: usize) -> u8 {
        if self.sides < 2 { 0 } else { self.sides.min(Self::most(players)) }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Count {
    #[default]
    Strokes,
    Points,
    Skins,
}

impl Count {
    pub const ALL: [Count; 3] = [Count::Strokes, Count::Points, Count::Skins];

    pub fn label(self) -> &'static str {
        match self {
            Count::Strokes => "Strokes",
            Count::Points => "Stableford",
            Count::Skins => "Skins",
        }
    }
    pub fn note(self) -> &'static str {
        match self {
            Count::Strokes => "The fewest strokes win.",
            Count::Points => {
                "Points for each hole: 1 for a bogey, 2 for a par, 3 for a birdie, 4 for an eagle. The most points win."
            }
            Count::Skins => "The best score alone on a hole wins a skin. If it is shared, the next hole is worth one more.",
        }
    }
    /// How it stands for somebody, in few letters.
    pub fn short(self, n: i32) -> String {
        match self {
            Count::Strokes => crate::round::par_text(n),
            Count::Points => format!("{n} pt{}", if n == 1 { "" } else { "s" }),
            Count::Skins => format!("{n} skin{}", if n == 1 { "" } else { "s" }),
        }
    }
}

/// A small contest during the round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Small {
    Nearest,
    Longest,
}

impl Small {
    pub fn on(par: u32) -> Option<Small> {
        match par {
            3 => Some(Small::Nearest),
            5.. => Some(Small::Longest),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Small::Nearest => "Nearest to the pin",
            Small::Longest => "Longest drive",
        }
    }
    /// The best of these, metres. Of two that are alike the first.
    pub fn best(self, all: impl Iterator<Item = (usize, f64)>) -> Option<(usize, f64)> {
        all.reduce(|a, b| {
            let better = if self == Small::Nearest { b.1 < a.1 } else { b.1 > a.1 };
            if better { b } else { a }
        })
    }
}

/// Who belongs together: everybody for themselves, or by the number of their team.
pub fn sides(teams: &[Option<u8>]) -> Vec<Vec<usize>> {
    let mut all: Vec<(Option<u8>, Vec<usize>)> = vec![];
    for (i, t) in teams.iter().enumerate() {
        match all.iter_mut().find(|a| t.is_some() && a.0 == *t) {
            Some(a) => a.1.push(i),
            _ => all.push((*t, vec![i])),
        }
    }
    all.sort_by_key(|a| a.0);
    all.into_iter().map(|a| a.1).collect()
}

/// How it stands between the sides, over the holes that all of them have finished.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub count: Count,
    pub sides: Vec<Vec<usize>>,
    /// Strokes over par, points or skins of each side.
    pub worth: Vec<i32>,
    pub holes: usize,
    /// How many skins are on the next hole.
    pub riding: u32,
    /// Who won the last skin that was played for, and how many at once.
    pub skin: Option<(usize, u32)>,
}

impl Tally {
    pub fn new(count: Count, sides: Vec<Vec<usize>>, cards: &[&[HoleResult]]) -> Tally {
        let holes = cards.iter().map(|c| c.len()).min().unwrap_or(0);
        let mut t = Tally { count, worth: vec![0; sides.len()], sides, holes, riding: 1, skin: None };
        for h in 0..holes {
            // The best ball of a team counts.
            let of = |s: &Vec<usize>| s.iter().filter_map(|i| cards.get(*i)?.get(h)).min_by_key(|r| r.score);
            let best: Vec<Option<&HoleResult>> = t.sides.iter().map(of).collect();
            match count {
                Count::Strokes => t.worth.iter_mut().zip(&best).for_each(|(w, b)| *w += b.map_or(0, |b| b.to_par())),
                Count::Points => t.worth.iter_mut().zip(&best).for_each(|(w, b)| *w += b.map_or(0, |b| b.points() as i32)),
                Count::Skins => {
                    let low = best.iter().flatten().map(|b| b.score).min();
                    let mut with = (0..best.len()).filter(|i| best[*i].map(|b| b.score) == low);
                    t.skin = match (with.next(), with.next()) {
                        (Some(i), None) => {
                            t.worth[i] += t.riding as i32;
                            Some((i, core::mem::replace(&mut t.riding, 1)))
                        }
                        _ => {
                            t.riding += 1;
                            None
                        }
                    };
                }
            }
        }
        t
    }
    pub fn side(&self, player: usize) -> usize {
        self.sides.iter().position(|s| s.contains(&player)).unwrap_or(0)
    }
    /// Strokes over par of the side of a player, 0 where something else counts.
    pub fn under(&self, player: usize) -> i32 {
        if self.count == Count::Strokes { self.worth[self.side(player)] } else { 0 }
    }
    /// From 1, the same for those who are level.
    pub fn place(&self, side: usize) -> usize {
        let good = |w: i32| if self.count == Count::Strokes { -w } else { w };
        1 + self.worth.iter().filter(|w| good(**w) > good(self.worth[side])).count()
    }
    /// Whoever is in front, several if they are level, and nobody before the first hole is over.
    pub fn first(&self) -> Vec<usize> {
        (0..self.sides.len()).filter(|s| self.holes > 0 && self.place(*s) == 1).collect()
    }
    /// What each side has won or lost of the points at stake. `small` are the players who won a small contest. It
    /// always adds up to nothing.
    pub fn stakes(&self, stake: u32, small: &[usize], over: bool) -> Vec<i32> {
        let (n, stake) = (self.sides.len() as i32, stake as i32);
        let mut all = vec![0; self.sides.len()];
        let mut to = |side: usize, times: i32| {
            all.iter_mut().enumerate().for_each(|(i, a)| *a += times * stake * if i == side { n - 1 } else { -1 });
        };
        match (self.count, self.first().as_slice()) {
            (Count::Skins, _) => (0..self.sides.len()).for_each(|s| to(s, self.worth[s])),
            (_, [one]) if over => to(*one, 1),
            _ => {}
        }
        small.iter().for_each(|p| to(self.side(*p), 1));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::round::Putting;

    fn card(par: u32, scores: &[u32]) -> Vec<HoleResult> {
        let one = |s: &u32| HoleResult {
            par,
            score: *s,
            putts: 2,
            penalties: 0,
            gir: false,
            fairway: None,
            putting: Putting::OnScreen,
        };
        scores.iter().map(one).collect()
    }
    fn tally(count: Count, teams: &[Option<u8>], scores: &[&[u32]]) -> Tally {
        let cards: Vec<_> = scores.iter().map(|s| card(4, s)).collect();
        Tally::new(count, sides(teams), &cards.iter().map(|c| c.as_slice()).collect::<Vec<_>>())
    }

    #[test]
    fn each_for_themselves() {
        let alone = [None; 3];
        let t = tally(Count::Strokes, &alone, &[&[4, 5, 3], &[4, 4, 4], &[6, 4, 5]]);
        assert_eq!((t.worth.clone(), t.first()), (vec![0, 0, 3], vec![0, 1]));
        assert_eq!([0, 1, 2].map(|s| t.place(s)), [1, 1, 3]);
        assert_eq!(t.stakes(5, &[], true), [0; 3], "level at the end: everybody keeps theirs");
        let t = tally(Count::Points, &alone, &[&[4, 5, 3], &[4, 4, 4], &[9, 2, 3]]);
        assert_eq!((t.worth.clone(), t.first()), (vec![6, 6, 7], vec![2]), "a bad hole costs nothing more");
        assert_eq!((t.stakes(5, &[], false), t.stakes(5, &[], true)), (vec![0; 3], vec![-5, -5, 10]));
    }

    #[test]
    fn only_holes_that_all_have_finished() {
        let t = tally(Count::Strokes, &[None; 2], &[&[4, 9], &[5]]);
        assert_eq!((t.holes, t.worth), (1, vec![0, 1]));
        let t = tally(Count::Strokes, &[None; 2], &[&[4], &[]]);
        assert!(t.first().is_empty() && t.holes == 0);
    }

    #[test]
    fn a_skin_that_is_shared_rides_on() {
        let t = tally(Count::Skins, &[None; 3], &[&[4, 4, 5], &[4, 5, 3], &[5, 4, 4]]);
        assert_eq!((t.worth.clone(), t.riding, t.skin), (vec![0, 3, 0], 1, Some((1, 3))));
        assert_eq!(t.stakes(2, &[], false), [-6, 12, -6]);
        let t = tally(Count::Skins, &[None; 3], &[&[3, 4], &[4, 4], &[5, 4]]);
        assert_eq!((t.worth.clone(), t.riding, t.skin), (vec![1, 0, 0], 2, None), "what is left at the end is nobody's");
    }

    #[test]
    fn the_best_ball_of_a_team_counts() {
        let teams = [Some(1), Some(0), Some(1), Some(0), Some(0)];
        assert_eq!(sides(&teams), [vec![1, 3, 4], vec![0, 2]]);
        let scores: [&[u32]; 5] = [&[6, 3], &[4, 5], &[3, 9], &[5, 5], &[9, 9]];
        let t = tally(Count::Strokes, &teams, &scores);
        assert_eq!((t.worth.clone(), t.first(), t.side(4)), (vec![1, -2], vec![1], 0));
        assert_eq!(tally(Count::Points, &teams, &scores).worth, [3, 6]);
        assert_eq!(tally(Count::Skins, &teams, &scores).worth, [0, 2]);
    }

    #[test]
    fn stakes_add_up_to_nothing() {
        for (count, n) in Count::ALL.into_iter().flat_map(|c| (2..=MOST).map(move |n| (c, n))) {
            let scores: Vec<Vec<u32>> = (0..n).map(|i| (0..9).map(|h| 3 + ((i * 7 + h * 5) % 4) as u32).collect()).collect();
            let all: Vec<&[u32]> = scores.iter().map(|s| s.as_slice()).collect();
            for teams in 0..=Friends::most(n) as usize {
                let who: Vec<_> = (0..n).map(|i| (teams > 1).then(|| (i % teams) as u8)).collect();
                let t = tally(count, &who, &all);
                assert_eq!(t.stakes(5, &[0, n - 1, 1], true).iter().sum::<i32>(), 0, "{count:?}, {n}, {teams}");
            }
        }
    }

    #[test]
    fn small_contests() {
        assert_eq!([3, 4, 5, 6].map(Small::on), [Some(Small::Nearest), None, Some(Small::Longest), Some(Small::Longest)]);
        let all = [(0, 7.0), (1, 2.5), (2, 7.0)];
        assert_eq!(Small::Nearest.best(all.into_iter()), Some((1, 2.5)));
        assert_eq!(Small::Longest.best(all.into_iter()), Some((0, 7.0)));
        assert_eq!(Small::Longest.best([].into_iter()), None);
    }

    #[test]
    fn no_two_teams_have_one_colour() {
        let mut f = Friends::default();
        f.name(0, Team { name: "Us".into(), colour: 2 });
        assert_eq!([0, 1, 2, 3].map(|i| f.team(i).colour), [2, 1, 0, 3]);
        assert_eq!((f.team(0).name.as_str(), f.team(1).name.as_str()), ("Us", "Long Shots"));
        assert_eq!([(1, 2), (4, 3), (4, 5), (2, 8)].map(|(s, n)| Friends { sides: s, ..f.clone() }.sides(n)), [0, 2, 4, 2]);
    }
}
