// SPDX-License-Identifier: Apache-2.0
//! All controllers as one. Whoever holds one may play, sticks that do not come back to the
//! middle do nothing, and one that is unplugged stops the game instead of the round.

use bevy::{
    input::{
        gamepad::{GamepadAxis as Axis, GamepadAxisChangedEvent, GamepadButton, GamepadConnectionEvent},
        touch::TouchInput,
    },
    prelude::*,
    window::{CursorMoved, CursorOptions, PrimaryWindow},
};

/// Closer to the middle than this a stick is at rest.
const REST: f32 = 0.2;
/// Pixels the mouse has to go before it counts. A table shakes.
const SHAKE: f32 = 6.0;

#[derive(Resource, Default, Debug)]
pub struct Pads {
    /// A controller was used last, not the mouse, a finger or the keyboard.
    pub used: bool,
    /// That began in this frame.
    pub woke: bool,
    /// The one used last.
    pub last: Option<Entity>,
    /// It went away while it was in use, and nobody was told yet.
    pub lost: bool,
    /// It has not come back.
    pub gone: bool,
    /// Sticks without their rest, up is positive.
    pub left: Vec2,
    pub right: Vec2,
    /// Where the right stick was since the last frame, oldest first, as it is.
    pub path: Vec<Vec2>,
    held: Vec<GamepadButton>,
    new: Vec<GamepadButton>,
    mouse: Option<Vec2>,
}

impl Pads {
    pub fn pressed(&self, b: GamepadButton) -> bool {
        self.held.contains(&b)
    }
    pub fn just(&self, b: GamepadButton) -> bool {
        self.new.contains(&b)
    }
    /// The directional buttons: right and up are positive. A quick one may be over within a frame.
    pub fn cross(&self) -> Vec2 {
        let on = |b| (self.pressed(b) || self.just(b)) as i32 as f32;
        Vec2::new(
            on(GamepadButton::DPadRight) - on(GamepadButton::DPadLeft),
            on(GamepadButton::DPadUp) - on(GamepadButton::DPadDown),
        )
    }
}

/// A stick without the part around the middle, 0 to 1 from there to the edge.
pub fn free(v: Vec2) -> Vec2 {
    let l = v.length();
    if l < REST { Vec2::ZERO } else { v / l * ((l - REST) / (0.96 - REST)).min(1.0) }
}

/// Before anything looks at the controllers.
pub fn read(
    mut p: ResMut<Pads>,
    pads: Query<(Entity, &Gamepad)>,
    mut turned: MessageReader<GamepadAxisChangedEvent>,
    mut plugs: MessageReader<GamepadConnectionEvent>,
    mut touches: MessageReader<TouchInput>,
    mut moved: MessageReader<CursorMoved>,
    (mouse, keys): (Res<ButtonInput<MouseButton>>, Res<ButtonInput<KeyCode>>),
) {
    let was = p.used;
    for m in moved.read() {
        let from = *p.mouse.get_or_insert(m.position);
        if from.distance(m.position) > SHAKE {
            p.used = false;
        }
        if !p.used {
            p.mouse = Some(m.position);
        }
    }
    if touches.read().count() > 0 || mouse.get_just_pressed().len() + keys.get_just_pressed().len() > 0 {
        p.used = false;
    }
    for e in plugs.read().filter(|e| e.disconnected()) {
        if p.last == Some(e.gamepad) {
            (p.lost, p.gone, p.last) = (was, was, None);
        }
    }
    for (e, g) in &pads {
        if g.get_just_pressed().next().is_some() || g.left_stick().length().max(g.right_stick().length()) > 0.5 {
            (p.used, p.last) = (true, Some(e));
        }
    }
    p.woke = p.used && !was;
    let all = || pads.iter().map(|x| x.1);
    p.held = all().flat_map(|g| g.get_pressed().copied()).collect();
    p.new = all().flat_map(|g| g.get_just_pressed().copied()).collect();
    let far = |f: fn(&Gamepad) -> Vec2| all().map(f).fold(Vec2::ZERO, |a, b| if b.length() > a.length() { b } else { a });
    (p.left, p.right) = (free(far(Gamepad::left_stick)), free(far(Gamepad::right_stick)));
    // The club follows the hands of one player.
    let mut at = p.path.last().copied().unwrap_or_default();
    p.path.clear();
    let last = p.last;
    for e in turned.read().filter(|e| last == Some(e.entity)) {
        match e.axis {
            Axis::RightStickX => at.x = e.value,
            Axis::RightStickY => at.y = e.value,
            _ => continue,
        }
        p.path.push(at);
    }
    let now = p.last.and_then(|e| pads.get(e).ok()).map_or(Vec2::ZERO, |x| x.1.right_stick());
    if p.path.last() != Some(&now) {
        p.path.push(now);
    }
}

/// No arrow on the screen while nobody holds the mouse.
pub fn arrow(p: Res<Pads>, mut windows: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    if let Ok(mut c) = windows.single_mut()
        && c.visible == p.used
    {
        c.visible = !p.used;
    }
}
