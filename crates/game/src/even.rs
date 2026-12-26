// SPDX-License-Identifier: Apache-2.0
//! Every picture stays on the screen of a phone for the same number of its beats. A picture that is
//! handed over without a time appears at the first beat after it is ready, so at 30 a second on a
//! screen of 90 Hz some stay for two beats and some for four, and that looks uneven. Here each one
//! is meant for a beat, and its frame begins early enough for it.

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use bevy::prelude::*;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

#[cfg(target_os = "android")]
mod android;

/// The plan for the pictures, shared by the game and the drawing.
#[derive(Resource, Clone, Default)]
pub struct Even(Arc<Mutex<Plan>>);

impl Even {
    /// Milliseconds until the next frame should be drawn, if there is a plan.
    #[cfg(target_os = "android")]
    pub fn wait(&self, most: f32) -> Option<f32> {
        let now = android::now();
        self.0.lock().ok()?.next(now, most).map(|t| (t - now) as f32 / 1e6)
    }
    #[cfg(not(target_os = "android"))]
    pub fn wait(&self, _: f32) -> Option<f32> {
        None
    }

    /// See `Plan::gaps`.
    pub fn gaps(&self) -> (Vec<f32>, f32) {
        self.0.lock().map(|mut p| p.gaps()).unwrap_or_default()
    }

    /// Seconds that a picture stays when there may be `most` in one.
    pub fn stay(&self, most: f32) -> Option<f32> {
        let beat = self.0.lock().ok()?.beat()?;
        Some((beats(beat, most) * beat) as f32 / 1e9)
    }
}

pub struct EvenPlugin;

impl Plugin for EvenPlugin {
    fn build(&self, app: &mut App) {
        let even = Even::default();
        app.insert_resource(even.clone());
        #[cfg(target_os = "android")]
        android::build(app, even);
    }
}

/// Nanoseconds by the clock of the system, which the screen uses too.
pub type Ns = i64;

const MS: Ns = 1_000_000;
/// From the start of drawing until a picture can be on the screen, before anything was measured.
const USUAL: Ns = 62 * MS;
/// Finished this much earlier than needed, a slower frame is still in time.
const SPARE: Ns = 20 * MS;
/// Longer than this from start to screen would feel slow.
const MOST: Ns = 105 * MS;
/// The beat is not known well enough for longer.
const STALE: Ns = 4_000 * MS;

/// A picture and the beat it is meant for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Due {
    pub id: u32,
    /// `None` is as soon as possible.
    pub at: Option<Ns>,
}

/// What the screen says about a picture afterwards.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub id: u32,
    pub at: Ns,
    /// How much earlier than needed it was ready.
    pub early: Ns,
}

#[derive(Default)]
pub struct Plan {
    /// Length of a beat, 0 until it is known.
    beat: Ns,
    /// Time of one of the beats.
    seen: Ns,
    /// Pictures a second that are wanted.
    pub most: f32,
    pub last: Due,
    sent: VecDeque<(Due, Ns)>,
    /// From start to screen, of the last pictures.
    made: VecDeque<Ns>,
    late: VecDeque<bool>,
    before: Option<(u32, Ns)>,
    /// Milliseconds from one picture on the screen to the next.
    gaps: Vec<f32>,
    /// The screen does not do as it is told, so it is left alone.
    off: bool,
}

/// Beats for a picture when there may be `most` of them in a second.
pub fn beats(beat: Ns, most: f32) -> Ns {
    ((1e9 / beat.max(1) as f32 / most - 0.05).ceil() as Ns).max(1)
}

impl Plan {
    pub fn beat(&self) -> Option<Ns> {
        Some(self.beat).filter(|b| *b > 0)
    }

    /// Length and time of a beat, as the screen or the system tells.
    pub fn hear(&mut self, beat: Ns, seen: Option<Ns>) {
        // From 20 to 250 Hz.
        if (4 * MS..=50 * MS).contains(&beat) {
            self.beat = beat;
        }
        self.seen = seen.unwrap_or(self.seen);
    }

    /// Whether the system takes the pictures at the wanted pace, when these are its beats. Otherwise
    /// they are only those of the screen, and nobody holds back what comes too early.
    pub fn follows(&self, beat: Ns) -> bool {
        beat as f32 * self.most > 0.9e9
    }

    /// The first beat that is not before `t`.
    fn from(&self, t: Ns) -> Ns {
        self.seen - (self.seen - t).div_euclid(self.beat) * self.beat
    }

    fn usual(&self) -> Ns {
        let mut v: Vec<_> = self.made.iter().copied().collect();
        v.sort_unstable();
        v.get(v.len() / 2).copied().unwrap_or(USUAL).clamp(10 * MS, MOST)
    }

    /// Gives the frame that is drawn next its beat. The answer is the time to begin with it.
    pub fn next(&mut self, now: Ns, most: f32) -> Option<Ns> {
        let before = self.last.at;
        self.most = most;
        self.last = Due { id: self.last.id.wrapping_add(1), at: None };
        if self.off || self.beat == 0 || (now - self.seen).abs() > STALE {
            self.send(now);
            return None;
        }
        let (step, usual) = (beats(self.beat, most) * self.beat, self.usual());
        let lead = (usual + SPARE).min(MOST);
        let soonest = self.from(now + usual);
        // Half a beat to the side keeps small errors from choosing the wrong one.
        let own = before.map(|t| self.from(t + step - self.beat / 2)).filter(|t| *t < now + lead + 2 * step);
        // After a slow frame the new time leaves room, or the next one would be late as well.
        let at = own.filter(|t| *t >= soonest).unwrap_or_else(|| self.from(now + usual + SPARE / 2));
        self.last.at = Some(at);
        let start = now.max(at - lead);
        self.send(start);
        Some(start)
    }

    fn send(&mut self, start: Ns) {
        self.sent.push_back((self.last, start));
        keep(&mut self.sent, 64);
    }

    /// The earliest time for the screen, half a beat before the one that is meant.
    pub fn wish(&self, due: Due) -> Option<Ns> {
        due.at.map(|t| t - self.beat / 2)
    }

    /// Learns from what was on the screen. In order.
    pub fn learn(&mut self, now: Ns, s: Shown) {
        if self.before.is_some_and(|b| b.1 >= s.at) || self.off {
            return;
        }
        // Another clock would hold every picture back.
        if (now - s.at).abs() > 2_000 * MS {
            return;
        }
        if let Some((id, at)) = self.before.replace((s.id, s.at))
            && id.wrapping_add(1) == s.id
        {
            self.gaps.push((s.at - at) as f32 / 1e6);
            // Without anybody who reads them.
            if self.gaps.len() > 4000 {
                self.gaps.clear();
            }
        }
        self.seen = s.at;
        while self.sent.front().is_some_and(|d| d.0.id != s.id && s.id.wrapping_sub(d.0.id) < 1 << 30) {
            self.sent.pop_front();
        }
        let Some((due, start)) = self.sent.pop_front().filter(|d| d.0.id == s.id) else { return };
        self.made.push_back(s.at - s.early - start);
        keep(&mut self.made, 45);
        if let Some(at) = due.at {
            self.late.push_back(s.at - at > self.beat / 2);
            keep(&mut self.late, 300);
            if self.late.len() == 300 && self.late.iter().filter(|l| **l).count() > 200 {
                warn!("the screen shows two of three pictures later than told, so it is not told any more");
                self.off = true;
            }
        }
    }

    /// Times between the pictures on the screen since the last call, and the length of a beat.
    pub fn gaps(&mut self) -> (Vec<f32>, f32) {
        (std::mem::take(&mut self.gaps), self.beat as f32 / 1e6)
    }
}

/// Only the last `n` stay.
fn keep<T>(list: &mut VecDeque<T>, n: usize) {
    list.drain(..list.len().saturating_sub(n));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers from 0 to 1, the same every time.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
        /// Around `ms`, up to `by` more or less.
        fn about(&mut self, ms: f64, by: f64) -> Ns {
            ((ms + (self.roll() * 2.0 - 1.0) * by) * 1e6) as Ns
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Way {
        /// The clock of the game alone, as it was before.
        Clock,
        /// The screen holds pictures back and tells when it showed them.
        Told,
        /// The system takes a picture only at every second, third or fourth beat, and tells no more.
        Paced,
    }

    /// A game on a made-up phone: game, drawing and graphics card work side by side, and the screen
    /// takes a picture at the first beat it is ready for. The answer is the beats each one stayed.
    fn play(way: Way, hz: f64, jitter: f64, hitch: Option<usize>, frames: usize, seed: u64) -> Vec<Ns> {
        // The screen is never quite as fast as it says.
        let (mut dice, beat) = (Dice(seed), 1e9 / (hz * 1.0004));
        let at = |i: Ns| (i as f64 * beat) as Ns + 3 * MS;
        let mut plan = Plan::default();
        let pictures = if way == Way::Clock { 3 } else { 4 };
        let (mut now, mut drawn, mut card, mut due) = (0, 0, 0, 0);
        let (mut on, mut done): (Vec<Ns>, Vec<Ns>) = default();
        let mut told = 0;
        let usual = beats(beat as Ns, 30.0);
        for k in 0..frames {
            // The game, then its wait.
            now += dice.about(14.0, jitter) + if hitch == Some(k) { 90 * MS } else { 0 };
            if way == Way::Paced {
                let i = (now as f64 / beat) as Ns / usual * usual;
                plan.hear((beat * usual as f64) as Ns, Some(at(i)));
            }
            let step = 1_000_000_000 / 30;
            let start = if way == Way::Clock {
                let to = if due + step > now { due } else { now };
                due = to + step;
                now.max(to - MS)
            } else {
                plan.next(now, 30.0).unwrap_or(now)
            };
            // Asleep a little too long.
            now = start + dice.about(0.3, 0.3);
            now = now.max(drawn);
            // Drawing needs a free picture.
            let free = k.checked_sub(pictures - 1).map_or(0, |i| at(on[i]) + 2 * MS);
            let begun = now.max(free);
            drawn = begun + dice.about(20.0, jitter);
            card = card.max(drawn) + dice.about(24.0, jitter);
            // The screen takes a picture some time before its beat.
            let ready = card + 5 * MS;
            let wish = if way == Way::Told { plan.wish(plan.last) } else { None };
            let mut i = on.last().map_or(0, |l| l + 1);
            while at(i) < ready || (way == Way::Paced && i % usual != 0) || wish.is_some_and(|w| w >= at(i)) {
                i += 1;
            }
            on.push(i);
            done.push(ready);
            if way == Way::Told {
                plan.hear((1e9 / hz) as Ns, None);
                // Android tells after five more pictures.
                while told + 5 < k && at(on[told]) < drawn {
                    let (id, t) = (told as u32 + 1, at(on[told]));
                    plan.learn(drawn, Shown { id, at: t + dice.about(0.0, 0.1), early: t - done[told] });
                    told += 1;
                }
            }
        }
        on.windows(2).map(|w| w[1] - w[0]).collect()
    }

    /// Share of pictures that stayed for another time than the usual one, after the first second.
    fn uneven(on: &[Ns], usual: Ns) -> f64 {
        let on = &on[30..];
        on.iter().filter(|b| **b != usual).count() as f64 / on.len() as f64
    }

    const SCREENS: [(f64, Ns); 3] = [(60.0, 2), (90.0, 3), (120.0, 4)];

    #[test]
    fn whole_beats_for_every_screen() {
        let at = |hz: f64, most| beats((1e9 / hz) as Ns, most);
        assert_eq!([60.0, 59.94, 90.0, 120.0, 144.0, 50.0].map(|hz| at(hz, 30.0)), [2, 2, 3, 4, 5, 2]);
        assert_eq!([60.0, 90.0, 120.0].map(|hz| at(hz, 60.0)), [1, 2, 2]);
    }

    #[test]
    fn the_clock_of_the_game_alone_is_uneven() {
        // What was seen on a phone with 90 Hz: about a third of the pictures at the wrong beat.
        let all: f64 = (1..=20).map(|s| uneven(&play(Way::Clock, 90.0, 6.0, None, 900, s), 3)).sum();
        assert!(all / 20.0 > 0.2, "{}", all / 20.0);
    }

    #[test]
    fn every_picture_stays_for_the_same_number_of_beats() {
        for (hz, usual) in SCREENS {
            for seed in 1..=20 {
                let on = play(Way::Told, hz, 6.0, None, 1800, seed);
                assert_eq!(uneven(&on, usual), 0.0, "{hz} Hz, {seed}");
            }
        }
    }

    #[test]
    fn one_slow_frame_is_one_long_picture_and_nothing_more() {
        for (hz, usual) in SCREENS {
            for seed in 1..=20 {
                let on = play(Way::Told, hz, 4.0, Some(600), 1200, seed);
                let odd: Vec<_> = (30..on.len()).filter(|i| on[*i] != usual).collect();
                assert!(odd.len() == 1 && on[odd[0]] > usual, "{hz} Hz, {seed}: {odd:?}");
            }
        }
    }

    #[test]
    fn a_system_that_keeps_the_pace_is_enough() {
        for (hz, usual) in SCREENS {
            for seed in 1..=20 {
                assert_eq!(uneven(&play(Way::Paced, hz, 6.0, None, 1800, seed), usual), 0.0, "{hz} Hz, {seed}");
            }
        }
        let plan = Plan { most: 30.0, ..default() };
        assert!(plan.follows(33 * MS) && !plan.follows(11 * MS) && !plan.follows(17 * MS));
    }

    #[test]
    fn times_of_another_clock_are_not_believed() {
        let mut plan = Plan::default();
        plan.hear(11 * MS, Some(0));
        plan.learn(100 * MS, Shown { id: 1, at: 9_000_000 * MS, early: 0 });
        assert!(plan.seen == 0 && plan.gaps().0.is_empty());
    }
}
