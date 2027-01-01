// SPDX-License-Identifier: Apache-2.0
//! The world each golfer brings along: their own gallery, their props beside the tee,
//! messages from people who watch, fines, and what they do before a shot.

use super::{
    Actor, Who, cut,
    gallery::after_shot,
    girth::Girth,
    moves::*,
    pals,
    rig::{Hand, Pose},
    score, show,
};
use crate::{
    app::{Book, Play, Profile, Round, Screen, Stage},
    director::Director,
    play::{Feeling, Game, Moment, Motion, rival},
    quality::Quality,
    ui::{draw::Icon, kit::*},
    world::{Loaded, kit::Kit, sites::Yard},
};
use bevy::{gltf::Gltf, prelude::*};
use fairwhirl_content::{
    HoleMap,
    golfers::{Golfer, SwingStyle},
    terrain::in_way,
};
use fairwhirl_core::{Club, Ground, Surface, bests::Size, round::Outcome, swing::Contact};
use glam::{DVec2, DVec3};

pub struct ActPlugin;

impl Plugin for ActPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bag>()
            .init_resource::<Queue>()
            .add_systems(Update, (gather, kick, listen, float, count_down, dream).chain().run_if(in_state(Screen::Play)))
            .add_systems(OnExit(Screen::Play), clear);
    }
}

/// How somebody beside the course behaves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Manner {
    #[default]
    Polite,
    /// Bangs on the boards.
    Rowdy,
    /// Not used to this.
    Shocked,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thing {
    Fan(&'static str, Manner),
    Boards,
    Light,
    Bag,
    /// A sheepdog who sits and waits.
    Dog,
    Own(super::style_b::Prop),
}

/// Where everything stands: metres to the side the player faces, and metres ahead of the ball.
/// Nothing is ever ahead, in the swing, or between the player and the camera.
fn layout(g: &Golfer, hole: usize) -> Vec<(Thing, f32, f32)> {
    use Manner::*;
    use Thing::*;
    let mut v = vec![];
    match g.style {
        SwingStyle::SlapShot => {
            v.push((Boards, -6.7, -1.3));
            for (i, id) in ["guest_fan3", "guest_fan1", "fan_12", "fan_05"].into_iter().enumerate() {
                let (side, back) = seat(i, -7.3, 13.5, 4.2);
                v.push((Fan(id, Rowdy), side, back));
            }
            let guest = ["guest_gran", "guest_lapp", "guest_duffy", "guest_vane"][hole % 4];
            v.push((Fan(guest, if guest == "guest_gran" { Rowdy } else { Shocked }), 6.4, -4.9));
            v.push((Fan("fan_10", Shocked), 6.9, -3.2));
            v.push((Fan("fan_04", Shocked), 7.6, -4.1));
            v.push((Bag, -2.25, -0.45));
        }
        SwingStyle::Elegant => {
            for (i, id) in ["fan_05", "fan_11", "fan_12", "fan_08", "fan_07"].into_iter().enumerate() {
                let (side, back) = seat(i, -6.2, 14.7, 3.3);
                v.push((Fan(id, Polite), side, back));
            }
            if hole % 3 == 1 {
                v.push((Fan("guest_pomfret", Shocked), 6.3, -3.0));
            }
            // Behind the camera at the ball, however wide the picture.
            v.push((Light, 3.2, -3.0));
        }
        SwingStyle::Punch => {
            v.push((Own(super::style_b::Prop::Bell), -2.35, -0.55));
            for (i, id) in ["fan_05", "fan_04", "fan_12"].into_iter().enumerate() {
                v.push((Fan(id, Polite), -6.4 - (i % 2) as f32 * 0.8, -0.6 - i as f32 * 1.0));
            }
        }
        SwingStyle::Clockwork => {
            v.push((Own(super::style_b::Prop::Clock), -2.35, -0.60));
            v.push((Fan("fan_10", Polite), -6.4, -1.2));
            v.push((Fan("fan_01", Polite), -7.2, -2.2));
        }
        SwingStyle::Aria => {
            v.push((Own(super::style_b::Prop::Stand), -2.10, -0.65));
            for (i, id) in ["fan_10", "fan_04", "fan_12"].into_iter().enumerate() {
                v.push((Fan(id, Polite), -6.4 - (i % 2) as f32 * 0.9, -0.2 - i as f32 * 1.1));
            }
        }
        SwingStyle::Whirl | SwingStyle::Flourish => return super::style_d::layout(g.style),
        SwingStyle::Prowl | SwingStyle::Spring => return super::style_e::layout(g.style, hole),
        SwingStyle::Drive | SwingStyle::Still => return super::style_f::layout(g.style, hole),
        SwingStyle::Smooth | SwingStyle::Flow | SwingStyle::Axe => {}
    }
    v
}

/// A place in two rows, so that whoever sees the golfer from in front after a shot sees every face: `first` and `step`
/// are degrees as that camera sees them.
fn seat(i: usize, side: f32, first: f32, step: f32) -> (f32, f32) {
    let eye = after_shot(0.0);
    let side = side - (i % 2) as f32 * 0.8;
    (side, eye.y - (eye.x - side) * (first + step * i as f32).to_radians().tan())
}

/// Whether somebody at `q` stands before the eyes of whoever plays from the tee at `ball`, or could be hit.
fn before_tee(map: &HoleMap, ball: Vec3, q: DVec2) -> bool {
    let from = DVec2::new(ball.x as f64, ball.z as f64);
    let Some(tee) = map.land.tees().iter().find(|t| t.at.distance(from) < 15.0) else { return false };
    let (right, ahead) = ((q - tee.at).perp_dot(tee.ahead), (q - tee.at).dot(tee.ahead));
    ahead > 0.5 && right.abs() < 5.0 + ahead || map.tee_targets().iter().any(|t| in_way(from, *t, q, 5.0, 0.13))
}

/// Whether there is room at `q`, on ground at most `step` higher or lower than the ball.
pub(super) fn room(map: &HoleMap, ball: Vec3, q: DVec2, step: f32) -> bool {
    let y = map.height(q.x, q.y) as f32;
    matches!(
        map.surface(q.x, q.y),
        Surface::Tee
            | Surface::Fairway
            | Surface::FirstCut
            | Surface::Rough
            | Surface::DeepRough
            | Surface::Fringe
            | Surface::Path
    ) && (y - ball.y).abs() < step
        && !before_tee(map, ball, q)
        && map.leaves(DVec3::new(q.x, y as f64 + 1.0, q.y)) <= 0.0
}

/// A free place near `p`: further back and out until nobody is in the way.
fn settle(map: &HoleMap, ball: Vec3, f: Vec3, r: Vec3, side: f32, back: f32, person: bool) -> Option<Vec3> {
    for i in 0..9 {
        let out = if person { side + side.signum() * i as f32 * 1.3 } else { side };
        let p = ball + r * out + f * (back - i as f32 * if person { 0.5 } else { 0.35 });
        let q = DVec2::new(p.x as f64, p.z as f64);
        if room(map, ball, q, if person { 2.5 } else { 0.5 }) {
            return Some(p.with_y(map.height(q.x, q.y) as f32));
        }
    }
    None
}

#[derive(Component)]
pub struct Stood(Thing, f32, f32);

impl Stood {
    pub fn is_bag(&self) -> bool {
        self.0 == Thing::Bag
    }
}

/// His own bag, and how long ago it was kicked.
#[derive(Resource, Default)]
pub struct Bag {
    pub kicked: Option<f32>,
    /// There is room for it.
    pub there: bool,
}

/// Brings the people and props of whoever plays, and moves them along with the ball.
fn gather(
    mut commands: Commands,
    (game, round, loaded, yard): (Option<Res<Game>>, Option<Res<Round>>, Option<Res<Loaded>>, Option<Res<Yard>>),
    (book, kit, q, profile): (Res<Book>, Res<Kit>, Res<Quality>, Res<Profile>),
    gltfs: Res<Assets<Gltf>>,
    (mut bag, mut director): (ResMut<Bag>, ResMut<Director>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut old: Query<(Entity, &Stood, &mut Transform, &mut Visibility, Option<&mut Actor>)>,
    mut done: Local<Option<(Entity, u64, usize)>>,
    mut at: Local<Option<(Vec3, f64, bool)>>,
) {
    let (Some(g), Some(round), Some(l), Some(yard)) = (game, round, loaded, yard) else { return };
    if matches!(g.stage, Stage::Rest | Stage::HoleOver) {
        // Out of the picture while the golfer is on show.
        for (_, s, _, mut vis, _) in &mut old {
            if s.0 == Thing::Light && *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
                *at = None;
            }
        }
    }
    if g.stage != Stage::Aim {
        return;
    }
    let golfer = book.golfer(&round.players[round.turn].golfer);
    let putt = g.club == Club::Putter;
    let key = (l.root, round.id, round.turn);
    if *done != Some(key) {
        *done = Some(key);
        *at = None;
        old.iter().for_each(|(e, ..)| commands.entity(e).try_despawn());
        for (i, (thing, side, back)) in layout(golfer, round.hole).into_iter().enumerate() {
            if matches!(thing, Thing::Fan(..)) && (i as f32 * 0.618).fract() > q.crowd + 0.3 {
                continue;
            }
            let hidden = (Transform::from_xyz(0.0, -50.0, 0.0), Visibility::Hidden);
            let me = (Stood(thing, side, back), hidden.0, hidden.1, ChildOf(l.root));
            match thing {
                Thing::Fan(id, manner) => {
                    let Some(s) = kit.models.get(&format!("people/{id}")).and_then(|h| gltfs.get(h)?.default_scene.clone())
                    else {
                        continue;
                    };
                    let who = Who::Fan { seed: 137 * (i as u32 + 1) + round.hole as u32 };
                    let e = commands.spawn((me, WorldAssetRoot(s))).id();
                    // Two of her people film.
                    let habit = match i {
                        _ if manner != Manner::Polite => Habit::HANDS_FREE[(i * 3 + round.hole) % 8],
                        1 => Habit::Phones,
                        3 => Habit::Phone,
                        i => Habit::HANDS_FREE[(i + round.hole) % 8],
                    };
                    let holds = match manner {
                        Manner::Rowdy if i % 2 == 1 => Some(foam_hand(&mut commands, e, i, &mut meshes, &mut mats)),
                        _ => None,
                    };
                    commands.entity(e).try_insert(Actor::new(who, id, SwingStyle::Smooth).with(habit).acting(manner, holds));
                }
                Thing::Boards => boards(&mut commands.spawn(me), &mut meshes, &mut mats),
                Thing::Light => {
                    let e = commands.spawn(me).id();
                    ring_light(&mut commands.entity(e), &mut meshes, &mut mats);
                    yard.put(&mut commands, e, "phone", Transform::from_xyz(0.0, RING, 0.02).with_scale(Vec3::splat(1.15)));
                }
                Thing::Own(what) => super::style_b::build(&mut commands.spawn(me), what, &mut meshes, &mut mats),
                Thing::Bag => {
                    let e = commands.spawn(me).id();
                    yard.put(&mut commands, e, "golf_bag", Transform::default());
                }
                Thing::Dog => {
                    let e = commands.spawn(me).id();
                    yard.put(&mut commands, e, "sheepdog", Transform::default());
                }
            }
        }
        return;
    }
    let ball = g.play(round.turn).ball.as_vec3();
    // A new shot, or the player turned round.
    let same = at.is_some_and(|(b, h, p)| b.distance(ball) < 0.05 && (h - g.heading).abs() < 0.25 && p == putt);
    if same || old.is_empty() {
        return;
    }
    *at = Some((ball, g.heading, putt));
    bag.kicked = None;
    let f = g.aim_dir();
    let r = Vec3::new(-f.z, 0.0, f.x) * if profile.settings.left_handed { -1.0 } else { 1.0 };
    let mut shocked: Vec<Vec3> = vec![];
    for (_, s, mut t, mut vis, actor) in &mut old {
        let person = actor.is_some() || s.0 == Thing::Boards;
        // Nothing lies about on a green.
        let place = settle(&l.map, ball, f, r, s.1, s.2, person).filter(|_| person || !putt);
        if s.is_bag() {
            bag.there = place.is_some();
        } else {
            *vis = if place.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        }
        let Some(p) = place else { continue };
        if matches!(s.0, Thing::Fan(_, Manner::Shocked)) && shocked.first().is_none_or(|q| q.distance(p) < 2.0) {
            shocked.push(p);
        }
        let to = (ball - p).with_y(0.0).normalize_or(Vec3::Z);
        *t = Transform::from_translation(p).with_rotation(Quat::from_rotation_y(to.x.atan2(to.z)));
        if let Some(mut a) = actor {
            a.stand_at(&t);
        }
    }
    director.shocked = (!shocked.is_empty()).then(|| shocked.iter().sum::<Vec3>() / shocked.len() as f32);
}

fn paint(c: u32, rough: f32) -> StandardMaterial {
    StandardMaterial { base_color: hue(c), perceptual_roughness: rough, ..default() }
}

/// A big foam hand, one finger up.
fn foam_hand(
    commands: &mut Commands,
    root: Entity,
    i: usize,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
) -> Entity {
    let mut mat = paint([0xF27A21, 0x0F8A90][i / 2 % 2], 0.9);
    // Light goes through foam.
    mat.emissive = mat.base_color.to_linear() * 0.35;
    let mat = mats.add(mat);
    let part = |r: f32, long: f32| meshes.add(Capsule3d::new(r, long).mesh().latitudes(6).longitudes(10));
    let [finger, knuckle, palm] = [(0.050, 0.26), (0.055, 0.09), (0.075, 0.10)].map(|(r, l)| (r, l)).map({
        let mut part = part;
        move |(r, l)| part(r, l)
    });
    let e = commands.spawn((Transform::default(), Visibility::default(), ChildOf(root))).id();
    commands.entity(e).with_children(|p| {
        let mut put = |m: &Handle<Mesh>, x: f32, y: f32, turn: f32| {
            let at =
                Transform::from_xyz(x, y, 0.0).with_rotation(Quat::from_rotation_z(turn)).with_scale(Vec3::new(1.0, 1.0, 1.1));
            p.spawn((Mesh3d(m.clone()), MeshMaterial3d(mat.clone()), at));
        };
        // The first finger stands at the edge, the others are folded beside it.
        put(&finger, -0.085, 0.30, 0.0);
        put(&knuckle, -0.005, 0.16, 0.0);
        put(&knuckle, 0.070, 0.155, 0.0);
        put(&knuckle, 0.140, 0.14, 0.0);
        put(&palm, -0.045, 0.06, 0.0);
        put(&palm, 0.090, 0.06, 0.0);
        put(&knuckle, -0.165, 0.07, 0.95);
    });
    e
}

/// Low rink boards, for banging on.
fn boards(e: &mut EntityCommands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) {
    let (white, kick, rail) = (mats.add(paint(0xF2EFE6, 0.45)), mats.add(paint(0xF2B632, 0.5)), mats.add(paint(0x0F6A72, 0.4)));
    let stripe = mats.add(paint(0xF27A21, 0.5));
    let mut part = |p: &mut ChildSpawnerCommands, size: Vec3, at: Vec3, m: &Handle<StandardMaterial>| {
        p.spawn((Mesh3d(meshes.add(Cuboid::from_size(size))), MeshMaterial3d(m.clone()), Transform::from_translation(at)));
    };
    e.with_children(|p| {
        for i in 0..3 {
            let x = (i as f32 - 1.0) * 1.52;
            part(p, Vec3::new(1.48, 0.70, 0.05), Vec3::new(x, 0.52, 0.0), &white);
            part(p, Vec3::new(1.48, 0.17, 0.06), Vec3::new(x, 0.085, 0.0), &kick);
            part(p, Vec3::new(1.50, 0.06, 0.09), Vec3::new(x, 0.90, 0.0), &rail);
            part(p, Vec3::new(1.48, 0.07, 0.055), Vec3::new(x, 0.62, 0.0), &stripe);
        }
    });
}

/// Height of the ring light.
const RING: f32 = 1.07;

/// A ring light on three legs with a phone in the middle.
fn ring_light(e: &mut EntityCommands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) {
    let black = mats.add(paint(0x22252C, 0.5));
    let glow = mats.add(StandardMaterial { base_color: Color::WHITE, emissive: LinearRgba::rgb(9.0, 7.6, 6.2), ..default() });
    let pole = meshes.add(Cylinder::new(0.011, 1.0));
    let ring = meshes.add(Torus { minor_radius: 0.026, major_radius: 0.17 });
    let back = meshes.add(Torus { minor_radius: 0.030, major_radius: 0.17 });
    e.with_children(|p| {
        p.spawn((
            Mesh3d(pole.clone()),
            MeshMaterial3d(black.clone()),
            Transform::from_xyz(0.0, 0.59, 0.0).with_scale(Vec3::new(1.0, 0.62, 1.0)),
        ));
        for i in 0..3 {
            let a = i as f32 * std::f32::consts::TAU / 3.0 + 0.5;
            let foot = Vec3::new(a.sin() * 0.28, 0.0, a.cos() * 0.28);
            let top = Vec3::Y * 0.44;
            let t = Transform::from_translation((foot + top) / 2.0)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, (top - foot).normalize()))
                .with_scale(Vec3::new(1.0, foot.distance(top), 1.0));
            p.spawn((Mesh3d(pole.clone()), MeshMaterial3d(black.clone()), t));
        }
        let up = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        p.spawn((Mesh3d(ring), MeshMaterial3d(glow), Transform::from_xyz(0.0, RING, 0.012).with_rotation(up)));
        p.spawn((Mesh3d(back), MeshMaterial3d(black), Transform::from_xyz(0.0, RING, -0.012).with_rotation(up)));
    });
}

/// The bag goes over.
fn kick(
    time: Res<Time>,
    game: Option<Res<Game>>,
    round: Option<Res<Round>>,
    (book, me): (Res<Book>, Res<Profile>),
    mut bag: ResMut<Bag>,
    mut sounds: MessageWriter<Play>,
    mut q: Query<(&Stood, &Children)>,
    mut parts: Query<&mut Transform, Without<Stood>>,
) {
    let (Some(g), Some(round)) = (game, round) else { return };
    if let Motion::Feel(f, s) = g.motion
        && acting(&round, me.settings.calm, f) == Acting::Full
        && boots(book.golfer(&round.players[round.turn].golfer).style, f, g.way)
        && felt(&g, &round, s) > show::KICK
        && bag.kicked.is_none()
    {
        bag.kicked = Some(0.0);
        sounds.write(Play("club_clatter"));
    }
    if let Some(t) = &mut bag.kicked {
        *t += time.delta_secs();
    }
    let t = bag.kicked.unwrap_or(0.0);
    let k = (t / 0.55).min(1.0);
    // Falls, bounces once and lies there.
    let lie = if k < 1.0 { k * k } else { 1.0 - 0.07 * ((t - 0.55) * 9.0).sin().max(0.0) * (1.0 - (t - 0.55) * 2.5).max(0.0) };
    for (s, kids) in &mut q {
        if s.0 != Thing::Bag {
            continue;
        }
        for e in kids.iter() {
            if let Ok(mut p) = parts.get_mut(e) {
                p.rotation = Quat::from_rotation_x(-1.42 * lie);
                p.translation = Vec3::new(0.0, 0.13 * lie, -0.35 * lie);
            }
        }
    }
}

/// Which of several ways to feel something this time: none comes again in a round before all others had their turn.
pub fn draw(style: SwingStyle, f: Feeling, round: &mut Round) -> u32 {
    let before = &mut round.players[round.turn].felt[f as usize];
    *before += 1;
    turn_of(round.id * 7 + round.turn as u64 * 3 + f as u64, *before - 1, score::ways(style, f))
}

/// Number `n` of a row that goes round all `ways`, forwards or backwards, from a place that `seed` tells.
fn turn_of(seed: u64, n: u32, ways: u32) -> u32 {
    let all = ways as u64;
    let step = if (seed / all).is_multiple_of(2) { 1 } else { all - 1 };
    ((seed + n as u64 * step) % all) as u32
}

/// How much golfers act after a shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acting {
    Full,
    /// Less motion: a nod or a shake of the head.
    Little,
    /// With a launch monitor and the golfer in front nothing comes between two shots but a record.
    No,
}

pub fn acting(round: &Round, less: bool, f: Feeling) -> Acting {
    match f {
        // Seen only after the ball has stopped.
        Feeling::Thrilled | Feeling::Furious if round.bare() && !less => Acting::Full,
        _ if round.bare() && f != Feeling::Record => Acting::Little,
        _ if round.real() && f != Feeling::Record => Acting::No,
        _ if less => Acting::Little,
        _ => Acting::Full,
    }
}

/// Another way for a routine before each shot.
fn tries(g: &Game, round: &Round) -> u32 {
    g.play(round.turn).strokes + round.hole as u32
}

/// Seconds between the end of a shot and the mood: the club comes down first.
pub const HUSH: f32 = 0.75;

/// Seconds into a feeling. It waits until the camera has come back to the golfer.
pub fn felt(g: &Game, round: &Round, s: f32) -> f32 {
    if g.cheer.is_some() || g.feeling == Feeling::Record {
        return s;
    }
    // At the card of a match the camera is there already.
    if g.stage == Stage::HoleOver && rival::seat(round).is_some() {
        return s;
    }
    let putt = g.live.as_ref().is_none_or(|l| l.club == Club::Putter);
    (s - if putt && g.play(round.turn).finished.is_some() { 2.2 } else { HUSH }).max(0.0)
}

/// Whether he has taken the flagstick out of the hole to wrestle with it. His hands change from the putter to it, and the
/// hole is left without one, at the moment the camera cuts to him.
pub fn wrestles(style: SwingStyle, g: &Game, round: &Round, d: &Director, less: bool) -> bool {
    let cross = matches!(g.motion, Motion::Feel(Feeling::Cross, _))
        && g.play(round.turn).finished.is_some()
        && acting(round, less, Feeling::Cross) == Acting::Full
        && score::of(style, Feeling::Cross, g.way).is_none();
    style == SwingStyle::SlapShot && cross && d.on_golfer()
}

/// Where a golfer stands who has hit, with the ways to the caddie's side and to the camera, if there is room for him.
fn beside(g: &Game, round: &Round, less: bool, left: bool) -> Option<[Vec3; 3]> {
    let play = g.play(round.turn);
    // The card covers that side.
    let covered = left && play.finished.is_some();
    if acting(round, less, g.feeling) != Acting::Full || covered || g.cheer.is_some() {
        return None;
    }
    let (ball, heading) = g.live.as_ref().map_or((play.ball, g.heading), |l| (l.before, l.heading));
    let f = Vec3::new(heading.sin() as f32, 0.0, -heading.cos() as f32);
    let side = Vec3::new(-f.z, 0.0, f.x) * if left { -1.0 } else { 1.0 };
    let at = ball.as_vec3() - side * 0.75;
    let [to, front] = pals::ways().map(|w| f * w.x + side * w.z);
    pals::room(&g.map, at, to).then_some([at, to, front])
}

/// Seconds of a joy after which the caddie comes over, if he can.
pub fn meets(style: SwingStyle, g: &Game, round: &Round, less: bool, left: bool) -> Option<f32> {
    beside(g, round, less, left).filter(|_| g.feeling == Feeling::Thrilled)?;
    Some(score::of(style, g.feeling, g.way).map_or(3.2, |s| s.long) + cut::away(style, g.feeling, g.way).map_or(0.0, |c| c.1))
}

/// Where the caddie stands with his bag to praise a good shot, and the way he looks. Not every time.
pub fn praises(g: &Game, round: &Round, less: bool, left: bool) -> Option<(Vec3, Vec3)> {
    if g.feeling != Feeling::Pleased || !round.players[round.turn].felt[Feeling::Pleased as usize].is_multiple_of(2) {
        return None;
    }
    // The card with the medals comes where he would stand.
    if g.play(round.turn).finished.is_some() && round.players.iter().any(|p| p.news) {
        return None;
    }
    let [at, to, front] = beside(g, round, less, left)?;
    Some((at + to * 1.60 - front * 0.35, (front - to * 0.35).normalize_or(Vec3::Z)))
}

/// Metres between two who have played a hole against each other.
pub const APART: f32 = 1.20;

/// The other one of a match, who comes over when a hole is done, in the place of the caddie.
pub struct Other {
    pub who: usize,
    /// Where they stand, and the way to the camera.
    pub at: Vec3,
    pub front: Vec3,
    /// Seconds since the card came.
    pub since: f32,
    /// Less when they won the hole.
    pub ours: std::cmp::Ordering,
    /// Seconds since two hands began to meet, after the last hole.
    pub meets: Option<f32>,
}

pub fn other(g: &Game, round: &Round, less: bool, left: bool) -> Option<Other> {
    let who = rival::seat(round).filter(|i| g.stage == Stage::HoleOver && *i != round.turn)?;
    let [at, to, front] = beside(g, round, less, left)?;
    let ours = g.plays.get(who)?.score().cmp(&g.play(round.turn).score());
    let meets = round.ended.is_some().then_some(g.clock - 0.5);
    Some(Other { who, at: at + to * APART - front * 0.10, front, since: g.clock, ours, meets })
}

/// Seconds in which somebody without a move of their own for it is cross over a lost hole.
const LOST: f32 = 4.0;

/// What they do there, how fast, and how far from `front` they have to be turned so that it is seen from there.
pub fn answers(style: SwingStyle, o: &Other, n: u32) -> (Pose, f32, f32) {
    let (s, turn) = (o.since, std::f32::consts::FRAC_PI_2);
    match score::beaten(style).filter(|_| o.ours.is_gt()) {
        // Written for a camera behind the ball.
        Some(x) if s < x.long => {
            let (p, rate) = x.at(style, s, &hold_club());
            (p, rate, turn)
        }
        None if o.ours.is_gt() && s < LOST => (feel(style, Feeling::Cross, s, n), super::moves::settle(s), 0.0),
        _ if o.ours.is_lt() => {
            let (p, rate) = (feel(style, Feeling::Pleased, s, n), super::moves::settle(s));
            (p, rate, 0.0)
        }
        _ => (little(style, Feeling::Calm, s), super::moves::settle(s), 0.0),
    }
}

/// How long to stay with a golfer after a shot. Any press goes on.
pub fn stay(golfer: &Golfer, g: &Game, round: &Round, less: bool, left: bool) -> f32 {
    if acting(round, less, g.feeling) != Acting::Full {
        return 0.0;
    }
    if let Some(t) = meets(golfer.style, g, round, less, left) {
        return HUSH + t + pals::LONG;
    }
    if let Some(s) = score::of(golfer.style, g.feeling, g.way) {
        return HUSH + s.long + cut::away(golfer.style, g.feeling, g.way).map_or(0.0, |c| c.1);
    }
    match (golfer.style, g.feeling) {
        (SwingStyle::SlapShot, Feeling::Cross | Feeling::Furious) => 4.0,
        (SwingStyle::SlapShot | SwingStyle::Elegant, Feeling::Thrilled) => 3.6,
        (SwingStyle::SlapShot | SwingStyle::Elegant, Feeling::Pleased | Feeling::Furious) => 3.0,
        (SwingStyle::Punch | SwingStyle::Clockwork | SwingStyle::Aria, f) => super::style_b::stay_b(golfer.style, f),
        (SwingStyle::Whirl | SwingStyle::Flourish, f) => super::style_d::stay(f),
        (SwingStyle::Prowl | SwingStyle::Spring, f) => super::style_e::stay(golfer.style, f),
        (SwingStyle::Drive | SwingStyle::Still, f) => super::style_f::stay(golfer.style, f),
        (style, f) => super::style_c::stay(style, f),
    }
}

/// A putt that matters: for par or better, neither a tap-in nor half the green away.
pub fn matters(g: &Game, round: &Round) -> bool {
    let p = g.play(round.turn);
    g.club == Club::Putter && p.lie == Surface::Green && (1.2..9.5).contains(&p.to_pin()) && p.score() < p.facts.par
}

/// A calm golfer putts a little better. Only on screen: a real ball knows nothing about it.
pub fn calm(putting: f64, g: &Game, round: &Round) -> f64 {
    let dreams = round.players[round.turn].golfer == "crappy" && !round.real();
    if dreams && matters(g, round) { (putting + 0.12).min(1.0) } else { putting }
}

/// Eyes shut, a long breath, and a smile, on top of how he stands at the ball. Hands and club stay where they are.
pub fn calms(style: SwingStyle, g: &Game, round: &Round, p: &mut Pose) {
    let at_ball = g.stage == Stage::Aim && g.motion == Motion::Address && g.club == Club::Putter;
    if style == SwingStyle::SlapShot && at_ball && !round.real() && matters(g, round) {
        breathe(p, g.clock);
    }
    if style == SwingStyle::Clockwork && at_ball && !round.real() && !rival::his(round) {
        super::style_b::rattles(p, g.clock, matters(g, round));
    }
}

/// Where a ball to play with is, in the golfer's own measure.
#[derive(Clone, Copy, Debug)]
pub enum Spare {
    /// This high over the face of the club.
    Over(f32),
    At(Vec3),
    /// Between the fingers of the free hand.
    Held,
    /// Seconds since that hand let it go.
    Tossed(f32),
}

/// Seconds without a shot after which somebody at the ball gets bored, and until they do again.
const BORED: (f32, f32) = (16.0, 22.0);

/// A routine before a shot, or something to pass the time: how long ago it began, and from where when it does not go on
/// from what was before. Only on ground that is nearly level.
pub fn scene(
    style: SwingStyle,
    g: &Game,
    round: &Round,
    ball: Vec3,
    ground: impl Fn(Vec3) -> f32,
) -> Option<(&'static score::Score, f32, Option<Vec3>)> {
    // The rival takes no time for that.
    if rival::his(round) {
        return None;
    }
    if let Some((s, u)) = cut::flight(style, g, round.turn, round.hole).filter(|_| !round.with_sensor) {
        return Some((s, u, None));
    }
    let rough = [v(0.4, 0.0, 0.1), v(-0.4, 0.0, 0.1), v(0.0, 0.0, 0.6), v(0.0, 0.0, -0.4)].map(|p| ground(p).abs());
    if g.stage != Stage::Aim || g.motion != Motion::Address || round.real() || rough.into_iter().any(|h| h > 0.09) {
        return None;
    }
    let n = tries(g, round);
    if g.clock > BORED.0 {
        let u = (g.clock - BORED.0) % BORED.1;
        let turn = ((g.clock - BORED.0) / BORED.1) as u32;
        return score::idle(style, n + turn).filter(|s| u < s.long).map(|s| (s, u, None));
    }
    let from = v(ball.x - score::BALL.x, 0.0, ball.z - score::BALL.z);
    // First a word about the great shot of somebody else.
    if g.whose != round.turn && g.feeling == Feeling::Thrilled && score::rival(style).is_some() {
        return score::rival(style).filter(|s| g.clock < s.long).map(|s| (s, g.clock, Some(from)));
    }
    let cross = g.whose == round.turn && matches!(g.feeling, Feeling::Cross | Feeling::Furious);
    // With a wedge she plays with the ball instead.
    let plays = style == SwingStyle::Elegant && g.club.is_wedge();
    if g.club == Club::Putter {
        return score::reads(style, n).filter(|s| g.clock < s.long).map(|s| (s, g.clock, Some(from)));
    }
    let full = !plays && g.play(round.turn).lie != Surface::Sand && !(cross && g.play(round.turn).strokes > 0);
    score::routine(style, n).filter(|s| full && g.clock < s.long).map(|s| (s, g.clock, Some(from)))
}

/// What the body does before a shot, instead of only standing at the ball. A pull ends it at once.
/// `ground` is its height at a place of the golfer's own measure.
pub fn before(
    style: SwingStyle,
    g: &Game,
    round: &Round,
    ball: Vec3,
    p: Pose,
    ground: impl Fn(Vec3) -> f32,
) -> Option<(Pose, Option<Spare>)> {
    if rival::his(round) {
        return None;
    }
    if g.stage != Stage::Aim || g.motion != Motion::Address || round.real() {
        return None;
    }
    let u = g.clock;
    let first = g.play(round.turn).strokes == 0;
    let lie = g.play(round.turn).lie;
    match style {
        SwingStyle::SlapShot if g.club == Club::Putter => None,
        SwingStyle::SlapShot => {
            // The ball gets a talking-to after a bad one.
            let cross = g.whose == round.turn && matches!(g.feeling, Feeling::Cross | Feeling::Furious) && !first;
            (cross && u < 3.5).then(|| {
                let p = show::nose_to_nose(u + 0.40).with(|p| {
                    p.root.x = ball.x - 0.02;
                    p.root.z = ball.z - 0.80;
                    // The club on the ground lies as the ground does.
                    let low = 1.0 - smooth((p.grip.y - 0.06) / 0.5);
                    let (here, there) = (ground(p.root + p.grip), ground(p.root + p.grip + p.shaft * 0.9));
                    p.grip.y += here * low;
                    p.shaft.y += (there - here) / 0.9 * low;
                    // It lies loose in the fist, or it would point where the arm does.
                    p.baton = low;
                });
                (p, None)
            })
        }
        SwingStyle::Elegant if g.club.is_wedge() && lie != Surface::Sand && u < show::JUGGLE => {
            Some(if tries(g, round).is_multiple_of(2) { show::juggle(u) } else { show::dribble(u) })
        }
        SwingStyle::Elegant if g.club != Club::Putter && first && u < 2.1 => Some((show::hair_flick(u), None)),
        SwingStyle::Punch | SwingStyle::Clockwork | SwingStyle::Aria => {
            super::style_b::before_b(style, g.club, u, first, lie).map(|p| (p, None))
        }
        SwingStyle::Whirl | SwingStyle::Flourish => super::style_d::before(style, g, first, p).map(|p| (p, None)),
        SwingStyle::Prowl | SwingStyle::Spring => {
            let play = g.play(round.turn);
            super::style_e::before(style, g, play.finished.is_none() && play.to_pin() > 1.2, first, p).map(|p| (p, None))
        }
        SwingStyle::Drive | SwingStyle::Still => {
            let play = g.play(round.turn);
            super::style_f::before(style, g, play.finished.is_none() && play.to_pin() > 1.2, first, p).map(|p| (p, None))
        }
        SwingStyle::Flow if g.club == Club::Putter => {
            let k = smooth(u / 0.45) * smooth((2.6 - u) / 0.5);
            (k > 0.0 && g.play(round.turn).finished.is_none() && g.play(round.turn).to_pin() > 1.2)
                .then(|| (super::style_c::crouch(p, k), None))
        }
        SwingStyle::Axe if g.club != Club::Putter && first && u < 1.7 => Some((super::style_c::rub(u), None)),
        _ => None,
    }
}

/// What a spectator with a part to play does. `t` stops while somebody swings.
pub fn join(p: &mut Pose, m: Manner, w: Watch, foam: bool, g: &Girth, t: f32) {
    match m {
        Manner::Polite => {}
        Manner::Rowdy => {
            let loud = matches!(w, Watch::Cheer | Watch::Clap | Watch::Track);
            let beat = if loud { 11.0 } else { 3.0 };
            if foam {
                p.hands[1] = Hand {
                    at: v(-0.47, 1.70, 0.14) + v((t * beat * 0.5).sin() * 0.08, (t * beat).sin().abs() * 0.10, 0.0),
                    palm: v(0.0, 0.0, 1.0),
                    fingers: v(-0.12, 1.0, 0.0),
                    curl: 0.1,
                    ..default()
                };
            }
            p.face = face(&[(LAUGH, 0.7), (SMILE, 0.5)]);
            if !loud && !matches!(w, Watch::Groan | Watch::Gasp) {
                return;
            }
            // The free hand bangs on the boards.
            let bang = (t * beat).sin().max(0.0);
            // Flat hands: they have no fingers that close.
            let slap = |x: f32, up: f32| Hand {
                at: v(x, 0.98 + 0.30 * up, 0.46),
                palm: v(0.0, -1.0, 0.2),
                fingers: v(-x * 0.6, 0.2, 1.0),
                curl: 0.1,
                ..default()
            };
            p.hands[0] = slap(0.24, bang);
            if !foam {
                p.hands[1] = slap(-0.24, (-t * beat).sin().max(0.0));
            }
            p.chest.y += 10.0;
            p.root.y = if loud { (t * beat * 0.5).sin().max(0.0) * 0.10 } else { 0.0 };
            p.face = match w {
                Watch::Groan | Watch::Gasp => face(&[(ANGRY, 0.9), (JAW, 0.9)]),
                _ => face(&[(LAUGH, 0.9), (JAW, 0.3 + 0.5 * bang)]),
            };
        }
        Manner::Shocked => {
            if matches!(w, Watch::Idle) {
                return;
            }
            // One hand to the chest, the other to the mouth.
            p.hands[0] = Hand {
                at: v(0.03, 1.26, g.front + 0.04),
                palm: v(0.0, 0.1, -1.0),
                fingers: v(-0.9, 0.3, 0.0),
                curl: 0.2,
                elbow: v(0.7, -0.2, 0.0),
                ..default()
            };
            p.hands[1] = Hand {
                at: v(-0.05, g.brow - 0.18, g.brim),
                palm: v(0.3, 0.1, -1.0),
                fingers: v(0.5, 0.8, 0.0),
                curl: 0.2,
                elbow: v(-0.6, -0.1, 0.0),
                ..default()
            };
            p.root.y = 0.0;
            p.chest.y = -7.0;
            p.face = face(&[(SURPRISE, 1.0), (BROWS, 1.0), (JAW, 0.35)]);
        }
    }
}

/// What somebody says at a moment, and who. `n` rises with every line.
pub fn says<'a>(m: &Moment, g: &Game, round: &Round, golfer: &'a Golfer, n: u32) -> Option<(&'a str, &'a str)> {
    let l = &golfer.lines;
    let pick = |v: &'a [String]| v.get(n as usize % v.len().max(1)).map(|s| (golfer.name.as_str(), s.as_str()));
    let hole = round.hole;
    match m {
        Moment::Setup if matters(g, round) => pick(&l.putt),
        Moment::Setup if g.play(round.turn).strokes == 0 && hole.is_multiple_of(3) => {
            pick(if hole == round.plan.first { &l.hello } else { &l.tee })
        }
        // Somebody from their story has a word.
        Moment::Setup if g.play(round.turn).strokes == 0 && hole % 3 == 1 && !golfer.friends.is_empty() => {
            let f = &golfer.friends[(hole / 3 + round.id as usize) % golfer.friends.len()];
            Some((f.name.as_str(), f.says[n as usize % f.says.len()].as_str()))
        }
        Moment::Rest { outcome: Outcome::Water, .. } => pick(&l.water),
        Moment::Rest { feeling: Feeling::Furious, .. } if !l.angry.is_empty() => pick(&l.angry),
        Moment::Rest { feeling: Feeling::Cross, .. } if n % 2 == 1 && !golfer.chat.rude.is_empty() => {
            let r = &golfer.chat.rude;
            Some((golfer.name.as_str(), r[n as usize / 2 % r.len()].1.as_str()))
        }
        Moment::Rest { feeling: Feeling::Cross, .. } => pick(&l.bad),
        Moment::Rest { feeling: Feeling::Calm, .. } if matches!(g.play(round.turn).lie, Surface::Sand) => pick(&l.sand),
        Moment::Strike { contact: Contact::Perfect, club, .. } if *club != Club::Putter => pick(&l.pure),
        Moment::Cheer(s) if *s > Size::Short => pick(&l.record),
        Moment::HoleOver { to_par } if *to_par < 0 => pick(&l.birdie),
        Moment::HoleOver { to_par } if *to_par > 0 => pick(&l.bogey),
        _ => None,
    }
}

/// Things that will float over the picture, and when.
#[derive(Resource, Default)]
struct Queue {
    next: Vec<(f32, Note)>,
    /// Fined so far, and in which round.
    fined: (u64, u32),
    n: u32,
}

#[derive(Clone, Debug)]
enum Note {
    Chat {
        name: String,
        text: String,
        rude: bool,
    },
    Heart(f32),
    Bleep,
    Sound(&'static str),
    /// Two minutes in the box, which pass quickly.
    Clock,
    Fine {
        what: String,
        much: u32,
        total: u32,
    },
}

#[derive(Component, Default)]
struct Floats {
    age: f32,
    life: f32,
    rise: f32,
    sway: f32,
    slip: bool,
    chat: bool,
    /// Room made for newer messages below, and how much of it is taken.
    up: f32,
    lift: f32,
}

const NAMES: [&str; 10] = [
    "bunker_bea",
    "fore_eric",
    "tapin_tim",
    "par5_paula",
    "lobster",
    "mulligan_mo",
    "divot_dee",
    "nine_iron_nan",
    "greenside_gus",
    "putts_4_days",
];

fn listen(
    mut moments: MessageReader<Moment>,
    (game, round): (Option<Res<Game>>, Option<Res<Round>>),
    (book, me, hud): (Res<Book>, Res<Profile>, Res<crate::app::Hud>),
    mut q: ResMut<Queue>,
    (mut said, mut blown): (Local<String>, Local<bool>),
) {
    let (Some(g), Some(round)) = (game, round) else {
        moments.clear();
        return;
    };
    if round.bare() {
        // Nobody is there who films, swears or is cheered at.
        moments.clear();
        return;
    }
    let golfer = book.golfer(&round.players[round.turn].golfer);
    let calm = me.settings.calm;
    let chat = |q: &mut Queue, list: &[String], many: usize, from: f32| {
        for i in 0..many.min(list.len()) {
            q.n += 1;
            // One after the other, or two shots in a row get the same answers.
            let n = q.n as usize;
            let note = Note::Chat { name: NAMES[n * 7 % NAMES.len()].into(), text: list[n % list.len()].clone(), rude: false };
            q.next.push((from + i as f32 * 0.55, note));
        }
    };
    let hearts = |q: &mut Queue, many: usize| {
        for i in 0..if calm { 0 } else { many } {
            q.next.push((i as f32 * 0.13, Note::Heart((i as f32 * 0.618).fract())));
        }
    };
    let says = cut::flight(golfer.style, &g, round.turn, round.hole).filter(|_| !calm && !round.with_sensor);
    let blows = says.is_some_and(|(_, u)| u >= score::WHISTLE);
    if blows && !*blown {
        q.next.push((0.0, Note::Sound("referee_whistle")));
    }
    *blown = blows;
    for m in moments.read() {
        let c = &golfer.chat;
        if matches!(m, Moment::Strike { club, .. } if *club != Club::Putter) && golfer.style == SwingStyle::SlapShot {
            // His people bang on the boards.
            q.next.extend([0.30, 0.52, 0.74, 0.85, 0.96].map(|t| (t, Note::Sound("trunk_knock"))));
        }
        match m {
            Moment::Strike { contact, club, .. } if *club != Club::Putter && contact.is_good() && !c.good.is_empty() => {
                chat(&mut q, &c.good, 2, 0.8);
                hearts(&mut q, 7);
            }
            Moment::Rest { feeling: Feeling::Thrilled | Feeling::Pleased, .. } if !c.good.is_empty() => {
                chat(&mut q, &c.good, 3, 0.8);
                hearts(&mut q, 16);
            }
            Moment::Rest { feeling: Feeling::Cross | Feeling::Furious, .. } if !c.bad.is_empty() => chat(&mut q, &c.bad, 2, 0.9),
            _ => {}
        }
        if matches!(m, Moment::Rest { feeling: Feeling::Cross, .. })
            && golfer.style == SwingStyle::Elegant
            && g.way == score::SLATE
            && acting(&round, calm, Feeling::Cross) == Acting::Full
        {
            let late = if g.play(round.turn).finished.is_some() { 2.2 } else { HUSH };
            q.next.push((late + score::CLAPS, Note::Sound("trunk_knock")));
        }
        if let Moment::Rest { feeling: feeling @ (Feeling::Cross | Feeling::Furious), .. } = m
            && !golfer.fines.is_empty()
            && acting(&round, calm, *feeling) == Acting::Full
        {
            if golfer.style == SwingStyle::SlapShot && *feeling == Feeling::Cross && g.way == score::BOX {
                let late = if g.play(round.turn).finished.is_some() { 2.2 } else { HUSH };
                q.next.extend(score::BOXED.map(|(t, n)| (late + t, Note::Sound(n))));
                q.next.push((late + score::SITS.0, Note::Clock));
                continue;
            }
            // What he really said was cut.
            q.next.extend([(1.25, Note::Bleep), (1.75, Note::Bleep)]);
            let n = tries(&g, &round);
            let pick = if hurls(golfer.style, *feeling, g.way) { 2 } else { [0, 3, 1, 5, 6, 4][n as usize % 6] };
            let (what, much) = golfer.fines[pick % golfer.fines.len()].clone();
            if q.fined.0 != round.id {
                q.fined = (round.id, 0);
            }
            q.fined.1 += much;
            let total = q.fined.1;
            q.next.push((2.1, Note::Fine { what, much, total }));
        }
    }
    // The rude message she answers.
    let now = hud.speech.as_ref().map_or("", |s| s.1.as_str());
    if now != said.as_str() {
        *said = now.into();
        if let Some((rude, _)) = golfer.chat.rude.iter().find(|r| r.1 == now) {
            q.next.push((0.0, Note::Chat { name: "anon_4417".into(), text: rude.clone(), rude: true }));
        }
    }
}

/// Shows what waits, and lets it rise and fade.
fn float(
    mut commands: Commands,
    time: Res<Time>,
    (theme, me): (Option<Res<Theme>>, Res<Profile>),
    (hud, game): (Res<crate::app::Hud>, Option<Res<Game>>),
    mut q: ResMut<Queue>,
    mut sounds: MessageWriter<Play>,
    mut shown: Query<(Entity, &mut Floats, &mut UiTransform)>,
    mut under: Local<f32>,
) {
    let Some(t) = theme else { return };
    let dt = time.delta_secs();
    // Hearts leave the score card free.
    let card = game.is_some_and(|g| g.stage == Stage::HoleOver);
    if card {
        q.next.retain(|(_, n)| !matches!(n, Note::Heart(_)));
    }
    // Upright the numbers of a measured shot stand where the chat is.
    let numbers = t.tall
        && matches!(hud.stage, Stage::Rest | Stage::Aim)
        && hud.last.is_some_and(|l| l.measured.is_some() && l.club != Club::Putter);
    // And so does the lesson, which is there to be read. Nor is there room for both on a short screen while somebody
    // speaks: it would lie over the flag and the golfer.
    let quiet = numbers || t.tall && (hud.lesson.is_some() || t.high() < 900.0 && hud.speech.is_some());
    if quiet {
        q.next.retain(|(_, n)| !matches!(n, Note::Chat { .. }));
    }
    // Upright what is said stands in the place of the chat, whichever of them came first.
    let low = if t.tall && hud.speech.is_some() { 58.0 } else { 0.0 };
    *under += (low - *under) * (1.0 - (-dt * 14.0).exp());
    for (e, mut f, mut u) in &mut shown {
        f.age += dt;
        let k = f.age / f.life;
        if k >= 1.0 || hud.paused || quiet && f.chat || (card && f.sway > 0.0) {
            commands.entity(e).try_despawn();
            continue;
        }
        let pop = (f.age / 0.18).clamp(0.0, 1.0);
        let gone = 1.0 - smooth((k - 0.86) / 0.14);
        u.scale =
            Vec2::splat((if t.calm { 1.0 } else { 0.6 + 0.4 * smooth(pop) }) * if f.age < 0.0 { 0.0 } else { gone.max(0.01) });
        let x = if f.slip { -460.0 * (1.0 - smooth(f.age / 0.35)) } else { (f.age * 2.4 + f.sway * 9.0).sin() * 10.0 * f.sway };
        f.lift += (f.up - f.lift) * (1.0 - (-dt * 14.0).exp());
        u.translation = Val2::px(x, -f.rise * k - f.lift + if f.chat { *under } else { 0.0 });
        if f.slip {
            u.rotation = Rot2::degrees(-2.5);
        }
    }
    let mut due = vec![];
    q.next.retain_mut(|(wait, n)| {
        *wait -= dt;
        if *wait <= 0.0 {
            due.push(n.clone());
        }
        *wait > 0.0
    });
    // Each message pushes the older ones up.
    let few = t.small || t.tall;
    let line = if few { 36.0 } else { 42.0 };
    let mut fresh = 0.0;
    for n in due {
        let floats = |life: f32, rise: f32, sway: f32, slip: bool| {
            (
                Floats { age: 0.0, life, rise, sway, slip, ..default() },
                UiTransform::from_scale(Vec2::ZERO),
                bevy::picking::Pickable::IGNORE,
                GlobalZIndex(6),
            )
        };
        match n {
            Note::Chat { name, text: says, rude } => {
                let mut first = true;
                for (_, mut f, _) in shown.iter_mut().filter(|x| x.1.chat) {
                    first = false;
                    f.up += line;
                    // On a phone there is room for two, between the notices and the slope, or upright under the score.
                    if few && f.up > line * 1.5 {
                        f.age = f.age.max(f.life - 0.3);
                    }
                }
                let low = if t.small { 37 } else { 27 };
                let place = if t.tall {
                    Node { left: px(t.left()), bottom: px(t.high() - t.rim.top - 138.0 - 2.0 * line), ..row(0.0) }
                } else {
                    Node { left: px(t.left() + 22.0), bottom: percent(low), ..row(0.0) }
                };
                let place = pinned(place);
                let (mut f, u, i, z) = floats(4.2, 0.0, 0.0, false);
                f.chat = true;
                // The older ones make room first.
                f.age = if first { 0.0 } else { -0.18 };
                (f.up, f.lift) = (fresh * line, fresh * line);
                fresh += 1.0;
                commands.spawn((f, u, i, z, place)).with_children(|p| {
                    let mut e = p.spawn((
                        Node { padding: UiRect::axes(px(14), px(7)), border_radius: round(18.0), ..row(8.0) },
                        BackgroundColor(if rude { fade(0x5A2330, 0.80) } else { fade(INK, 0.62) }),
                    ));
                    if t.tall {
                        // The tag of the flag gives way to it.
                        e.insert(crate::ui::hud::Firm);
                    }
                    e.with_children(|p| {
                        text(p, &t, name, SMALL, Face::Heavy, hue(if rude { 0xFF9C94 } else { SUN }));
                        let e = text(p, &t, says, SMALL + 1.0, Face::Semi, Color::WHITE);
                        p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                    });
                });
            }
            Note::Heart(r) => {
                // Upright along the edge, where the golfer is not.
                let (off, low) = if t.tall { (r * 44.0, 34) } else { (26.0 + r * 110.0, 26) };
                let place = if t.tall && me.settings.left_handed {
                    Node { left: px(t.left() + off), bottom: percent(low), ..row(0.0) }
                } else {
                    Node { right: px(t.right() + off), bottom: percent(low), ..row(0.0) }
                };
                let place = pinned(place);
                let c = [CORAL, 0xFF3F7D, SUN][(r * 29.0) as usize % 3];
                // Upright they are gone below the tags.
                let rise = t.size.y * if t.tall { 0.20 } else { 0.32 };
                commands.spawn((floats(2.4 + r, rise, 0.5 + r, false), place)).with_children(|p| {
                    icon(p, &t, Icon::Heart, 24.0 + r * 16.0, hue(c));
                });
            }
            Note::Sound(name) => _ = sounds.write(Play(name)),
            Note::Clock => {
                let place =
                    pinned(Node { width: percent(100), top: percent(20), justify_content: JustifyContent::Center, ..row(0.0) });
                commands.spawn((floats(score::SITS.1 - score::SITS.0 + 0.5, 0.0, 0.0, false), place)).with_children(|p| {
                    p.spawn((
                        Node {
                            padding: UiRect::axes(px(24), px(10)),
                            border: UiRect::all(px(3)),
                            border_radius: round(8.0),
                            align_items: AlignItems::Center,
                            ..col(0.0)
                        },
                        BackgroundColor(hue(0x0B0B0D)),
                        BorderColor::all(hue(0x3A3D45)),
                    ))
                    .with_children(|p| {
                        text(p, &t, "PENALTY BOX", SMALL, Face::Heavy, Color::WHITE);
                        let e = text(p, &t, "2:00", HEAD, Face::Heavy, hue(0xFF8A2A));
                        p.commands_mut().entity(e).insert(Counts(0.0));
                    });
                });
            }
            Note::Bleep => {
                sounds.write(Play("ui_back"));
                let place =
                    pinned(Node { width: percent(100), top: percent(33), justify_content: JustifyContent::Center, ..row(0.0) });
                commands.spawn((floats(0.42, 0.0, 0.0, false), place)).with_children(|p| {
                    p.spawn((
                        Node { padding: UiRect::axes(px(26), px(8)), border_radius: round(6.0), ..row(0.0) },
                        BackgroundColor(hue(0x0B0B0D)),
                    ))
                    .with_children(|p| {
                        text(p, &t, "BLEEP", HEAD, Face::Heavy, Color::WHITE);
                    });
                });
            }
            Note::Fine { what, much, total } => {
                sounds.write(Play("ui_go"));
                let place = pinned(Node { left: px(t.left()), top: percent(55), ..row(0.0) });
                commands.spawn((floats(2.7, 0.0, 0.0, true), place)).with_children(|p| {
                    p.spawn((
                        Node {
                            padding: UiRect::axes(px(20), px(14)),
                            border: UiRect::left(px(7)),
                            max_width: px(320),
                            ..col(3.0)
                        },
                        paper(),
                        BorderColor::all(hue(CORAL)),
                    ))
                    .with_children(|p| {
                        text(p, &t, "TOUR OFFICE", SMALL, Face::Heavy, hue(CORAL));
                        text(p, &t, what, LEAD, Face::Bold, hue(INK));
                        p.spawn(row(14.0)).with_children(|p| {
                            text(p, &t, format!("Fine ${much}"), HEAD, Face::Slant, hue(INK));
                            text(p, &t, format!("${total} today"), SMALL, Face::Semi, hue(MUTED));
                        });
                    });
                });
            }
        }
    }
}

/// Seconds a clock over the picture has run.
#[derive(Component)]
struct Counts(f32);

/// Two minutes in the time he has for them.
fn count_down(time: Res<Time>, mut all: Query<(&mut Counts, &mut Text)>) {
    for (mut c, mut text) in &mut all {
        c.0 += time.delta_secs();
        let left = (120.0 * (1.0 - c.0 / (score::SITS.1 - score::SITS.0)).max(0.0)).ceil() as u32;
        let now = format!("{}:{:02}", left / 60, left % 60);
        if text.0 != now {
            text.0 = now;
        }
    }
}

#[derive(Component)]
pub struct Dream;
#[derive(Component)]
struct Rolls;

/// Gran's kitchen, where every putt drops: a small picture beside him before a putt that matters.
fn dream(
    mut commands: Commands,
    (game, now): (Option<Res<Game>>, Option<Res<Round>>),
    theme: Option<Res<Theme>>,
    mut shown: Query<(Entity, &mut UiTransform), (With<Dream>, Without<Rolls>)>,
    mut ball: Query<&mut Node, With<Rolls>>,
) {
    let (Some(g), Some(now), Some(t)) = (game, now, theme) else {
        shown.iter().for_each(|(e, _)| commands.entity(e).try_despawn());
        return;
    };
    let on = g.stage == Stage::Aim
        && (DREAM.0..DREAM.1).contains(&g.clock)
        && now.players[now.turn].golfer == "crappy"
        && !now.real()
        && matters(&g, &now);
    if !on {
        shown.iter().for_each(|(e, _)| commands.entity(e).try_despawn());
        return;
    }
    let u = g.clock - DREAM.0;
    let k = smooth(u / 0.35) * smooth((DREAM.1 - g.clock) / 0.3);
    for (_, mut x) in &mut shown {
        let size = if t.small { 0.70 } else { 1.0 };
        x.scale = Vec2::splat(size * if t.calm { 1.0 } else { k.max(0.02) });
    }
    for mut n in &mut ball {
        // Along the table, and into the cup.
        let r = smooth((u - 0.7) / 1.3);
        n.left = px(24.0 + 186.0 * r);
        n.top = px(if u > 2.0 { 131.0 + ((u - 2.0) * 90.0).min(16.0) } else { 131.0 });
    }
    if !shown.is_empty() {
        return;
    }
    let s = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        pinned(Node { left: px(x), top: px(y), width: px(w), height: px(h), border_radius: round(r), ..default() })
    };
    // On a phone between the number of the shot and what is said about the slope. It shrinks to its middle.
    let (left, top) = if t.tall {
        // In the place of what he says.
        (t.left(), px(t.rim.top + 92.0))
    } else if t.small {
        (t.left() - 30.0, px(t.rim.top + 87.0))
    } else {
        (t.left() + 26.0, percent(20))
    };
    let place = pinned(Node { left: px(left), top, ..col(0.0) });
    commands
        .spawn((
            Dream,
            place,
            UiTransform { scale: Vec2::splat(0.02), ..default() },
            GlobalZIndex(6),
            bevy::picking::Pickable::IGNORE,
        ))
        .with_children(|p| {
            // Upright half as large, with the words beside it.
            let (card, half) = if t.tall {
                (Node { width: px(t.size.x - 2.0 * t.edge - 92.0), ..row(12.0) }, Vec2::new(-78.3, -52.2))
            } else {
                (col(6.0), Vec2::ZERO)
            };
            let corner = round(if t.tall { 24.0 } else { 34.0 });
            p.spawn((Node { padding: UiRect::all(px(9)), border_radius: corner, ..card }, paper())).with_children(|p| {
                let margin = UiRect::axes(px(half.x), px(half.y));
                p.spawn((
                    Node {
                        width: px(270),
                        height: px(180),
                        margin,
                        flex_shrink: 0.0,
                        border_radius: round(26.0),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    UiTransform::from_scale(Vec2::splat(if t.tall { 0.42 } else { 1.0 })),
                    slope(0xFFE9B8, 0xF9C98A),
                ))
                .with_children(|p| {
                    // Window with hills and sun, curtains, a clock, the table.
                    p.spawn((s(84.0, 16.0, 104.0, 74.0, 8.0), BackgroundColor(hue(WHITE))));
                    p.spawn((s(90.0, 22.0, 92.0, 62.0, 4.0), slope(0x8FD3F5, 0xDDF3E4)));
                    p.spawn((s(146.0, 28.0, 22.0, 22.0, 11.0), BackgroundColor(hue(SUN))));
                    p.spawn((s(90.0, 66.0, 92.0, 18.0, 4.0), BackgroundColor(hue(0x79B84F))));
                    p.spawn((s(134.0, 20.0, 4.0, 66.0, 0.0), BackgroundColor(hue(WHITE))));
                    p.spawn((s(74.0, 12.0, 24.0, 80.0, 10.0), BackgroundColor(hue(0xE8685C))));
                    p.spawn((s(174.0, 12.0, 24.0, 80.0, 10.0), BackgroundColor(hue(0xE8685C))));
                    p.spawn((s(222.0, 24.0, 30.0, 30.0, 15.0), BackgroundColor(hue(WHITE))));
                    p.spawn((s(236.0, 30.0, 2.5, 11.0, 1.0), BackgroundColor(hue(INK))));
                    // Kettle on the stove.
                    p.spawn((s(14.0, 96.0, 50.0, 48.0, 4.0), BackgroundColor(hue(0xE4E0D6))));
                    p.spawn((s(22.0, 70.0, 32.0, 27.0, 12.0), BackgroundColor(hue(0x1F8F8A))));
                    p.spawn((s(50.0, 74.0, 13.0, 6.0, 3.0), BackgroundColor(hue(0x1F8F8A))));
                    p.spawn((s(33.0, 64.0, 10.0, 7.0, 4.0), BackgroundColor(hue(INK))));
                    // The table with a pie, and the cup at its end.
                    p.spawn((s(0.0, 144.0, 270.0, 40.0, 0.0), slope(0xB9743C, 0x8F5427)));
                    p.spawn((s(100.0, 121.0, 62.0, 12.0, 6.0), BackgroundColor(hue(0xDFA04A))));
                    p.spawn((s(107.0, 112.0, 48.0, 14.0, 9.0), BackgroundColor(hue(0xF3C46E))));
                    p.spawn((s(208.0, 141.0, 22.0, 7.0, 4.0), BackgroundColor(hue(0x3A1F0E))));
                    p.spawn((s(218.0, 98.0, 3.0, 45.0, 0.0), BackgroundColor(hue(WHITE))));
                    p.spawn((s(221.0, 98.0, 22.0, 13.0, 2.0), BackgroundColor(hue(CORAL))));
                    p.spawn((Rolls, s(24.0, 131.0, 13.0, 13.0, 7.0), BackgroundColor(hue(WHITE))));
                });
                p.spawn(Node { justify_content: JustifyContent::Center, flex_shrink: 1.0, ..row(8.0) }).with_children(|p| {
                    icon(p, &t, Icon::Heart, 16.0, hue(CORAL));
                    text(p, &t, "Calm: a steadier putt", SMALL + 1.0, Face::Bold, hue(INK));
                });
            });
            // Two bubbles lead down to his head. Upright it is right under the card.
            if t.tall {
                return;
            }
            p.spawn((
                Node { width: px(26), height: px(18), border_radius: round(12.0), margin: UiRect::left(px(150)), ..default() },
                paper(),
            ));
            p.spawn((
                Node { width: px(14), height: px(10), border_radius: round(7.0), margin: UiRect::left(px(176)), ..default() },
                paper(),
            ));
        });
}

fn clear(mut commands: Commands, all: Query<Entity, Or<(With<Floats>, With<Dream>, With<Stood>)>>, mut q: ResMut<Queue>) {
    all.iter().for_each(|e| commands.entity(e).try_despawn());
    q.next.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::director::stands;

    const ROOM: f32 = 5.0;

    /// Whatever the round, all ways come before one comes again.
    #[test]
    fn no_way_comes_twice_too_soon() {
        for seed in 0..60 {
            for ways in 1..7 {
                let row: Vec<u32> = (0..24).map(|n| turn_of(seed, n, ways)).collect();
                for some in row.windows(ways as usize) {
                    assert!((0..ways).all(|w| some.contains(&w)), "seed {seed}: {some:?} of {ways}");
                }
            }
        }
    }

    #[test]
    fn own_people_and_props_keep_out_of_the_way() {
        let all = fairwhirl_content::golfers::golfers();
        for g in &all {
            for hole in 0..18 {
                for (what, side, ahead) in layout(g, hole) {
                    assert!(ahead <= 0.0, "{what:?} is ahead of the ball");
                    // People keep the room everybody keeps; a prop only leaves the swing alone.
                    let room = if matches!(what, Thing::Fan(..) | Thing::Boards) { ROOM } else { 2.0 };
                    assert!(side.abs() >= room, "{what:?} is {side} m from the line");
                }
            }
        }
    }

    /// Nobody's face is behind the head of somebody else when the camera comes round to the golfer.
    #[test]
    fn own_people_show_their_faces() {
        for g in &fairwhirl_content::golfers::golfers() {
            for hole in 0..18 {
                let all: Vec<(Thing, Vec2)> = layout(g, hole).into_iter().map(|(t, x, y)| (t, Vec2::new(x, y))).collect();
                let people: Vec<_> = all.iter().filter(|a| matches!(a.0, Thing::Fan(..))).collect();
                for t in [0.0, 1.5, 3.0] {
                    let eye = after_shot(t);
                    for (i, a) in people.iter().enumerate() {
                        for b in &people[..i] {
                            let (p, q) = (a.1 - eye, b.1 - eye);
                            let apart = p.angle_to(q).abs() * p.length().min(q.length());
                            // On the other side they are never in that picture.
                            let seen = a.1.x < 0.0 && b.1.x < 0.0;
                            assert!(
                                !seen || apart > 0.4,
                                "{} hole {hole} at {t}: {apart:.2} m between {:?} and {:?}",
                                g.id,
                                a.0,
                                b.0
                            );
                            let near = a.1.distance(b.1);
                            assert!(near > 0.8, "{} hole {hole}: {:?} is {near:.2} m from {:?}", g.id, a.0, b.0);
                        }
                    }
                }
            }
        }
    }

    /// Everybody and everything around a ball at `from` that is played towards `to`.
    fn around(map: &HoleMap, all: &[Golfer], hole: usize, from: DVec2, to: DVec2) -> (usize, usize) {
        let ball = Vec3::new(from.x as f32, map.height(from.x, from.y) as f32, from.y as f32);
        let d = (to - from).normalize().as_vec2();
        let (f, r) = (Vec3::new(d.x, 0.0, d.y), Vec3::new(-d.y, 0.0, d.x));
        let (mut wanted, mut placed) = (0, 0);
        for (g, hand) in all.iter().flat_map(|g| [(g, 1.0), (g, -1.0)]) {
            for (what, side, ahead) in layout(g, hole) {
                let person = matches!(what, Thing::Fan(..) | Thing::Boards);
                wanted += 1;
                let Some(p) = settle(map, ball, f, r * hand, side, ahead, person) else { continue };
                placed += 1;
                let q = p - ball;
                let at = DVec2::new(p.x as f64, p.z as f64);
                let what = format!("hole {} {} {what:?} at {q}", hole + 1, g.id);
                // Never ahead of the ball, so never on the line or before the camera behind the player.
                assert!(q.dot(f) < 0.01, "ahead: {what}");
                assert!(q.dot(r).abs() > if person { ROOM } else { 1.95 }, "too close: {what}");
                assert!(!in_way(from, to, at, ROOM as f64, 0.1), "in the way: {what}");
                assert!(!before_tee(map, ball, at), "before the tee: {what}");
                if what.contains("Light") {
                    let (back, side, _, fov) = stands(false, 1.78);
                    let (deep, across) = (q.dot(f) + back, q.dot(r * hand) - side);
                    let wide = (fov * 0.5).tan() * 20.0 / 9.0;
                    assert!(across - 0.35 > wide * (deep + 0.35), "in the picture: {what}");
                }
            }
        }
        (wanted, placed)
    }

    #[test]
    fn own_people_and_props_leave_every_shot_free() {
        let all = fairwhirl_content::golfers::golfers();
        for course in fairwhirl_content::courses() {
            for (i, hole) in course.holes.iter().enumerate() {
                for pin in 0..hole.green.pins.len() {
                    let map = HoleMap::new(hole, fairwhirl_content::hole_seed(&course, i), pin);
                    let (mut wanted, mut placed) = (0, 0);
                    let mut add = |x: (usize, usize)| (wanted, placed) = (wanted + x.0, placed + x.1);
                    for tee in map.land.tees() {
                        for to in map.tee_targets() {
                            add(around(&map, &all, i, tee.at, to));
                        }
                    }
                    // Along the hole, up to the green, on the line and beside it.
                    for left in [220.0, 150.0, 90.0, 40.0, 8.0] {
                        for off in [-16.0, 0.0, 16.0] {
                            let from = map.land.axis().at((map.length() - left).max(30.0)) + DVec2::new(off, 0.0);
                            add(around(&map, &all, i, from, map.pin));
                        }
                    }
                    assert!(placed * 3 > wanted, "hole {}: only {placed} of {wanted} find a place", i + 1);
                }
            }
        }
    }
}
