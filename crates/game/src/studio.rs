// SPDX-License-Identifier: Apache-2.0
//! Runs without a window and saves pictures. Used for demos, tests and reviews.

use crate::{
    camera::{self, Eye},
    quality::{Quality, Tier},
    world,
};
use bevy::{
    app::ScheduleRunnerPlugin,
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, save_to_disk},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use std::time::Duration;

#[derive(Clone, Debug, Default, Resource)]
pub struct Args {
    /// Pictures to take: name, hole from 1, where the eye is and what it looks at.
    pub shots: Vec<(String, usize, [f32; 6])>,
    pub out: String,
    pub size: (u32, u32),
    pub tier: Tier,
}

impl Args {
    pub fn read() -> Self {
        let mut a = Self { size: (1920, 1200), out: ".".into(), tier: Tier::High, ..default() };
        let mut it = std::env::args().skip(1);
        while let Some(k) = it.next() {
            let mut v = || it.next().unwrap_or_default();
            match k.as_str() {
                "--out" => a.out = v(),
                "--shots" => {
                    for part in v().split(';') {
                        let mut it = part.split(':');
                        let (name, hole, eye) = (it.next(), it.next(), it.next());
                        let n: Vec<f32> = eye.unwrap_or("").split(',').filter_map(|x| x.parse().ok()).collect();
                        if let (Some(name), Some(hole), Ok(eye)) = (name, hole.and_then(|h| h.parse().ok()), n.try_into()) {
                            a.shots.push((name.into(), hole, eye));
                        }
                    }
                }
                "--size" => {
                    let s = v();
                    if let Some((w, h)) = s.split_once('x') {
                        a.size = (w.parse().unwrap_or(1920), h.parse().unwrap_or(1200));
                    }
                }
                "--quality" => {
                    a.tier = match v().as_str() {
                        "low" => Tier::Low,
                        "medium" => Tier::Medium,
                        "ultra" => Tier::Ultra,
                        _ => Tier::High,
                    }
                }
                _ => {}
            }
        }
        a
    }
}

pub fn engine(app: &mut App, args: &Args) {
    let assets = AssetPlugin { file_path: crate::bundle::folder(), ..default() };
    let plugins = DefaultPlugins.set(assets);
    if !args.shots.is_empty() {
        app.add_plugins(
            plugins
                .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO));
    } else {
        app.add_plugins(plugins);
    }
}

#[derive(Resource)]
struct Still {
    target: Handle<Image>,
    at: usize,
    frames: u32,
    spent: f32,
}

pub fn still(app: &mut App, args: &Args) {
    app.insert_resource(args.clone()).add_systems(Startup, setup).add_systems(Update, run);
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, args: Res<Args>, q: Res<Quality>) {
    let (w, h) = args.size;
    let target = images.add(Image::new_target_texture(w, h, TextureFormat::Rgba8UnormSrgb, None));
    camera::spawn(&mut commands, &mut images, &q, Some(target.clone()), UVec2::new(w, h));
    commands.insert_resource(Still { target, at: 0, frames: 0, spent: 0.0 });
}

fn run(
    mut commands: Commands,
    mut s: ResMut<Still>,
    args: Res<Args>,
    order: Option<Res<world::Order>>,
    loaded: Option<Res<world::Loaded>>,
    mut eye: Query<&mut Transform, With<Eye>>,
    pipes: Res<crate::pipes::Pipes>,
    time: Res<Time<Real>>,
) {
    let Some((name, hole, e)) = args.shots.get(s.at) else {
        s.frames += 1;
        if s.frames > 20 {
            commands.write_message(AppExit::Success);
        }
        return;
    };
    let hole = (*hole).clamp(1, 18) - 1;
    if order.is_none_or(|o| o.hole != hole) {
        let (speed, to) = fairwhirl_content::courses()[0].holes[hole].wind;
        let to = to.to_radians() as f32;
        let wind = Vec2::new(to.sin(), -to.cos()) * speed as f32;
        commands.insert_resource(world::Order { course: 0, hole, pin: 0, wind });
        return;
    }
    let Some(w) = loaded.filter(|l| l.order.hole == hole) else { return };
    let ground = |x: f32, z: f32| fairwhirl_core::Ground::height(&*w.map, x as f64, z as f64).max(0.0) as f32;
    let from = Vec3::new(e[0], ground(e[0], e[2]) + e[1], e[2]);
    let to = Vec3::new(e[3], ground(e[3], e[5]) + e[4], e[5]);
    if let Ok(mut t) = eye.single_mut() {
        *t = Transform::from_translation(from).looking_at(to, Vec3::Y);
    }
    if s.frames < 12 && pipes.waiting() > 0 {
        s.frames = s.frames.min(4);
    }
    s.frames += 1;
    if s.frames > 12 {
        s.spent += time.delta_secs();
    }
    if s.frames == 32 {
        info!("{name}: average frame {:.1} ms", s.spent * 1000.0 / 20.0);
        let path = format!("{}/{name}.png", args.out);
        commands.spawn(Screenshot::image(s.target.clone())).observe(save_to_disk(path));
        (s.at, s.frames, s.spent) = (s.at + 1, 0, 0.0);
    }
}
