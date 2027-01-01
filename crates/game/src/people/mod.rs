// SPDX-License-Identifier: Apache-2.0
//! Golfers, the caddie and the crowd: who is on screen and what they do.

pub mod act;
mod body;
mod caddie;
mod cloth;
#[cfg(test)]
mod cover;
pub mod cut;
#[cfg(test)]
mod drill;
#[cfg(test)]
mod feelings;
#[cfg(test)]
mod flesh;
#[cfg(test)]
mod framing;
mod gallery;
#[cfg(test)]
mod gate;
mod girth;
mod going;
pub mod grip;
#[cfg(test)]
mod joints;
pub mod moves;
mod pals;
pub mod rig;
#[cfg(test)]
mod sand;
mod score;
mod show;
pub mod sitter;
pub mod skin;
mod stances;
mod style_aria;
mod style_b;
mod style_c;
mod style_d;
mod style_e;
mod style_f;
#[cfg(test)]
mod teeth;
pub mod watch;

use crate::{
    app::{Book, Hud, Profile, Round, Screen, Stage},
    camera::{Eye, Front},
    director::Director,
    play::{Feeling, Game, Moment, Motion, SLAP, club_model},
    quality::Quality,
    world::{
        Loaded,
        kit::{Body, Kit, Person},
        sites::Yard,
    },
};
use bevy::{
    camera::{
        primitives::Aabb,
        visibility::{NoAutoAabb, NoFrustumCulling, VisibilitySystems},
    },
    gltf::Gltf,
    light::NotShadowCaster,
    math::Affine3A,
    mesh::{VertexAttributeValues, morph::MorphWeights, skinning::SkinnedMesh},
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use fairwhirl_content::golfers::SwingStyle;
use fairwhirl_core::{BallEvent, Club, Ground, Surface, bests::Size, round::Outcome};
use moves::{Habit, Make, PHONE, Stance, THROW, Watch};
use rig::{FACE, Pose, Skeleton, Solved};
use std::collections::{BTreeSet, VecDeque};

pub struct PeoplePlugin;

impl Plugin for PeoplePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((act::ActPlugin, style_b::StylePlugin, MaterialPlugin::<skin::SkinMaterial>::default()))
            .init_resource::<Mood>()
            .init_resource::<Crew>()
            .add_systems(Startup, fetch)
            .add_systems(Update, (cast, wake, skin::dress, gloves, react, outline).chain())
            .add_systems(PostUpdate, bound.after(TransformSystems::Propagate).before(VisibilitySystems::CheckVisibility))
            .add_systems(
                PostUpdate,
                (gallery::stand, act, caddie::show_bag, style_c::tools, relieve, style_d::tricks)
                    .chain()
                    .after(crate::director::direct)
                    .before(TransformSystems::Propagate),
            );
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Who {
    /// Index into the round's players.
    Golfer(usize),
    /// On show in the menus.
    Model,
    Caddie,
    Fan {
        seed: u32,
    },
}

/// Somebody on show who goes as soon as the next one stands there.
#[derive(Component)]
pub struct Leaving;

/// Somebody who waits out of sight until all of them can be drawn, and for how many frames that was so.
#[derive(Component, Default)]
pub struct Arriving(pub u32);

#[derive(Component)]
pub struct Actor {
    pub who: Who,
    pub id: String,
    pub style: SwingStyle,
    skel: Option<Skeleton>,
    bones: Vec<Entity>,
    faces: Vec<Entity>,
    pose: Option<Pose>,
    club: Option<(String, Entity)>,
    /// The club is out of the hands: thrown, or swapped for the flagstick.
    without: bool,
    /// Where the hands let go of it.
    let_go: Option<Transform>,
    /// Where the free hand let go of a ball.
    tossed: Option<Vec3>,
    phone: Option<Entity>,
    stance: Option<Stance>,
    /// The same body, still being measured.
    fitting: Option<Task<Fit>>,
    /// How they stand with every club.
    stances: Vec<Stance>,
    /// The same, still being worked out, one for each club.
    suits: Vec<Task<Stance>>,
    hair: [(Vec2, Vec2); 2],
    cloth: cloth::Cloth,
    /// Stands on the ground beside the caddie.
    bag: Option<Entity>,
    /// When somebody on show came.
    since: Option<f32>,
    /// On the way to the ball.
    going: going::Going,
    /// How they stood when the shot was over.
    stood: Option<Pose>,
    /// And when the caddie came over, with where their hand is as the two meet.
    met: Option<(Pose, Vec3)>,
    /// Where a caddie aims to meet it.
    aim: Option<Vec3>,
    /// The cap that can come off, with where it was in the hand that took it.
    cap: Option<(Entity, Option<Affine3A>)>,
    /// How much higher the ground is where they have gone since, metres.
    higher: f32,
    last: Vec3,
    blink: f32,
    skip: u8,
    spot: Option<gallery::Spot>,
    caddie: Option<caddie::Caddie>,
    manner: act::Manner,
    habit: Habit,
    girth: girth::Girth,
    /// Their own clock, so that no two keep step. It stops while somebody swings.
    clock: f32,
    /// Came with the golfer.
    own: bool,
    /// A ball to play with.
    spare: Option<Entity>,
    gear: style_b::Carried,
}

/// A body that knows how thick it is, none if its bones are unknown.
type Fit = Option<(Skeleton, girth::Girth)>;

fn suited(club: Club, putter: &str, style: SwingStyle, skel: &Skeleton) -> Stance {
    let mut s = Stance::new(club, putter, skel.size, style);
    s.suit(skel);
    s
}

impl Actor {
    /// Built, and can move.
    pub fn stands(&self) -> bool {
        self.skel.is_some()
    }
    /// Looks for the stance with every club, beside the game: one of them takes a phone more than a frame.
    fn try_clubs(&mut self, putter: &str, skel: &Skeleton) {
        self.suits = Club::ALL
            .into_iter()
            .map(|club| {
                let (putter, style, skel) = (putter.to_string(), self.style, skel.clone());
                AsyncComputeTaskPool::get().spawn(async move { suited(club, &putter, style, &skel) })
            })
            .collect();
    }
    fn is_fan(&self) -> bool {
        matches!(self.who, Who::Fan { .. })
    }
    /// Nothing is left to find out about them.
    fn ready(&self) -> bool {
        self.skel.is_some() && self.suits.iter().all(Task::is_finished)
    }
    /// The stance that suits them with a club. It takes a phone two pictures to find, so others work on it,
    /// and there is none before they are done.
    fn stand_with(&mut self, club: Club, putter: &str, skel: &Skeleton) -> Option<Stance> {
        let (done, open) = std::mem::take(&mut self.suits).into_iter().partition::<Vec<_>, _>(Task::is_finished);
        self.suits = open;
        self.stances.extend(done.into_iter().map(block_on));
        let found = self.stances.iter().find(|s| s.club == club).copied();
        if found.is_none() && self.suits.is_empty() {
            self.try_clubs(putter, skel);
        }
        found
    }
    /// Starts from a calm stance at a new place.
    pub fn afresh(&mut self) {
        (self.pose, self.since, self.cloth) = (None, None, default());
    }
    pub fn new(who: Who, id: &str, style: SwingStyle) -> Self {
        Self {
            who,
            id: id.into(),
            style,
            skel: None,
            bones: vec![],
            faces: vec![],
            pose: None,
            club: None,
            without: false,
            let_go: None,
            tossed: None,
            phone: None,
            stance: None,
            fitting: None,
            stances: vec![],
            suits: vec![],
            hair: default(),
            cloth: default(),
            bag: None,
            since: None,
            going: default(),
            stood: None,
            met: None,
            aim: None,
            cap: None,
            higher: 0.0,
            last: Vec3::ZERO,
            blink: 1.0,
            skip: 0,
            spot: None,
            caddie: None,
            manner: default(),
            habit: default(),
            girth: default(),
            clock: if let Who::Fan { seed } = who { (seed % 1000) as f32 * 0.031 } else { 0.0 },
            own: false,
            spare: None,
            gear: default(),
        }
    }

    fn with(mut self, habit: Habit) -> Self {
        self.habit = habit;
        self
    }

    /// A spectator with a part to play, and something in the hand.
    fn acting(mut self, m: act::Manner, holds: Option<Entity>) -> Self {
        (self.manner, self.phone, self.own) = (m, holds, true);
        self
    }

    fn stand_at(&mut self, t: &Transform) {
        self.spot = Some(gallery::Spot::new(t));
    }
}

/// What the crowd is feeling, and for how long.
#[derive(Resource, Default)]
struct Mood {
    watch: Watch,
    left: f32,
    /// What it was before, and for how long it has been over.
    was: Watch,
    since: f32,
    /// What comes after this, and for how long.
    then: Option<(Watch, f32)>,
}

impl Mood {
    fn turn(&mut self, w: Watch, long: f32) {
        if w != self.watch {
            (self.was, self.since) = (self.watch, 0.0);
        }
        (self.watch, self.left) = (w, long);
    }
    /// Nobody claps or looks up at the same moment as everybody else.
    fn of(&self, r: f32) -> Watch {
        if self.since < (r * 5.3).fract() * 0.7 { self.was } else { self.watch }
    }
}

/// Whether everybody on the hole is there and can move.
#[derive(Resource, Default)]
pub struct Crew {
    pub here: bool,
    called: bool,
    /// It is the title or a menu, where no golfer comes.
    pub none: bool,
}

fn fetch(server: Res<AssetServer>, q: Res<Quality>, mut kit: ResMut<Kit>) {
    kit.follow(&q);
    kit.load_crowd(&server);
}

/// Somebody on the way to the hole. A phone needs a whole picture to build one.
struct Guest {
    who: Who,
    id: String,
    style: SwingStyle,
    body: Body,
    at: Transform,
    habit: Habit,
}

/// Puts people on the hole when it changes.
fn cast(
    mut commands: Commands,
    round: Option<Res<Round>>,
    loaded: Option<Res<Loaded>>,
    screen: Res<State<Screen>>,
    (book, profile): (Res<Book>, Res<Profile>),
    (kit, server): (Res<Kit>, Res<AssetServer>),
    gltfs: Res<Assets<Gltf>>,
    q: Res<Quality>,
    old: Query<(Entity, &Actor)>,
    (mut done, mut guests): (Local<Option<(Entity, u64)>>, Local<VecDeque<Guest>>),
    mut crew: ResMut<Crew>,
) {
    let playing = *screen.get() == Screen::Play;
    let Some(l) = loaded else { return };
    let key = (l.root, if playing { round.as_ref().map_or(0, |r| r.id) } else { 0 });
    if *done == Some(key) {
        for _ in 0..if crate::bundle::lean() { 1 } else { 2 } {
            let Some(g) = guests.pop_front() else { break };
            // Behind the loading picture players are drawn too, so their shaders are ready.
            let actor = Actor::new(g.who, &g.id, g.style).with(g.habit);
            let e = commands.spawn((actor, g.body, g.at, Visibility::default(), ChildOf(l.root))).id();
            // The slap shot keeps his own bag at hand, to kick.
            if g.who == Who::Caddie
                && g.id != "moss_v3"
                && let Some(bag) = kit.models.get("props/golf_bag").and_then(|h| gltfs.get(h)?.default_scene.clone())
            {
                let bag = commands.spawn((WorldAssetRoot(bag), BAG, Visibility::default(), ChildOf(e))).id();
                let mut man = Actor::new(g.who, &g.id, g.style);
                man.bag = Some(bag);
                commands.entity(e).try_insert(man);
            }
            if guests.is_empty() {
                (crew.called, crew.none) = (playing, !playing);
            }
        }
        return;
    }
    *crew = Crew::default();
    guests.clear();
    let body = |id: &str| kit.person(&server, &gltfs, id);
    // Nobody comes before all are here.
    if playing && let Some(round) = &round {
        let all = round.players.iter().map(|p| book.golfer(&p.golfer));
        let names: BTreeSet<_> = all.flat_map(|g| [profile.settings.worn(g), g.caddie.as_str()]).collect();
        kit.seat(names.len());
        if names.into_iter().map(body).filter(|p| matches!(p, Person::Coming)).count() > 0 {
            return;
        }
    }
    let _t = crate::pace::took("cast");
    *done = Some(key);
    for (e, a) in &old {
        if a.who != Who::Model {
            commands.entity(e).try_despawn();
        }
    }
    let mut put = |who: Who, id: &str, model: &str, style: SwingStyle, at: Transform, habit: Habit| {
        if let Some(body) = body(model).here() {
            guests.push_back(Guest { who, id: id.to_string(), style, body, at, habit });
        }
    };
    if playing && let Some(round) = &round {
        let mut caddies = vec![];
        for (i, p) in round.players.iter().enumerate() {
            let g = book.golfer(&p.golfer);
            put(Who::Golfer(i), &g.id, profile.settings.worn(g), g.style, Transform::default(), default());
            if !caddies.contains(&g.caddie) {
                caddies.push(g.caddie.clone());
            }
        }
        for c in &caddies {
            put(Who::Caddie, c, c, SwingStyle::Smooth, Transform::default(), default());
        }
    }
    let crowd: Vec<String> = {
        let mut v: Vec<_> = kit.models.keys().filter_map(|k| k.strip_prefix("people/fan_")).map(|s| format!("fan_{s}")).collect();
        v.sort();
        v
    };
    if !crowd.is_empty() {
        let mut there: Vec<(glam::DVec3, usize, Habit)> = vec![];
        for (i, p) in l.map.people.iter().enumerate() {
            if (i as f32 * 0.618).fract() > q.crowd {
                continue;
            }
            let at = Transform::from_translation(p.pos.as_vec3())
                .with_rotation(Quat::from_rotation_y(std::f32::consts::PI - p.turn as f32 + (p.seed % 97) as f32 * 0.008 - 0.4))
                .with_scale(Vec3::splat(0.96 + (p.seed % 13) as f32 * 0.007));
            // Neighbours never look the same, nor stand alike.
            let near: Vec<_> = there.iter().filter(|o| o.0.distance(p.pos) < 4.0).collect();
            let twin = |l: &usize| near.iter().filter(|o| o.1 == *l).map(|o| o.0.distance(p.pos)).fold(f64::MAX, f64::min);
            let looks = (0..crowd.len()).map(|n| (i * 5 + n) % crowd.len()).rev().max_by(|a, b| twin(a).total_cmp(&twin(b)));
            let looks = looks.unwrap_or(0);
            let habit = Habit::of(i, p.seed, |h| near.iter().all(|o| o.2 != h || o.0.distance(p.pos) > 2.6));
            there.push((p.pos, looks, habit));
            let id = &crowd[looks];
            put(Who::Fan { seed: p.seed }, id, id, SwingStyle::Smooth, at, habit);
        }
    }
    if guests.is_empty() {
        (crew.called, crew.none) = (playing, !playing);
    }
}

/// Finds the bones once a model has been built.
fn wake(
    mut commands: Commands,
    mut actors: Query<(Entity, &mut Actor)>,
    kids: Query<&Children>,
    names: Query<(&Name, &Transform)>,
    morphs: Query<&MorphWeights>,
    skins: Query<(&Mesh3d, &SkinnedMesh)>,
    meshes: Res<Assets<Mesh>>,
    (mut crew, book): (ResMut<Crew>, Res<Book>),
    (mut fits, mut making): (Local<HashMap<String, Fit>>, Local<HashMap<String, Task<Fit>>>),
) {
    let _t = crate::pace::took("wake");
    if crew.called && !crew.here && actors.iter().all(|(_, a)| a.ready()) {
        crew.here = true;
    }
    // Reading a body takes a while too: one in a frame.
    let mut begun = false;
    for (root, mut a) in &mut actors {
        if a.skel.is_some() {
            continue;
        }
        // The same people stand in many places.
        let fan = a.is_fan();
        if fan && let Some(done) = making.get_mut(&a.id).and_then(|t| block_on(poll_once(t))) {
            making.remove(&a.id);
            fits.insert(a.id.clone(), done);
        }
        let fit = if fan { fits.get(&a.id).cloned() } else { a.fitting.as_mut().and_then(|t| block_on(poll_once(t))) };
        if fit.is_none() && (begun || a.fitting.is_some() || fan && making.contains_key(&a.id)) {
            continue;
        }
        let Some(start) = kids.iter_descendants(root).find(|e| names.get(*e).is_ok_and(|n| n.0.as_str() == "pelvis")) else {
            continue;
        };
        let mut list = Vec::new();
        let mut bones = Vec::new();
        let mut todo = vec![(start, None)];
        while let Some((e, parent)) = todo.pop() {
            let Ok((name, t)) = names.get(e) else { continue };
            list.push((name.to_string(), parent, *t));
            bones.push(e);
            let me = list.len() - 1;
            if let Ok(c) = kids.get(e) {
                todo.extend(c.iter().map(|c| (c, Some(me))));
            }
        }
        let Some(fit) = fit else {
            // How thick everybody is takes a phone longer than a frame, so it is measured beside the game.
            begun = true;
            // Of the gloves only one is worn, and both hands are there bare.
            let glove = |e: &Entity| names.get(*e).is_ok_and(|n| n.0.starts_with("glove_"));
            let parts = kids.iter_descendants(root).filter(|e| fan || !glove(e)).filter_map(|e| skins.get(e).ok());
            let parts = parts.filter_map(|(m, s)| Some((meshes.get(&m.0)?, s)));
            let pool = AsyncComputeTaskPool::get();
            if fan {
                let parts = parts.filter_map(|(m, s)| Some((points(m, s, &bones, usize::MAX), m.indices()?.iter().collect())));
                let parts: Vec<(_, Vec<usize>)> = parts.collect();
                let work = async move {
                    let mut skel = Skeleton::new(&list)?;
                    let faces = |i: &[usize]| i.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>();
                    let dense: Vec<_> = parts.iter().flat_map(|(at, i)| girth::fill(at, faces(i).into_iter())).collect();
                    skel.wear(&dense);
                    let g = girth::Girth::new(&skel, &dense, &list);
                    Some((skel, g))
                };
                making.insert(a.id.clone(), pool.spawn(work));
            } else {
                let caddie = matches!(a.who, Who::Caddie);
                let skin: Vec<_> = if caddie { vec![] } else { parts.flat_map(|(m, s)| points(m, s, &bones, 5000)).collect() };
                if skin.is_empty() && !caddie {
                    warn!("{} cannot be measured, the club may touch the body", a.id);
                }
                let splits = a.style == SwingStyle::SlapShot && !caddie;
                a.fitting = Some(pool.spawn(async move {
                    let mut skel = Skeleton::new(&list)?;
                    if !caddie {
                        skel.wear(&skin);
                    }
                    if splits {
                        skel.split_hands();
                    }
                    Some((skel, default()))
                }));
            }
            continue;
        };
        let Some((skel, girth)) = fit else {
            error!("{} has an unknown skeleton", a.id);
            commands.entity(root).try_despawn();
            continue;
        };
        (a.fitting, a.girth) = (None, girth);
        if let Who::Golfer(_) = a.who {
            let putter = &book.golfer(&a.id).putter;
            a.try_clubs(putter, &skel);
        }
        a.skel = Some(skel);
        a.bones = bones;
        a.faces = kids.iter_descendants(root).filter(|e| morphs.get(*e).is_ok_and(|m| m.weights().len() == FACE.len())).collect();
        // A cap goes along with the head by a joint of its own.
        let hat = kids.iter_descendants(root).find(|e| skins.contains(*e) && names.get(*e).is_ok_and(|n| n.0.starts_with("hat")));
        let head = a.bones.iter().copied().find(|e| names.get(*e).is_ok_and(|n| n.0.as_str() == "head"));
        if let (Who::Caddie, Some(hat), Some(head)) = (a.who, hat, head)
            && let Ok((_, skin)) = skins.get(hat)
        {
            let cap = commands.spawn((Transform::default(), Name::new("cap"), ChildOf(head))).id();
            let joints = skin.joints.iter().map(|j| if *j == head { cap } else { *j }).collect();
            commands.entity(hat).try_insert(SkinnedMesh { inverse_bindposes: skin.inverse_bindposes.clone(), joints });
            a.cap = Some((cap, None));
        }
        if !matches!(a.who, Who::Fan { .. }) {
            for e in kids.iter_descendants(root).filter(|e| skins.contains(*e)) {
                // Until its first box is known it is drawn in any case.
                commands.entity(e).try_insert((NoFrustumCulling, NoAutoAabb));
                // Their shadow lies within that of the head.
                let phone: &[&str] = if crate::bundle::lean() { &["band", "glasses", "moustache"] } else { &[] };
                let small = |n: &Name| ["brows", "lashes", "eyes", "mouth"].iter().chain(phone).any(|s| n.starts_with(s));
                if names.get(e).is_ok_and(|n| small(n.0)) {
                    commands.entity(e).try_insert(NotShadowCaster);
                }
            }
        }
    }
}

/// The glove belongs on the hand that leads the swing. Its model has one for each hand, and both hands bare.
fn gloves(profile: Res<Profile>, mut was: Local<bool>, new: Query<(), Added<Name>>, mut parts: Query<(&Name, &mut Visibility)>) {
    let left = profile.settings.left_handed;
    if new.is_empty() && *was == left {
        return;
    }
    *was = left;
    for (name, mut vis) in &mut parts {
        let on = match name.as_str() {
            "glove_l" | "bare_r" => !left,
            "glove_r" | "bare_l" => left,
            _ => continue,
        };
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// How strongly each corner follows its bones. Phones keep this in fewer bytes.
fn full(weights: &VertexAttributeValues) -> Option<Vec<[f32; 4]>> {
    match weights {
        VertexAttributeValues::Float32x4(w) => Some(w.clone()),
        VertexAttributeValues::Unorm16x4(w) => Some(w.iter().map(|w| w.map(|x| x as f32 / 65535.0)).collect()),
        _ => None,
    }
}

/// About `many` points of the skin at rest, each with the bone it follows most.
fn points(mesh: &Mesh, skin: &SkinnedMesh, bones: &[Entity], many: usize) -> Vec<(Vec3, usize)> {
    let (Some(at), Some(VertexAttributeValues::Uint16x4(joints)), Some(weights)) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()),
        mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX),
        mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT),
    ) else {
        return vec![];
    };
    let Some(weights) = full(weights) else { return vec![] };
    let ids: Vec<Option<usize>> = skin.joints.iter().map(|e| bones.iter().position(|b| b == e)).collect();
    let step = at.len() / many + 1;
    (0..at.len())
        .step_by(step)
        .filter_map(|i| {
            let most = (0..4).max_by(|a, b| weights[i][*a].total_cmp(&weights[i][*b]))?;
            Some((Vec3::from(at[i]), (*ids.get(joints[i][most] as usize)?)?))
        })
        .collect()
}

/// The one before leaves when the next one is there.
fn relieve(mut commands: Commands, all: Query<(Entity, &Actor, &Transform, &Visibility, Has<Leaving>), Without<Arriving>>) {
    let there =
        all.iter().any(|(_, a, t, v, gone)| !gone && a.who == Who::Model && *v != Visibility::Hidden && t.translation.y < BOOTH);
    for (e, _, _, v, gone) in &all {
        if gone && (there || *v == Visibility::Hidden) {
            commands.entity(e).try_despawn();
        }
    }
}

/// Portraits are taken above this height.
const BOOTH: f32 = 4000.0;

/// Metres around the hip that a golfer or caddie never leaves, whatever they do.
const REACH: f32 = 1.6;

/// The engine cannot tell where a body is that bones move, so it draws it always. But the caddie waits behind the
/// camera most of the time, and he alone is a tenth of all corners of a picture.
fn bound(
    mut commands: Commands,
    actors: Query<(Entity, &Actor)>,
    kids: Query<&Children>,
    places: Query<&GlobalTransform>,
    mut skins: Query<(Entity, &GlobalTransform, Option<&mut Aabb>), With<SkinnedMesh>>,
) {
    for (root, a) in actors.iter().filter(|(_, a)| !a.is_fan() && a.skel.is_some()) {
        let Some(hip) = a.bones.first().and_then(|b| places.get(*b).ok()) else { continue };
        for e in kids.iter_descendants(root) {
            let Ok((e, t, mine)) = skins.get_mut(e) else { continue };
            let own = t.affine().inverse();
            // For a comparison nobody is left out.
            let all = crate::world::detail::FINEST.load(std::sync::atomic::Ordering::Relaxed);
            let half = if all { 1e4 } else { REACH } / t.scale().min_element().max(1e-3);
            let new = Aabb { center: own.transform_point3(hip.translation()).into(), half_extents: Vec3::splat(half).into() };
            match mine {
                Some(mut b) => *b = new,
                None => _ = commands.entity(e).try_insert(new).try_remove::<NoFrustumCulling>(),
            }
        }
    }
}

/// The crowd follows the play.
fn react(mut moments: MessageReader<Moment>, mut mood: ResMut<Mood>, time: Res<Time>) {
    let dt = time.delta_secs();
    (mood.left, mood.since) = (mood.left - dt, mood.since + dt);
    if mood.left <= 0.0 {
        let (w, long) = mood.then.take().unwrap_or((Watch::Idle, 0.0));
        mood.turn(w, long);
    }
    for m in moments.read() {
        let (w, t) = match m {
            Moment::Strike { club, contact, .. } if *club != Club::Putter => {
                mood.turn(Watch::Track, 0.35);
                mood.then = Some((if contact.is_good() { Watch::Clap } else { Watch::Track }, 2.8));
                continue;
            }
            Moment::Ball { event: BallEvent::Splash, .. } => (Watch::Gasp, 2.2),
            Moment::Ball { event: BallEvent::Holed, .. } => (Watch::Cheer, 4.5),
            Moment::Rest { outcome: Outcome::Water | Outcome::OutOfBounds, .. } => (Watch::Groan, 2.6),
            Moment::Rest { feeling: Feeling::Thrilled, .. } => (Watch::Cheer, 4.0),
            Moment::Rest { feeling: Feeling::Pleased, .. } => (Watch::Clap, 3.4),
            Moment::Rest { feeling: Feeling::Calm, outcome, .. } if *outcome != Outcome::InPlay => (Watch::Clap, 2.4),
            Moment::Cheer(s) if *s > Size::Short => (Watch::Cheer, crate::party::length(*s) + 0.4),
            Moment::Setup => (Watch::Idle, 0.1),
            _ => continue,
        };
        mood.turn(w, t);
        mood.then = None;
    }
}

/// Where the golfer is on screen, with everything arms and hair have reached lately.
fn outline(
    (game, round, time): (Option<Res<Game>>, Option<Res<Round>>, Res<Time>),
    mut hud: ResMut<Hud>,
    (eye, front): (Query<(&Camera, &GlobalTransform), With<Eye>>, Query<&Camera, With<Front>>),
    actors: Query<(&Actor, &GlobalTransform, &Visibility)>,
    bones: Query<&GlobalTransform>,
    mut last: Local<Option<(Rect, Vec3, Stage)>>,
) {
    let find = |who: Who| actors.iter().find(|(a, _, v)| a.who == who && **v != Visibility::Hidden);
    let shape = |a: &Actor| {
        let (c, t) = eye.single().ok()?;
        let scale = front.single().ok()?.logical_target_size()? / c.logical_target_size()?;
        let spot = |p: Vec3| Some(c.world_to_viewport(t, p).ok()? * scale);
        let all = a.bones.iter().filter_map(|b| Some(bones.get(*b).ok()?.translation()));
        // Bones run inside the skin.
        let across = t.right() * 0.10;
        let points = all.flat_map(|p| [p + across, p - across, p + Vec3::Y * 0.13, p]).filter_map(spot);
        points.map(|p| Rect::from_corners(p, p)).reduce(|a, b| a.union(b))
    };
    hud.hips = round.as_ref().and_then(|r| {
        let (a, ..) = find(Who::Golfer(r.turn))?;
        Some(bones.get(*a.bones.get(a.skel.as_ref()?.hips())?).ok()?.translation())
    });
    hud.helper = find(Who::Caddie).map(|(_, t, _)| t.translation());
    hud.face = round.as_ref().and_then(|r| {
        let (a, ..) = find(Who::Golfer(r.turn))?;
        let (c, t) = eye.single().ok()?;
        let scale = front.single().ok()?.logical_target_size()? / c.logical_target_size()?;
        let (head, up) = a.skel.as_ref()?.crown();
        let head = bones.get(*a.bones.get(head)?).ok()?;
        // Chin to crown, and hair that stands up.
        let balls = [(0.08, 0.13), (0.30, 0.08)].map(|(high, wide)| (head.translation() + head.rotation() * up * high, wide));
        let points = balls.into_iter().flat_map(|(p, w)| [t.right() * w, t.left() * w, t.up() * w, t.down() * w].map(|o| p + o));
        let on = points.filter_map(|p| Some(c.world_to_viewport(t, p).ok()? * scale));
        on.map(|p| Rect::from_corners(p, p)).reduce(|a, b| a.union(b))
    });
    let now = || {
        let (g, turn) = (game?, round?.turn);
        let (a, at, _) = find(Who::Golfer(turn))?;
        let (rect, (_, t)) = (shape(a)?, eye.single().ok()?);
        Some((rect, at.affine().inverse().transform_point3(t.translation()), g.stage))
    };
    let now = now();
    *last = match (now, *last) {
        // The same view: it draws back slowly, so that a waving arm keeps its room.
        (Some((r, eye, stage)), Some((old, was, before))) if eye.distance(was) < 0.05 && stage == before => {
            let k = (-time.delta_secs() * 0.25).exp();
            let ease = |a: Vec2, b: Vec2| a.lerp(b, k);
            Some((r.union(Rect { min: ease(r.min, old.min), max: ease(r.max, old.max) }), eye, stage))
        }
        (now, _) => now,
    };
    hud.golfer = last.map(|l| l.0);
    hud.caddie = find(Who::Caddie).and_then(|a| shape(a.0));
}

/// How a club is drawn: at an end of the grip, turned, with the target side.
fn club_place(s: &Solved, left: bool) -> Transform {
    Transform { translation: s.grip, rotation: s.club, scale: Vec3::new(1.0, 1.0, if left { -1.0 } else { 1.0 }) * s.fit }
}

/// Where the hand of somebody who came over has to go for the other one, all in their own measure.
fn aim_at(p: &pals::Pair, a: &mut Actor, skel: &Skeleton, ground: impl Fn(Vec3) -> f32, left: bool) -> Vec3 {
    let mirror = |v: Vec3| if left { Vec3::new(-v.x, v.y, v.z) } else { v };
    let there = pals::Pair { t: pals::MEETS, ..*p }.place(skel.size);
    let turn = Quat::from_rotation_y(there.1.x.atan2(there.1.z));
    let hands = mirror(turn.inverse() * (p.hands - there.0.with_y(ground(there.0)))) / skel.size;
    *a.aim.get_or_insert_with(|| p.aim(hands, skel))
}

fn act(
    mut commands: Commands,
    game: Option<Res<Game>>,
    round: Option<Res<Round>>,
    book: Res<Book>,
    profile: Res<Profile>,
    loaded: Option<Res<Loaded>>,
    yard: Option<Res<Yard>>,
    mood: Res<Mood>,
    (time, director): (Res<Time>, Res<Director>),
    eye: Query<(&Transform, &Projection), (With<Eye>, Without<Actor>)>,
    mut actors: Query<(Entity, &mut Actor, &mut Transform, &mut Visibility)>,
    mut parts: Query<&mut Transform, (Without<Actor>, Without<Eye>)>,
    mut morphs: Query<&mut MorphWeights>,
    (mut shown, mut pair): (Local<HashMap<Entity, bool>>, Local<Option<pals::Pair>>),
    own: Res<style_b::Own>,
) {
    let (Some(l), Some(yard), Ok((eye, lens))) = (loaded, yard, eye.single()) else { return };
    let dt = time.delta_secs().min(0.1);
    let t = time.elapsed_secs();
    let left = profile.settings.left_handed;
    let ground = |p: Vec3| l.map.height(p.x as f64, p.z as f64) as f32;
    // Whoever comes first in this frame takes the one of the frame before.
    let mut met = pair.take();
    let other = game.as_ref().zip(round.as_ref()).and_then(|(g, r)| act::other(g, r, profile.settings.calm, left));
    let other = other.filter(|_| director.on_golfer());
    let caddies = actors.iter().filter(|a| matches!(a.1.who, Who::Caddie));
    let sizes: Vec<_> = caddies.filter_map(|a| Some((a.1.id.clone(), a.1.skel.as_ref()?.size))).collect();
    for (root, mut a, mut place, mut vis) in &mut actors {
        let Some(skel) = a.skel.take() else { continue };
        let k = skel.size;
        let far = place.translation.distance(eye.translation);
        let mut want;
        let mut rate = 8.0;
        let mut club: Option<Club> = None;
        let was = place.translation;
        let mut off = false;
        let mut show_phone = false;
        let mut thrown: Option<f32> = None;
        let mut spare: Option<act::Spare> = None;
        let mut wrestles = false;
        a.gear.mood = None;
        match a.who {
            // The other one of a match has come over.
            Who::Golfer(i) if let Some(o) = other.as_ref().filter(|o| o.who == i && o.meets.is_none_or(|t| t > 0.0)) => {
                let (at, to, turn);
                if let (Some(_), Some(p)) = (o.meets, &met) {
                    ((at, to), turn) = (p.place(k), 0.0);
                    (want, rate) = (p.caddie(aim_at(p, &mut a, &skel, ground, false), k), 34.0);
                } else {
                    (want, rate, turn) = act::answers(a.style, o, round.as_ref().map_or(0, |r| r.hole as u32));
                    ((at, to), club) = ((o.at, o.front), Some(Club::Putter));
                }
                let turn = Quat::from_rotation_y(to.x.atan2(to.z) + turn);
                *place = Transform::from_translation(at.with_y(ground(at))).with_rotation(turn);
                *vis = Visibility::Inherited;
            }
            Who::Golfer(i) => {
                let (Some(g), Some(round)) = (&game, &round) else {
                    a.skel = Some(skel);
                    continue;
                };
                let on = i == round.turn && (!round.bare() || crate::eyes::comes(g, round));
                if *vis != if on { Visibility::Inherited } else { Visibility::Hidden } {
                    *vis = if on { Visibility::Inherited } else { Visibility::Hidden };
                }
                if !on {
                    // The next turn starts afresh.
                    (a.pose, a.aim) = (None, None);
                    a.going.stop();
                    a.skel = Some(skel);
                    continue;
                }
                let replay = g.stage == Stage::Replay;
                let shot = if replay { g.tape.as_ref().map(|t| &t.live) } else { g.live.as_ref() };
                let (ball, heading, c) = match shot {
                    Some(s) => (s.before.as_vec3(), s.heading, s.club),
                    None => (g.play(round.turn).ball.as_vec3(), g.heading, g.club),
                };
                club = Some(c);
                let mut st = match a.stance {
                    Some(s) if s.club == c => s,
                    _ => {
                        let putter = &book.golfer(&a.id).putter;
                        let Some(s) = a.stand_with(c, putter, &skel) else {
                            a.skel = Some(skel);
                            continue;
                        };
                        a.stance = Some(s);
                        s
                    }
                };
                let f = Vec3::new(heading.sin() as f32, 0.0, -heading.cos() as f32);
                let r = Vec3::new(-f.z, 0.0, f.x);
                let turn = if left { Mat3::from_cols(-f, Vec3::Y, -r) } else { Mat3::from_cols(f, Vec3::Y, r) };
                let turn = Quat::from_mat3(&turn);
                let mirror = |v: Vec3| if left { Vec3::new(-v.x, v.y, v.z) } else { v };
                let mut at = ball - turn * mirror(st.ball) * k;
                at.y = ground(at);
                st.ball.y = (ball.y - at.y) / k;
                st.tee = if shot.is_none_or(|s| s.from == Surface::Tee) && c != Club::Putter {
                    crate::play::tee_lift(c) as f32
                } else {
                    0.0
                };
                let motion = if replay {
                    let t = g.clock - 0.8;
                    let p = shot.map_or(1.0, |s| s.power as f32);
                    if st.slaps() && t < 0.0 {
                        Motion::Down(-t, p)
                    } else if t < -0.45 {
                        Motion::Back((p + 0.02) * ((g.clock / 0.35).min(1.0)))
                    } else if t < 0.0 {
                        Motion::Flick(1.0 + t / 0.45, p)
                    } else {
                        Motion::Through(t, p)
                    }
                } else {
                    g.body()
                };
                // Nobody slides over the course: at another ball the pose starts afresh.
                if at.distance(was) > 1.0 {
                    a.pose = None;
                    a.going.stop();
                }
                (want, rate) = swing_pose(&st, a.style, motion, t);
                style_c::habit(&st, motion, t, &mut want);
                let under = |p: Vec3| (ground(at + turn * mirror(p) * k) - at.y) / k;
                let calm = profile.settings.calm;
                let scene = act::scene(a.style, g, round, st.ball, under).filter(|_| !calm);
                if let Some((score, s, place)) = scene {
                    let now = a.pose.map_or_else(moves::hold_club, |p| if left { p.mirror() } else { p });
                    let from = *a.stood.get_or_insert(place.map_or(now, |at| moves::hold_club().with(|p| p.root = at)));
                    (want, rate) = score.at(a.style, s, &from);
                    a.going.stop();
                } else if let Some((p, s)) = act::before(a.style, g, round, st.ball, want, under).filter(|_| !calm) {
                    (want, spare, rate) = (p, s, 14.0);
                    a.going.stop();
                } else if !replay {
                    let now = a.pose.map(|p| if left { p.mirror() } else { p });
                    (want, rate) = a.going.go(&st, motion, t, now.as_ref(), (want, rate), dt);
                    act::calms(a.style, g, round, &mut want);
                }
                if let (Motion::Address, Some((turn, face))) = (motion, director.gaze) {
                    (want.look, want.face) = (Quat::from_rotation_y(-turn.to_radians()) * Vec3::X, face);
                }
                if let Motion::Feel(f, since) = motion {
                    let (n, mut s) = (g.way, act::felt(g, round, since));
                    let acting = act::acting(round, profile.settings.calm, f);
                    let full = acting == act::Acting::Full;
                    if let Some(c) = cut::away(a.style, f, n).filter(|_| director.aside.is_some()) {
                        s = cut::waits(c, s);
                    }
                    a.gear.mood = Some((f, s));
                    let now = a.pose.map_or_else(moves::hold_club, |p| if left { p.mirror() } else { p });
                    let from = *a.stood.get_or_insert(now);
                    (want, rate) = match acting {
                        act::Acting::Full => score::feels(a.style, f, s, n, &from),
                        act::Acting::Little => {
                            (moves::little(a.style, f, s).with(|p| p.root_yaw += score::CAMERA), moves::settle(s))
                        }
                        act::Acting::No => (moves::hold_club().with(|p| p.root_yaw += score::CAMERA), moves::settle(s)),
                    };
                    let style = a.style;
                    let end = act::meets(a.style, g, round, profile.settings.calm, left).filter(|_| f == Feeling::Thrilled);
                    let end = end.map(|end| act::felt(g, round, since) - end).filter(|_| other.is_none());
                    if let Some(t) = other.as_ref().and_then(|o| o.meets).or(end).filter(|t| *t > 0.0) {
                        let pal = sizes.iter().find(|p| p.0 == book.golfer(&round.players[round.turn].golfer).caddie);
                        let pal = pal.filter(|_| other.is_none()).map_or(1.0, |p| p.1);
                        let how = pals::Meet::of(round.players[round.turn].felt[f as usize] + n, pal);
                        let (from, hand) = *a.met.get_or_insert_with(|| (now, pals::hands(how, style, &skel, &now)));
                        (want, rate) = how.golfer().at(a.style, t, &from);
                        pals::eye_to_eye(&mut want, k, t);
                        let out = |p: Vec3| turn * mirror(p);
                        let [to, front] = pals::ways().map(out);
                        let hands = at + out(hand);
                        met = Some(pals::Pair { how, t, at: at + out(from.root.with_y(0.0)) * k, to, front, hands });
                        *pair = met;
                    } else {
                        a.met = None;
                    }
                    if full && a.style == SwingStyle::Elegant && f == Feeling::Pleased && n % 3 == 2 {
                        (want, spare) = show::autograph(s);
                        want.root_yaw += score::CAMERA;
                    }
                    wrestles = act::wrestles(a.style, g, round, &director, profile.settings.calm);
                    if wrestles {
                        // He is at it when the camera comes to him.
                        want = show::wrestle((since - 1.1).max(0.0)).with(|p| p.root_yaw += score::CAMERA);
                    }
                    if full && a.style == SwingStyle::Elegant && f == Feeling::Calm {
                        show_phone = (PHONE.0..PHONE.1).contains(&s);
                    }
                    if full && !wrestles && moves::hurls(a.style, f, n) && s > THROW.0 {
                        thrown = Some(s - THROW.0);
                    }
                }
                if scene.is_none() && !matches!(motion, Motion::Feel(..)) {
                    (a.stood, a.met) = (None, None);
                }
                // Eyes on the ball once it is away.
                if let (Motion::Through(s, _), Some(l)) = (motion, shot)
                    && s > 0.25
                    && scene.is_none()
                {
                    let p = if replay { crate::director::at_time(l, g.clock - 0.8) } else { l.pos() };
                    let to = turn.inverse() * (p - at - Vec3::Y * 1.5 * k);
                    let to = mirror(Quat::from_rotation_y(-want.root_yaw.to_radians()) * to.normalize_or(Vec3::X));
                    want.look = want.look.lerp(to, ((s - 0.25) * 3.0).min(1.0));
                }
                if left {
                    want = want.mirror();
                }
                place.translation = at;
                place.rotation = turn;
            }
            Who::Caddie => {
                let (Some(g), Some(round)) = (&game, &round) else {
                    a.skel = Some(skel);
                    continue;
                };
                let (ball, heading) = match &g.live {
                    Some(s) => (s.before.as_vec3(), s.heading),
                    None => (g.play(round.turn).ball.as_vec3(), g.heading),
                };
                let f = Vec3::new(heading.sin() as f32, 0.0, -heading.cos() as f32);
                let line = caddie::Line::new(ball, f, left);
                let mine = book.golfer(&round.players[round.turn].golfer).caddie == a.id;
                if !mine || other.is_some() || round.bare() && !crate::eyes::comes(g, round) {
                    a.caddie = None;
                    *vis = Visibility::Hidden;
                    a.skel = Some(skel);
                    continue;
                }
                let me = a.caddie.get_or_insert_with(caddie::Caddie::new);
                let shown = director.on_golfer() || matches!(g.stage, Stage::Replay | Stage::HoleOver);
                let does = me.go(g, &line, round.turn, shown, director.aspect, dt);
                me.place(&mut place, ground);
                if let Some(p) = director.friend {
                    // Turned to the camera.
                    let to = (eye.translation - p).with_y(0.0).normalize_or(Vec3::Z);
                    *place =
                        Transform::from_translation(p.with_y(ground(p))).with_rotation(Quat::from_rotation_y(to.x.atan2(to.z)));
                }
                if met.is_none() {
                    a.aim = None;
                }
                if let Some(p) = &met {
                    let (at, to) = p.place(k);
                    *place =
                        Transform::from_translation(at.with_y(ground(at))).with_rotation(Quat::from_rotation_y(to.x.atan2(to.z)));
                    if was.distance(place.translation) > 1.0 {
                        a.pose = None;
                    }
                }
                let praise =
                    act::praises(g, round, profile.settings.calm, left).filter(|_| director.on_golfer() && director.aspect > 1.2);
                if let Some((at, to)) = praise {
                    *place =
                        Transform::from_translation(at.with_y(ground(at))).with_rotation(Quat::from_rotation_y(to.x.atan2(to.z)));
                    if was.distance(place.translation) > 1.0 {
                        a.pose = None;
                    }
                }
                let at = place.translation;
                let beside = met.is_none() && (director.friend.is_some() || praise.is_some() || does == caddie::Does::Waits);
                let ok = !beside
                    || !matches!(l.map.surface(at.x as f64, at.z as f64), Surface::Water | Surface::Sand)
                        && (at.y - ball.y).abs() < 1.2
                        && l.map.leaves(at.as_dvec3() + glam::DVec3::Y) <= 0.0;
                *vis = if ok { Visibility::Inherited } else { Visibility::Hidden };
                // The bag stays where he waits. Nothing lies about on a green.
                if let Some(e) = a.bag
                    && let Ok(mut b) = parts.get_mut(e)
                {
                    *b = BAG;
                    if left {
                        b.translation.x = -b.translation.x;
                        b.rotation = b.rotation.inverse();
                    }
                    if !beside {
                        let p = line.at(caddie::WAIT);
                        b.translation = place.rotation.inverse() * (p.with_y(ground(p)) - at);
                    }
                    b.scale = Vec3::splat(if caddie::bag_lies(&l.map, place.transform_point(b.translation)) { 1.0 } else { 0.0 });
                }
                let away = g.live.as_ref().map(|s| s.pos());
                let watch = match (g.motion, g.stage) {
                    (Motion::Feel(Feeling::Thrilled | Feeling::Record, _), _) => Watch::Cheer,
                    (Motion::Feel(Feeling::Pleased, _), _) => Watch::Clap,
                    (Motion::Feel(Feeling::Furious, _), _) => Watch::Groan,
                    (_, Stage::Flight) => Watch::Track,
                    _ if does == caddie::Does::Points => Watch::Point,
                    _ => Watch::Idle,
                };
                let away = away.filter(|_| director.friend.is_none());
                let face = away.unwrap_or(ball - line.side * 0.8 + Vec3::Y * 1.3);
                let look = place.rotation.inverse() * (face - at - Vec3::Y * 1.45).normalize_or(Vec3::Z);
                if director.friend.is_some() && a.clock == 0.0 {
                    a.pose = None;
                }
                a.clock = if director.friend.is_some() { a.clock + dt } else { 0.0 };
                want = beside_bag(watch, t, look, place.rotation.inverse() * f, beside, k);
                if watch == Watch::Point && l.order.wind.length() > WINDY {
                    pals::holds_cap(&mut want, usize::from((place.rotation.inverse() * f).x > 0.0), t);
                }
                if praise.is_some()
                    && let Motion::Feel(_, s) = g.motion
                {
                    let bag = caddie::bag_lies(&l.map, at);
                    want = pals::praise(s, bag, k);
                    if left {
                        want = want.mirror();
                    }
                    rate = 22.0;
                }
                if director.friend.is_some() && a.cap.is_some() {
                    (want, off) = pals::cap_off(a.clock);
                    rate = 22.0;
                }
                if let Some(p) = &met {
                    want = p.caddie(aim_at(p, &mut a, &skel, ground, left), k);
                    if left {
                        want = want.mirror();
                    }
                    rate = 34.0;
                } else if let caddie::Does::Walks(s) = does {
                    gallery::walk(&mut want, s);
                    // Quick enough for the feet to stand where they are put, but no arm falls like a stone.
                    rate = 34.0;
                    if let Some(old) = &a.pose {
                        want.hands = old.follow(&want, 16.0, dt).hands;
                    }
                }
            }
            Who::Fan { seed } => {
                if far > 260.0 {
                    a.skel = Some(skel);
                    continue;
                }
                let every = if far > 90.0 {
                    5
                } else if far > 45.0 {
                    3
                } else {
                    1
                };
                if a.spot.is_none() {
                    a.spot = Some(gallery::Spot::new(&place));
                }
                let turn = round.as_ref().map_or(0, |r| r.turn);
                let mut walks = None;
                if let Some(s) = &mut a.spot {
                    walks = s.follow(game.as_deref(), turn, dt);
                    s.place(&mut place, ground);
                }
                // Whoever is out of the picture stands still, and starts afresh when seen again.
                if !in_sight(eye, lens, place.translation) {
                    a.pose = None;
                    a.skel = Some(skel);
                    continue;
                }
                a.skip = (a.skip + 1) % every;
                if a.skip != 0 {
                    a.skel = Some(skel);
                    continue;
                }
                rate = 7.0 * every as f32;
                let r = (seed % 1000) as f32 / 1000.0;
                let near = game.as_ref().zip(round.as_ref()).map(|(g, r)| g.ball(r.turn));
                let look = near.map_or(Vec3::Z, |b| {
                    (place.rotation.inverse() * (b - place.translation - Vec3::Y * 1.5)).normalize_or(Vec3::Z)
                });
                // Not everyone reacts, and not at once.
                let still = game.as_ref().is_some_and(|g| g.stage == Stage::Swing);
                if !still {
                    a.clock += dt * every as f32;
                }
                let mood = if still { Watch::Idle } else { mood.of(r) };
                let watch = if !still && (r * 7.3).fract() < 0.12 { Watch::Track } else { mood };
                let habit = if walks.is_some() && !a.habit.films() { Habit::Loose } else { a.habit };
                want = moves::bystander(watch, a.clock, r, habit, &a.girth, look);
                act::join(&mut want, a.manner, mood, a.phone.is_some(), &a.girth, a.clock);
                show_phone = true;
                if let Some(s) = walks {
                    gallery::walk(&mut want, s);
                }
            }
            Who::Model => {
                // A slow frame does not swallow the entrance.
                let since = a.since.map_or(0.0, |s| s + dt.min(0.05));
                a.since = Some(since);
                (want, rate) = show::on_show(a.style, since, profile.settings.calm);
                if matches!(a.style, SwingStyle::Punch | SwingStyle::Clockwork | SwingStyle::Aria) {
                    a.gear.mood = style_b::mood_b(a.style, since, profile.settings.calm);
                }
                if let Some((yaw, face, _)) = director.posed {
                    want = moves::wait(SwingStyle::Smooth, 0.0);
                    (want.hip, want.chest, want.tilt, want.look, want.face) = (Vec3::ZERO, Vec3::ZERO, 0.0, Vec3::Z, face);
                    want.root_yaw = yaw - place.rotation.to_euler(EulerRot::YXZ).0.to_degrees();
                    (rate, a.blink) = (99.0, 2.0);
                }
                // In the portrait booth, far above the course, eyes stay level.
                else if place.translation.y > BOOTH {
                    want = sitter::sit(&a.id, a.style, place.rotation);
                } else {
                    want.look =
                        (place.rotation.inverse() * (eye.translation - place.translation - Vec3::Y * 1.5)).normalize_or(Vec3::Z);
                }
                club = book.golfers.iter().find(|g| g.id == a.id).map(|g| g.favourite);
                *vis = Visibility::Inherited;
            }
        }

        // Blinks.
        a.blink -= dt;
        if a.blink < 0.0 {
            a.blink = 2.2 + (t * 7.7).sin().abs() * 2.6;
        }
        let shut = (1.0 - ((a.blink - 0.07).abs() / 0.07)).clamp(0.0, 1.0);
        // The flag is in his hands from the start, and so is the club that comes back.
        let without = thrown.is_some() || wrestles;
        if a.without != without && thrown.is_none() {
            a.pose = None;
        }
        a.without = without;
        let fresh = a.pose.is_none();
        let mut pose = match &a.pose {
            // Far away nobody sees where a hand rests.
            old if matches!(a.who, Who::Fan { .. }) && (far < 25.0 || old.is_none()) => {
                a.girth.step(&skel, old.as_ref(), &want, rate, dt)
            }
            Some(old) if rate < 90.0 => old.follow(&want, rate, dt),
            _ => want,
        };
        // The ground under the feet where they are now, not where they are going.
        let who = a.who;
        let under = |f: &rig::Foot, off: Vec3| {
            if matches!(who, Who::Fan { .. } | Who::Model) {
                return 0.0;
            }
            let p = (pose.root + Quat::from_rotation_y(pose.root_yaw.to_radians()) * f.at) * k;
            let off = Quat::from_rotation_y(pose.root_yaw.to_radians()) * off;
            (ground(place.translation + place.rotation * (p + off)) - place.translation.y).clamp(-0.4, 0.4)
        };
        let mut feet = [0, 1].map(|s| under(&pose.feet[s], Vec3::ZERO));
        // Whoever goes a few steps goes up and down with the ground, hands and club and all.
        let goal = if a.stood.is_some() { feet[0].midpoint(feet[1]) } else { 0.0 };
        a.higher = if a.pose.is_none() { goal } else { a.higher + (goal - a.higher) * (1.0 - (-dt * 7.0).exp()) };
        feet = feet.map(|f| f - a.higher);
        let slope = [0, 1].map(|s| {
            let rise = |way: Vec3| (under(&pose.feet[s], way * 0.1) - under(&pose.feet[s], way * -0.1)) / 0.2;
            Vec2::new(rise(Vec3::X), rise(Vec3::Z)).clamp_length_max(0.6)
        });
        let mut whole = pose;
        if wrestles {
            (whole.long, whole.toe, whole.over) = (POLE, 0.05, POLE);
        } else if let Some(c) = club.filter(|_| thrown.is_none()) {
            let make = Make::of(c, &book.golfer(&a.id).putter).sized(skel.fit);
            (whole.long, whole.toe) = (make.len, if left { -make.toe } else { make.toe });
        }
        whole.face[0] = whole.face[0].max(shut);
        whole.face[1] = whole.face[1].max(shut);
        if a.id.starts_with("saige") {
            moves::drawn(&mut whole.face);
        }

        // Hair lags behind the head.
        let head =
            place.translation + Vec3::Y * 1.5 + pose.hips + Quat::from_rotation_y(pose.chest.x.to_radians()) * Vec3::Z * 0.2;
        // Hair and cloth hang still when somebody appears.
        let speed = if fresh { Vec3::ZERO } else { (head - a.last) / dt.max(1e-3) };
        a.last = head;
        let speed = if speed.length() > 12.0 { Vec3::ZERO } else { place.rotation.inverse() * speed };
        let wind = place.rotation.inverse() * Vec3::new(l.order.wind.x, 0.0, l.order.wind.y);
        let gust = 0.6 + 0.4 * (t * 1.9).sin();
        let aim = Vec2::new(-(wind.z * 0.035 * gust - speed.z * 0.22), wind.x * 0.05 * gust - speed.x * 0.22);
        let calm = if fresh { 120 } else { 1 };
        let dt = if fresh { 1.0 / 60.0 } else { dt };
        for _ in 0..calm {
            let mut to = aim.clamp(Vec2::splat(-0.9), Vec2::splat(0.9));
            for ((h, v), (pull, drag)) in a.hair.iter_mut().zip([(60.0, 7.0), (42.0, 4.0)]) {
                *v += (to - *h) * pull * dt - *v * drag * dt;
                *h = (*h + *v * dt).clamp(Vec2::splat(-1.0), Vec2::splat(1.0));
                to = *h * 1.25;
            }
        }

        let base = Transform {
            translation: pose.root * k + Vec3::Y * a.higher,
            rotation: Quat::from_rotation_y(pose.root_yaw.to_radians()),
            ..default()
        };
        let mut s = skel.go_on(&whole, &mut pose, feet, slope, a.hair.map(|h| h.0), rate, dt);
        a.pose = Some(pose);
        if !s.hem.is_empty() {
            let blow = Vec3::new(l.order.wind.x, 0.0, l.order.wind.y);
            let mut by = vec![];
            for _ in 0..calm {
                by = a.cloth.hang(&s.hem, place.mul_transform(base), blow, t, dt);
            }
            skel.sway(&mut s, &by);
        }
        if matches!(a.style, SwingStyle::Punch | SwingStyle::Clockwork | SwingStyle::Aria | SwingStyle::Still)
            && !matches!(a.who, Who::Fan { .. } | Who::Caddie)
        {
            let mut mine = std::mem::take(&mut a.gear);
            style_b::carry(&mut commands, root, &own, &mut mine, a.style, &skel, &mut s, base, left, &mut parts);
            a.gear = mine;
        }
        style_c::dress(&skel, &mut s, &whole);
        for (i, e) in a.bones.iter().enumerate() {
            if let Ok(mut b) = parts.get_mut(*e) {
                *b = if i == 0 { base * s.bones[0] } else { s.bones[i] };
            }
        }
        if let Some((e, held)) = &mut a.cap
            && let Ok(mut b) = parts.get_mut(*e)
        {
            *b = if off {
                let to = *held.get_or_insert(s.palms[1].inverse() * s.head);
                Transform::from_matrix(Mat4::from(s.head.inverse() * s.palms[1] * to))
            } else {
                *held = None;
                Transform::default()
            };
        }
        for e in &a.faces {
            if let Ok(mut m) = morphs.get_mut(*e) {
                m.weights_mut().iter_mut().zip(&whole.face).for_each(|(w, v)| *w = v.clamp(0.0, 1.0));
            }
        }

        // The club in hand.
        if let Some(c) = club {
            let name = if wrestles { "flagstick".into() } else { club_model(c, &book.golfer(&a.id).putter) };
            let name = if left { format!("{name}{}", crate::world::sites::LEFT) } else { name };
            let mut held = base * club_place(&s, left);
            if wrestles {
                held = held * Transform::from_xyz(0.0, -POLE, 0.0);
            }
            if a.club.as_ref().is_none_or(|x| x.0 != name) {
                if let Some((_, e)) = a.club.take() {
                    commands.entity(e).try_despawn();
                }
                if let Some(e) = yard.put(&mut commands, root, &name, held) {
                    a.club = Some((name, e));
                }
            }
            if let Some((_, e)) = &a.club
                && let Ok(mut b) = parts.get_mut(*e)
            {
                *b = held;
                if let Some(u) = thrown {
                    // It turns over about its middle, from where the hands let go.
                    let u = u.min(THROW.1);
                    let from = *a.let_go.get_or_insert(held);
                    let middle = Vec3::NEG_Y * 0.6 * k;
                    let start = from.transform_point(middle);
                    let dir = base.rotation * Vec3::new(0.25, 0.0, 1.0).normalize();
                    let y = (start.y + 4.6 * u - 4.9 * u * u).max(0.03);
                    b.rotation = if y > 0.05 {
                        Quat::from_axis_angle(Vec3::Y.cross(dir), u * 11.0) * from.rotation
                    } else {
                        Quat::from_rotation_arc(Vec3::NEG_Y, dir)
                    };
                    b.translation = start.with_y(y) + dir * 6.5 * u - b.rotation * (middle * b.scale);
                } else {
                    a.let_go = None;
                }
            }
        }
        let phone = a.style == SwingStyle::Elegant && !matches!(a.who, Who::Fan { .. } | Who::Caddie);
        if spare.is_some() && a.spare.is_none() {
            a.spare = yard.put(&mut commands, root, "ball", Transform::from_xyz(0.0, -9.0, 0.0));
        }
        if let Some(e) = a.spare
            && let Ok(mut b) = parts.get_mut(e)
        {
            let head = s.grip + s.club * Vec3::NEG_Y * 0.90 * s.fit;
            let hand = base.transform_point(skel.between_fingers(&s, usize::from(!left)));
            b.translation = match spare {
                Some(act::Spare::Over(h)) => base.transform_point(head) + Vec3::Y * (0.045 + h),
                Some(act::Spare::At(p)) => base.transform_point(if left { Vec3::new(-p.x, p.y, p.z) } else { p } * k),
                Some(act::Spare::Held) => hand,
                Some(act::Spare::Tossed(u)) => {
                    let from = *a.tossed.get_or_insert(hand);
                    let out = if left { 0.4 } else { -0.4 };
                    from + base.rotation * Vec3::new(out * u, 4.2 * u - 4.9 * u * u, -5.2 * u)
                }
                None => Vec3::Y * -9.0,
            };
        }
        if !matches!(spare, Some(act::Spare::Tossed(_))) {
            a.tossed = None;
        }
        let phone = phone || a.habit.films();
        if phone || a.phone.is_some() {
            if a.phone.is_none() {
                a.phone = yard.put(&mut commands, root, "phone", Transform::default());
            }
            if let Some(e) = a.phone {
                if let Ok(mut b) = parts.get_mut(e) {
                    let fan = matches!(a.who, Who::Fan { .. });
                    *b = base
                        * if a.habit.films() {
                            gallery::phone(a.habit, [0, 1].map(|i| skel.held(&s, i)))
                        } else {
                            let (f, n, wrist, long) = skel.held(&s, if left && !fan { 0 } else { 1 });
                            let turn = Mat3::from_cols(f.cross(-n).normalize_or(Vec3::X), f, -n);
                            Transform {
                                translation: wrist + f * (long * 0.95 - 0.07) + n * if fan { 0.045 } else { 0.035 },
                                rotation: Quat::from_mat3(&turn),
                                ..default()
                            }
                        };
                }
                if shown.get(&e) != Some(&show_phone) {
                    shown.insert(e, show_phone);
                    commands.entity(e).try_insert(if show_phone { Visibility::Inherited } else { Visibility::Hidden });
                }
            }
        }
        a.skel = Some(skel);
    }
}

/// Metres a second that take a cap off.
const WINDY: f32 = 3.4;
/// Half the flagstick: he holds it in the middle.
const POLE: f32 = 1.05;
/// Whether somebody at `p`, or their shadow, can be in the picture.
fn in_sight(eye: &Transform, lens: &Projection, p: Vec3) -> bool {
    // Of a shifted one so much more on both sides.
    let aside = if let Projection::Custom(_) = lens { 1.6 } else { 1.0 };
    let Some(lens) = crate::camera::lens(lens) else { return true };
    let q = eye.rotation.inverse() * (p + Vec3::Y - eye.translation);
    let high = (lens.fov * 0.5).tan();
    let near = |across: f32, k: f32| across.abs() < k * -q.z + SHADE * (1.0 + k * k).sqrt();
    q.z < SHADE && near(q.x, high * lens.aspect_ratio * aside) && near(q.y, high)
}

/// Metres a person and their shadow reach.
const SHADE: f32 = 5.0;

/// Where the bag stands beside the caddie.
const BAG: Transform = Transform {
    translation: Vec3::new(0.46, 0.0, 0.16),
    rotation: Quat::from_xyzw(0.0, 0.342_898, 0.0, 0.939_373),
    scale: Vec3::ONE,
};

/// A caddie of this size with his bag. `ahead` is the way to the hole.
fn beside_bag(watch: Watch, t: f32, look: Vec3, ahead: Vec3, bag: bool, size: f32) -> Pose {
    let mut p = moves::bystander(watch, t, if watch == Watch::Cheer { 0.55 } else { 0.31 }, Habit::Loose, &default(), look);
    if watch == Watch::Point {
        // With the arm on the side of the hole.
        let left = ahead.x > 0.0;
        if left {
            p = p.mirror();
        }
        let (hand, k) = if left { (0, 1.0) } else { (1, -1.0) };
        // Over there. There! Then a look back, whether that has been understood.
        let u = (t * 0.42).fract() * 2.4;
        let jab = [0.25f32, 0.62].iter().map(|at| 1.0 - ((u - at) / 0.13).abs().min(1.0)).fold(0.0, f32::max);
        // The camera behind the ball sees the arm end on: it leads a little across, over to the line.
        // The arm of the smallest is as low as the signs there, so it goes straight ahead and points higher.
        let (turn, up) = if size < pals::LOW { (0.20, 0.42) } else { (0.75, 0.24) };
        let across = Quat::from_rotation_y(-turn * k) * ahead;
        let to = (across + Vec3::Y * (up - 0.06 * jab)).normalize();
        p.hands[hand] = rig::Hand {
            at: Vec3::new(0.19 * k, 1.42, 0.02) + to * (0.60 + 0.06 * jab),
            // The thumb on top.
            palm: to.cross(Vec3::Y) * k,
            fingers: to,
            curl: 1.4,
            point: 1.0,
            ..default()
        };
        p.chest.x += 9.0 * k;
        p.chest.z += 3.0 * k;
        let back = moves::smooth((u - 1.05) / 0.3) * moves::smooth((2.35 - u) / 0.3);
        p.look = ahead.lerp(look, 0.15 + 0.80 * back) + Vec3::Y * 0.12 * (1.0 - back);
        p.look.y -= 0.16 * back * (1.0 - ((u - 1.7) / 0.16).abs().min(1.0));
        p.face[moves::BROWS] = 0.8 * back;
    }
    if watch == Watch::Idle && bag {
        // One hand rests on the bag.
        p.hands[0].at = Vec3::new(0.40, 1.04, 0.10);
        p.hands[0].palm = Vec3::new(0.1, -1.0, 0.0);
        p.hands[0].fingers = Vec3::new(0.6, -0.1, 0.7);
    }
    p
}

/// Pose and how fast to reach it.
fn swing_pose(st: &Stance, style: SwingStyle, m: Motion, t: f32) -> (Pose, f32) {
    if let Some(p) = style_d::swing(st, m, t).or_else(|| style_e::swing(st, m, t)).or_else(|| style_f::swing(st, m, t)) {
        return p;
    }
    match m {
        Motion::Wait => (moves::wait(style, t), 7.0),
        Motion::Address => {
            let waggle = ((t * 1.7).sin() * 0.5 + (t * 0.6).sin() * 0.5) * 0.012;
            let p = st.address().with(|p| {
                p.hips.x += waggle * 0.8;
                p.chest.x += waggle * 60.0;
                if st.club != Club::Putter {
                    p.grip.x -= waggle.abs() * 0.8;
                }
            });
            (p, 7.0)
        }
        Motion::Back(p) if st.slaps() => (st.back(p).with(|q| moves::itch(q, p, t)), 22.0),
        Motion::Back(p) => (st.back(p), 20.0),
        Motion::Flick(_, p) if st.slaps() => (st.back(p), 20.0),
        Motion::Flick(k, p) => (st.down(k * 0.8, p), 55.0),
        Motion::Down(left, p) if st.slaps() => (st.slap_down(1.0 - left / SLAP, p), 100.0),
        Motion::Down(left, p) => {
            let long = if st.club == Club::Putter { 0.14 } else { 0.09 };
            (st.down(0.8 + 0.2 * (1.0 - left / long).clamp(0.0, 1.0), p), 70.0)
        }
        Motion::Through(s, p) => (st.through(s, p), if s < 0.5 { 100.0 } else { 14.0 }),
        Motion::Feel(..) => (moves::hold_club(), 9.0),
    }
}
