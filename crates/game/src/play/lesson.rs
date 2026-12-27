// SPDX-License-Identifier: Apache-2.0
//! The short interactive lesson. Every step has its own ball: from the tee until it is done, or tried often
//! enough, and the last one on the green.

use super::{Game, Moment};
use crate::{
    app::{Act, Mode, Profile, Round, Scheme, Screen, Stage},
    pad::Pads,
};
use bevy::prelude::*;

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

#[derive(Resource, Default)]
pub struct Lesson {
    on: bool,
    tool: Tool,
    step: usize,
    tries: u8,
    /// What this step is about has been done.
    done: bool,
}

impl Lesson {
    pub fn line(&self) -> Option<(String, usize, usize)> {
        let i = self.step.min(STEPS - 1);
        self.on.then(|| (words(self.tool, i).to_string(), i + 1, STEPS))
    }
    /// The next ball lies on the green, not on the tee.
    pub fn putts(&self) -> bool {
        self.step >= STEPS - 1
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
    for a in acts.read() {
        l.done |= match a {
            Act::Aim(_) | Act::Far(_) => l.step == 5,
            Act::Club(_) | Act::Kind => l.step == 6,
            _ => false,
        };
    }
    for m in moments.read() {
        match m {
            Moment::Strike { .. } => {
                let last = g.last.unwrap_or_default();
                l.done |= match l.step {
                    0 => true,
                    1 => last.power > 0.6,
                    2 => last.line.abs() > 2.5,
                    3 => last.boosted() > 0.9,
                    _ => false,
                };
                l.tries += 1;
            }
            Moment::Twist => l.done |= l.step == 4,
            // The ball lies still.
            Moment::Rest { .. } if !l.putts() && (l.done || l.tries >= TRIES) => {
                (l.step, l.tries, l.done) = (l.step + 1, 0, false);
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
        }
    }
}
