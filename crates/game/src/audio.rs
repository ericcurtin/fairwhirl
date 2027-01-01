// SPDX-License-Identifier: Apache-2.0
//! Effects, crowd, sea and music.

use crate::{
    app::{Hud, Play, Profile, Round, Screen, Settings, Stage},
    bundle,
    camera::Eye,
    play::{Game, Moment, Motion},
    world::Loaded,
};
use bevy::{platform::collections::HashMap, prelude::*};
use fairwhirl_core::{BallEvent, Club, Ground, Surface, round::Outcome, swing::Contact};

/// How loud each file should play, so that they sit well together.
const GAINS: &[(f32, &[&str])] = &[
    (0.25, &["roll_green"]),
    (0.3, &["power_tick"]),
    (0.35, &["crowd_murmur", "xp_tick"]),
    (0.4, &["amb_birds", "amb_wind", "swing_whoosh_soft"]),
    (0.42, &["music_play"]),
    (0.45, &["amb_breeze", "bounce_turf", "ui_move"]),
    (0.5, &["amb_sea", "music_tense", "swing_whoosh", "ui_back", "ui_toggle"]),
    (0.55, &["applause_small", "land_green", "music_menu", "music_result", "ui_select"]),
    (0.6, &["box_bell", "hit_putt", "referee_whistle", "ui_tick"]),
    (0.65, &["aww", "groan", "ui_go"]),
    (0.7, &["club_clatter", "gasp_ooh", "land_turf", "leaves_rustle", "music_title", "perfect_strike", "ring_closed"]),
    (0.75, &["land_sand"]),
    (
        0.8,
        &[
            "achievement",
            "applause_big",
            "hit_iron_sand",
            "hit_wedge",
            "hit_wedge_rough",
            "hit_wedge_sand",
            "land_stone",
            "level_up",
            "pin_clank",
            "record",
            "sting_birdie",
            "sting_bogey",
            "sting_eagle",
            "sting_par",
            "sting_win",
        ],
    ),
    (0.85, &["cheer", "hit_iron_rough", "hit_wood_rough", "trunk_knock", "water_splash"]),
    (0.88, &["hit_iron", "hit_wood"]),
    (0.9, &["cup_drop", "hit_bad", "hit_driver", "hit_stone"]),
    (0.95, &["hit_iron_pure"]),
    (0.96, &["hit_wood_pure"]),
    (1.0, &["hit_driver_pure"]),
    (0.6, &["aria_long", "aria_note", "clock_alarm", "clock_tick", "clock_wind", "ship_bell", "ship_horn"]),
    (0.45, &["wow_birds", "wow_fire", "wow_pop", "wow_saucer"]),
    (0.55, &["wow_boom", "wow_fountain", "wow_oink", "wow_quack", "wow_screech"]),
    (0.75, &["wow_mega", "wow_super"]),
];

/// Plays a file of the bundle once.
#[derive(Message, Clone, Debug)]
pub struct Sound {
    pub file: String,
    pub volume: f32,
    /// Pitch and pace, 1 as recorded.
    pub speed: f32,
}

/// Plays a file of the bundle again and again while its entity is there. The volume changes.
#[derive(Component, Clone, Debug)]
pub struct Loop {
    pub file: String,
    pub volume: f32,
}

/// Everything stands still while this is on.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Hush(pub bool);

/// Files and how loud each should play.
#[derive(Resource, Default)]
pub struct Sounds(HashMap<&'static str, (String, f32)>);

/// A sound that plays all the time or fades out.
#[derive(Component)]
pub struct Channel {
    name: &'static str,
    music: bool,
    now: f32,
    want: f32,
}

const AMBIENCE: [&str; 5] = ["amb_sea", "amb_breeze", "amb_wind", "amb_birds", "crowd_murmur"];

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sounds>()
            .init_resource::<Hush>()
            .add_message::<Effect>()
            .add_message::<Sound>()
            .add_systems(Startup, load)
            .add_systems(PostUpdate, (moments, swing, music, ambience, effects, fade).chain());
    }
}

fn load(mut sounds: ResMut<Sounds>) {
    let there = bundle::list("sound", ".ogg");
    if there.is_empty() {
        warn!("no sounds in the asset bundle");
    }
    for (gain, name) in GAINS.iter().flat_map(|(g, n)| n.iter().map(move |n| (*g, *n))) {
        let file = format!("sound/{name}.ogg");
        if there.contains(&file) {
            sounds.0.insert(name, (file, gain));
        }
    }
}

/// Settings are heard as loudness, not as power.
fn loud(v: f32) -> f32 {
    v.clamp(0.0, 1.0).powf(1.8) * 1.4
}

fn hit(club: Club, contact: Contact, lie: Surface) -> &'static str {
    use Surface::*;
    let pure = contact == Contact::Perfect;
    let loft = club.spec().loft;
    if club == Club::Putter {
        return "hit_putt";
    }
    match lie {
        Path | Rock => return "hit_stone",
        Sand | Beach if loft > 42.0 => return "hit_wedge_sand",
        Sand | Beach => return "hit_iron_sand",
        _ => {}
    }
    if contact == Contact::Poor {
        return "hit_bad";
    }
    let rough = matches!(lie, Rough | DeepRough);
    match loft {
        l if l < 13.0 => {
            if pure {
                "hit_driver_pure"
            } else {
                "hit_driver"
            }
        }
        l if l < 20.0 => match (rough, pure) {
            (true, _) => "hit_wood_rough",
            (_, true) => "hit_wood_pure",
            _ => "hit_wood",
        },
        l if l < 43.0 => match (rough, pure) {
            (true, _) => "hit_iron_rough",
            (_, true) => "hit_iron_pure",
            _ => "hit_iron",
        },
        _ => {
            if rough {
                "hit_wedge_rough"
            } else {
                "hit_wedge"
            }
        }
    }
}

/// Name, loudness, pitch.
#[derive(Message, Clone, Copy)]
struct Effect(&'static str, f32, f32);

/// What the round sounds like.
fn moments(
    mut news: MessageReader<Moment>,
    mut out: MessageWriter<Effect>,
    eye: Query<&GlobalTransform, With<Eye>>,
    time: Res<Time>,
) {
    let ear = eye.single().map_or(Vec3::ZERO, |t| t.translation());
    let far = |at: Vec3| 1.0 / (1.0 + at.distance(ear) / 45.0);
    // No two hits sound quite the same.
    let pitch = 1.0 + (time.elapsed_secs() * 91.7).sin() * 0.035;
    for m in news.read() {
        match m {
            Moment::Strike { club, contact, lie, speed, at } => {
                let hard = (speed / 60.0).clamp(0.25, 1.0).sqrt();
                out.write(Effect(hit(*club, *contact, *lie), hard * far(*at).max(0.5), pitch));
                if *contact == Contact::Perfect && *club != Club::Putter {
                    out.write(Effect("perfect_strike", 0.8, 1.0));
                }
            }
            Moment::Ball { event, at } => {
                let k = far(*at);
                let (name, v) = match event {
                    BallEvent::Bounce { surface, speed } => {
                        let v = (*speed as f32 / 14.0).clamp(0.05, 1.0);
                        let name = match surface {
                            Surface::Sand | Surface::Beach | Surface::Waste => "land_sand",
                            Surface::Path | Surface::Rock => "land_stone",
                            Surface::Green | Surface::Fringe => "land_green",
                            _ if v > 0.5 => "land_turf",
                            _ => "bounce_turf",
                        };
                        (name, v)
                    }
                    BallEvent::Leaves => ("leaves_rustle", 1.0),
                    BallEvent::Post => ("trunk_knock", 1.0),
                    BallEvent::Pin | BallEvent::LipOut => ("pin_clank", 0.9),
                    BallEvent::Splash => ("water_splash", 1.0),
                    BallEvent::Holed => ("cup_drop", 1.0),
                    BallEvent::Stopped | BallEvent::Lost => continue,
                };
                out.write(Effect(name, v * k.max(0.3), pitch));
                match event {
                    BallEvent::Splash => _ = out.write(Effect("aww", 0.8, 1.0)),
                    BallEvent::Pin | BallEvent::LipOut => _ = out.write(Effect("gasp_ooh", 0.9, 1.0)),
                    _ => {}
                }
            }
            Moment::Rest { outcome, left, feeling } => {
                use crate::play::Feeling::*;
                let name = match (outcome, feeling) {
                    (Outcome::Holed | Outcome::Water, _) => continue,
                    (Outcome::OutOfBounds, _) => "groan",
                    (_, Thrilled) => "applause_big",
                    (_, Pleased) => "applause_small",
                    (_, Cross | Furious) if *left < 40.0 => "aww",
                    _ => continue,
                };
                out.write(Effect(name, 0.8, 1.0));
            }
            Moment::HoleOver { to_par } => {
                let (sting, crowd) = match to_par {
                    i32::MIN..=-2 => ("sting_eagle", Some("cheer")),
                    -1 => ("sting_birdie", Some("applause_big")),
                    0 => ("sting_par", Some("applause_small")),
                    _ => ("sting_bogey", None),
                };
                out.write(Effect(sting, 0.9, 1.0));
                if let Some(c) = crowd {
                    out.write(Effect(c, 0.9, 1.0));
                }
            }
            Moment::Boost => _ = out.write(Effect("ring_closed", 0.7, 1.35)),
            Moment::Twist => _ = out.write(Effect("swing_whoosh_soft", 0.8, 1.5)),
            Moment::Setup | Moment::Freed | Moment::Cheer(_) => {}
        }
    }
}

/// The club through the air, and ticks as the power grows.
fn swing(game: Option<Res<Game>>, mut out: MessageWriter<Effect>, mut was: Local<(bool, i32)>) {
    let Some(g) = game else { return };
    let down = matches!(g.motion, Motion::Down(..));
    if let Motion::Down(_, power) = g.motion
        && !was.0
        && g.club != Club::Putter
    {
        let name = if power > 0.55 { "swing_whoosh" } else { "swing_whoosh_soft" };
        out.write(Effect(name, 0.35 + 0.5 * power, 0.92 + power * 0.12));
    }
    let step = if let Motion::Back(p) = g.motion { (p * 4.0 + 0.02) as i32 } else { 0 };
    if step > was.1 {
        out.write(Effect("power_tick", 0.35 + step as f32 * 0.1, 0.9 + step as f32 * 0.06));
    }
    *was = (down, step);
}

fn channel(commands: &mut Commands, s: &Sounds, name: &'static str, music: bool, want: f32) {
    let Some((file, _)) = s.0.get(name) else { return };
    commands.spawn((Channel { name, music, now: 0.0, want }, Loop { file: file.clone(), volume: 0.0 }));
}

fn music(
    mut commands: Commands,
    sounds: Res<Sounds>,
    screen: Res<State<Screen>>,
    (game, round, hud): (Option<Res<Game>>, Option<Res<Round>>, Option<Res<Hud>>),
    mut all: Query<&mut Channel>,
) {
    if sounds.0.is_empty() {
        return;
    }
    let mut level = 1.0;
    let name = match screen.get() {
        Screen::Loading => return,
        Screen::Title => "music_title",
        Screen::Results => "music_result",
        Screen::Play => {
            level = 0.55;
            if hud.is_some_and(|h| h.paused) {
                level = 0.3;
            }
            match (&game, &round) {
                (Some(g), Some(_)) => {
                    if matches!(g.stage, Stage::HoleOver) {
                        level = 0.25;
                    }
                    // A putt for birdie or better.
                    let par = g.map.facts().par as i32;
                    let close = g.club == Club::Putter && matches!(g.stage, Stage::Aim | Stage::Swing | Stage::Flight);
                    let shots = round.as_ref().map_or(0, |r| g.play(r.turn).strokes as i32);
                    if close && shots + 1 < par { "music_tense" } else { "music_play" }
                }
                _ => "music_play",
            }
        }
        _ => "music_menu",
    };
    let mut found = false;
    for mut c in all.iter_mut().filter(|c| c.music) {
        c.want = if c.name == name { level } else { 0.0 };
        found |= c.name == name;
    }
    if !found {
        channel(&mut commands, &sounds, name, true, level);
    }
}

fn ambience(
    mut commands: Commands,
    sounds: Res<Sounds>,
    loaded: Option<Res<Loaded>>,
    screen: Res<State<Screen>>,
    eye: Query<&GlobalTransform, With<Eye>>,
    mut all: Query<&mut Channel>,
    game: Option<Res<Game>>,
    mut started: Local<bool>,
) {
    let (Some(l), Ok(eye), false) = (loaded, eye.single(), sounds.0.is_empty()) else { return };
    if !*started {
        *started = true;
        AMBIENCE.iter().for_each(|n| channel(&mut commands, &sounds, n, false, 0.0));
        return;
    }
    let at = eye.translation();
    let shore = if l.map.land.has_sea() { l.map.spot(at.x as f64, at.z as f64).shore.max(0.0) } else { 900.0 };
    let wind = l.order.wind.length();
    let high = (at.y - l.map.height(at.x as f64, at.z as f64) as f32).max(0.0);
    let people = l.map.people.iter().map(|p| p.pos.as_vec3().distance(at)).fold(500.0, f32::min);
    let play = *screen.get() == Screen::Play;
    let hush = game.is_some_and(|g| g.stage == Stage::Swing || g.gesture.active());
    for mut c in all.iter_mut().filter(|c| !c.music) {
        c.want = match c.name {
            "amb_sea" => 1.0 / (1.0 + shore / 55.0),
            "amb_breeze" => 0.35 + (wind / 9.0).min(0.6),
            "amb_wind" => ((wind - 3.0) / 8.0).clamp(0.0, 0.7) + (high / 60.0).min(0.3),
            "amb_birds" => 0.75 - (high / 60.0).min(0.5),
            // Hushed while somebody swings.
            _ if play => 0.9 / (1.0 + people / 22.0) * if hush { 0.12 } else { 1.0 },
            _ => 0.0,
        };
    }
}

fn effects(
    mut out: MessageWriter<Sound>,
    sounds: Res<Sounds>,
    me: Res<Profile>,
    mut plays: MessageReader<Play>,
    mut news: MessageReader<Effect>,
) {
    let v = loud(me.settings.effects);
    let all = plays.read().map(|p| Effect(p.0, 1.0, 1.0)).chain(news.read().copied()).collect::<Vec<_>>();
    if v < 0.001 {
        return;
    }
    for Effect(name, level, speed) in all {
        let Some((file, gain)) = sounds.0.get(name) else {
            debug!("no sound called {name}");
            continue;
        };
        out.write(Sound { file: file.clone(), volume: gain * level * v, speed });
    }
}

fn level(s: &Settings, music: bool) -> f32 {
    loud(if music { s.music } else { s.ambience })
}

pub fn fade(
    mut commands: Commands,
    sounds: Res<Sounds>,
    me: Res<Profile>,
    time: Res<Time<Real>>,
    mut all: Query<(Entity, &mut Channel, &mut Loop)>,
) {
    for (e, mut c, mut l) in &mut all {
        let rate = if c.music { 0.9 } else { 0.7 } * time.delta_secs().min(0.1);
        let to = c.want;
        c.now += (to - c.now).clamp(-rate, rate);
        let gain = sounds.0.get(c.name).map_or(1.0, |x| x.1);
        l.volume = c.now * gain * level(&me.settings, c.music);
        if c.music && c.want == 0.0 && c.now == 0.0 {
            commands.entity(e).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_match_club_and_lie() {
        assert_eq!(hit(Club::Driver, Contact::Perfect, Surface::Tee), "hit_driver_pure");
        assert_eq!(hit(Club::Iron7, Contact::Good, Surface::Rough), "hit_iron_rough");
        assert_eq!(hit(Club::Putter, Contact::Poor, Surface::Green), "hit_putt");
        assert_eq!(hit(Club::Iron7, Contact::Good, Surface::Rock), "hit_stone");
    }

    #[test]
    fn silence_is_silent() {
        assert_eq!(loud(0.0), 0.0);
        assert!(loud(1.0) > loud(0.5) * 2.0);
    }
}
