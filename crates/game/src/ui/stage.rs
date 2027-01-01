// SPDX-License-Identifier: Apache-2.0
//! The scene behind the menus, and portraits of the golfers.

use super::{Desk, gallery::Gallery};
use crate::{
    app::{Book, Mode, Profile, Round, Screen, Stage},
    camera::{Eye, FOV},
    director::{Director, View, upright},
    display::PHONE,
    opening::{Act, Opening},
    people::{Actor, Arriving, Leaving, Who},
    play::Game,
    portraits::Sitting,
    room::{Body, Room},
    world::{
        Loaded, Order, Ready, Soon,
        kit::{Kit, Person, guests},
    },
};
use bevy::{
    camera::{Exposure, Hdr, RenderTarget},
    core_pipeline::tonemapping::Tonemapping,
    gltf::Gltf,
    prelude::*,
    render::render_resource::TextureFormat,
};
use fairwhirl_content::golfers::SwingStyle;
use fairwhirl_core::Ground;

pub struct StagePlugin;

impl Plugin for StagePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (scene, soon, arrive, portraits.run_if(not(resource_exists::<Sitting>))))
            .add_systems(PostUpdate, look.after(crate::room::measure).before(crate::director::direct));
    }
}

/// Where they stand in an upright picture.
pub const MIDDLE: f32 = 0.02;

/// The hole shown first: cliffs, sea and village.
const VIEW_HOLE: usize = 6;

/// Where the golfer stands on each menu, metres to the right of the tee, and how far the camera is.
pub fn place(s: Screen, act: Act) -> Option<(f32, f32)> {
    match s {
        Screen::Loading if act == Act::Golfer => place(Screen::Home, act),
        Screen::Home => Some((0.02, 4.3)),
        Screen::Golfers | Screen::Name => Some((-0.72, 4.0)),
        Screen::Results => Some((-1.25, 3.9)),
        _ => None,
    }
}

/// Whether the page after this is the one with the results. Whoever stands there gets ready now.
fn nearly_over(stage: Stage, r: &Round) -> bool {
    matches!(stage, Stage::HoleOver | Stage::Replay) && r.plan.mode == Mode::Stroke && r.done()
}

fn scene(
    mut commands: Commands,
    screen: Res<State<Screen>>,
    loaded: Option<Res<Loaded>>,
    order: Option<Res<Order>>,
    ready: Res<Ready>,
    (book, me, desk, kit): (Res<Book>, Res<Profile>, Res<Desk>, Res<Kit>),
    (game, round, opening): (Option<Res<Game>>, Option<Res<Round>>, Res<Opening>),
    (gltfs, server, soon): (Res<Assets<Gltf>>, Res<AssetServer>, Option<Res<Soon>>),
    mut shown: Local<Option<(Entity, String, Screen, Entity, f32)>>,
    mut stood: Query<&mut Transform, With<Actor>>,
    (leaving, coming): (Query<Entity, With<Leaving>>, Query<(), With<Arriving>>),
    d: Res<Director>,
) {
    let mut s = *screen.get();
    if s == Screen::Play && game.zip(round.as_ref()).is_some_and(|(g, r)| nearly_over(g.stage, r)) {
        s = Screen::Results;
    }
    // On phones the land is worked out while the pictures are still being read. Computers win no time by that,
    // and would need 200 MB more for a moment.
    let early = PHONE && s == Screen::Loading;
    if order.is_none() && soon.is_none() && (ready.0 || early) && s != Screen::Play {
        commands.insert_resource(Order { course: 0, hole: VIEW_HOLE, pin: 1, wind: Vec2::new(1.5, -2.0), sky: None });
    }
    if loaded.is_none() && soon.is_none() && early {
        // Asked for now, needed when the hole stands.
        _ = kit.person(&server, &gltfs, me.settings.worn(book.golfer(&me.golfer)));
    }
    let Some(l) = loaded else { return };
    let tall = upright(d.aspect);
    let want = place(s, opening.act).map(|(x, _)| {
        // Upright they stand in the middle.
        let x = if tall { MIDDLE } else { x };
        let id = match s {
            Screen::Golfers | Screen::Name => book.golfers[desk.golfer].id.clone(),
            Screen::Results => round.as_ref().map_or(me.golfer.clone(), |r| r.players[r.winner()].golfer.clone()),
            _ => me.golfer.clone(),
        };
        (me.settings.worn(book.golfer(&id)).to_string(), id, x)
    });
    let same = match (&*shown, &want) {
        (Some((root, id, at, ..)), Some((w, ..))) => *root == l.root && id == w && *at == s,
        (None, None) => true,
        _ => false,
    };
    if same {
        // The phone was turned.
        if let (Some(s), Some((_, _, x))) = (&mut *shown, &want)
            && s.4 != *x
            && let Ok(mut t) = stood.get_mut(s.3)
        {
            (s.4, t.translation.x) = (*x, *x);
        }
        return;
    }
    if let Some((_, was, at, e, _)) = shown.take() {
        // On the same menu somebody stands there until the next one is ready. Who is not up yet never comes.
        let stays = (at == s && want.is_some()) || want.as_ref().is_some_and(|w| w.0 == was);
        if stays && !coming.contains(e) {
            commands.entity(e).try_insert(Leaving);
        } else {
            commands.entity(e).try_despawn();
        }
    }
    let Some((worn, id, x)) = want else {
        leaving.iter().for_each(|e| commands.entity(e).try_despawn());
        return;
    };
    let Some(model) = kit.person(&server, &gltfs, &worn).here() else { return };
    let y = l.map.height(x as f64, 0.0) as f32;
    let style = book.golfer(&id).style;
    // The tallest stands further back, or his hair is out of the picture.
    let z = if style == SwingStyle::Clockwork { -0.75 } else { 0.0 };
    let at = Transform::from_xyz(x, y - DEEP, z).with_rotation(Quat::from_rotation_y(-x * 0.16 + 0.12));
    let actor = Actor::new(Who::Model, &id, style);
    let e = commands.spawn((actor, Arriving::default(), model, at, Visibility::Hidden, ChildOf(l.root))).id();
    *shown = Some((l.root, worn, s, e, x));
}

/// Somebody new is drawn this far under the ground first.
const DEEP: f32 = 200.0;

/// Brings somebody new up once no part of them is missing, and not while somebody still plays.
fn arrive(
    mut commands: Commands,
    screen: Res<State<Screen>>,
    pipes: Res<crate::pipes::Pipes>,
    mut all: Query<(Entity, &mut Arriving, &mut Actor, &mut Transform)>,
    mut frames: Local<u32>,
) {
    *frames = if all.is_empty() { 0 } else { *frames + 1 };
    for (e, mut n, mut a, mut t) in &mut all {
        n.0 = if a.stands() && pipes.waiting() == 0 && pipes.pictures() == 0 { n.0 + 1 } else { 0 };
        if *screen.get() != Screen::Play && (n.0 > 4 || (a.stands() && *frames > 240)) {
            t.translation.y += DEEP;
            a.afresh();
            commands.entity(e).try_remove::<Arriving>();
        }
    }
}

fn look(
    screen: Res<State<Screen>>,
    opening: Res<Opening>,
    loaded: Option<Res<Loaded>>,
    me: Res<Profile>,
    time: Res<Time>,
    (mut d, mut room): (ResMut<Director>, ResMut<Room>),
) {
    let s = *screen.get();
    let (Some(l), false) = (loaded, s == Screen::Play) else {
        d.menu = None;
        return;
    };
    let t = if me.settings.calm { 0.0 } else { time.elapsed_secs() };
    let y = |x: f32, z: f32| (l.map.height(x as f64, z as f64) as f32).max(0.0);
    let ground = y(0.0, 0.0);
    d.menu = Some(match place(s, opening.act) {
        Some(at) => {
            // Upright they stand in the middle, see `scene`.
            let x = if upright(d.aspect) { MIDDLE } else { at.0 };
            let foot = Vec3::new(x, y(x, 0.0), 0.0);
            let wide = d.aspect.max(0.3);
            room.fit(shown(s, at, ground, t), foot, SHOW, wide, time.delta_secs())
        }
        None => {
            // Drifts above the tee with the whole hole ahead.
            let axis = l.map.land.axis();
            let p = axis.at(l.map.length() * 0.75);
            let x = (t * 0.045).sin() * 9.0;
            let eye = Vec3::new(x, ground.max(y(x, 14.0)) + 6.5 + (t * 0.06).sin() * 0.8, 15.0);
            View { eye, look: Vec3::new(p.x as f32, y(p.x as f32, p.y as f32) + 14.0, p.y as f32), fov: FOV }
        }
    });
}

/// The room somebody on show needs, with a club, a wave and hair that stands up. A test holds it against the models.
pub const SHOW: Body = Body { left: 0.62, right: 0.78, high: 2.12, near: 0.85 };

/// The usual view of a menu with somebody who stands at `at`, as [`place`] says.
pub fn shown(s: Screen, (_, far): (f32, f32), ground: f32, t: f32) -> View {
    let a = (t * 0.21).sin() * 0.05;
    let eye = Vec3::new(a * far + 0.05, ground + 1.26 + (t * 0.17).sin() * 0.03, far);
    // Rows at the bottom are below their shoes.
    let low = if s == Screen::Results { 1.10 } else { 0.90 };
    View { eye, look: Vec3::new(0.0, ground + low, 0.0), fov: 0.66 }
}

/// Who is fetched while `shown` of `all` golfers is looked at: the next and the one before, then those further away.
/// Never so many that they push each other out.
fn near(shown: usize, all: usize) -> impl Iterator<Item = usize> {
    (1..=all).map(move |i| if i % 2 == 0 { shown + i / 2 } else { shown + all - i / 2 } % all).take(guests() - 2)
}

/// Where somebody can be chosen the others are fetched too, one after the other, so that they are there at once.
fn soon(
    screen: Res<State<Screen>>,
    (book, me, desk, kit): (Res<Book>, Res<Profile>, Res<Desk>, Res<Kit>),
    (gltfs, server): (Res<Assets<Gltf>>, Res<AssetServer>),
    coming: Query<(), With<Arriving>>,
) {
    if matches!(screen.get(), Screen::Golfers | Screen::Name) && coming.is_empty() {
        let here = |g: &fairwhirl_content::Golfer| !matches!(kit.person(&server, &gltfs, me.settings.worn(g)), Person::Coming);
        _ = near(desk.golfer, book.golfers.len()).all(|i| here(&book.golfers[i]));
    }
}

#[derive(Component)]
struct Booth;

/// Photographs everybody without a portrait in the bundle, high above the course where nothing else is.
fn portraits(
    mut commands: Commands,
    loaded: Option<Res<Loaded>>,
    book: Res<Book>,
    (kit, server): (Res<Kit>, Res<AssetServer>),
    gltfs: Res<Assets<Gltf>>,
    mut images: ResMut<Assets<Image>>,
    mut g: ResMut<Gallery>,
    old: Query<Entity, With<Booth>>,
    bones: Query<(&Name, &GlobalTransform)>,
    pipes: Res<crate::pipes::Pipes>,
    mut camera: Query<&mut Transform, (With<Booth>, With<Camera3d>)>,
    eye: Query<&Exposure, With<Eye>>,
    mut done: Local<(usize, u32)>,
    mut picture: Local<Option<(String, Handle<Image>)>>,
) {
    let (Some(l), Ok(exposure)) = (loaded, eye.single()) else { return };
    let mut all: Vec<(&str, SwingStyle)> = book.golfers.iter().map(|g| (g.worn(0), g.style)).collect();
    all.push(("bruno_v3", SwingStyle::Smooth));
    all.extend(book.golfers.iter().flat_map(|g| g.outfits.iter().skip(1).map(|o| (o.model.as_str(), g.style))));
    all.extend(book.golfers.iter().flat_map(|g| g.friends.iter().map(|f| (f.model.as_str(), SwingStyle::Smooth))));
    if done.0 == 0 && done.1 == 0 {
        for f in crate::bundle::list("people/face", ".png") {
            let id = f.trim_start_matches("people/face/").trim_end_matches(".png").to_string();
            g.faces.entry(id).or_insert_with(|| server.load(f));
        }
    }
    while all.get(done.0).is_some_and(|(id, _)| g.faces.contains_key(*id)) {
        done.0 += 1;
    }
    let Some((id, style)) = all.get(done.0) else { return };
    let up = 5000.0 + done.0 as f32 * 40.0;
    if done.1 == 0 && picture.is_none() {
        let Some(model) = kit.person(&server, &gltfs, id).here() else {
            return;
        };
        let size = 256;
        let img = images.add(Image::new_target_texture(size, size, TextureFormat::Rgba8UnormSrgb, None));
        commands.spawn((Booth, Actor::new(Who::Model, id, *style), model, Transform::from_xyz(0.0, up, 0.0), Visibility::Hidden));
        commands.spawn((
            Booth,
            Camera3d::default(),
            Hdr,
            Camera { order: -2, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
            RenderTarget::Image(img.clone().into()),
            Projection::Perspective(PerspectiveProjection { fov: 0.30, near: 0.1, far: 8.0, ..default() }),
            Transform::from_xyz(0.0, up + 1.6, 1.8),
            *exposure,
            Tonemapping::KhronosPbrNeutral,
            AmbientLight { color: Color::srgb(0.86, 0.93, 1.0), brightness: 2600.0, ..default() },
            Msaa::Sample4,
        ));
        *picture = Some((id.to_string(), img));
    }
    // Frame the head wherever it is, from the sunny side.
    let head = bones.iter().find(|(n, t)| n.as_str() == "head" && (up..up + 5.0).contains(&t.translation().y));
    if let (Some((_, head)), Ok(mut c)) = (head, camera.single_mut()) {
        let at = head.translation() + Vec3::Y * 0.085;
        let side = l.weather.to_sun().x.signum() * 0.28;
        *c = Transform::from_translation(at + Vec3::new(side, 0.02, 1.0).normalize() * 1.85).looking_at(at, Vec3::Y);
    }
    // Nothing is drawn until the shaders are ready.
    if pipes.waiting() == 0 {
        done.1 += 1;
    }
    if done.1 > 30 {
        old.iter().for_each(|e| commands.entity(e).try_despawn());
        if let Some((id, img)) = picture.take() {
            g.faces.insert(id, img);
        }
        *done = (done.0 + 1, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_others_come_from_near_to_far_and_leave_room() {
        assert_eq!(near(0, 10).take(5).collect::<Vec<_>>(), [0, 1, 9, 2, 8]);
        for all in 1..40 {
            for shown in 0..all {
                let mut who: Vec<_> = near(shown, all).collect();
                assert!(who[0] == shown && who.len() == all.min(guests() - 2));
                who.sort();
                who.dedup();
                assert!(who.len() == all.min(guests() - 2) && who.iter().all(|i| *i < all));
            }
        }
    }
}
