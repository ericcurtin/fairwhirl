// SPDX-License-Identifier: Apache-2.0
//! Special effects for good shots. They listen to what happens in play and only draw: no ball, card or wait depends on
//! them, and the next shot ends them.

mod ink;
mod show;
#[cfg(test)]
mod tests;
mod word;

use crate::{
    app::{Book, Mode, Play, Profile, Round, Screen, Stage},
    camera::{Eye, lens},
    director,
    fx::{Strip, empty, flat, glow},
    play::{Game, Live, Moment, rival},
    quality::{Quality, SOFTWARE, Tier},
};
use bevy::{
    input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest},
    prelude::*,
    transform::TransformSystems,
};
use fairwhirl_core::{
    Club, Ground, Rng, Surface,
    bests::Size,
    flight::BallEvent,
    swing::Contact,
    wow::{self, Bird, Feat, Row, Shot, Step, Verdict},
};
use serde::{Deserialize, Serialize};
use show::{Act, Look, Piece, Place, Tail, Trail, Way};
use std::{collections::HashMap, sync::atomic::Ordering, time::Duration};

/// The setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wild {
    #[default]
    Full,
    Some,
    Off,
}

impl Wild {
    pub const ALL: [Wild; 3] = [Wild::Full, Wild::Some, Wild::Off];

    pub fn label(self) -> &'static str {
        match self {
            Wild::Full => "Wild",
            Wild::Some => "Some",
            Wild::Off => "Off",
        }
    }
}

pub struct WowPlugin;

impl Plugin for WowPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Wow>()
            .add_systems(Startup, (setup, word::setup))
            .add_systems(Update, hear.run_if(in_state(Screen::Play)))
            .add_systems(OnExit(Screen::Play), end)
            .add_systems(PostUpdate, (draw, word::write).before(TransformSystems::Propagate));
    }
}

/// The mesh with all of it.
#[derive(Component)]
struct Sparkle;

struct Show {
    pieces: Vec<Piece>,
    /// The way of a putt.
    path: Vec<Vec3>,
    age: f32,
    /// Seconds since something else began.
    ending: Option<f32>,
}

/// Seconds in which a show goes when the next shot begins.
const GOING: f32 = 0.3;

impl Show {
    fn new(pieces: Vec<Piece>) -> Self {
        Self { pieces, path: vec![], age: 0.0, ending: None }
    }
    fn over(&self) -> bool {
        self.ending.is_some_and(|t| t >= GOING) || self.pieces.iter().all(|p| self.age >= p.wait + p.life)
    }
}

/// What the golfer gets as soon as the camera turns to them.
struct Encore {
    v: Verdict,
    variant: usize,
    tint: Vec3,
    seed: u32,
}

/// Which variants were the last ones.
#[derive(Default)]
struct Last {
    strike: [Option<usize>; 2],
    trail: [Option<usize>; 2],
    result: [Option<usize>; 4],
}

#[derive(Resource)]
pub struct Wow {
    shows: Vec<Show>,
    tail: Option<Tail>,
    encore: Option<Encore>,
    last: Last,
    words: word::Last,
    pub(crate) word: Option<word::Word>,
    rows: HashMap<u64, Row>,
    /// How good the strike of the ball in the air was, until it has come down.
    flying: Option<Step>,
    /// It has come down on short grass.
    rolls: bool,
    /// The flag goes mad for so many seconds.
    gust: f32,
    rng: Rng,
    /// A demo wants just this variant.
    pub(crate) fixed: Option<usize>,
}

impl Default for Wow {
    fn default() -> Self {
        Self {
            shows: vec![],
            tail: None,
            encore: None,
            last: default(),
            words: default(),
            word: None,
            rows: default(),
            flying: None,
            rolls: false,
            gust: 0.0,
            rng: Rng::new(0xB1_6F1A5),
            fixed: None,
        }
    }
}

impl Wow {
    /// A comic word is there, so nothing else has to be said.
    pub fn speaks(&self) -> bool {
        self.word.is_some()
    }
    /// Metres a second by which the flag thinks the wind has grown.
    pub fn gust(&self) -> f32 {
        if self.gust > 0.0 { 13.0 } else { 0.0 }
    }
    fn finish(&mut self) {
        for s in &mut self.shows {
            s.ending.get_or_insert(0.0);
        }
        self.encore = None;
        self.gust = 0.0;
    }
    #[cfg(test)]
    pub fn running(&self) -> usize {
        self.shows.iter().filter(|s| s.ending.is_none()).count()
    }
}

fn end(mut w: ResMut<Wow>) {
    let rng = w.rng.fork(1);
    *w = Wow { rng, fixed: w.fixed, ..default() };
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    // In front of the sea, which is as see-through, and kilometres wide.
    let paint = glow(Color::WHITE, Some(images.add(ink::sheet())), 9000.0);
    commands.spawn((Sparkle, Mesh3d(meshes.add(empty())), MeshMaterial3d(mats.add(paint)), flat()));
}

fn level(v: Vec3, or: Vec3) -> Vec3 {
    v.with_y(0.0).normalize_or(or)
}

/// The shot that has just ended, as the judge wants it.
fn told(g: &Game, r: &Round, l: &Live) -> Option<Shot> {
    let turn = g.whose;
    let play = g.play(turn);
    let s = play.shots.last()?;
    let pin = g.map.pin;
    let score = play.score();
    Some(Shot {
        club: s.club,
        contact: l.said,
        from: s.from,
        end: s.end,
        outcome: s.outcome,
        before: (l.before.x - pin.x).hypot(l.before.z - pin.y),
        left: s.left,
        total: s.total,
        usual: g.bag(turn).total(s.club, 1.0),
        over: play.finished.filter(|_| r.plan.mode == Mode::Stroke).map(|_| (score, score as i32 - play.facts.par as i32)),
    })
}

#[derive(bevy::ecs::system::SystemParam)]
struct Out<'w, 's> {
    sounds: MessageWriter<'w, Play>,
    rumble: MessageWriter<'w, GamepadRumbleRequest>,
    pads: Query<'w, 's, Entity, With<Gamepad>>,
    director: ResMut<'w, director::Director>,
}

impl Out<'_, '_> {
    fn shake(&mut self, me: &Profile, step: Step) {
        let n = step as usize;
        if !me.settings.calm {
            self.director.jolt([0.0, 0.25, 0.5, 0.8][n]);
        }
        if me.settings.rumble {
            for gamepad in &self.pads {
                self.rumble.write(GamepadRumbleRequest::Add {
                    gamepad,
                    duration: Duration::from_millis([90, 200, 420, 800][n]),
                    intensity: GamepadRumbleIntensity { weak_motor: 0.5 + 0.15 * n as f32, strong_motor: 0.2 + 0.25 * n as f32 },
                });
            }
        }
    }
}

/// Decides what there is to see.
fn hear(
    mut w: ResMut<Wow>,
    mut moments: MessageReader<Moment>,
    game: Option<Res<Game>>,
    round: Option<Res<Round>>,
    (me, book, time): (Res<Profile>, Res<Book>, Res<Time>),
    eye: Query<&Transform, With<Eye>>,
    mut out: Out,
) {
    let w = &mut *w;
    let wild = me.settings.wild;
    let (Some(g), Some(r), Ok(eye)) = (game, round, eye.single()) else {
        moments.clear();
        return;
    };
    if wild == Wild::Off {
        moments.clear();
        if w.shows.is_empty() && w.tail.is_none() && w.word.is_none() && w.rows.is_empty() {
            return;
        }
        let rng = w.rng.fork(1);
        *w = Wow { rng, fixed: w.fixed, ..default() };
        return;
    }
    if matches!(g.stage, Stage::Loading | Stage::Flyover | Stage::Aim | Stage::Swing) {
        w.finish();
        // The camera stands somewhere else already.
        w.shows.clear();
        w.tail = None;
    }
    let some = wild == Wild::Some;
    let ball = g.ball(r.turn);
    let pin = Vec3::new(g.map.pin.x as f32, g.map.height(g.map.pin.x, g.map.pin.y) as f32, g.map.pin.y as f32);
    for m in moments.read() {
        // The rival has his own fans.
        if rival::his(&r) {
            continue;
        }
        let (turn, holed) = (g.whose.min(r.players.len() - 1), matches!(m, Moment::Rest { .. }));
        let who = &r.players[if holed { turn } else { r.turn }];
        let (red, green, blue) = book.golfer(&who.golfer).colour;
        let tint = Color::srgb_u8(red, green, blue).to_linear().to_vec3() * 1.15 + Vec3::splat(0.12);
        let seed = w.rng.next_u64() as u32;
        let view = level(*eye.forward(), Vec3::NEG_Z);
        let mut place =
            Place { ball, pin, ahead: level(g.aim_dir(), view), across: level(*eye.right(), Vec3::X), view, tint, seed };
        // Words have their own games: points, metres, and the numbers of a launch monitor.
        let silent = some || r.contest.is_some();
        match *m {
            Moment::Setup => {
                w.finish();
                w.tail = None;
                w.flying = None;
            }
            Moment::Strike { club, contact, at, .. } => {
                w.finish();
                (w.word, w.tail, w.flying, w.rolls) = (None, None, None, false);
                // Every player sees other ones, and so does the same one tomorrow.
                w.rng = w.rng.fork(time.elapsed().as_nanos() as u64);
                let heat = w.rows.get(&who.who).map_or(0.0, |r| r.heat());
                let step = wow::strike(club, contact);
                if club != Club::Putter && contact.is_good() && !some && (step.is_some() || heat > 0.0) {
                    let n = step.map_or(0, |s| s as usize).min(1);
                    let v = w.fixed.unwrap_or_else(|| wow::another(3, w.last.trail[n], &mut w.rng));
                    w.last.trail[n] = Some(v);
                    w.tail = Some(Tail {
                        kind: Trail::of(step.unwrap_or(Step::Good), v),
                        hoops: step >= Some(Step::Pure),
                        heat,
                        tint,
                        seed,
                    });
                }
                let Some(step) = step else { continue };
                w.flying = Some(step);
                let n = step as usize;
                let v = w.fixed.unwrap_or_else(|| wow::another(show::STRIKES, w.last.strike[n], &mut w.rng));
                w.last.strike[n] = Some(v);
                place.ball = at;
                let mut pieces = show::struck(if some { Step::Good } else { step }, heat > 0.0 && !some, v, &place);
                if some {
                    pieces.truncate(1);
                }
                w.shows.push(Show::new(pieces));
                out.sounds.write(Play(["wow_pop", "wow_boom"][n]));
                out.shake(&me, step);
                if !silent && !r.bare() {
                    w.word = Some(w.words.strike(step, contact, &mut w.rng));
                }
            }
            Moment::Ball { event: BallEvent::Bounce { surface, .. }, at } => {
                let Some(step) = w.flying.take() else { continue };
                if matches!(surface, Surface::Green | Surface::Fringe | Surface::Fairway | Surface::FirstCut) {
                    w.rolls = true;
                    w.shows.push(Show::new(show::landed(step, at.xz().distance(pin.xz()), &Place { ball: at, ..place })));
                }
            }
            Moment::Ball { event: BallEvent::Pin, at } if g.live.as_ref().is_some_and(|l| l.said >= Contact::Good) => {
                w.shows.push(Show::new(show::clanged(&Place { ball: at, ..place })));
                w.gust = 2.0;
            }
            Moment::Rest { .. } => {
                w.flying = None;
                w.word = None;
                let Some((l, shot)) = g.live.as_ref().and_then(|l| Some((l, told(&g, &r, l)?))) else { continue };
                // The boats have their own fireworks.
                if g.bout.goal.is_some() {
                    continue;
                }
                let row = w.rows.entry(who.who).or_default();
                let lit = row.add(&shot);
                // The strike has had its own show.
                let Some(full) = wow::judge(&shot).filter(|v| v.feat != Feat::Struck || v.bird.is_some()) else { continue };
                let Some(v) = (if some { show::modest(full) } else { Some(full) }) else { continue };
                let n = v.step as usize;
                let variant = w.fixed.unwrap_or_else(|| wow::another(show::RESULTS, w.last.result[n], &mut w.rng));
                w.last.result[n] = Some(variant);
                debug!("{v:?}, variant {variant}");
                place.ball = l.pos();
                let pieces = show::result(&v, variant, &place);
                w.gust = if shot.left < 12.0 && !me.settings.calm { show::length(&v) } else { 0.0 };
                // A record has its own voice and its own words.
                let quiet = g.cheer.is_some_and(|s| s > Size::Short);
                if !quiet {
                    noise(&mut out.sounds, &v, &pieces);
                    out.shake(&me, v.step);
                    if !silent {
                        w.word = Some(w.words.result(&v, lit, &mut w.rng));
                    }
                    if lit {
                        out.sounds.write(Play("wow_fire"));
                    }
                }
                w.encore = (!some).then_some(Encore { v, variant, tint, seed });
                let mut show = Show::new(pieces);
                if shot.club == Club::Putter {
                    show.path.clone_from(&l.path);
                }
                w.shows.push(show);
            }
            Moment::Cheer(s) if s > Size::Short => w.word = None,
            Moment::Freed => w.word = None,
            _ => {}
        }
    }
    w.gust -= time.delta_secs();
}

/// One sound for the step, and one for who flies by.
fn noise(sounds: &mut MessageWriter<Play>, v: &Verdict, pieces: &[Piece]) {
    sounds.write(Play(["wow_pop", "wow_boom", "wow_super", "wow_mega"][v.step as usize]));
    let has = |f: fn(&Act) -> bool| pieces.iter().any(|p| f(&p.act));
    if has(|a| matches!(a, Act::Fountain(..))) {
        sounds.write(Play("wow_fountain"));
    }
    let guest = match v.bird {
        Some(Bird::Birdie) => "wow_birds",
        Some(Bird::Eagle | Bird::Albatross) => "wow_screech",
        Some(Bird::HoleInOne) => "wow_oink",
        None if has(|a| matches!(a, Act::Parade(ink::PIG, _))) => "wow_oink",
        None if has(|a| matches!(a, Act::Saucer)) => "wow_saucer",
        None if has(|a| matches!(a, Act::Parade(ink::DUCK, _))) => "wow_quack",
        None => return,
    };
    sounds.write(Play(guest));
}

/// How many bits this device may draw.
fn share(q: &Quality) -> f32 {
    match q.tier {
        _ if q.plain || SOFTWARE.load(Ordering::Relaxed) => 0.2,
        Tier::Lowest => 0.3,
        Tier::Low => 0.5,
        _ => 1.0,
    }
}

/// All of it in one mesh, drawn anew in each frame that has some.
fn draw(
    mut w: ResMut<Wow>,
    (game, round): (Option<Res<Game>>, Option<Res<Round>>),
    (me, q, time, hud, director): (Res<Profile>, Res<Quality>, Res<Time>, Res<crate::app::Hud>, Res<director::Director>),
    eye: Query<(&Transform, &Projection), With<Eye>>,
    mut mesh: Query<(&Mesh3d, &mut Visibility), With<Sparkle>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Ok((mesh, mut vis)) = mesh.single_mut() else { return };
    let (Some(g), Some(r), Ok((eye, view))) = (game, round, eye.single()) else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let w = &mut *w;
    let dt = if hud.paused { 0.0 } else { time.delta_secs() };
    for s in &mut w.shows {
        s.age += dt;
        if let Some(t) = &mut s.ending {
            *t += dt;
        }
    }
    w.shows.retain(|s| !s.over());
    let ground = |x: f32, z: f32| g.map.height(x as f64, z as f64) as f32;
    if let Some(at) = hud.hips.filter(|_| director.on_golfer() && matches!(g.stage, Stage::Rest | Stage::HoleOver))
        && let Some(e) = w.encore.take()
    {
        let view = level(at - eye.translation, Vec3::NEG_Z);
        let place = Place { ball: at, pin: at, ahead: view, across: view.cross(Vec3::Y), view, tint: e.tint, seed: e.seed };
        w.shows.push(Show::new(show::encore(&e.v, e.variant, &place, &ground)));
    }
    let waits = matches!(g.stage, Stage::Aim | Stage::Swing) && me.settings.wild == Wild::Full && !rival::his(&r);
    let heat = r.players.get(r.turn).and_then(|p| w.rows.get(&p.who)).map_or(0.0, |r| r.heat());
    let fire = waits && heat > 0.0;
    let tail = w.tail.and_then(|t| {
        let way = way(&g)?;
        // On its way down to the flag it gets hot.
        let heat = match way.0[..] {
            [.., a, b] if b.y < a.y => {
                ((45.0 - b.xz().distance(g.map.pin.as_vec2())) / 30.0).clamp(0.0, 1.0) * if t.hoops { 1.0 } else { 0.4 }
            }
            _ => 0.0,
        };
        Some((Tail { heat: t.heat.max(heat), ..t }, way))
    });
    if w.shows.is_empty() && tail.is_none() && !fire {
        vis.set_if_neq(Visibility::Hidden);
        return;
    }
    vis.set_if_neq(Visibility::Visible);
    let look = Look {
        eye: eye.translation,
        right: *eye.right(),
        up: *eye.up(),
        half: lens(view).map_or(Vec2::splat(0.4), |l| Vec2::new(l.aspect_ratio, 1.0) * (l.fov * 0.5).tan()),
        few: share(&q),
        calm: me.settings.calm,
        ball: clock(&g).map(|(l, now)| if g.stage == Stage::Replay { director::at_time(l, now) } else { l.pos() }),
        ground: &ground,
    };
    // The trail begins at the ball.
    let bare = Look { ball: None, ..look };
    let mut s = Strip::default();
    // The sky is behind everything, and what lies on the grass under all that flies.
    let layer = |a: &Act| match a {
        Act::Heaven => 0,
        Act::Ring(_) | Act::Target | Act::Path => 1,
        _ => 2,
    };
    let all = || w.shows.iter().flat_map(|s| s.pieces.iter().map(move |p| (s, p)));
    for n in 0..3 {
        for (show, p) in all().filter(|(_, p)| layer(&p.act) == n) {
            let gone = show.ending.map_or(0.0, |t| t / GOING).min(1.0);
            show::draw(p, show.age, gone, &show.path, &look, &mut s);
        }
        if n == 1
            && let Some((t, (pts, times, down))) = &tail
        {
            show::trail(&Way { pts, times, down: *down }, t, &bare, &mut s);
            if w.rolls
                && let Some((pts, fade)) = rolled(&g)
            {
                show::rolled(&pts, fade, t, &bare, &mut s);
            }
        }
    }
    if let (Some((_, (_, _, down))), Some(ball)) = (&tail, look.ball)
        && *down > 0.0
    {
        let fade = if g.stage == Stage::Rest { 1.0 - g.clock / 1.2 } else { 1.0 };
        show::mark(ball, *down, fade.max(0.0), &look, &mut s);
    }
    if fire {
        show::embers(g.ball(r.turn), heat, time.elapsed_secs(), &look, &mut s);
    }
    if let Some(mut m) = meshes.get_mut(&mesh.0) {
        s.fill(&mut m);
    }
}

/// The time of the shot that is on the screen.
fn clock(g: &Game) -> Option<(&Live, f32)> {
    match g.stage {
        Stage::Replay => Some((&g.tape.as_ref()?.live, g.clock - 0.8)),
        Stage::Flight | Stage::Rest => g.live.as_ref().map(|l| (l, l.time())),
        _ => None,
    }
}

/// The way of the ball since it came down, and how much of it is still to be seen.
fn rolled(g: &Game) -> Option<(Vec<Vec3>, f32)> {
    let (l, now) = clock(g)?;
    let (from, to) = [l.land_time as f32, now].map(|t| l.times.partition_point(|x| *x < t)).into();
    let mut pts = l.path.get(from..to)?.to_vec();
    pts.push(if g.stage == Stage::Replay { director::at_time(l, now) } else { l.pos() });
    (now > l.land_time as f32).then_some((pts, if g.stage == Stage::Rest { 1.0 - g.clock / 1.2 } else { 1.0 }))
}

/// Where the ball has been in the air, and for how long it is down.
fn way(g: &Game) -> Option<(Vec<Vec3>, Vec<f32>, f32)> {
    let (l, now) = clock(g)?;
    let (land, rest) = (l.land_time as f32, if g.stage == Stage::Rest { g.clock } else { 0.0 });
    let t = now.min(land);
    let n = l.times.partition_point(|x| *x < t);
    let (mut pts, mut times) = (l.path[..n].to_vec(), l.times[..n].to_vec());
    pts.push(if now > land {
        l.land.as_vec3()
    } else if g.stage == Stage::Replay {
        director::at_time(l, now)
    } else {
        l.pos()
    });
    times.push(t);
    (now > 0.0).then_some((pts, times, (now - land).max(0.0) + rest))
}
