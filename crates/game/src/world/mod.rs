// SPDX-License-Identifier: Apache-2.0
//! Everything you see of a hole: land, water, sky, plants and props.

mod cards_n1;
mod cards_n2;
pub mod grass;
pub mod kit;
pub mod land;
pub mod life;
pub mod look;
pub mod mips;
pub mod moving;
pub mod plants;
pub mod sites;
pub mod sky;
mod trial;
pub mod water;
pub mod woods;

use crate::{
    camera::{Eye, Mirror},
    quality::{Quality, Tier},
};
use bevy::{
    ecs::system::SystemParam,
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use fairwhirl_content::{HoleMap, Kind, terrain::Plant};
use std::{collections::BTreeSet, sync::Arc};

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
struct Lights(Vec<(String, Handle<Image>)>);

/// The course of a script, so that no other is loaded first.
#[derive(Resource)]
pub struct Soon(pub usize);

/// Set once the shared pictures and models are in memory.
#[derive(Resource, Default)]
pub struct Ready(pub bool);

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            mips::MipsPlugin,
            MaterialPlugin::<land::GroundMaterial>::default(),
            MaterialPlugin::<sky::SkyMaterial>::default(),
            MaterialPlugin::<water::WaterMaterial>::default(),
            MaterialPlugin::<grass::GrassMaterial>::default(),
            MaterialPlugin::<kit::FoliageMaterial>::default(),
            MaterialPlugin::<woods::WoodsMaterial>::default(),
            MaterialPlugin::<moving::FlowMaterial>::default(),
        ))
        .init_resource::<kit::Kit>()
        .init_resource::<Ready>()
        .init_resource::<Later>()
        .init_resource::<trial::Row>()
        .add_systems(Startup, fetch)
        .add_systems(
            Update,
            (stock, prepare, start, finish, hand_over, trial::begin, settle_light, trial::end, grass::tend)
                .chain()
                .run_if(not(resource_exists::<crate::away::Gone>)),
        )
        .add_systems(Update, (life::live, moving::turn, land::refine))
        .add_systems(PostUpdate, sky::follow.after(TransformSystems::Propagate));
    }
}

fn fetch(mut commands: Commands, server: Res<AssetServer>) {
    commands.init_resource::<land::GroundArt>();
    let all = crate::bundle::list("sky", "_env.rgbe.png");
    let named = all.into_iter().map(|f| {
        let name = f.trim_start_matches("sky/").trim_end_matches("_env.rgbe.png").to_string();
        (name, server.load(f))
    });
    commands.insert_resource(Lights(named.collect()));
}

/// Models that a course needs: its plants, its set pieces, and what every round uses.
fn needs(course: &fairwhirl_content::Course, all: &[fairwhirl_content::Course]) -> BTreeSet<String> {
    let sites = |c: &fairwhirl_content::Course| -> BTreeSet<String> {
        c.holes.iter().flat_map(|h| h.sites.iter().flat_map(|s| sites::models(&s.0))).collect()
    };
    let here = sites(course);
    let elsewhere: BTreeSet<String> = all.iter().flat_map(sites).filter(|s| !here.contains(s)).collect();
    let mut out = BTreeSet::new();
    for folder in ["rocks", "village", "props"] {
        for f in crate::bundle::list(folder, ".glb") {
            let name = f.trim_end_matches(".glb");
            let own = name.rsplit('/').next().unwrap_or(name).trim_end_matches("_lod1");
            // Small things of play are in the same folder as animals and boats.
            if here.contains(own) || (folder == "props" && !elsewhere.contains(own)) {
                out.insert(name.to_string());
            }
        }
    }
    let kinds: BTreeSet<Kind> = course
        .holes
        .iter()
        .flat_map(|h| {
            let woods = h.woods.iter().flat_map(|w| w.mix.iter().copied());
            woods.chain(h.rows.iter().map(|r| r.kind)).chain(h.scenery.iter().map(|s| s.0)).chain(h.undergrowth())
        })
        .collect();
    let starts: Vec<&str> = kinds.iter().map(|k| k.file()).chain(kinds.contains(&Kind::Palm).then_some("fanpalm")).collect();
    for f in crate::bundle::list("plants", ".glb") {
        let name = f.trim_end_matches(".glb");
        let own = name.trim_start_matches("plants/");
        if starts.iter().any(|s| own.strip_prefix(s).is_some_and(|r| r.is_empty() || r.starts_with('_'))) {
            out.insert(name.to_string());
        }
    }
    out
}

/// Fetches what the next course needs and lets go of the last one.
fn stock(
    order: Option<Res<Order>>,
    soon: Option<Res<Soon>>,
    server: Res<AssetServer>,
    mut kit: ResMut<kit::Kit>,
    mut art: ResMut<land::GroundArt>,
    mut ready: ResMut<Ready>,
    mut now: Local<Option<usize>>,
) {
    let course = order.map(|o| o.course).or(soon.map(|s| s.0)).unwrap_or(0);
    // The pictures of the ground are gone after a rest in the background.
    if *now == Some(course) && art.asked() {
        return;
    }
    *now = Some(course);
    let all = fairwhirl_content::courses();
    let Some(c) = all.get(course) else { return };
    art.want(&server, &look::Palette::new(c).ground);
    if kit.stock(&server, &needs(c, &all)) || !art.ready {
        ready.0 = false;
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
    (mut plain, mut flow): (ResMut<Assets<StandardMaterial>>, ResMut<Assets<moving::FlowMaterial>>),
) {
    let (Some(lights), Some(mut art)) = (lights, art) else { return };
    if ready.0 {
        return;
    }
    art.pack(&server, &mut images, q.layer_size, q.aniso);
    if art.ready && lights.0.iter().all(|l| images.contains(&l.1)) && kit.loaded(&server) {
        let _t = crate::pace::took("nursery and yard");
        let mut nursery = plants::Nursery::new(&kit, &parts, &mut foliage);
        nursery.papers = woods::papers(&server, &mut woods, nursery.cards());
        commands.insert_resource(nursery);
        commands.insert_resource(sites::Yard::new(&kit, &parts, &mut plain, &mut flow, &q));
        ready.0 = true;
    }
}

fn start(mut commands: Commands, order: Option<Res<Order>>, q: Res<Quality>) {
    let Some(order) = order.filter(|o| o.is_changed()) else { return };
    let order = *order;
    let light = q.tier == Tier::Lowest;
    commands.insert_resource(Making(AsyncComputeTaskPool::get().spawn(async move {
        let course = &fairwhirl_content::courses()[order.course];
        let hole = &course.holes[order.hole];
        let seed = fairwhirl_content::hole_seed(course, order.hole);
        let map = HoleMap::new(hole, seed, order.pin);
        let land = land::build(&map, light);
        let mut far = map.scenery(1000.0, 8.0, seed);
        if crate::bundle::lean() {
            far.retain(|p| p.variant % if p.kind.is_tree() { 5 } else { 2 } > 0);
        }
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

/// Shapes of a new hole that still have to reach the graphics card. All at once they stop a phone for
/// three frames, so they come after each other behind the loading picture.
#[derive(Resource, Default)]
pub struct Later(std::collections::VecDeque<(Handle<Mesh>, Mesh)>);

impl Later {
    /// The handle can be used at once. Nothing is drawn with it until the shape is there.
    fn add(&mut self, meshes: &Assets<Mesh>, m: Mesh) -> Handle<Mesh> {
        let h = meshes.reserve_handle();
        self.0.push_back((h.clone(), m));
        h
    }
}

fn hand_over(mut later: ResMut<Later>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut left = if crate::bundle::lean() { 2 << 20 } else { 64 << 20 };
    while left > 0
        && let Some((h, m)) = later.0.pop_front()
    {
        left -= (m.get_vertex_buffer_size() + m.get_index_buffer_bytes().map_or(0, |b| b.len())) as i64;
        if let Err(e) = meshes.insert(&h, m) {
            warn!("a shape of the hole is lost: {e}");
        }
    }
}

/// Is the hole that was asked for there, with its people, its light and all of its shaders?
#[derive(SystemParam)]
pub struct Whole<'w, 's> {
    making: Option<Res<'w, Making>>,
    loaded: Option<Res<'w, Loaded>>,
    order: Option<Res<'w, Order>>,
    crew: Option<Res<'w, crate::people::Crew>>,
    later: Option<Res<'w, Later>>,
    pipes: Res<'w, crate::pipes::Pipes>,
    eyes: Query<'w, 's, Has<sky::Lit>, Or<(With<Eye>, With<Mirror>)>>,
    glow: Query<'w, 's, (), With<sky::Glow>>,
}

impl Whole<'_, '_> {
    /// Shaders are only asked for when something is drawn, so this has to hold for a few frames.
    pub fn ready(&self) -> bool {
        self.crew.as_ref().is_none_or(|c| c.here) && self.lit()
    }

    /// The same, also for the title and the menus, where nobody is waited for.
    pub fn drawn(&self) -> bool {
        self.crew.as_ref().is_none_or(|c| c.here || c.none) && self.lit()
    }

    fn lit(&self) -> bool {
        let here = matches!((&self.loaded, &self.order), (Some(l), Some(o)) if l.order == **o);
        // New cameras have no light at first, and every shader is made once more when it comes.
        let light = self.glow.is_empty() || self.eyes.iter().all(|lit| lit);
        here && self.making.is_none() && self.later.as_ref().is_none_or(|l| l.0.is_empty()) && light && self.pipes.waiting() == 0
    }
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
    glow: Query<Entity, With<sky::Glow>>,
    mirror: Option<Res<crate::camera::MirrorPicture>>,
) {
    let (Some(mut making), Some(lights), Some(art), Some(nursery), Some(yard)) = (making, lights, art, nursery, yard) else {
        return;
    };
    if !ready.0 || eye.is_empty() {
        return;
    }
    let Some(made) = block_on(poll_once(&mut making.0)) else { return };
    let _t = crate::pace::took("finish");
    commands.remove_resource::<Making>();
    if let Some(old) = old {
        commands.entity(old.root).try_despawn();
    }
    let map = made.map;
    let palette = look::Palette::new(&fairwhirl_content::courses()[made.order.course]);
    let mut weather = sky::Weather::new(map.hole.sky, sun_side(&map));
    let [r, g, b] = weather.mood.haze;
    weather.mood.haze = (Vec3::new(r, g, b) * palette.haze).to_array();
    weather.mood.haze_reach *= palette.far;
    let root = commands.spawn((Transform::default(), Visibility::default(), Name::new("hole"))).id();
    let mut later = Later::default();
    sky::spawn(&mut commands, root, &weather, &q, &server, &mut s.meshes, &mut s.skies);
    let fields =
        land::spawn(&mut commands, root, &map, made.land, &palette, &art, &mut s.images, (&s.meshes, &mut later), &mut s.grounds);
    let mirror = mirror.map(|m| m.0.clone());
    water::spawn(&mut commands, root, &map, &fields, &weather, &palette, mirror, &server, &mut s.meshes, &mut s.waters);
    let wind = made.order.wind;
    let lawn = grass::Lawn::new(root, &q, &fields, &palette, art.noise.clone(), wind, &mut s.meshes, &mut s.grasses);
    commands.insert_resource(lawn);
    nursery.set_wind(wind, &mut s.foliage);
    let mut far = woods::Woods::default();
    nursery.plant(&mut commands, root, &map.plants, &q, true, &mut far);
    nursery.plant(&mut commands, root, &made.far, &q, false, &mut far);
    far.spawn(&mut commands, root, &nursery.papers, &s.meshes, &mut later);
    commands.insert_resource(later);
    yard.build(&mut commands, root, &map);
    life::gulls(&mut commands, root, &map, &yard);

    let env = lights.0.iter().find(|l| l.0 == weather.mood.file).and_then(|l| s.images.get(&l.1));
    let cube = env.and_then(|i| sky::light_cube(i, weather.turn));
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
        e.remove::<sky::Lit>();
    }
    glow.iter().for_each(|e| commands.entity(e).despawn());
    let intensity = weather.mood.fill;
    if q.tier == Tier::Lowest {
        let specular_map = s.images.add(sky::dull_light(cube.as_ref()));
        let diffuse_map = specular_map.clone();
        commands.spawn((sky::Glow, EnvironmentMapLight { diffuse_map, specular_map, intensity, ..default() }));
    } else if let Some(environment_map) = cube.map(|i| s.images.add(i)) {
        commands.spawn((sky::Glow, GeneratedEnvironmentMapLight { environment_map, intensity, ..default() }));
    }
    commands.insert_resource(Loaded { order: made.order, map, root, weather, fields });
}

/// The sky does not change during a hole, so its light is worked out once
/// and not again for every frame.
fn settle_light(
    mut commands: Commands,
    glow: Query<(Entity, &EnvironmentMapLight, Has<GeneratedEnvironmentMapLight>), With<sky::Glow>>,
    eyes: Query<(Entity, Has<sky::Lit>), Or<(With<Eye>, With<Mirror>)>>,
    pipes: Res<crate::pipes::Pipes>,
    mut frames: Local<u32>,
) {
    let Ok((e, light, busy)) = glow.single() else {
        *frames = 0;
        return;
    };
    // Its pictures are on the graphics card one frame after they were made. The light before
    // stays until then: without any, all shaders would be made once more.
    if eyes.iter().any(|(_, lit)| !lit) {
        *frames += 1;
        if *frames > 2 {
            eyes.iter().for_each(|(e, _)| _ = commands.entity(e).insert((sky::Lit, light.clone())));
            *frames = 0;
        }
        return;
    }
    if busy && pipes.waiting() == 0 {
        *frames += 1;
    }
    if *frames > 60 {
        *frames = 0;
        commands.entity(e).remove::<GeneratedEnvironmentMapLight>();
    }
}

/// Puts the sun behind the player's shoulder, on the side away from the sea,
/// so the hole is lit from the front and water sparkles.
fn sun_side(map: &HoleMap) -> f32 {
    let mid = map.land.axis().at(map.length() * 0.5);
    let sea = |x: f64| map.land.spot(mid + glam::DVec2::new(x, 0.0)).shore;
    if sea(160.0) < sea(-160.0) { -128.0 } else { 128.0 }
}
