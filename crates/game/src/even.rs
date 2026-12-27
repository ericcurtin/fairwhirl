// SPDX-License-Identifier: Apache-2.0
//! Every picture stays on the screen for the same number of its beats, on phones and in handheld
//! mode. A picture that is handed over without a time appears at the first beat after it is ready,
//! so at 30 a second on a screen of 90 Hz some stay for two beats and some for four, and that looks
//! uneven. Here each one is meant for a beat, and its frame begins early enough for it.

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use bevy::prelude::*;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

#[cfg(target_os = "android")]
mod android;
#[cfg(all(target_os = "linux", feature = "desktop"))]
mod wayland;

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
    /// The same on a computer, where only a Wayland desktop tells its beats. It takes every picture as
    /// soon as it is ready, so that has to be in the middle between two of them.
    #[cfg(not(target_os = "android"))]
    pub fn wait(&self, most: f32) -> Option<f32> {
        let now = now()?;
        let mut p = self.0.lock().ok()?;
        // Between two shorter ones there is not enough room for work that is not always the same.
        p.beat().filter(|b| *b > 12 * MS)?;
        p.next(now, most).map(|t| (t - now) as f32 / 1e6)
    }

    /// The desktop has the next picture.
    pub fn handed_over(&self) {
        #[cfg(not(target_os = "android"))]
        if let (Some(now), Ok(mut p)) = (now(), self.0.lock()) {
            p.handed.push_back(now);
            keep(&mut p.handed, 8);
        }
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
        #[cfg(not(target_os = "android"))]
        if let Some(r) = app.get_sub_app_mut(bevy::render::RenderApp) {
            r.insert_resource(even);
        }
        #[cfg(all(target_os = "linux", feature = "desktop"))]
        if crate::handheld::on() {
            app.add_systems(Update, wayland);
        }
    }
}

/// Asks the desktop when it showed the pictures of the window.
#[cfg(all(target_os = "linux", feature = "desktop"))]
fn wayland(
    even: Res<Even>,
    windows: Query<&bevy::window::RawHandleWrapper>,
    mut desktop: Local<Option<Option<wayland::Desktop>>>,
) {
    use wgpu::rwh::{RawDisplayHandle as Display, RawWindowHandle as Window};
    let Ok(w) = windows.single() else { return };
    let desktop = desktop.get_or_insert_with(|| {
        let (Display::Wayland(d), Window::Wayland(w)) = (w.get_display_handle(), w.get_window_handle()) else { return None };
        // SAFETY: the window is there.
        let new = unsafe { wayland::Desktop::new(d.display.as_ptr(), w.surface.as_ptr()) };
        new.inspect_err(|e| info!("the desktop does not tell the beat of the screen: {e}")).ok()
    });
    if let (Some(d), Ok(mut p)) = (desktop, even.0.lock()) {
        d.ask().into_iter().for_each(|(about, at, asked)| p.tell(about, at, asked));
    }
}

/// The clock by which the system tells the times of the screen.
#[cfg(target_os = "linux")]
fn now() -> Option<Ns> {
    read(libc::CLOCK_MONOTONIC)
}

#[cfg(target_os = "linux")]
fn read(clock: libc::clockid_t) -> Option<Ns> {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: only writes to `t`.
    let done = unsafe { libc::clock_gettime(clock, &mut t) };
    (done == 0).then(|| t.tv_sec as Ns * 1_000_000_000 + t.tv_nsec as Ns)
}
#[cfg(not(any(target_os = "android", target_os = "linux")))]
fn now() -> Option<Ns> {
    None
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
    /// From the start of drawing until the picture is ready, where the screen does not hold it back.
    work: Option<Ns>,
    /// Times when the last pictures were handed over.
    handed: VecDeque<Ns>,
    /// So long before a beat the screen must have a picture at the latest.
    need: Ns,
    /// Times of the last pictures on the screen.
    heard: VecDeque<Ns>,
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

    /// When a picture was on the screen of a computer, and about how long its beats are. It is the
    /// first one that was handed over after `asked`.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub fn tell(&mut self, about: Ns, at: Ns, asked: Ns) {
        let gap = self.heard.back().map(|before| at - before);
        // Some do not know, and two questions may get one answer.
        if about <= 0 || gap.is_some_and(|g| (0..about / 2).contains(&g)) {
            return;
        }
        if let Some(gap) = gap {
            let n = (gap + about / 2).div_euclid(about);
            if !(1..=12).contains(&n) {
                self.heard.clear();
            }
        }
        self.heard.push_back(at);
        keep(&mut self.heard, 64);
        if let (Some(beat), Some(from)) = (self.beat(), self.handed.iter().find(|t| **t > asked)) {
            let took = at - from;
            // One that was just in time took `need`, one that just missed its beat took a beat more.
            let off = (took - self.need).min(0) + (took - self.need - beat).max(0);
            self.need = (self.need + off.clamp(-beat / 4, beat / 4) / 5).clamp(0, 5 * beat);
            let work = self.work.get_or_insert(USUAL / 3);
            *work += (self.need + beat / 2 - took).clamp(-beat, beat) / 20;
            // A beat more or less is the same place between two of them.
            if *work < MS {
                *work += beat;
            } else if *work > MOST - beat / 2 {
                *work -= beat;
            }
        }
        let Some((beat, at)) = fit(&self.heard, about) else { return };
        if self.beat == 0 {
            info!("the screen tells its beat: {:.2} ms", beat as f32 / 1e6);
        }
        self.hear(beat, Some(at));
    }

    fn usual(&self) -> Ns {
        if let Some(w) = self.work {
            return w;
        }
        let mut v: Vec<_> = self.made.iter().copied().collect();
        v.sort_unstable();
        v.get(v.len() / 2).copied().unwrap_or(USUAL).clamp(10 * MS, MOST)
    }

    /// Gives the frame that is drawn next its beat. The answer is the time to begin with it.
    pub fn next(&mut self, now: Ns, most: f32) -> Option<Ns> {
        let before = self.last.at;
        self.most = most;
        self.last = Due { id: self.last.id.wrapping_add(1), at: None };
        if self.off || self.beat == 0 || (now - self.seen).abs() > if self.work.is_some() { STALE / 4 } else { STALE } {
            self.send(now);
            return None;
        }
        let (step, usual) = (beats(self.beat, most) * self.beat, self.usual());
        // Without anybody who holds it back it must not be ready before the beat before.
        let spare = if self.work.is_some() { self.beat / 2 } else { SPARE };
        let lead = (usual + spare).min(MOST);
        let soonest = self.from(now + usual);
        // Half a beat to the side keeps small errors from choosing the wrong one.
        let own = before.map(|t| self.from(t + step - self.beat / 2)).filter(|t| *t < now + lead + 2 * step);
        // After a slow frame the new time leaves room, or the next one would be late as well.
        let at = own.filter(|t| *t >= soonest).unwrap_or_else(|| self.from(now + usual + spare / 2));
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

/// Length and time of the last beat, from times that are each some milliseconds off. `about` only
/// has to be good enough to count the beats from one to the next.
#[cfg_attr(target_os = "android", allow(dead_code))]
fn fit(times: &VecDeque<Ns>, about: Ns) -> Option<(Ns, Ns)> {
    let first = *times.front().filter(|_| times.len() >= 16)?;
    let (mut n, mut before) = (0, first);
    let points: Vec<(f64, f64)> = times
        .iter()
        .map(|t| {
            n += (t - before + about / 2).div_euclid(about);
            before = *t;
            (n as f64, (t - first) as f64)
        })
        .collect();
    let mean = |f: &dyn Fn(&(f64, f64)) -> f64| points.iter().map(f).sum::<f64>() / points.len() as f64;
    let (x, y) = (mean(&|p| p.0), mean(&|p| p.1));
    let beat = mean(&|p| (p.0 - x) * (p.1 - y)) / mean(&|p| (p.0 - x).powi(2));
    // A clock that is not that of a real screen wanders, so where the beats are only the last say.
    let rest: Vec<f64> = points.iter().rev().take(8).map(|p| p.1 - y - (p.0 - x) * beat).collect();
    let side = rest.iter().sum::<f64>() / rest.len() as f64;
    let off = (rest.iter().map(|r| (r - side).powi(2)).sum::<f64>() / rest.len() as f64).sqrt();
    // Times anywhere between two beats would be 0.29 beats off.
    let good = (0.8..1.25).contains(&(beat / about as f64)) && off < 0.18 * beat;
    good.then(|| (beat as Ns, first + (y + side + (n as f64 - x) * beat) as Ns))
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
        /// The screen takes a picture as soon as it is ready and tells afterwards, as on computers.
        Heard,
        /// The system takes a picture only at every second, third or fourth beat, and tells no more.
        Paced,
    }

    /// A game on a made-up phone: game, drawing and graphics card work side by side, and the screen
    /// takes a picture at the first beat it is ready for. The answer is the beats each one stayed.
    fn play(way: Way, hz: f64, jitter: f64, hitch: Option<usize>, frames: usize, seed: u64) -> Vec<Ns> {
        play_on(way, hz, jitter, hitch, frames, seed, 5.0)
    }

    /// `takes`: milliseconds that the screen needs before its beat.
    fn play_on(way: Way, hz: f64, jitter: f64, hitch: Option<usize>, frames: usize, seed: u64, takes: f64) -> Vec<Ns> {
        // The screen is never quite as fast as it says.
        let (mut dice, beat) = (Dice(seed), 1e9 / (hz * 1.0004));
        let at = |i: Ns| (i as f64 * beat) as Ns + 3 * MS;
        let mut plan = Plan::default();
        let pictures = if way == Way::Clock { 3 } else { 4 };
        let (mut now, mut drawn, mut card, mut due) = (0, 0, 0, 0);
        let (mut on, mut done, mut given): (Vec<Ns>, Vec<Ns>, Vec<Ns>) = default();
        let mut told = 0;
        let usual = beats(beat as Ns, 30.0);
        for k in 0..frames {
            // The game, then its wait.
            now += dice.about(14.0, jitter) + if hitch == Some(k) { 90 * MS } else { 0 };
            if way == Way::Paced {
                let i = (now as f64 / beat) as Ns / usual * usual;
                plan.hear((beat * usual as f64) as Ns, Some(at(i)));
            }
            if way == Way::Heard {
                while told < k && at(on[told]) < now {
                    // The screen of the test bench said 60 Hz and had 57, and times were off by up to 3 ms.
                    plan.tell((beat * 0.95) as Ns, at(on[told]) + dice.about(0.0, 1.5), given[told] - 1);
                    told += 1;
                }
            }
            // Whole beats, as the screen says.
            let step = (usual as f64 * 1e9 / hz) as Ns;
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
            let ready = card + (takes * 1e6) as Ns;
            let wish = if way == Way::Told { plan.wish(plan.last) } else { None };
            plan.handed.push_back(drawn);
            given.push(drawn);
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
        odd(&on[30..], usual)
    }

    fn odd(on: &[Ns], usual: Ns) -> f64 {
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
    fn a_picture_that_is_ready_between_two_beats_needs_nobody_to_hold_it() {
        for hz in [50.0, 60.0, 75.0] {
            for (jitter, takes) in [(2.0, 0.0), (2.0, 5.0), (2.0, 10.0), (6.0, 5.0)] {
                let usual = beats((1e9 / hz) as Ns, 30.0);
                // The first ten seconds are there to learn what the screen needs.
                let all = |way| {
                    (1..=20).map(|s| odd(&play_on(way, hz, jitter, None, 3600, s, takes)[300..], usual)).sum::<f64>() / 20.0
                };
                let (own, heard) = (all(Way::Clock), all(Way::Heard));
                assert!(heard < own + 0.002 && (jitter > 2.0 || heard < 0.003), "{hz} Hz, {jitter}, {takes}: {own} {heard}");
            }
        }
    }

    #[test]
    fn a_beat_is_only_believed_where_there_is_one() {
        let mut dice = Dice(5);
        let even = (0..40).map(|i| i * 2 * 17_300_000 + dice.about(9.0, 2.0)).collect();
        let (beat, at) = fit(&even, 16_667_000).unwrap();
        assert!((beat - 17_300_000).abs() < 100_000 && (at - 78 * 17_300_000 - 9 * MS).abs() < 1_500_000, "{beat} {at}");
        let mut t = 0;
        let own = (0..40).map(|_| {
            t += dice.about(41.0, 8.0);
            t
        });
        assert_eq!(fit(&own.collect(), 16_667_000), None);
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
