// SPDX-License-Identifier: Apache-2.0
//! What every button and key does on the course, in one table. The input asks it what was pressed, the line of
//! hints and the lesson take their signs from it, and a test compares the tables in `docs/manual.md` with it.
//! Buttons are named by where they are, because every maker prints something else on them.

use crate::{app::Scheme, pad::Pads};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    South,
    East,
    West,
    North,
    /// The directional buttons, or only left and right of them.
    Cross,
    Sides,
    Up,
    Down,
    /// Shoulder buttons.
    L,
    R,
    LeftStick,
    RightStick,
    /// The right stick pressed in.
    RightClick,
    LeftClick,
    /// Up and down of the directional buttons.
    Ends,
    Start,
}
use Sign::*;

impl Sign {
    pub fn name(self) -> &'static str {
        match self {
            South => "Lower button",
            East => "Right button",
            West => "Left button",
            North => "Upper button",
            Cross => "Directional buttons",
            Sides => "Left and right of the directional buttons",
            Up => "Up of the directional buttons",
            Down => "Down of the directional buttons",
            L => "Left shoulder button",
            R => "Right shoulder button",
            LeftStick => "Left stick",
            RightStick => "Right stick",
            RightClick => "Right stick pressed in",
            LeftClick => "Left stick pressed in",
            Ends => "Up and down of the directional buttons",
            Start => "Menu button",
        }
    }
    fn button(self) -> Option<GamepadButton> {
        Some(match self {
            South => GamepadButton::South,
            East => GamepadButton::East,
            West => GamepadButton::West,
            North => GamepadButton::North,
            Up => GamepadButton::DPadUp,
            Down => GamepadButton::DPadDown,
            L => GamepadButton::LeftTrigger,
            R => GamepadButton::RightTrigger,
            RightClick => GamepadButton::RightThumb,
            LeftClick => GamepadButton::LeftThumb,
            Start => GamepadButton::Start,
            Cross | Sides | Ends | LeftStick | RightStick => return None,
        })
    }
}

/// Everything a player can do on the course.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Swing,
    Boost,
    Turn,
    Aim,
    Far,
    Club,
    Shape,
    Straight,
    Kind,
    Preview,
    Look,
    Caddie,
    Slope,
    Next,
    Replay,
    Drop,
    Mulligan,
    Menu,
}

/// One thing to do and what does it.
pub struct Row {
    pub what: Do,
    /// For the help and the docs, and short for the line of hints.
    pub text: &'static str,
    pub hint: &'static str,
    /// With the mouse or a finger.
    pub hand: &'static str,
    /// Keys, and their names.
    pub keys: &'static [KeyCode],
    pub key: &'static str,
    /// On a controller, by the setting "Swing with": left stick, right stick, three clicks.
    pub pad: [&'static [Sign]; 3],
    /// Said after the buttons in the help and the docs.
    pub how: &'static str,
}

use KeyCode::{
    ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Digit0, Enter, Escape, KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyM, KeyP, KeyQ,
    KeyR, KeyS, KeyT, KeyV, KeyW, KeyX, Space,
};

/// The way with a stick or a button is said for each setting by itself.
const SWING: [&[Sign]; 3] = [&[LeftStick], &[RightStick, South], &[South]];
const TURN: [&[Sign]; 3] = [&[South, LeftStick]; 3];

/// Where a key or button has two ways the first one is less: left, down, shorter.
#[rustfmt::skip]
pub const TABLE: [Row; 18] = [
    Row { what: Do::Swing, hint: "Swing", text: "Swing", hand: "Pull down, flick up",
          keys: &[Space], key: "Space three times: start, power at the mark, strike when the ball is back at the top", pad: SWING, how: "" },
    Row { what: Do::Boost, hint: "Boost", text: "Power boost", hand: "Hold still at the bottom until the meter is red",
          keys: &[], key: "Set the power in the red end", pad: [&[South], &[South], &[]], how: "three times while the club goes back" },
    Row { what: Do::Turn, hint: "Spin", text: "Spin in the air", hand: "Swipe while the ball flies",
          keys: &[ArrowLeft, ArrowRight, ArrowDown, ArrowUp], key: "Arrow keys while the ball flies", pad: TURN, how: "together" },
    Row { what: Do::Aim, hint: "Aim", text: "Aim", hand: "Drag to the left or right",
          keys: &[ArrowLeft, ArrowRight, KeyA, KeyD], key: "Left and right", pad: [&[Sides], &[LeftStick], &[LeftStick]], how: "" },
    Row { what: Do::Far, hint: "Target", text: "Target nearer, further", hand: "**View** (the eye), then drag it",
          keys: &[ArrowDown, ArrowUp, KeyS, KeyW], key: "Shift with up and down", pad: [&[Ends], &[], &[]], how: "" },
    Row { what: Do::Club, hint: "Club", text: "Club", hand: "Arrows beside the club",
          keys: &[ArrowDown, ArrowUp, KeyS, KeyW], key: "Up and down", pad: [&[L, R]; 3], how: "" },
    Row { what: Do::Kind, hint: "Kind of shot", text: "Kind of shot", hand: "Button above the club",
          keys: &[KeyT], key: "T", pad: [&[West], &[LeftClick], &[LeftClick]], how: "" },
    Row { what: Do::Shape, hint: "Curve, height", text: "Curve and height", hand: "Drag the dot on the ball, lower right",
          keys: &[KeyQ, KeyE, KeyF, KeyR], key: "Q and E, R and F", pad: [&[RightStick], &[Cross], &[Cross]], how: "" },
    Row { what: Do::Straight, hint: "Straight", text: "Curve and height back to none", hand: "Drag the dot to the middle",
          keys: &[Digit0], key: "0", pad: [&[RightClick], &[], &[]], how: "" },
    Row { what: Do::Caddie, hint: "Caddie", text: "Caddie's club and line", hand: "**Caddie** (the lamp)",
          keys: &[KeyC], key: "C", pad: [&[North]; 3], how: "" },
    Row { what: Do::Look, hint: "View", text: "Look from above, at the green, and back", hand: "**View** (the eye)",
          keys: &[KeyV], key: "V", pad: [&[LeftStick], &[West], &[West]], how: "pushed up" },
    Row { what: Do::Slope, hint: "Slope", text: "Slope, on the green", hand: "**Slope** (the grid)",
          keys: &[KeyG], key: "G", pad: [&[East]; 3], how: "" },
    Row { what: Do::Preview, hint: "Preview", text: "The way of the putt", hand: "**Preview** (the putter)",
          keys: &[KeyB], key: "B", pad: [&[West], &[LeftClick], &[LeftClick]], how: "on the green" },
    Row { what: Do::Next, hint: "Go on", text: "Skip, go on", hand: "Press anywhere",
          keys: &[Enter, Space], key: "Enter or Space", pad: [&[South]; 3], how: "" },
    Row { what: Do::Replay, hint: "Replay", text: "Replay", hand: "Round arrow, after the shot",
          keys: &[KeyR], key: "R, after the shot", pad: [&[West]; 3], how: "after the shot" },
    Row { what: Do::Drop, hint: "Drop", text: "The other place to drop after water", hand: "Button on the right",
          keys: &[KeyX], key: "X", pad: [&[East]; 3], how: "" },
    Row { what: Do::Mulligan, hint: "Mulligan", text: "Hit it again, in practice and with a launch monitor", hand: "Button on the right, or on the pause page",
          keys: &[KeyM], key: "M", pad: [&[North]; 3], how: "after the shot" },
    Row { what: Do::Menu, hint: "Menu", text: "Pause", hand: "Button with three lines",
          keys: &[Escape, KeyP], key: "Esc or P", pad: [&[Start]; 3], how: "" },
];

pub fn find(what: Do) -> &'static Row {
    TABLE.iter().find(|r| r.what == what).unwrap_or(&TABLE[0])
}

/// The signs for the hints.
pub fn signs(what: Do, with: Scheme) -> &'static [Sign] {
    find(what).pad[with as usize]
}

/// Who holds what: the keys and the controllers, with the way the player swings.
pub struct Hands<'a> {
    pub keys: &'a ButtonInput<KeyCode>,
    pub pads: &'a Pads,
    pub with: Scheme,
}

impl Hands<'_> {
    /// Pressed in this frame, on anything. Sticks and the directional buttons have their own ways.
    pub fn just(&self, what: Do) -> bool {
        self.key(what) || self.button(what)
    }
    pub fn key(&self, what: Do) -> bool {
        self.keys.any_just_pressed(find(what).keys.iter().copied())
    }
    pub fn button(&self, what: Do) -> bool {
        signs(what, self.with).iter().filter_map(|s| s.button()).any(|b| self.pads.just(b))
    }
    /// The first two keys, or the next two, and two buttons: -1 or 1 in the frame they go down.
    pub fn step(&self, what: Do) -> i32 {
        let pair = |down: &dyn Fn(usize) -> bool, i: usize| down(i + 1) as i32 - down(i) as i32;
        let keys = find(what).keys;
        let key = |i: usize| keys.get(i).is_some_and(|k| self.keys.just_pressed(*k));
        let pad = signs(what, self.with);
        let button = |i: usize| pad.get(i).and_then(|s| s.button()).is_some_and(|b| self.pads.just(b));
        pair(&key, 0) + pair(&key, 2) + if pad.len() == 2 { pair(&button, 0) } else { 0 }
    }
    /// The same for keys that are held down: sides, and down and up where there are four that mean this.
    pub fn held(&self, what: Do) -> Vec2 {
        let keys = find(what).keys;
        let way = |i: usize| {
            let on = |i: usize| keys.get(i).is_some_and(|k| self.keys.pressed(*k)) as i32 as f32;
            on(i + 1) - on(i)
        };
        if what == Do::Turn { Vec2::new(way(0), way(2)) } else { Vec2::X * (way(0) + way(2)).clamp(-1.0, 1.0) }
    }
}

impl Row {
    /// Its buttons in words.
    pub fn buttons(&self, with: Scheme) -> String {
        let signs = self.pad[with as usize];
        let name = |(i, s): (usize, &Sign)| if i == 0 { s.name().to_string() } else { s.name().to_lowercase() };
        let names: Vec<_> = signs.iter().enumerate().map(name).collect();
        let text = names.join(if self.what == Do::Turn { " and " } else { ", " });
        let how = if self.what == Do::Look && signs != [LeftStick] { "" } else { self.how };
        if text.is_empty() || how.is_empty() { text } else { format!("{text}, {how}") }
    }
}

/// The tables of the manual: finger or mouse, keyboard, controller.
#[cfg(test)]
pub fn pages() -> [String; 3] {
    let page = |head: &str, cells: &dyn Fn(&Row) -> String| {
        let lines = "| --- ".repeat(head.matches(" | ").count() + 1);
        let rows: Vec<_> = TABLE.iter().map(|r| format!("| {} | {} |\n", r.text, cells(r))).collect();
        format!("{head}\n{lines}|\n{}", rows.concat())
    };
    let pads = |r: &Row| Scheme::ALL.map(|w| r.buttons(w)).map(|t| if t.is_empty() { "\u{2013}".into() } else { t }).join(" | ");
    [
        page("| On the course | Finger or mouse |", &|r| r.hand.into()),
        page("| On the course | Keyboard |", &|r| r.key.into()),
        page("| On the course | Left stick (usual) | Right stick | Three clicks |", &pads),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_docs_say_what_the_buttons_do() {
        let docs = include_str!("../../../../docs/manual.md");
        for page in pages() {
            assert!(docs.contains(&page), "docs/manual.md needs this table:\n\n{page}");
        }
    }

    #[test]
    fn nothing_does_two_things_at_once() {
        // What can be asked for while the player aims.
        let aiming = [Do::Swing, Do::Aim, Do::Club, Do::Shape, Do::Straight, Do::Kind, Do::Look, Do::Caddie, Do::Slope, Do::Menu];
        for with in Scheme::ALL {
            let all: Vec<Sign> = aiming.iter().flat_map(|d| signs(*d, with)).copied().collect();
            for (i, s) in all.iter().enumerate() {
                // Down is the swing and up is a look.
                let twice = all[..i].contains(s) && !(with == Scheme::Left && *s == LeftStick);
                assert!(!twice, "{with:?}: {s:?}");
            }
        }
        let keys: Vec<KeyCode> = aiming.iter().flat_map(|d| find(*d).keys).copied().collect();
        assert!(keys.iter().enumerate().all(|(i, k)| !keys[..i].contains(k)), "{keys:?}");
    }
}
