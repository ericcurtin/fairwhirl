// SPDX-License-Identifier: Apache-2.0
//! The short interactive lesson. Every step has its own ball: from the tee until it is done, or tried often
//! enough, and the last one on the green.

use super::{Game, Moment};
use crate::{
    app::{Act, Mode, Profile, Round, Scheme, Screen, Stage},
    pad::Pads,
};
use bevy::prelude::*;
use fairwhirl_core::{
    Club,
    round::Outcome,
    swing::{ShotKind, Strike},
};

/// What the player does with, as the words need it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tool {
    /// A finger or the mouse.
    #[default]
    Drag,
    /// The same, with three clicks.
    Click,
    Keys,
    Pad(Scheme),
}

pub const STEPS: usize = 8;
/// So often a step is tried, then the next one comes.
const TRIES: u8 = 3;

/// What to do in a step.
fn words(tool: Tool, step: usize) -> &'static str {
    use {Scheme::*, Tool::*};
    match (step, tool) {
        (0, Drag) => "Pull down to swing the club back, then flick straight up through the ball.",
        (0, Click) => "Click to start, again to set the power, and once more when the ball is back at the top.",
        (0, Keys) => "Press Space to start, again to set the power, and once more when the ball is back at the top.",
        (0, Pad(Left)) => "Pull the left stick down to swing the club back, then push it straight up through the ball.",
        (0, Pad(Right)) => "Pull the right stick down to swing the club back, then push it straight up through the ball.",
        (0, Pad(Clicks)) => "Lower button: press to start, again to set the power, and when the ball is back at the top.",
        (1, Click | Keys | Pad(Clicks)) => {
            "The yellow mark is the power for this shot. Set the power there, then hit at the top."
        }
        (1, Drag) => "The yellow mark is the power for this shot. Stop there, then flick up.",
        (1, _) => "The yellow mark is the power for this shot. Stop there, then push up.",
        (2, Click | Keys | Pad(Clicks)) => "Hit a little early or late, and the ball curves. Right at the top flies furthest.",
        (2, Drag) => "Flick up a little to one side: the ball starts there and curves back. Straight up flies furthest.",
        (2, _) => "Push up a little to one side: the ball starts there and curves back. Straight up flies furthest.",
        (3, Drag) => "Power boost: pull all the way down and hold still until the meter is red. Then flick up.",
        (3, Click | Keys | Pad(Clicks)) => "Power boost: set the power in the red end of the meter.",
        (3, Pad(_)) => "Power boost: pull all the way down and press the lower button three times. Then push up.",
        (4, Drag | Click) => "Spin in the air: hit the ball, then swipe while it flies. To a side, forward or back.",
        (4, Keys) => "Spin in the air: hit the ball, then use the arrow keys while it flies.",
        (4, Pad(_)) => "Spin in the air: hit the ball, then hold the left stick to a side and press the lower button.",
        (5, Drag | Click) => "Drag to the left or right to turn your aim. Try it, then hit.",
        (5, Keys) => "The left and right keys turn your aim. Try it, then hit.",
        (5, Pad(Left)) => "The directional buttons move the target. Try it, then hit.",
        (5, Pad(_)) => "The left stick turns your aim. Try it, then hit.",
        (6, Drag | Click) => "The arrows change the club, the button above them the kind of shot. Try one, then hit.",
        (6, Keys) => "Up and down change the club, T the kind of shot. Try one, then hit.",
        (6, Pad(_)) => "The shoulder buttons change the club. Try one, then hit.",
        (_, Click | Keys | Pad(Clicks)) => "The beads of the grid run downhill. Set the power at the mark and roll it in.",
        _ => "The beads of the grid run downhill. Pull to the mark and roll it in.",
    }
}

/// Why a step does not count yet.
fn missing(tool: Tool, step: usize, last: &Strike, guide: f64) -> &'static str {
    let clicks = matches!(tool, Tool::Click | Tool::Keys | Tool::Pad(Scheme::Clicks));
    match step {
        0 if clicks => "That was only a touch. Let the power go much further down.",
        0 => "That was only a touch. Take the club back much further.",
        1 if last.power < guide => "Too soft: the power stopped short of the yellow mark.",
        1 => "Too hard: the power went past the yellow mark.",
        2 if clicks => "That was straight. Hit a little earlier or later than the top.",
        2 => "That was straight. Go up more to one side.",
        3 => match tool {
            Tool::Drag => "No boost: hold still at the bottom until the meter is red.",
            Tool::Pad(Scheme::Left | Scheme::Right) => "No boost: press the lower button three times before you push up.",
            _ => "No boost: the power has to stop in the red end.",
        },
        4 => match tool {
            Tool::Keys => "No spin: press an arrow key while the ball is still in the air.",
            Tool::Pad(_) => "No spin: hold the stick to a side and press the lower button while the ball is in the air.",
            _ => "No spin: swipe while the ball is still in the air.",
        },
        5 => "You hit without turning your aim. Turn first, then hit.",
        6 => "Club and kind of shot were the same as before. Change one first, then hit.",
        _ => "Not in yet. Go on from where it lies.",
    }
}

/// What has been learned.
fn praise(step: usize, last: &Strike) -> &'static str {
    match step {
        0 => "That's it, a real swing.",
        1 => "That's it, right at the mark.",
        2 if last.line.abs() > 12.0 => "That's it. So much of it flies short: a little is enough.",
        2 if last.line > 0.0 => "That's it: it started to the right and curved back to the left.",
        2 => "That's it: it started to the left and curved back to the right.",
        3 => "That's it. A boost flies further, but every mistake counts nearly double.",
        4 => "That's it: you turned the ball in the air.",
        5 => "That's it: the ball went where you turned.",
        _ => "That's it.",
    }
}

/// The card of the lesson.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub text: String,
    /// From 1.
    pub step: usize,
    /// Whether the step is done, once that is known.
    pub good: Option<bool>,
    /// While the ball flies it is only there when it says what to do in the air.
    pub shown: bool,
}

#[derive(Resource, Default)]
pub struct Lesson {
    on: bool,
    tool: Tool,
    step: usize,
    tries: u8,
    /// What this step is about has been done.
    done: bool,
    stage: Stage,
    /// Degrees the aim was turned for this ball, and metres the target was moved.
    turned: f64,
    /// Club and kind of shot a frame ago.
    was: Option<(Club, ShotKind)>,
    /// About the ball that has just come to rest: the step it belongs to, what to say, and whether it is done.
    told: Option<(usize, String, bool)>,
}

/// A swing that is none, and how near to the mark is at the mark.
const TOUCH: f64 = 0.4;
const NEAR: f64 = 0.10;

impl Lesson {
    pub fn card(&self) -> Option<Card> {
        if !self.on {
            return None;
        }
        let i = self.step.min(STEPS - 1);
        let what = words(self.tool, i);
        let card = |text: String, step: usize, good: Option<bool>| Card { text, step: step + 1, good, shown: true };
        Some(match (self.stage, &self.told) {
            (Stage::Rest, Some((step, text, good))) => card(text.clone(), *step, Some(*good)),
            (Stage::Flight, _) if i == 4 && self.done => card("That's it.".into(), i, Some(true)),
            (Stage::Flight, _) if i == 4 => card(what.into(), i, None),
            (Stage::Aim, _) if self.done => card("That's it. Now hit the ball.".into(), i, Some(true)),
            (Stage::Aim | Stage::Swing, _) if self.tries > 0 && i < STEPS - 1 => card(format!("Once more: {what}"), i, None),
            (Stage::Aim | Stage::Swing, _) => card(what.into(), i, None),
            _ => Card { shown: false, ..card(String::new(), i, None) },
        })
    }
    /// The step the next ball is for, from 0.
    pub fn step(&self) -> usize {
        self.step
    }
}

pub fn teach(
    mut l: ResMut<Lesson>,
    round: Option<Res<Round>>,
    game: Option<Res<Game>>,
    mut acts: MessageReader<Act>,
    mut moments: MessageReader<Moment>,
    mut profile: ResMut<Profile>,
    mut next: ResMut<NextState<Screen>>,
    pads: Res<Pads>,
) {
    let on = round.is_some_and(|r| r.plan.mode == Mode::Lesson);
    if l.on != on {
        *l = Lesson { on, ..default() };
    }
    if !on {
        acts.clear();
        moments.clear();
        return;
    }
    l.tool = match profile.settings.with {
        with if pads.used => Tool::Pad(with),
        _ if pads.typed => Tool::Keys,
        Scheme::Clicks => Tool::Click,
        _ => Tool::Drag,
    };
    let Some(g) = game else { return };
    l.stage = g.stage;
    let now = (g.club, g.kind);
    for a in acts.read() {
        match a {
            Act::Aim(by) => l.turned += by,
            Act::Far(by) => l.turned += by * 0.3,
            // A press that changed nothing teaches nothing.
            Act::Club(_) | Act::Kind => l.done |= l.step == 6 && l.was.is_some_and(|w| w != now),
            _ => {}
        }
    }
    l.was = Some(now);
    l.done |= l.step == 5 && g.stage == Stage::Aim && l.turned.abs() > 1.0;
    for m in moments.read() {
        match m {
            Moment::Setup => (l.turned, l.told) = (0.0, None),
            Moment::Strike { .. } => {
                let last = g.last.unwrap_or_default();
                l.done |= match l.step {
                    0 => last.power >= TOUCH,
                    1 => (last.power - g.guide(0)).abs() <= NEAR,
                    2 => last.line.abs() > 2.5,
                    3 => last.boosted() > 0.9,
                    _ => false,
                };
                l.tries += 1;
            }
            Moment::Twist => l.done |= l.step == 4,
            // The ball lies still.
            Moment::Rest { outcome, .. } => {
                let (step, last) = (l.step.min(STEPS - 1), g.last.unwrap_or_default());
                let done = l.done || step == STEPS - 1 && *outcome == Outcome::Holed;
                let on = !done && step < STEPS - 1 && l.tries >= TRIES;
                let mut text = if done { praise(step, &last) } else { missing(l.tool, step, &last, g.guide(0)) }.to_string();
                if on {
                    text += " Let's go on, you can come back to it.";
                }
                l.told = Some((step, text, done));
                if step < STEPS - 1 && (done || on) {
                    (l.step, l.tries, l.done) = (step + 1, 0, false);
                }
            }
            Moment::HoleOver { .. } => profile.taught = true,
            _ => {}
        }
    }
    if g.stage == Stage::HoleOver && g.clock > 4.0 {
        next.set(Screen::Home);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_has_words_that_fit() {
        let tools = [Tool::Drag, Tool::Click, Tool::Keys].into_iter().chain(Scheme::ALL.map(Tool::Pad));
        for tool in tools {
            let all: Vec<_> = (0..STEPS).map(|i| words(tool, i)).collect();
            assert!(all.iter().all(|w| w.len() <= 100 && w.ends_with('.')), "{tool:?}: {all:#?}");
            assert!(all.windows(2).all(|w| w[0] != w[1]));
            for i in 0..STEPS {
                for power in [0.2, 0.9] {
                    let last = Strike { power, line: power * 20.0, ..default() };
                    let said = [missing(tool, i, &last, 0.6), praise(i, &last)];
                    assert!(said.iter().all(|w| w.len() <= 92 && w.ends_with('.')), "{tool:?}: {said:?}");
                }
            }
        }
    }
}
