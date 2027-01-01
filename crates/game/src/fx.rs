// SPDX-License-Identifier: Apache-2.0
//! The ball, flag, tracer, marks on the ground and flying bits.

use crate::{
    app::{Book, Hud, Profile, Round, Screen, Stage, Struck},
    camera::Eye,
    director,
    play::{Game, Moment},
    targets::flag_is_played,
    world::{
        Loaded,
        kit::{Kit, pieces},
        sites::Yard,
        water::MAIN_ONLY,
    },
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::{NoFrustumCulling, RenderLayers},
    gltf::{Gltf, GltfMesh, GltfNode},
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use fairwhirl_content::HoleMap;
use fairwhirl_core::{BallEvent, Club, Ground, Rng, Surface, games::Sport, house, round::Putting, swing::LONG_PUTT};
use glam::DVec2;

pub struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bits>()
            .init_resource::<Cloth>()
            .add_systems(Startup, setup)
            .add_systems(Update, cloth)
            .add_systems(Update, (furnish, moved, burst).chain().run_if(in_state(Screen::Play)))
            .add_systems(PostUpdate, (ball, trace, field, marks, best_line, given, bits).before(TransformSystems::Propagate))
            .add_systems(PostUpdate, flag.after(director::direct).before(TransformSystems::Propagate));
    }
}

#[derive(Component)]
struct BallModel;
#[derive(Component)]
struct Peg;
#[derive(Component)]
struct Tracer;
/// What lies on the range from the balls before.
#[derive(Component)]
struct Field;
#[derive(Component)]
struct Marks;
/// The line across the fairway at the longest drive.
#[derive(Component)]
struct BestLine;
/// Round the hole, as wide as a putt is given.
#[derive(Component)]
struct Given;
#[derive(Component)]
struct Cloud;
#[derive(Component)]
struct Flag;

pub fn empty() -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.5f32; 2]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; 3])
        .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
}

#[derive(Default)]
pub struct Strip {
    pos: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    colour: Vec<[f32; 4]>,
    index: Vec<u32>,
}

impl Strip {
    pub fn quad(&mut self, p: [Vec3; 4], uv: [[f32; 2]; 4], c: [f32; 4]) {
        self.shaded(p, uv, [c; 4]);
    }
    /// With a colour for each corner.
    pub fn shaded(&mut self, p: [Vec3; 4], uv: [[f32; 2]; 4], c: [[f32; 4]; 4]) {
        let i = self.pos.len() as u32;
        self.pos.extend(p.map(|v| v.to_array()));
        self.uv.extend(uv);
        self.colour.extend(c);
        self.index.extend([i, i + 1, i + 2, i + 2, i + 1, i + 3]);
    }
    #[cfg(test)]
    pub fn places(&self) -> &[[f32; 3]] {
        &self.pos
    }
    pub fn fill(self, mesh: &mut Mesh) {
        if self.pos.is_empty() {
            *mesh = empty();
            return;
        }
        let n = self.pos.len();
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n]);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colour);
        mesh.insert_indices(Indices::U32(self.index));
    }
}

/// A soft round dot.
fn dot(edge: f32) -> Image {
    const N: usize = 64;
    let data = (0..N * N)
        .flat_map(|i| {
            let (x, y) = ((i % N) as f32 + 0.5 - 32.0, (i / N) as f32 + 0.5 - 32.0);
            let d = (x * x + y * y).sqrt() / 31.0;
            let a = 1.0 - ((d - edge) / (1.0 - edge)).clamp(0.0, 1.0);
            [255, 255, 255, (a * a * (3.0 - 2.0 * a) * 255.0) as u8]
        })
        .collect();
    let size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

/// Everything that is made at the start and hidden until it is needed.
#[derive(Component)]
pub struct Ours;

/// Paint that shines through a little, in the colours of its shape times this one.
pub fn painted(ink: Color) -> StandardMaterial {
    glow(ink, None, 45.0)
}

pub fn glow(base_color: Color, tex: Option<Handle<Image>>, bias: f32) -> StandardMaterial {
    StandardMaterial {
        base_color,
        base_color_texture: tex,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        depth_bias: bias,
        fog_enabled: false,
        ..default()
    }
}

/// Without a shadow, and not in the water's mirror.
pub fn flat() -> impl Bundle {
    (Ours, NotShadowCaster, NotShadowReceiver, NoFrustumCulling, RenderLayers::layer(MAIN_ONLY), Visibility::Hidden)
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let soft = images.add(dot(0.35));
    let glow = |tex, bias| glow(Color::WHITE, tex, bias);
    commands.spawn((Tracer, Mesh3d(meshes.add(empty())), MeshMaterial3d(mats.add(glow(None, 0.0))), flat()));
    let of = glow(Some(soft.clone()), 40.0);
    commands.spawn((Field, Mesh3d(meshes.add(empty())), MeshMaterial3d(mats.add(of)), flat()));
    commands.spawn((Marks, Mesh3d(meshes.add(empty())), MeshMaterial3d(mats.add(glow(None, 60.0))), flat()));
    commands.spawn((BestLine, Mesh3d(meshes.add(empty())), MeshMaterial3d(mats.add(glow(None, 50.0))), flat()));
    commands.spawn((Given, Mesh3d(meshes.add(empty())), MeshMaterial3d(mats.add(glow(None, 45.0))), flat()));
    commands.spawn((Cloud, Mesh3d(meshes.add(empty())), MeshMaterial3d(mats.add(glow(Some(soft), 0.0))), flat()));
}

/// Metres to each side of the ball, and ahead of it: a ball may lie two clubs behind them.
pub const MARKERS: DVec2 = DVec2::new(2.5, 2.2);

/// The two markers of a tee, square to the way the player faces.
pub fn tee_markers(map: &HoleMap, tee: usize) -> [DVec2; 2] {
    let at = map.land.tees()[tee].at;
    let ahead = (map.first_look(tee) - at).normalize_or(DVec2::NEG_Y);
    [-1.0, 1.0].map(|k| at + ahead.perp() * MARKERS.x * k + ahead * MARKERS.y)
}

/// What belongs to a hole in the green, by where it always is, and how far below the grass.
#[derive(Component)]
struct Stands(Vec3, f32);

/// Somebody has moved a flag to practise: it goes there with its hole, and home again when another one is played at.
fn moved(
    game: Option<Res<Game>>,
    round: Option<Res<Round>>,
    loaded: Option<Res<Loaded>>,
    mut q: Query<(&Stands, &mut Transform)>,
    mut grounds: ResMut<Assets<crate::world::land::GroundMaterial>>,
    mut was: Local<Option<(Entity, Vec2)>>,
) {
    let Some(l) = loaded else { return };
    let pin =
        game.zip(round).filter(|(g, r)| g.stage != Stage::Loading && flag_is_played(g, r)).map_or(l.map.pin, |(g, _)| g.map.pin);
    let now = Some((l.root, pin.as_vec2()));
    if *was == now || q.is_empty() {
        return;
    }
    *was = now;
    let at = Vec3::new(pin.x as f32, l.map.height(pin.x, pin.y) as f32, pin.y as f32);
    let far = |s: &Stands| s.0.xz().distance(at.xz());
    let nearest = q.iter().map(|x| far(x.0)).fold(f32::MAX, f32::min);
    for (s, mut t) in &mut q {
        let to = if far(s) <= nearest { at } else { s.0 };
        t.translation = to - Vec3::Y * s.1;
    }
    if let Some(mut m) = grounds.get_mut(&l.fields.ground) {
        m.extension.look.cup = pin.as_vec2();
    }
}

/// Puts the flag, tee markers and ball on a new hole.
fn furnish(
    mut commands: Commands,
    loaded: Option<Res<Loaded>>,
    yard: Option<Res<Yard>>,
    mut done: Local<Option<Entity>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    ours: Query<&MeshMaterial3d<StandardMaterial>, With<Ours>>,
) {
    let (Some(l), Some(yard)) = (loaded, yard) else { return };
    if *done == Some(l.root) {
        return;
    }
    *done = Some(l.root);
    // A piece of each without any size, each with its own shape for the trial, so that their shaders are ready before the first swing.
    let mut none = Strip::default();
    none.quad([Vec3::ZERO; 4], [[0.0; 2]; 4], [0.0; 4]);
    let mut nothing = empty();
    none.fill(&mut nothing);
    for m in &ours {
        let still = (NotShadowCaster, NotShadowReceiver, RenderLayers::layer(MAIN_ONLY));
        commands.spawn((
            Mesh3d(meshes.add(nothing.clone())),
            m.clone(),
            still,
            Transform::from_xyz(0.0, -400.0, 0.0),
            ChildOf(l.root),
        ));
    }
    let at = |x: f64, z: f64| Vec3::new(x as f32, l.map.height(x, z) as f32, z as f32);
    let pin = at(l.map.pin.x, l.map.pin.y);
    let wind = l.order.wind;
    // The flag flies the way the wind blows.
    let turn = (-wind.y).atan2(wind.x);
    // The range has some more to aim at.
    let pins: Vec<_> = l.map.flags().iter().map(|p| at(p.x, p.z)).chain([pin]).collect();
    for pin in &pins {
        let place = Transform::from_translation(*pin).with_rotation(Quat::from_rotation_y(turn));
        if let Some(e) = yard.put(&mut commands, l.root, "flagstick", place) {
            commands.entity(e).try_insert((Flag, Stands(*pin, 0.0)));
        }
    }
    // The cup: a dark sleeve with a white rim.
    let dark = mats.add(StandardMaterial {
        base_color: Color::srgb(0.03, 0.05, 0.03),
        cull_mode: None,
        perceptual_roughness: 1.0,
        ..default()
    });
    let white = mats.add(StandardMaterial { base_color: Color::srgb(0.9, 0.9, 0.88), cull_mode: None, ..default() });
    let sleeve = meshes.add(Cylinder::new(0.0545, 0.16).mesh().without_caps());
    let hole = meshes.add(Circle::new(0.056));
    for pin in pins {
        commands.spawn((
            Mesh3d(sleeve.clone()),
            MeshMaterial3d(white.clone()),
            Transform::from_translation(pin - Vec3::Y * 0.105),
            Stands(pin, 0.105),
            ChildOf(l.root),
        ));
        commands.spawn((
            Mesh3d(hole.clone()),
            MeshMaterial3d(dark.clone()),
            Transform::from_translation(pin - Vec3::Y * 0.13).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            Stands(pin, 0.13),
            ChildOf(l.root),
        ));
    }
    let mut seen: Vec<DVec2> = Vec::new();
    for (i, t) in l.map.land.tees().iter().enumerate().take(3) {
        if seen.contains(&t.at) {
            continue;
        }
        seen.push(t.at);
        for p in tee_markers(&l.map, i) {
            yard.put(&mut commands, l.root, "tee_marker", Transform::from_translation(at(p.x, p.y)));
        }
    }
    let ball = commands.spawn((BallModel, Transform::default(), Visibility::default(), ChildOf(l.root))).id();
    // Light from the sky and the grass on the side without sun, so the ball is white against the light too.
    for (_, m, _) in yard.parts("ball").into_iter().flatten() {
        if let Some(mut m) = mats.get_mut(m) {
            m.emissive = LinearRgba::rgb(0.52, 0.55, 0.51);
            m.emissive_texture = m.base_color_texture.clone();
        }
    }
    // The model has its origin in the middle, like the sphere that stands in for it.
    if yard.put(&mut commands, ball, "ball", Transform::default()).is_none() {
        commands.spawn((Mesh3d(meshes.add(Sphere::new(BALL))), MeshMaterial3d(mats.add(Color::WHITE)), ChildOf(ball)));
    }
    if let Some(e) = yard.put(&mut commands, l.root, "tee", Transform::from_translation(at(0.0, 0.0))) {
        commands.entity(e).try_insert(Peg);
    }
}

fn ball(
    game: Option<Res<Game>>,
    round: Option<Res<crate::app::Round>>,
    mut ball: Query<(&mut Transform, &mut Visibility), (With<BallModel>, Without<Peg>)>,
    mut peg: Query<(&mut Transform, &mut Visibility), (With<Peg>, Without<BallModel>)>,
    mut spin: Local<f32>,
    time: Res<Time>,
    screen: Res<State<Screen>>,
) {
    // Nothing lies about in the menus.
    if *screen.get() != Screen::Play {
        ball.iter_mut().for_each(|(_, mut v)| *v = Visibility::Hidden);
        peg.iter_mut().for_each(|(_, mut v)| *v = Visibility::Hidden);
        return;
    }
    let (Some(g), Some(round)) = (game, round) else { return };
    let on_tee = g.play(round.turn).lie == Surface::Tee && g.play(round.turn).strokes == 0;
    let lift = crate::play::tee_lift(g.club) as f32;
    for (mut t, mut v) in &mut ball {
        let mut p = g.ball(round.turn);
        if g.live.is_none() && on_tee {
            p.y += lift;
        }
        if g.stage == Stage::Replay
            && let Some(tape) = &g.tape
        {
            p = director::at_time(&tape.live, g.clock - 0.8);
        }
        if let Some(l) = &g.live {
            // A real ball turns too fast to be seen. This one never flickers.
            let v = l.sim.ball.vel.length() as f32;
            *spin += (v / BALL * 0.25).min(SPIN) * time.delta_secs();
            let side = Vec3::new(l.heading.cos() as f32, 0.0, l.heading.sin() as f32);
            t.rotation = Quat::from_axis_angle(-side, *spin % std::f32::consts::TAU);
        } else {
            t.rotation = Quat::IDENTITY;
        }
        *t = resting(p, t.rotation);
        let sunk = g.live.as_ref().is_some_and(|l| {
            matches!(l.sim.ball.phase, fairwhirl_core::Phase::Holed | fairwhirl_core::Phase::Water) && g.stage != Stage::Replay
        });
        *v = if sunk { Visibility::Hidden } else { Visibility::Inherited };
    }
    for (mut t, mut v) in &mut peg {
        let struck = g.play(round.turn).strokes > 0 || g.live.is_some();
        *v = if struck || !on_tee { Visibility::Hidden } else { Visibility::Inherited };
        // Under the ball, wherever that is played from.
        t.translation = g.play(round.turn).ball.as_vec3() + Vec3::Y * (lift - TEE_TOP);
    }
}

/// Radius of the ball, and the most it seems to turn in a second.
pub const BALL: f32 = 0.02135;
const SPIN: f32 = 16.0;

/// A ball that touches the ground at `p` and turns about its middle. It has its real size at every distance.
fn resting(p: Vec3, turn: Quat) -> Transform {
    Transform { translation: p + Vec3::Y * BALL, rotation: turn, scale: Vec3::ONE }
}

/// Half the width of the tracer `far` metres from the eye: thinner than the ball close by, a fine line far away.
fn ribbon(far: f32) -> f32 {
    (far * 0.0009).max(BALL * 0.6)
}

/// Height of the cup of the tee model above its origin.
const TEE_TOP: f32 = 0.038;

/// A bright ribbon behind the ball.
fn trace(
    game: Option<Res<Game>>,
    eye: Query<&Transform, With<Eye>>,
    mut q: Query<(&Mesh3d, &mut Visibility), With<Tracer>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Ok((mesh, mut vis)) = q.single_mut() else { return };
    let show = game.as_ref().and_then(|g| {
        let replay = g.stage == Stage::Replay;
        let l = if replay { g.tape.as_ref().map(|t| &t.live) } else { g.live.as_ref() }?;
        (l.club != Club::Putter && matches!(g.stage, Stage::Flight | Stage::Rest | Stage::Replay))
            .then_some((l, replay, g.clock, g.stage))
    });
    let (Some((l, replay, clock, stage)), Ok(eye)) = (show, eye.single()) else {
        *vis = Visibility::Hidden;
        return;
    };
    *vis = Visibility::Visible;
    // It ends where the ball lands and fades, so bounces and the resting ball stay clean.
    let (now, land) = (if replay { clock - 0.8 } else { l.sim.time as f32 }, l.land_time as f32);
    let until = l.times.partition_point(|t| *t <= now.min(land));
    let mut pts: Vec<Vec3> = l.path[..until].to_vec();
    pts.push(if now > land {
        l.land.as_vec3()
    } else if replay {
        director::at_time(l, now)
    } else {
        l.pos()
    });
    let rest = if stage == Stage::Rest { clock } else { 0.0 };
    let fade = (1.0 - (now - land).max(0.0) * 0.7 - rest * 0.8).clamp(0.0, 1.0);
    let n = pts.len();
    let mut s = Strip::default();
    if n > 2 && fade > 0.0 {
        for (i, p) in pts.iter().enumerate() {
            let dir = (pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)]).normalize_or(Vec3::Z);
            let to = eye.translation - *p;
            let far = to.length();
            let side = dir.cross(to).normalize_or(Vec3::X) * ribbon(far);
            let head = i as f32 / (n - 1) as f32;
            let a = (0.12 + 0.88 * head.powf(1.6)) * fade * ((far - 1.5) / 3.0).clamp(0.0, 1.0);
            let c = Vec3::new(1.0, 0.42, 0.10).lerp(Vec3::new(1.0, 0.95, 0.75), head.powi(6)) * 1.8;
            let k = s.pos.len() as u32;
            s.pos.extend([(*p + side + Vec3::Y * BALL).to_array(), (*p - side + Vec3::Y * BALL).to_array()]);
            s.uv.extend([[0.5, 0.5]; 2]);
            s.colour.extend([[c.x, c.y, c.z, a]; 2]);
            if i > 0 {
                s.index.extend([k - 2, k - 1, k, k, k - 1, k + 1]);
            }
        }
    }
    if let Some(mut m) = meshes.get_mut(&mesh.0) {
        s.fill(&mut m);
    }
}

/// So many balls have a trail in the air, and so many a dot where they came down. The list and the averages know them all.
const TRAILS: usize = 10;
const DOTS: usize = 200;
/// Points of the ellipse.
const RING: usize = 48;

/// What was drawn last on the range, and from where.
struct Lying {
    eye: Vec3,
    key: [usize; 5],
    /// Middle of each ellipse, its longer half axis and its edge, on the ground.
    rings: Vec<(Club, Vec3, f32, Vec<Vec3>)>,
}

/// On the range the balls before stay in sight: how the last ones flew, where all came down, and around those of one club
/// an ellipse. All of it in one mesh, made anew only when a ball or a club changes or the camera has moved.
fn field(
    game: Option<Res<Game>>,
    round: Option<Res<crate::app::Round>>,
    eye: Query<&Transform, With<Eye>>,
    mut q: Query<(&Mesh3d, &mut Visibility), With<Field>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<Option<Lying>>,
) {
    let Ok((mesh, mut vis)) = q.single_mut() else { return };
    let show = game.zip(round).filter(|(g, r)| {
        let on = matches!(g.stage, Stage::Aim | Stage::Swing | Stage::Flight | Stage::Rest);
        // A ball at a ring or a boat says nothing about the next one.
        let on = on && !r.contest.as_ref().is_some_and(|c| !matches!(c.sport, Sport::Pin | Sport::Drive));
        on && r.plan.mode == crate::app::Mode::Range && r.balls().any(|s| s.hole == r.hole)
    });
    let (Some((g, r)), Ok(eye)) = (show, eye.single()) else {
        vis.set_if_neq(Visibility::Hidden);
        *made = None;
        return;
    };
    vis.set_if_neq(Visibility::Visible);
    let eye = eye.translation;
    let club = if r.struck(g.club).next().is_some() { g.club } else { r.balls().last().map_or(g.club, |s| s.shot.club) };
    // A ball filed under another club or taken out changes the sum.
    let sum = |(i, s): (usize, &Struck)| (i + 1) * if s.out { 0 } else { s.shot.club as usize + 1 };
    let clubs = r.shots.iter().enumerate().map(sum).fold(0usize, usize::wrapping_add);
    // From above one sees all clubs at once.
    let above = g.view == 1 && matches!(g.stage, Stage::Aim | Stage::Swing) && r.contest.is_none();
    let key = [r.hole, r.shots.len(), clubs, club as usize, above as usize];
    if made.as_ref().is_some_and(|m| m.key == key && m.eye.distance(eye) < 0.1) {
        return;
    }
    // The ground is asked only when there is a new ball, not whenever the camera moves.
    let rings = match made.take() {
        Some(m) if m.key == key => m.rings,
        _ => {
            let on = |p: DVec2| Vec3::new(p.x as f32, g.map.height(p.x, p.y).max(0.0) as f32, p.y as f32);
            let these = Club::ALL.into_iter().filter(|c| r.contest.is_none() && (above || *c == club));
            these
                .filter_map(|c| {
                    let e = r.pattern(c).ellipse?;
                    let edge = (0..RING).map(|i| on(e.edge(i as f64 / RING as f64))).collect();
                    Some((c, on(e.mid), e.long.length().max(1.0) as f32, edge))
                })
                .collect()
        }
    };
    let Some(mut m) = meshes.get_mut(&mesh.0) else { return };
    let mut s = Strip::default();
    let here = || r.balls().rev().filter(|s| s.hole == r.hole && !s.path.is_empty());
    let ink = |c: Club, a: f32| {
        let c = crate::app::club_ink(c).to_linear();
        [c.red, c.green, c.blue, a]
    };
    // Nothing of it close before the eyes.
    let near = |p: Vec3| ((eye.distance(p) - 4.0) / 10.0).clamp(0.0, 1.0);
    for (of, mid, long, edge) in &rings {
        // From the tee a ring on the ground is only a line: its low, clear edge shows how wide it is, and from above one sees
        // the ring itself.
        let high = (eye.distance(*mid) * 0.006).clamp(0.15, 1.6);
        let band = if above { eye.distance(*mid) * 0.004 } else { high * 0.5 };
        let band = (band / long).min(0.3);
        for i in 0..RING {
            let (a, b) = (edge[i], edge[(i + 1) % RING]);
            let shown = near(a);
            let at = |p: Vec3, inwards: f32, up: f32| p.lerp(*mid, inwards) + Vec3::Y * up;
            let ring = [at(a, band, 0.1), at(a, 0.0, 0.1), at(b, band, 0.1), at(b, 0.0, 0.1)];
            s.quad(ring, [[0.5, 0.5]; 4], ink(*of, 0.75 * shown));
            let wall = [at(a, 0.0, 0.1), at(a, 0.0, high), at(b, 0.0, 0.1), at(b, 0.0, high)];
            s.quad(wall, [[0.5, 0.5]; 4], ink(*of, 0.30 * shown));
        }
    }
    *made = Some(Lying { eye, key, rings });
    for b in here().take(DOTS) {
        let Some(p) = b.land() else { continue };
        let (to, far) = ((eye - p).normalize_or(Vec3::Y), eye.distance(p));
        let k = (far * 0.0032).clamp(0.10, 2.4) * if b.shot.club == club { 1.25 } else { 1.0 };
        let x = to.cross(Vec3::Y).normalize_or(Vec3::X) * k;
        let y = x.cross(to).normalize_or(Vec3::Y) * k;
        let c = p + Vec3::Y * (k + 0.05);
        let a = if b.shot.club == club { 1.0 } else { 0.6 } * near(p);
        s.quad(
            [c - x - y, c + x - y, c - x + y, c + x + y],
            [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
            ink(b.shot.club, a),
        );
    }
    for (i, b) in here().take(TRAILS).enumerate() {
        let bright = 0.75 * (1.0 - i as f32 / TRAILS as f32).powf(1.3) + 0.06;
        let n = b.path.len();
        for (j, p) in b.path.iter().enumerate() {
            let dir = (b.path[(j + 1).min(n - 1)] - b.path[j.saturating_sub(1)]).normalize_or(Vec3::Z);
            let to = eye - *p;
            let side = dir.cross(to).normalize_or(Vec3::X) * ribbon(to.length());
            let k = s.pos.len() as u32;
            s.pos.extend([(*p + side).to_array(), (*p - side).to_array()]);
            s.uv.extend([[0.5, 0.5]; 2]);
            // Where it comes down is what counts, and on the way up it would stand before the line.
            let come = (j as f32 / (n - 1) as f32).powf(1.6);
            s.colour.extend([ink(b.shot.club, bright * come * near(*p)); 2]);
            if j > 0 {
                s.index.extend([k - 2, k - 1, k, k, k - 1, k + 1]);
            }
        }
    }
    s.fill(&mut m);
}

/// Dashes across the fairway where this player's longest drive on the hole stopped.
/// They light up as the ball goes past.
fn best_line(
    game: Option<Res<Game>>,
    hud: Option<Res<Hud>>,
    round: Option<Res<Round>>,
    eye: Query<&Transform, With<Eye>>,
    mut q: Query<(&Mesh3d, &mut Visibility), With<BestLine>>,
    mut meshes: ResMut<Assets<Mesh>>,
    time: Res<Time>,
) {
    let Ok((mesh, mut vis)) = q.single_mut() else { return };
    let turn = round.map_or(0, |r| r.turn);
    let eye = eye.single().map_or(Vec3::MAX, |t| t.translation);
    let show = game.zip(hud).and_then(|(g, h)| {
        let on = matches!(g.stage, Stage::Aim | Stage::Swing | Stage::Flight | Stage::Rest);
        h.best_line.filter(|_| on && !h.alone).map(|b| (g, b.1, b.2))
    });
    let Some((g, d, run)) = show else {
        *vis = Visibility::Hidden;
        return;
    };
    *vis = Visibility::Visible;
    let past = run.is_some_and(|r| r > d);
    let glow = if past { 1.5 + 0.7 * (time.elapsed_secs() * 9.0).sin() } else { 1.0 };
    let c = if past { [1.3 * glow, 1.05 * glow, 0.2 * glow, 1.0] } else { [1.0, 0.92, 0.55, 0.85] };
    // Around the tee of whoever plays.
    let tee = g.play(turn).facts.tee.xz();
    let axis = g.map.land.axis();
    let mid = axis.at(axis.near(tee).along + d) - tee;
    let mid = mid.x.atan2(-mid.y);
    let gap = 2.4 / d.max(20.0);
    let mut s = Strip::default();
    let on = |a: f64, r: f64| {
        let (x, z) = (tee.x + a.sin() * r, tee.y - a.cos() * r);
        Vec3::new(x as f32, g.map.height(x, z).max(0.0) as f32 + 0.09, z as f32)
    };
    for i in -26..=26 {
        let a = mid + i as f64 * gap;
        // Only on mown grass.
        if !matches!(
            g.map.surface(tee.x + a.sin() * d, tee.y - a.cos() * d),
            Surface::Fairway | Surface::FirstCut | Surface::Green | Surface::Fringe
        ) {
            continue;
        }
        // The ball lies in a gap, not under a dash.
        if on(a, d).distance(g.ball(turn)) < 1.3 {
            continue;
        }
        // Close to the camera one would look like a sheet of paper.
        let seen = ((on(a, d).distance(eye) - 9.0) / 7.0).clamp(0.0, 1.0);
        if seen == 0.0 {
            continue;
        }
        let c = [c[0], c[1], c[2], c[3] * seen];
        let (w, long) = (gap * 0.32, if past { 0.8 } else { 0.55 });
        s.quad([on(a - w, d - long), on(a + w, d - long), on(a - w, d + long), on(a + w, d + long)], [[0.5, 0.5]; 4], c);
    }
    if let Some(mut m) = meshes.get_mut(&mesh.0) {
        s.fill(&mut m);
    }
}

/// The ring inside which a putt is given. It lies there for the whole hole and is only made anew for another one.
fn given(
    game: Option<Res<Game>>,
    round: Option<Res<crate::app::Round>>,
    mut q: Query<(&Mesh3d, &mut Visibility), With<Given>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<Option<(glam::DVec2, f64, house::Circle)>>,
) {
    let Ok((mesh, mut vis)) = q.single_mut() else { return };
    let show = game.zip(round).and_then(|(g, r)| {
        let far = match r.rule().putting {
            Putting::Gimme(d) if g.stage != Stage::Loading => d,
            _ => return None,
        };
        let ink = match r.plan.house.circle {
            house::Circle::Off => return None,
            house::Circle::White => [1.0, 1.0, 1.0, 0.85],
            house::Circle::Yellow => [1.0, 0.80, 0.12, 0.9],
            house::Circle::Blue => [0.16, 0.52, 1.0, 0.95],
        };
        Some((g, (r.plan.house.circle, far), ink))
    });
    let Some((g, (circle, far), ink)) = show else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    vis.set_if_neq(Visibility::Visible);
    let (pin, key) = (g.map.pin, (g.map.pin, far, circle));
    if *made == Some(key) {
        return;
    }
    let Some(mut m) = meshes.get_mut(&mesh.0) else { return };
    *made = Some(key);
    let mut s = Strip::default();
    let n = (far * 24.0).clamp(40.0, 144.0) as usize;
    let on = |i: usize, r: f64| {
        let a = (i % n) as f64 / n as f64 * std::f64::consts::TAU;
        let (x, z) = (pin.x + a.cos() * r, pin.y + a.sin() * r);
        Vec3::new(x as f32, g.map.height(x, z) as f32 + 0.014, z as f32)
    };
    for i in 0..n {
        s.quad([on(i, far - 0.03), on(i, far + 0.03), on(i + 1, far - 0.03), on(i + 1, far + 0.03)], [[0.5, 0.5]; 4], ink);
    }
    s.fill(&mut m);
}

/// The landing ring, and the line of a putt.
fn marks(
    game: Option<Res<Game>>,
    round: Option<Res<crate::app::Round>>,
    hud: Option<Res<Hud>>,
    mut q: Query<(&Mesh3d, &mut Visibility), With<Marks>>,
    mut meshes: ResMut<Assets<Mesh>>,
    time: Res<Time>,
    mut grounds: ResMut<Assets<crate::world::land::GroundMaterial>>,
    loaded: Option<Res<Loaded>>,
    mut grid: Local<f32>,
) {
    let Ok((mesh, mut vis)) = q.single_mut() else { return };
    let (Some(g), Some(round), Some(hud)) = (game, round, hud) else {
        *vis = Visibility::Hidden;
        return;
    };
    let aiming = matches!(g.stage, Stage::Aim | Stage::Swing);
    let want = if hud.grid && aiming { 1.0 } else { 0.0 };
    let was = *grid;
    *grid += (want - *grid) * (time.delta_secs() * 6.0).min(1.0);
    if (*grid - was).abs() > 0.0005
        && let Some(l) = &loaded
        && let Some(mut m) = grounds.get_mut(&l.fields.ground)
    {
        m.extension.look.grid = *grid;
    }
    let lies = round.bare()
        && g.stage == Stage::Rest
        && g.live.as_ref().is_some_and(|l| l.sim.ball.phase == fairwhirl_core::Phase::Resting);
    // Nobody hits a ball while the putts are counted.
    if !aiming && !lies || hud.count.is_some() {
        *vis = Visibility::Hidden;
        return;
    }
    *vis = Visibility::Visible;
    let on = |x: f32, z: f32, up: f32| Vec3::new(x, g.map.height(x as f64, z as f64).max(0.0) as f32 + up, z);
    // Sand is drawn a little higher than it is, and nothing pale shows on it: there marks lie higher, on a dark rim.
    let sand = |p: Vec3| g.map.surface(p.x as f64, p.z as f64) == Surface::Sand;
    let mut s = Strip::default();
    let ball = g.play(round.turn).ball.as_vec3();
    let f = g.aim_dir();
    let r = Vec3::new(-f.z, 0.0, f.x);
    if lies {
        // Round a ball that has stopped, to be found from the other end of the room.
        let c = g.live.as_ref().map_or(ball, |l| l.pos());
        let grown = 1.0 - (1.0 - (g.clock / 0.35).min(1.0)).powi(3);
        const N: usize = 48;
        let deep = sand(c);
        let up = if deep { 0.07 } else { 0.025 };
        let gold = if deep { [1.0, 0.52, 0.08, 0.95 * grown] } else { [1.0, 0.92, 0.55, 0.95 * grown] };
        // All of the rim first, then the ring on it.
        for (r0, r1, up, ink) in [(0.285, 0.365, up, [0.02, 0.07, 0.12, 0.6 * grown]), (0.30, 0.35, up + 0.004, gold)] {
            for i in 0..N {
                let at = |i: usize| (i % N) as f32 / N as f32 * std::f32::consts::TAU;
                let q = |a: f32, k: f32| on(c.x + a.cos() * k * grown, c.z + a.sin() * k * grown, up);
                let (a, b) = (at(i), at(i + 1));
                s.quad([q(a, r0), q(a, r1), q(b, r0), q(b, r1)], [[0.5, 0.5]; 4], ink);
            }
        }
    } else if g.club == Club::Putter {
        // Beads along the aim. Their reach follows the pull.
        let p = if hud.pull > 0.02 { hud.pull } else { hud.guide } as f32;
        // Without help only the first of it, for the direction.
        let long = if hud.alone { 1.0 } else { (p * p * LONG_PUTT as f32).min(40.0) };
        let gap = 0.28;
        let slide = (time.elapsed_secs() * 0.5).fract() * gap;
        let n = (long / gap) as usize;
        for i in 0..n.min(160) {
            let d = 0.18 + i as f32 * gap + slide;
            let c = ball + f * d;
            let w = 0.018;
            let a = 0.95 * (1.0 - (d / long.max(0.5)).powi(4)).max(0.0);
            let q = |u: f32, v: f32| {
                let p = c + r * u * w + f * v * w * 3.2;
                on(p.x, p.z, 0.012)
            };
            s.quad([q(-1.0, -1.0), q(1.0, -1.0), q(-1.0, 1.0), q(1.0, 1.0)], [[0.5, 0.5]; 4], [1.0, 0.97, 0.75, a]);
        }
        // The way it would roll, drawn from the ball on.
        if let Some((path, age)) = &g.preview {
            let shown = (age / 0.9).min(1.0) * path.len() as f32;
            let fade = ((crate::play::PREVIEW - age) / 0.8).clamp(0.0, 1.0);
            for (i, w) in path.windows(2).enumerate().take(shown as usize) {
                if i % 3 == 2 {
                    continue;
                }
                let side = (w[1] - w[0]).with_y(0.0).normalize_or(f).cross(Vec3::Y) * 0.022;
                let q = [w[0] - side, w[0] + side, w[1] - side, w[1] + side].map(|p| on(p.x, p.z, 0.016));
                s.quad(q, [[0.5, 0.5]; 4], [0.35, 1.0, 1.25, fade]);
            }
        }
    } else if round.bare() {
        // The ball lies below the picture. Its line begins at the lower edge, there it will come in: long dashes that end
        // before they reach the horizon.
        // On level ground the first two are below the picture, too, but not where a steep face begins at the ball.
        for i in -2..14 {
            let d = 1.6 + i as f32 * 0.75;
            let a = 0.9 * (1.0 - i.max(0) as f32 / 14.0).powf(1.4);
            // As wide on the screen as further away.
            let w = 0.012 + d * 0.0045;
            let deep = sand(ball + f * d) || sand(ball + f * (d + 0.45));
            // In pieces, so that it follows the face of a bunker.
            for k in 0..3 {
                let mut dash = |wide: f32, more: f32, up: f32, ink: [f32; 4]| {
                    let q = |u: f32, v: f32| {
                        let p = ball + r * u * wide + f * (d + v * 0.15 + if v == 0.0 { -more } else { more });
                        on(p.x, p.z, up)
                    };
                    let (v0, v1) = (k as f32, k as f32 + 1.0);
                    s.quad([q(-1.0, v0), q(1.0, v0), q(-1.0, v1), q(1.0, v1)], [[0.5, 0.5]; 4], ink);
                };
                if deep {
                    dash(w * 1.7, w * 0.35, 0.07, [0.02, 0.07, 0.12, a * 0.6]);
                }
                dash(w, 0.0, if deep { 0.076 } else { 0.02 }, [1.0, 0.97, 0.75, a]);
            }
        }
    }
    if let Some(reach) = g.reach.filter(|_| g.club != Club::Putter && !lies && !hud.alone) {
        let c = reach.land.as_vec3();
        let far = c.distance(ball);
        let size = (far * 0.017).clamp(0.6, 3.6) * (1.0 + 0.06 * (time.elapsed_secs() * 3.0).sin());
        let mut ring = |r0: f32, r1: f32, col: [f32; 4]| {
            const N: usize = 40;
            for i in 0..N {
                let (a, b) = (i as f32 / N as f32 * std::f32::consts::TAU, (i + 1) as f32 / N as f32 * std::f32::consts::TAU);
                let q = |a: f32, k: f32| on(c.x + a.cos() * k, c.z + a.sin() * k, 0.05 + far * 0.0006);
                s.quad([q(a, r0), q(a, r1), q(b, r0), q(b, r1)], [[0.5, 0.5]; 4], col);
            }
        };
        ring(size * 0.72, size, [1.0, 0.92, 0.55, 0.95]);
        ring(0.0, size * 0.16, [1.0, 0.92, 0.55, 0.95]);
        ring(size, size * 1.08, [0.02, 0.10, 0.12, 0.5]);
    }
    if let Some(mut m) = meshes.get_mut(&mesh.0) {
        s.fill(&mut m);
    }
}

/// The cloth of the flag, our own copy: a shape from a file must never be changed, `memory::forget` takes it apart.
#[derive(Resource, Default)]
struct Cloth {
    model: Option<AssetId<Gltf>>,
    /// The one in the file.
    from: Option<AssetId<Mesh>>,
    mesh: Handle<Mesh>,
    rest: Vec<Vec3>,
}

/// Copies the cloth in the frame in which the model arrives, while it is still whole.
fn cloth(
    kit: Option<Res<Kit>>,
    (gltfs, nodes, gmeshes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut cloth: ResMut<Cloth>,
) {
    let Some(h) = kit.as_ref().and_then(|k| k.models.get("props/flagstick")) else { return };
    if cloth.model == Some(h.id()) {
        return;
    }
    let Some(model) = gltfs.get(h) else { return };
    let all = pieces(model, &nodes, &gmeshes);
    let Some(p) = all.iter().find(|p| p.place.w_axis.y >= 1.0) else { return };
    let Some(whole) = meshes.get(&p.mesh).cloned() else { return };
    let Some(VertexAttributeValues::Float32x3(v)) = whole.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
    cloth.rest = v.iter().map(|p| Vec3::from(*p)).collect();
    (cloth.model, cloth.from) = (Some(h.id()), Some(p.mesh.id()));
    // Flags that stand already keep their handle.
    if cloth.mesh == Handle::default() {
        cloth.mesh = meshes.add(whole);
    } else {
        let _ = meshes.insert(&cloth.mesh, whole);
    }
}

/// Where a point of the flag is in the wind. `x` runs from the pole outwards.
/// The edge at the pole stays where it is, the rest hangs and flutters.
fn blown(p: Vec3, speed: f32, t: f32) -> Vec3 {
    let air = (speed / 6.0).clamp(0.0, 1.0).sqrt();
    let hang = 0.95 - 0.87 * air + 0.05 * (t * 0.9).sin();
    let (mut x, mut fall) = (0.0, 0.0);
    let n = 8;
    for i in 0..n {
        let k = ((i as f32 + 0.5) / n as f32 * p.x / 0.16).min(1.0);
        let a = hang * k * k * (3.0 - 2.0 * k);
        x += a.cos() * p.x / n as f32;
        fall += a.sin() * p.x / n as f32;
    }
    let far = (p.x / 0.52).clamp(0.0, 1.0);
    let wave =
        (far * 7.5 + p.y * 2.2 - t * (3.0 + speed * 1.5)).sin() + 0.35 * (far * 13.0 - p.y * 4.0 - t * (4.6 + speed * 2.1)).sin();
    Vec3::new(x, p.y - fall, p.z + wave * far * (0.045 - 0.015 * air))
}

fn flag(
    mut q: Query<(&mut Transform, &Children), With<Flag>>,
    mut parts: Query<(&mut Mesh3d, &MeshMaterial3d<StandardMaterial>), Without<Flag>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    cloth: Res<Cloth>,
    time: Res<Time>,
    eye: Query<&Transform, (With<Eye>, Without<Flag>)>,
    loaded: Option<Res<Loaded>>,
    (d, wow): (Res<director::Director>, Option<Res<crate::wow::Wow>>),
    (game, round, book, me): (Option<Res<Game>>, Option<Res<Round>>, Res<Book>, Res<Profile>),
) {
    let (Ok(eye), Some(l)) = (eye.single(), loaded) else { return };
    let taken = game.zip(round).is_some_and(|(g, r)| {
        let style = book.golfer(&r.players[r.turn].golfer).style;
        crate::people::act::wrestles(style, &g, &r, &d, me.settings.calm)
    });
    let t = time.elapsed_secs();
    let speed = l.order.wind.length() + wow.map_or(0.0, |w| w.gust());
    // All flags of the range are one cloth.
    let mut waved = false;
    for (mut root, kids) in &mut q {
        // The flag stays readable from the tee.
        let far = root.translation.distance(eye.translation);
        // Somebody has pulled it out when it would stand before a golfer's face.
        // After a real ball the camera may stop right beside it, with the cloth before its eyes.
        let there = !(taken || d.on_golfer() && far < 7.0 || d.after_ball() && far < 4.0 || d.after_putt() && far < 1.7);
        root.scale = Vec3::splat((far / 95.0).clamp(1.0, 2.6) * there as u32 as f32);
        for kid in kids {
            let Ok((mut mesh, mat)) = parts.get_mut(*kid) else { continue };
            let new = Some(mesh.id()) == cloth.from;
            if new {
                mesh.0 = cloth.mesh.clone();
                // Light comes through the cloth.
                if let Some(mut m) = mats.get_mut(&mat.0) {
                    m.diffuse_transmission = 0.55;
                }
            } else if mesh.0 != cloth.mesh {
                continue;
            }
            // The first time from anywhere: the moving cloth has a shader of its own.
            if (!there || far > 90.0 || waved) && !new {
                continue;
            }
            let Some(mut m) = meshes.get_mut(&cloth.mesh) else { continue };
            let (mut pos, mut up) = (vec![], vec![]);
            for p in &cloth.rest {
                let b = |x: f32, y: f32| blown(*p + Vec3::new(x, y, 0.0), speed, t);
                pos.push(b(0.0, 0.0).to_array());
                up.push((b(0.01, 0.0) - b(0.0, 0.0)).cross(b(0.0, 0.01) - b(0.0, 0.0)).normalize_or(Vec3::Z).to_array());
            }
            m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
            m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, up);
            waved = true;
        }
    }
}

#[derive(Clone, Copy)]
struct Bit {
    p: Vec3,
    v: Vec3,
    size: f32,
    grow: f32,
    colour: [f32; 4],
    age: f32,
    life: f32,
    fall: f32,
    drag: f32,
    /// Paper turns as it falls, this fast. Zero is a round dot.
    turn: f32,
}

#[derive(Resource)]
pub struct Bits {
    list: Vec<Bit>,
    rng: Rng,
}

impl Default for Bits {
    fn default() -> Self {
        Self { list: Vec::new(), rng: Rng::new(7) }
    }
}

impl Bits {
    fn r(&mut self, a: f32, b: f32) -> f32 {
        self.rng.range(a as f64, b as f64) as f32
    }
    /// A spray of bits up and along a direction.
    fn spray(&mut self, n: usize, at: Vec3, along: Vec3, speed: f32, colour: [f32; 4], size: f32, fall: f32) {
        for _ in 0..n {
            let v = along * self.r(0.3, 1.0) * speed
                + Vec3::new(self.r(-1.0, 1.0), self.r(0.2, 1.4), self.r(-1.0, 1.0)) * speed * 0.35;
            let shade = self.r(0.75, 1.15);
            let c = [colour[0] * shade, colour[1] * shade, colour[2] * shade, colour[3]];
            let (size, life) = (size * self.r(0.5, 1.5), self.r(0.35, 0.95));
            self.push(Bit { p: at, v, size, grow: 0.0, colour: c, age: 0.0, life, fall, drag: 0.8, turn: 0.0 });
        }
    }
    fn puff(&mut self, n: usize, at: Vec3, spread: f32, colour: [f32; 4], size: f32) {
        for _ in 0..n {
            let v = Vec3::new(self.r(-1.0, 1.0), self.r(0.1, 0.8), self.r(-1.0, 1.0)) * spread;
            let life = self.r(0.5, 1.1);
            self.push(Bit { p: at, v, size, grow: size * 2.4, colour, age: 0.0, life, fall: 0.0, drag: 3.0, turn: 0.0 });
        }
    }
    /// Paper shot into the air.
    pub fn confetti(&mut self, n: usize, at: Vec3, v: Vec3) {
        const INKS: [[f32; 3]; 5] =
            [[1.0, 0.30, 0.24], [1.0, 0.74, 0.12], [0.08, 0.66, 0.60], [0.16, 0.48, 1.0], [1.0, 0.98, 0.92]];
        for _ in 0..n {
            let c = INKS[self.rng.below(INKS.len())];
            let away = Vec3::new(self.r(-1.0, 1.0), self.r(-0.7, 1.0), self.r(-1.0, 1.0)) * 1.5;
            let (size, life, turn) = (self.r(0.026, 0.048), self.r(2.0, 3.4), self.r(5.0, 12.0));
            let colour = [c[0], c[1], c[2], 1.0];
            let v = v * self.r(0.7, 1.15) + away;
            self.push(Bit { p: at, v, size, grow: 0.0, colour, age: 0.0, life, fall: 5.0, drag: 1.1, turn });
        }
    }
    /// A burst high in front of the eye.
    pub fn firework(&mut self, ahead: Vec3, side: Vec3) {
        let at = ahead + side * self.r(-20.0, 20.0) + Vec3::Y * self.r(4.0, 13.0);
        let c = [[2.6, 0.7, 0.5], [2.6, 1.9, 0.5], [0.5, 2.0, 1.9], [0.8, 1.3, 2.8], [2.4, 0.9, 2.2]][self.rng.below(5)];
        for i in 0..110 {
            // Evenly over a ball.
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / 110.0;
            let a = i as f32 * 2.399_963;
            let k = (1.0 - y * y).sqrt();
            let v = Vec3::new(k * a.cos(), y, k * a.sin()) * self.r(10.5, 12.5);
            let life = self.r(1.1, 1.9);
            self.push(Bit {
                p: at,
                v,
                size: 0.24,
                grow: -0.05,
                colour: [c[0], c[1], c[2], 1.0],
                age: 0.0,
                life,
                fall: 3.4,
                drag: 1.5,
                turn: 0.0,
            });
        }
        self.push(Bit {
            p: at,
            v: Vec3::ZERO,
            size: 2.0,
            grow: 26.0,
            colour: [2.4, 2.2, 1.8, 0.8],
            age: 0.0,
            life: 0.22,
            fall: 0.0,
            drag: 0.0,
            turn: 0.0,
        });
    }
    fn push(&mut self, b: Bit) {
        if self.list.len() < 2400 {
            self.list.push(b);
        }
    }
}

fn burst(mut moments: MessageReader<Moment>, mut bits: ResMut<Bits>, game: Option<Res<Game>>, profile: Option<Res<Profile>>) {
    let Some(g) = game else { return };
    let calm = profile.is_some_and(|p| p.settings.calm);
    for m in moments.read() {
        match m {
            Moment::Strike { club, contact, lie, at, .. } if *club != Club::Putter => {
                let f = g.aim_dir();
                let up = (f + Vec3::Y * 0.7).normalize();
                match lie {
                    Surface::Sand | Surface::Beach | Surface::Waste => {
                        bits.spray(110, *at, up, 5.5, [0.86, 0.76, 0.56, 0.95], 0.035, 9.8);
                        bits.puff(10, *at + Vec3::Y * 0.1, 0.9, [0.90, 0.82, 0.64, 0.35], 0.14);
                    }
                    Surface::Tee if club.is_wood() => bits.spray(8, *at, up, 2.6, [0.20, 0.42, 0.08, 1.0], 0.012, 9.8),
                    _ => {
                        bits.spray(34, *at, up, 4.2, [0.16, 0.36, 0.06, 1.0], 0.017, 9.8);
                        bits.spray(10, *at, up, 3.2, [0.22, 0.13, 0.06, 1.0], 0.022, 9.8);
                    }
                }
                if contact.is_good() && !calm {
                    let bright = if *contact == fairwhirl_core::swing::Contact::Perfect { 1.0 } else { 0.5 };
                    bits.push(Bit {
                        p: *at + Vec3::Y * 0.16,
                        v: Vec3::ZERO,
                        size: 0.05,
                        grow: 1.0 * bright,
                        colour: [2.2, 1.9, 1.1, 0.8 * bright],
                        age: 0.0,
                        life: 0.16,
                        fall: 0.0,
                        drag: 0.0,
                        turn: 0.0,
                    });
                    bits.spray((22.0 * bright) as usize, *at + Vec3::Y * 0.05, f, 7.0, [2.4, 1.8, 0.7, 1.0], 0.012, 2.0);
                }
            }
            Moment::Ball { event, at } => match event {
                BallEvent::Bounce { surface, speed } if *speed > 1.5 => {
                    let k = (*speed as f32 / 12.0).min(1.4);
                    match surface {
                        Surface::Sand | Surface::Beach | Surface::Waste => {
                            bits.spray((50.0 * k) as usize, *at, Vec3::Y, 3.6 * k, [0.88, 0.78, 0.58, 1.0], 0.05, 9.8)
                        }
                        Surface::Rock | Surface::Path => bits.puff(5, *at, 0.8, [0.7, 0.66, 0.6, 0.4], 0.12),
                        _ => bits.spray((22.0 * k) as usize, *at, Vec3::Y, 2.6 * k, [0.18, 0.40, 0.07, 1.0], 0.026, 9.8),
                    }
                }
                BallEvent::Splash => {
                    bits.spray(130, *at, Vec3::Y, 7.5, [0.80, 0.93, 1.0, 0.85], 0.085, 9.8);
                    bits.puff(16, *at + Vec3::Y * 0.2, 1.8, [0.9, 0.97, 1.0, 0.35], 0.35);
                }
                BallEvent::Leaves => bits.spray(26, *at, Vec3::NEG_Y, 1.4, [0.16, 0.36, 0.08, 1.0], 0.05, 3.0),
                BallEvent::Holed if !calm => {
                    for i in 0..90 {
                        let c = [[1.0, 0.36, 0.30], [1.0, 0.78, 0.22], [0.16, 0.74, 0.72], [0.98, 0.97, 0.92]][i % 4];
                        let v = Vec3::new(bits.r(-1.3, 1.3), bits.r(2.6, 5.4), bits.r(-1.3, 1.3));
                        let life = bits.r(1.2, 2.4);
                        bits.push(Bit {
                            p: *at + Vec3::Y * 0.1,
                            v,
                            size: 0.026,
                            grow: 0.0,
                            colour: [c[0], c[1], c[2], 1.0],
                            age: 0.0,
                            life,
                            fall: 4.2,
                            drag: 1.3,
                            turn: 7.0,
                        });
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

fn bits(
    mut bits: ResMut<Bits>,
    mut q: Query<(&Mesh3d, &mut Visibility), With<Cloud>>,
    mut meshes: ResMut<Assets<Mesh>>,
    eye: Query<&Transform, With<Eye>>,
    time: Res<Time>,
) {
    let (Ok((mesh, mut vis)), Ok(eye)) = (q.single_mut(), eye.single()) else { return };
    let dt = time.delta_secs().min(0.05);
    for b in &mut bits.list {
        b.age += dt;
        b.v.y -= b.fall * dt;
        b.v *= (-b.drag * dt).exp();
        b.p += b.v * dt;
        b.size += b.grow * dt;
    }
    bits.list.retain(|b| b.age < b.life);
    if bits.list.is_empty() {
        *vis = Visibility::Hidden;
        return;
    }
    *vis = Visibility::Visible;
    let (r, u) = (eye.right().as_vec3(), eye.up().as_vec3());
    let mut s = Strip::default();
    for b in &bits.list {
        let k = b.age / b.life;
        let a = b.colour[3] * (1.0 - k * k);
        let (mut x, mut y) = (r * b.size, u * b.size);
        let mut uv = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
        if b.turn > 0.0 {
            // Seen edge on and flat by turns, each at its own time.
            let (s, c) = (b.age * b.turn * 0.31).sin_cos();
            let flat = (b.age * b.turn + b.turn * 40.0).cos();
            (x, y) = (x * c + y * s, (y * c - x * s) * flat * 1.5);
            uv = [[0.5, 0.5]; 4];
        }
        s.quad([b.p - x + y, b.p + x + y, b.p - x - y, b.p + x - y], uv, [b.colour[0], b.colour[1], b.colour[2], a]);
    }
    if let Some(mut m) = meshes.get_mut(&mesh.0) {
        s.fill(&mut m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{ecs::system::RunSystemOnce, time::TimeUpdateStrategy};
    use fairwhirl_content::hole_seed;
    use fairwhirl_core::{Air, Launch, Phase, STEP, Sim};
    use std::time::Duration;

    /// The middle of the model must be its origin, or the ball bobs as it turns.
    #[test]
    fn the_ball_turns_about_its_middle() {
        let file = std::path::Path::new(&crate::bundle::folder()).join("props/ball.glb");
        // The bundle is not everywhere.
        if let Ok(b) = std::fs::read(file) {
            let n = u32::from_le_bytes([b[12], b[13], b[14], b[15]]) as usize;
            let text = String::from_utf8_lossy(&b[20..20 + n]).into_owned();
            let ends = |key: &str| -> Vec<f32> {
                let from = text.find(&format!("\"{key}\":[")).unwrap() + key.len() + 4;
                text[from..].split(']').next().unwrap().split(',').map(|v| v.trim().parse().unwrap()).collect()
            };
            assert!(ends("min").iter().zip(ends("max")).all(|(a, b)| (a + b).abs() < 1e-3 && (b - BALL).abs() < 1e-3));
        }
        let p = Vec3::new(3.0, 1.5, -40.0);
        for i in 0..64 {
            let turn = Quat::from_axis_angle(Vec3::new(0.6, 0.0, 0.8), i as f32 * 0.31);
            let t = resting(p, turn);
            assert!(t.transform_point(Vec3::ZERO).distance(p + Vec3::Y * BALL) < 1e-3);
            assert_eq!(t.scale, Vec3::ONE, "the ball always has its real size");
        }
    }

    /// From tee to rest: no jumps up and down, and a rolling ball stays on the ground.
    #[test]
    fn a_ball_flies_and_rolls_smoothly() {
        let c = &fairwhirl_content::courses()[0];
        for (i, speed, up) in [(0, 62.0, 13.0), (6, 40.0, 30.0), (8, 1.9, 0.0), (10, 2.6, 0.0)] {
            let m = HoleMap::new(&c.holes[i], hole_seed(c, i), 0);
            let putt = up == 0.0;
            let from = if putt { m.pin + glam::DVec2::new(0.8, 5.0) } else { glam::DVec2::ZERO };
            let start = glam::DVec3::new(from.x, m.height(from.x, from.y), from.y);
            let launch = if putt {
                Launch { speed, angle: 0.0, direction: 0.0, spin: 0.0, axis: 0.0 }
            } else {
                Launch { speed, angle: up, direction: 0.0, spin: 4000.0, axis: 0.0 }
            };
            let mut s = Sim::new(start, launch, 0.0, Air::default(), None);
            let (mut last, mut landed) = (s.ball.pos, false);
            for _ in 0..(40.0 / STEP) as usize {
                if s.ball.phase.done() {
                    break;
                }
                let before = s.ball.phase;
                s.step(&m, &mut |_| {});
                let p = s.ball.pos;
                assert!((p.y - last.y).abs() <= (s.ball.vel.length() + 0.5) * STEP * 1.5 + 0.004, "hole {i}: jumps at {p}");
                if s.ball.phase == Phase::Rolling {
                    assert!((p.y - m.height(p.x, p.z)).abs() < 1e-3, "hole {i}: off the ground at {p}");
                    landed = true;
                } else if landed && before == Phase::Rolling && s.ball.phase == Phase::Flying {
                    panic!("hole {i}: a rolling ball hops at {p}");
                }
                last = p;
            }
        }
    }

    /// Its shape comes from a file and changes in every frame, so the card needs all of it each time.
    #[test]
    fn the_cloth_stays_whole_where_memory_is_saved() {
        let folder = crate::bundle::folder();
        // The bundle is not everywhere.
        if !std::path::Path::new(&folder).join("props/flagstick.glb").exists() {
            return;
        }
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin { file_path: folder, ..default() }, bevy::image::ImagePlugin::default()));
        app.add_plugins((TransformPlugin, bevy::mesh::MeshPlugin, bevy::world_serialization::WorldSerializationPlugin));
        app.add_plugins(bevy::gltf::GltfPlugin::default()).init_asset::<StandardMaterial>().init_resource::<Kit>();
        app.init_resource::<Cloth>().add_systems(Update, cloth);
        app.finish();
        app.cleanup();
        let model = app.world().resource::<AssetServer>().load("props/flagstick.glb");
        app.world_mut().resource_mut::<Kit>().models.insert("props/flagstick".into(), model.clone());
        app.add_systems(Update, crate::memory::forget).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        let begin = std::time::Instant::now();
        while !app.world().resource::<AssetServer>().is_loaded(&model) {
            let state = app.world().resource::<AssetServer>().load_state(&model);
            assert!(begin.elapsed().as_secs() < 60 && !state.is_failed(), "the flag does not come: {state:?}");
            app.update();
            std::thread::sleep(Duration::from_millis(2));
        }
        // The rest of the hole takes a phone longer than the shape stays.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1)));
        (0..6).for_each(|_| app.update());
        let take = |gltfs: Res<Assets<Gltf>>, nodes: Res<Assets<GltfNode>>, meshes: Res<Assets<GltfMesh>>, kit: Res<Kit>| {
            pieces(gltfs.get(&kit.models["props/flagstick"]).unwrap(), &nodes, &meshes)
        };
        let parts = app.world_mut().run_system_once(take).unwrap();
        let course = &fairwhirl_content::courses()[0];
        let order = crate::world::Order { course: 0, hole: 0, pin: 0, wind: Vec2::new(4.0, 0.0), sky: None };
        let map = std::sync::Arc::new(HoleMap::new(&course.holes[0], hole_seed(course, 0), 0));
        let weather = crate::world::sky::Weather::new(map.hole.sky, 0.0);
        app.insert_resource(Loaded { order, map, root: Entity::PLACEHOLDER, weather, fields: default() });
        app.insert_resource(Book { courses: vec![], golfers: vec![], awards: vec![] });
        app.init_resource::<Profile>().init_resource::<director::Director>().add_systems(PostUpdate, flag);
        let w = app.world_mut();
        w.spawn((Eye, Transform::from_xyz(0.0, 1.6, 6.0)));
        let mat = w.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let flag = w.spawn((Flag, Transform::default())).id();
        let kids: Vec<_> = parts
            .iter()
            .map(|p| {
                w.spawn((Mesh3d(p.mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_matrix(p.place), ChildOf(flag)))
                    .id()
            })
            .collect();
        (0..3).for_each(|_| app.update());
        let (mut cloths, mut poles) = (0, 0);
        for (kid, p) in kids.iter().zip(&parts).rev() {
            let id = app.world().get::<Mesh3d>(*kid).unwrap().0.id();
            let m = app.world().resource::<Assets<Mesh>>().get(id).unwrap();
            let drawn = [Mesh::ATTRIBUTE_NORMAL, Mesh::ATTRIBUTE_UV_0, Mesh::ATTRIBUTE_COLOR].map(|a| m.contains_attribute(a));
            if p.place.w_axis.y > 1.0 {
                cloths += 1;
                assert_eq!((drawn, m.indices().is_some()), ([true; 3], true), "the card would get a cloth in shreds");
                assert!(m.asset_usage.contains(RenderAssetUsages::RENDER_WORLD));
            } else {
                // What nobody changes is still lightened, and can never go to the card again like this.
                poles += 1;
                assert_eq!((drawn, m.indices().is_some()), ([false; 3], false));
                assert!(!m.asset_usage.contains(RenderAssetUsages::RENDER_WORLD));
            }
        }
        assert!(cloths == 1 && poles > 0, "{cloths} {poles}");
    }
}
