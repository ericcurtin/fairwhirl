// SPDX-License-Identifier: Apache-2.0
//! What holds for everybody in a round, whoever hits the ball.

use crate::{flight::Turf, round::Limit};
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

/// The rules of the one who invites. As they come out of the box nothing is different from a round without them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct House {
    pub turns: Turns,
    /// Seconds for each shot, 0 for as long as it takes.
    pub clock: u32,
    pub limit: Limit,
    pub flag: Flag,
    pub blow: Blow,
    pub fairway: Soil,
    pub green: Soil,
    pub again: Again,
    pub circle: Circle,
    /// Nobody has any help.
    pub bare: bool,
}

/// What can be chosen for the clock.
pub const CLOCKS: [u32; 5] = [0, 30, 45, 60, 90];

impl House {
    /// The ground of the day, where something was chosen for it.
    pub fn turf(&self, day: Turf) -> Turf {
        let firm = self.fairway.firm().unwrap_or(day.firm);
        // Greens that were not chosen stay as they are, whatever the fairways are like.
        let green = self.green.firm().or(day.green).or((firm != day.firm).then_some(day.firm));
        Turf { firm, green, ..day }
    }
}

/// Who plays next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Turns {
    #[default]
    Farthest,
    Honour,
    InTurn,
    Through,
}

/// One ball on the hole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub strokes: u32,
    pub done: bool,
    /// Metres to the hole.
    pub far: f64,
}

impl Turns {
    pub const ALL: [Turns; 4] = [Turns::Farthest, Turns::Honour, Turns::InTurn, Turns::Through];

    pub fn label(self) -> &'static str {
        match self {
            Turns::Farthest => "Farthest first",
            Turns::Honour => "Winner tees off",
            Turns::InTurn => "One after another",
            Turns::Through => "Whole hole each",
        }
    }
    pub fn note(self) -> &'static str {
        match self {
            Turns::Farthest => "On the tee as in the list, then whoever is farthest from the hole.",
            Turns::Honour => "The best score of the last hole is first on the tee, then the farthest.",
            Turns::InTurn => "Always as in the list, one shot each.",
            Turns::Through => "Everybody plays to the end of the hole. Good for one ball or one mat.",
        }
    }
    /// The next one. `rank` says in which order they start.
    pub fn next(self, balls: &[Spot], rank: &[usize]) -> Option<usize> {
        let mut left = rank.iter().copied().filter(|i| balls.get(*i).is_some_and(|b| !b.done));
        match self {
            Turns::Through => left.next(),
            // The first of several that are alike.
            Turns::InTurn => left.min_by_key(|i| balls[*i].strokes),
            Turns::Farthest | Turns::Honour => left
                .clone()
                .find(|i| balls[*i].strokes == 0)
                .or_else(|| left.reduce(|a, b| if balls[b].far > balls[a].far { b } else { a })),
        }
    }
    /// In which order they start the next hole, after the scores of those they have played.
    pub fn rank<'a>(self, players: usize, holes: impl Iterator<Item = &'a [u32]>) -> Vec<usize> {
        let mut rank: Vec<usize> = (0..players).collect();
        if self == Turns::Honour {
            holes.for_each(|s| rank.sort_by_key(|i| s.get(*i).copied().unwrap_or(u32::MAX)));
        }
        rank
    }
}

/// Where the hole is cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Flag {
    #[default]
    Chance,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Flag {
    pub const ALL: [Flag; 5] = [Flag::Chance, Flag::Thursday, Flag::Friday, Flag::Saturday, Flag::Sunday];

    pub fn label(self) -> &'static str {
        match self {
            Flag::Chance => "By chance",
            Flag::Thursday => "Thursday",
            Flag::Friday => "Friday",
            Flag::Saturday => "Saturday",
            Flag::Sunday => "Sunday",
        }
    }
    /// Which of the places on a green, given how far each is from its middle.
    pub fn pick(self, places: &[f64], chance: usize) -> usize {
        let day = match self {
            Flag::Chance => return chance % places.len().max(1),
            Flag::Thursday => 0,
            Flag::Friday => 1,
            Flag::Saturday => 2,
            Flag::Sunday => 3,
        };
        let mut by: Vec<usize> = (0..places.len()).collect();
        by.sort_by(|a, b| places[*a].total_cmp(&places[*b]));
        // The last day has the hardest one, however many there are.
        by.get(day * by.len().saturating_sub(1) / 3).copied().unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blow {
    #[default]
    Course,
    Calm,
    Light,
    Fresh,
    Strong,
}

impl Blow {
    pub const ALL: [Blow; 5] = [Blow::Course, Blow::Calm, Blow::Light, Blow::Fresh, Blow::Strong];

    pub fn label(self) -> &'static str {
        match self {
            Blow::Course => "As on the course",
            Blow::Calm => "None",
            Blow::Light => "Light",
            Blow::Fresh => "Fresh",
            Blow::Strong => "Strong",
        }
    }
    /// m/s, ten metres up.
    pub fn speed(self) -> Option<f64> {
        match self {
            Blow::Course => None,
            Blow::Calm => Some(0.0),
            Blow::Light => Some(2.2),
            Blow::Fresh => Some(5.4),
            Blow::Strong => Some(9.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Soil {
    #[default]
    Usual,
    Soft,
    Medium,
    Firm,
}

impl Soil {
    pub const ALL: [Soil; 4] = [Soil::Usual, Soil::Soft, Soil::Medium, Soil::Firm];

    pub fn label(self) -> &'static str {
        match self {
            Soil::Usual => "As usual",
            Soil::Soft => "Soft",
            Soil::Medium => "Medium",
            Soil::Firm => "Firm",
        }
    }
    pub fn firm(self) -> Option<f64> {
        match self {
            Soil::Usual => None,
            Soil::Soft => Some(0.1),
            Soil::Medium => Some(0.5),
            Soil::Firm => Some(0.9),
        }
    }
}

/// Who may take a shot again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Again {
    #[default]
    Real,
    Everybody,
    Nobody,
}

impl Again {
    pub const ALL: [Again; 3] = [Again::Real, Again::Everybody, Again::Nobody];

    pub fn label(self) -> &'static str {
        match self {
            Again::Real => "With real balls",
            Again::Everybody => "On",
            Again::Nobody => "Off",
        }
    }
    pub fn allows(self, real: bool) -> bool {
        match self {
            Again::Real => real,
            Again::Everybody => true,
            Again::Nobody => false,
        }
    }
}

/// The ring round the hole inside which a putt is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Circle {
    #[default]
    Off,
    White,
    Yellow,
    Blue,
}

impl Circle {
    pub const ALL: [Circle; 4] = [Circle::Off, Circle::White, Circle::Yellow, Circle::Blue];

    pub fn label(self) -> &'static str {
        match self {
            Circle::Off => "Off",
            Circle::White => "White",
            Circle::Yellow => "Yellow",
            Circle::Blue => "Blue",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ball(strokes: u32, far: f64) -> Spot {
        Spot { strokes, done: false, far }
    }

    #[test]
    fn who_plays_next_can_be_chosen() {
        let rank = [1, 0, 2];
        let tee = [ball(0, 300.0); 3];
        assert!(Turns::ALL.iter().all(|t| t.next(&tee, &rank) == Some(1)));
        let mid = [ball(1, 90.0), ball(1, 120.0), ball(2, 150.0)];
        assert_eq!(Turns::ALL.map(|t| t.next(&mid, &rank)), [Some(2), Some(2), Some(1), Some(1)]);
        let late = [ball(3, 9.0), Spot { done: true, ..ball(3, 0.0) }, ball(2, 4.0)];
        assert_eq!(Turns::ALL.map(|t| t.next(&late, &rank)), [Some(0), Some(0), Some(2), Some(0)]);
        let done = [Spot { done: true, ..ball(3, 0.0) }; 3];
        assert!(Turns::ALL.iter().all(|t| t.next(&done, &rank).is_none()));
        // Whoever has not left the tee comes before the farthest.
        assert_eq!(Turns::Farthest.next(&[ball(1, 500.0), ball(0, 300.0)], &[0, 1]), Some(1));
    }

    #[test]
    fn the_winner_of_a_hole_tees_off_first() {
        let holes: [&[u32]; 2] = [&[5, 4, 4], &[4, 4, 4]];
        assert_eq!(Turns::Honour.rank(3, holes.into_iter()), [1, 2, 0], "after a hole that nobody won it stays");
        assert_eq!(Turns::Farthest.rank(3, holes.into_iter()), [0, 1, 2]);
    }

    #[test]
    fn the_flag_gets_harder_from_day_to_day() {
        let places = [7.0, 2.0, 9.0, 4.0];
        assert_eq!(Flag::ALL.map(|f| f.pick(&places, 2)), [2, 1, 3, 0, 2]);
        assert_eq!(Flag::ALL.map(|f| f.pick(&[3.0, 1.0], 5)), [1, 1, 1, 1, 0]);
        assert_eq!(Flag::Sunday.pick(&[], 3), 0);
    }

    #[test]
    fn only_the_ground_that_was_chosen_changes() {
        let day = Turf::default();
        assert_eq!(House::default().turf(day), day);
        let hard = House { fairway: Soil::Firm, ..House::default() }.turf(day);
        assert_eq!((hard.firm, hard.green), (0.9, Some(0.5)));
        let soft = House { green: Soil::Soft, ..House::default() }.turf(day);
        assert_eq!((soft.firm, soft.green, soft.stimp), (0.5, Some(0.1), day.stimp));
    }

    #[test]
    fn a_setting_that_is_missing_is_the_usual_one() {
        let h: House = serde_json::from_str(r#"{"clock":30}"#).unwrap();
        assert_eq!(h, House { clock: 30, ..House::default() });
    }
}
