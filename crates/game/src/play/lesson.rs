// SPDX-License-Identifier: Apache-2.0
//! The short interactive lesson.

use super::{Game, Moment};
use crate::{
    app::{Act, Mode, Profile, Round, Scheme, Screen, Stage},
    pad::Pads,
};
use bevy::prelude::*;
use fairwhirl_core::Club;

const STEPS: [&str; 6] = [
    "Drag down to swing the club back. The further you pull, the harder you hit.",
    "Now a full shot: pull to the bright mark, then flick straight up through the ball.",
    "Flick up a little to one side: the ball starts there and curves back. Straight up flies furthest.",
    "Drag to the left or right, or use the arrow keys, to turn your aim. Change it, then hit.",
    "Change the club with the arrows beside it. Try one, then hit.",
    "On the green the grid shows the slope: beads run downhill. Pull to the mark and roll it in.",
];

/// The same for somebody with a controller, by the way they swing.
const PAD_STEPS: [[&str; 6]; 3] = [
    [
        "Pull the left stick down to swing the club back, then push it up to hit. A longer pull hits harder.",
        "Now a full shot: pull to the bright mark, then flick the stick straight up through the middle.",
        "Flick up a little to one side: the ball starts there and curves back. Straight up flies furthest.",
        "Left and right of the directional buttons turn your aim. Change it, then hit.",
        "The two shoulder buttons change the club. Try one, then hit.",
        "On the green the grid shows the slope: beads run downhill. Pull to the mark and roll it in.",
    ],
    [
        "Pull the right stick down to swing the club back, then push it up to hit. A longer pull hits harder.",
        "Now a full shot: pull to the bright mark, then flick the stick straight up through the middle.",
        "Or press the lower button three times: to start, at the mark, and when the ball is back at the top.",
        "The left stick turns your aim. Change it, then hit.",
        "The two shoulder buttons change the club. Try one, then hit.",
        "On the green the grid shows the slope: beads run downhill. Pull to the mark and roll it in.",
    ],
    [
        "Press the lower button to start, again to set the power, and once more when the ball is back at the top.",
        "Now a full shot: the second press at the bright mark, the third at the top.",
        "The third press a little late curves the ball to the left, a little early to the right.",
        "The left stick turns your aim. Change it, then hit.",
        "The two shoulder buttons change the club. Try one, then hit.",
        "On the green the grid shows the slope: beads run downhill. Power at the mark, and roll it in.",
    ],
];

/// With clicks of the mouse or on the screen.
const CLICK_STEPS: [&str; 3] = [
    "Click or tap to start, again to set the power, and once more when the ball is back at the top.",
    "Now a full shot: the second click at the bright mark, the third at the top.",
    "The third click a little late curves the ball to the left, a little early to the right.",
];

#[derive(Resource, Default)]
pub struct Lesson {
    on: bool,
    pad: bool,
    with: Scheme,
    step: usize,
    /// The part of a step that comes before the shot is done.
    ready: bool,
}

impl Lesson {
    pub fn line(&self) -> Option<(String, usize, usize)> {
        let i = self.step.min(STEPS.len() - 1);
        let text = match (self.pad, self.with) {
            (true, with) => PAD_STEPS[with as usize][i],
            (_, Scheme::Clicks) if i < 3 => CLICK_STEPS[i],
            _ => STEPS[i],
        };
        self.on.then(|| (text.to_string(), self.step + 1, STEPS.len()))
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
    (l.pad, l.with) = (pads.used, profile.settings.with);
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
