// SPDX-License-Identifier: Apache-2.0
//! The line at the bottom that says what the buttons of a controller do right now. Buttons are
//! shown by where they are, because every maker prints something else on them.

use super::{Desk, draw::Icon, focus::Focus, kit::*};
use crate::{
    app::{Hud, Monitor, Screen, SensorKind, Stage},
    pad::Pads,
    play::input::Keys,
};
use bevy::prelude::*;
use fairwhirl_core::Surface;

/// Height kept free for it, in units of the interface.
pub const FOOT: f32 = 40.0;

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
    Start,
}
use Sign::*;

type Line = Vec<(&'static [Sign], &'static str)>;

/// On a page.
fn page(s: Screen, paused: bool, focus: &Focus, desk: &Desk) -> Line {
    let mut v: Line = Vec::new();
    let can = focus.can;
    if focus.reads.is_some() {
        v.push((&[Cross], "Read on"));
    } else if can.change {
        v.push((&[Sides], "Change"));
    } else {
        v.push((&[South], "Choose"));
    }
    match s {
        Screen::Title => {}
        Screen::Play if paused => v.push((&[East], "Carry on")),
        Screen::Play => v.push((&[Start], "Menu")),
        _ => v.push((&[East], "Back")),
    }
    if s == Screen::Name && desk.keys {
        v.push((&[West], "Erase"));
        v.push((&[North], "Space"));
        v.push((&[L, R], "More letters"));
    } else if s == Screen::Golfers {
        v.push((&[L, R], "Golfer"));
    } else if can.tabs {
        v.push((&[L, R], "Page"));
    } else if can.panes {
        v.push((&[L, R], "Other side"));
    }
    if can.scroll {
        v.push((&[RightStick], "Scroll"));
    }
    match s {
        Screen::Name => v.push((&[Start], "Done")),
        Screen::Courses => v.push((&[Start], "Tee off")),
        Screen::Who => v.push((&[Start], "To the course")),
        _ => {}
    }
    v
}

/// On the course.
fn shot(h: &Hud, real: bool, keys: &Keys) -> Line {
    let mut v: Line = Vec::new();
    let drop = h.drop.map(|past| (&[East][..], if past { "Drop past the water" } else { "Drop before the water" }));
    match h.stage {
        Stage::Loading | Stage::HoleOver => {}
        Stage::Flyover | Stage::Flight => v.push((&[South], "Skip")),
        Stage::Replay => v.push((&[South], "Go on")),
        Stage::Rest => {
            v.push((&[South], "Go on"));
            if h.last.is_some() {
                v.push((&[West], "Replay"));
            }
            if h.again && real {
                v.push((&[North], "Mulligan"));
            }
            v.extend(drop);
            if let Some((_, sure)) = h.guess {
                v.push((&[L, R], "Other club"));
                if !sure {
                    v.push((&[Up], "That club"));
                }
            }
        }
        Stage::Aim | Stage::Swing if keys.loading() => v.push((&[South], "Let go at the mark")),
        Stage::Aim | Stage::Swing if keys.falling() => v.push((&[South], "Press when the bar is empty")),
        Stage::Swing => v.push((&[RightStick], "Up through the ball")),
        Stage::Aim => {
            v.push((&[LeftStick], "Aim"));
            v.push((&[L, R], "Club"));
            if !real || h.putting {
                v.push((&[RightStick, South], "Swing"));
            }
            if !real && !h.putting {
                v.push((&[Cross], "Shape, spin"));
            }
            let last = h.guess.filter(|_| real && !h.putting);
            // The line has an end.
            let busy = last.is_some() || h.drop.is_some();
            if !h.putting && !busy {
                v.push((&[North], "Caddie"));
            }
            if !busy {
                v.push((&[West], "View"));
            }
            if let Some((_, sure)) = last {
                if !sure {
                    v.push((&[Up], "That club"));
                }
                v.push((&[Down], "Other club"));
            }
            if h.lie == Surface::Green {
                v.push((&[East], "Slope"));
            }
            v.extend(drop);
            v.push((&[Start], "Menu"));
        }
    }
    v
}

#[derive(Component)]
pub struct Foot;

pub fn show(
    mut commands: Commands,
    (t, pads, focus, desk): (Res<Theme>, Res<Pads>, Res<Focus>, Res<Desk>),
    (screen, hud, monitor, keys): (Res<State<Screen>>, Res<Hud>, Res<Monitor>, Res<Keys>),
    old: Query<Entity, With<Foot>>,
    mut last: Local<Line>,
) {
    let s = *screen.get();
    let line = if !pads.used || t.foot == 0.0 || s == Screen::Loading {
        vec![]
    } else if pads.gone {
        vec![(&[] as &[Sign], "The controller is gone. Connect it again, or play on with something else.")]
    } else if s != Screen::Play || hud.paused || focus.on {
        page(s, hud.paused, &focus, &desk)
    } else {
        shot(&hud, monitor.kind != SensorKind::Off, &keys)
    };
    if *last == line && !t.is_changed() {
        return;
    }
    old.iter().for_each(|e| commands.entity(e).despawn());
    if !line.is_empty() {
        build(&mut commands, &t, &line);
    }
    *last = line;
}

fn build(commands: &mut Commands, t: &Theme, line: &Line) {
    let place = Node {
        left: px(t.rim.left),
        right: px(t.rim.right),
        bottom: px(t.rim.bottom - t.foot + 3.0),
        justify_content: JustifyContent::Center,
        ..row(0.0)
    };
    // The text setting may be large, the line has to fit.
    let k = 1.0 / t.text.clamp(1.0, 1.6);
    commands.spawn((Foot, GlobalZIndex(40), pinned(place), Pickable::IGNORE)).with_children(|p| {
        p.spawn((
            Node { height: px(t.foot - 6.0), padding: UiRect::horizontal(px(14)), border_radius: round(18.0), ..row(18.0) },
            BackgroundColor(fade(INK, 0.86)),
        ))
        .with_children(|p| {
            for (signs, words) in line {
                p.spawn(row(7.0)).with_children(|p| {
                    signs.iter().for_each(|s| sign(p, t, *s, k));
                    let e = text(p, t, *words, (SMALL + 1.0) * k, Face::Bold, Color::WHITE);
                    p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                });
            }
        });
    });
}

fn sign(p: &mut Kids, t: &Theme, s: Sign, k: f32) {
    let dim = fade(WHITE, 0.30);
    let dot = |p: &mut Kids, x: f32, y: f32, d: f32, r: f32, c: Color| {
        let at = |v: f32| px(12.0 + v - d * 0.5);
        p.spawn((
            pinned(Node { left: at(x), top: at(y), width: px(d), height: px(d), border_radius: round(r), ..default() }),
            BackgroundColor(c),
        ));
    };
    let square = Node { width: px(24), height: px(24), flex_shrink: 0.0, ..default() };
    match s {
        South | East | West | North => {
            p.spawn(square).with_children(|p| {
                for (o, x, y) in [(South, 0.0, 8.0), (East, 8.0, 0.0), (West, -8.0, 0.0), (North, 0.0, -8.0)] {
                    let on = o == s;
                    dot(p, x, y, if on { 10.0 } else { 7.0 }, 5.0, if on { hue(SUN) } else { dim });
                }
            });
        }
        Cross | Sides | Up | Down => {
            p.spawn(square).with_children(|p| {
                for (x, y) in [(0.0, 7.5), (7.5, 0.0), (-7.5, 0.0), (0.0, -7.5)] {
                    dot(
                        p,
                        x,
                        y,
                        7.0,
                        1.5,
                        if s == Cross || (s == Sides && y == 0.0) || (s == Up && y < 0.0) || (s == Down && y > 0.0) {
                            hue(SUN)
                        } else {
                            dim
                        },
                    );
                }
                dot(p, 0.0, 0.0, 8.0, 0.0, dim);
            });
        }
        L | R | LeftStick | RightStick => {
            let stick = matches!(s, LeftStick | RightStick);
            let shape = if stick {
                round(12.0)
            } else {
                {
                    let low = round(3.0).bottom_left;
                    BorderRadius { bottom_left: low, bottom_right: low, ..round(9.0) }
                }
            };
            let n = Node {
                width: px(if stick { 24 } else { 28 }),
                height: px(if stick { 24 } else { 20 }),
                border: UiRect::all(px(if stick { 2.5 } else { 0.0 })),
                border_radius: shape,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                ..row(0.0)
            };
            let (back, ink) = if stick { (Color::NONE, hue(SUN)) } else { (hue(SUN), hue(INK)) };
            p.spawn((n, BackgroundColor(back), BorderColor::all(hue(SUN)))).with_children(|p| {
                text(p, t, if matches!(s, L | LeftStick) { "L" } else { "R" }, 14.0 * k, Face::Heavy, ink);
            });
        }
        Start => {
            let n = Node {
                width: px(28),
                height: px(18),
                border_radius: round(9.0),
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                ..row(0.0)
            };
            p.spawn((n, BackgroundColor(hue(SUN)))).with_children(|p| _ = icon(p, t, Icon::Menu, 14.0, hue(INK)));
        }
    }
}
