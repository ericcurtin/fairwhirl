// SPDX-License-Identifier: Apache-2.0
//! A round that is not over is kept from ball to ball, for a phone may end the game at any moment. It is one small
//! file beside those of the players, written by the thread that writes them.
//!
//! What a shot earned goes into the player's own file, so the two could disagree if the game ends between them. The
//! round is therefore written first and carries the facts of its hole with their numbers: at the next start those that
//! a player's file has not seen are added to it, and the others change nothing.
//!
//! What is new in here needs `#[serde(default)]`: a round begun with one version goes on in the next.

use super::{
    Game,
    cup::{self, Leg},
    steps,
};
use crate::{
    app::{Book, Bot, Mode, Past, Plan, Player, Profile, ROUNDS_KEPT, Round, Seat, Stage, Toast},
    roster::Roster,
    save::{self, Loaded},
    ui::Waiting,
    world::Order,
};
use bevy::prelude::*;
use fairwhirl_content::HoleMap;
use fairwhirl_core::{
    Ground,
    group::{Friends, MOST},
    house::House,
    progress::{Achievement, Fact, Gain, Stamp},
    round::{Card, HolePlay, HoleResult, PuttRule, Tees, par_text},
    swing::Assist,
};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::Arc};

const FILE: &str = "round.json";
/// One that this version cannot go on with, for the one that can.
const LATER: &str = "round-later.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    /// Its name in the files, for their order can change.
    pub course: String,
    pub first: usize,
    pub holes: usize,
    /// Which ones, where they do not simply follow each other.
    #[serde(default)]
    pub list: Vec<usize>,
    #[serde(default)]
    pub house: House,
    #[serde(default)]
    pub friends: Friends,
    pub seed: u64,
    /// The hole to go on with, from 0.
    pub hole: usize,
    #[serde(default)]
    pub pin: usize,
    #[serde(default)]
    pub wind: [f32; 2],
    /// Of the first player. Before groups could be mixed it was everybody's.
    pub rule: PuttRule,
    /// With real clubs.
    #[serde(default)]
    pub sensor: bool,
    pub players: Vec<Person>,
    /// Earned on this hole and not yet told.
    #[serde(default)]
    pub waiting: Vec<Toast>,
    /// Everybody has finished. Only their own files may not know it yet.
    #[serde(default)]
    pub over: bool,
    /// It is a match, and how it ended if the round goes on.
    #[serde(default)]
    pub duel: bool,
    #[serde(default)]
    pub ended: Option<super::rival::Ended>,
    #[serde(default)]
    pub cup: Option<Leg>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    who: u64,
    pub name: String,
    colour: u8,
    golfer: String,
    number: u64,
    pub card: Card,
    #[serde(default)]
    gain: Gain,
    #[serde(default)]
    whole: bool,
    #[serde(default)]
    rules: Vec<String>,
    #[serde(default)]
    tees: Tees,
    #[serde(default)]
    felt: Vec<u32>,
    #[serde(default)]
    previews: u8,
    #[serde(default)]
    help: Option<Assist>,
    #[serde(default)]
    news: bool,
    #[serde(default)]
    facts: Vec<(Stamp, Fact)>,
    /// They hit real balls, where there is a launch monitor. Before groups could be mixed everybody did.
    #[serde(default = "yes")]
    real: bool,
    /// How they putt.
    #[serde(default)]
    rule: Option<PuttRule>,
    /// The computer plays this one.
    #[serde(default)]
    bot: Option<Bot>,
    /// Guests have no file of their own.
    #[serde(default)]
    guest: Option<Box<Profile>>,
    /// None before the first ball of a hole.
    #[serde(default)]
    play: Option<HolePlay>,
    #[serde(default)]
    clean: bool,
    /// Holes of a play-off.
    #[serde(default)]
    extra: Vec<HoleResult>,
    #[serde(default)]
    team: Option<u8>,
    /// For nearest to the pin and longest drive.
    #[serde(default)]
    tries: Vec<(u8, f64)>,
}

fn yes() -> bool {
    true
}

/// The round to carry on with, if there is one.
#[derive(Resource, Clone, Default)]
pub struct Unfinished(pub Option<Arc<Kept>>);

impl Unfinished {
    pub fn open(&self) -> Option<&Arc<Kept>> {
        self.0.as_ref().filter(|k| !k.over)
    }
}

/// The next round is this one.
#[derive(Resource, Clone)]
pub struct Resume(pub Arc<Kept>);

impl Kept {
    pub(crate) fn of(
        round: &Round,
        g: &Game,
        order: &Order,
        book: &Book,
        find: impl Fn(u64) -> Option<Profile>,
        waiting: &[Toast],
    ) -> Self {
        let done = g.plays.iter().all(|p| p.finished.is_some());
        let over = done && round.players.iter().all(|p| p.card.holes.len() >= round.plan.holes) && round.done();
        let next = round.plan.at(round.ahead(), book.course(round.plan.course).holes.len());
        // Between two holes it is the next one that waits.
        let order = if done && !over { steps::order(&round.plan, next) } else { *order };
        // The match is decided: the rival has gone home when the round goes on.
        let decided = done && !over && round.ended.is_some();
        let stay = round.players.iter().zip(&g.plays).zip(&g.clean).filter(|((p, _), _)| !(decided && p.bot.is_some()));
        let players = stay.map(|((p, play), clean)| Person {
            who: p.who,
            name: p.name.clone(),
            colour: p.colour,
            golfer: p.golfer.clone(),
            number: p.number,
            card: p.card.clone(),
            gain: p.gain.clone(),
            whole: p.whole,
            rules: p.rules.clone(),
            tees: p.tees,
            felt: p.felt.to_vec(),
            previews: p.previews,
            help: p.help,
            news: p.news,
            facts: p.facts.clone(),
            real: p.real,
            rule: Some(p.rule),
            bot: p.bot,
            guest: find(p.who).filter(|o| o.guest).map(Box::new),
            play: (!done).then(|| play.clone()),
            clean: done || *clean,
            extra: p.extra.clone(),
            team: p.team,
            tries: p.tries.clone(),
        });
        Self {
            course: book.course(round.plan.course).id.clone(),
            first: round.plan.first,
            holes: round.plan.holes,
            list: round.plan.list.clone(),
            house: round.plan.house,
            friends: round.plan.friends.clone(),
            seed: round.plan.seed,
            hole: order.hole,
            pin: order.pin,
            wind: order.wind.to_array(),
            rule: round.players.first().map(|p| p.rule).unwrap_or_default(),
            sensor: round.with_sensor,
            players: players.collect(),
            waiting: waiting.to_vec(),
            over,
            duel: round.plan.duel && !decided,
            ended: round.ended.clone(),
            cup: round.plan.cup,
        }
    }

    /// The course in this version of the game, if the round can go on there.
    fn place(&self, book: &Book) -> Option<usize> {
        let i = book.courses.iter().position(|c| c.id == self.course)?;
        let n = book.courses[i].holes.len();
        let there = self.list.iter().all(|h| *h < n);
        (there && self.hole < n && self.first < n && !self.players.is_empty() && self.players.len() <= MOST).then_some(i)
    }

    pub fn plan(&self, book: &Book) -> Option<Plan> {
        let people = self.players.iter().filter(|p| p.bot.is_none());
        let players = people.map(|p| Seat { who: p.who, golfer: p.golfer.clone() }).collect();
        let rival = self.players.iter().find_map(|p| Some((p.golfer.clone(), p.bot?)));
        let course = self.place(book)?;
        let (first, holes, seed, duel) = (self.first, self.holes, self.seed, self.duel);
        let teams = self.players.iter().filter_map(|p| p.team).collect();
        let (list, house, friends) = (self.list.clone(), self.house, self.friends.clone());
        Some(Plan {
            course,
            first,
            holes,
            list,
            house,
            friends,
            mode: Mode::Stroke,
            players,
            teams,
            seed,
            duel,
            rival,
            cup: self.cup,
            ..default()
        })
    }

    pub fn order(&self, course: usize) -> Order {
        Order { course, hole: self.hole, pin: self.pin.min(3), wind: Vec2::from(self.wind), sky: None }
    }

    /// The players as they were. Who is not here any more plays on as a guest.
    pub fn people(&self, me: &mut Profile, roster: &mut Roster) -> Vec<Player> {
        let mut all = vec![];
        for p in &self.players {
            if roster.find(me, p.who).is_none() {
                let left = p.guest.as_deref().cloned().unwrap_or_default();
                let (name, golfer) = (p.name.clone(), p.golfer.clone());
                let o = Profile { id: p.who, name, golfer, colour: p.colour, guest: true, taught: true, ..left };
                roster.others.push(o);
            }
            let Some(o) = roster.edit(me, p.who) else { continue };
            o.last = crate::app::now();
            let mut felt = [0; 6];
            felt.iter_mut().zip(&p.felt).for_each(|(a, b)| *a = *b);
            all.push(Player {
                who: p.who,
                name: p.name.clone(),
                colour: p.colour,
                golfer: p.golfer.clone(),
                card: p.card.clone(),
                number: p.number,
                gain: p.gain.clone(),
                level: o.progress.level_bar(),
                whole: p.whole,
                rules: p.rules.clone(),
                tees: p.tees,
                felt,
                previews: p.previews,
                help: p.help,
                news: p.news,
                facts: p.facts.clone(),
                real: p.real,
                rule: p.rule.unwrap_or(self.rule),
                // As they want to see it now.
                view: o.settings.camera,
                bot: p.bot,
                extra: p.extra.clone(),
                team: p.team,
                tries: p.tries.clone(),
            });
        }
        all
    }

    /// Where everybody's ball lies on this hole, and whether it still counts, or nothing if nobody has hit one. The
    /// hole can be another one since a newer version: whoever is not done with it then starts it again, which is the
    /// last thing told.
    pub fn balls(&self, hole: usize, map: &HoleMap) -> Option<(Vec<(HolePlay, bool)>, bool)> {
        let plays: Vec<_> = self.players.iter().filter_map(|p| Some((p.play.clone()?, p.clean, p.tees))).collect();
        if hole != self.hole || plays.len() < self.players.len() || plays.iter().all(|p| p.0.strokes == 0) {
            return None;
        }
        let fits = |p: &HolePlay, tees: Tees| {
            let now = map.facts_from(tees as usize);
            let at = p.ball;
            let dry = map.water(at.x, at.z).is_none() && !map.out_of_bounds(at.x, at.z);
            let same = now.par == p.facts.par && now.tee.distance(p.facts.tee) < 0.5 && now.pin.distance(p.facts.pin) < 0.5;
            same && dry && (map.height(at.x, at.z) - at.y).abs() < 1.0
        };
        let other = plays.iter().any(|(p, _, tees)| p.finished.is_none() && !fits(p, *tees));
        let set = |(mut p, clean, tees): (HolePlay, bool, Tees)| {
            if p.finished.is_some() {
                return (p, clean);
            }
            if other {
                return (HolePlay::new(map.facts_from(tees as usize)), clean);
            }
            p.ball.y = map.height(p.ball.x, p.ball.z);
            if p.strokes > 0 {
                p.lie = map.surface(p.ball.x, p.ball.z);
            }
            (p, clean)
        };
        Some((plays.into_iter().map(set).collect(), other))
    }

    /// For the first page: the hole, and how it stands.
    pub fn words(&self) -> String {
        let hole = self.hole + 1;
        match self.players.as_slice() {
            [p] if p.card.holes.is_empty() => format!("Hole {hole}"),
            [p] => format!("Hole {hole}  \u{b7}  {}", par_text(p.card.to_par())),
            all => format!("Hole {hole}  \u{b7}  {} players", all.len()),
        }
    }
}

/// Everything that can have changed since it was last written down, in one number.
fn mark(round: &Round, g: &Game, waiting: usize) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut add = |v: u64| h = (h ^ v).wrapping_mul(0x100_0000_01b3).rotate_left(17);
    add(round.id);
    add(round.hole as u64);
    add(waiting as u64);
    add(round.plan.holes as u64 + if round.done() { 1000 } else { 0 });
    for (p, play) in round.players.iter().zip(&g.plays) {
        add((p.card.holes.len() + p.extra.len()) as u64);
        add(play.score() as u64 + if play.finished.is_some() { 1000 } else { 0 });
        [play.ball.x, play.ball.z].iter().for_each(|v| add(v.to_bits()));
        add(p.previews as u64 + if p.whole { 1000 } else { 0 });
    }
    h
}

/// Writes the round down whenever a ball has come to rest and whatever else has changed between two shots.
pub fn note_down(
    round: Option<Res<Round>>,
    game: Option<Res<Game>>,
    order: Option<Res<Order>>,
    (book, me, roster): (Res<Book>, Res<Profile>, Res<Roster>),
    waiting: Option<Res<Waiting>>,
    mut left: ResMut<Unfinished>,
    mut seen: Local<(u64, Vec<PuttRule>)>,
) {
    let (Some(round), Some(g), Some(order)) = (round, game, order) else { return };
    let calm = matches!(g.stage, Stage::Aim | Stage::Rest | Stage::HoleOver);
    // A round that waits is only given up for one that has begun.
    let begun = g.plays.iter().any(|p| p.strokes > 0) || round.players.iter().any(|p| !p.card.holes.is_empty());
    if round.plan.mode != Mode::Stroke || !calm || !begun {
        return;
    }
    let waiting = waiting.as_ref().map_or(&[][..], |w| w.0.as_slice());
    let now = (mark(&round, &g, waiting.len()), round.players.iter().map(|p| p.rule).collect());
    if *seen == now {
        return;
    }
    *seen = now;
    let _t = crate::pace::took("round");
    left.0 = Some(Arc::new(Kept::of(&round, &g, &order, &book, |id| roster.find(&me, id).cloned(), waiting)));
}

pub fn write(dir: &Path, k: &Kept) -> std::io::Result<()> {
    save::store(&dir.join(FILE), k)
}

pub fn remove(dir: &Path) {
    // The spare copy first: alone it would bring the round back.
    for end in [".bak", ".tmp", ""] {
        std::fs::remove_file(dir.join(format!("{FILE}{end}"))).ok();
    }
}

/// The round that was not over when the game ended, and what to tell about it.
pub fn read(dir: &Path, book: &Book, notes: &mut Vec<String>) -> Option<Kept> {
    let (now, later) = (dir.join(FILE), dir.join(LATER));
    let wait = |why: &str, notes: &mut Vec<String>| {
        std::fs::rename(&now, &later).ok();
        notes.push(format!("The round you had not finished {why}"));
        None
    };
    // One that was put aside waits until it can go on, or another takes its place.
    if !now.exists()
        && let Loaded::Good(k) = save::read_only::<Kept>(&later)
        && k.place(book).is_some()
    {
        std::fs::rename(&later, &now).ok();
    }
    match save::load::<Kept>(&now) {
        Loaded::Good(k) | Loaded::Restored(k) if k.place(book).is_some() => Some(k),
        Loaded::Good(k) | Loaded::Restored(k) => {
            let name = book.called(&k.course);
            let way =
                if crate::shop::OPEN { " Get it on the page of courses, and the round goes on." } else { " It waits for it." };
            wait(&format!("is on {name}, which is not on this device now.{way}"), notes)
        }
        Loaded::Newer => wait("is from a newer version of the game. It waits for that version.", notes),
        Loaded::Damaged => {
            remove(dir);
            notes.push("The round you had not finished could not be read. Your scores, medals and records are safe.".into());
            None
        }
        Loaded::New => None,
    }
}

/// Adds to a player's own book what it has not seen of this round.
pub fn redo(p: &mut Profile, k: &Kept, awards: &[Achievement]) {
    let Some(own) = k.players.iter().find(|o| o.who == p.id) else { return };
    for (at, fact) in &own.facts {
        if at.n < p.progress.next_fact(at.round) {
            continue;
        }
        p.progress.apply(*at, fact, awards);
        if let Fact::Round { card, golfer, at: scene, .. } = fact {
            let (course, golfer, card) = (scene.course.clone(), golfer.clone(), card.clone());
            p.history.insert(0, Past { day: at.day, course, golfer, card, sensor: scene.sensor, help: scene.help });
            p.history.truncate(ROUNDS_KEPT);
        }
    }
    if let Some(leg) = k.cup.filter(|_| k.players[0].who == p.id) {
        cup::note(p, leg, k.players.iter().map(|o| (o.bot.is_some(), o.golfer.as_str(), &o.card)));
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use fairwhirl_core::save;
    use glam::{DVec2, DVec3};

    fn book() -> Book {
        Book { courses: fairwhirl_content::courses(), golfers: fairwhirl_content::golfers(), awards: vec![] }
    }

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("fairwhirl-kept-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// No more than the first version with a round in a file wrote. Leave it as it is: it stands for every old file.
    fn first() -> String {
        let course = &fairwhirl_content::courses()[0].id;
        let hole = r#"{"par":4,"score":5,"putts":2,"penalties":0,"gir":false,"fairway":true,"putting":"OnScreen"}"#;
        let person = format!(r#"{{"who":5,"name":"Eric","colour":1,"golfer":"juno","number":3,"card":{{"holes":[{hole}]}}}}"#);
        let rule = r#"{"putting":"OnScreen","fringe":false}"#;
        format!(r#"{{"course":"{course}","first":0,"holes":18,"seed":7,"hole":1,"rule":{rule},"players":[{person}]}}"#)
    }

    /// On the last hole, for pages that have to find room for it.
    pub fn sample(players: usize) -> Kept {
        let mut k: Kept = serde_json::from_str(&first()).unwrap();
        k.hole = 17;
        k.players = vec![k.players[0].clone(); players];
        k
    }

    fn put(d: &Path, body: &str) {
        let v: serde_json::Value = serde_json::from_str(body).unwrap();
        std::fs::write(d.join(FILE), save::pack(&v).unwrap()).unwrap();
    }

    #[test]
    fn a_round_of_an_older_version_goes_on() {
        let d = dir("older");
        put(&d, &first());
        let mut notes = vec![];
        let k = read(&d, &book(), &mut notes).expect("it can be read");
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(k.words(), "Hole 2  \u{b7}  +1");
        let (mut me, mut roster) = (Profile { id: 5, name: "Eric".into(), ..default() }, Roster::default());
        let p = &k.people(&mut me, &mut roster)[0];
        assert_eq!((p.card.holes[0].score, p.real), (5, true), "a monitor counted for everybody then");
        assert_eq!(k.plan(&book()).unwrap().holes, 18);
        assert_eq!((&k.friends, p.team, p.tries.len()), (&Friends::default(), None, 0), "nobody had teams then");
    }

    #[test]
    fn eight_people_in_teams_go_on_as_they_were() {
        let d = dir("teams");
        let mut k = sample(MOST);
        k.friends = Friends { sides: 3, small: true, stake: 5, ..default() };
        k.friends.name(1, fairwhirl_core::group::Team { name: "Us".into(), colour: 6 });
        for (i, p) in k.players.iter_mut().enumerate() {
            (p.who, p.team, p.tries) = (5 + i as u64, Some(i as u8 % 3), vec![(0, 3.5 + i as f64)]);
        }
        crate::save::store(&d.join(FILE), &k).unwrap();
        let mut notes = vec![];
        let back = read(&d, &book(), &mut notes).expect("it can be read");
        assert_eq!((&back, notes.len()), (&k, 0));
        let plan = back.plan(&book()).unwrap();
        assert_eq!((plan.teams, plan.friends.team(1).name), (vec![0, 1, 2, 0, 1, 2, 0, 1], "Us".into()));
        let mut me = Profile { id: 5, name: "Eric".into(), ..default() };
        let mut roster = Roster::default();
        let p = &back.people(&mut me, &mut roster)[0];
        assert_eq!((p.team, p.tries.as_slice()), (Some(0), &[(0, 3.5)][..]));
        // More than can play together were never written.
        k.players.push(k.players[0].clone());
        assert!(k.place(&book()).is_none());
    }

    #[test]
    fn a_round_that_cannot_go_on_says_so_and_waits() {
        let d = dir("newer");
        let mut notes = vec![];
        std::fs::write(d.join(FILE), "fairwhirl 99 0\n{}\n").unwrap();
        assert!(read(&d, &book(), &mut notes).is_none());
        assert!(notes[0].contains("newer version"), "{notes:?}");
        assert!(d.join(LATER).exists());
        // Told once.
        assert!(read(&d, &book(), &mut notes).is_none());
        assert_eq!(notes.len(), 1);

        let d = dir("course");
        let mut notes = vec![];
        put(&d, &first());
        let mut none = book();
        none.courses[0].id = "another".into();
        assert!(read(&d, &none, &mut notes).is_none());
        assert!(notes[0].contains("not on this device now"), "{notes:?}");
        // The course is back.
        assert!(read(&d, &book(), &mut notes).is_some());

        let d = dir("junk");
        let mut notes = vec![];
        std::fs::write(d.join(FILE), "junk").unwrap();
        assert!(read(&d, &book(), &mut notes).is_none());
        assert!(notes[0].contains("safe"), "{notes:?}");
        assert!(read(&d, &book(), &mut notes).is_none());
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn a_hole_that_has_changed_starts_again() {
        let course = &fairwhirl_content::courses()[0];
        let map = HoleMap::new(&course.holes[1], fairwhirl_content::hole_seed(course, 1), 0);
        let mut k: Kept = serde_json::from_str(&first()).unwrap();
        assert!(k.balls(1, &map).is_none(), "nobody has hit a ball");
        let facts = map.facts_from(Tees::default() as usize);
        let mut play = HolePlay::new(facts);
        let mid = DVec2::new(facts.tee.x, facts.tee.z).lerp(facts.pin, 0.97);
        (play.ball, play.strokes) = (DVec3::new(mid.x, map.height(mid.x, mid.y), mid.y), 2);
        (k.players[0].play, k.players[0].clean) = (Some(play.clone()), true);
        let (balls, other) = k.balls(1, &map).unwrap();
        assert_eq!((balls[0].0.strokes, balls[0].0.ball, other), (2, play.ball, false));
        play.facts.pin += DVec2::new(9.0, 0.0);
        k.players[0].play = Some(play);
        let (balls, other) = k.balls(1, &map).unwrap();
        assert_eq!((balls[0].0.strokes, balls[0].0.ball, other), (0, facts.tee, true));
    }
}
