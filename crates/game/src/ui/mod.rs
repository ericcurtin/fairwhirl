// SPDX-License-Identifier: Apache-2.0
//! The interface: theme, pointer, keyboard and controller navigation, screens.

mod course;
pub mod draw;
#[cfg(test)]
mod fits;
pub mod gallery;
mod hud;
pub mod kit;
mod menus;
mod players;
mod progress;
pub mod stage;

use crate::{
    app::{
        Act, Book, CREW, Colours, Hud, Mode, Monitor, Plan, Play, Profile, Round, Screen, Seat, SensorKind, Stage, Toast,
        ToastKind,
    },
    camera::Front,
    insets::Insets,
    play::{Game, input::Busy},
    quality::Tier,
    roster::Roster,
    store::{Folder, Line},
};
use bevy::{
    input::{
        keyboard::{Key, KeyboardInput},
        mouse::MouseWheel,
        touch::{TouchInput, TouchPhase},
    },
    prelude::{State, *},
    ui::*,
    window::PrimaryWindow,
};
use draw::Icon;
use fairwhirl_core::{
    bests::Size,
    names,
    round::{Putting, Tees},
    swing::Assist,
    units::Units,
};
use gallery::Gallery;
use kit::*;

/// What a press does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tap {
    Go(Screen),
    Back,
    Quit,
    Act(Act),
    /// Look at a golfer, then take them.
    Golfer(usize),
    Outfit(u8),
    Take,
    /// In or out of the next round.
    Seat(u64),
    /// Another golfer for this seat.
    Swap(usize),
    AddGuest,
    /// A new player, or a change to one we know.
    NewPlayer,
    Edit(u64),
    Letter(char),
    Erase,
    /// Another page of the keyboard on screen, or putting it away.
    Letters(u8),
    ShowKeys,
    Colour(u8),
    Favourite(usize),
    SaveName,
    BeGuest,
    /// Look at somebody's numbers.
    Look(u64),
    /// The other one to compare with.
    Versus(u64),
    PlayAs(u64),
    Delete(u64),
    ReallyDelete(u64),
    Restore(u64),
    Export(u64),
    Import(usize),
    /// The putting rule whose marks are shown.
    Board(i32),
    Tab(u8),
    Award(usize),
    Hole(usize),
    Length(i32),
    Mode(i32),
    Rule(i32),
    Fringe,
    Tees(i32),
    Start,
    Lesson,
    Again,
    /// Clear the numbers of each club, or keep them.
    Clubs(bool),
    Set(Opt, i32),
    Sensor(SensorKind),
    Fire,
    Port(u16),
    Spin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opt {
    Units,
    Hand,
    Assist,
    Quality,
    Window,
    Vsync,
    Handheld,
    Music,
    Effects,
    Ambience,
    Text,
    Calm,
    Colours,
    Rumble,
    Reach,
    Distance,
    Altitude,
    AirWind,
    AirWarm,
    AirHigh,
    AirDamp,
    Firm,
    Stimp,
    Lies,
    StandardDay,
    Lan,
    Goal(u8),
}

#[derive(Message, Clone, Copy, Debug)]
pub struct Tapped(pub Tap);

/// Choices on the menus that are not saved.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Desk {
    pub golfer: usize,
    pub tab: u8,
    pub award: usize,
    pub hole: usize,
    /// Index into [`LENGTHS`].
    pub length: usize,
    pub mode: Mode,
    /// Who plays the next round, in order.
    pub line: Vec<Seat>,
    /// The name being typed, its colour, and whose it is: none for somebody new.
    pub typed: String,
    pub colour: u8,
    pub edit: Option<u64>,
    pub wrong: Option<&'static str>,
    /// The keyboard on screen, and which page of it.
    pub keys: bool,
    pub letters: u8,
    /// Whose numbers are open, and who they are held against.
    pub look: Option<u64>,
    pub versus: Option<u64>,
    pub sure: Option<u64>,
    pub rule: u8,
    /// Exported players found on this device.
    pub files: Vec<std::path::PathBuf>,
    pub from: Screen,
}

impl Desk {
    /// Drops seats of people who are gone, and never leaves the line-up empty.
    fn tidy(&mut self, me: &Profile, crew: &Roster, last: &[u64]) {
        let there = |id: u64| crew.find(me, id).filter(|p| p.gone.is_none() && (p.guest || !p.name.is_empty()));
        if self.line.is_empty() && last.contains(&me.id) {
            self.line = last.iter().filter_map(|id| there(*id)).map(|p| Seat { who: p.id, golfer: p.golfer.clone() }).collect();
        }
        self.line.retain(|s| there(s.who).is_some());
        self.line.truncate(4);
        if self.line.is_empty() {
            self.line.push(Seat { who: me.id, golfer: me.golfer.clone() });
        }
    }
}

pub const LENGTHS: [(usize, &str); 4] = [(18, "18 holes"), (9, "9 holes"), (3, "3 holes"), (1, "1 hole")];

impl Default for Desk {
    fn default() -> Self {
        Self {
            golfer: 0,
            tab: 0,
            award: 0,
            hole: 0,
            length: 0,
            mode: Mode::Stroke,
            line: vec![],
            typed: String::new(),
            colour: 0,
            edit: None,
            wrong: None,
            keys: cfg!(any(target_os = "android", target_os = "ios")),
            letters: 0,
            look: None,
            versus: None,
            sure: None,
            rule: 0,
            files: vec![],
            from: Screen::Home,
        }
    }
}

/// What screens are drawn from.
pub struct Ctx<'a> {
    pub t: &'a Theme,
    pub book: &'a Book,
    pub me: &'a Profile,
    pub crew: &'a Roster,
    pub desk: &'a Desk,
    pub hud: &'a Hud,
    pub round: Option<&'a Round>,
    pub monitor: &'a Monitor,
    pub g: &'a Gallery,
}

#[derive(Component)]
struct Page;

/// Selection by keyboard or controller.
#[derive(Resource, Default)]
pub struct Focus {
    pub on: bool,
    pub tap: Option<Tap>,
    repeat: f32,
}

#[derive(Resource, Default)]
struct Finger {
    id: Option<u64>,
    at: Option<Vec2>,
    from: Vec2,
    held: Option<Entity>,
    dragged: bool,
    list: Option<Entity>,
}

/// How far each list was scrolled.
#[derive(Resource, Default)]
struct Places(std::collections::HashMap<&'static str, f32>);

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Tapped>()
            .add_message::<Play>()
            .init_resource::<Desk>()
            .init_resource::<Focus>()
            .init_resource::<Finger>()
            .init_resource::<Places>()
            .init_resource::<Busy>()
            .init_resource::<Gallery>()
            .insert_resource(ClearColor(hue(INK)))
            .add_plugins((stage::StagePlugin, hud::HudPlugin))
            .add_systems(Startup, theme)
            .add_systems(PreUpdate, (fit, point, crate::display::switch, typing, nav).chain().after(bevy::input::InputSystems))
            .add_systems(Update, (dropped, serve, gallery::stock, pages, enter, feel, toasts, players::blink).chain());
    }
}

/// The ground of the loading picture, as strong as asked for.
pub fn cover(a: f32) -> impl Bundle {
    let stop = |c| ColorStop::from(fade(c, a));
    let g = LinearGradient::new(LinearGradient::TO_BOTTOM, vec![stop(0x1B3A6B), stop(INK)]);
    (pinned(Node { width: percent(100), height: percent(100), ..default() }), BackgroundGradient(vec![Gradient::Linear(g)]))
}

fn theme(mut commands: Commands, server: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    use Icon::*;
    let all = [
        Flag, Play, Left, Right, Up, Down, Menu, Close, Check, Gear, Person, Trophy, Chart, Radar, Eye, Grid, Bulb, Star, Flame,
        Snow, Lock, Arrow, Replay, Wood, Iron, Wedge, Putter, Hybrid, Lesson, Bolt, Target, Drop, Swap, Minus, Plus, Home, Ruler,
        Swing, Clock, Bell, Heart,
    ];
    let font = |n: &str| server.load(format!("fonts/Aileron-{n}.otf"));
    // Drawn side by side, because the window stays empty until they are done.
    let mut marks = gallery::spread(all.len() + 4, |i| match i {
        0 => draw::emblem(512),
        1 => draw::spin_ball(),
        2 => draw::dial(),
        3 => draw::needle(),
        i => draw::icon(all[i - 4]),
    })
    .into_iter()
    .map(|i| images.add(i));
    let [emblem, ball, dial, needle] = std::array::from_fn(|_| marks.next().unwrap_or_default());
    commands.insert_resource(Theme {
        fonts: ["Regular", "SemiBold", "Bold", "Heavy", "BlackItalic"].map(font),
        icons: all.into_iter().zip(marks).collect(),
        emblem,
        dial,
        needle,
        ball,
        size: Vec2::new(1280.0, 800.0),
        unit: 1.0,
        small: false,
        rim: default(),
        edge: 24.0,
        text: 1.0,
        calm: false,
        safe: false,
    });
}

/// Keeps the interface the same size to the eye on every screen.
fn fit(
    mut t: ResMut<Theme>,
    mut scale: ResMut<UiScale>,
    eye: Query<&Camera, With<Front>>,
    profile: Res<Profile>,
    insets: Res<Insets>,
) {
    let Some(c) = eye.single().ok() else { return };
    let (Some(full), Some(dense)) = (c.logical_target_size(), c.target_scaling_factor()) else { return };
    let rim = insets.scaled(1.0 / dense);
    let size = rim.inside(full);
    let small = size.y < 560.0;
    let unit =
        if small { (size.x / 1000.0).min(size.y / 470.0).max(0.55) } else { (size.x / 1280.0).min(size.y / 780.0).max(0.62) };
    let s = &profile.settings;
    let new = (size / unit, unit, rim.scaled(1.0 / unit), small, s.text.clamp(0.8, 1.6), s.calm, s.colours == Colours::Safe);
    if (t.size, t.unit, t.rim, t.small, t.text, t.calm, t.safe) != new {
        (t.size, t.unit, t.rim, t.small, t.text, t.calm, t.safe) = new;
        scale.0 = unit;
    }
}

type Spots<'w, 's, C> = Query<
    'w,
    's,
    (
        Entity,
        &'static C,
        &'static ComputedNode,
        &'static UiGlobalTransform,
        &'static ComputedStackIndex,
        &'static InheritedVisibility,
        Option<&'static CalculatedClip>,
    ),
>;

fn hit(at: Vec2, n: &ComputedNode, g: &UiGlobalTransform, seen: &InheritedVisibility, clip: Option<&CalculatedClip>) -> bool {
    seen.get() && n.contains_point(*g, at) && clip.is_none_or(|c| c.contains_point(at))
}

/// Mouse and touch.
fn point(
    window: Query<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut touched: MessageReader<TouchInput>,
    mut wheel: MessageReader<MouseWheel>,
    presses: Spots<Press>,
    solids: Spots<Solid>,
    mut lists: Query<(Entity, &Scroll, &ComputedNode, &UiGlobalTransform, &InheritedVisibility, &mut ScrollPosition)>,
    mut f: ResMut<Finger>,
    mut focus: ResMut<Focus>,
    mut busy: ResMut<Busy>,
    mut out: MessageWriter<Tapped>,
    mut acts: MessageWriter<Act>,
    mut places: ResMut<Places>,
    t: Res<Theme>,
) {
    let Ok(w) = window.single() else { return };
    let (mut pressed, mut released) = (false, false);
    let mut at = f.at;
    for e in touched.read() {
        let p = e.position * w.scale_factor();
        match e.phase {
            TouchPhase::Started if f.id.is_none() => {
                f.id = Some(e.id);
                (at, pressed) = (Some(p), true);
            }
            TouchPhase::Moved if f.id == Some(e.id) => at = Some(p),
            TouchPhase::Ended | TouchPhase::Canceled if f.id == Some(e.id) => {
                (at, released) = (Some(p), true);
                f.id = None;
            }
            _ => {}
        }
    }
    let touching = f.id.is_some() || released;
    if !touching {
        at = w.physical_cursor_position();
        pressed = mouse.just_pressed(MouseButton::Left);
        released = mouse.just_released(MouseButton::Left);
    }
    if at != f.at && at.is_some() && !touching {
        focus.on = false;
    }
    let moved = at.zip(f.at).map_or(Vec2::ZERO, |(a, b)| a - b);
    f.at = at;
    let Some(p) = at else {
        busy.0 = false;
        return;
    };
    let best = presses
        .iter()
        .filter(|(_, _, n, g, _, seen, clip)| hit(p, n, g, seen, *clip))
        .max_by_key(|x| x.4.0)
        .map(|x| (x.0, x.1.tap, x.2, x.3));
    let top = solids.iter().filter(|(_, _, n, g, _, seen, clip)| hit(p, n, g, seen, *clip)).map(|x| x.4.0).max();
    let list = lists.iter().find(|(_, _, n, g, seen, _)| hit(p, n, g, seen, None)).map(|l| l.0);
    busy.0 = best.is_some() || top.is_some() || f.held.is_some();
    if pressed {
        focus.on = false;
        f.from = p;
        f.dragged = false;
        f.held = best.as_ref().map(|b| b.0);
        f.list = list;
    }
    if f.from.distance(p) > 12.0 * w.scale_factor() && (touching || mouse.pressed(MouseButton::Left)) {
        f.dragged = true;
    }
    // The ball pad follows the finger.
    if let Some(h) = f.held
        && let Ok((_, press, n, g, ..)) = presses.get(h)
        && press.tap == Tap::Spin
        && (touching || mouse.pressed(MouseButton::Left))
        && let Some(q) = n.normalize_point(*g, p)
    {
        let q = (q * 2.35).clamp_length_max(1.0);
        let snap = |v: f32| if v.abs() < 0.12 { 0.0 } else { (v * 20.0).round() as f64 / 20.0 };
        acts.write(Act::Shape(snap(q.x), snap(-q.y)));
        f.dragged = false;
    }
    let mut roll = 0.0;
    for e in wheel.read() {
        roll -= e.y * if e.unit == bevy::input::mouse::MouseScrollUnit::Line { 60.0 } else { 1.0 };
    }
    let target = if f.dragged && f.list.is_some() {
        roll = -moved.y / (w.scale_factor() * t.unit);
        f.list
    } else {
        list
    };
    if roll != 0.0
        && let Some((_, name, n, _, _, mut s)) = target.and_then(|l| lists.get_mut(l).ok())
    {
        let most = ((n.content_size.y - n.size.y) * n.inverse_scale_factor).max(0.0);
        s.y = (s.y + roll).clamp(0.0, most);
        places.0.insert(name.0, s.y);
    }
    if released {
        if let (Some(h), Some(b)) = (f.held, &best)
            && h == b.0
            && !(f.dragged && f.list.is_some())
            && b.1 != Tap::Spin
        {
            out.write(Tapped(b.1));
        }
        (f.held, f.list, f.dragged) = (None, None, false);
    }
}

/// Keyboard and controller. During play the arrows belong to the aim.
fn nav(
    screen: Res<State<Screen>>,
    hud: Res<Hud>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    time: Res<Time<Real>>,
    spots: Spots<Press>,
    first: Query<&Press, With<Begin>>,
    mut lists: Query<(&Scroll, &ComputedNode, &UiGlobalTransform, &mut ScrollPosition)>,
    mut places: ResMut<Places>,
    mut focus: ResMut<Focus>,
    mut busy: ResMut<Busy>,
    mut out: MessageWriter<Tapped>,
) {
    // Letters belong to the name while one is typed.
    let name = *screen.get() == Screen::Name;
    let menu = *screen.get() != Screen::Play || hud.paused || hud.stage == Stage::HoleOver;
    busy.1 = menu && *screen.get() == Screen::Play;
    if !menu {
        focus.on = false;
        return;
    }
    let pad = |b| pads.iter().any(|p| p.just_pressed(b));
    if keys.just_pressed(KeyCode::Escape) || pad(GamepadButton::East) {
        if *screen.get() != Screen::Play {
            out.write(Tapped(Tap::Back));
        } else if hud.paused {
            out.write(Tapped(Tap::Act(Act::Resume)));
        }
        return;
    }
    let stick = pads.iter().map(|p| p.left_stick()).fold(Vec2::ZERO, |a, b| if b.length() > a.length() { b } else { a });
    let down = |k: &[KeyCode], b| {
        keys.any_pressed(k.iter().copied().take(if name { 1 } else { 2 })) || pads.iter().any(|p| p.pressed(b))
    };
    let mut d = Vec2::ZERO;
    if down(&[KeyCode::ArrowLeft, KeyCode::KeyA], GamepadButton::DPadLeft) || stick.x < -0.6 {
        d.x = -1.0;
    } else if down(&[KeyCode::ArrowRight, KeyCode::KeyD], GamepadButton::DPadRight) || stick.x > 0.6 {
        d.x = 1.0;
    } else if down(&[KeyCode::ArrowUp, KeyCode::KeyW], GamepadButton::DPadUp) || stick.y > 0.6 {
        d.y = -1.0;
    } else if down(&[KeyCode::ArrowDown, KeyCode::KeyS], GamepadButton::DPadDown) || stick.y < -0.6 {
        d.y = 1.0;
    }
    let seen: Vec<_> = spots.iter().filter(|x| x.5.get() && x.2.size.x > 1.0 && x.1.tap != Tap::Spin).collect();
    let start = || {
        first.iter().next().map(|p| p.tap).or_else(|| {
            seen.iter()
                .filter(|x| x.1.tap != Tap::Quit)
                .min_by(|a, b| (a.3.translation.y).total_cmp(&b.3.translation.y))
                .map(|x| x.1.tap)
        })
    };
    let space = !name && keys.just_pressed(KeyCode::Space);
    if space || keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) || pad(GamepadButton::South) {
        let found = focus.tap.filter(|t| focus.on && seen.iter().any(|x| x.1.tap == *t)).or_else(start);
        if let Some(t) = found {
            focus.tap = Some(t);
            out.write(Tapped(t));
        }
        return;
    }
    if d == Vec2::ZERO {
        focus.repeat = 0.0;
        return;
    }
    let fresh = focus.repeat == 0.0;
    focus.repeat += time.delta_secs();
    if !fresh && focus.repeat < 0.42 {
        return;
    }
    if !fresh {
        focus.repeat = 0.30;
    } else {
        focus.repeat = 1e-3;
    }
    let now = seen.iter().find(|x| Some(x.1.tap) == focus.tap);
    let Some(now) = now.filter(|_| focus.on) else {
        focus.on = true;
        focus.tap = now.map(|x| x.1.tap).or_else(start);
        return;
    };
    let (c, half) = (now.3.translation, now.2.size * 0.5);
    let next = seen
        .iter()
        .filter(|x| x.0 != now.0)
        .filter_map(|x| {
            let (v, h) = (x.3.translation - c, x.2.size * 0.5);
            let ahead = v.dot(d);
            // Distance between edges, so wide buttons are neighbours too.
            let side = d.perp().abs();
            let off = (v.dot(side).abs() - (half + h).dot(side)).max(0.0) + v.dot(side).abs() * 0.12;
            (ahead > 4.0 && v.dot(d) > (half.dot(d.abs()) - 6.0) * 0.6).then_some((x, ahead + off * 2.6))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((x, _)) = next {
        focus.tap = Some(x.1.tap);
        // Bring it into view.
        for (name, n, g, mut s) in &mut lists {
            let (mid, half) = (g.translation.y, n.size.y * 0.5);
            let (lo, hi) = (x.3.translation.y - x.2.size.y * 0.5, x.3.translation.y + x.2.size.y * 0.5);
            let inside = (x.3.translation.x - g.translation.x).abs() < n.size.x * 0.5;
            if !inside {
                continue;
            }
            let by = if lo < mid - half + 14.0 {
                lo - (mid - half) - 24.0
            } else if hi > mid + half - 14.0 {
                hi - (mid + half) + 24.0
            } else {
                0.0
            };
            let most = ((n.content_size.y - n.size.y) * n.inverse_scale_factor).max(0.0);
            s.y = (s.y + by * n.inverse_scale_factor).clamp(0.0, most);
            places.0.insert(name.0, s.y);
        }
    }
}

/// Typing a name: any keyboard, and whatever a system input method puts together.
fn typing(
    screen: Res<State<Screen>>,
    mut keys: MessageReader<KeyboardInput>,
    mut words: MessageReader<Ime>,
    mut window: Query<&mut Window, With<PrimaryWindow>>,
    held: Res<ButtonInput<KeyCode>>,
    mut desk: ResMut<Desk>,
    mut focus: ResMut<Focus>,
) {
    let on = *screen.get() == Screen::Name;
    if let Ok(mut w) = window.single_mut()
        && w.ime_enabled != on
    {
        w.ime_enabled = on;
    }
    if !on {
        keys.clear();
        words.clear();
        return;
    }
    let mut new = desk.typed.clone();
    for w in words.read() {
        if let Ime::Commit { value, .. } = w {
            new.push_str(value);
        }
    }
    let command = held.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::SuperLeft, KeyCode::SuperRight]);
    for k in keys.read().filter(|k| k.state.is_pressed()) {
        match (&k.logical_key, &k.text) {
            (Key::Backspace, _) => names::erase(&mut new),
            (Key::Enter | Key::Tab | Key::Escape, _) => {}
            (_, Some(t)) if !command => new.push_str(t),
            _ => {}
        }
    }
    let new = names::typed(&new);
    if new != desk.typed {
        (desk.typed, desk.wrong) = (new, None);
        // Enter now keeps the name instead of pressing what was chosen before.
        focus.on = false;
    }
}

/// A player's file dropped on the window.
fn dropped(
    mut drops: MessageReader<FileDragAndDrop>,
    me: Res<Profile>,
    mut crew: ResMut<Roster>,
    mut toasts: MessageWriter<Toast>,
) {
    for d in drops.read() {
        if let FileDragAndDrop::DroppedFile { path_buf, .. } = d {
            let (title, text) = match crew.import(&me, path_buf) {
                Ok(n) => (n, "Everything came along.".to_string()),
                Err(e) => ("Not added".into(), e.into()),
            };
            toasts.write(Toast { kind: ToastKind::Note, title, text });
        }
    }
}

/// Buttons answer to the pointer and show the selection.
fn feel(
    mut presses: Query<(
        Entity,
        &Press,
        &mut UiTransform,
        &mut Outline,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
        Option<&CalculatedClip>,
    )>,
    f: Res<Finger>,
    focus: Res<Focus>,
    t: Res<Theme>,
    time: Res<Time<Real>>,
) {
    let k = 1.0 - (-time.delta_secs() * 22.0).exp();
    for (e, press, mut tr, mut line, n, g, seen, clip) in &mut presses {
        let over = f.at.is_some_and(|p| hit(p, n, g, seen, clip));
        let chosen = focus.on && focus.tap == Some(press.tap);
        let want = match (f.held == Some(e) && over, over || chosen) {
            _ if t.calm || press.tap == Tap::Spin => 1.0,
            (true, _) => 0.96,
            (_, true) => press.grow,
            _ => 1.0,
        };
        let s = tr.scale.x + (want - tr.scale.x) * k;
        if (s - tr.scale.x).abs() > 1e-4 {
            tr.scale = Vec2::splat(s);
        }
        let w = if chosen { px(4) } else { px(0) };
        if line.width != w {
            line.width = w;
        }
    }
}

/// Seconds a slide has been going after a frame of `dt`. It follows real time, and on a
/// machine that cannot show it smoothly it is over at once.
fn glide(now: f32, dt: f32, whole: f32) -> f32 {
    if dt > 0.05 { (now + dt).max(whole) } else { now + dt }
}

fn enter(
    mut commands: Commands,
    mut list: Query<(Entity, &Enter, &mut UiTransform)>,
    t: Res<Theme>,
    time: Res<Time<Real>>,
    mut clock: Local<std::collections::HashMap<Entity, f32>>,
) {
    clock.retain(|e, _| list.contains(*e));
    for (e, from, mut tr) in &mut list {
        let fresh = !clock.contains_key(&e);
        let c = clock.entry(e).or_insert(-from.1);
        // Nothing moves before its first frame.
        *c = if fresh { *c } else { glide(*c, time.delta_secs(), 0.34) };
        let k = if t.calm { 1.0 } else { (*c / 0.34).clamp(0.0, 1.0) };
        let left = (1.0 - k).powi(3);
        tr.translation = Val2::px(from.0.x * left, from.0.y * left);
        if k >= 1.0 {
            commands.entity(e).try_remove::<Enter>();
        }
    }
}

/// Builds the current screen again whenever something it shows has changed.
fn pages(
    mut commands: Commands,
    screen: Res<State<Screen>>,
    (t, book, me, crew, desk): (Res<Theme>, Res<Book>, Res<Profile>, Res<Roster>, Res<Desk>),
    (hud, monitor, g): (Res<Hud>, Res<Monitor>, Res<Gallery>),
    round: Option<Res<Round>>,
    old: Query<Entity, With<Page>>,
    places: Res<Places>,
    mut last: Local<(Option<Screen>, bool)>,
) {
    let s = *screen.get();
    let paused = s == Screen::Play && hud.paused;
    let news = last.0 != Some(s) || last.1 != paused;
    let live = matches!(s, Screen::Sensor) && monitor.is_changed();
    let round_new = paused && round.as_ref().is_some_and(|r| r.is_changed());
    if !(news
        || t.is_changed()
        || me.is_changed()
        || crew.is_changed()
        || desk.is_changed()
        || g.is_changed()
        || live
        || round_new)
    {
        return;
    }
    if s == Screen::Play && !paused && !news {
        return;
    }
    *last = (Some(s), paused);
    for e in &old {
        commands.entity(e).despawn();
    }
    let c = Ctx {
        t: &t,
        book: &book,
        me: &me,
        crew: &crew,
        desk: &desk,
        hud: &hud,
        round: round.as_deref(),
        monitor: &monitor,
        g: &g,
    };
    let build: fn(&mut Kids, &Ctx) = match s {
        Screen::Loading => menus::loading,
        Screen::Title => menus::title,
        Screen::Home => menus::home,
        Screen::Golfers => menus::golfers,
        Screen::Who => players::who,
        Screen::Name => players::name,
        Screen::Players => players::players,
        Screen::Courses => course::courses,
        Screen::Results => course::results,
        Screen::Progress => progress::progress,
        Screen::Settings => menus::settings,
        Screen::Sensor => menus::sensor,
        Screen::Play if paused => course::pause,
        Screen::Play => return,
    };
    let page = commands.spawn((Page, GlobalZIndex(10), t.area())).with_children(|p| build(p, &c)).id();
    let kept: std::collections::HashMap<&'static str, f32> = if news { default() } else { places.0.clone() };
    commands.queue(move |w: &mut World| {
        // Lists stay where they were; panels only slide in on a new screen.
        let mut todo = vec![page];
        while let Some(e) = todo.pop() {
            if let Some(c) = w.get::<Children>(e) {
                todo.extend(c.iter());
            }
            if let Some(y) = w.get::<Scroll>(e).and_then(|s| kept.get(s.0)).copied() {
                w.entity_mut(e).insert(ScrollPosition(Vec2::new(0.0, y)));
            }
            if !news {
                w.entity_mut(e).remove::<Enter>();
            }
        }
    });
}

fn step<T: Copy + PartialEq>(all: &[T], now: T, by: i32) -> T {
    let i = all.iter().position(|x| *x == now).unwrap_or(0) as i32;
    all[(i + by).rem_euclid(all.len() as i32) as usize]
}

/// Does what was pressed.
fn serve(
    mut commands: Commands,
    mut taps: MessageReader<Tapped>,
    screen: Res<State<Screen>>,
    mut next: ResMut<NextState<Screen>>,
    mut desk: ResMut<Desk>,
    (mut me, mut crew, mut line, folder): (ResMut<Profile>, ResMut<Roster>, ResMut<Line>, Res<Folder>),
    book: Res<Book>,
    round: Option<Res<Round>>,
    monitor: Res<Monitor>,
    mut toasts: MessageWriter<Toast>,
    mut acts: MessageWriter<Act>,
    mut sounds: MessageWriter<Play>,
    mut exit: MessageWriter<AppExit>,
    mut fire: MessageWriter<crate::sensor::Fire>,
    mut focus: ResMut<Focus>,
) {
    for Tapped(tap) in taps.read().copied() {
        let mut go = |s: Screen, focus: &mut Focus| {
            next.set(s);
            focus.tap = None;
        };
        let home = |id: &str| book.golfers.iter().position(|g| g.id == id).unwrap_or(0);
        let mut sound = "ui_select";
        match tap {
            Tap::Go(s) => {
                // Nobody plays without a name, or as a guest.
                let s = if s == Screen::Home && me.name.is_empty() {
                    (desk.edit, desk.typed, desk.wrong) = (Some(me.id), String::new(), None);
                    (desk.colour, desk.golfer) = (me.colour, home(&me.golfer));
                    Screen::Name
                } else {
                    s
                };
                if s == Screen::Golfers {
                    desk.golfer = home(&me.golfer);
                }
                if matches!(s, Screen::Who | Screen::Courses) {
                    desk.tidy(&me, &crew, &line.0);
                }
                if s == Screen::Players {
                    (desk.look, desk.versus, desk.sure, desk.tab) = (None, None, None, 0);
                    desk.files = crate::roster::exports(&crate::roster::folders(folder.0.as_deref()));
                }
                if matches!(s, Screen::Progress | Screen::Settings) {
                    desk.tab = 0;
                }
                desk.from = *screen.get();
                go(s, &mut focus);
            }
            Tap::Back => {
                sound = "ui_back";
                match *screen.get() {
                    Screen::Home => go(Screen::Title, &mut focus),
                    Screen::Title | Screen::Loading | Screen::Play => {}
                    Screen::Courses => go(Screen::Who, &mut focus),
                    Screen::Name if me.name.is_empty() => go(Screen::Title, &mut focus),
                    Screen::Name => go(desk.from, &mut focus),
                    Screen::Players if desk.look.is_some() => (desk.look, desk.versus, desk.sure) = (None, None, None),
                    _ => go(Screen::Home, &mut focus),
                }
            }
            Tap::Quit => _ = exit.write(AppExit::Success),
            Tap::Act(a) => _ = acts.write(a),
            Tap::Golfer(i) => {
                sound = "ui_move";
                desk.golfer = i.min(book.golfers.len() - 1);
            }
            Tap::Outfit(i) => {
                sound = "ui_move";
                me.settings.outfits.insert(book.golfers[desk.golfer].id.clone(), i);
            }
            Tap::Take => {
                me.golfer = book.golfers[desk.golfer].id.clone();
                let (id, golfer) = (me.id, me.golfer.clone());
                if let Some(s) = desk.line.iter_mut().find(|s| s.who == id) {
                    s.golfer = golfer;
                }
                sound = "ui_go";
                go(Screen::Home, &mut focus);
            }
            Tap::Seat(id) => {
                sound = "ui_move";
                if let Some(i) = desk.line.iter().position(|s| s.who == id) {
                    if desk.line.len() > 1 {
                        desk.line.remove(i);
                    }
                } else if let Some(p) = crew.find(&me, id) {
                    let seat = Seat { who: id, golfer: p.golfer.clone() };
                    if desk.line.len() < 4 {
                        desk.line.push(seat);
                    }
                }
            }
            Tap::Swap(i) => {
                sound = "ui_move";
                if let Some(s) = desk.line.get_mut(i) {
                    s.golfer = book.golfers[(home(&s.golfer) + 1) % book.golfers.len()].id.clone();
                }
            }
            Tap::AddGuest => {
                if desk.line.len() < 4 {
                    // One who is not playing may as well be this one.
                    let idle = crew.others.iter().find(|p| p.guest && !desk.line.iter().any(|s| s.who == p.id)).map(|p| p.id);
                    let golfer = book.golfers[desk.line.len() % book.golfers.len()].id.clone();
                    let who = idle.unwrap_or_else(|| crew.guest(&me, &golfer));
                    desk.line.push(Seat { who, golfer });
                }
            }
            Tap::NewPlayer => {
                let n = crew.list(&me).len();
                (desk.edit, desk.typed, desk.wrong) = (None, String::new(), None);
                (desk.colour, desk.golfer) = ((n % CREW.len()) as u8, n % book.golfers.len());
                desk.from = *screen.get();
                go(Screen::Name, &mut focus);
            }
            Tap::Edit(id) => {
                if let Some(p) = crew.find(&me, id) {
                    (desk.edit, desk.typed, desk.wrong) = (Some(id), p.name.clone(), None);
                    (desk.colour, desk.golfer) = (p.colour, home(&p.golfer));
                    desk.from = *screen.get();
                    go(Screen::Name, &mut focus);
                }
            }
            Tap::Letter(c) => {
                sound = "ui_move";
                let new = names::typed(&format!("{}{c}", desk.typed));
                (desk.typed, desk.wrong) = (new, None);
                // Capitals for the first letter of a word only.
                if desk.letters < 2 {
                    desk.letters = (c != ' ') as u8;
                }
            }
            Tap::Erase => {
                sound = "ui_move";
                names::erase(&mut desk.typed);
                desk.wrong = None;
                if desk.typed.is_empty() && desk.letters == 1 {
                    desk.letters = 0;
                }
            }
            Tap::Letters(i) => desk.letters = i,
            Tap::ShowKeys => {
                desk.keys = !desk.keys;
                desk.letters = !desk.typed.is_empty() as u8;
            }
            Tap::Colour(i) => {
                sound = "ui_move";
                desk.colour = i;
            }
            Tap::Favourite(i) => {
                sound = "ui_move";
                desk.golfer = i.min(book.golfers.len() - 1);
            }
            Tap::SaveName => {
                let own = desk.edit.unwrap_or(0);
                match names::check(&desk.typed, crew.names(&me, own)) {
                    Err(e) => {
                        sound = "ui_back";
                        desk.wrong = Some(e.text());
                    }
                    Ok(name) => {
                        sound = "ui_go";
                        let golfer = book.golfers[desk.golfer].id.clone();
                        let first = me.name.is_empty();
                        if desk.edit.is_none() {
                            let mut p = Profile { name, colour: desk.colour, golfer: golfer.clone(), taught: true, ..default() };
                            p.settings.own(&me.settings);
                            p.settings.left_handed = false;
                            let who = crew.add(&me, p);
                            if desk.from == Screen::Who && desk.line.len() < 4 {
                                desk.line.push(Seat { who, golfer });
                            }
                        } else if let Some(p) = crew.edit(&mut me, own) {
                            (p.name, p.colour, p.golfer) = (name, desk.colour, golfer.clone());
                            if let Some(s) = desk.line.iter_mut().find(|s| s.who == own) {
                                s.golfer = golfer;
                            }
                        }
                        let back = if first || desk.from == Screen::Name { Screen::Home } else { desk.from };
                        go(back, &mut focus);
                    }
                }
            }
            Tap::BeGuest => {
                // The seat of the one without a name, for this sitting only.
                sound = "ui_go";
                let golfer = book.golfers[desk.golfer].id.clone();
                let who = crew.guest(&me, &golfer);
                crew.turn_to(&mut me, who);
                desk.line.clear();
                go(Screen::Home, &mut focus);
            }
            Tap::Look(id) => {
                sound = "ui_move";
                (desk.look, desk.versus, desk.sure) = (Some(id), None, None);
                focus.tap = None;
            }
            Tap::Versus(id) => {
                sound = "ui_move";
                desk.versus = (desk.versus != Some(id)).then_some(id);
            }
            Tap::PlayAs(id) => {
                sound = "ui_go";
                if crew.turn_to(&mut me, id) {
                    desk.line.clear();
                }
                go(Screen::Home, &mut focus);
            }
            Tap::Delete(id) => desk.sure = if desk.sure == Some(id) { None } else { Some(id) },
            Tap::ReallyDelete(id) => {
                sound = "ui_back";
                crew.delete(&mut me, id, crate::app::today());
                desk.line.retain(|s| s.who != id);
                (desk.look, desk.versus, desk.sure) = (None, None, None);
                focus.tap = None;
            }
            Tap::Restore(id) => crew.restore(&mut me, id),
            Tap::Export(id) => {
                if let Some(p) = crew.find(&me, id) {
                    let dirs = crate::roster::folders(folder.0.as_deref());
                    let done = dirs.iter().find_map(|d| crate::roster::export(d, p).ok());
                    let text = done.map_or("No folder could be written to.".into(), |f| format!("Saved as {}", f.display()));
                    toasts.write(Toast { kind: ToastKind::Note, title: p.called().into(), text });
                }
            }
            Tap::Board(by) => {
                let all = me
                    .progress
                    .bests
                    .screen
                    .pars
                    .len()
                    .max(me.progress.bests.sensor.pars.len())
                    .max(crew.others.iter().map(|p| p.progress.bests.screen.pars.len()).max().unwrap_or(0))
                    .max(1);
                desk.rule = (desk.rule as i32 + by).rem_euclid(all as i32) as u8;
            }
            Tap::Import(i) => {
                if let Some(f) = desk.files.get(i) {
                    let (title, text) = match crew.import(&me, f) {
                        Ok(n) => (n, "Everything came along.".to_string()),
                        Err(e) => ("Not added".into(), e.into()),
                    };
                    toasts.write(Toast { kind: ToastKind::Note, title, text });
                }
            }
            Tap::Tab(i) => {
                sound = "ui_move";
                desk.tab = i;
            }
            Tap::Award(i) => {
                sound = "ui_move";
                desk.award = i;
            }
            Tap::Hole(i) => {
                sound = "ui_move";
                desk.hole = i;
            }
            Tap::Length(by) => {
                desk.length = (desk.length as i32 + by).rem_euclid(LENGTHS.len() as i32) as usize;
                desk.hole = if desk.length == 0 { 0 } else { desk.hole };
            }
            Tap::Mode(by) => desk.mode = step(&[Mode::Stroke, Mode::Practice], desk.mode, by),
            Tap::Rule(by) => {
                let real = monitor.kind != SensorKind::Off || me.settings.sensor != SensorKind::Off;
                let all: Vec<Putting> = Putting::CHOICES.into_iter().filter(|p| real || *p != Putting::Real).collect();
                let mut rule = round.as_ref().filter(|_| *screen.get() == Screen::Play).map_or(me.settings.rule, |r| r.rule);
                rule.putting = step(&all, rule.putting, by);
                rule.tees = me.settings.rule.tees;
                me.settings.rule = rule;
                if *screen.get() == Screen::Play {
                    acts.write(Act::Rule(rule));
                }
            }
            Tap::Tees(by) => me.settings.rule.tees = step(&Tees::ALL, me.settings.rule.tees, by),
            Tap::Fringe => {
                let mut rule = round.as_ref().filter(|_| *screen.get() == Screen::Play).map_or(me.settings.rule, |r| r.rule);
                rule.fringe = !rule.fringe;
                rule.tees = me.settings.rule.tees;
                me.settings.rule = rule;
                if *screen.get() == Screen::Play {
                    acts.write(Act::Rule(rule));
                }
            }
            Tap::Start => {
                sound = "ui_go";
                let (n, _) = LENGTHS[desk.length];
                let practice = desk.mode == Mode::Practice;
                desk.tidy(&me, &crew, &line.0);
                let mut players = desk.line.clone();
                line.0 = players.iter().map(|s| s.who).collect();
                if practice {
                    players.truncate(1);
                }
                commands.insert_resource(Plan {
                    course: 0,
                    first: desk.hole,
                    holes: if practice { 1 } else { n },
                    mode: desk.mode,
                    players,
                    seed: me.rounds.wrapping_mul(7919) ^ crate::app::today() as u64,
                });
                go(Screen::Play, &mut focus);
            }
            Tap::Lesson => {
                sound = "ui_go";
                commands.insert_resource(Plan {
                    course: 0,
                    first: 0,
                    holes: 1,
                    mode: Mode::Lesson,
                    players: vec![Seat { who: me.id, golfer: me.golfer.clone() }],
                    seed: 3,
                });
                go(Screen::Play, &mut focus);
            }
            Tap::Again => {
                sound = "ui_go";
                if let Some(r) = &round {
                    commands.insert_resource(Plan { seed: me.rounds.wrapping_mul(7919) ^ 0x51, ..r.plan.clone() });
                    go(Screen::Play, &mut focus);
                }
            }
            Tap::Set(o, by) => {
                sound = "ui_toggle";
                set(&mut me, o, by);
            }
            Tap::Sensor(k) => {
                let was = me.settings.sensor;
                me.settings.sensor = k;
                // With a real club the default is no putting; back on screen it is putting.
                if k != SensorKind::Off && was == SensorKind::Off {
                    me.settings.rule.putting = Putting::None;
                } else if k == SensorKind::Off && me.settings.rule.putting == Putting::Real {
                    me.settings.rule.putting = Putting::OnScreen;
                }
            }
            Tap::Fire => _ = fire.write(default()),
            Tap::Port(p) => me.settings.port = p,
            Tap::Clubs(clear) => {
                if clear {
                    me.progress.clear_clubs();
                } else {
                    me.progress.trust_clubs();
                }
            }
            Tap::Spin => {}
        }
        sounds.write(Play(sound));
    }
}

fn set(me: &mut Profile, o: Opt, by: i32) {
    let s = &mut me.settings;
    let share = |v: f32| ((v * 10.0).round() + by as f32).clamp(0.0, 10.0) / 10.0;
    match o {
        Opt::Units => s.units = step(&[Units::Yards, Units::Metres], s.units, by),
        Opt::Hand => s.left_handed = !s.left_handed,
        Opt::Assist => s.assist = step(&[Assist::Relaxed, Assist::Standard, Assist::Expert], s.assist, by),
        Opt::Quality => {
            let all = [None, Some(Tier::Lowest), Some(Tier::Low), Some(Tier::Medium), Some(Tier::High), Some(Tier::Ultra)];
            s.quality = step(&all, s.quality, by);
        }
        Opt::Window => s.windowed = !s.windowed,
        Opt::Vsync => s.vsync = !s.vsync,
        Opt::Handheld => s.handheld = !s.handheld,
        Opt::Music => s.music = share(s.music),
        Opt::Effects => s.effects = share(s.effects),
        Opt::Ambience => s.ambience = share(s.ambience),
        Opt::Text => s.text = ((s.text * 10.0).round() + by as f32).clamp(8.0, 16.0) / 10.0,
        Opt::Calm => s.calm = !s.calm,
        Opt::Colours => s.colours = step(&[Colours::Usual, Colours::Safe], s.colours, by),
        Opt::Rumble => s.rumble = !s.rumble,
        Opt::Reach => s.reach = ((s.reach * 50.0).round() + by as f32).clamp(8.0, 30.0) / 50.0,
        Opt::Distance => {
            let v = s.tee_distance.map_or(if by > 0 { 1.7 } else { 0.0 }, |d| d + by as f64 * 0.1);
            s.tee_distance = (v > 1.55).then(|| (v.min(2.6) * 10.0).round() / 10.0);
        }
        Opt::AirWind => {
            // As on the course, then calm, then 1 m/s at a time.
            let v = s.conditions.wind.map_or(-1, |v| v.round() as i32) + by;
            s.conditions.wind = (v >= 0).then(|| v.min(14) as f64);
        }
        Opt::AirWarm => s.conditions.celsius = (s.conditions.celsius + by as f64 * 2.0).clamp(-6.0, 44.0),
        Opt::AirHigh => s.conditions.altitude = (s.conditions.altitude + by as f64 * 100.0).clamp(0.0, 3000.0),
        Opt::AirDamp => s.conditions.humidity = ((s.conditions.humidity * 10.0).round() + by as f64).clamp(0.0, 10.0) / 10.0,
        Opt::Firm => s.conditions.firm = ((s.conditions.firm * 4.0).round() + by as f64).clamp(0.0, 4.0) / 4.0,
        Opt::Stimp => s.conditions.stimp = (s.conditions.stimp + by as f64 * 0.5).clamp(7.0, 14.0),
        Opt::Lies => {
            let i = fairwhirl_core::ground::Lies::ALL.iter().position(|l| *l == s.conditions.lies).unwrap_or(0) as i32;
            s.conditions.lies = fairwhirl_core::ground::Lies::ALL[(i + by).rem_euclid(3) as usize];
        }
        Opt::StandardDay => s.conditions = default(),
        Opt::Altitude => s.altitude = (s.altitude + by as f64 * 100.0).clamp(0.0, 3000.0),
        Opt::Lan => s.lan = !s.lan,
        Opt::Goal(i) => {
            let g = &mut me.progress.goals;
            let v = |now: u32, unit: u32, lo: u32, hi: u32| (now as i32 + by * unit as i32).clamp(lo as i32, hi as i32) as u32;
            match i {
                0 => g.swings = v(g.swings, 5, 10, 200),
                1 => g.good = v(g.good, 2, 4, 100),
                _ => g.minutes = v(g.minutes, 5, 5, 120),
            }
        }
    }
}

#[derive(Component)]
struct Note(f32);
#[derive(Component)]
struct Notes;

/// Bronze, silver and gold won with one shot are one notice, for the best of them.
fn add_toast(queue: &mut Vec<Toast>, n: Toast) {
    match queue.iter_mut().find(|q| n.kind == ToastKind::Award && q.kind == n.kind && q.title == n.title) {
        Some(q) => *q = n,
        None => queue.push(n),
    }
}

/// Short notices that slide in at the side.
fn toasts(
    mut commands: Commands,
    mut news: MessageReader<Toast>,
    t: Res<Theme>,
    screen: Res<State<Screen>>,
    mut stack: Query<(Entity, &mut Node, &mut Visibility), With<Notes>>,
    dream: Query<(), With<crate::people::act::Dream>>,
    mut notes: Query<(Entity, &mut Note, &mut UiTransform)>,
    time: Res<Time<Real>>,
    mut sounds: MessageWriter<Play>,
    mut queue: Local<Vec<Toast>>,
    game: Option<Res<Game>>,
) {
    news.read().for_each(|n| add_toast(&mut queue, n.clone()));
    let Ok((root, mut place, mut seen)) = stack.single_mut() else {
        commands.spawn((Notes, GlobalZIndex(30), pinned(col(10.0))));
        return;
    };
    // A golfer's thoughts stand in the same corner: notices wait for the end of them.
    let want = if dream.is_empty() { Visibility::Inherited } else { Visibility::Hidden };
    seen.set_if_neq(want);
    if want == Visibility::Hidden {
        return;
    }
    // Under the score in play, clear of the golfer's face after a hole, between title and level in the menus.
    let play = *screen.get() == Screen::Play;
    let over = play && game.as_ref().is_some_and(|g| g.stage == Stage::HoleOver);
    let (left, right, top, bottom) = match (over, play) {
        (true, _) => (px(t.left()), auto(), auto(), px(t.rim.bottom + t.edge)),
        (_, true) => (px(t.left()), auto(), px(t.rim.top + 156.0), auto()),
        _ => (px(t.rim.left), px(t.rim.right), px(t.rim.top + 18.0), auto()),
    };
    if (place.top, place.left, place.right, place.bottom) != (top, left, right, bottom) {
        (place.left, place.right, place.top, place.bottom) = (left, right, top, bottom);
        let side = if play { AlignItems::Start } else { AlignItems::Center };
        if place.align_items != side {
            notes.iter().for_each(|(e, ..)| commands.entity(e).despawn());
            place.align_items = side;
        }
    }
    for (e, mut n, mut tr) in &mut notes {
        n.0 = if n.0 < 0.30 { glide(n.0, time.delta_secs(), 0.30) } else { n.0 + time.delta_secs() };
        let k = if t.calm { 1.0 } else { (n.0 / 0.30).min(1.0) };
        let out = ((n.0 - 4.2) / 0.30).clamp(0.0, 1.0);
        tr.translation = {
            let gone = (1.0 - k).powi(3) + out * out;
            if play { Val2::px(-420.0 * gone, 0.0) } else { Val2::px(0.0, -130.0 * gone) }
        };
        if out >= 1.0 {
            commands.entity(e).despawn();
        }
    }
    // A record has the screen to itself.
    let party = game.is_some_and(|g| g.stage == Stage::Rest && g.cheer.is_some_and(|s| s > Size::Short));
    // Lower left is also where people write to a golfer who films herself.
    let most = if play && !t.small { 2 } else { 1 };
    if party || notes.iter().count() >= most || queue.is_empty() {
        return;
    }
    let n = queue.remove(0);
    let (i, ink, sound) = match n.kind {
        ToastKind::Award => (Icon::Trophy, SUN, "achievement"),
        ToastKind::Level => (Icon::Bolt, CORAL, "level_up"),
        ToastKind::Ring => (Icon::Target, TEAL, "ring_closed"),
        ToastKind::Record => (Icon::Star, SUN, "record"),
        ToastKind::Challenge => (Icon::Check, TEAL, "achievement"),
        ToastKind::Note => (Icon::Bell, SKY, "ui_toggle"),
    };
    sounds.write(Play(sound));
    commands.entity(root).with_children(|p| {
        p.spawn((
            Note(0.0),
            Node {
                padding: UiRect { left: px(12), right: px(20), top: px(10), bottom: px(10) },
                border_radius: round(18.0),
                max_width: px(380),
                ..row(12.0)
            },
            paper(),
            UiTransform::default(),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    width: px(46),
                    height: px(46),
                    justify_content: JustifyContent::Center,
                    border_radius: round(23.0),
                    flex_shrink: 0.0,
                    ..row(0.0)
                },
                BackgroundColor(hue(ink)),
            ))
            .with_children(|p| {
                icon(p, &t, i, 26.0, if ink == SUN { hue(INK) } else { Color::WHITE });
            });
            p.spawn(Node { flex_shrink: 1.0, ..col(2.0) }).with_children(|p| {
                text(p, &t, n.title, BODY, Face::Heavy, hue(INK));
                text(p, &t, n.text, SMALL, Face::Semi, hue(MUTED));
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_medal_is_one_notice() {
        let n = |title: &str, text: &str| Toast { kind: ToastKind::Award, title: title.into(), text: text.into() };
        let mut q = vec![];
        [n("Big Stick", "Bronze"), n("Clang!", "Bronze"), n("Big Stick", "Silver"), n("Big Stick", "Gold")]
            .into_iter()
            .for_each(|t| add_toast(&mut q, t));
        assert_eq!(
            q.iter().map(|t| (t.title.as_str(), t.text.as_str())).collect::<Vec<_>>(),
            [("Big Stick", "Gold"), ("Clang!", "Bronze")]
        );
    }

    #[test]
    fn slides_follow_the_clock() {
        let run = |dt: f32| {
            let (mut c, mut real) = (0.0, 0.0);
            while c < 0.34 {
                c = glide(c, dt, 0.34);
                real += dt;
            }
            real
        };
        assert!((run(1.0 / 60.0) - 0.34).abs() < 0.02);
        // Slow frames: one step, not seconds of creeping.
        assert_eq!(run(0.4), 0.4);
        assert_eq!(run(0.06), 0.06);
    }
}
