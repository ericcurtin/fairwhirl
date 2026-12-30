// SPDX-License-Identifier: Apache-2.0
//! What is there to aim at in a game on the range: rings and a fairway painted on the grass, and boats at sea.

use crate::{
    app::{Round, Screen, Stage},
    fx::{Strip, empty, painted},
    play::Game,
    world::{Loaded, sites::Yard},
};
use bevy::prelude::*;
use fairwhirl_content::{HoleMap, course::file_name};
use fairwhirl_core::{
    Ground,
    games::{Contest, FLEET, Lane, Rings, SINKS, Sport},
    range::{Ring, Target},
};
use glam::DVec2;
use std::f64::consts::TAU;

pub struct TargetsPlugin;

impl Plugin for TargetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(PostUpdate, (paint, launch, (sail, buoys)).chain().before(TransformSystems::Propagate));
    }
}

/// What lies painted on the grass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    Rings(Rings),
    Lane(Lane),
    /// Only one, wherever somebody wants it.
    Ring(Ring),
}

/// A flag is played at now, wherever it stands.
pub fn flag_is_played(g: &Game, r: &Round) -> bool {
    match &r.contest {
        Some(c) => c.sport == Sport::Pin || c.sport.is_drill(),
        None => matches!(g.target, Target::Flag(_) | Target::Place(_)),
    }
}

/// What this round has painted for the next ball.
pub fn on_the_grass(g: &Game, r: &Round) -> Option<Paint> {
    let Some(c) = &r.contest else {
        return match g.target {
            Target::Ring(ring) => Some(Paint::Ring(ring)),
            Target::Lane(l) => Some(Paint::Lane(l)),
            Target::Flag(_) | Target::Place(_) => None,
        };
    };
    // The ball that has just come down lies in its own rings until the next one is up.
    let n = c.sheets.get(r.turn)?.balls.len();
    let ball = if g.stage == Stage::Rest { n.saturating_sub(1) } else { n }.min(9);
    match c.sport {
        Sport::Rings => Some(Paint::Rings(c.rings(ball))),
        Sport::Drive => Some(Paint::Lane(c.lane())),
        Sport::Pin | Sport::Boats | Sport::Putts => None,
        Sport::Approach | Sport::Zone | Sport::Chips => Some(Paint::Rings(c.drill(ball)?.rings(g.map.pin))),
    }
}

#[derive(Component)]
struct Painted;

/// One of the boats, by its place in the fleet, and the ring in which it is hit.
#[derive(Component)]
struct Boat(usize);
#[derive(Component)]
struct Buoy(usize);

/// What the boats are drawn with.
#[derive(Resource)]
struct Inks {
    ring: Handle<Mesh>,
    /// Instead of a boat that is not there.
    hull: Handle<Mesh>,
    wood: Handle<StandardMaterial>,
    plain: Handle<StandardMaterial>,
    chosen: Handle<StandardMaterial>,
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    commands.spawn((Painted, Mesh3d(meshes.add(empty())), MeshMaterial3d(mats.add(painted(Color::WHITE))), crate::fx::flat()));
    let mut s = Strip::default();
    circle(&mut s, 0.5, 1.0, 0.94, 0.0, |x, z, up| Vec3::new(x as f32, up, z as f32), [1.0; 4]);
    let mut ring = empty();
    s.fill(&mut ring);
    commands.insert_resource(Inks {
        ring: meshes.add(ring),
        hull: meshes.add(Cuboid::new(2.0, 3.0, 8.0)),
        wood: mats.add(Color::srgb(0.9, 0.9, 0.86)),
        plain: mats.add(painted(Color::srgba(1.0, 1.0, 1.0, 0.5))),
        chosen: mats.add(painted(Color::srgba(1.0, 0.78, 0.15, 0.95))),
    });
}

/// A band round a middle, with a low edge that is seen from the tee, where the band itself is only a line.
fn circle(s: &mut Strip, high: f32, out: f64, inner: f64, up: f32, at: impl Fn(f64, f64, f32) -> Vec3, ink: [f32; 4]) {
    let n = ((out * TAU / 1.6) as usize).clamp(48, 128);
    let on = |i: usize, r: f64, up: f32| {
        let a = (i % n) as f64 / n as f64 * TAU;
        at(a.cos() * r, a.sin() * r, up)
    };
    for i in 0..n {
        s.quad([on(i, inner, up), on(i, out, up), on(i + 1, inner, up), on(i + 1, out, up)], [[0.5, 0.5]; 4], ink);
        if high > 0.0 {
            let low = [ink[0], ink[1], ink[2], ink[3] * 0.45];
            s.quad([on(i, out, up), on(i, out, high), on(i + 1, out, up), on(i + 1, out, high)], [[0.5, 0.5]; 4], low);
        }
    }
}

/// From the middle: what counts most is the warmest.
const INKS: [[f32; 3]; 3] = [[1.0, 0.24, 0.12], [1.0, 1.0, 1.0], [0.12, 0.45, 1.0]];
/// It lies so far above the ground, which is drawn in larger pieces than it is.
const OVER: f32 = 0.1;

/// All of it as one mesh. `from` is where the players stand.
fn draw(map: &HoleMap, what: Paint, from: DVec2) -> Strip {
    let mut s = Strip::default();
    let on = |p: DVec2, up: f32| Vec3::new(p.x as f32, map.height(p.x, p.y).max(0.0) as f32 + up, p.y as f32);
    // As thick as it has to be to be seen from there.
    let thick = |far: f64| (far * 0.003).clamp(0.12, 0.8);
    match what {
        Paint::Ring(r) => {
            let far = r.mid.distance(from);
            let at = |x: f64, z: f64, up: f32| on(r.mid + DVec2::new(x, z), up);
            let [a, b, c] = INKS[0];
            let steps = (r.radius / 3.0).ceil() as usize;
            for k in 0..steps {
                let part = |k: usize| r.radius * k as f64 / steps as f64;
                circle(&mut s, 0.0, part(k + 1), part(k), OVER, at, [a, b, c, 0.36]);
            }
            // Alone it has to be found between all the balls.
            let high = OVER + (far * 0.009).clamp(0.2, 2.2) as f32;
            circle(&mut s, high, r.radius, r.radius - thick(far) * 1.4, OVER + 0.01, at, [1.0, 1.0, 1.0, 0.95]);
        }
        Paint::Rings(r) => {
            let far = r.mid.distance(from);
            let at = |x: f64, z: f64, up: f32| on(r.mid + DVec2::new(x, z), up);
            // The grass between them has a little of their colour, the outer one first.
            for i in [2, 1, 0] {
                let [a, b, c] = INKS[i];
                let inner = if i == 0 { 0.0 } else { r.radii[i - 1] };
                let steps = ((r.radii[i] - inner) / 3.0).ceil().max(1.0) as usize;
                let part = |k: usize| inner + (r.radii[i] - inner) * k as f64 / steps as f64;
                for k in 0..steps {
                    circle(&mut s, 0.0, part(k + 1), part(k), OVER, at, [a, b, c, 0.30]);
                }
                circle(
                    &mut s,
                    OVER + (far * 0.005).clamp(0.15, 1.1) as f32,
                    r.radii[i],
                    r.radii[i] - thick(far),
                    OVER + 0.01,
                    at,
                    [a, b, c, 0.95],
                );
            }
        }
        Paint::Lane(l) => {
            const STEP: f64 = 6.0;
            let n = ((l.to - l.from) / STEP) as usize;
            let white = |a: f32| [1.0, 1.0, 1.0, a];
            for i in 0..n {
                let (a, b) = (l.from + i as f64 * STEP, l.from + (i + 1) as f64 * STEP);
                let across = ((l.wide / STEP).ceil() as usize).max(2);
                // Mown in stripes, as fairways are.
                let shade = if (i / 4) % 2 == 0 { 0.16 } else { 0.07 };
                for k in 0..across {
                    let x = |k: usize| l.wide * (k as f64 / across as f64 - 0.5);
                    let p = |k, far: f64| on(DVec2::new(x(k), -far), OVER);
                    s.quad([p(k, a), p(k + 1, a), p(k, b), p(k + 1, b)], [[0.5, 0.5]; 4], white(shade));
                }
                for side in [-1.0, 1.0] {
                    let edge = l.wide * 0.5 * side;
                    let p = |far: f64, inside: f64, up: f32| on(DVec2::new(edge - side * inside, -far), up);
                    let (w, v) = (thick(a) * 1.5, thick(b) * 1.5);
                    let line = [p(a, w, OVER + 0.01), p(a, 0.0, OVER + 0.01), p(b, v, OVER + 0.01), p(b, 0.0, OVER + 0.01)];
                    s.quad(line, [[0.5, 0.5]; 4], white(0.95));
                    let high = |far: f64| OVER + (far * 0.003) as f32;
                    s.quad(
                        [p(a, 0.0, OVER), p(a, 0.0, high(a)), p(b, 0.0, OVER), p(b, 0.0, high(b))],
                        [[0.5, 0.5]; 4],
                        white(0.5),
                    );
                }
            }
        }
    }
    s
}

fn paint(
    game: Option<Res<Game>>,
    round: Option<Res<Round>>,
    mut q: Query<(&Mesh3d, &mut Visibility), With<Painted>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<Option<(Paint, DVec2)>>,
) {
    let Ok((mesh, mut vis)) = q.single_mut() else { return };
    let what = game.as_ref().zip(round.as_ref()).filter(|(g, _)| g.stage != Stage::Loading);
    let Some((what, turn, g)) = what.and_then(|(g, r)| Some((on_the_grass(g, r)?, r.turn, g))) else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    vis.set_if_neq(Visibility::Visible);
    // Everybody tees off from the same place, but the balls of a drill lie anywhere.
    let play = g.play(turn);
    let drill = round.is_some_and(|r| r.contest.as_ref().is_some_and(|c| c.sport.is_drill()));
    let from = if drill && g.stage != Stage::Aim {
        made.map_or(play.ball.xz(), |m| m.1)
    } else if drill {
        play.ball.xz()
    } else {
        play.facts.tee.xz()
    };
    if *made == Some((what, from)) {
        return;
    }
    let Some(mut m) = meshes.get_mut(&mesh.0) else { return };
    *made = Some((what, from));
    draw(&g.map, what, from).fill(&mut m);
}

/// The kinds of boats, each with its share of its size: the small ones are easier to see so.
const KINDS: [(&str, f32); FLEET] = [("sailboat_a", 1.0), ("sailboat_b", 1.3), ("yacht", 0.8)];

/// Puts the boats to sea when a game with them has begun on this ground.
fn launch(
    mut commands: Commands,
    round: Option<Res<Round>>,
    loaded: Option<Res<Loaded>>,
    yard: Option<Res<Yard>>,
    inks: Res<Inks>,
    mut done: Local<Option<Entity>>,
) {
    let (Some(r), Some(l), Some(yard)) = (round, loaded, yard) else { return };
    if *done == Some(l.root) || fleet(&r).is_none() {
        return;
    }
    *done = Some(l.root);
    for (i, (name, _)) in KINDS.iter().enumerate() {
        let boat = (Boat(i), Transform::default(), Visibility::Hidden, ChildOf(l.root));
        let boat = commands.spawn(boat).id();
        if yard.put(&mut commands, boat, file_name(name), Transform::default()).is_none() {
            let hull = (Mesh3d(inks.hull.clone()), MeshMaterial3d(inks.wood.clone()), ChildOf(boat));
            commands.spawn(hull);
        }
        commands.spawn((
            Buoy(i),
            Mesh3d(inks.ring.clone()),
            MeshMaterial3d(inks.plain.clone()),
            crate::fx::flat(),
            Transform::default(),
            ChildOf(l.root),
        ));
    }
}

fn fleet(r: &Round) -> Option<&Contest> {
    r.contest.as_ref().filter(|c| c.sport == Sport::Boats)
}

/// How long it takes a new boat to come up, seconds.
const COMES: f32 = 0.7;

/// The boats where the game has them. One that was hit goes down by the stern.
fn sail(
    round: Option<Res<Round>>,
    game: Option<Res<Game>>,
    screen: Res<State<Screen>>,
    time: Res<Time>,
    mut all: Query<(&Boat, &mut Transform, &mut Visibility)>,
    mut since: Local<[(u32, f32); FLEET]>,
) {
    let c = shown(&round, &game, &screen);
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (b, mut place, mut vis) in &mut all {
        let Some((c, boat)) = c.and_then(|c| Some((c, *c.fleet.get(b.0)?))) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let (at, way) = c.boat(boat);
        // Models face +z.
        let ahead = Quat::from_rotation_y((way.x as f32).atan2(way.y as f32));
        let new = since[b.0].0 != boat.number + 1;
        since[b.0] = (boat.number + 1, if new { 0.0 } else { since[b.0].1 + dt });
        // It comes about at the end of its way, not all at once.
        let turned = if new { ahead } else { Quat::from_rotation_y(yaw(place.rotation)).slerp(ahead, (dt * 1.6).min(1.0)) };
        let up = (since[b.0].1 / COMES).min(1.0);
        let size = KINDS[b.0].1 * (1.0 - (1.0 - up).powi(3)).max(0.01);
        let swell = |rate: f32, k: f32| (t * rate + b.0 as f32 * k).sin();
        let down = boat.sunk.map_or(0.0, |s| ((c.time - s) / SINKS).clamp(0.0, 1.0) as f32);
        let deep = 0.08 * swell(0.9, 1.7) - 15.0 * size * down.powf(1.8);
        *place = Transform {
            translation: Vec3::new(at.x as f32, deep, at.y as f32),
            rotation: turned
                * Quat::from_rotation_x(0.025 * swell(1.05, 0.7) - 0.75 * down.powf(0.7))
                * Quat::from_rotation_z(0.045 * swell(0.75, 1.4) + 0.35 * down),
            scale: Vec3::splat(size),
        };
        vis.set_if_neq(if down < 1.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn yaw(q: Quat) -> f32 {
    let f = q * Vec3::Z;
    f.x.atan2(f.z)
}

fn shown<'a>(round: &'a Option<Res<Round>>, game: &Option<Res<Game>>, screen: &Res<State<Screen>>) -> Option<&'a Contest> {
    let on = matches!(screen.get(), Screen::Play | Screen::Results) && game.as_ref().is_some_and(|g| g.stage != Stage::Loading);
    round.as_ref().filter(|_| on).and_then(|r| fleet(r))
}

/// A ball that comes down inside its ring sinks a boat. The one somebody aims at has another colour.
fn buoys(
    round: Option<Res<Round>>,
    game: Option<Res<Game>>,
    screen: Res<State<Screen>>,
    inks: Res<Inks>,
    mut all: Query<(&Buoy, &mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let c = shown(&round, &game, &screen);
    let chosen = game.as_ref().and_then(|g| g.bout.boat);
    for (b, mut place, mut vis, mut ink) in &mut all {
        let Some((c, boat)) = c.and_then(|c| Some((c, c.fleet.get(b.0).copied().filter(|f| f.sunk.is_none())?))) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Inherited);
        let (at, hull) = (c.boat(boat).0, c.grade.hull() as f32);
        // Over the waves.
        *place = Transform::from_xyz(at.x as f32, 0.2, at.y as f32).with_scale(Vec3::new(hull, 1.0, hull));
        ink.set_if_neq(MeshMaterial3d(if chosen == Some(boat.number) { inks.chosen.clone() } else { inks.plain.clone() }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fairwhirl_content::course::the_range;
    use fairwhirl_core::games::Grade;

    /// Where the paint lies, from above.
    fn painted(what: Paint) -> Vec<DVec2> {
        let map = HoleMap::new(&the_range().holes[0], 3, 0);
        let start = std::time::Instant::now();
        let s = draw(&map, what, DVec2::ZERO);
        println!("{what:?}: {} corners, {:?}", s.places().len(), start.elapsed());
        assert!(s.places().iter().all(|p| p[1] >= map.height(p[0] as f64, p[2] as f64) as f32), "under the grass");
        s.places().iter().map(|p| DVec2::new(p[0] as f64, p[2] as f64)).collect()
    }

    #[test]
    fn what_is_painted_is_what_counts() {
        for grade in Grade::ALL {
            let r = Rings::at(grade.rings().1, 0.05, grade);
            let far = painted(Paint::Rings(r)).iter().map(|p| p.distance(r.mid)).fold(0.0, f64::max);
            assert!((far - r.radii[2]).abs() < 0.01, "{grade:?}: painted to {far}, worth points to {}", r.radii[2]);
            let one = Ring::at(grade.rings().1);
            let far = painted(Paint::Ring(one)).iter().map(|p| p.distance(one.mid)).fold(0.0, f64::max);
            assert!((far - one.radius).abs() < 0.01, "{grade:?}: painted to {far}, good to {}", one.radius);
            let l = Lane::new(grade.lane());
            let all = painted(Paint::Lane(l));
            let wide = all.iter().map(|p| p.x.abs()).fold(0.0, f64::max);
            assert!((wide - l.wide / 2.0).abs() < 0.01, "{grade:?}: painted to {wide}");
            // On the paint is on the fairway, and one step beside it is not.
            assert!(all.iter().all(|p| l.holds(*p * DVec2::new(0.999, 1.001))));
            assert!(!l.holds(DVec2::new(l.wide / 2.0 + 0.5, -200.0)));
        }
    }
}
