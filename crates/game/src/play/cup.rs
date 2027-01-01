// SPDX-License-Identifier: Apache-2.0
//! The cup of a player: which round belongs to it, what goes from the cards to the board, and those that are over.
//!
//! Each day is a round like any other, so it can wait, goes into the player's own book and is played by every rule. The
//! shots of a golfer who plays beside the player only go to the board.

use super::rival::{self, form};
use crate::app::{Book, Mode, Plan, Player, Profile, Round, Seat, today};
use fairwhirl_core::{
    cup::Cup,
    progress::Day,
    round::{Card, par_text},
};
use serde::{Deserialize, Serialize};

pub const NAME: &str = "Seven Lanterns Cup";
/// It is always held here.
pub const COURSE: &str = "porto-velara";
/// So many old ones are kept.
const KEPT: usize = 50;

/// Which part of which cup a round is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leg {
    pub seed: u64,
    /// Its first hole, counted through all days from 0.
    pub from: usize,
}

/// A cup that is over.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Past {
    pub day: Day,
    /// "3rd", or "T3" if somebody was level.
    pub place: String,
    pub to_par: i32,
    pub won: bool,
    /// Went home after two days.
    pub out: bool,
    /// Only the last day was played.
    pub late: bool,
}

/// What the banner says to whoever has won.
pub fn banner(to_par: i32) -> crate::party::Line {
    let (title, new, old) = ("The cup is yours!".into(), par_text(to_par), NAME.into());
    crate::party::Line { title, new, old, size: fairwhirl_core::bests::Size::Biggest }
}

/// Something to tell about it.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// Two days are over, and the player goes on.
    Through(String),
    Over(Past),
}

/// Where the player stands, for the picture in play.
#[derive(Clone, Debug, PartialEq)]
pub struct Stand {
    /// What it was worked out from.
    of: (u64, usize, usize),
    pub place: String,
    pub to_par: i32,
}

/// Where it is held, if that course is here.
pub fn course(book: &Book) -> Option<usize> {
    book.courses.iter().position(|c| c.id == COURSE && c.holes.len() == 18)
}

/// Strokes over par in 18 holes to expect of the player: from their last rounds, and a little from their last cups.
fn level(me: &Profile) -> f64 {
    let real = rival::real(me);
    let edge = |x: &Past| match x {
        x if x.won => -1.5,
        x if x.out => 1.5,
        _ => 0.0,
    };
    rival::usual(me, real).unwrap_or(30.0) + me.cups.iter().take(6).map(edge).sum::<f64>()
}

pub fn new(me: &Profile, book: &Book, seed: u64, late: bool) -> Option<Cup> {
    let pars = book.courses[course(book)?].holes.iter().map(|h| h.par).collect();
    let ours = book.golfers.iter().map(|g| g.id.clone()).filter(|g| *g != me.golfer).collect();
    Some(Cup { golfer: me.golfer.clone(), ..Cup::new(seed, level(me), ours, pars, late) })
}

/// The next round of the cup, if there is one.
pub fn plan(me: &Profile, book: &Book) -> Option<Plan> {
    let cup = me.cup.as_ref()?;
    let (from, holes) = cup.next()?;
    let beside = cup.beside().and_then(|who| Some((cup.golfer(who)?.to_string(), who)));
    // Another day, another wind.
    let part = if from < fairwhirl_core::cup::HOLES { from / fairwhirl_core::cup::NINE } else { from };
    Some(Plan {
        course: course(book)?,
        first: Cup::hole(from),
        holes,
        mode: Mode::Stroke,
        players: vec![Seat { who: me.id, golfer: cup.golfer.clone() }],
        seed: cup.seed ^ (part as u64 + 1).wrapping_mul(0x9E37_79B9),
        rival: beside.map(|(g, who)| {
            let bot = form(&g, cup.strength(who));
            (g, bot)
        }),
        cup: Some(Leg { seed: cup.seed, from }),
        ..Default::default()
    })
}

/// From the cards to the board. It can be done again at any time.
pub fn note<'a>(me: &mut Profile, leg: Leg, cards: impl Iterator<Item = (bool, &'a str, &'a Card)>) -> Vec<News> {
    let mut news = vec![];
    let Some(cup) = me.cup.as_mut().filter(|c| c.seed == leg.seed) else { return news };
    let before = cup.mine.len();
    for (bot, golfer, card) in cards {
        let who = cup.ours.iter().position(|g| g == golfer).map(|i| i + 1);
        for (i, h) in card.holes.iter().enumerate() {
            match who.filter(|_| bot) {
                Some(who) => cup.tell(who, leg.from + i, h.score),
                None if !bot => cup.play(leg.from + i, h.score),
                None => {}
            }
        }
    }
    let cut = fairwhirl_core::cup::CUT;
    if cup.settled {
        return news;
    }
    if cup.decided() {
        cup.settled = true;
        let you = cup.you();
        let (won, late) = (cup.first() == Some(fairwhirl_core::cup::YOU), cup.late);
        let past = Past { day: today(), place: you.words(), to_par: you.to_par, won, out: you.out, late };
        me.cups.insert(0, past.clone());
        me.cups.truncate(KEPT);
        news.push(News::Over(past));
    } else if before < cut && cup.mine.len() >= cut {
        news.push(News::Through(cup.you().words()));
    }
    news
}

/// The same for a round in play.
pub fn note_round(me: &mut Profile, r: &Round) -> Vec<News> {
    let (Some(leg), Some(first)) = (r.plan.cup, r.players.first()) else { return vec![] };
    if first.who != me.id {
        return vec![];
    }
    let card = |p: &'_ Player| (p.bot.is_some(), p.golfer.clone(), p.card.clone());
    let cards: Vec<_> = r.players.iter().map(card).collect();
    note(me, leg, cards.iter().map(|(b, g, c)| (*b, g.as_str(), c)))
}

/// The cup that this round belongs to.
pub fn of<'a>(me: &'a Profile, r: &Round) -> Option<&'a Cup> {
    let leg = r.plan.cup?;
    me.cup.as_ref().filter(|c| c.seed == leg.seed)
}

/// Worked out again only after a hole.
pub fn stand(me: &Profile, r: &Round, last: Option<Stand>) -> Option<Stand> {
    let cup = of(me, r)?;
    let of = (cup.seed, cup.mine.len(), cup.told.len());
    if cup.mine.is_empty() {
        return None;
    }
    if last.as_ref().is_some_and(|s| s.of == of) {
        return last;
    }
    let you = cup.you();
    Some(Stand { of, place: you.words(), to_par: you.to_par })
}

/// A cup with so many holes played, so much over par on every third of them. For pictures and tests.
pub fn made_up(me: &mut Profile, book: &Book, seed: u64, holes: usize, over: i32) {
    me.cup = new(me, book, seed, false);
    let Some(cup) = me.cup.as_mut() else { return };
    for at in 0..holes {
        cup.play(at, (cup.par(at) as i32 + if at % 3 == 1 { over } else { 0 }) as u32);
    }
    // Written down as after a round.
    note(me, Leg { seed, from: holes }, std::iter::empty());
}

#[cfg(test)]
mod tests {
    use super::*;
    use fairwhirl_core::{
        cup::{CUT, HOLES, NINE, YOU},
        round::HoleResult,
    };

    fn book() -> Book {
        Book { courses: fairwhirl_content::courses(), golfers: fairwhirl_content::golfers(), awards: vec![] }
    }

    fn me(seed: u64, late: bool) -> Profile {
        let mut me = Profile { id: 5, golfer: "juno".into(), ..Default::default() };
        me.cup = new(&me, &book(), seed, late);
        me
    }

    fn card(par: &[u32], over: i32) -> Card {
        let hole = |par: &u32| HoleResult {
            par: *par,
            score: (*par as i32 + over) as u32,
            putts: 2,
            penalties: 0,
            gir: false,
            fairway: None,
            putting: Default::default(),
        };
        Card { holes: par.iter().map(hole).collect() }
    }

    /// Plays what comes next, so much over par on each hole.
    fn play(me: &mut Profile, over: i32) -> Vec<News> {
        let plan = plan(me, &book()).expect("there is something to play");
        let leg = plan.cup.unwrap();
        let pars: Vec<u32> = (0..plan.holes).map(|i| me.cup.as_ref().unwrap().par(leg.from + i)).collect();
        let (mine, his) = (card(&pars, over), card(&pars, 1));
        let he = plan.rival.map(|r| r.0);
        let all = [Some((false, "juno", &mine)), he.as_deref().map(|g| (true, g, &his))];
        note(me, leg, all.into_iter().flatten())
    }

    #[test]
    fn three_days_are_three_rounds_and_go_front_back_front() {
        let mut p = me(3, false);
        let mut first = vec![];
        for day in 0..3 {
            let plan = plan(&p, &book()).unwrap();
            assert_eq!((plan.holes, plan.mode, plan.duel), (NINE, Mode::Stroke, false));
            assert_eq!(plan.players, [Seat { who: 5, golfer: "juno".into() }]);
            first.push((plan.first, plan.seed));
            assert_eq!(p.cup.as_ref().unwrap().day(), Some(day));
            play(&mut p, 0);
        }
        assert_eq!(first.iter().map(|f| f.0).collect::<Vec<_>>(), [0, 9, 0]);
        assert!(first[0].1 != first[2].1, "the wind of the first day comes again");
        assert!(plan(&p, &book()).is_none(), "nobody is level with nine under");
        assert_eq!((p.cups.len(), p.cups[0].won, p.cups[0].late), (1, true, false));
    }

    #[test]
    fn it_is_written_down_only_once_however_often_the_cards_come() {
        let mut p = me(3, true);
        let (leg, pars) = (plan(&p, &book()).unwrap().cup.unwrap(), p.cup.clone().unwrap().pars);
        assert_eq!(leg.from, CUT);
        let part = card(&pars[..4], 0);
        assert!(note(&mut p, leg, [(false, "juno", &part)].into_iter()).is_empty());
        assert_eq!(p.cup.as_ref().unwrap().mine.len(), CUT + 4);
        let whole = card(&pars[..NINE], -1);
        let news = note(&mut p, leg, [(false, "juno", &whole)].into_iter());
        assert!(matches!(&news[..], [News::Over(x)] if x.won && x.late), "{news:?}");
        assert!(note(&mut p, leg, [(false, "juno", &whole)].into_iter()).is_empty());
        assert_eq!((p.cup.as_ref().unwrap().mine.len(), p.cups.len()), (HOLES, 1));
    }

    #[test]
    fn whoever_goes_home_may_finish_for_the_card() {
        let mut p = me(3, false);
        assert!(play(&mut p, 5).is_empty());
        let news = play(&mut p, 5);
        assert!(matches!(&news[..], [News::Over(x)] if x.out && !x.won), "{news:?}");
        assert!(plan(&p, &book()).unwrap().rival.is_none(), "nobody comes along");
        assert!(play(&mut p, 0).is_empty());
        assert!(plan(&p, &book()).is_none());
        assert_eq!(p.cups.len(), 1);
    }

    #[test]
    fn a_neighbour_on_the_board_plays_beside_the_player_and_only_the_board_hears_of_it() {
        let mut seen = false;
        for seed in 0..40 {
            let mut p = me(seed, true);
            let Some(rival) = plan(&p, &book()).unwrap().rival else { continue };
            seen = true;
            assert!(rival.0 != "juno", "nobody plays beside themselves");
            play(&mut p, 1);
            let cup = p.cup.as_ref().unwrap();
            let who = 1 + cup.ours.iter().position(|g| *g == rival.0).unwrap();
            assert_eq!(cup.score(who, CUT), cup.par(CUT) + 1);
            assert_eq!(cup.score(YOU, CUT), cup.par(CUT) + 1);
            assert!(p.progress.counts.is_empty() && p.history.is_empty() && p.duels.is_empty());
        }
        assert!(seen, "nobody ever stood next to the player");
    }

    #[test]
    fn the_box_with_the_place_belongs_to_one_cup() {
        let r = |p: &Profile| Round { plan: plan(p, &book()).unwrap(), ..Default::default() };
        let mut p = me(3, false);
        assert_eq!(stand(&p, &r(&p), None), None, "everybody is level");
        play(&mut p, 0);
        let first = stand(&p, &r(&p), None);
        assert_eq!(first.as_ref().map(|s| s.to_par), Some(0));
        assert_eq!(stand(&p, &r(&p), first.clone()), first);
        p.cup = new(&p, &book(), 4, false);
        assert_eq!(stand(&p, &r(&p), first.clone()), None, "another cup");
        assert_eq!(stand(&p, &Round::default(), first), None, "a round of its own");
    }

    #[test]
    fn cards_of_another_cup_change_nothing() {
        let mut p = me(3, false);
        let before = p.clone();
        let c = card(&[4, 4], 0);
        assert!(note(&mut p, Leg { seed: 4, from: 0 }, [(false, "juno", &c)].into_iter()).is_empty());
        assert_eq!(p, before);
    }

    #[test]
    fn the_names_are_no_golfers_of_the_game() {
        let book = book();
        for n in fairwhirl_core::cup::NAMES {
            assert!(book.golfers.iter().all(|g| g.name != n));
        }
        let p = me(1, false);
        // Enough of them for the board, the last ones may stay at home.
        assert!(1 + p.cup.unwrap().ours.len() + fairwhirl_core::cup::NAMES.len() >= fairwhirl_core::cup::FIELD);
    }
}
