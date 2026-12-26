// SPDX-License-Identifier: Apache-2.0
//! The short interactive lesson.

use super::{Game, Moment};
use crate::{
    app::{Act, Mode, Profile, Round, Screen, Stage},
    pad::Pads,
};
use bevy::prelude::*;
use fairwhirl_core::Club;

const STEPS: [&str; 6] = [
    "Drag down to swing the club back. The further you pull, the harder you hit.",
    "Now a full shot: pull to the bright mark, then flick straight up through the ball.",
    "Flick at an angle and the ball starts that way. Straight up is a pure strike.",
    "Arrow keys or the side buttons turn your aim. Change it, then hit.",
    "Change the club with the arrows beside it. Try one, then hit.",
    "On the green the grid shows the slope: beads run downhill. Pull to the mark and roll it in.",
];

/// The same for somebody with a controller.
const PAD_STEPS: [&str; 6] = [
    "Pull the right stick down to swing the club back, then push it up to hit. A longer pull hits harder.",
    "Now a full shot: pull to the bright mark, then flick the stick straight up through the middle.",
    "Or use the lower button: hold it, let go at the mark, and press again when the bar is empty.",
    "The left stick turns your aim. Change it, then hit.",
    "The two shoulder buttons change the club. Try one, then hit.",
    "On the green the grid shows the slope: beads run downhill. Pull to the mark and roll it in.",
];

#[derive(Resource, Default)]
pub struct Lesson {
    on: bool,
    pad: bool,
    step: usize,
    /// The part of a step that comes before the shot is done.
    ready: bool,
}

impl Lesson {
    pub fn line(&self) -> Option<(String, usize, usize)> {
        let steps = if self.pad { PAD_STEPS } else { STEPS };
        self.on.then(|| (steps[self.step.min(STEPS.len() - 1)].to_string(), self.step + 1, STEPS.len()))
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
    l.pad = pads.used;
    let Some(g) = game else { return };
    for a in acts.read() {
        match (l.step, a) {
            (3, Act::Aim(_)) | (4, Act::Club(_)) => l.ready = true,
            _ => {}
        }
    }
    for m in moments.read() {
        match m {
            Moment::Strike { .. } => match l.step {
                0..=2 => l.step += 1,
                3 | 4 if l.ready => (l.step, l.ready) = (l.step + 1, false),
                _ => {}
            },
            Moment::HoleOver { .. } => {
                profile.taught = true;
            }
            _ => {}
        }
        if let Moment::Setup = m
            && g.club == Club::Putter
        {
            l.step = 5;
        }
    }
    if g.stage == Stage::HoleOver && g.clock > 4.0 {
        next.set(Screen::Home);
    }
}
