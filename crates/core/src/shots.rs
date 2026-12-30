// SPDX-License-Identifier: Apache-2.0
//! The book of real shots: every one hit with a launch monitor, with all that is known about it.
//!
//! One line of text for each shot, behind a first line with the version. A line is only ever added: one with the same
//! time as an earlier one takes its place, which is how a shot moves to another club or is taken back. A line that
//! cannot be read costs one shot and no more.
//!
//! What is new in here needs `#[serde(default)]`, and a name of a letter or two: there are many lines.

use crate::{
    Club, Measured, Surface, Value,
    progress::{ClubShot, Day},
    round::Outcome,
};
use alloc::{
    collections::BTreeMap,
    format,
    string::{String, ToString},
    vec::Vec,
};
use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;
const NAME: &str = "fairwhirl-shots";
/// Shots kept for each player, the oldest go first. At a hundred balls a week they last for more than nine years.
pub const MOST: usize = 50_000;

/// How the club is known.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Known {
    /// The player said so.
    #[serde(rename = "t")]
    Told,
    /// No other club comes close to these numbers.
    #[serde(rename = "c")]
    Clear,
    /// The most likely one of several.
    #[default]
    #[serde(rename = "g")]
    Guess,
}

/// One real shot. Metres, m/s and degrees, to the right is positive.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RealShot {
    /// Seconds since 1970. No two shots of a player share it.
    #[serde(rename = "t")]
    pub at: i64,
    /// The same for all shots of a round, also when it is carried on with later.
    #[serde(rename = "r")]
    pub round: u64,
    #[serde(rename = "c")]
    pub course: String,
    /// From 1.
    #[serde(rename = "h")]
    pub hole: u32,
    #[serde(rename = "p")]
    pub par: u32,
    /// Which stroke of the hole it was, from 1, penalties not counted.
    #[serde(rename = "s")]
    pub stroke: u32,
    /// On the range or in practice, not in a round that counts.
    #[serde(rename = "m", default, skip_serializing_if = "no")]
    pub practice: bool,
    #[serde(rename = "k")]
    pub club: Club,
    #[serde(rename = "q", default)]
    pub known: Known,
    #[serde(rename = "l", default, skip_serializing_if = "no")]
    pub left_handed: bool,
    /// Where it was hit from and where it came to rest.
    #[serde(rename = "f")]
    pub from: Surface,
    #[serde(rename = "e")]
    pub end: Surface,
    #[serde(rename = "o")]
    pub outcome: Outcome,
    /// To the flag before and after, and how much higher the flag stands than the ball did.
    #[serde(rename = "d")]
    pub pin: f32,
    #[serde(rename = "x")]
    pub left: f32,
    #[serde(rename = "u", default)]
    pub rise: f32,
    /// The line aimed at, beside the one to the flag. Every sideways number of the shot counts from it.
    #[serde(rename = "a", default)]
    pub aim: f32,
    /// From behind and from the left, m/s at ten metres.
    #[serde(rename = "w", default)]
    pub wind: [f32; 2],
    /// kg/m3
    #[serde(rename = "y", default)]
    pub air: f32,
    /// What the lie left of the ball speed. 1 where it took nothing.
    #[serde(rename = "j", default = "one", skip_serializing_if = "whole")]
    pub lie_keeps: f32,
    /// The monitor.
    #[serde(rename = "b", default)]
    pub monitor: String,
    /// Taken back by a mulligan. It was hit all the same.
    #[serde(rename = "z", default, skip_serializing_if = "no")]
    pub again: bool,
    /// Taken out by the player: it stays in the book and counts for nothing.
    #[serde(rename = "v", default, skip_serializing_if = "no")]
    pub out: bool,
    /// Everything measured, with guesses told apart and the rest missing, and how it flew here.
    #[serde(rename = "n", with = "crate::measured::tight")]
    pub all: Measured,
}

fn no(v: &bool) -> bool {
    !v
}
fn one() -> f32 {
    1.0
}
fn whole(v: &f32) -> bool {
    *v == 1.0
}

/// A hundredth is finer than any of it is known.
pub fn round(v: f64) -> f32 {
    libm::round(v * 100.0) as f32 / 100.0
}

/// The first line of a book.
pub fn head() -> String {
    format!("{NAME} {VERSION}\n")
}

/// The version of a book, if it is one.
pub fn version(text: &str) -> Option<u32> {
    text.lines().next()?.strip_prefix(NAME)?.trim().parse().ok()
}

impl RealShot {
    /// Its line in the book.
    pub fn line(&self) -> serde_json::Result<String> {
        Ok(serde_json::to_string(self)?.to_string() + "\n")
    }
    /// What the numbers of a club need of it. `zone` is local time in seconds from the usual one.
    pub fn club_shot(&self, zone: i64) -> Option<ClubShot> {
        let of = |v| self.all.get(v).map(|x| x.0 as f32);
        Some(ClubShot {
            day: (self.at + zone).div_euclid(86_400) as Day,
            carry: of(Value::Carry)?,
            offline: of(Value::Offline)?,
            good: true,
            real: true,
            all: self.all,
        })
    }
}

/// All shots of a book, in the order they were hit. None for one of a later version.
pub fn read(text: &str) -> Option<Vec<RealShot>> {
    if version(text)? > VERSION {
        return None;
    }
    let lines = text.lines().skip(1).filter_map(|l| serde_json::from_str::<RealShot>(l).ok());
    Some(lines.map(|s| (s.at, s)).collect::<BTreeMap<_, _>>().into_values().collect())
}

/// The book again with each shot once and only the newest [`MOST`].
pub fn tidy(text: &str) -> Option<String> {
    let all = read(text)?;
    let lines = all[all.len().saturating_sub(MOST)..].iter().filter_map(|s| s.line().ok());
    Some(core::iter::once(head()).chain(lines).collect())
}

#[cfg(test)]
pub fn sample(at: i64) -> RealShot {
    use crate::Value::*;
    let mut all = Measured::default();
    for (v, x) in [
        (BallSpeed, 66.98),
        (Launch, 12.51),
        (Direction, -1.2),
        (Axis, -5.13),
        (ClubSpeed, 44.03),
        (Attack, -3.52),
        (Path, -2.04),
        (Face, 1.51),
        (Backswing, 0.77),
        (Downswing, 0.26),
        (FollowThrough, 0.41),
        (Carry, 211.38),
        (Total, 229.72),
        (Offline, -14.61),
        (Apex, 27.46),
        (Landing, 38.27),
    ] {
        all.set(v, x);
    }
    all.guess(Spin, 2811.52);
    RealShot {
        at,
        round: 1_234_567_890_123,
        course: "porto-velara".into(),
        hole: 12,
        par: 4,
        stroke: 1,
        practice: false,
        club: Club::Driver,
        known: Known::Clear,
        left_handed: false,
        from: Surface::Tee,
        end: Surface::Fairway,
        outcome: Outcome::InPlay,
        pin: 371.42,
        left: 143.88,
        rise: -3.21,
        aim: 2.35,
        wind: [-3.42, 1.27],
        air: 1.19,
        lie_keeps: 1.0,
        monitor: "Garmin R10".into(),
        again: false,
        out: false,
        all,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Value;

    #[test]
    fn a_book_is_read_as_it_was_written() {
        let mut book = head();
        for at in [100, 200, 300] {
            book += &sample(at).line().unwrap();
        }
        // The player says it was another club, and takes the last one back.
        let told = RealShot { club: Club::Wood3, known: Known::Told, ..sample(200) };
        let back = RealShot { again: true, lie_keeps: 0.9, left_handed: true, ..sample(300) };
        book += &(told.line().unwrap() + &back.line().unwrap());
        assert_eq!(read(&book).unwrap(), [sample(100), told, back]);
        assert_eq!(read(&tidy(&book).unwrap()), read(&book));
        let s = &read(&book).unwrap()[0].all;
        assert_eq!((s.sure(Value::Spin), s.get(Value::Spin).map(|x| x.1), s.get(Value::Loft)), (None, Some(true), None));
    }

    #[test]
    fn damage_costs_one_shot_and_a_later_version_is_left_alone() {
        let line = sample(1).line().unwrap();
        let book = head() + &line + &line[..90] + "\n\u{0}\u{0}\n" + &sample(2).line().unwrap() + &line[..40];
        assert_eq!(read(&book).unwrap(), [sample(1), sample(2)]);
        assert_eq!((read("fairwhirl-shots 2\n"), read(""), read("something else\n")), (None, None, None));
        // What a later version adds to a line is passed over.
        let more = line.replace("{\"t\"", "{\"new\":[1],\"t\"");
        assert_eq!(read(&(head() + &more)).unwrap(), [sample(1)]);
    }

    /// So many bytes a shot, and with them the size of a full book.
    #[test]
    fn a_full_book_stays_small() {
        let line = sample(1_798_500_000).line().unwrap();
        assert!(line.len() < 380, "{} bytes: {line}", line.len());
        assert!(MOST * line.len() < 20_000_000);
    }

    #[test]
    fn the_oldest_go_first() {
        let mut book = head();
        for at in 0..(MOST + 5) as i64 {
            book += &sample(at).line().unwrap();
        }
        let left = read(&tidy(&book).unwrap()).unwrap();
        assert_eq!((left.len(), left[0].at), (MOST, 5));
    }
}
