// SPDX-License-Identifier: Apache-2.0
//! What the screens and the round share. Screens read [`Hud`], [`Profile`] and
//! [`Round`], and send [`Act`]. They never change a round themselves.

use crate::{platform::here, quality::Tier};
use bevy::prelude::*;
use fairwhirl_content::{
    Course, Golfer,
    course::{RANGE_AT, Sky, the_range},
};
use fairwhirl_core::{
    Club, Measured, Shown, Surface,
    bag::{Habits, Sets},
    games::{Bests, Contest, Grade, Sport},
    ground::Lies,
    group::{Friends, Tally},
    help::Help,
    house::House,
    progress::{Achievement, ClubShot, Day, Fact, Gain, Metric, Progress, Stamp},
    range::{self, Goal, Hit, Pattern, Target},
    round::{Card, HoleResult, PuttRule, Putting, Tees},
    shots::RealShot,
    swing::{Assist, Contact, ShotKind},
    tips::{Coach, Tip},
    units::Units,
};
use glam::DVec2;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Screen {
    /// Pictures and models are being read.
    #[default]
    Loading,
    Title,
    Home,
    Golfers,
    /// Who's playing?
    Who,
    /// A new player, or a change to one.
    Name,
    /// Everybody's numbers.
    Players,
    /// Course, holes, putting rule, then play.
    Courses,
    /// All courses: those that are here, and those to fetch.
    Shelf,
    /// The rules for everybody.
    Rules,
    /// What several people play for, and their teams.
    Friends,
    /// The games on the range.
    Games,
    /// The range, a green to chip and putt, and drills.
    Drills,
    /// Three days against a field: the board, and what is played next.
    Cup,
    Play,
    /// After the last hole.
    Results,
    Progress,
    Settings,
    Sensor,
}

/// Course, golfers and achievements, read once.
#[derive(Resource)]
pub struct Book {
    pub courses: Vec<Course>,
    pub golfers: Vec<Golfer>,
    pub awards: Vec<Achievement>,
}

impl Book {
    /// A course by its place in the list, or the range.
    pub fn course(&self, i: usize) -> &Course {
        if i == RANGE_AT { the_range() } else { &self.courses[i] }
    }

    pub fn golfer(&self, id: &str) -> &Golfer {
        self.golfers.iter().find(|g| g.id == id).unwrap_or(&self.golfers[0])
    }

    /// The courses here, then those of which the program knows the holes. Records may be from any of them.
    pub fn known(&self) -> impl Iterator<Item = &Course> {
        let here = |id: &str| self.courses.iter().any(|c| c.id == id);
        self.courses.iter().chain(fairwhirl_content::course::own().iter().filter(move |c| !here(&c.id)))
    }

    /// What a course is called, also when it is not here.
    pub fn called(&self, id: &str) -> String {
        let name = self.known().find(|c| c.id == id).map(|c| c.name.clone());
        name.unwrap_or_else(|| {
            let word = |w: &str| w[..1].to_uppercase() + &w[1..];
            id.split('-').filter(|w| w.is_ascii() && !w.is_empty()).map(word).collect::<Vec<_>>().join(" ")
        })
    }
}

/// One person: everything that is theirs. The one in play is a resource, the
/// rest wait in [`crate::roster::Roster`].
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// Never changes, unlike the name.
    pub id: u64,
    pub name: String,
    /// Index into [`CREW`].
    pub colour: u8,
    /// Seconds since 1970 of the last round.
    pub last: i64,
    /// The day it was deleted. It can come back for [`KEPT`] days.
    pub gone: Option<Day>,
    /// Never written to a file.
    #[serde(skip)]
    pub guest: bool,
    pub progress: Progress,
    pub settings: Settings,
    pub golfer: String,
    /// The interactive lesson was finished or skipped.
    pub taught: bool,
    /// Rounds started, used to number them.
    pub rounds: u64,
    /// The last finished rounds, newest first.
    pub history: Vec<Past>,
    /// Nearest ball to each flag of the range, metres: on the screen and with real clubs.
    pub flags: [Vec<Option<f32>>; 2],
    /// Matches against each golfer.
    pub duels: std::collections::BTreeMap<String, crate::play::rival::Tally>,
    /// Their best in the games on the range.
    pub games: Bests,
    /// The cup that is played now, or was last, and those that are over, newest first.
    pub cup: Option<fairwhirl_core::cup::Cup>,
    pub cups: Vec<crate::play::cup::Past>,
}

impl Profile {
    /// What a caddie knows about how they hit real balls.
    pub fn habits(&self) -> Habits {
        self.progress.habits(&self.settings.sets)
    }
    /// Not one hole played and no name given.
    pub fn blank(&self) -> bool {
        self.name.is_empty() && self.progress.xp == 0 && self.history.is_empty()
    }
    /// Has not finished a hole yet, but for the lesson.
    pub fn novice(&self) -> bool {
        self.history.is_empty() && !self.progress.counts.contains_key(&Metric::Holes)
    }
    /// What to call them, also before they have said.
    pub fn called(&self) -> &str {
        if self.name.is_empty() { "Player" } else { &self.name }
    }
}

/// Days a deleted player can be brought back.
pub const KEPT: Day = 30;
/// Finished rounds kept for each player.
pub const ROUNDS_KEPT: usize = 300;

/// Colours that tell players apart, always together with the name.
pub const CREW: [u32; 8] = [0xF2463A, 0x2E8BFF, 0xFFB51F, 0x12A594, 0x8B5CF6, 0xEC4899, 0x5E7A12, 0x0E7490];

/// A finished round.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "AnyPast")]
pub struct Past {
    pub day: Day,
    pub course: String,
    pub golfer: String,
    pub card: Card,
    /// Hit with real clubs.
    pub sensor: bool,
    /// The most swing help there was. Nobody knows it of older rounds.
    pub help: Option<Assist>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum AnyPast {
    New {
        day: Day,
        course: String,
        golfer: String,
        card: Card,
        #[serde(default)]
        sensor: bool,
        #[serde(default)]
        help: Option<Assist>,
    },
    /// As the first version wrote it.
    Old(Day, String, String, Card),
}

impl From<AnyPast> for Past {
    fn from(a: AnyPast) -> Self {
        match a {
            AnyPast::New { day, course, golfer, card, sensor, help } => Self { day, course, golfer, card, sensor, help },
            AnyPast::Old(day, course, golfer, card) => Self { day, course, golfer, card, sensor: false, help: None },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Colours {
    #[default]
    Usual,
    /// Blue and orange in place of green and red.
    Safe,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub units: Units,
    pub left_handed: bool,
    pub assist: Assist,
    /// `None` chooses by measuring.
    pub quality: Option<Tier>,
    /// What measuring found. Version 0.1.0 also counted the wait for the screen, so what it
    /// wrote as `measured` is not read.
    #[serde(rename = "judged")]
    pub measured: Option<Tier>,
    /// Even the lowest one was too slow.
    pub plain: bool,
    /// A second start has measured again.
    pub again: bool,
    /// In a window. Otherwise the game fills the screen.
    pub windowed: bool,
    /// Small picture, thirty frames a second and little memory, from the next start on.
    pub handheld: bool,
    pub vsync: bool,
    /// Which way up a phone shows the game.
    pub hold: crate::turn::Hold,
    /// 0 to 1.
    pub music: f32,
    pub effects: f32,
    pub ambience: f32,
    /// 0.8 to 1.6.
    pub text: f32,
    pub calm: bool,
    /// Special effects for good shots.
    pub wild: crate::wow::Wild,
    pub colours: Colours,
    pub rumble: bool,
    /// Full pull as a share of screen height.
    pub reach: f32,
    pub meter: MeterSide,
    pub with: Scheme,
    /// How they putt on the screen, and what counts for them everywhere.
    pub rule: PuttRule,
    /// How they putt with a launch monitor. `None` in what was written before the two were kept apart.
    #[serde(default)]
    pub putting_real: Option<Putting>,
    pub short: Short,
    /// The game aims their putts on the screen.
    pub aims: bool,
    /// The rules of a round, when they are the first in it.
    pub house: House,
    /// And what counts between several.
    pub friends: Friends,
    pub sensor: SensorKind,
    /// From where a shot with a launch monitor is seen.
    pub camera: SensorView,
    /// In a group they swing on the screen though a launch monitor is there.
    pub thumb: bool,
    /// On the range the camera stays at the ball.
    pub stays: bool,
    pub field: Field,
    /// Where the line of a real ball runs away on the screen, as a share of its width right of the middle: for whoever does
    /// not stand before the middle.
    pub line: f32,
    pub port: u16,
    pub lan: bool,
    /// Metres from monitor to ball.
    pub tee_distance: Option<f64>,
    /// Metres above the sea where you play, for a monitor that wants it.
    pub altitude: f64,
    pub conditions: Conditions,
    /// The clubs they bring, and those that stay at home.
    pub sets: Sets,
    /// What stands on the screen after a real shot.
    pub numbers: Shown,
    /// A word about the swing after one that did not go well.
    pub tips: bool,
    /// What the game does to their real balls.
    pub help: Help,
    pub updates: Updates,
    /// Phones fetch new versions only where it costs nothing.
    pub wifi_only: bool,
    /// What each golfer wears, by golfer.
    pub outfits: BTreeMap<String, u8>,
}

/// The day that measured shots are played on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Conditions {
    /// m/s. `None` takes the wind of the course.
    pub wind: Option<f64>,
    /// 0 soft, 0.5 normal, 1 hard.
    pub firm: f64,
    /// Feet on the stimpmeter.
    pub stimp: f64,
    pub celsius: f64,
    /// Metres above the sea.
    pub altitude: f64,
    /// 0 to 1.
    pub humidity: f64,
    pub lies: Lies,
}

impl Default for Conditions {
    /// Sea level, 24 degrees (75 F), normal turf.
    fn default() -> Self {
        Self { wind: None, firm: 0.5, stimp: 10.5, celsius: 24.0, altitude: 0.0, humidity: 0.5, lies: Lies::Realistic }
    }
}

impl Settings {
    /// The model of a golfer in the chosen clothes.
    pub fn worn<'a>(&self, g: &'a Golfer) -> &'a str {
        g.worn(self.outfits.get(&g.id).map_or(0, |i| *i as usize))
    }

    /// The rule they play by, with real balls or on the screen.
    pub fn rule_with(&self, real: bool) -> PuttRule {
        let putting = match self.rule.putting {
            _ if real => self.putting_real.unwrap_or(Putting::None),
            Putting::Real => Putting::OnScreen,
            p => p,
        };
        PuttRule { putting, short: self.short.on(real), ..self.rule }
    }

    /// Keeps a rule that was chosen, for this way to play only.
    pub fn choose(&mut self, rule: PuttRule, real: bool) {
        if real {
            self.putting_real = Some(rule.putting);
        } else {
            self.rule.putting = rule.putting;
        }
        self.rule = PuttRule { fringe: rule.fringe, one: rule.one, two: rule.two, chip: rule.chip, ..self.rule };
    }

    /// Whether they hit real balls in a round of so many.
    pub fn hits_real(&self, players: usize) -> bool {
        self.sensor != SensorKind::Off && !(self.thumb && players > 1)
    }

    /// There was one rule for both, and a launch monitor changed it.
    pub fn part_putting(&mut self, sensor: SensorKind) {
        if self.putting_real.is_none() {
            let changed = sensor != SensorKind::Off && self.rule.putting == Putting::None;
            if changed || self.rule.putting == Putting::Real {
                self.rule.putting = Putting::OnScreen;
            }
            self.putting_real = Some(Putting::None);
        }
    }

    /// Takes over what belongs to a person. The rest belongs to the device.
    pub fn own(&mut self, o: &Settings) {
        (self.units, self.left_handed, self.assist, self.rule) = (o.units, o.left_handed, o.assist, o.rule);
        (self.meter, self.with, self.short) = (o.meter, o.with, o.short);
        (self.camera, self.thumb, self.putting_real) = (o.camera, o.thumb, o.putting_real);
        (self.tips, self.aims, self.help) = (o.tips, o.aims, o.help);
        (self.stays, self.field) = (o.stays, o.field);
        self.outfits = o.outfits.clone();
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            units: Units::Yards,
            left_handed: false,
            assist: Assist::Relaxed,
            quality: None,
            measured: None,
            plain: false,
            again: false,
            windowed: false,
            handheld: false,
            vsync: true,
            hold: default(),
            music: 0.5,
            effects: 0.8,
            ambience: 0.6,
            text: 1.0,
            calm: false,
            wild: default(),
            colours: Colours::Usual,
            rumble: true,
            reach: 0.32,
            meter: MeterSide::Hand,
            with: Scheme::Left,
            rule: PuttRule { putting: Putting::OnScreen, fringe: false, ..Default::default() },
            putting_real: Some(Putting::None),
            short: Short::Off,
            aims: false,
            house: House::default(),
            friends: Friends::default(),
            sensor: SensorKind::Off,
            camera: SensorView::Eyes,
            thumb: false,
            stays: false,
            field: Field::default(),
            line: 0.0,
            port: fairwhirl_sensors::DEFAULT_PORT,
            lan: false,
            tee_distance: None,
            altitude: 0.0,
            conditions: Conditions::default(),
            sets: default(),
            numbers: default(),
            tips: true,
            help: Help::default(),
            updates: default(),
            wifi_only: true,
            outfits: default(),
        }
    }
}

/// Whether the shortest putts are given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Short {
    #[default]
    Off,
    /// Not with a launch monitor.
    Screen,
    Always,
}

impl Short {
    pub fn on(self, with_sensor: bool) -> bool {
        self == Short::Always || self == Short::Screen && !with_sensor
    }
}

/// Whether newer versions come by themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Updates {
    #[default]
    Automatic,
    Ask,
    Off,
}

impl Updates {
    pub const ALL: [Self; 3] = [Self::Automatic, Self::Ask, Self::Off];
}

/// How to swing. Mouse and touch always drag, but for the clicks. The keyboard always clicks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scheme {
    #[default]
    Left,
    Right,
    /// Start, power, strike.
    Clicks,
}

impl Scheme {
    pub const ALL: [Self; 3] = [Self::Left, Self::Right, Self::Clicks];
}

/// Where the meter of the swing stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeterSide {
    /// Beside the ball, where the golfer is not.
    #[default]
    Hand,
    Left,
    Right,
}

/// What the camera shows of play with a launch monitor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SensorView {
    /// What the player's own eyes would see, then the ball.
    #[default]
    Eyes,
    /// As on screen, with the golfer in front.
    Behind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SensorKind {
    #[default]
    Off,
    R10,
    OpenConnect,
    FlightScope,
    SquareOmni,
    ExPutt,
    Simulated,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Stroke,
    /// One hole, balls without end, nothing counts towards a score.
    Practice,
    /// Every ball from the tee of one hole, with the numbers of the last ones beside it.
    Range,
    /// The short lesson.
    Lesson,
}

impl Mode {
    /// One hole for as long as the player likes, and no score.
    pub fn free(self) -> bool {
        matches!(self, Mode::Practice | Mode::Range)
    }
}

/// A player in a round, and the golfer they play as.
#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    pub who: u64,
    pub golfer: String,
}

/// Somebody whom the computer plays: how well, from -2 to 1, and at which level.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bot {
    pub form: f64,
    pub level: u32,
}

/// The range as somebody wants it: which flag, what light and what wind.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Field {
    /// The nearest is 0.
    pub flag: usize,
    /// Index into [`LIGHTS`].
    pub light: usize,
    /// m/s, and where it blows to in eighths of a turn from straight ahead to the right.
    pub wind: f32,
    pub to: u8,
    pub goal: Goal,
    /// How far the painted ring is and how wide the fairway, in the player's own unit.
    pub far: u16,
    pub wide: u16,
    /// After so many balls the ring moves by itself, between these two. 0 is never.
    pub every: u8,
    pub short: u16,
    pub long: u16,
}

impl Default for Field {
    fn default() -> Self {
        Self { flag: 3, light: 0, wind: 0.0, to: 0, goal: Goal::Flag, far: 150, wide: 30, every: 0, short: 50, long: 200 }
    }
}

/// Skies of the range, and what they are called.
pub const LIGHTS: [(Sky, &str); 4] = [(Sky::Day, "Day"), (Sky::Gold, "Evening"), (Sky::Dusk, "Dusk"), (Sky::Grey, "Grey sky")];

impl Field {
    pub fn blows(&self) -> Vec2 {
        let a = self.to as f32 * std::f32::consts::FRAC_PI_4;
        Vec2::new(a.sin(), -a.cos()) * self.wind
    }
    /// Between these the ring can be.
    pub fn reach(&self) -> (u16, u16) {
        let whole = |v: u16| v.clamp(range::FAR.0, range::FAR.1);
        if self.every == 0 { range::FAR } else { (whole(self.short.min(self.long)), whole(self.long)) }
    }
    pub fn target(&self, u: Units) -> Target {
        let (short, long) = self.reach();
        match self.goal {
            Goal::Flag => Target::Flag(self.flag),
            Goal::Ring => Target::ring(self.far.clamp(short, long), u),
            Goal::Lane => Target::lane(self.wide.clamp(range::WIDE.0, range::WIDE.1), u),
        }
    }
    /// The arrows: another flag of so many, the ring farther away, or the fairway wider.
    pub fn step(&mut self, by: i32, flags: usize) {
        let to = |v: u16, (a, b): (u16, u16)| (v.clamp(a, b) as i32 + by * range::STEP as i32).clamp(a as i32, b as i32) as u16;
        match self.goal {
            Goal::Flag => self.flag = (self.flag as i32 + by).rem_euclid(flags as i32) as usize,
            Goal::Ring => self.far = to(self.far, self.reach()),
            Goal::Lane => self.wide = to(self.wide, range::WIDE),
        }
    }
    /// The same ground, light and air.
    pub fn same_place(&self, o: &Field) -> bool {
        (self.light, self.wind, self.to) == (o.light, o.wind, o.to)
    }
}

/// The balls of a club on the range from above: where its name stands on the screen, on which side of them (1 is the right),
/// and how far it carries.
pub type Patch = (Club, Vec2, f32, f64);

/// What to play. Insert it, then go to [`Screen::Play`].
#[derive(Resource, Clone, Debug, Default)]
pub struct Plan {
    pub course: usize,
    /// First hole from 0, and how many.
    pub first: usize,
    pub holes: usize,
    /// Which ones, where they do not simply follow each other.
    pub list: Vec<usize>,
    pub house: House,
    /// What counts between several.
    pub friends: Friends,
    pub mode: Mode,
    /// Up to [`MOST`](fairwhirl_core::group::MOST).
    pub players: Vec<Seat>,
    /// The team of each of them, where there are teams.
    pub teams: Vec<u8>,
    pub seed: u64,
    /// Two play against each other, hole by hole.
    pub duel: bool,
    /// The golfer who plays against the only player.
    pub rival: Option<(String, Bot)>,
    /// What the range is like.
    pub field: Field,
    /// Some balls with each club, right from the first one.
    pub fit: bool,
    /// The first ball lies beside the green, and each is played until it is in.
    pub chip: bool,
    /// One of the games on the range.
    pub contest: Option<(Sport, Grade)>,
    /// It is a day of a cup.
    pub cup: Option<crate::play::cup::Leg>,
}

impl Plan {
    /// The hole that is played as number `i` from 0, on a course with so many.
    pub fn at(&self, i: usize, all: usize) -> usize {
        self.list.get(i).copied().unwrap_or(self.first + i) % all.max(1)
    }
    /// The whole course from its first hole on.
    pub fn whole(&self, all: usize) -> bool {
        self.list.is_empty() && self.first == 0 && self.holes == all
    }
}

/// One player's round so far.
#[derive(Clone, Debug)]
pub struct Player {
    pub who: u64,
    pub name: String,
    pub colour: u8,
    pub golfer: String,
    pub card: Card,
    /// The number of this round in their own book.
    pub number: u64,
    /// Everything earned in this round.
    pub gain: Gain,
    /// Level, XP into it and XP it takes.
    pub level: (u32, u64, u64),
    /// Off once a hole was picked up or a mulligan was taken: the total is no record.
    pub whole: bool,
    /// The putting rule of each hole played.
    pub rules: Vec<String>,
    pub tees: Tees,
    /// How often they have felt each way in this round.
    pub felt: [u32; 6],
    /// How they want to see their real shots.
    pub view: SensorView,
    /// They hit real balls, where there is a launch monitor.
    pub real: bool,
    /// Whoever putts on the screen shares one, everybody with real balls has their own.
    pub rule: PuttRule,
    /// How often the way of a putt may still be shown.
    pub previews: u8,
    /// The most swing help they had for a swing on screen in this round.
    pub help: Option<Assist>,
    /// Something was earned on this hole, so a card comes at its end.
    pub news: bool,
    /// What went into their book on this hole, for a game that ends before it is on the disk.
    pub facts: Vec<(Stamp, Fact)>,
    /// The computer plays this one.
    pub bot: Option<Bot>,
    /// The holes of a play-off. They are on no card.
    pub extra: Vec<HoleResult>,
    pub team: Option<u8>,
    /// Tee shots that count for nearest to the pin or longest drive: which hole of the round, from 0, and metres.
    pub tries: Vec<(u8, f64)>,
}

impl Player {
    /// The hole that was played last.
    pub fn last(&self) -> Option<&HoleResult> {
        self.extra.last().or(self.card.holes.last())
    }
    /// Which hole of a play-off they are on, from 1, or 0 before it.
    pub fn beyond(&self, holes: usize) -> usize {
        if self.card.holes.len() < holes { 0 } else { self.extra.len() + 1 }
    }
}

/// How often in a round.
pub const PREVIEWS: u8 = 3;

/// The round being played, or the last one played.
#[derive(Resource, Clone, Debug, Default)]
pub struct Round {
    /// Rises by one for each round since the game started.
    pub id: u64,
    pub plan: Plan,
    pub players: Vec<Player>,
    /// Index into `players`.
    pub turn: usize,
    /// Hole on the course, from 0.
    pub hole: usize,
    /// Somebody hits real balls.
    pub with_sensor: bool,
    /// The last one last.
    pub shots: Vec<Struck>,
    /// How far from the flag the last ball lies on the range, metres.
    pub near: Option<f32>,
    /// How the match in it ended, once it has.
    pub ended: Option<crate::play::rival::Ended>,
    /// A level match stays halved, without a play-off.
    pub agreed: bool,
    pub log: Log,
    /// On the range some balls are hit with each club, from this shot on.
    pub fitting: Option<usize>,
    /// A game on the range, and how it stands.
    pub contest: Option<Contest>,
    /// Where somebody put ball and flag.
    pub put: crate::play::put::Put,
}

/// Balls with each club until its distance is known.
pub const FIT: usize = 5;

/// Real shots on their way to the players' books.
#[derive(Clone, Debug, Default)]
pub struct Log {
    /// All of this round by their time, and whose they are.
    all: BTreeMap<i64, (u64, RealShot)>,
    /// Not handed over yet.
    pub due: Vec<(u64, RealShot)>,
    /// Who has been told what about their swing in this round.
    pub coaches: BTreeMap<u64, Coach>,
}

impl Log {
    /// Its time is its name, so no two have the same.
    pub fn add(&mut self, who: u64, mut shot: RealShot) -> i64 {
        shot.at = shot.at.max(self.all.last_key_value().map_or(0, |l| l.0 + 1));
        self.due.push((who, shot.clone()));
        let at = shot.at;
        self.all.insert(at, (who, shot));
        at
    }
    /// The last one of this player was not quite like that.
    pub fn change(&mut self, who: u64, how: impl FnOnce(&mut RealShot)) {
        if let Some(mut l) = self.all.last_entry().filter(|l| l.get().0 == who) {
            how(&mut l.get_mut().1);
            self.due.push(l.get().clone());
        }
    }
    /// Taken out by the player, or in again.
    pub fn out(&mut self, at: i64, out: bool) {
        if let Some(l) = self.all.get_mut(&at) {
            l.1.out = out;
            self.due.push(l.clone());
        }
    }
}

impl Round {
    /// All holes are played, and a match in it has an end.
    pub fn done(&self) -> bool {
        let full = self.players.first().is_none_or(|p| p.card.holes.len() >= self.plan.holes);
        full && (self.ended.is_some() || crate::play::rival::Duel::of(self).is_none_or(|d| d.over))
    }
    /// A match is level after its last hole, or after one of the play-off.
    pub fn tied(&self) -> bool {
        self.ended.is_none() && crate::play::rival::Duel::of(self).is_some_and(|d| d.left == 0 && !d.over)
    }
    /// Which hole of the round comes next, from 0. A play-off begins again with the first.
    pub fn ahead(&self) -> usize {
        let Some(p) = self.players.first() else { return 0 };
        if p.card.holes.len() < self.plan.holes { p.card.holes.len() } else { p.extra.len() }
    }
    /// Balls with this club since the clubs are hit one after the other.
    pub fn fitted(&self, c: Club) -> usize {
        self.shots.iter().skip(self.fitting.unwrap_or(0)).filter(|s| !s.out && s.shot.club == c).count()
    }
    /// Which club is next: the one in the hand until it has its balls, then the longer ones, then what was left out.
    pub fn due(&self, now: Club, clubs: impl Iterator<Item = Club>) -> Option<Club> {
        let left: Vec<Club> = clubs.filter(|c| self.fitted(*c) < FIT).collect();
        left.iter().rfind(|c| **c <= now).or(left.last()).copied()
    }
    /// Nobody stands at the ball: whose turn it is sees with their own eyes, and swings before the screen.
    pub fn bare(&self) -> bool {
        self.real() && self.players.get(self.turn).is_some_and(|p| p.view == SensorView::Eyes)
    }
    /// The help for a swing on the screen: none for anybody where the rules say so.
    pub fn assist(&self, own: &Settings) -> Assist {
        if self.plan.house.bare { Assist::Bare } else { own.assist }
    }
    /// Whoever plays now gets no advice and sees no marks.
    pub fn alone(&self, own: &Settings) -> bool {
        self.plan.mode != Mode::Lesson && (self.plan.house.bare || !self.real() && own.assist == Assist::Bare)
    }
    /// Whose turn it is hits a real ball.
    pub fn real(&self) -> bool {
        self.hits_real(self.turn)
    }
    pub fn hits_real(&self, player: usize) -> bool {
        self.with_sensor && self.players.get(player).is_some_and(|p| p.real)
    }
    /// What a player's scores are kept under: how they putt and their own tee.
    pub fn rule_of(&self, player: usize) -> PuttRule {
        PuttRule { tees: self.players[player].tees, ..self.players[player].rule }
    }
    /// The rule of whose turn it is.
    pub fn rule(&self) -> PuttRule {
        self.rule_of(self.turn)
    }
    /// Another rule for whose turn it is, and for those who share it.
    pub fn set_rule(&mut self, rule: PuttRule) {
        let real = self.real();
        // When a hole is over is no matter of one player.
        let rule = PuttRule { limit: self.plan.house.limit, ..rule };
        for i in 0..self.players.len() {
            if i == self.turn || !real && !self.hits_real(i) {
                self.players[i].rule = rule;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// The hole is being made.
    #[default]
    Loading,
    Flyover,
    /// Choosing club and line. The swing starts from here.
    Aim,
    /// The gesture is under way.
    Swing,
    Flight,
    /// The ball is at rest, short pause with the result.
    Rest,
    /// The hole is over: score name, then the card.
    HoleOver,
    Replay,
}

impl Hud {
    /// No page is open any more.
    pub fn play_on(&mut self) {
        (self.paused, self.help, self.balls, self.clubs, self.quick) = Default::default();
    }
}

/// What the player sees during a round. Written every frame by the round.
#[derive(Resource, Clone, Debug, Default)]
pub struct Hud {
    pub stage: Stage,
    /// The keyboard was used last.
    pub typed: bool,
    pub paused: bool,
    /// The pause page shows the controls.
    pub help: bool,
    /// The pause page shows the balls of the range.
    pub balls: bool,
    /// Or what the clubs do.
    pub clubs: bool,
    /// They were asked for in the middle of play, and lead back there.
    pub quick: bool,
    /// The player wants to see nothing but the picture, or no sign at the flag.
    pub hide: bool,
    pub no_sign: bool,
    /// From 1.
    pub hole: usize,
    pub hole_name: String,
    pub par: u32,
    /// Metres.
    pub length: f64,
    pub to_pin: f64,
    /// Pin height above the ball, metres.
    pub rise: f64,
    /// Strokes so far on this hole, and the round to par.
    pub strokes: u32,
    /// In the hole, or picked up.
    pub finished: bool,
    pub to_par: i32,
    /// m/s, and radians clockwise from the way the player looks.
    pub wind: f64,
    pub wind_turn: f64,
    pub lie: Surface,
    /// Share of ball speed this lie leaves.
    pub lie_keeps: f64,
    pub club: Option<Club>,
    /// Real clubs: this one is only advice, not picked by hand.
    pub advice: bool,
    /// Real clubs: what the last shot was hit with, and whether the player said so.
    pub guess: Option<(Club, bool)>,
    /// Carry and total of the chosen club from here at the guide power, metres.
    pub carry: f64,
    pub total: f64,
    /// Power to reach the target, 0 to 1.1, shown as a mark on the power guide.
    pub guide: f64,
    /// Current pull and deepest pull, 0 to 1.1.
    pub pull: f64,
    pub power: f64,
    /// The bar of a swing with a button is there, and whether it empties.
    pub bar: Option<bool>,
    /// How far the boost has loaded, 0 to 1, and how far the way up has gone to the right, as a share of a full pull.
    pub heat: f64,
    /// Somebody pressed the button instead of moving the stick: seconds for which the meter shows how.
    pub nudge: f32,
    /// Presses for the boost so far, with a stick.
    pub taps: u8,
    pub slant: f64,
    /// Just after the strike: degrees that the way up went to the right, and whether it had the boost.
    pub way_up: Option<(f64, bool)>,
    /// While the player can turn the ball in the air: how it was turned, right and forward, and what is left.
    pub twist: Option<(glam::DVec2, f64)>,
    /// -1 to 1, draw to fade and low to high.
    pub shape: f64,
    pub spin: f64,
    /// Slope at the ball, degrees: uphill, ball above feet.
    pub slope: (f64, f64),
    pub putting: bool,
    /// A real club does it: every shot with a launch monitor, and putts where the rule says so.
    pub by_club: bool,
    /// Seen from above, where a finger moves the target.
    pub above: bool,
    /// What lies painted on the range, or which flag is played at.
    pub target: Target,
    /// The whole range from above: the clubs that have hit enough balls.
    pub patches: Vec<Patch>,
    /// The kind of shot, and how often the way of a putt may still be shown.
    pub kind: ShotKind,
    pub previews: u8,
    /// Break of the putt in cups to the right, and its rise in centimetres.
    pub putt_break: f64,
    pub putt_rise: f64,
    pub grid: bool,
    pub contact: Option<Contact>,
    /// During and after a flight, metres and m/s.
    pub flown: f64,
    pub apex: f64,
    pub ball_speed: f64,
    pub last: Option<LastShot>,
    pub tip: Option<Arc<Tip>>,
    /// Where the landing mark is on screen, logical pixels, and its distance.
    pub mark: Option<(Vec2, f64)>,
    /// Where the flag is on screen.
    pub flag: Option<Vec2>,
    /// The golfer with arms and hair, and the flag with its stick, where they are on screen.
    pub golfer: Option<Rect>,
    /// The golfer has had the time to bend down to the ball.
    pub settled: bool,
    /// Somebody has just come to the ball: a late press for going on may still be under way.
    pub fresh: bool,
    /// The golfer's hips, in the world, and where the caddie stands.
    pub hips: Option<Vec3>,
    pub helper: Option<Vec3>,
    /// The golfer's face on screen, up to the hair.
    pub face: Option<Rect>,
    /// The caddie while he is in the picture.
    pub caddie: Option<Rect>,
    pub pole: Option<Rect>,
    /// The caddie or golfer speaks: who, what.
    pub speech: Option<(String, String)>,
    /// The card of the lesson.
    pub lesson: Option<crate::play::lesson::Card>,
    pub over: Option<HoleEnd>,
    /// The rival is about to hit.
    pub watches: bool,
    /// How the match stands.
    pub duel: Option<crate::play::rival::Duel>,
    /// Where the player stands in the cup, after the first hole of it.
    pub cup: Option<crate::play::cup::Stand>,
    /// How a group stands.
    pub tally: Option<Tally>,
    /// On the tee: the small contest of this hole, and who leads it.
    pub small: Option<String>,
    pub here: Here,
    /// A record is celebrated, with a banner as wide as an upright phone.
    pub feast: bool,
    /// The last shot may be taken again.
    pub again: bool,
    /// Seconds left for this shot.
    pub left: Option<f32>,
    /// The ball had help.
    pub helped: bool,
    /// The player counts the putts, and how many it will be.
    pub count: Option<u32>,
    /// No advice and no marks.
    pub alone: bool,
    /// The ball can be moved on the tee, and how many metres it is to the right of the middle.
    pub teeing: Option<f32>,
    /// Somebody else may play first.
    pub lets: bool,
    /// Ball and flag can be moved.
    pub puts: bool,
    /// After a ball in the water: whether the other place to drop is the one past the water.
    pub drop: Option<bool>,
    /// The longest drive so far, drawn across the fairway: where on screen, how long,
    /// and how far this drive has gone.
    pub best_line: Option<(Vec2, f64, Option<f64>)>,
    /// Seconds until the game goes on by itself, for sensor play.
    pub go_on: Option<f32>,
}

#[derive(Clone, Copy, Debug)]
pub struct LastShot {
    pub club: Club,
    pub carry: f64,
    pub total: f64,
    pub offline: f64,
    pub ball_speed: f64,
    pub launch: f64,
    pub spin: f64,
    pub club_speed: Option<f64>,
    /// These came from a launch monitor. `true` in a slot marks an estimate:
    /// launch, spin, axis, club speed.
    pub measured: Option<[bool; 5]>,
    /// All of it once more, with what else the monitor sent.
    pub all: Measured,
}

/// A ball of this round, and how it flew.
#[derive(Clone, Debug)]
pub struct Struck {
    pub shot: LastShot,
    /// From 0.
    pub hole: usize,
    /// From the tee to where it came down, few points. Empty for a ball that never left the ground.
    pub path: Vec<Vec3>,
    /// Taken out on the list: it counts for nothing.
    pub out: bool,
    /// Its place in the book of real shots.
    pub at: Option<i64>,
    /// What it told about its club, while it is out.
    pub gone: Option<(Option<Club>, ClubShot)>,
    /// The painted target it was played at, and whether it was good.
    pub aimed: Option<(Target, bool)>,
    /// On the range, but not from its tee: it says nothing about how far a club goes there.
    pub off: bool,
}

impl Struck {
    pub fn land(&self) -> Option<Vec3> {
        self.path.last().copied()
    }
}

impl Round {
    /// The camera does not go after the ball.
    pub fn stays(&self, who: Option<&Profile>) -> bool {
        // Boats sail on while the ball flies.
        let boats = self.contest.as_ref().is_some_and(|c| c.sport == Sport::Boats);
        boats || self.plan.mode == Mode::Range && who.is_some_and(|p| p.settings.stays)
    }
    /// What the game does to the real balls of this player.
    pub fn helps(&self, who: Option<&Profile>) -> Help {
        who.filter(|_| !self.plan.house.bare).map_or(default(), |p| p.settings.help)
    }
    /// What rough and sand cost them, where it is `all` for everybody.
    pub fn lies(&self, who: Option<&Profile>, all: Lies) -> Lies {
        self.helps(who).lies.unwrap_or(all)
    }
    /// The balls from the tee that were not taken out.
    pub fn balls(&self) -> impl DoubleEndedIterator<Item = &Struck> + Clone {
        self.shots.iter().filter(|s| !s.out && !s.off)
    }
    /// The balls with this club on this hole.
    pub fn struck(&self, club: Club) -> impl Iterator<Item = &Struck> + Clone {
        self.balls().filter(move |s| s.hole == self.hole && s.shot.club == club)
    }
    /// How many balls were good at this painted target, and of how many: with one club or with all.
    pub fn good(&self, at: Target, club: Option<Club>) -> (usize, usize) {
        let all = self.balls().filter(|s| club.is_none_or(|c| c == s.shot.club));
        let all = all.filter_map(|s| s.aimed).filter(|a| a.0 == at);
        all.fold((0, 0), |n, a| (n.0 + a.1 as usize, n.1 + 1))
    }
    /// So many balls in a row were played at it, up to the last one.
    pub fn row(&self, at: Target) -> usize {
        self.shots.iter().rev().take_while(|s| s.aimed.is_some_and(|a| a.0 == at)).count()
    }
    /// How they lie on the ground.
    pub fn pattern(&self, club: Club) -> Pattern {
        range::pattern(self.struck(club).filter_map(|s| {
            let at = s.land()?;
            Some(Hit { carry: s.shot.carry, offline: s.shot.offline, at: DVec2::new(at.x as f64, at.z as f64) })
        }))
    }
}

/// Each club has a colour of its own on the range, from yellow over red and violet to blue: never the green of the grass.
pub fn club_ink(c: Club) -> Color {
    // Neighbours in the bag are far apart: they lie side by side on the ground.
    let at = (Club::ALL.iter().position(|x| *x == c).unwrap_or(0) * 4 % 15) as f32 / 14.0;
    Color::hsl((52.0 - 235.0 * at).rem_euclid(360.0), 1.0, 0.76)
}

#[derive(Clone, Debug)]
pub struct HoleEnd {
    pub score: u32,
    pub par: u32,
    pub name: &'static str,
    /// Putts added by the rule.
    pub given: Option<u32>,
    pub gain: Gain,
}

/// What the player on the tee has done here before.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Here {
    pub score: Option<u32>,
    /// Metres.
    pub drive: Option<f64>,
}

/// The launch monitor as the screens show it.
#[derive(Resource, Clone, Debug, Default)]
pub struct Monitor {
    pub status: fairwhirl_sensors::Status,
    pub kind: SensorKind,
    /// A shot that is hit now would be played.
    pub armed: bool,
    pub last: Option<fairwhirl_sensors::Shot>,
    /// Why the last reading was not used, and how long ago in seconds.
    pub refused: Option<(String, f32)>,
    /// Real shots that came while the game was still busy, in their order. None of them is ever dropped.
    pub waiting: std::collections::VecDeque<fairwhirl_sensors::Shot>,
    /// The next one was said to be kept until the turn of whoever hit it.
    pub kept: bool,
}

/// What a player can ask for. Buttons, keys and controllers all send these.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Next longer (-1) or shorter (1) club.
    Club(i32),
    /// Turn the aim by degrees, positive to the right.
    Aim(f64),
    /// Set shape and spin, -1 to 1.
    Shape(f64, f64),
    /// Move the target so many metres away, or nearer.
    Far(f64),
    /// The next kind of shot for this club.
    Kind,
    /// Show the way of the putt, a few times in a round.
    Preview,
    /// Look from above, from the green, then back.
    View,
    Grid,
    /// Skip the flyover, flight, pause or replay, and go to the next hole.
    Next,
    Replay,
    /// Take the caddie's club and line again.
    Suggest,
    Pause,
    Resume,
    /// Change the putting rule mid-round.
    Rule(PuttRule),
    /// Leave the round.
    Leave,
    /// The match is decided: no more holes.
    Enough,
    /// Pick up and take the stroke limit.
    PickUp,
    Mulligan,
    /// Take the other place to drop after a ball in the water.
    Drop,
    /// The last measured shot was hit with the club shown (0), a longer (-1) or a shorter (1) one.
    HitWith(i32),
    /// A real ball is waiting: get to the next shot at once.
    Hurry,
    /// Fly over the hole again.
    Fly,
    /// Look at the green, and back.
    Green,
    Putter,
    /// The next putting rule.
    OtherRule,
    /// Somebody else plays first.
    Let(i32),
    /// The ball on the tee, a step to the left or right.
    Side(i32),
    /// The pause page with the controls, or the round again.
    Help,
    /// The balls of the range on the pause page, and back.
    Balls,
    /// What the clubs do, there or in the middle of play.
    Clubs,
    /// Some balls with each club, or enough of that.
    Fit,
    /// Takes this ball out of the list, or in again.
    Out(usize),
    /// The hole before or after, on the range.
    Hole(i32),
    /// The ball or the flag to another place, to practise.
    Put(crate::play::put::Place),
    /// Everything on the screen but the picture, and the sign at the flag: away, and back.
    Hide,
    Sign,
}

/// A short notice at the side of the screen.
#[derive(Message, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Toast {
    pub kind: ToastKind,
    pub title: String,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToastKind {
    Award,
    Level,
    Ring,
    Record,
    Challenge,
    Note,
}

/// Plays a sound by its name in `sound/sound.json`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Play(pub &'static str);

/// Today in local time.
pub fn today() -> Day {
    (now() + here().zone()).div_euclid(86_400) as Day
}

/// How far the clock on the wall is ahead of the one of the world, seconds.
pub fn zone() -> i64 {
    here().zone()
}

/// Seconds since 1970.
pub fn now() -> i64 {
    here().now()
}
