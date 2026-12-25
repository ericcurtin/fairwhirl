// SPDX-License-Identifier: Apache-2.0
//! Demos: plays a script with the real game code. Without a window it saves
//! pictures and films, on a fixed clock so every run is the same.
//!
//! One command per line or between `;`. `#` starts a comment.
//!
//! ```text
//! play hole=1 holes=2 golfer=saige rule=none seed=7 mode=stroke
//! screen home | wait 2 | until aim | next | view | grid | suggest | replay
//! club 1 | aim -3 | shape 0.5 0.2
//! swing 0.95 line=2 tempo=0.1 | best
//! hold 3,1.6,-4,0,1,0 | hold off | still name | film on | film off
//! set text=1.3 units=metres calm=1 | quit
//! ```

use crate::{
    app::{Act, Mode, Plan, Profile, Round, Screen, Stage},
    camera,
    director::{Director, View},
    pipes::Pipes,
    play::{Game, input::Fake},
    quality::{Quality, Tier},
    world,
};
use bevy::{
    app::ScheduleRunnerPlugin,
    prelude::*,
    render::{
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::{TextureFormat, TextureUsages},
        view::screenshot::{Screenshot, save_to_disk},
    },
    time::TimeUpdateStrategy,
    window::{ExitCondition, ScreenEdge, WindowMode},
    winit::WinitPlugin,
};
use fairwhirl_core::{
    Ground,
    round::{PuttRule, Putting},
    units::Units,
};
use std::{
    collections::VecDeque,
    io::Write,
    ops::Not,
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::Duration,
};

#[derive(Clone, Debug, Resource)]
pub struct Args {
    pub demo: Option<VecDeque<String>>,
    /// No window: pictures and film only.
    pub headless: bool,
    pub out: String,
    pub film: Option<String>,
    pub size: (u32, u32),
    pub fps: u32,
    pub tier: Option<Tier>,
    pub help: bool,
}

const HELP: &str = "fairwhirl [--demo FILE] [--quality low|medium|high|ultra]
  --demo FILE   play a scripted round (or --script 'commands')
  --headless    no window; save pictures and film
  --out DIR     where pictures go
  --film FILE   record to a video file with ffmpeg (with --headless)
  --size WxH    picture size, --fps N film speed
Settings and progress live in the user data folder, or in FAIRWHIRL_DATA.";

impl Args {
    pub fn read() -> Self {
        let mut a = Self {
            demo: None,
            headless: false,
            out: ".".into(),
            film: None,
            size: (1920, 1200),
            fps: 60,
            tier: None,
            help: false,
        };
        let lines = |t: &str| -> VecDeque<String> {
            t.split(['\n', ';']).map(|l| l.split('#').next().unwrap_or("").trim().to_string()).filter(|l| !l.is_empty()).collect()
        };
        let mut it = std::env::args().skip(1);
        while let Some(k) = it.next() {
            let mut v = || it.next().unwrap_or_default();
            match k.as_str() {
                "--demo" => {
                    let f = v();
                    match std::fs::read_to_string(&f) {
                        Ok(t) => a.demo = Some(lines(&t)),
                        Err(e) => eprintln!("cannot read {f}: {e}"),
                    }
                }
                "--script" => a.demo = Some(lines(&v())),
                "--headless" => a.headless = true,
                "--out" => a.out = v(),
                "--film" => a.film = Some(v()),
                "--fps" => a.fps = v().parse().unwrap_or(60).clamp(10, 120),
                "--size" => {
                    if let Some((w, h)) = v().split_once('x') {
                        a.size = (w.parse().unwrap_or(1920).clamp(64, 7680), h.parse().unwrap_or(1200).clamp(64, 4320));
                    }
                }
                "--quality" => a.tier = Tier::named(&v()),
                "--help" | "-h" => a.help = true,
                _ => eprintln!("unknown option {k}, see --help"),
            }
        }
        if a.help {
            println!("{HELP}");
        }
        a
    }
}

pub fn engine(app: &mut App, args: &Args) {
    let assets = AssetPlugin { file_path: crate::bundle::folder(), ..default() };
    let plugins = DefaultPlugins.set(assets);
    if args.headless {
        app.add_plugins(
            plugins
                .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / args.fps as f64)));
    } else {
        let phone = cfg!(any(target_os = "android", target_os = "ios"));
        app.add_plugins(plugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Fairwhirl".into(),
                name: Some("io.github.ericcurtin.fairwhirl".into()),
                resolution: (1600, 1000).into(),
                mode: if phone { WindowMode::BorderlessFullscreen(MonitorSelection::Primary) } else { WindowMode::Windowed },
                prefers_home_indicator_hidden: true,
                prefers_status_bar_hidden: true,
                // A swing may start at the edge of the screen.
                preferred_screen_edges_deferring_system_gestures: ScreenEdge::All,
                ..default()
            }),
            ..default()
        }));
    }
}

/// The picture everything is drawn to when there is no window.
#[derive(Resource, Clone)]
pub struct Target(pub Handle<Image>);

pub struct StudioPlugin(pub Args);

impl Plugin for StudioPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.0.clone()).add_systems(Startup, setup);
        if self.0.demo.is_some() {
            app.init_resource::<Fake>().init_resource::<Reel>().add_systems(PreUpdate, run);
            app.add_plugins((
                bevy::render::diagnostic::RenderDiagnosticsPlugin,
                bevy::diagnostic::EntityCountDiagnosticsPlugin::default(),
            ));
        }
    }
}

#[derive(Resource, Default)]
struct Reel {
    wait: f32,
    until: Option<Stage>,
    settle: u32,
    film: bool,
    pipe: Option<Mutex<Child>>,
    skip: u32,
    files: Vec<String>,
    tries: u32,
    spent: (f32, u32),
    /// Plays the holes by itself. Seconds in this stage, and what was done.
    auto: Option<(f32, u8, Stage)>,
    result: bool,
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, args: Res<Args>, q: Res<Quality>) {
    let (w, h) = args.size;
    if args.headless {
        let mut img = Image::new_target_texture(w, h, TextureFormat::Rgba8UnormSrgb, None);
        img.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        let target = images.add(img);
        camera::spawn(&mut commands, &mut images, &q, Some(target.clone()), UVec2::new(w, h));
        commands.insert_resource(Target(target.clone()));
        if args.film.is_some() {
            commands.spawn(Readback::texture(target)).observe(frame);
        }
    } else {
        camera::spawn(&mut commands, &mut images, &q, None, UVec2::new(1600, 1000));
    }
}

/// Sends a finished frame to ffmpeg.
fn frame(e: On<ReadbackComplete>, mut reel: ResMut<Reel>, args: Res<Args>) {
    if !reel.film {
        return;
    }
    // Frames in flight when filming began belong to the scene before.
    if reel.skip > 0 {
        reel.skip -= 1;
        return;
    }
    if reel.pipe.is_none() {
        let Some(file) = &args.film else { return };
        let (w, h) = args.size;
        let child = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba"])
            .args(["-s", &format!("{w}x{h}"), "-r", &args.fps.to_string(), "-i", "-"])
            .args(["-c:v", "libx264", "-preset", "medium", "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", file])
            .stdin(Stdio::piped())
            .spawn();
        match child {
            Ok(c) => reel.pipe = Some(Mutex::new(c)),
            Err(e) => {
                error!("ffmpeg did not start: {e}");
                reel.film = false;
                return;
            }
        }
    }
    if let Some(p) = &reel.pipe
        && let Ok(mut c) = p.lock()
        && let Some(i) = &mut c.stdin
    {
        // Rows are padded to a round number of bytes.
        let (row, rows) = (args.size.0 as usize * 4, args.size.1 as usize);
        let sent = e.data.chunks(e.data.len() / rows).take(rows).try_for_each(|r| i.write_all(&r[..row]));
        if let Err(e) = sent {
            error!("film: {e}");
        }
    }
}

fn hide(w: &mut World, what: &str) {
    fn of<M: Material>(w: &mut World) -> Vec<Entity> {
        w.query_filtered::<Entity, With<MeshMaterial3d<M>>>().iter(w).collect()
    }
    let list = match what {
        "ground" => of::<world::land::GroundMaterial>(w),
        "grass" => of::<world::grass::GrassMaterial>(w),
        "foliage" => of::<world::kit::FoliageMaterial>(w),
        "water" => of::<world::water::WaterMaterial>(w),
        "sky" => of::<world::sky::SkyMaterial>(w),
        _ => of::<StandardMaterial>(w),
    };
    info!("hiding {} of {what}", list.len());
    for e in list {
        w.entity_mut(e).insert(bevy::camera::visibility::NoFrustumCulling).insert(Visibility::Hidden);
    }
}

fn run(
    mut commands: Commands,
    mut args: ResMut<Args>,
    mut reel: ResMut<Reel>,
    mut fake: ResMut<Fake>,
    mut director: ResMut<Director>,
    mut profile: ResMut<Profile>,
    mut acts: MessageWriter<Act>,
    mut next: ResMut<NextState<Screen>>,
    mut exit: MessageWriter<AppExit>,
    (game, round, loaded): (Option<Res<Game>>, Option<Res<Round>>, Option<Res<world::Loaded>>),
    (screen, pipes, time, target): (Res<State<Screen>>, Res<Pipes>, Res<Time>, Option<Res<Target>>),
    mut clock: Local<Option<std::time::Instant>>,
) {
    let took = clock.replace(std::time::Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32());
    if *screen.get() == Screen::Loading {
        return;
    }
    reel.spent.0 += took;
    reel.spent.1 += 1;
    if let Some((t, did, was)) = reel.auto
        && let Some((g, r)) = game.as_ref().zip(round.as_ref())
        && *screen.get() == Screen::Play
    {
        let (mut t, mut did) = if was == g.stage { (t + time.delta_secs(), did) } else { (0.0, 0) };
        match g.stage {
            Stage::Aim if did == 0 && t > 0.7 => {
                acts.write(Act::Suggest);
                (t, did) = (0.0, 1);
            }
            Stage::Aim if did == 1 && t > 0.9 => {
                let p = g.play(r.turn);
                info!(
                    "shot {} {:?} from {:?}, {:.0} m left",
                    p.strokes + 1,
                    g.club,
                    p.lie,
                    g.map.facts().pin.distance(p.ball.xz())
                );
                *fake = Fake::swing(g.guide(r.turn), 0.0, 0.0);
                did = 2;
            }
            Stage::Aim if did == 2 && t > 8.0 => (t, did) = (0.0, 0),
            Stage::HoleOver if did == 0 && t > 3.0 => {
                acts.write(Act::Next);
                did = 1;
            }
            _ => {}
        }
        reel.auto = Some((t, did, g.stage));
    }
    if reel.result {
        if *screen.get() != Screen::Results {
            return;
        }
        reel.result = false;
        reel.settle = 6;
    }
    if reel.wait > 0.0 {
        reel.wait -= time.delta_secs();
        return;
    }
    if reel.settle > 0 {
        if pipes.waiting() == 0 {
            reel.settle -= 1;
        }
        return;
    }
    if let Some(u) = reel.until {
        if game.as_ref().is_none_or(|g| g.stage != u) {
            return;
        }
        reel.until = None;
    }
    let line = match args.demo.as_mut().and_then(|d| d.pop_front()) {
        Some(l) => l,
        None if args.headless => "quit".into(),
        None => return,
    };
    let words: Vec<&str> = line.split_whitespace().collect();
    let num = |i: usize| words.get(i).and_then(|w| w.parse::<f64>().ok());
    let key = |k: &str| words.iter().find_map(|w| w.strip_prefix(k)?.strip_prefix('='));
    let knum = |k: &str| key(k).and_then(|v| v.parse::<f64>().ok());
    match words[0] {
        "wait" => reel.wait = num(1).unwrap_or(1.0) as f32,
        "auto" => reel.auto = (words.get(1) != Some(&"off")).then_some((0.0, 0, Stage::Loading)),
        "until" if words.get(1) == Some(&"results") => reel.result = true,
        "until" => {
            reel.until = match words.get(1).copied() {
                Some("fly") => Some(Stage::Flyover),
                Some("flight") => Some(Stage::Flight),
                Some("rest") => Some(Stage::Rest),
                Some("over") => Some(Stage::HoleOver),
                Some("replay") => Some(Stage::Replay),
                _ => Some(Stage::Aim),
            }
        }
        "play" => {
            let rule = match key("rule") {
                Some("none") => Putting::None,
                Some("one") => Putting::AlwaysOne,
                Some("two") => Putting::AlwaysTwo,
                Some("gimme") => Putting::Gimme(3.0),
                _ => Putting::OnScreen,
            };
            profile.settings.rule = PuttRule { putting: rule, fringe: false };
            commands.insert_resource(Plan {
                course: 0,
                first: knum("hole").map_or(0, |h| (h as usize).clamp(1, 18) - 1),
                holes: knum("holes").map_or(1, |h| (h as usize).clamp(1, 18)),
                mode: match key("mode") {
                    Some("practice") => Mode::Practice,
                    Some("lesson") => Mode::Lesson,
                    _ => Mode::Stroke,
                },
                players: key("golfer").unwrap_or("juno").split(',').map(String::from).collect(),
                seed: knum("seed").map_or(7, |s| s as u64),
            });
            next.set(Screen::Play);
            reel.settle = 3;
        }
        "screen" => {
            let to = match words.get(1).copied().unwrap_or("home") {
                "title" => Screen::Title,
                "golfers" => Screen::Golfers,
                "courses" => Screen::Courses,
                "results" => Screen::Results,
                "progress" => Screen::Progress,
                "settings" => Screen::Settings,
                "sensor" => Screen::Sensor,
                _ => Screen::Home,
            };
            next.set(to);
            reel.settle = 6;
        }
        "next" => _ = acts.write(Act::Next),
        "view" => _ = acts.write(Act::View),
        "grid" => _ = acts.write(Act::Grid),
        "suggest" => _ = acts.write(Act::Suggest),
        "replay" => _ = acts.write(Act::Replay),
        "pause" => _ = acts.write(Act::Pause),
        "resume" => _ = acts.write(Act::Resume),
        "club" => _ = acts.write(Act::Club(num(1).unwrap_or(1.0) as i32)),
        "aim" => _ = acts.write(Act::Aim(num(1).unwrap_or(0.0))),
        "shape" => _ = acts.write(Act::Shape(num(1).unwrap_or(0.0), num(2).unwrap_or(0.0))),
        "swing" | "best" => {
            let guide = game.as_ref().zip(round.as_ref()).map_or(1.0, |(g, r)| g.guide(r.turn));
            let power = num(1).unwrap_or(guide);
            *fake = Fake::swing(power, knum("line").unwrap_or(0.0), knum("tempo").unwrap_or(0.0));
        }
        "hold" => {
            let n: Vec<f32> = words.get(1).unwrap_or(&"").split(',').filter_map(|x| x.parse().ok()).collect();
            director.hold = match (n.len() >= 6, loaded) {
                (true, Some(w)) => {
                    let ground = |x: f32, z: f32| w.map.height(x as f64, z as f64).max(0.0) as f32;
                    Some(View {
                        eye: Vec3::new(n[0], ground(n[0], n[2]) + n[1], n[2]),
                        look: Vec3::new(n[3], ground(n[3], n[5]) + n[4], n[5]),
                        fov: n.get(6).copied().unwrap_or(camera::FOV),
                    })
                }
                _ => None,
            };
            reel.settle = 4;
        }
        "still" => {
            let name = words.get(1).copied().unwrap_or("still");
            info!("{name}: {:.1} ms a frame", reel.spent.0 * 1000.0 / reel.spent.1.max(1) as f32);
            reel.spent = (0.0, 0);
            let file = format!("{}/{name}.png", args.out);
            std::fs::remove_file(&file).ok();
            let shot = target.map_or_else(Screenshot::primary_window, |t| Screenshot::image(t.0.clone()));
            commands.spawn(shot).observe(save_to_disk(file.clone()));
            reel.files.push(file);
            reel.settle = 2;
        }
        // Where the time of a frame goes, in milliseconds.
        "stats" => commands.queue(|w: &mut World| {
            let mut all: Vec<_> = w
                .resource::<bevy::diagnostic::DiagnosticsStore>()
                .iter()
                .filter_map(|d| Some((d.average()?, d.path().to_string())))
                .filter(|d| d.0 > 0.15 && (d.1.ends_with("elapsed_gpu") || d.1.ends_with("elapsed_cpu") || d.1.contains("count")))
                .collect();
            all.sort_by(|a, b| b.0.total_cmp(&a.0));
            all.iter().take(26).for_each(|(v, n)| info!("{v:8.2} {n}"));
        }),
        // Takes one kind of thing away, to see what it costs.
        "hide" => {
            let what = words.get(1).unwrap_or(&"").to_string();
            commands.queue(move |w: &mut World| hide(w, &what));
        }
        "film" => {
            let on = words.get(1) != Some(&"off");
            if on && !reel.film {
                reel.skip = 4;
            }
            reel.film = on;
        }
        "set" => {
            let s = &mut profile.settings;
            if let Some(t) = knum("text") {
                s.text = t as f32;
            }
            if let Some(c) = knum("calm") {
                s.calm = c > 0.0;
            }
            if let Some(l) = knum("left") {
                s.left_handed = l > 0.0;
            }
            if let Some(u) = key("units") {
                s.units = if u == "metres" { Units::Metres } else { Units::Yards };
            }
            if let Some(x) = knum("xp") {
                profile.progress.xp = x as u64;
            }
        }
        // Tries out light and colour without a rebuild.
        "tune" => {
            let v = ["sun", "fill", "ev", "reach", "sat", "con", "sky"].map(&knum);
            let tone = key("tone").map(String::from);
            commands.queue(move |w: &mut World| tune(w, v, tone));
            reel.settle = 3;
        }
        "quit" => {
            // The last pictures must reach the disk first.
            let late = reel.files.iter().any(|f| std::fs::metadata(f).is_ok_and(|m| m.len() > 0).not());
            if late && reel.tries < 900 {
                args.demo = Some(VecDeque::from(["quit".to_string()]));
                (reel.film, reel.settle, reel.tries) = (false, 2, reel.tries + 1);
                return;
            }
            close(&mut reel);
            exit.write(AppExit::Success);
        }
        w => warn!("unknown command {w}"),
    }
}

fn close(reel: &mut Reel) {
    if let Some(p) = reel.pipe.take()
        && let Ok(mut c) = p.into_inner()
    {
        drop(c.stdin.take());
        c.wait().ok();
    }
}

fn tune(w: &mut World, [sun, fill, ev, reach, sat, con, sky]: [Option<f64>; 7], tone: Option<String>) {
    use bevy::{camera::Exposure, core_pipeline::tonemapping::Tonemapping, pbr::*, render::view::ColorGrading};
    if let Some(v) = sun {
        w.query::<&mut DirectionalLight>().iter_mut(w).for_each(|mut l| l.illuminance = v as f32);
    }
    if let Some(v) = fill {
        w.query::<&mut GeneratedEnvironmentMapLight>().iter_mut(w).for_each(|mut l| l.intensity = v as f32);
        w.query::<&mut EnvironmentMapLight>().iter_mut(w).for_each(|mut l| l.intensity = v as f32);
    }
    if let Some(v) = ev {
        w.query::<&mut Exposure>().iter_mut(w).for_each(|mut l| l.ev100 = v as f32);
    }
    if let Some(v) = reach {
        w.query::<&mut DistanceFog>()
            .iter_mut(w)
            .for_each(|mut l| l.falloff = FogFalloff::Exponential { density: 1.0 / v as f32 });
    }
    for mut g in w.query::<&mut ColorGrading>().iter_mut(w) {
        if let Some(v) = sat {
            g.global.post_saturation = v as f32;
        }
        if let Some(v) = con {
            g.shadows.contrast = v as f32;
            g.midtones.contrast = v as f32;
            g.highlights.contrast = v as f32;
        }
    }
    if let Some(v) = sky {
        let mut skies = w.resource_mut::<Assets<world::sky::SkyMaterial>>();
        let ids: Vec<_> = skies.ids().collect();
        for id in ids {
            if let Some(mut m) = skies.get_mut(id) {
                m.look.y = v as f32;
            }
        }
    }
    if let Some(t) = tone {
        let t = match t.as_str() {
            "aces" => Tonemapping::AcesFitted,
            "agx" => Tonemapping::AgX,
            "blender" => Tonemapping::BlenderFilmic,
            "neutral" => Tonemapping::KhronosPbrNeutral,
            "boring" => Tonemapping::SomewhatBoringDisplayTransform,
            "reinhard" => Tonemapping::ReinhardLuminance,
            _ => Tonemapping::TonyMcMapface,
        };
        w.query_filtered::<&mut Tonemapping, With<camera::Eye>>().iter_mut(w).for_each(|mut l| *l = t);
    }
}
