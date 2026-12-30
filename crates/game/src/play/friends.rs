// SPDX-License-Identifier: Apache-2.0
//! Several people in one round: teams, what counts, nearest to the pin and longest drive. The rules are in
//! `fairwhirl_core::group`.

use crate::{
    app::{Mode, Player, Round, Toast, ToastKind},
    ui::first_name,
};
use fairwhirl_core::{
    Surface,
    group::{Count, Small, Tally, sides},
    round::{Outcome, ShotRecord},
    units::Units,
};

/// A small contest that was played: on which hole of the round, from 0, and who won it with how many metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Won {
    pub hole: usize,
    pub small: Small,
    pub by: Option<(usize, f64)>,
}

impl Round {
    /// Several play for the same thing, and it is no match.
    pub fn group(&self) -> bool {
        self.plan.mode == Mode::Stroke && self.players.len() > 1 && !self.plan.duel && self.ended.is_none()
    }
    pub fn in_teams(&self) -> bool {
        self.group() && self.players.iter().any(|p| p.team.is_some())
    }
    /// Something else than the strokes of each decides it.
    pub fn special(&self) -> bool {
        self.group() && (self.plan.friends.count != Count::Strokes || self.in_teams())
    }
    pub fn tally(&self) -> Option<Tally> {
        self.group().then(|| {
            let teams: Vec<_> = self.players.iter().map(|p| p.team).collect();
            let cards: Vec<_> = self.players.iter().map(|p| p.card.holes.as_slice()).collect();
            Tally::new(self.plan.friends.count, sides(&teams), &cards)
        })
    }
    /// Who stands on the podium: of a match, a game, a team or the best card.
    pub fn winner(&self) -> usize {
        // A day of a cup is about the player, whoever came along.
        if self.plan.cup.is_some() {
            return 0;
        }
        let total = |i: &usize| self.players[*i].card.total();
        if let Some(e) = &self.ended {
            return usize::from(e.duel.up < 0 && self.players.len() > 1);
        }
        if let Some(c) = &self.contest {
            return c.places().first().map_or(0, |x| x.0);
        }
        let first = self.tally().and_then(|y| Some(y.sides[*y.first().first()?].clone()));
        first.unwrap_or_default().into_iter().min_by_key(total).unwrap_or(0)
    }
    /// How a side is called: the team, or the first name of who plays alone.
    pub fn side_name(&self, side: &[usize]) -> String {
        let Some(p) = side.first().and_then(|i| self.players.get(*i)) else { return String::new() };
        p.team.map_or_else(|| first_name(&p.name).into(), |t| self.plan.friends.team(t as usize).name)
    }
    /// The small contest on a hole of this par.
    pub fn small(&self, par: u32) -> Option<Small> {
        Small::on(par).filter(|_| self.group() && self.plan.friends.small)
    }
    /// Who leads it on this hole of the round, from 0.
    pub fn leads(&self, small: Small, hole: usize) -> Option<(usize, f64)> {
        let tries = self.players.iter().enumerate();
        small.best(tries.filter_map(|(i, p)| Some((i, p.tries.iter().find(|t| t.0 as usize == hole)?.1))))
    }
    /// The small contests of the holes that everybody has finished.
    pub fn small_ones(&self) -> Vec<Won> {
        let over = self.players.iter().map(|p| p.card.holes.len()).min().unwrap_or(0);
        let of = |i: usize| {
            let small = self.small(self.players[0].card.holes[i].par)?;
            Some(Won { hole: i, small, by: self.leads(small, i) })
        };
        (0..over).filter_map(of).collect()
    }
    /// The points at stake that each side has won or lost so far.
    pub fn stakes(&self) -> Option<Vec<i32>> {
        let stake = self.plan.friends.stake;
        let t = self.tally().filter(|_| stake > 0)?;
        let small: Vec<usize> = self.small_ones().iter().filter_map(|w| Some(w.by?.0)).collect();
        Some(t.stakes(stake, &small, t.holes >= self.plan.holes))
    }
    /// A tee shot of whoever plays, for nearest to the pin or longest drive. Says so when they lead.
    pub(super) fn teed(&mut self, par: u32, shot: &ShotRecord, units: Units) -> Option<Toast> {
        let ShotRecord { end, outcome, left, total, .. } = *shot;
        let small = self.small(par)?;
        let hole = self.players[self.turn].card.holes.len();
        let far = match (outcome, small) {
            (Outcome::Holed, Small::Nearest) => 0.0,
            (Outcome::Holed, _) => total,
            (Outcome::InPlay | Outcome::Conceded(_), Small::Nearest) if end == Surface::Green => left,
            (Outcome::InPlay | Outcome::Conceded(_), Small::Longest) if matches!(end, Surface::Fairway | Surface::Green) => total,
            _ => return None,
        };
        let before = self.leads(small, hole);
        self.players[self.turn].tries.push((hole as u8, far));
        let now = self.leads(small, hole)?;
        (before.map(|b| b.0) != Some(now.0)).then(|| Toast {
            kind: ToastKind::Note,
            title: if small == Small::Nearest { "Nearest so far" } else { "Longest so far" }.into(),
            text: format!("{}, {}", first_name(&self.players[now.0].name), measure(small, now.1, units)),
        })
    }
}

impl Player {
    /// A tee shot that is hit again did not count.
    pub(super) fn untee(&mut self) {
        let hole = self.card.holes.len();
        self.tries.retain(|t| t.0 as usize != hole);
    }
}

/// How near or how long, as it is said.
pub fn measure(small: Small, far: f64, units: Units) -> String {
    match small {
        Small::Nearest => units.putt(far),
        Small::Longest => format!("{:.0} {}", units.distance(far), units.short()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::steps::tests::app;
    use fairwhirl_core::{
        Club,
        group::{Friends, MOST},
        round::{HoleResult, Putting},
    };

    fn result(par: u32, score: u32) -> HoleResult {
        HoleResult { par, score, putts: 2, penalties: 0, gir: false, fairway: None, putting: Putting::OnScreen }
    }

    /// A round of so many, on their first tee.
    fn round(players: usize, friends: Friends) -> Round {
        let mut r = app(false, None).world_mut().remove_resource::<Round>().unwrap();
        let one = r.players[0].clone();
        let sides = friends.sides(players);
        r.players = (0..players)
            .map(|i| Player {
                who: 5 + i as u64,
                name: format!("P{i} Long"),
                team: (sides > 0).then(|| i as u8 % sides),
                ..one.clone()
            })
            .collect();
        (r.plan.friends, r.plan.holes) = (friends, 3);
        r
    }

    fn drive(end: Surface, outcome: Outcome, total: f64, left: f64) -> ShotRecord {
        ShotRecord { club: Club::Driver, carry: total, total, offline: 0.0, speed: 60.0, from: Surface::Tee, end, left, outcome }
    }

    #[test]
    fn the_nearest_has_to_be_on_the_green_and_the_longest_on_the_fairway() {
        let mut r = round(3, Friends { small: true, stake: 5, ..Friends::default() });
        let units = Units::default();
        let on = Outcome::InPlay;
        assert!(r.teed(4, &drive(Surface::Fairway, on, 200.0, 100.0), units).is_none(), "nothing on a par 4");
        assert!(r.teed(3, &drive(Surface::Fringe, on, 140.0, 2.0), units).is_none(), "beside the green");
        let said = r.teed(3, &drive(Surface::Green, on, 140.0, 5.0), units).expect("the first on the green");
        assert!(said.title == "Nearest so far" && said.text.starts_with("P0, "), "{} {}", said.title, said.text);
        r.turn = 1;
        assert!(r.teed(3, &drive(Surface::Green, on, 140.0, 6.0), units).is_none(), "not nearer");
        assert_eq!(r.leads(Small::Nearest, 0), Some((0, 5.0)));
        r.turn = 2;
        assert!(r.teed(3, &drive(Surface::Green, Outcome::Holed, 140.0, 0.0), units).is_some());
        assert_eq!(r.leads(Small::Nearest, 0), Some((2, 0.0)));
        // With a mulligan it never happened.
        r.players[2].untee();
        assert_eq!(r.leads(Small::Nearest, 0), Some((0, 5.0)));
        assert!(r.small_ones().is_empty(), "the hole is not over");
        r.players.iter_mut().for_each(|p| p.card.holes.push(result(3, 3)));
        assert_eq!(r.small_ones(), [Won { hole: 0, small: Small::Nearest, by: Some((0, 5.0)) }]);
        assert_eq!(r.stakes(), Some(vec![10, -5, -5]));
        // The next hole is a par 5.
        r.turn = 0;
        assert!(r.teed(5, &drive(Surface::Rough, on, 260.0, 200.0), units).is_none());
        assert!(r.teed(5, &drive(Surface::Fairway, on, 230.0, 200.0), units).is_some());
        r.turn = 1;
        let said = r.teed(5, &drive(Surface::Fairway, on, 240.0, 200.0), units).unwrap();
        assert!(said.title == "Longest so far" && said.text.starts_with("P1, "));
        assert_eq!((r.leads(Small::Nearest, 0), r.leads(Small::Longest, 1)), (Some((0, 5.0)), Some((1, 240.0))));
    }

    #[test]
    fn whoever_has_not_asked_for_it_has_no_contests() {
        let mut r = round(3, Friends::default());
        assert!(r.group() && !r.special() && r.stakes().is_none());
        assert!(r.teed(3, &drive(Surface::Green, Outcome::InPlay, 140.0, 5.0), Units::default()).is_none());
        assert!(r.players[0].tries.is_empty());
        // Alone and in a match there is nothing of all this.
        r.players.truncate(2);
        r.plan.duel = true;
        assert!(!r.group() && r.tally().is_none());
        r.plan.duel = false;
        r.players.truncate(1);
        assert!(!r.group() && r.tally().is_none());
    }

    #[test]
    fn a_team_of_eight_people_stands_on_the_podium_with_its_best() {
        let mut r = round(MOST, Friends { sides: 2, count: Count::Points, stake: 2, ..Friends::default() });
        for (i, p) in r.players.iter_mut().enumerate() {
            // The one with the best card of all is in the team that loses.
            let scores = match i {
                0 => [4, 4, 4],
                1 => [3, 9, 9],
                3 => [9, 3, 9],
                5 => [6, 6, 3],
                _ => [9, 9, 9],
            };
            p.card.holes = scores.into_iter().map(|s| result(4, s)).collect();
        }
        assert!(r.in_teams() && r.special());
        let t = r.tally().unwrap();
        assert_eq!(
            (t.sides.clone(), t.worth.clone(), t.first()),
            (vec![vec![0, 2, 4, 6], vec![1, 3, 5, 7]], vec![6, 9], vec![1])
        );
        assert_eq!(r.winner(), 5);
        assert_eq!(
            (r.side_name(&t.sides[0]), r.side_name(&t.sides[1])),
            (r.plan.friends.team(0).name, r.plan.friends.team(1).name)
        );
        assert_eq!(r.stakes(), Some(vec![-2, 2]));
        r.plan.friends = Friends::default();
        r.players.iter_mut().for_each(|p| p.team = None);
        assert_eq!((r.winner(), r.side_name(&[3])), (0, "P3".into()));
    }
}
