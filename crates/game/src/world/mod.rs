// SPDX-License-Identifier: Apache-2.0
//! Everything you see of a hole: land, water, sky, plants and props.

mod cards_dry;
mod cards_n1;
mod cards_n1b;
mod cards_n2;
mod cards_west;
pub mod detail;
mod few;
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
    light::SimulationLightSystems,
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use fairwhirl_content::{HoleMap, Kind, terrain::Plant};
use std::{
    collections::{BTreeSet, VecDeque},
    sync::Arc,
    time::Instant,
};

/// Ask for a hole by inserting this.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Order {
    pub course: usize,
    /// From 0.
    pub hole: usize,
    pub pin: usize,
    /// Metres per second along x and z.
    pub wind: Vec2,
    /// Another light than the hole has.
    pub sky: Option<fairwhirl_content::course::Sky>,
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
struct Making(Task<Result<Made, String>>);

/// Why the hole that was asked for never comes, or what is wrong with it, for the player to read.
#[derive(Resource, Clone, Debug)]
pub struct Missing {
    pub why: String,
    /// Something stands in for what is lost, and one can play.
    pub playable: bool,
}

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
        .add_systems(Startup, (fetch, sky::shadow))
        .add_systems(
            Update,
            (stock, prepare, start, finish, lay, hand_over, trial::begin, settle_light, trial::end, grass::tend)
                .chain()
                .run_if(not(resource_exists::<crate::away::Gone>)),
        )
        .add_systems(Update, (life::live, moving::turn, land::refine))
        // What was made for the hole is marked for its trial first.
        .add_systems(Update, detail::choose.after(trial::begin))
        .add_systems(PostUpdate, sky::follow.after(TransformSystems::Propagate))
        .add_systems(
            PostUpdate,
            sky::flat
                .after(SimulationLightSystems::UpdateDirectionalLightCascades)
                .before(SimulationLightSystems::UpdateLightFrusta),
        );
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
fn needs(course: &fairwhirl_content::Course, all: &[fairwhirl_content::Course], full: bool) -> BTreeSet<String> {
    let sites = |c: &fairwhirl_content::Course| -> BTreeSet<String> {
        let packed = c.pack.iter().flat_map(|p| p.buildings.iter()).flat_map(|s| sites::models(s));
        c.holes.iter().flat_map(|h| h.sites.iter().flat_map(|s| sites::models(&s.0))).chain(packed).collect()
    };
    let here = sites(course);
    let elsewhere: BTreeSet<String> = all.iter().flat_map(sites).filter(|s| !here.contains(s)).collect();
    let mut out = BTreeSet::new();
    for folder in ["rocks", "village", "props"] {
        for f in crate::bundle::list(folder, ".glb") {
            let name = f.trim_end_matches(".glb");
            // Whole models are shown as far away as on a computer.
            if full && name.ends_with("_lod1") && !crate::bundle::shipped(&f) {
                continue;
            }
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
    let packed = course.pack.iter().flat_map(|p| p.plants.iter().filter_map(|n| Kind::named(n))).map(|k| k.0.file());
    let starts: Vec<&str> = kinds.iter().map(|k| k.file()).chain(packed).collect();
    let palms = starts.contains(&Kind::Palm.file()).then_some("fanpalm");
    let starts: Vec<&str> = starts.into_iter().chain(palms).collect();
    for f in crate::bundle::list("plants", ".glb") {
        let name = f.trim_end_matches(".glb");
        let own = name.trim_start_matches("plants/");
        if starts.iter().any(|s| own.strip_prefix(s).is_some_and(|r| r.is_empty() || r.starts_with('_'))) {
            out.insert(name.to_string());
        }
    }
    out
}

/// Every file that a course needs from the bundle for computers. Pictures beside the models are not named.
pub fn files(course: &fairwhirl_content::Course, all: &[fairwhirl_content::Course]) -> BTreeSet<String> {
    let set: BTreeSet<String> = course
        .pack
        .iter()
        .flat_map(|p| p.buildings.iter())
        .flat_map(|s| sites::models(s))
        .map(|m| format!("props/{m}"))
        .collect();
    // Things of play that no released game knows do not belong to it.
    let known = |n: &String| !n.starts_with("props/") || set.contains(n) || crate::bundle::shipped(&format!("{n}.glb"));
    let models = needs(course, all, false).into_iter().filter(known);
    let models: Vec<String> = models.collect();
    let mut out: BTreeSet<String> = models.iter().map(|n| format!("{n}.glb")).collect();
    for sheet in models.iter().filter_map(|n| woods::sheet(n.strip_prefix("plants/")?)) {
        out.extend(["", "_n"].map(|k| format!("plants/{sheet}{k}.png")));
    }
    for g in look::Palette::new(course).ground {
        out.extend(["c", "n", "r"].map(|k| format!("ground/{g}_{k}.jpg")));
    }
    for h in &course.holes {
        let sky = sky::mood(h.sky).file;
        out.extend([".jpg", "_low.jpg", "_env.rgbe.png"].map(|k| format!("sky/{sky}{k}")));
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
    q: Res<Quality>,
    mut now: Local<Option<usize>>,
    mut commands: Commands,
) {
    // Who only asks must not touch it, or everything is learned again.
    if !kit.fits(&q) {
        kit.follow(&q);
        kit.load_crowd(&server);
        *now = None;
    }
    let course = order.map(|o| o.course).or(soon.map(|s| s.0)).unwrap_or(0);
    // The pictures of the ground are gone after a rest in the background.
    if *now == Some(course) && art.asked() {
        return;
    }
    // Two courses together need a quarter of a gigabyte more for a moment, and the system does not get it back.
    if now.replace(course).is_some_and(|old| old != course) {
        commands.queue(let_go);
    }
    let all = fairwhirl_content::courses();
    let Some(c) = &fairwhirl_content::course::place(course) else { return };
    crate::bundle::turn_to(c.pack.clone());
    // Once there, it stays: its own memory must not count against it.
    let fine = kit.is_full() && (art.fine || crate::away::roomy());
    art.want(&server, &look::Palette::new(c).ground, course > 0 && course != fairwhirl_content::course::RANGE_AT, fine);
    let names = needs(c, &all, kit.is_full());
    if kit.stock(&server, &names) || !art.ready {
        ready.0 = false;
    }
}

/// The hole of the course before, with all that only it holds.
fn let_go(w: &mut World) {
    let roots = [w.remove_resource::<Loaded>().map(|l| l.root), w.remove_resource::<Laying>().map(|l| l.root)];
    for e in roots.into_iter().flatten() {
        w.get_entity_mut(e).map(|e| e.despawn()).ok();
    }
    w.remove_resource::<grass::Lawn>();
    w.remove_resource::<plants::Nursery>();
    w.remove_resource::<sites::Yard>();
    w.resource_mut::<Later>().0.clear();
}

/// Plants and set pieces that are taken up, as many in a picture as fit into it.
struct Learning {
    nursery: plants::Nursery,
    yard: sites::Yard,
    kinds: Vec<Kind>,
    names: Vec<String>,
}

fn prepare(
    mut commands: Commands,
    mut learning: Local<Option<Learning>>,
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
    // It holds other models now.
    if ready.0 || kit.is_changed() {
        *learning = None;
    }
    if ready.0 {
        return;
    }
    let before = art.lost.is_some();
    art.pack(&server, &mut images, q.layer_size, q.aniso);
    if let Some(file) = art.lost.clone().filter(|_| !before) {
        error!("{file} is missing");
        let why = format!("The game's file {file} is missing. Please install the game again.");
        commands.insert_resource(Missing { why, playable: art.stands_in() });
    }
    // The light of a sky that is missing is left out.
    let sky = |h: &Handle<Image>| images.contains(h) || server.load_state(h).is_failed();
    if art.ready && lights.0.iter().all(|l| sky(&l.1)) && kit.loaded(&server) {
        let _t = crate::pace::took("nursery and yard");
        let start = Instant::now();
        let l = learning.get_or_insert_with(|| Learning {
            nursery: default(),
            yard: sites::Yard::new(&mut flow, &q),
            kinds: Kind::ALL.into_iter().rev().collect(),
            names: kit.models.keys().cloned().collect(),
        });
        while start.elapsed().as_secs_f32() < SPELL {
            if let Some(kind) = l.kinds.pop() {
                l.nursery.learn(kind, &kit, &parts, &mut foliage);
            } else if let Some(name) = l.names.pop() {
                l.yard.learn(&name, &kit, &parts, &mut plain);
            } else {
                break;
            }
        }
        if l.names.is_empty()
            && let Some(mut l) = learning.take()
        {
            l.nursery.papers = woods::papers(&server, &mut woods, l.nursery.cards());
            commands.insert_resource(l.nursery);
            commands.insert_resource(l.yard);
            ready.0 = true;
        }
    }
}

/// The simplest light. Better light is worked out on the graphics card, which not every card can.
fn dull(q: &Quality) -> bool {
    q.tier == Tier::Lowest || crate::card::bare()
}

fn start(mut commands: Commands, order: Option<Res<Order>>, q: Res<Quality>) {
    let Some(order) = order.filter(|o| o.is_changed()) else { return };
    let order = *order;
    let light = q.tier == Tier::Lowest;
    commands.insert_resource(Making(AsyncComputeTaskPool::get().spawn(async move { make(order, light) })));
}

fn make(order: Order, light: bool) -> Result<Made, String> {
    let mut course = fairwhirl_content::course::place(order.course).ok_or("This course is no longer here.")?;
    if let Some(sky) = order.sky {
        course.holes[order.hole].sky = sky;
    }
    let course = &course;
    course.pack.as_ref().map(|p| crate::bundle::unfit(p).map_or_else(|| p.land(), Err)).transpose()?;
    let seed = fairwhirl_content::hole_seed(course, order.hole);
    let map = HoleMap::of(course, order.hole, order.pin);
    let land = land::build(&map, light);
    let mut far = map.scenery(1000.0, 8.0, seed);
    if crate::bundle::lean() {
        far.retain(|p| p.variant % if p.kind.is_tree() { 5 } else { 2 } > 0);
    }
    Ok(Made { order, map: Arc::new(map), land, far })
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
pub struct Later(VecDeque<(Handle<Mesh>, Mesh)>);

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
        here && self.making.is_none()
            && self.later.as_ref().is_none_or(|l| l.0.is_empty())
            && light
            && self.pipes.waiting() == 0
            && self.pipes.pictures() == 0
    }
}

/// One part of the work on a new hole. All of it at once would hold up a phone for several pictures.
enum Step {
    /// Things of the hole before.
    Clear(Vec<Entity>),
    /// The sky and the light, in the same picture in which those of the hole before go with its root.
    Sky(Option<Entity>),
    Land,
    Water,
    Wind(usize),
    /// Plants of the hole, or of the country around it.
    Plants(bool, usize),
    Wood(Box<woods::Wood>),
    Sites(usize),
    Gulls,
    Light,
}

/// A hole that is put together, a few steps in every picture.
#[derive(Resource)]
struct Laying {
    steps: VecDeque<Step>,
    made: Made,
    root: Entity,
    palette: look::Palette,
    weather: sky::Weather,
    fields: Option<land::Fields>,
    far: woods::Woods,
    /// What the sky shines with. `None` when its picture is missing.
    light: Task<Option<Image>>,
}

/// So long may the steps of one picture take in seconds. The things they make cost about as much again.
const SPELL: f32 = 0.003;

fn finish(
    mut commands: Commands,
    making: Option<ResMut<Making>>,
    laying: Option<Res<Laying>>,
    ready: Res<Ready>,
    old: Option<Res<Loaded>>,
    lights: Option<Res<Lights>>,
    built: (Option<Res<land::GroundArt>>, Option<Res<plants::Nursery>>, Option<Res<sites::Yard>>),
    q: Res<Quality>,
    images: Res<Assets<Image>>,
    eye: Query<(), Or<(With<Eye>, With<Mirror>)>>,
    (children, shine): (Query<&Children>, Query<(), With<sky::Shine>>),
) {
    let (Some(mut making), Some(lights), (Some(_), Some(_), Some(_))) = (making, lights, built) else { return };
    if !ready.0 || eye.is_empty() || laying.is_some() {
        return;
    }
    let Some(made) = block_on(poll_once(&mut making.0)) else { return };
    commands.remove_resource::<Making>();
    let made = match made {
        Ok(m) => m,
        Err(e) => {
            error!("a hole cannot be made: {e}");
            let why = "The file of this course is damaged. Please delete it and fetch it again.".into();
            commands.insert_resource(Missing { why, playable: false });
            return;
        }
    };
    let mut steps = VecDeque::new();
    let before = old.as_ref().map(|o| o.root);
    if let Some(old) = old {
        commands.remove_resource::<Loaded>();
        commands.remove_resource::<grass::Lawn>();
        let all: Vec<_> = children.get(old.root).into_iter().flatten().copied().filter(|e| !shine.contains(*e)).collect();
        steps.extend(all.chunks(3).map(|c| Step::Clear(c.to_vec())));
    }
    let palette = look::Palette::new(
        &fairwhirl_content::course::place(made.order.course).unwrap_or_else(|| fairwhirl_content::courses().remove(0)),
    );
    let mut weather = sky::Weather::new(made.map.hole.sky, sun_side(&made.map));
    let [r, g, b] = weather.mood.haze;
    weather.mood.haze = (Vec3::new(r, g, b) * palette.haze).to_array();
    weather.mood.haze_reach *= palette.far;
    let env = lights.0.iter().find(|l| l.0 == weather.mood.file).and_then(|l| images.get(&l.1)).cloned();
    let (turn, dull) = (weather.turn, dull(&q));
    let light = AsyncComputeTaskPool::get().spawn(async move {
        let cube = env.and_then(|i| sky::light_cube(&i, turn));
        if dull { Some(sky::dull_light(cube.as_ref())) } else { cube }
    });
    steps.extend([Step::Sky(before), Step::Land, Step::Water, Step::Wind(0), Step::Plants(true, 0), Step::Plants(false, 0)]);
    steps.extend([Step::Sites(0), Step::Gulls, Step::Light]);
    let root = commands.spawn((Transform::default(), Visibility::default(), Name::new("hole"))).id();
    commands.insert_resource(Laying { steps, made, root, palette, weather, fields: None, far: default(), light });
}

fn lay(w: &mut World) {
    if !w.contains_resource::<Laying>() {
        return;
    }
    let _t = crate::pace::took("laying");
    // Another quality in the middle of it fetches the pictures of the ground anew.
    let art = w.resource::<land::GroundArt>();
    let bare = !art.ready && art.lost.is_none();
    let start = Instant::now();
    while start.elapsed().as_secs_f32() < SPELL {
        // It is gone after the last step.
        let Some(mut laying) = w.get_resource_mut::<Laying>() else { return };
        if bare && matches!(laying.steps.front(), Some(Step::Land)) {
            return;
        }
        let Some(step) = laying.steps.pop_front() else { return };
        let waits = matches!(step, Step::Light);
        match w.run_system_cached_with(step_on, step) {
            Ok(true) if waits => return,
            Ok(_) => (),
            Err(e) => {
                error!("a hole cannot be put together: {e}");
                w.remove_resource::<Laying>();
                return;
            }
        }
    }
}

/// Does one step. True when it has to come again.
fn step_on(
    In(step): In<Step>,
    mut commands: Commands,
    laying: Option<ResMut<Laying>>,
    (art, nursery, yard): (Res<land::GroundArt>, Res<plants::Nursery>, Res<sites::Yard>),
    q: Res<Quality>,
    server: Res<AssetServer>,
    mut later: ResMut<Later>,
    mut s: Stores,
    eye: Query<Entity, Or<(With<Eye>, With<Mirror>)>>,
    glow: Query<Entity, With<sky::Glow>>,
    mirror: Option<Res<crate::camera::MirrorPicture>>,
) -> bool {
    let Some(mut laying) = laying else { return false };
    let l = &mut *laying;
    let (root, map) = (l.root, l.made.map.clone());
    let mut again = None;
    match step {
        Step::Clear(all) => all.into_iter().for_each(|e| commands.entity(e).try_despawn()),
        Step::Sky(before) => {
            before.into_iter().for_each(|e| commands.entity(e).try_despawn());
            sky::spawn(&mut commands, root, &l.weather, &q, &server, &mut s.meshes, &mut s.skies);
            // Before anything is drawn: without haze every shader is another one, and a first start would make them all twice.
            let [r, g, b] = l.weather.mood.haze.map(|v| v * l.weather.mood.sky);
            for e in &eye {
                commands.entity(e).insert(DistanceFog {
                    color: Color::linear_rgb(r, g, b),
                    falloff: FogFalloff::Exponential { density: 1.0 / l.weather.mood.haze_reach },
                    ..default()
                });
            }
        }
        Step::Land => {
            let parts = &mut l.made.land;
            let f = l.fields.get_or_insert_with(|| land::fields(&map, parts, &l.palette, &art, &mut s.images, &mut s.grounds));
            again = parts.lay(&mut commands, root, &map, &f.ground, &s.meshes, &mut later, 8).then_some(Step::Land);
        }
        Step::Water => {
            if let Some(f) = &l.fields {
                let mirror = mirror.map(|m| m.0.clone());
                water::spawn(&mut commands, root, &map, f, &l.weather, &l.palette, mirror, &server, &mut s.meshes, &mut s.waters);
            }
        }
        Step::Wind(from) => {
            again = nursery.set_wind(l.made.order.wind, &mut s.foliage, from, 3).then_some(Step::Wind(from + 3));
        }
        Step::Plants(near, from) => {
            let list = if near { &map.plants } else { &l.made.far };
            // Most of those far away are only a card.
            let to = (from + if near { 6 } else { 30 }).min(list.len());
            nursery.plant(&mut commands, root, (&map, &list[from..to]), &q, near, &mut l.far);
            again = (to < list.len()).then_some(Step::Plants(near, to));
            if again.is_none() && !near {
                let all: Vec<_> = std::mem::take(&mut l.far).sheets().map(|w| Step::Wood(Box::new(w))).collect();
                all.into_iter().rev().for_each(|w| l.steps.push_front(w));
            }
        }
        Step::Wood(wood) => wood.spawn(&mut commands, root, &nursery.papers, &s.meshes, &mut later),
        Step::Sites(from) => again = yard.build(&mut commands, root, &map, from, 1).then_some(Step::Sites(from + 1)),
        Step::Gulls => life::gulls(&mut commands, root, &map, &yard),
        Step::Light => match block_on(poll_once(&mut l.light)) {
            None => again = Some(Step::Light),
            Some(light) => {
                let Some(fields) = l.fields.clone() else { return false };
                if light.is_none() {
                    error!("no light from the sky: {} is missing", l.weather.mood.file);
                }
                eye.iter().for_each(|e| _ = commands.entity(e).remove::<sky::Lit>());
                glow.iter().for_each(|e| commands.entity(e).despawn());
                let intensity = l.weather.mood.fill;
                if let Some(light) = light.map(|i| s.images.add(i)) {
                    if dull(&q) {
                        let (diffuse_map, specular_map) = (light.clone(), light);
                        commands.spawn((sky::Glow, EnvironmentMapLight { diffuse_map, specular_map, intensity, ..default() }));
                    } else {
                        commands
                            .spawn((sky::Glow, GeneratedEnvironmentMapLight { environment_map: light, intensity, ..default() }));
                    }
                }
                let (order, weather) = (l.made.order, l.weather);
                let noise = art.noise.clone();
                let lawn = grass::Lawn::new(root, &q, &fields, &l.palette, noise, order.wind, &mut s.meshes, &mut s.grasses);
                commands.insert_resource(lawn);
                commands.insert_resource(Loaded { order, map, root, weather, fields });
                commands.remove_resource::<Laying>();
            }
        },
    }
    let more = again.is_some();
    if let Some(step) = again {
        l.steps.push_front(step);
    }
    more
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
    if let Some(s) = map.hole.sun {
        return s as f32;
    }
    let mid = map.land.axis().at(map.length() * 0.5);
    let sea = |x: f64| map.land.spot(mid + glam::DVec2::new(x, 0.0)).shore;
    if sea(160.0) < sea(-160.0) { -128.0 } else { 128.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_course_that_is_gone_is_told() {
        let order = Order { course: 99, hole: 0, pin: 0, wind: Vec2::ZERO, sky: None };
        assert!(make(order, true).is_err_and(|e| e.contains("no longer here")));
    }
}
