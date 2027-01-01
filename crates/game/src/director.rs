// SPDX-License-Identifier: Apache-2.0
//! Chooses where the camera stands: address, flight, landing, green, flyover
//! and replays.

use crate::{
    app::{Book, Hud, Profile, Round, Screen, Stage},
    camera::{Eye, FOV, at_once},
    eyes,
    people::{act, cut},
    play::{Feeling, Game, Live, Moment, Motion},
    room::{Body, Room},
    turn::OPEN,
    world::Loaded,
};
use bevy::prelude::*;
use fairwhirl_content::{HoleMap, course::RANGE_AT, golfers::Golfer};
use fairwhirl_core::{
    BallEvent, Club, Ground, Surface,
    bests::Size,
    round::{Outcome, Putting},
};

/// A place to look from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: Vec3,
    pub look: Vec3,
    pub fov: f32,
}

impl View {
    /// Where `p` is in a picture of this shape, -1 to 1 to the right and up. None behind the camera.
    pub fn sees(&self, p: Vec3, wide: f32) -> Option<Vec2> {
        let q = Transform::from_translation(self.eye).looking_at(self.look, Vec3::Y).to_matrix().inverse().transform_point3(p);
        let k = (lens(self.fov, wide) * 0.5).tan() * -q.z;
        (q.z < -0.05).then(|| Vec2::new(q.x / (k * wide), q.y / k))
    }
}

impl Default for View {
    fn default() -> Self {
        Self { eye: Vec3::new(0.0, 20.0, 5.0), look: Vec3::ZERO, fov: FOV }
    }
}

#[derive(Resource, Default)]
pub struct Director {
    now: View,
    /// How far the middle of the lens is from that of the picture, and how far it should be.
    shift: f32,
    line: f32,
    /// What was seen from where the last ball was hit.
    post: Option<View>,
    /// Where the camera wanted to be a frame ago, and the ball it follows.
    goal: View,
    ball: Option<Vec3>,
    /// The kind of view, so a change of kind cuts instead of gliding.
    kind: Kind,
    shake: f32,
    clock: f32,
    /// A fixed view for pictures.
    pub hold: Option<View>,
    /// The golfer of the menus stands still for a picture: degrees turned, the face, and whether the lamp is out.
    pub posed: Option<(f32, [f32; 11], bool)>,
    /// The golfer looks up from the ball at address: degrees from the line of play, and a face.
    pub gaze: Option<(f32, [f32; 11])>,
    /// The view behind the menus.
    pub menu: Option<View>,
    land: Option<View>,
    /// Where a ball will be watched from as it comes down, and where that is.
    next: Option<(Vec3, View)>,
    /// Seconds a ball is on its way: it has to stay well inside the picture.
    keeps: Option<f32>,
    /// What was shown last, and what it would have been without the turn that kept the ball inside.
    loose: Option<(View, View)>,
    sun: Vec3,
    /// Metres tall, the golfer whose turn it is.
    tall: f32,
    pub aspect: f32,
    /// Where the caddie comes to celebrate.
    pub friend: Option<Vec3>,
    /// The golfer's hips, and how far the close picture has gone after them.
    hips: Option<Vec3>,
    helper: Option<Vec3>,
    /// How far the close picture has gone along with the golfer, and how long round them.
    round: (Vec3, f32),
    after: Vec3,
    /// Seconds a landed ball has been out of sight.
    blind: f32,
    /// The camera at the landing went to another place for it.
    moved: bool,
    /// Where the people stand who are not used to this golfer, and a look at them if a move has one and it is free.
    pub shocked: Option<Vec3>,
    pub aside: Option<View>,
    /// How fast time runs.
    pace: f32,
    /// It went along with a putt, past the golfer.
    went: bool,
    /// The way after a real ball.
    rail: Option<eyes::Rail>,
    /// Which of the ways the pass over this hole takes.
    way: Option<usize>,
}

/// A soft lamp beside the camera for close views against the sun.
#[derive(Component)]
struct Lamp;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    None,
    Fly,
    Address,
    Above,
    Green,
    Follow,
    Landing,
    Rest,
    Replay(u8),
    Card,
    /// Somebody else, in the middle of a move.
    Aside,
    /// After a real ball.
    Real,
}

impl Director {
    /// The ground trembles.
    pub fn jolt(&mut self, by: f32) {
        self.shake = self.shake.max(by);
    }
    #[cfg(test)]
    pub fn shakes(&self) -> bool {
        self.shake > 0.0
    }
    /// Whether the camera is close to a golfer after a shot.
    pub fn on_golfer(&self) -> bool {
        matches!(self.kind, Kind::Rest | Kind::Card)
    }
    /// Whether the camera goes after a real ball that was not putted.
    pub fn after_ball(&self) -> bool {
        self.kind == Kind::Real && self.rail.as_ref().is_some_and(|r| !r.putt)
    }
    pub fn after_putt(&self) -> bool {
        self.kind == Kind::Real && self.rail.as_ref().is_some_and(|r| r.putt)
    }
    /// What the picture shows now.
    pub fn shown(&self) -> View {
        self.now
    }
}

pub struct DirectorPlugin;

impl Plugin for DirectorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Director>()
            .init_resource::<eyes::Moves>()
            .add_plugins(bevy::render::extract_resource::ExtractResourcePlugin::<eyes::Moves>::default())
            .add_systems(PostUpdate, (direct, eyes::moves, lamp).chain().before(TransformSystems::Propagate));
    }
}

fn lamp(
    mut commands: Commands,
    d: Res<Director>,
    eye: Query<(Entity, &Transform), With<Eye>>,
    mut lamps: Query<&mut PointLight, With<Lamp>>,
) {
    let Ok((e, t)) = eye.single() else { return };
    let Ok(mut l) = lamps.single_mut() else {
        let light = PointLight { intensity: 0.0, range: 9.0, radius: 0.4, color: Color::srgb(1.0, 0.95, 0.88), ..default() };
        commands.spawn((Lamp, light, Transform::from_xyz(-0.7, 0.7, 0.0), ChildOf(e)));
        return;
    };
    let close = matches!(d.kind, Kind::Rest | Kind::Card);
    let against = (t.forward().dot(d.sun) + 0.35).clamp(0.0, 1.0);
    // A party is seen from further away.
    let far = if d.friend.is_some() { 3.0 } else { 1.0 };
    let want = match d.menu {
        _ if d.posed.is_some_and(|p| p.2) => 0.0,
        Some(_) => 2.6e6 * against.max(0.35),
        None if close => 1.6e6 * against * far,
        None => 0.0,
    };
    if l.intensity != want {
        l.intensity = want;
    }
}

fn above(map: &HoleMap, p: Vec3, by: f32) -> Vec3 {
    let g = map.height(p.x as f64, p.z as f64) as f32;
    let sea = if map.land.has_sea() { 0.0 } else { f32::MIN };
    Vec3::new(p.x, p.y.max(g.max(sea) + by), p.z)
}

/// How much of leaves and walls is around the camera and on its way to what it looks at. Nothing is best.
fn shut(map: &HoleMap, look: Vec3, eye: Vec3) -> f32 {
    let far = eye.distance(look).max(0.1);
    let leaves = |p: Vec3| map.twigs(p.as_dvec3()) as f32;
    let steps = (far / 0.3).ceil() as usize;
    // Whoever is looked at may stand in the leaves.
    let way = (1..steps).filter(|i| *i as f32 * 0.3 > 0.7).map(|i| leaves(look.lerp(eye, i as f32 / steps as f32)));
    let wall = map.wall(look.as_dvec3(), eye.as_dvec3()).is_some();
    leaves(eye) * 4.0 + way.sum::<f32>() * 0.5 + if wall { 20.0 } else { 0.0 }
}

/// How much of the picture leaves close to the camera fill, 0 to 1, for a camera that looks at `look`.
fn dark(map: &HoleMap, look: Vec3, eye: Vec3) -> f32 {
    let ahead = (look - eye).normalize_or(Vec3::NEG_Z);
    let side = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = side.cross(ahead);
    let rays =
        [(0.0, 0.0), (0.45, 0.0), (-0.45, 0.0), (0.9, 0.1), (-0.9, 0.1), (0.3, -0.35), (-0.3, -0.35), (0.3, 0.4), (-0.3, 0.4)];
    let full = |r: &&(f32, f32)| {
        let way = ahead + side * r.0 + up * r.1;
        [0.35, 0.8, 1.4].iter().any(|far| map.twigs((eye + way * *far).as_dvec3()) > 0.0)
    };
    rays.iter().filter(full).count() as f32 / rays.len() as f32
}

/// Clear of leaves and walls: the nearest free place to `eye`, lower, closer, a little round or higher, over the top of a
/// bush too. Deep in a thicket the one with the least before it.
fn clear(map: &HoleMap, look: Vec3, eye: Vec3) -> Vec3 {
    clear_with(map, look, eye, None)
}

/// How much of whoever stands at `foot` is behind leaves, 0 to 1. Leaves they stand in themselves do not count.
fn covered(map: &HoleMap, eye: Vec3, foot: Vec3) -> f32 {
    let hidden = |up: &&f32| {
        let p = foot + Vec3::Y * **up;
        let far = eye.distance(p);
        (3..(far / 0.3) as usize).any(|i| map.twigs(p.lerp(eye, i as f32 * 0.3 / far).as_dvec3()) > 0.0)
    };
    [0.4, 0.8, 1.2, 1.6].iter().filter(hidden).count() as f32 / 4.0
}

/// The same for a picture in which a ball must be seen, and whoever stands at it.
fn clear_with(map: &HoleMap, look: Vec3, eye: Vec3, ball: Option<(Vec3, Vec3)>) -> Vec3 {
    let hidden =
        |eye: Vec3| ball.map_or(0.0, |(b, foot)| if sees(map, eye, b) { 0.0 } else { 4.5 } + covered(map, eye, foot) * 6.0);
    let shut = |map: &HoleMap, look: Vec3, eye: Vec3| shut(map, look, eye) + dark(map, look, eye) * 7.0 + hidden(eye);
    let now = shut(map, look, eye);
    if now <= 0.0 {
        return eye;
    }
    let from = eye - look;
    let mut best = (now + 2.0, eye);
    for near in [1.0, 0.85, 0.7, 0.55, 0.45] {
        // At the ball it stays behind the player. Later it goes round rather than up: nobody wants to see the top of a head.
        for turn in [0.0f32, 0.12, -0.12, 0.25, -0.25, 0.4, -0.4, 0.6, -0.6, 0.9, -0.9, 1.3, -1.3, 1.8, -1.8] {
            if turn.abs() > 1.0 && ball.is_some() {
                break;
            }
            for up in [0.0f32, -0.3, -0.6, 0.5, 1.0, 1.7, 2.5, 3.5, 4.5] {
                let high = if ball.is_none() { up.max(0.0) * 0.7 } else { 0.0 };
                let cost = (1.0 - near) * 3.0 + turn.abs() * 1.5 + up.abs() * 0.5 + high;
                if cost >= best.0 {
                    continue;
                }
                let p = above(map, look + Quat::from_rotation_y(turn) * from * near + Vec3::Y * up, 0.9);
                let all = cost + shut(map, look, p);
                if all < best.0 {
                    best = (all, p);
                }
            }
        }
    }
    best.1
}

/// The camera behind the ball for a full shot and for a putt: metres back, to the side and up, and the angle of view.
const ADDRESS: [(f32, f32, f32, f32); 2] = [(4.0, 0.28, 1.60, FOV), (3.75, 0.60, 1.50, 0.80)];
/// The same for upright pictures: right behind the ball, so that ball, target and flag are above each other.
const UPRIGHT: [(f32, f32, f32, f32); 2] = [(4.2, 0.0, 1.60, FOV), (4.0, 0.0, 1.55, 0.80)];
/// How far upright pictures look past the ball on the golfer's side, in radians, so that both are in them.
const ASIDE: [f32; 2] = [0.105, 0.10];

/// Whether a picture of this shape is held upright: whoever is in it stands in the middle, and the thumb has the lower part.
pub fn upright(wide: f32) -> bool {
    OPEN && wide < 0.8
}

/// Where the camera stands at address in a picture of this shape, see [`ADDRESS`].
pub fn stands(putt: bool, wide: f32) -> (f32, f32, f32, f32) {
    if upright(wide) { UPRIGHT[putt as usize] } else { ADDRESS[putt as usize] }
}

/// The way it looks, to the side the golfer looks to and ahead.
pub fn looks(putt: bool, wide: f32) -> Vec2 {
    let (back, side, ..) = stands(putt, wide);
    let on = if putt { 5.0 } else { 30.0 };
    let way = if upright(wide) { Vec2::new(-ASIDE[putt as usize], 1.0) } else { Vec2::new(-side, on + back) };
    way.normalize()
}

/// Units of the interface from side to side of an upright picture: phones, and tablets, which are wider.
pub fn across(wide: f32) -> f32 {
    if wide > 0.6 { 640.0 } else { 440.0 }
}
/// How many of them the thumb has below the ball.
pub const THUMB: f32 = 300.0;

/// How far below the middle the ball is at address, of the way to the lower edge.
fn low(wide: f32) -> f32 {
    if upright(wide) { 1.0 - 2.0 * THUMB * wide / across(wide) } else { 0.473 }
}

/// How far the camera has gone round the golfer `t` seconds after a shot, from the way of the shot.
pub fn turned(putt: bool, t: f32) -> f32 {
    // After a putt they stand more side on.
    if putt { 1.15 - t * 0.06 } else { 0.9 - t * 0.06 }
}

/// The first camera of a replay: metres to the right and ahead.
pub const REPLAY: (f32, f32) = (1.6, 4.2);

/// The angle of view on a screen of this shape: tall ones see the same width, very tall ones less, or people would be small.
pub fn lens(fov: f32, wide: f32) -> f32 {
    let most = if OPEN { 1.5 } else { 2.55 };
    if wide < 1.2 { 2.0 * ((fov * 0.5).tan() * (1.2 / wide).min(most)).atan() } else { fov }
}

pub fn address(g: &Game, turn: usize, left: bool, wide: f32) -> View {
    behind(&g.map, g.play(turn).ball.as_vec3(), g.aim_dir(), left, g.club == Club::Putter, wide)
}

/// On a short hole that drops one looks down on the green over the edge of the tee: metres higher than usual.
fn down_to_the_green(map: &HoleMap, ball: Vec3) -> f32 {
    let far = map.pin.distance(glam::DVec2::new(ball.x as f64, ball.z as f64)) as f32;
    if map.land.baked().is_none() || far > 210.0 || map.surface(ball.x as f64, ball.z as f64) != Surface::Tee {
        return 0.0;
    }
    let drop = (ball.y - map.height(map.pin.x, map.pin.y) as f32) / far.max(1.0);
    ((drop - 0.055) / 0.03).clamp(0.0, 1.0) * 1.3
}

/// Behind whoever plays the ball along `f`, in a picture of this shape.
pub fn behind(map: &HoleMap, ball: Vec3, f: Vec3, left: bool, putt: bool, wide: f32) -> View {
    let r = Vec3::new(-f.z, 0.0, f.x) * if left { -1.0 } else { 1.0 };
    let (back, side, up, fov) = stands(putt, wide);
    let high = if putt { 0.0 } else { down_to_the_green(map, ball) };
    let (back, up) = (back + high * 1.7, up + high);
    // A flag behind the golfer's head comes out beside it when the camera goes to the other side.
    let flag = Vec3::new(map.pin.x as f32, 0.0, map.pin.y as f32) - ball;
    let off = flag.dot(r).atan2(flag.dot(f));
    let more =
        if upright(wide) && !putt && (-0.175..0.0).contains(&off) { ((0.075 - off) * back - 0.42).clamp(0.0, 0.26) } else { 0.0 };
    let eye = above(map, ball - f * back + r * (side + more) + Vec3::Y * up, 1.05);
    let far = if putt { ball + f * 5.0 + Vec3::Y * 0.12 } else { ball + f * 30.0 - Vec3::Y * 1.0 };
    let far = if upright(wide) {
        let long = (far - eye).with_y(0.0).dot(f);
        (eye + f * long - r * long * (ASIDE[putt as usize] + more * 0.15)).with_y(far.y)
    } else {
        far
    };
    // Look along the slope a little, so greens above and below stay in view.
    let tilt = if putt { 0.0 } else { ((map.height(far.x as f64, far.z as f64) as f32 - ball.y) * 0.35).clamp(-3.0, 4.5) };
    let foot = ball - r * 0.75 - f * 0.15;
    let foot = foot.with_y(map.height(foot.x as f64, foot.z as f64) as f32);
    let mut v =
        View { eye: clear_with(map, ball - r * 0.4 + Vec3::Y * 1.1, eye, Some((ball, foot))), look: far + Vec3::Y * tilt, fov };
    if v.eye != eye {
        // Past a tree it looks from another side: whoever plays stays in the picture.
        let way = |eye: Vec3| (ball - eye).x.atan2((ball - eye).z);
        v.look = v.eye + Quat::from_rotation_y((way(v.eye) - way(eye)).sin() * 0.75) * (v.look - v.eye);
    }
    let v = over_the_edge(map, ball, v);
    // Feet stay above the panels at the bottom.
    let low = low(wide);
    if upright(wide) {
        return ball_in_picture(foot, put(v, ball, low, wide), low + 0.03, wide);
    }
    let v = ball_in_picture(ball, v, if putt { low + 0.045 } else { low }, wide);
    ball_in_picture(foot, v, low + 0.055, wide)
}

/// How far below the horizon `p` is seen, in radians.
fn below(eye: Vec3, p: Vec3) -> f32 {
    (eye.y - p.y).atan2((eye - p).with_y(0.0).length())
}

/// The same view, looking as far down as `pitch`.
fn pitched(v: View, pitch: f32) -> View {
    let far = (v.look - v.eye).with_y(0.0).length();
    View { look: v.look.with_y(v.eye.y - far * pitch.clamp(-1.3, 1.3).tan()), ..v }
}

/// The same view, turned up or down so that `p` is this far below the middle, of the way to the lower edge.
pub fn put(v: View, p: Vec3, low: f32, wide: f32) -> View {
    pitched(v, below(v.eye, p) - ((lens(v.fov, wide) * 0.5).tan() * low).atan())
}

/// On steep ground the ball would lie at the lower edge of the picture or under it: looks down a little more.
fn ball_in_picture(ball: Vec3, v: View, low: f32, wide: f32) -> View {
    let fov = if upright(wide) { lens(v.fov, wide) } else { v.fov };
    let pitch = below(v.eye, ball) - ((fov * 0.5).tan() * low).atan();
    if pitch > below(v.eye, v.look) { pitched(v, pitch) } else { v }
}

/// Goes up, and a little closer, until no edge of a bunker hides the ball, and keeps it at the same height of the picture.
fn over_the_edge(map: &HoleMap, ball: Vec3, v: View) -> View {
    if sees(map, v.eye, ball) {
        return v;
    }
    let tries = [1.0, 0.85, 0.7].into_iter().flat_map(|near| (0..14).map(move |i| (near, i as f32 * 0.25)));
    for (near, up) in tries {
        let eye = above(map, ball + (v.eye - ball) * near + Vec3::Y * up, 1.05);
        if sees(map, eye, ball) {
            let pitch = below(v.eye, v.look) + (below(eye, ball) - below(v.eye, ball)).max(0.0);
            return pitched(View { eye, ..v }, pitch);
        }
    }
    v
}

fn follow(map: &HoleMap, l: &Live, left: bool) -> View {
    let p = l.pos();
    let v = l.sim.ball.vel.as_vec3();
    let flat = Vec3::new(v.x, 0.0, v.z);
    let h = Vec3::new(l.heading.sin() as f32, 0.0, -l.heading.cos() as f32);
    let dir = if flat.length() > 2.0 { flat.normalize() } else { h };
    let putt = l.club == Club::Putter;
    if putt {
        // Past the golfer on the free side, then in behind the ball.
        let gone = (p - l.before.as_vec3()).with_y(0.0).length();
        let side = Vec3::new(-h.z, 0.0, h.x) * if left { -1.0 } else { 1.0 };
        let aside = side * (1.6 * (1.0 - (gone - 3.5) / 5.0).clamp(0.0, 1.0));
        let eye = above(map, p - dir * 2.6 + aside + Vec3::Y * 1.25, 0.8);
        return View { eye, look: p + dir * 1.6, fov: 0.80 };
    }
    // Near enough for a ball of real size.
    let t = l.sim.time as f32;
    let back = (3.5 + t * 3.0).min(8.0);
    let stands = |p: Vec3| above(map, p - dir * back + Vec3::Y * (1.1 + t * 0.5).min(2.2), 1.6);
    // Over the trees on the way.
    let over = |eye: Vec3| {
        let clear = |up: f32| [-2.0, 0.0, 2.0, 5.0, 9.0].iter().all(|on| free(map, eye + dir * *on + Vec3::Y * up));
        (0..9).map(|i| i as f32).find(|up| clear(*up)).unwrap_or(0.0)
    };
    // And over those it is about to come down on, in time.
    let soon = |i: usize| {
        let on = i as f32 * 0.1;
        let at = l.when.partition_point(|w| *w < t + on);
        l.way.get(at).filter(|_| t + on < l.land_time as f32).map_or(0.0, |p| over(stands(*p)) - (on - 0.3).max(0.0) * 5.0)
    };
    let mut eye = stands(p) + Vec3::Y * (1..8).map(soon).fold(over(stands(p)), f32::max);
    if !bare(map, eye) {
        // Between trees too tall for that: where the ball just came through, and while it goes through leaves itself
        // the camera waits before them.
        let came = &l.way[..l.when.partition_point(|w| *w <= t).min(l.way.len())];
        let from = |far: f32| came.iter().rev().filter(move |q| q.distance(p) >= back * far);
        let near = [1.0, 0.75, 0.5, 0.3].iter().filter_map(|k| from(*k).next()).chain(from(1.0));
        let mut near = near.flat_map(|q| [0.6, 0.3, 0.0].map(|up| above(map, *q + Vec3::Y * up, 0.7)));
        eye = near.find(|q| bare(map, *q)).unwrap_or(eye);
    }
    View { eye, look: p + dir * 10.0 - Vec3::Y * (t * 0.6).min(1.5), fov: 0.86 }
}

/// Upright: from a little behind the ball, as near as shows it above the controls and the target under the texts.
fn from_above(ball: Vec3, end: Vec3, wide: f32) -> View {
    let ahead = (end - ball).with_y(0.0);
    let (long, f) = (ahead.length().max(12.0), ahead.normalize_or(Vec3::NEG_Z));
    let from = |h: f32| {
        let v = View { eye: ball + Vec3::Y * h - f * h * 0.15, look: ball + f * long, fov: 0.80 };
        put(v, ball, low(wide) + 0.04, wide)
    };
    let fits = |v: &View| v.sees(end, wide).is_some_and(|p| p.y < 0.58);
    // From high up it comes down for as long as both are in: lower still they would be again, but side on.
    // Never so near that a head fills the picture.
    let heights = (4..70).rev().map(|i| i as f32 * 0.05 * long).filter(|h| *h >= 5.0);
    heights.map(from).take_while(fits).last().unwrap_or(from(3.5 * long))
}

/// How much of a picture leaves within ten metres fill, 0 to 1.
fn leafy(map: &HoleMap, v: &View, wide: f32) -> f32 {
    let turn = Transform::from_translation(v.eye).looking_at(v.look, Vec3::Y).rotation;
    let high = (lens(v.fov, wide) * 0.5).tan();
    let ray =
        |i: usize| turn * Vec3::new(((i % 5) as f32 * 0.45 - 0.9) * wide * high, ((i / 5) as f32 * 0.45 - 0.9) * high, -1.0);
    let full = |i: &usize| {
        let way = ray(*i).normalize();
        [0.0, 0.5, 1.0, 1.7, 2.5, 3.5, 5.0, 7.0, 10.0].iter().any(|far| map.twigs((v.eye + way * *far).as_dvec3()) > 0.0)
    };
    (0..25).filter(full).count() as f32 / 25.0
}

/// A view from above, out of the trees and over them: it looks the same way from farther off.
fn over_the_trees(map: &HoleMap, v: View, seen: [Vec3; 2], wide: f32) -> View {
    let (far, way) = (v.eye.distance(seen[0].midpoint(seen[1])), (v.eye - v.look).normalize_or(Vec3::Y));
    let mut best = (f32::MAX, v);
    for (i, more) in [0.0, 0.2, 0.45, 0.8, 1.3, 2.0].into_iter().enumerate() {
        let v = View { eye: v.eye + way * far * more, ..v };
        let behind = seen.iter().filter(|p| !sees(map, v.eye, **p)).count() as f32;
        let bad = leafy(map, &v, wide) * 10.0 + behind + i as f32 * 0.25;
        if bad < best.0 {
            best = (bad, v);
        }
        if best.0 <= i as f32 * 0.25 {
            break;
        }
    }
    best.1
}

/// The shot and its end from above.
fn over_the_shot(map: &HoleMap, ball: Vec3, end: Vec3, f: Vec3, wide: f32) -> View {
    let long = (end - ball).length().max(20.0);
    let mid = ball.lerp(end, 0.55);
    let v = View { eye: mid - f * long * 0.42 + Vec3::Y * long * 0.92, look: mid + f * long * 0.08, fov: 0.80 };
    // The end of a putt has no height.
    let end = end.with_y(map.height(end.x as f64, end.z as f64) as f32);
    let v = if upright(wide) { from_above(ball, end, wide) } else { v };
    over_the_trees(map, v, [ball, end], wide)
}

/// So far the range is played, metres.
const FIELD: f32 = 290.0;

/// The whole range as on a map, from the tee below to its last flags above.
fn whole_field(tee: Vec3, wide: f32) -> View {
    const TILT: f32 = 0.1;
    let (under, over) = if upright(wide) { (low(wide) + 0.04, 0.56) } else { (0.86, 0.86) };
    let back = ((lens(0.80, wide) * 0.5).tan() * under).atan() - TILT;
    let from = |h: f32| {
        let eye = tee + Vec3::new(0.0, h, -h * back.tan());
        View { eye, look: eye + Vec3::new(0.0, -h, -h * TILT.tan()), fov: 0.80 }
    };
    let fits = |v: &View| v.sees(tee + Vec3::NEG_Z * FIELD, wide).is_some_and(|p| p.y < over);
    let heights = (10..80).rev().map(|i| i as f32 * 0.05 * FIELD);
    heights.map(from).take_while(fits).last().unwrap_or(from(4.0 * FIELD))
}

/// Room for a camera: not over water, and not in a tree, a building or a wall.
fn free(map: &HoleMap, p: Vec3) -> bool {
    map.water(p.x as f64, p.z as f64).is_none() && clear_of(map, p)
}

/// Neither leaves nor a trunk where the camera is.
fn bare(map: &HoleMap, p: Vec3) -> bool {
    map.twigs(p.as_dvec3()) <= 0.0 && map.post(p.as_dvec3()).is_none()
}

/// Leaves close by would fill the picture too.
fn clear_of(map: &HoleMap, p: Vec3) -> bool {
    let q = p.as_dvec3();
    let (x, z) = (glam::DVec3::X, glam::DVec3::Z);
    let wall = |a, b| map.wall(a, b).is_some();
    map.twigs(q) <= 0.0
        && [x, -x, z, -z].iter().all(|d| map.twigs(q + *d) <= 0.0)
        && map.post(q).is_none()
        && !(wall(q - x * 0.5, q + x * 0.5) || wall(q - z * 0.5, q + z * 0.5) || wall(q + glam::DVec3::Y * 60.0, q))
}

/// Whether nothing stands between the camera and the ball: no slope, no edge of a bunker, no leaves, no wall.
pub fn sees(map: &HoleMap, eye: Vec3, ball: Vec3) -> bool {
    let ball = ball + Vec3::Y * 0.03;
    let far = (eye - ball).length();
    let steps = (far / 0.4).ceil().max(2.0) as usize;
    if map.wall(ball.as_dvec3(), eye.as_dvec3()).is_some() {
        return false;
    }
    (1..steps).all(|i| {
        let p = ball.lerp(eye, i as f32 / steps as f32);
        // Blades of grass, but not right at the ball.
        let grass = 0.15 * (far * i as f32 / steps as f32 / 1.5).min(1.0);
        p.y > map.height(p.x as f64, p.z as f64) as f32 + grass && map.leaves(p.as_dvec3()) <= 0.0
    })
}

/// The same without a twig in the way, but for those the ball lies under.
fn sees_well(map: &HoleMap, eye: Vec3, ball: Vec3) -> bool {
    let far = eye.distance(ball).max(0.1);
    let steps = (far / 0.4).ceil() as usize;
    let twigs = |i: usize| map.twigs(ball.lerp(eye, i as f32 / steps as f32).as_dvec3());
    sees(map, eye, ball) && (1..steps).filter(|i| far * *i as f32 / steps as f32 > 1.2).all(|i| twigs(i) <= 0.0)
}

/// The nearest place to `eye` from which the ball can be seen: higher, then round it, then closer or lower. Over
/// water, or past twigs, only when there is no other, as below a cliff. A ball deep in a bush is not seen from
/// anywhere: then from outside of the bush.
fn in_sight(map: &HoleMap, eye: Vec3, ball: Vec3) -> Vec3 {
    let from = eye - ball;
    let mut next: Option<(usize, Vec3)> = None;
    for near in [1.0, 0.7, 0.45, 0.3] {
        for turn in [0.0, 0.4, -0.4, 0.9, -0.9, 1.6, -1.6, 2.4, -2.4, 3.1] {
            for up in [0.0, 1.5, 3.0, 5.0, -1.5, -3.0, 8.0] {
                let room = if up < 0.0 { 0.7 } else { 1.5 };
                let p = above(map, ball + Quat::from_rotation_y(turn) * from * near + Vec3::Y * up, room);
                let wet = map.water(p.x as f64, p.z as f64).is_some();
                let bad = wet as usize
                    + !sees_well(map, p, ball) as usize * 3
                    + !sees(map, p, ball) as usize * 6
                    + !clear_of(map, p) as usize * 12;
                if bad == 0 {
                    return p;
                }
                if next.is_none_or(|n| bad < n.0) {
                    next = Some((bad, p));
                }
            }
        }
    }
    next.map_or(eye, |n| n.1)
}

/// The place nearest to `eye` with a free view of the ball where it is and where it stops, if there is one.
/// The ball does not rush past it faster than `swift`.
fn both_in_sight(map: &HoleMap, l: &Live, eye: Vec3, now: Vec3, end: Vec3, swift: f32) -> Option<Vec3> {
    let from = (eye - end).with_y(0.0).normalize_or(Vec3::Z);
    let reach = (now - end).with_y(0.0).length();
    let way = [0.0, 0.33, 0.67, 1.0].map(|k| above(map, now.lerp(end, k).with_y(f32::MIN), 0.02));
    for far in [9.0, 14.0, 6.0] {
        for turn in [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6, 2.3, -2.3, 3.1] {
            for up in [2.5, 5.0, 9.0] {
                let p = end + Quat::from_rotation_y(turn) * from * (far + reach * 0.4) + Vec3::Y * up;
                let p = above(map, p, 1.5);
                if free(map, p) && way.iter().all(|w| sees_well(map, p, *w)) && passes(l, p) < swift {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Whether the ball stops near the flag.
fn at_the_pin(map: &HoleMap, l: &Live) -> bool {
    l.end.xz().distance(map.pin) < 45.0
}

/// The flag, for a long shot in play on the screen that lands far from it: then the hole goes on beyond the ball.
fn onward(map: &HoleMap, l: &Live) -> Option<Vec3> {
    // One that comes down at the green is seen from there. One that runs up to it is not.
    let short = at_the_pin(map, l) && l.land.xz().distance(map.pin) < 60.0;
    let on = l.club != Club::Putter && l.measured.is_none() && !short;
    on.then(|| foot_of_the_flag(map))
}

/// A little above the ground, where a look at it is not stopped by grass.
fn foot_of_the_flag(map: &HoleMap) -> Vec3 {
    Vec3::new(map.pin.x as f32, map.height(map.pin.x, map.pin.y) as f32 + 1.0, map.pin.y as f32)
}

/// Looks at a ball so that the land beyond it stays in the picture, and the flag where there is room for both.
fn over_the_land(v: View, ball: Vec3, pin: Vec3, wide: f32) -> View {
    let half = (lens(v.fov, wide) * 0.5).tan();
    let flat = |p: Vec3| (p - v.eye).with_y(0.0).normalize_or(Vec3::NEG_Z);
    let (to_ball, to_pin) = (flat(ball), flat(pin));
    let turn = to_ball.cross(to_pin).y.atan2(to_ball.dot(to_pin));
    let most = (half * wide * 0.55).atan();
    // One that is behind the camera counts less and less.
    let turn = turn.clamp(-most, most) * ((2.3 - turn.abs()) / 1.0).clamp(0.0, 1.0);
    let up = -below(v.eye, ball);
    // Nearly level, but for a ball that is high up, or when it or a flag before it is close by.
    let foot = up.min(-below(v.eye, pin));
    let pitch = (-0.03f32).min(foot + (half * low(wide)).atan()).max(up - (half * 0.75).atan());
    // It falls into a picture of the land, not of the sky.
    let pitch = pitch.min((half * 0.6).atan());
    View { look: v.eye + Quat::from_rotation_y(turn) * to_ball * pitch.cos() + Vec3::Y * pitch.sin(), ..v }
}

/// How fast the camera goes round a ball, and how fast a ball may pass it where it lands, in radians a second.
const SWING: f32 = 0.9;
const SWIFT: f32 = 1.7;

/// A share of the way from one place beside the ball to another, round it, and by no more than `most` radians.
fn round(from: Vec3, to: Vec3, share: f32, most: f32) -> Vec3 {
    let turn = from.x.atan2(from.z) - to.x.atan2(to.z);
    let turn = -turn.sin().atan2(turn.cos());
    let far = from.xz().length();
    let flat = Quat::from_rotation_y((turn * share).clamp(-most, most)) * from.with_y(0.0).normalize_or(Vec3::Z);
    flat * (far + (to.xz().length() - far) * share) + Vec3::Y * (from.y + (to.y - from.y) * share)
}

/// How fast the ball goes past a camera there, at most, from now or a little before it lands: radians a second.
fn passes(l: &Live, eye: Vec3) -> f32 {
    let from = l.when.partition_point(|t| *t < (l.land_time as f32 - 1.5).max(l.sim.time as f32));
    let ways = l.way[from..].windows(4).zip(l.when[from..].windows(4)).step_by(2);
    ways.map(|(w, t)| (w[0] - eye).angle_between(w[3] - eye) / (t[3] - t[0]).max(0.01)).fold(0.0, f32::max)
}

/// Further from the way of the ball, if it would rush past the camera.
fn beside_its_way(map: &HoleMap, l: &Live, eye: Vec3, land: Vec3, end: Vec3) -> Vec3 {
    let mut best = (passes(l, eye), eye);
    if best.0 < SWIFT {
        return eye;
    }
    let h = Vec3::new(l.heading.sin() as f32, 0.0, -l.heading.cos() as f32);
    let side = Vec3::new(-h.z, 0.0, h.x);
    let side = if (eye - land).dot(side) < 0.0 { -side } else { side };
    // Over water, as for a ball in the sea, only if it was there before. A ball in a bush is not seen from there either.
    let dry = map.water(eye.x as f64, eye.z as f64).is_none();
    let shown = [land, end].map(|p| (p, sees_well(map, eye, p)));
    for far in [4.0, 7.0, 10.0, 14.0, 18.0] {
        for way in [side, side + h, -side, h - side, h] {
            let p = above(map, eye + way.normalize() * far + Vec3::Y * far * 0.12, 1.7);
            if (if dry { free(map, p) } else { clear_of(map, p) }) && shown.iter().all(|(b, seen)| !seen || sees_well(map, p, *b))
            {
                let swift = passes(l, p);
                if swift < SWIFT {
                    return p;
                }
                if swift < best.0 {
                    best = (swift, p);
                }
            }
        }
    }
    both_in_sight(map, l, eye, land, end, SWIFT).unwrap_or(best.1)
}

fn rolling(d: &Director, map: &HoleMap, l: &Live, dt: f32) -> Option<View> {
    let h = Vec3::new(l.heading.sin() as f32, 0.0, -l.heading.cos() as f32);
    let p = l.pos();
    let pin = onward(map, l);
    let h = pin.map_or(h, |pin| (pin - p).with_y(0.0).normalize_or(h));
    let (back, up) = if pin.is_some() { (6.0, 2.0) } else { (4.6, 1.3) };
    let usual = above(map, p - h * back + Vec3::Y * up, up * 0.77);
    // From where it was seen before, slowly round it to the usual place, and not over it.
    let before = d.ball.filter(|_| d.kind == Kind::Follow).map_or(usual - p, |b| d.goal.eye - b);
    let eye = above(map, p + round(before, usual - p, 1.0 - (-dt * 1.5).exp(), dt * SWING), 1.0);
    let on = (p - eye).with_y(0.0).normalize_or(h);
    let v = View { eye, look: p + on * 5.0 + Vec3::Y * 0.3, fov: 0.80 };
    // Over the edge of a cliff nobody goes along with it.
    let falls = l.sim.ball.vel.y < -12.0;
    (!falls && clear_of(map, eye) && sees_well(map, eye, p)).then(|| match pin {
        Some(pin) => over_the_land(v, p, pin, d.aspect),
        None => ball_in_picture(p, v, 0.6, d.aspect),
    })
}

/// A place to stand from which the ball is seen for as long as can be on the rest of its way: through a
/// thicket or down a cliff nobody can go along with it.
fn outlook(map: &HoleMap, l: &Live, eye: Vec3) -> Vec3 {
    const STEP: f64 = 0.25;
    let mut sim = l.sim.clone();
    let mut way = vec![l.pos()];
    while !sim.ball.phase.done() && way.len() < 28 {
        let until = sim.time + STEP;
        while sim.time < until && !sim.ball.phase.done() {
            sim.step(map, &mut |_| {});
        }
        way.push(sim.ball.pos.as_vec3());
    }
    let from = (eye - way[0]).with_y(0.0).normalize_or(Vec3::Z);
    let mut best = (0, None);
    for near in [way.len() - 1, way.len() / 2, 0] {
        for far in [7.0, 12.0, 18.0, 30.0] {
            for turn in [0.0, 0.6, -0.6, 1.2, -1.2, 1.9, -1.9, 2.5, -2.5, 3.1] {
                for up in [1.6, 3.5, 7.0, 12.0, 20.0] {
                    let p = above(map, way[near] + Quat::from_rotation_y(turn) * from * far + Vec3::Y * up, 1.2);
                    // Behind a trunk for a moment is no harm.
                    let mut lost = 0;
                    let long = way.iter().position(|w| {
                        lost = if sees(map, p, *w) { 0 } else { lost + 1 };
                        lost > 1
                    });
                    let long = if sees(map, p, way[0]) { long.unwrap_or(way.len()) } else { 0 };
                    // One that the ball rushes past is only half as good.
                    let long = if long > best.0 && passes(l, p) > SWIFT { long / 2 } else { long };
                    if long > best.0 && free(map, p) {
                        best = (long, Some(p));
                        if long == way.len() {
                            return p;
                        }
                    }
                }
            }
        }
    }
    best.1.unwrap_or_else(|| in_sight(map, eye, way[0]))
}

/// Stands past the landing spot and lets the ball come towards it.
fn landing(map: &HoleMap, l: &Live, wide: f32) -> View {
    let (land, end) = (l.land.as_vec3(), l.end.as_vec3());
    let h = Vec3::new(l.heading.sin() as f32, 0.0, -l.heading.cos() as f32);
    let side = Vec3::new(-h.z, 0.0, h.x);
    let pin = Vec3::new(map.pin.x as f32, 0.0, map.pin.y as f32);
    let far = onward(map, l);
    let near = far.is_none() && (Vec3::new(end.x, 0.0, end.z) - pin).length() < 45.0;
    let run = (end - land).length();
    let mid = land.lerp(end, 0.6);
    let mut eye = if near && upright(wide) {
        // The picture is too narrow for a flag beside the ball: they stand one behind the other, seen from beyond both.
        let ball = Vec3::new(end.x, 0.0, end.z);
        let (last, away) = if (ball - pin).dot(h) > 0.0 { (ball, ball - pin) } else { (pin, pin - ball) };
        let away = if away.length() > 2.0 { away.normalize() } else { h };
        let base = last + (away + Vec3::new(-away.z, 0.0, away.x) * 0.1) * 11.0;
        Vec3::new(base.x, end.y + 3.4, base.z)
    } else if near {
        // Beyond the green, with the flag between.
        let away = (pin - Vec3::new(land.x, 0.0, land.z)).normalize_or(h);
        // A ball that runs past the flag stays before the camera, too.
        let past = (Vec3::new(end.x, 0.0, end.z) - pin).dot(away).max(0.0);
        let base = Vec3::new(pin.x, end.y, pin.z) + (away + side * 0.55).normalize() * (13.0 + past);
        Vec3::new(base.x, end.y + 3.4, base.z)
    } else if let Some(pin) = far {
        // From behind, with the rest of the hole beyond it.
        let on = (pin - land).with_y(0.0).normalize_or(h);
        land - on * 10.0 + Vec3::new(-on.z, 0.0, on.x) * 3.0 + Vec3::Y * 3.4
    } else {
        mid + h * (13.0 + run * 0.45) + side * 7.0 + Vec3::Y * 3.2
    };
    eye = above(map, eye, 1.7);
    for i in 0..6 {
        if free(map, eye) {
            break;
        }
        eye = above(map, eye.lerp(mid, 0.18) + Vec3::Y * (i as f32 * 0.4), 1.7);
    }
    let eye = in_sight(map, eye, end);
    // From where the ball lands to where it stops, if there is such a place.
    let eye = if sees_well(map, eye, land) { eye } else { both_in_sight(map, l, eye, land, end, f32::MAX).unwrap_or(eye) };
    let eye = beside_its_way(map, l, eye, land, end);
    View { eye, look: l.pos(), fov: 0.72 }
}

/// The ways of the pass over a hole: how far it swings aside before the tee, metres, and when it begins to fly low
/// there, under the crowns that close over many a tee, how long it takes to come down, and when it turns in behind the
/// player.
const SWINGS: [f32; 11] = [0.0, -3.5, 3.5, -7.0, 7.0, -10.5, 10.5, -14.0, 14.0, -21.0, 21.0];
const LOWS: [Option<(f32, f32)>; 7] =
    [None, Some((0.5, 0.3)), Some((0.42, 0.3)), Some((0.35, 0.3)), Some((0.2, 0.3)), Some((0.62, 0.14)), Some((0.54, 0.14))];
const TURNS: [f32; 3] = [0.74, 0.84, 0.66];

/// The first way that is free of leaves and land, or the one with the fewest.
fn free_way(map: &HoleMap, end: View, wide: f32) -> usize {
    let mut best = (f32::MAX, 0);
    for way in 0..SWINGS.len() * LOWS.len() * TURNS.len() {
        // From the tee on, where most trees stand: a bad way is given up early.
        let mut bad = 0.0;
        for i in (29..71).rev() {
            let v = flyover(map, i as f32 / 74.0, end, way);
            let land = (0..18).map(|k| v.eye.lerp(v.look, k as f32 / 20.0));
            let land = i < 56 && land.into_iter().any(|p| p.y < map.height(p.x as f64, p.z as f64) as f32 + 0.3);
            bad += leafy(map, &v, wide).powi(2) + land as u8 as f32;
            if bad >= best.0 - 0.02 {
                break;
            }
        }
        if bad < best.0 - 0.02 {
            best = (bad, way);
        }
        // A twig at the edge is worth a few more tries, not all of them.
        if best.0 < 0.05 || best.0 < 0.15 && way > best.1 + 20 {
            break;
        }
    }
    best.1
}

/// A pass over the hole from the green back to the tee, ending behind the player.
fn flyover(map: &HoleMap, k: f32, end: View, way: usize) -> View {
    let axis = map.land.axis();
    let len = map.length();
    let k = k.clamp(0.0, 1.0);
    let (aside, low) = (SWINGS[way / LOWS.len() % SWINGS.len()], LOWS[way % LOWS.len()]);
    let turn = TURNS[way / LOWS.len() / SWINGS.len()];
    let at = |along: f64, up: f32| {
        let p = axis.at(along.clamp(0.0, len));
        Vec3::new(p.x as f32, (map.height(p.x, p.y) as f32).max(0.0) + up, p.y as f32)
    };
    // As high as the highest ground ahead, so that no cliff stands in the way, and no steps in it.
    let over = |along: f64| {
        let top = |from: f64| (0..13).map(|i| at(from + i as f64 * 5.0, 0.0).y).fold(0.0, f32::max);
        (-4..=4).map(|i| top(along + i as f64 * 5.0)).sum::<f32>() / 9.0
    };
    let ease = |x: f32| x * x * (3.0 - 2.0 * x);
    // First a look at the green, then a long glide home, always facing the green.
    let s = ease((k / 0.92).min(1.0)) as f64;
    let far = (len - 48.0).max(1.0);
    let along = far * (1.0 - s);
    let up = |s: f32| 13.0 + 15.0 * (s * std::f32::consts::PI).sin();
    let swing = |n: f64| aside * ease(1.0 - ((n as f32 - 60.0).abs() / 60.0).min(1.0));
    let sunk = low.map_or(0.0, |(from, long)| ease(((k - from) / long).clamp(0.0, 1.0)));
    // Over the trees that reach into the line it rises and sinks well before and after them.
    let trees = (0..=(len / 3.0) as usize).map(|i| i as f64 * 3.0).filter_map(|n| {
        let p = axis.at(n) + glam::DVec2::X * swing(n) as f64;
        let top = [0.0, 3.0, -3.0].iter().filter_map(|x| map.treetop(p + glam::DVec2::X * *x)).reduce(f64::max)?;
        let more = top as f32 + 3.0 - at(n, up((1.0 - n / far).clamp(0.0, 1.0) as f32)).y;
        let near = 1.0 - ((n - along).abs() as f32 / 70.0).min(1.0);
        Some(more * ease((near * 1.15).min(1.0)))
    });
    let up = (up(s as f32) + trees.fold(0.0, f32::max)) * (1.0 - sunk) + 2.5 * sunk;
    let eye = at(along, 0.0).with_y(over(along) + up) + Vec3::X * swing(along);
    let look = at(along + 60.0 + 60.0 * s, 1.0);
    // Up a little more where a knoll would hide what it looks at, and that well before and after it.
    let knoll = |on: f64| {
        let eye = at(along + on, 0.0).with_y(eye.y) + Vec3::X * swing(along + on);
        let look = at(along + on + 60.0 + 60.0 * s, 1.0);
        let over = (1..18).map(|i| i as f32 / 20.0).map(|n| {
            let p = eye.lerp(look, n);
            map.height(p.x as f64, p.z as f64) as f32 + 0.5 - p.y
        });
        over.fold(0.0, f32::max).min(20.0)
    };
    let more = (-8..=8).map(|i| knoll(i as f64 * 4.0) * ease(1.0 - (i as f32).abs() / 9.0)).fold(0.0, f32::max);
    let fly = View { eye: eye + Vec3::Y * more, look: look + Vec3::Y * more, fov: 0.88 };
    if k > turn { mix(fly, end, ease((k - turn) / (1.0 - turn))) } else { fly }
}

fn mix(a: View, b: View, t: f32) -> View {
    View { eye: a.eye.lerp(b.eye, t), look: a.look.lerp(b.look, t), fov: a.fov + (b.fov - a.fov) * t }
}

/// Goes after a goal that moved evenly from `from` to `to` in this frame. The way behind it is the
/// same for short and long frames, so a moving ball does not tremble on the screen.
fn chase(now: View, from: View, to: View, dt: f32, speed: f32) -> View {
    let k = (-dt * speed).exp();
    // The share of the goal's own way that is made up within the frame.
    let own = 1.0 - (1.0 - k) / (dt * speed).max(1e-6);
    let go = |now: Vec3, from: Vec3, to: Vec3| from + (now - from) * k + (to - from) * own;
    View {
        eye: go(now.eye, from.eye, to.eye),
        look: go(now.look, from.look, to.look),
        fov: from.fov + (now.fov - from.fov) * k + (to.fov - from.fov) * own,
    }
}

pub fn direct(
    mut d: ResMut<Director>,
    game: Option<Res<Game>>,
    round: Option<Res<Round>>,
    profile: Option<Res<Profile>>,
    hud: Option<Res<Hud>>,
    screen: Option<Res<State<Screen>>>,
    time: Res<Time>,
    mut moments: MessageReader<Moment>,
    (loaded, book, mut room): (Option<Res<Loaded>>, Res<Book>, Option<ResMut<Room>>),
    mut clock: ResMut<Time<Virtual>>,
    mut eye: Query<(&mut Transform, &mut Projection, &mut Camera), With<Eye>>,
) {
    let Ok((mut t, mut lens, mut camera)) = eye.single_mut() else { return };
    let dt = time.delta_secs().min(0.1);
    let calm = profile.as_ref().is_some_and(|p| p.settings.calm);
    for m in moments.read() {
        match m {
            Moment::Strike { club, contact, .. } if *club != Club::Putter && !calm => {
                d.shake = if contact.is_good() { 0.5 } else { 0.25 };
            }
            Moment::Ball { event: BallEvent::Splash, .. } if !calm => d.shake = 0.3,
            _ => {}
        }
    }
    d.shake = (d.shake - dt * 2.4).max(0.0);
    if let Some(l) = loaded {
        d.sun = l.weather.to_sun();
    }
    if let Some(r) = &round {
        d.tall = book.golfer(&r.players[r.turn].golfer).height as f32;
    }
    d.hips = hud.as_ref().and_then(|h| h.hips);
    d.helper = hud.as_ref().and_then(|h| h.helper);
    d.pace = 1.0;
    let putts = game.as_ref().is_some_and(|g| g.club == Club::Putter);
    d.line = match (&round, &profile) {
        // A putt on the screen is made before the middle of it.
        (Some(r), Some(p)) if r.bare() && !(putts && r.rule().putting != Putting::Real) => p.settings.line.clamp(-0.2, 0.2),
        _ => 0.0,
    };
    let playing = screen.is_some_and(|s| *s.get() == Screen::Play);
    let view = if let Some(v) = d.hold {
        d.kind = Kind::None;
        Some(v)
    } else if let (Some(g), Some(round), true) = (game, round, playing) {
        if hud.is_some_and(|h| h.paused) {
            Some(d.now)
        } else {
            let v = pick(&mut d, &g, &round, profile.as_deref(), book.golfer(&round.players[round.turn].golfer), dt);
            // Beside the card of the hole, and upright below the numbers of a shot.
            let clear = d.kind == Kind::Card || d.kind == Kind::Rest && upright(d.aspect);
            Some(match &mut room {
                Some(room) if clear => {
                    let (left, calm) = profile.map_or((false, false), |p| (p.settings.left_handed, p.settings.calm));
                    let foot = stand(&g, round.turn, left) + d.after;
                    let mut body = glad(d.tall);
                    if let Some(o) = act::other(&g, &round, calm, left) {
                        let tall = book.golfer(&round.players[o.who].golfer).height as f32;
                        body = Body { left: body.left + act::APART, high: body.high.max(glad(tall).high), ..body };
                    }
                    room.fit(v, foot, body, d.aspect.max(0.3), dt)
                }
                _ => v,
            })
        }
    } else {
        d.kind = Kind::None;
        d.menu
    };
    if clock.relative_speed() != d.pace {
        clock.set_relative_speed(d.pace);
    }
    let Some(v) = view else { return };
    d.now = v;
    let s = d.shake * d.shake * 0.05;
    let c = time.elapsed_secs();
    let wobble = Vec3::new((c * 71.0).sin(), (c * 83.0).cos(), 0.0) * s;
    *t = Transform::from_translation(v.eye).looking_at(v.look, Vec3::Y);
    let turned = t.rotation * wobble;
    t.translation += turned;
    if let Some(p) = crate::camera::lens(&lens) {
        let wide = p.aspect_ratio.max(0.3);
        d.aspect = wide;
        // Only what a player sees with their own eyes, and not the golfer on the screen.
        let on = d.kind != Kind::None && d.kind != Kind::Rest && d.kind != Kind::Card && !upright(wide);
        let want = if on { d.line } else { 0.0 };
        d.shift = if want == 0.0 && !on { 0.0 } else { d.shift + (want - d.shift) * (1.0 - (-dt * 9.0).exp()) };
        if (d.shift - want).abs() < 0.0005 {
            d.shift = want;
        }
        crate::camera::set_lens(&mut lens, self::lens(v.fov, wide), d.shift);
    }
    at_once(&mut camera, &lens);
}

fn pick(d: &mut Director, g: &Game, round: &Round, profile: Option<&Profile>, golfer: &Golfer, dt: f32) -> View {
    let turn = round.turn;
    let left = profile.is_some_and(|p| p.settings.left_handed);
    let calm = profile.is_some_and(|p| p.settings.calm);
    let bare = round.bare();
    let stays = round.stays(profile);
    let base = if bare {
        let (pin, ball) = (g.goal().as_vec3(), g.play(turn).ball.as_vec3());
        eyes::address(&g.map, ball, pin, g.aim_dir(), g.club == Club::Putter)
    } else {
        address(g, turn, left, d.aspect)
    };
    if g.stage != Stage::Flyover {
        d.way = None;
    }
    // Once the ball lies still the next one would be hit from there.
    if g.stage != Stage::Rest {
        d.post = Some(base);
    }
    d.clock += dt;
    d.friend = None;
    if !matches!(g.stage, Stage::Flight | Stage::Rest) {
        d.rail = None;
    }
    let style = golfer.style;
    let felt = |f| (g.way, act::felt(g, round, f));
    let mood = if let Motion::Feel(f, t) = g.motion { Some((f, felt(t))) } else { None };
    let own = mood.filter(|_| !calm && !round.real() && matches!(g.stage, Stage::Rest | Stage::HoleOver));
    // The great ones are seen slowly, for a moment.
    let play = g.play(turn);
    let great =
        g.feeling == Feeling::Record || matches!(play.finished, Some(Outcome::Holed)) && play.score() + 2 <= play.facts.par;
    d.pace = own.filter(|_| great && d.on_golfer()).map_or(1.0, |(f, (n, t))| cut::pace(style, f, n, t));
    let away = own.filter(|_| g.cheer.is_none()).and_then(|(f, (n, t))| Some((cut::away(style, f, n)?, t)));
    d.aside = away.and(d.shocked).and_then(|p| look_at(&g.map, p, stand(g, turn, left), d.aspect, g.stage));
    let gone = away.is_some_and(|((at, long), t)| (at..at + long).contains(&t));
    let joy = |d: &mut Director| {
        if g.cheer.is_some_and(|s| s > Size::Short) {
            party(g, d, turn, left)
        } else {
            let own = goes_along(d, stand(g, turn, left), dt);
            goes_round(d, own, g.clock - 1.0, |d, own, t| moved(reaction(g, turn, left, d.tall, t, d.aspect), own))
        }
    };
    // A look back at whoever has something to say while the ball flies.
    let says = cut::flight(style, g, turn, round.hole).filter(|(_, u)| !calm && !round.with_sensor && cut::back(*u));
    let (kind, want, speed) = match g.stage {
        Stage::Flight if says.is_some() => {
            let own = goes_along(d, stand(g, turn, left), 1.0);
            (Kind::Aside, moved(reaction(g, turn, left, d.tall, 0.0, d.aspect), own), 0.0)
        }
        _ if gone && d.aside.is_some() => (Kind::Aside, d.aside.unwrap_or(d.now), 0.0),
        Stage::Flyover if calm => (Kind::Address, base, 0.0),
        Stage::Flyover => {
            let way = *d.way.get_or_insert_with(|| free_way(&g.map, base, d.aspect));
            (Kind::Fly, flyover(&g.map, g.clock / 7.4, base, way), 0.0)
        }
        Stage::Aim | Stage::Swing | Stage::Loading => match g.view {
            1 if round.plan.course == RANGE_AT && round.contest.is_none() => {
                (Kind::Above, whole_field(g.play(turn).ball.as_vec3(), d.aspect), 7.0)
            }
            1 => {
                let ball = g.play(turn).ball.as_vec3();
                let end = g.reach.map_or(ball + g.aim_dir() * 100.0, |r| r.end.as_vec3());
                (Kind::Above, over_the_shot(&g.map, ball, end, g.aim_dir(), d.aspect), 7.0)
            }
            2 => {
                let (pin, ball) = (g.goal().as_vec3(), g.play(turn).ball.as_vec3());
                let back = (ball - pin).with_y(0.0).normalize_or(Vec3::Z);
                let a = (d.clock * 0.16).sin() * 0.7;
                let dir = Quat::from_rotation_y(a) * back;
                let eye = above(&g.map, pin + dir * 17.0 + Vec3::Y * 5.0, 2.0);
                (Kind::Green, View { eye: clear(&g.map, pin, eye), look: pin + Vec3::Y * 0.4, fov: 0.8 }, 7.0)
            }
            _ => {
                // A cut: the way back would lead through the golfer.
                if std::mem::take(&mut d.went) {
                    d.kind = Kind::None;
                }
                let mut v = base;
                if let Motion::Back(p) | Motion::Flick(_, p) | Motion::Down(_, p) = g.motion {
                    v.fov -= 0.03 * p;
                }
                (Kind::Address, v, 9.0)
            }
        },
        // On the range, ball after ball from the same place.
        Stage::Flight | Stage::Rest if stays && let Some(l) = &g.live => {
            (Kind::Address, eyes::watch(d.post.unwrap_or(base), l.pos(), d.aspect), 9.0)
        }
        // After a real ball in one move, until it has lain still for a moment.
        Stage::Flight | Stage::Rest if bare && !eyes::comes(g, round) && g.live.is_some() => {
            let Some(l) = &g.live else { return d.now };
            let from = d.now;
            let rail = d.rail.get_or_insert_with(|| {
                let f = Vec3::new(l.heading.sin() as f32, 0.0, -l.heading.cos() as f32);
                eyes::Rail::new(&g.map, &l.way, &l.when, l.land_time as f32, f, from, l.club == Club::Putter)
            });
            (Kind::Real, rail.view(l.time() + if g.stage == Stage::Rest { g.clock } else { 0.0 }, l.pos()), 0.0)
        }
        Stage::Flight => match &g.live {
            None => (d.kind, d.now, 0.0),
            Some(l) => in_flight(d, &g.map, l, base, left, dt),
        },
        // To the golfer only where they can be seen: behind leaves the picture stays with the ball.
        Stage::Rest if bare => {
            let most = eyes::SHUT * if d.kind == Kind::Rest { 1.0 } else { 0.5 };
            // A little to the left: the numbers stand at the right.
            let v = joy(d);
            let v = moved(v, (v.look - v.eye).cross(Vec3::Y).normalize_or_zero() * if d.aspect > 1.2 { 0.36 } else { 0.0 });
            match (&g.live, &d.rail) {
                (Some(l), Some(rail)) if eyes::leafy(&g.map, v.eye, v.look - v.eye) > most => {
                    (Kind::Real, rail.view(l.time() + g.clock, l.pos()), 0.0)
                }
                _ => (Kind::Rest, v, 0.0),
            }
        }
        Stage::Rest if d.kind == Kind::Landing || d.kind == Kind::Follow => {
            let v = d.now;
            // A record goes straight to whoever set it.
            let wait = if g.cheer.is_some_and(|s| s > Size::Short) { 0.35 } else { 1.0 };
            if g.clock < wait { (d.kind, v, 0.0) } else { (Kind::Rest, joy(d), 0.0) }
        }
        Stage::Rest if d.kind == Kind::Rest || g.cheer.is_some_and(|s| s > Size::Short) => (Kind::Rest, joy(d), 0.0),
        // After a putt too, once the ball has been seen to stop.
        Stage::Rest if g.clock > 1.1 => (Kind::Rest, joy(d), 0.0),
        Stage::Rest => (d.kind, d.now, 0.0),
        Stage::HoleOver => {
            let own = goes_along(d, stand(g, turn, left), dt);
            let v = goes_round(d, own, g.clock + 1.0, |d, own, t| {
                for_the_card(moved(reaction(g, turn, left, d.tall, t, d.aspect), own), d.aspect)
            });
            (Kind::Card, v, 0.0)
        }
        Stage::Replay => replay(g, d.now, d.aspect),
    };
    go_to(d, &g.map, kind, want, speed, g.live.as_ref().map(Live::pos), dt)
}

/// Units of the interface that the hole and the word for the strike take at the top.
const TEXTS: f32 = 245.0;

/// How far from the middle a ball in flight may be before the camera turns after it, and where it never gets past:
/// to the sides, up and down, of the way to the edge.
fn room(kind: Kind, t: f32, wide: f32) -> [(f32, f32); 3] {
    // At address the ball lies lower.
    let down = |usual| if kind == Kind::Address { (low(wide) + 0.07, low(wide) + 0.15) } else { usual };
    if upright(wide) {
        let top = 1.0 - 2.0 * TEXTS * wide / across(wide);
        [(0.35, 0.55), (top - 0.25, top - 0.03), down((0.35, 0.55))]
    } else {
        // Under the word for the strike, but not in a hurry.
        let top = if kind == Kind::Address { (0.1, 0.28 + 0.4 * (1.0 - t * 1.8).max(0.0)) } else { (0.3, 0.5) };
        [(0.4, 0.6), top, down((0.35, 0.5))]
    }
}

/// The same view, turned just so far that the ball is well inside the picture. It gives way softly.
fn inside(v: View, ball: Vec3, room: [(f32, f32); 3], wide: f32) -> View {
    let half = (lens(v.fov, wide) * 0.5).tan();
    let q = Transform::from_translation(v.eye).looking_at(v.look, Vec3::Y).to_matrix().inverse().transform_point3(ball);
    if q.length() < 0.3 {
        return v;
    }
    let soft = |x: f32, (from, most): (f32, f32)| {
        let over = x.abs() - from;
        if over > 0.0 { (from + (most - from) * (over / (most - from)).tanh()).copysign(x) } else { x }
    };
    // One beside or behind the camera counts as far out.
    let x = q.x.atan2(-q.z).clamp(-1.5, 1.5).tan() / (half * wide);
    let sx = soft(x, room[0]);
    let tx = sx * half * wide;
    let y = q.y / q.xz().length().max(0.01) * (1.0 + tx * tx).sqrt() / half;
    let sy = soft(y, if y > 0.0 { room[1] } else { room[2] });
    if (sx, sy) == (x, y) {
        return v;
    }
    // Looks up or down, then to the side, until the ball is there.
    let ty = sy * half;
    let to = (ball - v.eye).normalize();
    let up = (to.y * (1.0 + tx * tx + ty * ty).sqrt() / (1.0 + ty * ty).sqrt()).clamp(-1.0, 1.0).asin() - ty.atan();
    let up = up.clamp(-1.4, 1.4);
    let side = tx.atan2(up.cos() - ty * up.sin());
    let flat = Quat::from_rotation_y(side) * to.with_y(0.0).normalize_or(Vec3::NEG_Z);
    View { look: v.eye + (flat * up.cos() + Vec3::Y * up.sin()) * v.eye.distance(v.look), ..v }
}

/// Whether the ball would be in the picture from where it is watched as it comes down.
fn seen_from_there(d: &mut Director, map: &HoleMap, l: &Live) -> bool {
    let land = l.land.as_vec3();
    let v = match d.next {
        Some((at, v)) if at.distance(land) < 1.0 => v,
        _ => landing(map, l, d.aspect),
    };
    d.next = Some((land, v));
    let v = View { look: l.pos(), ..v };
    let v = onward(map, l).map_or(v, |pin| over_the_land(v, l.pos(), pin, d.aspect));
    let [side, up, down] = room(Kind::Landing, 9.0, d.aspect);
    v.sees(l.pos(), d.aspect).is_some_and(|p| p.x.abs() < side.1 && p.y < up.1 && p.y > -down.1)
}

/// The camera of a ball on its way, and how fast it goes there.
fn in_flight(d: &mut Director, map: &HoleMap, l: &Live, base: View, left: bool, dt: f32) -> (Kind, View, f32) {
    let t = l.sim.time as f32;
    let putt = l.club == Club::Putter;
    let air = l.land_time as f32;
    let run = l.end.distance(l.before) as f32;
    d.keeps = Some(t);
    if t < 1.0 {
        d.next = None;
    }
    // The camera at the landing waits until it has the ball. With the hole still ahead the one behind the ball stays.
    let along = d.kind == Kind::Follow && onward(map, l).is_some();
    let last = if along { air } else { air - 0.15 };
    let comes = t >= air - 1.5 && (air < 1.4 || t > last || d.kind == Kind::Landing || !along && seen_from_there(d, map, l));
    if putt {
        // Beside a short one the camera would cut the golfer in half: it stays behind them.
        if t < 0.35 || run < SHORT {
            (Kind::Address, base, 9.0)
        } else {
            d.went = true;
            (Kind::Address, follow(map, l, left), 3.2)
        }
    } else if t < 1.15 || (air < 1.4 && run < 12.0) || (air < 3.9 && !comes) {
        // Stay with the golfer and lift the eyes after the ball.
        let p = l.pos();
        let away = (p - base.eye).length();
        // Upright it stays with the golfer for a moment, and then goes with the ball.
        let k = if upright(d.aspect) { ((t - 0.3) * 1.4).clamp(0.0, 0.85) } else { (t * 1.6).min(0.85) };
        let look = base.look.lerp(p, k);
        let v = View { eye: base.eye + Vec3::Y * 0.1, look, fov: base.fov - (away * 0.0008).min(0.12) };
        (Kind::Address, v, 8.0)
    } else if !d.moved && t < air + 0.5 && (!comes || air < 1.4) {
        // A thin shot that runs along the ground too: from the tee it would be too small to see.
        (Kind::Follow, follow(map, l, left), 5.0)
    } else {
        let long = l.end_time as f32 - air > 5.0 && (onward(map, l).is_some() || !at_the_pin(map, l));
        if !d.moved && (d.kind == Kind::Follow && t > air || (t > air + 1.4 || d.blind > 0.3) && long || air < 1.4) {
            // A long roll: low behind the ball, with the hole ahead, for as long as nothing is in the way.
            if let Some(v) = rolling(d, map, l, dt) {
                return (Kind::Follow, v, 5.0);
            }
            d.blind = 1.0;
        }
        let mut v = *d
            .land
            .get_or_insert_with(|| if d.blind < 1.0 { d.next.map_or_else(|| landing(map, l, d.aspect), |n| n.1) } else { d.now });
        let hidden = t > air && !sees(map, v.eye, l.pos());
        d.blind = if hidden || d.blind >= 1.0 { d.blind + dt } else { 0.0 };
        if d.blind > 0.4 {
            v = View { eye: outlook(map, l, v.eye), fov: 0.72, ..v };
            (d.land, d.blind, d.moved) = (Some(v), 0.0, true);
            // A cut: on the way there it would go through the land.
            d.kind = Kind::None;
        }
        // Closer and closer once it is down, or it is a dot while it rolls.
        let far = (v.eye - l.pos()).length();
        let pin = onward(map, l);
        let close = match pin {
            // As close as the ball and the horizon, or the hill beyond it, allow.
            Some(pin) => {
                let high = below(v.eye, l.pos()).max(0.0) + (-below(v.eye, pin)).max(0.0);
                (2.0 * (high.tan() / 0.8).atan()).clamp(0.24, v.fov)
            }
            None => (2.0 * (2.3 / far).atan()).clamp(0.10, v.fov),
        };
        // At the green the flag stays in, too, unless it is far to the side.
        let flag = (pin.is_none() && l.measured.is_none() && t > air).then(|| foot_of_the_flag(map));
        let close = flag.map_or(close, |f| close.max((l.pos() - v.eye).angle_between(f - v.eye) * 1.25).min(v.fov));
        let done = ((t - air) / (l.end_time as f32 - air).clamp(0.8, 2.5)).clamp(0.0, 1.0);
        let fov = v.fov + (close - v.fov) * done * done * (3.0 - 2.0 * done);
        let v = View { look: l.pos() + Vec3::Y * 0.15, fov, ..v };
        (Kind::Landing, pin.or(flag).map_or(v, |pin| over_the_land(v, l.pos(), pin, d.aspect)), 11.0)
    }
}

/// Cuts to the camera that is wanted, or moves there.
fn go_to(d: &mut Director, map: &HoleMap, kind: Kind, want: View, speed: f32, ball: Option<Vec3>, dt: f32) -> View {
    if !matches!(kind, Kind::Landing | Kind::Rest) {
        (d.land, d.moved) = (None, false);
    }
    let cut = kind != d.kind && !(d.kind == Kind::Fly && kind == Kind::Address);
    d.kind = kind;
    let was = d.loose.filter(|l| l.0 == d.now).map_or(d.now, |l| l.1);
    let v = glide(d, map, was, want, if cut { 0.0 } else { speed }, ball, dt);
    let (Some(t), Some(ball)) = (d.keeps.take(), ball) else { return v };
    let kept = inside(v, ball, room(kind, t, d.aspect), d.aspect);
    d.loose = Some((kept, v));
    kept
}

/// From what was shown to what is wanted, at once without a speed.
fn glide(d: &mut Director, map: &HoleMap, now: View, want: View, speed: f32, ball: Option<Vec3>, dt: f32) -> View {
    let from = d.goal;
    let gone = ball.zip(d.ball).map_or(Vec3::ZERO, |(b, a)| b - a);
    (d.goal, d.ball) = (want, ball);
    if speed == 0.0 {
        return want;
    }
    if d.kind == Kind::Follow {
        // Goes with the ball, and is slow only to turn round it.
        let waits = want.eye.distance(from.eye) < gone.length() * 0.3;
        let with = |v: View| View { eye: if waits { v.eye } else { v.eye + gone }, look: v.look + gone, ..v };
        let v = chase(with(now), with(from), want, dt, speed);
        let lost = |v: View| ball.is_some_and(|b| !sees(map, v.eye, b));
        let v = if lost(v) && !lost(want) { chase(with(now), with(from), want, dt, speed * 5.0) } else { v };
        // Somewhere else, or something in the way: a cut. Down again behind a tree it goes slowly.
        let hop = want.eye - with(from).eye;
        let better = !clear_of(map, v.eye) && clear_of(map, want.eye) || !bare(map, v.eye) && bare(map, want.eye);
        if hop.xz().length() > 2.5 || hop.y > 2.5 || hop.y < -5.0 || better {
            return want;
        }
        // Not through the ground on the way.
        return View { eye: above(map, v.eye, 0.7), ..v };
    }
    chase(now, from, want, dt, speed)
}

/// A record: golfer and caddie side by side, with room for the banner on the left.
fn party(g: &Game, d: &mut Director, turn: usize, left: bool) -> View {
    let near = reaction(g, turn, left, d.tall, g.clock - 1.0, d.aspect);
    let body = near.look.with_y(near.look.y - d.tall * 0.70);
    let to = (near.eye - body).with_y(0.0).normalize_or(Vec3::Z);
    let right = Vec3::new(to.z, 0.0, -to.x);
    d.friend = Some(body + right * 1.55 - to * 0.35);
    let far = 5.6 - (g.clock * 0.12).min(0.6);
    let eye = above(&g.map, body + to * far + Vec3::Y * 1.45, 1.0);
    let fov = if upright(d.aspect) { 0.84 } else { 0.62f32 };
    let wide = far * (fov * 0.5).tan() * d.aspect;
    let look = if d.aspect > 1.2 { body - right * wide * 0.24 + Vec3::Y * 0.98 } else { body + right * 0.7 + Vec3::Y * 2.1 };
    View { eye: clear(&g.map, body + Vec3::Y * 1.2, eye), look, fov }
}

/// A look at people beside the course from where the ball lies, waist up. None with something in the way.
fn look_at(map: &HoleMap, p: Vec3, ball: Vec3, wide: f32, stage: Stage) -> Option<View> {
    let to = (ball - p).with_y(0.0).normalize_or(Vec3::Z);
    // Upright the card is below.
    let look = p + Vec3::Y * if stage == Stage::HoleOver && upright(wide) { 0.85 } else { 1.33 };
    let eye = above(map, p + to * 4.1 + Vec3::Y * 1.5, 1.0);
    // The card is on the right.
    let by = if stage == Stage::HoleOver && wide > 1.2 { to.cross(Vec3::Y) * -0.5 } else { Vec3::ZERO };
    (shut(map, look, eye) < 0.05).then_some(View { eye: eye + by, look: look + by, fov: 0.52 })
}

/// Metres a putt runs at most with the camera behind the golfer.
const SHORT: f32 = 2.6;

/// Where the golfer stands after a shot, on the ground, and the way of the shot.
fn stand(g: &Game, turn: usize, left: bool) -> Vec3 {
    let from = g.live.as_ref().map_or(g.play(turn).ball, |l| l.before).as_vec3();
    let h = g.live.as_ref().map_or(g.heading, |l| l.heading);
    from - Vec3::new(h.cos() as f32, 0.0, h.sin() as f32) * if left { -0.75 } else { 0.75 }
}

/// Somebody who runs or slides away takes the picture with them, gently.
fn goes_along(d: &mut Director, stand: Vec3, dt: f32) -> Vec3 {
    let gone = d.hips.map_or(Vec3::ZERO, |h| (h - stand).with_y(0.0)).clamp_length_max(2.5);
    // A step to and fro is no reason.
    let want = gone * ((gone.length() - 0.25) / 0.35).clamp(0.0, 1.0);
    let close = matches!(d.kind, Kind::Rest | Kind::Card);
    d.after = if close { d.after.lerp(want, 1.0 - (-dt * 5.0).exp()) } else { want };
    d.after
}

fn moved(v: View, by: Vec3) -> View {
    View { eye: v.eye + by, look: v.look + by, ..v }
}

/// The close picture goes round the golfer, and along with them, until the caddie would be cut by its edge. There it stays.
fn goes_round(d: &mut Director, own: Vec3, t: f32, at: impl Fn(&Director, Vec3, f32) -> View) -> View {
    let cut = |v: View| {
        let on = |up: f32| v.sees(d.helper? + Vec3::Y * up, d.aspect).filter(|p| p.y.abs() < 1.0).map(|p| p.x.abs());
        // Half of his width, elbows and all.
        let far = d.helper.map_or(1.0, |h| v.eye.distance(h));
        let wide = 0.42 / (far * (lens(v.fov, d.aspect) * 0.5).tan() * d.aspect);
        [0.4, 1.0, 1.5].iter().any(|up| on(*up).is_some_and(|x| (1.0 - wide..1.0 + wide).contains(&x)))
    };
    let close = matches!(d.kind, Kind::Rest | Kind::Card);
    let last = at(d, d.round.0, d.round.1);
    let good = |(own, t): &(Vec3, f32)| {
        let v = at(d, *own, *t);
        !cut(v) && v.eye.distance(last.eye) < 0.12
    };
    if !close || cut(last) {
        d.round = (own, t);
    } else if let Some(way) = [(own, t), (own, d.round.1), (d.round.0, t)].into_iter().find(good) {
        d.round = way;
    }
    at(d, d.round.0, d.round.1)
}

/// The card is on the right.
pub fn for_the_card(v: View, wide: f32) -> View {
    let aside = (v.look - v.eye).cross(Vec3::Y).normalize_or_zero() * 0.42;
    if wide > 1.2 { moved(v, aside) } else { v }
}

/// The room of somebody this tall who is glad, or not.
pub fn glad(tall: f32) -> Body {
    Body { left: 0.55, right: 0.55, high: tall * 1.1, near: 0.3 }
}

/// The golfer from head to feet after the shot. They turn to this side, and their people stand behind.
fn reaction(g: &Game, turn: usize, left: bool, tall: f32, t: f32, wide: f32) -> View {
    let from = g.live.as_ref().map_or(g.play(turn).ball, |l| l.before).as_vec3();
    let h = g.live.as_ref().map_or(g.heading, |l| l.heading);
    let f = Vec3::new(h.sin() as f32, 0.0, -h.cos() as f32);
    let r = Vec3::new(-f.z, 0.0, f.x) * if left { -1.0 } else { 1.0 };
    close(&g.map, from - r * 0.75, (f, r), turned(g.live.as_ref().is_some_and(|l| l.club == Club::Putter), t), tall, wide)
}

/// Somebody who stands at `body`, seen from an angle to the way of the shot. `f` is that way and `r` the side they look to.
pub fn close(map: &HoleMap, body: Vec3, (f, r): (Vec3, Vec3), angle: f32, tall: f32, wide: f32) -> View {
    let k = tall / 1.75;
    let eye = above(map, body + (f * angle.cos() + r * angle.sin()) * 4.0 * k + Vec3::Y * 1.35, 1.0);
    // The feet stay in, with room above the head for a raised arm.
    let look = body + Vec3::Y * (tall * 0.60);
    // Upright there is less width for arms.
    let fov: f32 = if upright(wide) { 0.80 } else { 0.62 };
    let eye = clear(map, body + Vec3::Y * 1.2, eye);
    // Leaves or a wall may have sent it nearer: the head stays in, with the hair on it.
    let head = (look - eye).angle_between(body + Vec3::Y * (tall * 1.24) - eye);
    View { eye, look, fov: fov.max(head * 2.12) }
}

fn replay(g: &Game, now: View, wide: f32) -> (Kind, View, f32) {
    let Some(tape) = &g.tape else { return (Kind::Replay(0), now, 0.0) };
    let l = &tape.live;
    let t = g.clock;
    let from = l.before.as_vec3();
    let h = Vec3::new(l.heading.sin() as f32, 0.0, -l.heading.cos() as f32);
    let r = Vec3::new(-h.z, 0.0, h.x);
    let at = at_time(l, t - 0.8);
    if t < 2.6 && l.end_time > 3.0 {
        // Low, from in front, looking back at the strike.
        let eye = above(&g.map, from + h * REPLAY.1 + r * REPLAY.0 + Vec3::Y * 0.55, 0.45);
        return (Kind::Replay(0), View { eye, look: from + Vec3::Y * 0.9, fov: 0.75 }, 0.0);
    }
    if l.club == Club::Putter {
        // From past the end. The golfer is whole in the picture until the ball is on its way.
        let end = l.end.as_vec3();
        let run = (end - from).with_y(0.0).length();
        let back = (5.2 - run).max(2.4);
        let eye = in_sight(&g.map, above(&g.map, end + h * back + r * 1.5 + Vec3::Y * 1.1, 0.9), end);
        if run < SHORT {
            let look = from.lerp(end, 0.4) + Vec3::Y * 0.8;
            return (Kind::Replay(2), View { eye, look, fov: close_up(eye, from, 2.9) }, 0.0);
        }
        // The ball stays low in the picture.
        let fov = close_up(eye, at, 2.6);
        let up = (fov * 0.5).tan() * eye.distance(at) * 0.55;
        return (Kind::Replay(2), View { eye, look: at + Vec3::Y * up, fov }, 0.0);
    }
    let land = l.land_time as f32;
    if t - 0.8 < land - 1.3 {
        return (Kind::Replay(1), beside(&g.map, from.lerp(l.land.as_vec3(), 0.45) + r * 38.0, at), 0.0);
    }
    let v = landing(&g.map, l, wide);
    (Kind::Replay(2), View { look: at, fov: close_up(v.eye, at, 6.0).min(0.5), ..v }, 0.0)
}

/// A flight from the side: the ball high in the picture and the edge of the land low in it, never only sky.
fn beside(map: &HoleMap, stand: Vec3, ball: Vec3) -> View {
    let eye = above(map, stand + Vec3::Y * 8.0, 3.0);
    let half = eye + (ball - eye) * Vec3::new(1.0, 0.5, 1.0);
    let up = ((half.y - eye.y) / (half - eye).with_y(0.0).length().max(1.0)).atan();
    View { eye, look: half, fov: (2.0 * up.abs() + 0.16).clamp(0.62, 1.4) }
}

/// The angle that shows `high` metres at the ball, so that a ball of real size is never lost.
fn close_up(eye: Vec3, ball: Vec3, high: f32) -> f32 {
    (high / eye.distance(ball).max(0.1)).clamp(0.2, 0.62)
}

/// Position along the kept path. Points are evenly spaced, so time is found by share.
pub fn at_time(l: &Live, t: f32) -> Vec3 {
    let k = replay_index(l, t);
    let i = (k as usize).min(l.path.len() - 1);
    let j = (i + 1).min(l.path.len() - 1);
    l.path[i].lerp(l.path[j], k.fract())
}

pub fn replay_index(l: &Live, t: f32) -> f32 {
    let i = l.times.partition_point(|x| *x <= t.max(0.0)).saturating_sub(1);
    let j = (i + 1).min(l.times.len() - 1);
    let span = (l.times[j] - l.times[i]).max(1e-4);
    i as f32 + ((t.max(0.0) - l.times[i]) / span).clamp(0.0, 1.0)
}

#[cfg(test)]
mod framing;

#[cfg(test)]
mod tests {
    use super::*;
    use fairwhirl_core::{Air, Launch, Rng, Sim, flight::STEP};
    use glam::Vec3Swizzles;

    /// From above the whole range is in the picture, on every screen, from the tee to the longest drives and well to both
    /// sides, and as large as that allows.
    #[test]
    fn the_whole_field_is_in_the_picture() {
        let map = HoleMap::new(&fairwhirl_content::course::the_range().holes[0], 0, 0);
        let on = |x: f64, d: f64| Vec3::new(x as f32, map.height(x, -d).max(0.0) as f32, -d as f32);
        for wide in [1080.0 / 2460.0, 0.5625, 0.625, 1.0, 1.333, 1.6, 1.778, 2.28, 3.5].into_iter().filter(|w| OPEN || *w >= 0.8)
        {
            let v = whole_field(on(0.0, 0.0), wide);
            for (x, d) in [(0.0, 0.0), (-40.0, 230.0), (40.0, 230.0), (0.0, FIELD as f64)] {
                let p = v.sees(on(x, d), wide).expect("before the camera");
                assert!(p.x.abs() < 0.97 && (-0.9..0.9).contains(&p.y), "{wide}: {x} {d} at {p}");
            }
            let (low, high) = (v.sees(on(0.0, 0.0), wide).unwrap().y, v.sees(on(0.0, FIELD as f64), wide).unwrap().y);
            assert!(high - low > if upright(wide) { 0.8 } else { 1.6 }, "{wide}: small, {low} to {high}");
        }
    }

    /// Whoever is looked at after a shot has a head, also where leaves or a wall send the camera nearer.
    #[test]
    fn nobody_is_cut_at_the_neck() {
        let c = &fairwhirl_content::courses()[0];
        let (mut all, mut near) = (0, 0);
        for h in 0..c.holes.len() {
            let map = HoleMap::of(c, h, 0);
            let mut r = Rng::new(h as u64 + 3);
            for i in 0..500 {
                let far = if i % 2 == 0 { 35.0 } else { 160.0 };
                let p = map.pin + glam::DVec2::new(r.range(-far, far), r.range(-far, far));
                if map.water(p.x, p.y).is_some() || map.out_of_bounds(p.x, p.y) {
                    continue;
                }
                let d = (map.pin - p).normalize();
                let f = Vec3::new(d.x as f32, 0.0, d.y as f32);
                let right = Vec3::new(-f.z, 0.0, f.x);
                let body = Vec3::new(p.x as f32, map.height(p.x, p.y) as f32, p.y as f32) - right * 0.75;
                for wide in [2.28, 0.44] {
                    let v = close(&map, body, (f, right), turned(false, 1.0), 1.75, wide);
                    let (way, head) = (v.look - v.eye, body + Vec3::Y * (1.75 * 1.22) - v.eye);
                    assert!(way.angle_between(head) < v.fov * 0.49, "hole {} at {p}: no head, {:.1} m away", h + 1, way.length());
                    all += 1;
                    near += (v.eye.distance(body) < 3.3) as u32;
                }
            }
        }
        println!("{all} places, {near} of them near");
        assert!(near > 20);
    }

    /// While a putt rolls the golfer is whole in the picture or not in it, but for the moment of going by.
    #[test]
    fn nobody_is_cut_while_a_putt_rolls() {
        const FRAME: f32 = 1.0 / 30.0;
        let c = &fairwhirl_content::courses()[0];
        let mut worst = std::collections::BTreeMap::<(u32, u32), (f32, bool, f32)>::new();
        for h in 0..c.holes.len() {
            let map = HoleMap::of(c, h, 0);
            for far in [2.0f64, 3.0, 4.0, 5.0, 6.5, 8.0, 11.0, 15.0] {
                for k in 0..4 {
                    let from = map.pin + glam::DVec2::from_angle(k as f64 * 1.6 + h as f64) * far;
                    if map.surface(from.x, from.y) != Surface::Green {
                        continue;
                    }
                    let to = map.pin - from;
                    let heading = to.x.atan2(-to.y);
                    let start = glam::DVec3::new(from.x, map.height(from.x, from.y), from.y);
                    let speed = (2.0 * 0.95 * (far + 0.3)).sqrt();
                    for wide in [1.78f32, 2.28] {
                        let sim = Sim::new(start, Launch { speed, ..default() }, heading, Air::default(), None);
                        let mut l = Live::new(sim, &map);
                        (l.club, l.heading) = (Club::Putter, heading);
                        let ahead = Vec3::new(heading.sin() as f32, 0.0, -heading.cos() as f32);
                        let foot = start.as_vec3() + ahead.cross(Vec3::Y) * -0.75;
                        let base = behind(&map, start.as_vec3(), ahead, false, true, wide);
                        let mut d = Director { now: base, goal: base, kind: Kind::Address, aspect: wide, ..default() };
                        let (mut cut, mut last, mut small) = (0.0, false, 9.9f32);
                        while !l.sim.ball.phase.done() {
                            (0..((FRAME * l.pace()) as f64 / STEP) as usize).for_each(|_| {
                                if !l.sim.ball.phase.done() {
                                    l.sim.step(&map, &mut |_| {})
                                }
                            });
                            let (kind, want, speed) = in_flight(&mut d, &map, &l, base, false, FRAME);
                            d.now = go_to(&mut d, &map, kind, want, speed, Some(l.pos()), FRAME);
                            let v = d.now;
                            let across = (foot - v.eye).with_y(0.0).normalize().cross(Vec3::Y) * 0.25;
                            let body = [0.1f32, 0.9, 1.6]
                                .iter()
                                .flat_map(|up| [across, -across].map(|a| foot + a + Vec3::Y * *up))
                                .map(|p| v.sees(p, wide).is_some_and(|q| q.abs().max_element() < 1.0));
                            let on = body.filter(|x| *x).count();
                            last = on > 0 && on < 6;
                            cut += if last { FRAME } else { 0.0 };
                            assert!(v.sees(l.pos(), wide).is_some_and(|q| q.abs().max_element() < 0.95), "the ball is lost");
                            small = small.min(1.0 / v.eye.distance(l.pos()));
                        }
                        let w = worst.entry(((far * 10.0) as u32, (wide * 100.0) as u32)).or_insert((0.0, false, 9.9));
                        *w = (w.0.max(cut), w.1 | last, w.2.min(small));
                    }
                }
            }
        }
        for (k, w) in &worst {
            println!(
                "{:.1} m, {}: cut for {:.2} s, at the end {}, ball up to {:.1} m away",
                k.0 as f32 / 10.0,
                k.1,
                w.0,
                w.1,
                1.0 / w.2
            );
        }
        assert!(worst.values().all(|w| w.0 < 0.7 && !w.1));
    }

    #[test]
    fn a_cut_changes_place_and_lens_in_the_same_picture() {
        let mut app = crate::ui::fits::phone(UVec2::new(1280, 720), 1.0, default());
        // The engine has looked at the lens by then, as in the game: the pages lie between the two.
        app.init_resource::<Director>().add_systems(PostUpdate, direct.after(bevy::camera::CameraUpdateSystems));
        let image = Image::new_target_texture(1280, 720, bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb, None);
        let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        app.world_mut().spawn((Camera3d::default(), Eye, bevy::camera::RenderTarget::from(image)));
        app.update();
        for (x, fov) in [(0.0, 0.5), (90.0, 1.1), (-40.0, 0.4), (7.0, 0.9)] {
            let eye = Vec3::new(x, 2.0, 5.0);
            app.world_mut().resource_mut::<Director>().hold = Some(View { eye, look: eye - Vec3::Z, fov });
            app.update();
            let mut all = app.world_mut().query_filtered::<(&Camera, &GlobalTransform), With<Eye>>();
            let (c, at) = all.single(app.world()).expect("one camera");
            let seen = 2.0 * (1.0 / c.clip_from_view().y_axis.y).atan();
            assert!(at.translation().distance(eye) < 0.01, "at {} and not at {eye}", at.translation());
            assert!((seen - fov).abs() < 0.001, "sees {seen:.2} and not {fov}");
        }
    }

    /// Frames of any length show the ball at the same place on the screen.
    #[test]
    fn the_ball_does_not_tremble() {
        let ball = |t: f32| Vec3::new(t * 3.0, 20.0 * t - 4.9 * t * t, -60.0 * t + 4.0 * t * t);
        let goal = |t: f32| View { eye: ball(t) + Vec3::new(0.0, 2.0, 8.0), look: ball(t) - Vec3::Z * 10.0, fov: 0.8 };
        let run = |frame: &mut dyn FnMut() -> f32| {
            let (mut t, mut v) = (0.0, goal(0.0));
            let mut seen = vec![];
            while t < 3.0 {
                let dt = frame();
                v = chase(v, goal(t), goal(t + dt), dt, 5.0);
                t += dt;
                seen.push((t, v.eye - ball(t)));
            }
            seen
        };
        let fine = run(&mut || 0.001);
        let mut rng = Rng::new(3);
        for (t, at) in run(&mut || rng.range(0.004, 0.05) as f32) {
            let same = fine[((t * 1000.0).round() as usize).clamp(1, fine.len()) - 1].1;
            assert!(at.distance(same) < 0.08, "{t:.2} s: {:.2} m off", at.distance(same));
        }
    }

    /// Close behind the lip of a bunker the camera at address goes higher.
    #[test]
    fn the_ball_at_address_is_in_sight() {
        for c in fairwhirl_content::courses() {
            let (mut all, mut hidden, mut before) = (0, 0, 0);
            for (i, h) in c.holes.iter().enumerate() {
                let map = HoleMap::of(&c, i, 0);
                for b in &h.bunkers {
                    let mid = fairwhirl_content::terrain::world(b.at());
                    for k in 0..48 {
                        let way = glam::DVec2::from_angle(k as f64 * std::f64::consts::FRAC_PI_4);
                        let p = mid + way * (b.size().0 * 0.18 * (k / 8) as f64);
                        if map.spot(p.x, p.y).bunker >= 0.0 || map.water(p.x, p.y).is_some() {
                            continue;
                        }
                        let ball = Vec3::new(p.x as f32, map.height(p.x, p.y) as f32 + 0.02, p.y as f32);
                        let f = Vec3::new(map.pin.x as f32 - ball.x, 0.0, map.pin.y as f32 - ball.z).normalize_or(Vec3::Z);
                        let (back, _, up, fov) = stands(false, 1.78);
                        let eye = above(&map, ball - f * back + Vec3::Y * up, 1.05);
                        let v = View { eye, look: ball + f * 30.0, fov };
                        let new = ball_in_picture(ball, over_the_edge(&map, ball, v), low(1.78), 1.78);
                        let down = below(new.eye, ball) - below(new.eye, new.look);
                        assert!(
                            down.tan() < (fov * 0.5).tan() * 0.82,
                            "{}, hole {}: the ball is below the picture",
                            c.name,
                            i + 1
                        );
                        all += 1;
                        before += !sees(&map, eye, ball) as usize;
                        hidden += !sees(&map, new.eye, ball) as usize;
                    }
                }
            }
            println!("{}: {all} places in sand, hidden before {before}, now {hidden}", c.name);
            assert!(hidden * 200 <= all, "{}: {hidden} of {all} hidden", c.name);
        }
    }

    /// Upright: the ball is always at the same height above the controls, whatever the ground, the flag is in the picture
    /// when it is anywhere near the line, and from above ball and target are both between texts and controls.
    #[cfg(feature = "upright")]
    #[test]
    fn upright_pictures_show_ball_and_flag() {
        let course = &fairwhirl_content::courses()[0];
        let (mut all, mut lost) = (0, vec![]);
        for wide in [1080.0 / 2460.0, 1080.0 / 1920.0, 1080.0 / 2520.0, 0.625] {
            for i in 0..course.holes.len() {
                let map = HoleMap::of(course, i, 0);
                let ground = |p: glam::DVec2| Vec3::new(p.x as f32, map.height(p.x, p.y) as f32, p.y as f32);
                let pin = ground(map.pin);
                for back in [3.0, 8.0, 40.0, 120.0, 250.0] {
                    let from = map.pin + (map.land.axis().at(0.0) - map.pin).normalize() * back;
                    if map.water(from.x, from.y).is_some() || !map.covers(from.x, from.y) {
                        continue;
                    }
                    let (ball, putt) = (ground(from), back < 10.0);
                    for turn in [0.0f32, 0.08, -0.08] {
                        let f = Quat::from_rotation_y(turn) * (pin - ball).with_y(0.0).normalize();
                        for left in [false, true] {
                            let v = behind(&map, ball, f, left, putt, wide);
                            let what = format!("hole {} from {back} m, turned {turn}, left {left}, {wide:.2}", i + 1);
                            let at = v.sees(ball, wide).unwrap_or(Vec2::splat(9.0));
                            if (at.y + low(wide)).abs() > 0.12 || at.x.abs() > 0.8 {
                                lost.push(format!("{what}: the ball is at {at}"));
                            }
                            let flag = v.sees(pin + Vec3::Y * 2.0, wide).unwrap_or(Vec2::splat(9.0));
                            all += 1;
                            if flag.abs().max_element() > 0.95 {
                                lost.push(format!("{what}: the flag is at {flag}"));
                            }
                        }
                        let end = ball + (pin - ball) * 0.9;
                        let v = from_above(ball, end, wide);
                        let seen = [ball, end].map(|p| v.sees(p, wide).unwrap_or(Vec2::splat(9.0)));
                        let high = v.eye.y - ball.y;
                        assert!(
                            high > 4.0 && seen[0].y > -0.6 && seen[1].y < 0.6 && seen[1].y > seen[0].y,
                            "hole {} from {back} m, {wide:.2}: from {high:.1} m up at {seen:?}",
                            i + 1
                        );
                    }
                }
            }
        }
        // Past a tree the camera stands somewhere else.
        assert!(lost.len() * 50 < all, "{} of {all}\n{}", lost.len(), lost.join("\n"));
    }

    /// Upright: a ball that stops on the green stops with the flag in the picture.
    #[cfg(feature = "upright")]
    #[test]
    fn upright_a_ball_on_the_green_lies_by_the_flag() {
        let course = &fairwhirl_content::courses()[0];
        let (mut all, mut lost) = (0, vec![]);
        for i in 0..course.holes.len() {
            let map = HoleMap::of(course, i, 0);
            let ground = |p: glam::DVec2| glam::DVec3::new(p.x, map.height(p.x, p.y), p.y);
            let from = map.pin + (map.land.axis().at(0.0) - map.pin).normalize() * 120.0;
            let to = map.pin - from;
            for turn in 0..8 {
                let end = map.pin + glam::DVec2::from_angle(turn as f64 * 0.785) * 7.0;
                if map.surface(end.x, end.y) != fairwhirl_core::Surface::Green {
                    continue;
                }
                let sim = Sim::new(ground(from), Club::Pitching.usual(1.0), to.x.atan2(-to.y), Air::default(), Some(map.pin));
                let mut l = Live::new(sim, &map);
                (l.land, l.end) = (ground(end - to.normalize() * 4.0), ground(end));
                let wide = 1080.0 / 2460.0;
                let v = landing(&map, &l, wide);
                let far = v.eye.distance(l.end.as_vec3());
                let fov = (2.0 * (2.3 / far).atan()).clamp(0.10, v.fov);
                let v = View { look: l.end.as_vec3() + Vec3::Y * 0.15, fov, ..v };
                all += 1;
                let flag = v.sees(ground(map.pin).as_vec3() + Vec3::Y * 1.0, wide).unwrap_or(Vec2::splat(9.0));
                if flag.abs().max_element() > 1.0 {
                    lost.push(format!("hole {} from {turn}: {flag}", i + 1));
                }
            }
        }
        assert!(all > 60 && lost.len() * 8 < all, "{} of {all}\n{}", lost.len(), lost.join("\n"));
    }

    /// In sand, under trees and behind slopes too.
    #[test]
    fn the_ball_at_rest_is_in_sight() {
        for c in fairwhirl_content::courses() {
            let (mut all, mut hidden) = (0, vec![]);
            for (i, h) in c.holes.iter().enumerate() {
                let map = HoleMap::of(&c, i, 0);
                let mut rng = Rng::new(i as u64);
                let axis = map.land.axis();
                let mut spots = vec![];
                for b in &h.bunkers {
                    let mid = fairwhirl_content::terrain::world(b.at());
                    let mut place = || mid + glam::DVec2::new(rng.normal(), rng.normal()) * b.size().0 * 0.4;
                    spots.extend((0..12).map(|_| place()).filter(|p| map.spot(p.x, p.y).bunker < 0.0));
                }
                for _ in 0..60 {
                    let p = axis.at(map.length() * rng.range(0.3, 1.0));
                    spots.push(p + glam::DVec2::new(rng.range(-30.0, 30.0), rng.range(-30.0, 30.0)));
                }
                for p in spots {
                    if map.water(p.x, p.y).is_some() {
                        continue;
                    }
                    let ball = Vec3::new(p.x as f32, map.height(p.x, p.y) as f32 + 0.02, p.y as f32);
                    let a = rng.range(0.0, 6.3) as f32;
                    let eye = above(&map, ball + Vec3::new(a.sin() * 15.0, 3.2, a.cos() * 15.0), 1.7);
                    all += 1;
                    if !sees(&map, in_sight(&map, eye, ball), ball) {
                        hidden.push((i + 1, ball));
                    }
                }
            }
            assert!(
                hidden.len() * 200 <= all,
                "{}: {} of {all} hidden, {:?}",
                c.name,
                hidden.len(),
                &hidden[..hidden.len().min(8)]
            );
        }
    }

    /// Beside and under trees with low branches the picture at address shows the golfer and the way, not leaves.
    #[test]
    fn the_camera_at_address_is_not_in_a_tree() {
        for c in fairwhirl_content::courses() {
            let (mut all, mut inside, mut dark, mut hidden, mut lost) = (0, 0, 0, 0, 0);
            for i in 0..c.holes.len() {
                let map = HoleMap::of(&c, i, 0);
                let mut rng = Rng::new(i as u64 + 40);
                let low = |p: &&fairwhirl_content::terrain::Plant| {
                    let b = p.kind.build();
                    b.leaves > 0.3 && b.trunk > 0.0 && b.base * p.scale < 3.5 || b.bushy() && b.crown * p.scale > 0.8
                };
                let trees: Vec<_> = map.plants.iter().filter(low).collect();
                for t in trees.iter().step_by(trees.len().div_ceil(80).max(1)) {
                    let b = t.kind.build();
                    for _ in 0..8 {
                        let far = rng.range(b.trunk * t.scale + 0.3, b.crown * t.scale + 5.0);
                        let p = t.pos.xz() + glam::DVec2::from_angle(rng.range(0.0, std::f64::consts::TAU)) * far;
                        let dry = map.covers(p.x, p.y) && map.water(p.x, p.y).is_none() && !map.out_of_bounds(p.x, p.y);
                        if !dry || !fairwhirl_core::round::has_room(p, &map) {
                            continue;
                        }
                        let ball = Vec3::new(p.x as f32, map.height(p.x, p.y) as f32 + 0.02, p.y as f32);
                        let f = Vec3::new(map.pin.x as f32 - ball.x, 0.0, map.pin.y as f32 - ball.z).normalize_or(Vec3::Z);
                        let v = behind(&map, ball, f, false, false, 1.78);
                        let leaves = |p: Vec3| map.twigs(p.as_dvec3()) > 0.0;
                        let turn = Transform::from_translation(v.eye).looking_at(v.look, Vec3::Y).rotation;
                        let high = (v.fov * 0.5).tan();
                        let rays = (0..45)
                            .map(|i| Vec3::new(((i % 9) as f32 / 4.0 - 1.0) * 1.78, (i / 9) as f32 / 2.0 - 1.0, 0.0) * high);
                        let near = |d: &Vec3| (1..7).any(|k| leaves(v.eye + turn * (*d - Vec3::Z) * (k as f32 * 0.25)));
                        all += 1;
                        inside += leaves(v.eye) as u32;
                        dark += (rays.filter(near).count() > 11) as u32;
                        let foot = ball - Vec3::new(-f.z, 0.0, f.x) * 0.75 - f * 0.15;
                        // So is a golfer who stands in it.
                        let free = !leaves(foot + Vec3::Y * 0.4) && !leaves(foot + Vec3::Y * 1.2);
                        lost += (free && covered(&map, v.eye, foot) > 0.6) as u32;
                        // A ball among the leaves of a bush is seen from nowhere.
                        hidden += (!leaves(ball + Vec3::Y * 0.2) && !sees(&map, v.eye, ball)) as u32;
                    }
                }
            }
            println!(
                "{}: {all} lies, {inside} in leaves, {dark} with leaves close before a quarter, {hidden} without the ball, {lost} without the golfer",
                c.name
            );
            assert!(
                inside * 500 <= all && dark * 25 <= all && hidden * 50 <= all && lost * 100 <= all,
                "{}: {inside} {dark} {hidden} {lost} of {all}",
                c.name
            );
        }
    }

    /// Shots from every tee and along every hole, seen by the camera as in the game: never in the ground, in a
    /// tree or in a building, no hopping about, and the ball in the picture from the landing until it stops.
    /// A ball that rolls through a thicket may be the one in a hundred.
    #[test]
    fn the_ball_is_seen_until_it_stops() {
        for c in fairwhirl_content::courses() {
            let all: Vec<_> = std::thread::scope(|s| {
                let c = &c;
                let runs: Vec<_> = (0..c.holes.len()).map(|i| s.spawn(move || watched(i + 1, &HoleMap::of(c, i, 0)))).collect();
                runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
            });
            let bad: Vec<_> = all.iter().filter(|f| !f.is_empty()).map(|f| f.join(", ")).collect();
            println!("{}: {} shots, {} with a fault\n{}", c.name, all.len(), bad.len(), bad.join("\n"));
            assert!(
                all.len() * 18 > c.holes.len() * 300 && bad.len() <= 1,
                "{}: {} of {}\n{}",
                c.name,
                bad.len(),
                all.len(),
                bad.join("\n")
            );
        }
    }

    /// Of nine lines through the upper part of a picture, those that end in the sky or on something far away.
    fn far_lines(map: &HoleMap, v: &View, wide: f32, high: f32, reach: usize) -> usize {
        let to = Transform::from_translation(v.eye).looking_at(v.look, Vec3::Y);
        let half = (lens(v.fov, wide) * 0.5).tan();
        let ends = |x: f32| {
            let way = (Vec3::from(to.forward()) + to.right() * (x * half * wide) + to.up() * (high * half)).normalize();
            (1..reach).all(|i| {
                let p = v.eye + way * i as f32;
                p.y > map.height(p.x as f64, p.z as f64) as f32 && map.leaves(p.as_dvec3()) <= 0.0
            })
        };
        (-4..=4).filter(|i| ends(*i as f32 * 0.22)).count()
    }

    /// Whoever hits a long one sees where it goes: from the landing on, more than grass and a dot, and mostly the hole.
    #[test]
    fn a_long_shot_ends_in_a_landscape() {
        const FRAME: f32 = 1.0 / 15.0;
        for c in fairwhirl_content::courses() {
            let (mut all, mut grass, mut hole, mut sky, mut longest) = (0.0, 0.0, 0.0, 0.0, vec![]);
            for (i, _) in c.holes.iter().enumerate().filter(|(_, h)| h.par > 3) {
                let map = HoleMap::of(&c, i, 0);
                for (n, wide) in [(0, 1.78), (1, 1.78), (2, 2.28), (3, 2.28)] {
                    let start = map.facts().tee;
                    let to = map.first_look(0) - glam::DVec2::new(start.x, start.z);
                    let heading = to.x.atan2(-to.y) + [0.0, 0.05, -0.05, 0.0][n];
                    let sim =
                        Sim::new(start, Club::Driver.usual([1.0, 0.9, 0.95, 1.12][n]), heading, Air::default(), Some(map.pin));
                    let mut l = Live::new(sim, &map);
                    (l.club, l.heading) = (Club::Driver, heading);
                    let ahead = Vec3::new(heading.sin() as f32, 0.0, -heading.cos() as f32);
                    let base = behind(&map, start.as_vec3(), ahead, false, false, wide);
                    let mut d = Director { now: base, goal: base, kind: Kind::Address, aspect: wide, ..default() };
                    let pin = Vec3::new(map.pin.x as f32, map.height(map.pin.x, map.pin.y) as f32 + 1.0, map.pin.y as f32);
                    let mut own = 0.0;
                    while !l.sim.ball.phase.done() {
                        (0..((FRAME * l.pace()) as f64 / STEP) as usize).for_each(|_| {
                            if !l.sim.ball.phase.done() {
                                l.sim.step(&map, &mut |_| {})
                            }
                        });
                        let (kind, want, speed) = in_flight(&mut d, &map, &l, base, false, FRAME);
                        d.now = go_to(&mut d, &map, kind, want, speed, Some(l.pos()), FRAME);
                        if l.sim.time < l.land_time {
                            // All nine lines near the lower edge end in the sky.
                            sky +=
                                if kind == Kind::Landing && far_lines(&map, &d.now, wide, -0.85, 400) == 9 { FRAME } else { 0.0 };
                            continue;
                        }
                        all += FRAME;
                        let flag = d.now.sees(pin, wide).is_some_and(|p| p.abs().max_element() < 1.0);
                        own += if !flag && far_lines(&map, &d.now, wide, 0.75, 60) < 3 { FRAME } else { 0.0 };
                        hole += if flag { FRAME } else { 0.0 };
                    }
                    // It lies there for a second more, before the golfer is seen.
                    let flag = d.now.sees(pin, wide).is_some_and(|p| p.abs().max_element() < 1.0);
                    own += if !flag && far_lines(&map, &d.now, wide, 0.75, 60) < 3 { 1.0 } else { 0.0 };
                    grass += own;
                    longest.push((own, i + 1, n));
                }
            }
            // A course of par 3 holes only has no long shot.
            if longest.is_empty() {
                continue;
            }
            longest.sort_by(|a, b| b.0.total_cmp(&a.0));
            let n = longest.len() as f32;
            println!(
                "{}: {:.1} s from the landing on, {:.1} s only grass, {:.1} s with the hole, {:.1} s only sky before; worst {:?}",
                c.name,
                all / n + 1.0,
                grass / n,
                hole / n,
                sky / n,
                &longest[..5]
            );
            assert!(grass / n < 0.6 && hole > all * 0.6 && sky / n < 0.2, "{}", c.name);
        }
    }

    /// The faults of every shot along a hole.
    fn watched(hole: usize, map: &HoleMap) -> Vec<Vec<String>> {
        const FRAME: f32 = 1.0 / 20.0;
        let (axis, long) = (map.land.axis(), map.length());
        let mut rng = Rng::new(hole as u64);
        let shots: Vec<_> = (0..24)
            .map(|n| {
                let (share, club) =
                    [(0.0, Club::Driver), (0.3, Club::Wood3), (0.5, Club::Iron5), (0.7, Club::Iron8), (0.85, Club::Sand)]
                        [[0, 0, 1, 2, 3, 4][n % 6]];
                let wide = if club == Club::Driver { 0.0 } else { rng.range(-18.0, 18.0) };
                (axis.at(long * share) + glam::DVec2::X * wide, club, rng.range(-0.25, 0.25), rng.range(0.6, 1.0))
            })
            .filter(|s| map.water(s.0.x, s.0.y).is_none())
            .collect();
        let mut faults = vec![];
        for (n, (from, club, turn, power)) in shots.into_iter().enumerate() {
            let to = if club == Club::Driver { map.first_look(0) } else { map.pin } - from;
            let heading = to.x.atan2(-to.y) + turn;
            let start = glam::DVec3::new(from.x, map.height(from.x, from.y) + 0.03, from.y);
            let sim = Sim::new(start, club.usual(power), heading, Air::default(), Some(map.pin));
            let mut l = Live::new(sim, map);
            (l.club, l.heading) = (club, heading);
            let ahead = Vec3::new(heading.sin() as f32, 0.0, -heading.cos() as f32);
            let base = behind(map, start.as_vec3(), ahead, false, false, 1.78);
            let mut d = Director { now: base, goal: base, kind: Kind::Address, aspect: 1.78, ..default() };
            let (mut worst, mut blind) = (std::collections::BTreeMap::<&str, (f32, f32)>::new(), 0.0);
            let mut cuts = 0;
            while !l.sim.ball.phase.done() {
                (0..((FRAME * l.pace()) as f64 / STEP) as usize).for_each(|_| {
                    if !l.sim.ball.phase.done() {
                        l.sim.step(map, &mut |_| {})
                    }
                });
                let last = d.now.eye;
                let (kind, want, speed) = in_flight(&mut d, map, &l, base, false, FRAME);
                d.now = go_to(&mut d, map, kind, want, speed, Some(l.pos()), FRAME);
                if kind == Kind::Address {
                    continue;
                }
                let (v, t) = (d.now, l.sim.time as f32);
                let mut say = |what, much: f32| {
                    let w = worst.entry(what).or_insert((t, much));
                    w.1 = w.1.max(much);
                };
                let (x, z, eye) = (v.eye.x as f64, v.eye.z as f64, v.eye.as_dvec3());
                let under = map.height(x, z).max(map.water(x, z).unwrap_or(f64::MIN)) as f32 + 0.4 - v.eye.y;
                if under > 0.0 {
                    say("camera in the ground", under);
                }
                if map.twigs(eye) > 0.0 || map.post(eye).is_some() {
                    say(if kind == Kind::Follow { "camera behind the ball in a tree" } else { "camera in a tree" }, 0.0);
                }
                if map.wall(eye + glam::DVec3::Y * 60.0, eye).is_some() {
                    say("camera in a building", 0.0);
                }
                if t < l.land_time as f32 {
                    continue;
                }
                cuts += (v.eye.distance(last) > 3.0) as usize;
                // Down a cliff there is no single place for all of it.
                if cuts as f32 > 3.0 + (t - l.land_time as f32) / 3.0 {
                    say("another place", cuts as f32);
                }
                let on = v.sees(l.pos(), 1.78).is_some_and(|p| p.abs().max_element() < 0.95);
                // A ball that comes down through a tree is among its leaves.
                let deep = map.leaves(l.pos().as_dvec3() + glam::DVec3::Y * 0.1) > 0.0;
                blind = if on && (deep || sees(map, v.eye, l.pos())) { 0.0 } else { blind + FRAME };
                if blind > 0.8 {
                    say("ball out of sight", blind);
                }
            }
            let say = |(what, (t, much))| {
                format!(
                    "hole {hole}, shot {n} {club:?}: {what} at {t:.1} s of {:.1}, landed {:.1}, {much:.1}",
                    l.end_time, l.land_time
                )
            };
            faults.push(worst.into_iter().map(say).collect());
        }
        faults
    }

    #[test]
    fn a_flight_from_the_side_is_never_only_sky() {
        for course in fairwhirl_content::courses() {
            for i in 0..course.holes.len() {
                let map = HoleMap::of(&course, i, 0);
                let from = map.land.axis().at(0.0);
                let to = map.first_look(0) - from;
                let start = glam::DVec3::new(from.x, map.height(from.x, from.y) + 0.03, from.y);
                let sim = Sim::new(start, Club::Driver.usual(1.0), to.x.atan2(-to.y), Air::default(), Some(map.pin));
                let l = Live::new(sim, &map);
                let ahead = Vec3::new(to.x as f32, 0.0, to.y as f32).normalize();
                let stand = start.as_vec3().lerp(l.land.as_vec3(), 0.45) + Vec3::new(-ahead.z, 0.0, ahead.x) * 38.0;
                for k in 8..40 {
                    let at = at_time(&l, l.land_time as f32 * k as f32 / 44.0);
                    let v = beside(&map, stand, at);
                    let seen = |p: Vec3| v.sees(p, 1.78).map_or(9.0, |q| q.y);
                    let edge = seen(v.eye + (v.look - v.eye).with_y(0.0) * 9.0);
                    assert!(seen(at).abs() < 0.97, "hole {}: the ball is at {:.2}", i + 1, seen(at));
                    assert!((-0.99..0.9).contains(&edge), "hole {}: the land ends at {edge:.2}", i + 1);
                }
            }
        }
    }

    /// What a player sees from above while aiming, and the pass over the hole, are never a picture of leaves.
    #[test]
    fn a_camera_high_up_is_not_in_a_tree() {
        for c in fairwhirl_content::courses() {
            let (mut all, mut bad, mut fly, mut leaves) = (0, vec![], 0, vec![]);
            for i in 0..c.holes.len() {
                let map = HoleMap::of(&c, i, 0);
                let ground = |p: glam::DVec2| Vec3::new(p.x as f32, map.height(p.x, p.y) as f32 + 0.02, p.y as f32);
                let mut rng = Rng::new(i as u64 + 7);
                let (axis, long, pin) = (map.land.axis(), map.length(), ground(map.pin));
                for n in 0..60 {
                    let back = [8.0_f64, 15.0, 25.0, 40.0, 70.0, 110.0, 150.0, 200.0][n % 8].min(long);
                    let p = axis.at(long - back) + glam::DVec2::X * rng.range(-20.0, 20.0);
                    if map.water(p.x, p.y).is_some() || !map.covers(p.x, p.y) || map.out_of_bounds(p.x, p.y) {
                        continue;
                    }
                    let ball = ground(p);
                    let to = Quat::from_rotation_y(rng.range(-0.15, 0.15) as f32) * (pin - ball).with_y(0.0);
                    for wide in [1.78, 1080.0 / 2460.0] {
                        let v = over_the_shot(&map, ball, ball + to, to.normalize_or(Vec3::NEG_Z), wide);
                        let full = leafy(&map, &v, wide);
                        all += 1;
                        if full > 0.3 {
                            bad.push(format!("hole {} from {back} m, {wide:.2}: {full:.2}", i + 1));
                        }
                    }
                }
                let base = behind(&map, ground(axis.at(0.0)), Vec3::NEG_Z, false, false, 1.78);
                let t = std::time::Instant::now();
                let way = free_way(&map, base, 1.78);
                println!("hole {} way {way} {:?}", i + 1, t.elapsed());
                for f in 0..74 {
                    let k = f as f32 / 74.0;
                    let full = leafy(&map, &flyover(&map, k, base, way), 1.78);
                    fly += 1;
                    if full > 0.3 && k < 0.95 {
                        leaves.push(format!("hole {} at {:.1} s: {full:.2}", i + 1, k * 7.4));
                    }
                }
            }
            println!("{}: from above {} of {all}, flyover {} of {fly}", c.name, bad.len(), leaves.len());
            println!("{}\n{}", bad.join("\n"), leaves.join("\n"));
            assert!(bad.len() * 200 <= all && leaves.len() * 300 <= fly, "{}: {} {}", c.name, bad.len(), leaves.len());
        }
    }

    /// The pass over a hole looks over the land, not at a wall of it, and never jumps.
    #[test]
    fn nothing_stands_before_the_flyover() {
        for course in fairwhirl_content::courses() {
            for i in 0..course.holes.len() {
                let map = HoleMap::of(&course, i, 0);
                let tee = map.land.axis().at(0.0);
                let eye = Vec3::new(tee.x as f32, map.height(tee.x, tee.y) as f32 + 1.5, tee.y as f32 + 3.75);
                let end = View { eye, look: eye - Vec3::Z * 30.0, fov: FOV };
                let mut last: Option<View> = None;
                let way = free_way(&map, end, 1.78);
                for f in 0..=444 {
                    let v = flyover(&map, f as f32 / 444.0, end, way);
                    let what = format!("hole {} at {:.2} s", i + 1, f as f32 / 60.0);
                    for k in 0..18 {
                        let p = v.eye.lerp(v.look, k as f32 / 20.0);
                        let ground = map.height(p.x as f64, p.z as f64) as f32;
                        assert!(f > 330 || p.y > ground, "{what}: {:.1} m of land in the way", ground - p.y);
                    }
                    if let Some(l) = last {
                        assert!(v.eye.distance(l.eye) < 3.5, "{what}: jumps {:.1} m", v.eye.distance(l.eye));
                    }
                    last = Some(v);
                }
            }
        }
    }
}
