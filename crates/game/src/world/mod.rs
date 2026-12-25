// SPDX-License-Identifier: Apache-2.0
//! Everything you see of a hole: land, water, sky, plants and props.

pub mod grass;
pub mod kit;
pub mod land;
pub mod life;
pub mod mips;
pub mod plants;
pub mod sites;
pub mod sky;
pub mod water;
pub mod woods;

use crate::{
    camera::{Eye, Mirror},
    quality::Quality,
};
use bevy::{
    ecs::system::SystemParam,
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use fairwhirl_content::{HoleMap, terrain::Plant};
use std::sync::Arc;

/// Ask for a hole by inserting this.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Order {
    pub course: usize,
    /// From 0.
    pub hole: usize,
    pub pin: usize,
    /// Metres per second along x and z.
    pub wind: Vec2,
}

/// The hole on screen.
#[derive(Resource, Clone)]
pub struct Loaded {
    pub order: Order,
    pub map: Arc<HoleMap>,
    pub root: Entity,
    pub weather: sky::Weather,
    pub fields: land::Fields,
}

struct Made {
    order: Order,
    map: Arc<HoleMap>,
    land: land::LandParts,
    far: Vec<Plant>,
}

#[derive(Resource)]
struct Making(Task<Made>);

/// Light panoramas, kept because the light cube is made from them.
#[derive(Resource)]
struct Lights(Vec<(&'static str, Handle<Image>)>);

/// Set once the shared pictures and models are in memory.
#[derive(Resource, Default)]
pub struct Ready(pub bool);

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            MaterialPlugin::<land::GroundMaterial>::default(),
            MaterialPlugin::<sky::SkyMaterial>::default(),
            MaterialPlugin::<water::WaterMaterial>::default(),
            MaterialPlugin::<grass::GrassMaterial>::default(),
            MaterialPlugin::<kit::FoliageMaterial>::default(),
            MaterialPlugin::<woods::WoodsMaterial>::default(),
        ))
        .init_resource::<kit::Kit>()
        .init_resource::<Ready>()
        .add_systems(Startup, fetch)
        .add_systems(Update, (mips::add_mips, prepare, start, finish, settle_light, grass::tend).chain())
        .add_systems(Update, life::live)
        .add_systems(PostUpdate, sky::follow.after(TransformSystems::Propagate));
    }
}

fn fetch(mut commands: Commands, server: Res<AssetServer>, mut kit: ResMut<kit::Kit>) {
    commands.insert_resource(land::GroundArt::load(&server));
    commands.insert_resource(Lights(["day", "bright", "gold"].map(|n| (n, server.load(format!("sky/{n}_env.rgbe.png")))).into()));
    for f in ["plants", "rocks", "village", "props"] {
        kit.load(&server, f);
    }
}

fn prepare(
    mut commands: Commands,
    mut ready: ResMut<Ready>,
    kit: Res<kit::Kit>,
    server: Res<AssetServer>,
    lights: Option<Res<Lights>>,
    art: Option<ResMut<land::GroundArt>>,
    q: Res<Quality>,
    mut images: ResMut<Assets<Image>>,
    parts: kit::Parts,
    mut foliage: ResMut<Assets<kit::FoliageMaterial>>,
    mut woods: ResMut<Assets<woods::WoodsMaterial>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
) {
    let (Some(lights), Some(mut art)) = (lights, art) else { return };
    if ready.0 {
        return;
    }
    art.pack(&mut images, q.layer_size, q.aniso);
    if art.ready && lights.0.iter().all(|l| images.contains(&l.1)) && kit.loaded(&server) {
        let mut nursery = plants::Nursery::new(&kit, &parts, &mut foliage);
        nursery.woods = woods.add(woods::material(&server));
        commands.insert_resource(nursery);
        commands.insert_resource(sites::Yard::new(&kit, &parts, &mut plain));
        ready.0 = true;
    }
}

fn start(mut commands: Commands, order: Option<Res<Order>>) {
    let Some(order) = order.filter(|o| o.is_changed()) else { return };
    let order = *order;
    commands.insert_resource(Making(AsyncComputeTaskPool::get().spawn(async move {
        let course = &fairwhirl_content::courses()[order.course];
        let hole = &course.holes[order.hole];
        let seed = fairwhirl_content::hole_seed(course, order.hole);
        let map = HoleMap::new(hole, seed, order.pin);
        let land = land::build(&map);
        let far = map.scenery(1000.0, 11.0, seed);
        Made { order, map: Arc::new(map), land, far }
    })));
}

#[derive(SystemParam)]
struct Stores<'w> {
    images: ResMut<'w, Assets<Image>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    grounds: ResMut<'w, Assets<land::GroundMaterial>>,
    skies: ResMut<'w, Assets<sky::SkyMaterial>>,
    waters: ResMut<'w, Assets<water::WaterMaterial>>,
    grasses: ResMut<'w, Assets<grass::GrassMaterial>>,
    foliage: ResMut<'w, Assets<kit::FoliageMaterial>>,
}

fn finish(
    mut commands: Commands,
    making: Option<ResMut<Making>>,
    ready: Res<Ready>,
    old: Option<Res<Loaded>>,
    lights: Option<Res<Lights>>,
    art: Option<Res<land::GroundArt>>,
    nursery: Option<Res<plants::Nursery>>,
    yard: Option<Res<sites::Yard>>,
    q: Res<Quality>,
    server: Res<AssetServer>,
    mut s: Stores,
    eye: Query<Entity, Or<(With<Eye>, With<Mirror>)>>,
    mirror: Option<Res<crate::camera::MirrorPicture>>,
) {
    let (Some(mut making), Some(lights), Some(art), Some(nursery), Some(yard)) = (making, lights, art, nursery, yard) else {
        return;
    };
    if !ready.0 || eye.is_empty() {
        return;
    }
    let Some(made) = block_on(poll_once(&mut making.0)) else { return };
    commands.remove_resource::<Making>();
    if let Some(old) = old {
        commands.entity(old.root).try_despawn();
    }
    let map = made.map;
    let weather = sky::Weather::new(map.hole.sky, sun_side(&map));
    let root = commands.spawn((Transform::default(), Visibility::default(), Name::new("hole"))).id();
    sky::spawn(&mut commands, root, &weather, &q, &server, &mut s.meshes, &mut s.skies);
    let fields = land::spawn(&mut commands, root, &map, made.land, &art, &mut s.images, &mut s.meshes, &mut s.grounds);
    let mirror = mirror.map(|m| m.0.clone());
    water::spawn(&mut commands, root, &map, &fields, &weather, mirror, &server, &mut s.meshes, &mut s.waters);
    let wind = made.order.wind;
    let lawn = grass::Lawn::new(root, &q, &fields, art.noise.clone(), wind, &mut s.meshes, &mut s.grasses);
    commands.insert_resource(lawn);
    nursery.set_wind(wind, &mut s.foliage);
    let mut far = woods::Woods::default();
    nursery.plant(&mut commands, root, &map.plants, &q, true, &mut far);
    nursery.plant(&mut commands, root, &made.far, &q, false, &mut far);
    far.spawn(&mut commands, root, &nursery.woods, &mut s.meshes);
    yard.build(&mut commands, root, &map);
    life::gulls(&mut commands, root, &map, &yard);

    let env = lights.0.iter().find(|l| l.0 == weather.mood.file).and_then(|l| s.images.get(&l.1));
    let cube = env.and_then(|i| sky::light_cube(i, weather.turn)).map(|i| s.images.add(i));
    if cube.is_none() {
        error!("no light from the sky: {} is missing", weather.mood.file);
    }
    let [r, g, b] = weather.mood.haze;
    for e in &eye {
        let mut e = commands.entity(e);
        e.insert(DistanceFog {
            color: Color::linear_rgb(r * weather.mood.sky, g * weather.mood.sky, b * weather.mood.sky),
            falloff: FogFalloff::Exponential { density: 1.0 / weather.mood.haze_reach },
            ..default()
        });
        if let Some(c) = &cube {
            e.insert(GeneratedEnvironmentMapLight { environment_map: c.clone(), intensity: weather.mood.fill, ..default() });
        }
    }
    commands.insert_resource(Loaded { order: made.order, map, root, weather, fields });
}

/// The sky does not change during a hole, so its light is worked out once
/// and not again for every frame.
fn settle_light(
    mut commands: Commands,
    loaded: Option<Res<Loaded>>,
    fresh: Query<Entity, (With<GeneratedEnvironmentMapLight>, With<EnvironmentMapLight>)>,
    pipes: Res<crate::pipes::Pipes>,
    mut frames: Local<u32>,
) {
    if loaded.is_none_or(|l| l.is_changed()) || fresh.is_empty() {
        *frames = 0;
        return;
    }
    if pipes.waiting() == 0 {
        *frames += 1;
    }
    if *frames > 60 {
        for e in &fresh {
            commands.entity(e).remove::<GeneratedEnvironmentMapLight>();
        }
    }
}

/// Puts the sun behind the player's shoulder, on the side away from the sea,
/// so the hole is lit from the front and water sparkles.
fn sun_side(map: &HoleMap) -> f32 {
    let mid = map.land.axis().at(map.length() * 0.5);
    let sea = |x: f64| map.land.spot(mid + glam::DVec2::new(x, 0.0)).shore;
    if sea(160.0) < sea(-160.0) { -128.0 } else { 128.0 }
}
