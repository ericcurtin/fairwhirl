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
    Start,
}
use Sign::*;

impl Sign {
    #[cfg_attr(not(test), allow(dead_code))]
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
            Start => GamepadButton::Start,
            Cross | Sides | LeftStick | RightStick => return None,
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
    Club,
    Shape,
    Straight,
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
#[cfg_attr(not(test), allow(dead_code))]
pub struct Row {
    pub what: Do,
    /// For the help and the docs, and short for the line of hints.
    pub text: &'static str,
    pub hint: &'static str,
    /// On a controller, by the setting "Swing with": left stick, right stick, three clicks.
    pub pad: [&'static [Sign]; 3],
    /// Said after the buttons in the docs.
    pub how: &'static str,
    /// Keys, and their names.
    pub keys: &'static [KeyCode],
    pub key: &'static str,
}

const fn row(
    what: Do,
    hint: &'static str,
    text: &'static str,
    pad: [&'static [Sign]; 3],
    how: &'static str,
    keys: &'static [KeyCode],
    key: &'static str,
) -> Row {
    Row { what, text, hint, pad, how, keys, key }
}

/// Where a key or button has two ways the first one is less: left, down, shorter.
pub const TABLE: [Row; 15] = [
    row(
        Do::Swing,
        "Swing",
        "Swing",
        [&[LeftStick], &[RightStick, South], &[South]],
        "",
        &[KeyCode::Space],
        "Space, three times: start, power, strike",
    ),
    row(
        Do::Boost,
        "Boost",
        "Power boost",
        [&[South], &[South], &[]],
        "three times while the club goes back",
        &[],
        "Stop the bar in its red end",
    ),
    row(
        Do::Turn,
        "Spin",
        "Spin while the ball flies",
        [&[South, LeftStick]; 3],
        "together",
        &[KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::ArrowDown, KeyCode::ArrowUp],
        "Arrow keys",
    ),
    row(
        Do::Aim,
        "Aim",
        "Aim",
        [&[Sides], &[LeftStick], &[LeftStick]],
        "",
        &[KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::KeyA, KeyCode::KeyD],
        "Left and right, or A and D",
    ),
    row(
        Do::Club,
        "Club",
        "Shorter or longer club",
        [&[L, R]; 3],
        "",
        &[KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::KeyS, KeyCode::KeyW],
        "Down and up, or S and W",
    ),
    row(
        Do::Shape,
        "Curve, height",
        "Curve to a side, low or high",
        [&[RightStick], &[Cross], &[Cross]],
        "",
        &[KeyCode::KeyQ, KeyCode::KeyE, KeyCode::KeyF, KeyCode::KeyR],
        "Q and E, F and R",
    ),
    row(Do::Straight, "Straight", "Straight again", [&[RightClick], &[], &[]], "", &[], ""),
    row(
        Do::Look,
        "View",
        "Look from above, at the green, and back",
        [&[LeftStick], &[West], &[West]],
        "pushed up",
        &[KeyCode::KeyV],
        "V",
    ),
    row(Do::Caddie, "Caddie", "The caddie's club and line", [&[North]; 3], "", &[KeyCode::KeyC], "C"),
    row(Do::Slope, "Slope", "Slope of the green", [&[East]; 3], "", &[KeyCode::KeyG], "G"),
    row(Do::Next, "Go on", "Skip, go on", [&[South]; 3], "", &[KeyCode::Enter, KeyCode::Space], "Enter or Space"),
    row(Do::Replay, "Replay", "Replay, after the shot", [&[West]; 3], "", &[KeyCode::KeyR], "R"),
    row(Do::Drop, "Drop", "The other place to drop after water", [&[East]; 3], "", &[KeyCode::KeyX], "X"),
    row(
        Do::Mulligan,
        "Mulligan",
        "A mulligan, in practice and with a launch monitor",
        [&[North]; 3],
        "after the shot",
        &[KeyCode::KeyM],
        "M",
    ),
    row(Do::Menu, "Menu", "Pause", [&[Start]; 3], "", &[KeyCode::Escape, KeyCode::KeyP], "Escape or P"),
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

/// The tables of the manual: one for the controller, one for the keyboard.
#[cfg(test)]
pub fn pages() -> [String; 2] {
    let mut out =
        String::from("| On the course | Left stick (usual) | Right stick | Three clicks |\n| --- | --- | --- | --- |\n");
    for r in &TABLE {
        let cell = |i: usize| {
            let names: Vec<_> = r.pad[i].iter().map(|s| s.name()).collect();
            let text = names.join(if r.what == Do::Turn { " and " } else { ", " });
            let how = if r.what == Do::Look && r.pad[i] != [LeftStick] { "" } else { r.how };
            match (text.is_empty(), how.is_empty()) {
                (true, _) => "\u{2013}".to_string(),
                (_, true) => text,
                _ => format!("{text}, {how}"),
            }
        };
        out += &format!("| {} | {} | {} | {} |\n", r.text, cell(0), cell(1), cell(2));
    }
    let mut keys = String::from("| On the course | Keyboard |\n| --- | --- |\n");
    for r in TABLE.iter().filter(|r| !r.key.is_empty()) {
        keys += &format!("| {} | {} |\n", r.text, r.key);
    }
    [out, keys]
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
        let aiming = [Do::Swing, Do::Aim, Do::Club, Do::Shape, Do::Straight, Do::Look, Do::Caddie, Do::Slope, Do::Menu];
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
