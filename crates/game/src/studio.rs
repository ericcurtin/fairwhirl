// SPDX-License-Identifier: Apache-2.0
//! Demos: plays a script with the real game code. Without a window it saves
//! pictures and films, on a fixed clock so every run is the same.
//!
//! One command per line or between `;`. `#` starts a comment.
//!
//! ```text
//! play hole=1 holes=2 golfer=saige rule=none seed=7 mode=stroke rival=juno form=0.5
//! screen home | wait 2 | until aim | next | view | grid | suggest | replay
//! club 1 | aim -3 | shape 0.5 0.2
//! swing 0.95 line=2 tempo=0.1 hold=0.7 | best | sink 1.2 (metres left) | effect 2 | twist 0.6 -1
//! hold 3,1.6,-4,0,1,0 | hold off | still name | film on | film off
//! safe 110,0,30,0 | safe off | away | back | lost | memory | census
//! set text=1.3 units=metres calm=1 quality=low help=expert | quit
//! rules clock=45 blow=Strong flag=Sunday bare=true | desk length=6 holes=2,5,9
//! tap Play golf | tap Get | until fetched | monkey 60 seed=3
//! pad south | pad go Play golf | pad play, see `pilot.rs`
//! finger swing 0.9 | finger play | mouse play, see `finger.rs`
//! ```

use crate::{
    app::{Act, MeterSide, Mode, Plan, Profile, Round, Scheme, Screen, Seat, Short, Stage},
    audio::{Loop, Sound},
    camera,
    director::{Director, View},
    finger::{self, Finger},
    handheld,
    insets::Insets,
    pilot::{self, Pilot},
    pipes::Pipes,
    platform,
    play::{Feeling, Game, Moment, Motion, input::Fake},
    portraits::{self, Sitting},
    quality::{self, Quality, Tier},
    roster::Roster,
    turn::{Hold, Way},
    ui, world,
    wow::Wild,
};
use bevy::{
    app::{ScheduleRunnerPlugin, TaskPoolThreadAssignmentPolicy},
    asset::io::AssetSourceId,
    camera::{ImageRenderTarget, RenderTarget},
    gltf::GltfPlugin,
    light::NotShadowCaster,
    log::{DEFAULT_FILTER, LogPlugin},
    mesh::{AttributeQuantization, MeshAttributeCompressionFlags, MeshCompressionArgs},
    pbr::PbrPlugin,
    prelude::*,
    render::{
        RenderPlugin,
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::{Extent3d, TextureFormat, TextureUsages},
        settings::{InstanceFlags, MemoryHints, RenderCreation, WgpuFeatures, WgpuLimits, WgpuSettings},
        view::screenshot::{Screenshot, save_to_disk},
    },
    time::TimeUpdateStrategy,
    window::{ExitCondition, PresentMode, PrimaryWindow, ScreenEdge, WindowMode},
};
use fairwhirl_core::{
    Club, Ground, Surface,
    bests::Scene,
    range::Goal,
    round::{Outcome, PuttRule, Putting},
    swing::Assist,
    units::Units,
};
use std::{
    collections::VecDeque,
    io::Write,
    num::NonZeroU32,
    ops::Not,
    process::{Child, Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

#[derive(Clone, Debug, Resource)]
pub struct Args {
    /// Only say which files this course needs.
    pub files: Option<String>,
    pub demo: Option<VecDeque<String>>,
    /// No window: pictures and film only.
    pub headless: bool,
    pub out: String,
    pub film: Option<String>,
    pub size: (u32, u32),
    /// Pixels in one unit of the interface, as on a phone.
    pub scale: f32,
    pub fps: u32,
    pub tier: Option<Tier>,
    /// The step below the lowest tier.
    pub plain: bool,
    /// Log late frames.
    pub pace: bool,
    /// How pictures go to the screen, instead of the setting.
    pub present: Option<PresentMode>,
    /// Pictures that may wait for the screen, 1 to 3.
    pub latency: Option<NonZeroU32>,
    /// Draw with systems side by side.
    pub many: bool,
    /// Frames a second that a phone may draw, whatever it can hold.
    pub most: Option<f32>,
    /// Log the memory in use.
    pub memory: bool,
    /// Write every shader asked for into this file, for `cargo xtask shaders`.
    pub shaders: Option<String>,
    /// Log clubs in bodies, feet in the ground and words on words.
    pub watch: bool,
    /// Says no matter what the settings say: in a window, or not.
    pub windowed: Option<bool>,
    /// The graphics card sorts what to draw, on phones too.
    pub sort: bool,
    /// Every material is handed over by itself, as on graphics cards that cannot choose one.
    pub split: bool,
    /// Behave like a graphics card with these limits.
    pub limits: Option<WgpuLimits>,
    /// See `handheld.rs`.
    pub handheld: bool,
    /// Get the newest version instead of playing.
    pub update: bool,
    /// The picture turns as on a phone.
    pub phone: bool,
    pub help: bool,
}

const HELP: &str = "fairwhirl [--demo FILE] [--quality lowest|low|medium|high|ultra]
  --demo FILE   play a scripted round (or --script 'commands')
  --headless    no window; save pictures and film
  --out DIR     where pictures go
  --film FILE   record to a video file with ffmpeg (with --headless)
  --size WxH    picture size, --fps N film speed
  --windowed    start in a window, as scripts do; --fullscreen fills the screen
  --scale N     pixels for each unit of the interface, 2.6 on a phone
  --samples N   1, 2 or 4 samples for smooth edges, --pixels M millions of pixels in 3D
  --plain       the step below lowest, which the game takes by itself where it has to
  --handheld    1280x720, 30 frames a second, the simplest picture and little memory
  --phone       the picture turns by the setting, as on a phone
  --gpu-sort    phones: the graphics card sorts what to draw
  --split       phones: materials one by one, as older graphics chips need them
  --limits L    act like a small graphics card: least, or parts such as storage=10,textures=16
  --pace        log every late frame and why, and the usual times every ten seconds
  --present auto|fifo|mailbox|immediate, --latency 1..3, --threads one|many, --most FRAMES
                how pictures get to the screen, to find out why it is slow
  --memory      log the memory in use every ten seconds
  --shaders FILE
                list the shaders that were needed, for `cargo xtask shaders`
  --update      get the newest version and end, --version says which one this is
  --watch       log what must never be seen, such as a club in somebody
Settings and progress live in the user data folder, or in FAIRWHIRL_DATA.";

/// What stands behind the program's name. A phone has a file for it instead, which
/// `adb push` can write: `args.txt` in the folder of the app on the shared storage.
fn words() -> impl Iterator<Item = String> {
    #[cfg(target_os = "android")]
    let all = {
        let dir = bevy::android::ANDROID_APP.get().and_then(|a| a.external_data_path());
        let text = dir.and_then(|d| std::fs::read_to_string(d.join("args.txt")).ok()).unwrap_or_default();
        text.lines().map(str::to_string).filter(|l| !l.is_empty()).collect::<Vec<_>>().into_iter()
    };
    #[cfg(not(target_os = "android"))]
    let all = std::env::args().skip(1);
    all
}

impl Args {
    /// Nobody is there to read a message.
    pub fn alone(&self) -> bool {
        self.headless || self.demo.is_some()
    }

    pub fn read() -> Self {
        let mut a = Self {
            files: None,
            demo: None,
            headless: false,
            out: ".".into(),
            film: None,
            size: (1920, 1200),
            scale: 1.0,
            fps: 60,
            tier: None,
            plain: false,
            pace: false,
            present: None,
            latency: None,
            many: false,
            most: None,
            memory: false,
            shaders: None,
            watch: false,
            windowed: None,
            sort: false,
            split: false,
            limits: None,
            handheld: false,
            update: false,
            phone: false,
            help: false,
        };
        let lines = |t: &str| -> VecDeque<String> {
            t.split(['\n', ';']).map(|l| l.split('#').next().unwrap_or("").trim().to_string()).filter(|l| !l.is_empty()).collect()
        };
        let mut it = words();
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
                "--gpu-sort" => a.sort = true,
                "--split" => a.split = true,
                "--phone" => a.phone = true,
                "--limits" => a.limits = Some(crate::card::small(&v())),
                "--handheld" => (a.handheld, a.size, a.fps) = (true, handheld::SIZE, handheld::MOST as u32),
                "--samples" => quality::SAMPLES.store(v().parse().unwrap_or(0), Ordering::Relaxed),
                "--pixels" => quality::PIXELS.store(v().parse::<f32>().map_or(0, |p| (p * 100.0) as u32), Ordering::Relaxed),
                "--out" => a.out = v(),
                "--film" => a.film = Some(v()),
                "--fps" => a.fps = v().parse().unwrap_or(60).clamp(10, 120),
                "--size" => {
                    if let Some((w, h)) = v().split_once('x') {
                        a.size = (w.parse().unwrap_or(1920).clamp(64, 7680), h.parse().unwrap_or(1200).clamp(64, 4320));
                    }
                }
                "--scale" => a.scale = v().parse().unwrap_or(1.0f32).clamp(0.5, 4.0),
                "--quality" => a.tier = Tier::named(&v()),
                "--plain" => (a.tier, a.plain) = (Some(Tier::Lowest), true),
                "--pace" => a.pace = true,
                "--present" => a.present = crate::beat::mode(&v()),
                "--latency" => a.latency = v().parse().ok().and_then(|n: u32| NonZeroU32::new(n.min(3))),
                "--threads" => a.many = v() == "many",
                "--most" => a.most = v().parse().ok(),
                "--memory" => a.memory = true,
                "--shaders" => a.shaders = Some(v()),
                "--watch" => a.watch = true,
                "--windowed" => a.windowed = Some(true),
                "--fullscreen" => a.windowed = Some(false),
                "--update" => a.update = true,
                "--files" => a.files = Some(v()),
                "--version" => {
                    println!("{}", crate::VERSION);
                    a.help = true;
                    return a;
                }
                "--help" | "-h" => a.help = true,
                _ => eprintln!("unknown option {k}, see --help"),
            }
        }
        if a.demo.is_some() {
            a.windowed.get_or_insert(true);
        }
        if a.help {
            println!("{HELP}");
        }
        a
    }
}

/// Half of the cores may read pictures or prepare shaders, which is most of the loading time.
fn threads() -> TaskPoolPlugin {
    let cores = bevy::tasks::available_parallelism();
    let own = |n: usize| TaskPoolThreadAssignmentPolicy {
        min_threads: n,
        max_threads: n,
        percent: 1.0,
        on_thread_spawn: None,
        on_thread_destroy: None,
    };
    let task_pool_options = TaskPoolOptions {
        io: own((cores / 2).clamp(1, 8)),
        async_compute: own((cores / 2).clamp(1, 8)),
        // The many small lists of a frame take a phone longer to share out than to go through.
        compute: own(if crate::bundle::lean() { 1 } else { (cores / 2).max(2) }),
        ..default()
    };
    TaskPoolPlugin { task_pool_options }
}

pub fn engine(app: &mut App, args: &mut Args) {
    app.register_asset_source(AssetSourceId::Default, crate::bundle::source());
    app.register_asset_source(crate::world::kit::FULL, crate::bundle::source());
    let assets = AssetPlugin { file_path: crate::bundle::folder(), ..default() };
    // The loader of `mips.rs` stands in for the one of the engine on purpose.
    let log = LogPlugin {
        filter: format!("{DEFAULT_FILTER},bevy_asset::server::loaders=error"),
        custom_layer: crate::crash::layer,
        ..default()
    };
    let mut plugins = DefaultPlugins.set(assets).set(log).set(threads());
    let mut card = WgpuSettings { fit: Some(crate::card::fit), constrained_limits: args.limits.clone(), ..default() };
    // Only DirectX needs this, and it costs a pass and buffers for every view.
    if !cfg!(windows) {
        card.instance_flags.remove(InstanceFlags::VALIDATION_INDIRECT_CALL);
    }
    if crate::bundle::lean() {
        // Blocks of graphics memory are up to 256 MB otherwise, and mostly empty.
        card.memory_hints = MemoryHints::Manual { suballocated_device_memory_block_size: 4 << 20..8 << 20 };
        // Phones rarely have the feature, and shadows are drawn in another way without it. A
        // computer that shows the bundle for phones should do the same.
        let mut without = WgpuFeatures::DEPTH_CLIP_CONTROL;
        without.set(crate::card::ARRAYS, args.split);
        card.disabled_features = Some(without);
        // Much of the time goes into carrying corners through slow memory.
        let small = [
            (Mesh::ATTRIBUTE_COLOR.id, AttributeQuantization::Unorm8),
            (Mesh::ATTRIBUTE_JOINT_WEIGHT.id, AttributeQuantization::Unorm16),
        ];
        plugins = plugins.set(GltfPlugin {
            mesh_compression: MeshCompressionArgs {
                compress_indices: true,
                quantize_attributes: small.to_vec().into(),
                compress_attributes: MeshAttributeCompressionFlags::COMPRESS_NORMAL
                    | MeshAttributeCompressionFlags::COMPRESS_TANGENT
                    | MeshAttributeCompressionFlags::COMPRESS_UV0,
            },
            ..default()
        });
        // Steps on the graphics card that sort what to draw cost more here than they save.
        plugins = plugins.set(PbrPlugin { use_gpu_instance_buffer_builder: args.sort, ..default() });
    }
    let ready = platform::here().graphics().map(|r| RenderCreation::Manual(Box::new(r)));
    let render_creation = ready.unwrap_or_else(|| card.into());
    plugins = plugins.set(RenderPlugin { render_creation, ..default() });
    let phone = cfg!(any(target_os = "android", target_os = "ios"));
    let windowed = args.windowed.unwrap_or_else(crate::store::windowed);
    let mut window = Window {
        title: "Fairwhirl".into(),
        name: Some("io.github.ericcurtin.fairwhirl".into()),
        resolution: crate::display::first_size().into(),
        mode: if phone { WindowMode::BorderlessFullscreen(MonitorSelection::Primary) } else { crate::display::mode(windowed) },
        // One more picture on the way, so that a phone never waits for one to draw in. See `even`.
        desired_maximum_frame_latency: args.latency.or(if cfg!(target_os = "android") { NonZeroU32::new(3) } else { None }),
        // See `display::show`. Not tried on macOS, so there it is visible at once.
        visible: phone || cfg!(target_os = "macos"),
        // X11 shows it small for a moment before it fills the screen, and an empty frame is ugly.
        decorations: windowed || !cfg!(target_os = "linux"),
        prefers_home_indicator_hidden: true,
        prefers_status_bar_hidden: true,
        // A swing may start at the edge of the screen.
        preferred_screen_edges_deferring_system_gestures: ScreenEdge::All,
        ..default()
    };
    args.headless |= !platform::here().window(&mut window);
    if args.headless {
        app.add_plugins(platform::bare(plugins).set(WindowPlugin {
            primary_window: None,
            exit_condition: ExitCondition::DontExit,
            ..default()
        }))
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / args.fps as f64)));
    } else {
        crate::crash::guard();
        app.add_plugins(plugins.set(WindowPlugin { primary_window: Some(window), ..default() }));
    }
}

/// A course by its id or number.
fn course(name: &str) -> usize {
    if name == "range" {
        return fairwhirl_content::course::RANGE_AT;
    }
    let all = fairwhirl_content::courses();
    let number = || name.parse::<usize>().ok().map(|n| n.saturating_sub(1));
    let found = all.iter().position(|x| x.id == name).or_else(number);
    if found.is_none() {
        warn!("no course {name} here, the first one is played");
    }
    found.unwrap_or(0).min(all.len() - 1)
}

/// The picture everything is drawn to when there is no window.
#[derive(Resource, Clone)]
pub struct Target(pub ImageRenderTarget);

pub struct StudioPlugin(pub Args);

impl Plugin for StudioPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.0.clone()).add_systems(Startup, setup);
        if self.0.demo.is_some() {
            if let Some(first) = self.0.demo.as_ref().and_then(|d| d.front()).filter(|w| w.trim().starts_with("play")) {
                let named = first.split_whitespace().find_map(|w| w.strip_prefix("course="));
                app.insert_resource(world::Soon(named.map_or(0, course)));
            }
            app.init_resource::<Fake>().init_resource::<Reel>();
            app.init_resource::<Pilot>().add_systems(PreUpdate, pilot::fly.before(bevy::input::InputSystems));
            app.init_resource::<Finger>().add_systems(PreUpdate, finger::act.before(bevy::input::InputSystems));
            app.add_systems(PreUpdate, run.run_if(not(resource_exists::<Sitting>)));
            app.add_systems(Update, portraits::take.run_if(resource_exists::<Sitting>));
            app.add_systems(PostUpdate, bare.run_if(resource_exists::<Bare>));
            app.add_systems(Last, heard);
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
    /// Who of a group swings on the screen, from 1.
    thumb: usize,
    /// Shots sent over the network.
    wired: u32,
    until: Option<Stage>,
    settle: u32,
    film: bool,
    pipe: Option<Mutex<Child>>,
    skip: u32,
    files: Vec<String>,
    tries: u32,
    /// Seconds each frame took since the last picture.
    spent: Vec<f32>,
    /// Processor time of all threads at the last picture.
    work: f32,
    /// Plays the holes by itself. Seconds in this stage, and what was done.
    auto: Option<(f32, u8, Stage)>,
    result: bool,
    /// Waits until no course is on its way.
    fetch: bool,
    /// Presses anything: seconds left, seconds to the next press.
    monkey: Option<(f32, f32, fairwhirl_core::Rng)>,
}

/// A phone was asked to turn: the picture or the window gets its other shape.
pub fn turned(w: &mut World, way: Way) {
    let other = |s: UVec2| way != Way::Free && (s.x > s.y) != (way == Way::Sideways);
    if !w.resource::<Args>().phone {
        return;
    }
    if let Some(t) = w.get_resource::<Target>().map(|t| t.0.handle.clone()) {
        let mut images = w.resource_mut::<Assets<Image>>();
        let Some(s) = images.get(&t).map(|i| i.size()).filter(|s| other(*s)) else { return };
        if let Some(mut i) = images.get_mut(&t) {
            i.resize(Extent3d { width: s.y, height: s.x, depth_or_array_layers: 1 });
        }
        fit(w, s.yx());
        return;
    }
    let mut windows = w.query_filtered::<&mut Window, With<PrimaryWindow>>();
    if let Ok(mut win) = windows.single_mut(w) {
        let s = win.physical_size();
        if other(s) {
            win.resolution.set_physical_resolution(s.y, s.x);
        }
    }
}

/// As if the window got this size.
fn fit(w: &mut World, size: UVec2) {
    let mut state = bevy::ecs::system::SystemState::<(
        Res<Quality>,
        Query<(&camera::Small, &mut Projection)>,
        ResMut<Assets<Image>>,
        ResMut<Assets<camera::Picture>>,
    )>::new(w);
    if let Ok((q, mut small, mut images, mut pictures)) = state.get_mut(w)
        && let Ok(s) = small.single_mut()
    {
        crate::display::fit(size, &q, s, &mut images, &mut pictures);
    }
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut pictures: ResMut<Assets<camera::Picture>>,
    args: Res<Args>,
    q: Res<Quality>,
) {
    let (w, h) = args.size;
    if args.headless {
        // Without bytes here, as a real screen has none.
        let mut img = camera::canvas(UVec2::new(w, h), TextureFormat::Rgba8UnormSrgb);
        img.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        let target = ImageRenderTarget { handle: images.add(img), scale_factor: args.scale };
        camera::spawn(&mut commands, &mut images, &mut pictures, &q, Some(target.clone()), UVec2::new(w, h));
        commands.insert_resource(Target(target.clone()));
        if args.film.is_some() {
            commands.spawn(Readback::texture(target.handle)).observe(frame);
        }
    } else {
        camera::spawn(&mut commands, &mut images, &mut pictures, &q, None, crate::display::first_size().into());
    }
}

static FILMED: AtomicU32 = AtomicU32::new(0);
static FPS: AtomicU32 = AtomicU32::new(60);

/// Seconds of film so far.
pub fn filmed() -> f32 {
    FILMED.load(Ordering::Relaxed) as f32 / FPS.load(Ordering::Relaxed) as f32
}

/// A film has no sound. This tells what would be heard, and when.
fn heard(
    mut sounds: MessageReader<Sound>,
    reel: Res<Reel>,
    loops: Query<&Loop>,
    mut told: Local<std::collections::BTreeMap<String, f32>>,
) {
    for s in sounds.read().filter(|_| reel.film) {
        info!("heard {:.3} {} {:.3} {:.3}", filmed(), s.file, s.volume, s.speed);
    }
    if !reel.film {
        return;
    }
    let mut now: std::collections::BTreeMap<_, _> = told.keys().map(|f| (f.clone(), 0.0)).collect();
    for l in &loops {
        *now.entry(l.file.clone()).or_default() += l.volume;
    }
    for (file, volume) in now {
        let before = told.get(&file).copied().unwrap_or(0.0);
        if (volume - before).abs() > 0.03 * before.max(0.01) || (volume == 0.0 && before != 0.0) {
            info!("lasts {:.3} {file} {volume:.4}", filmed());
            told.insert(file, volume);
        }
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
        FILMED.fetch_add(1, Ordering::Relaxed);
        FPS.store(args.fps, Ordering::Relaxed);
        let sent = e.data.chunks(e.data.len() / rows).take(rows).try_for_each(|r| i.write_all(&r[..row]));
        if let Err(e) = sent {
            error!("film: {e}");
        }
    }
}

/// Seconds of processor time so far, where the system tells. Hardly changes when others are busy.
fn worked() -> f32 {
    let line = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let after = line.rsplit(')').next().unwrap_or_default();
    after.split_whitespace().skip(11).take(2).filter_map(|v| v.parse::<f32>().ok()).sum::<f32>() / 100.0
}

/// Pictures without the interface: `hide hud`.
#[derive(Resource)]
struct Bare;

fn bare(mut roots: Query<&mut Visibility, (With<Node>, Without<ChildOf>, Without<camera::Front>)>) {
    roots.iter_mut().for_each(|mut v| _ = v.set_if_neq(Visibility::Hidden));
}

/// How many different pieces each model brings: every pair of a shape and a material is drawn by itself.
fn sorts(w: &mut World) {
    fn of<M: Material>(w: &mut World, out: &mut Vec<(bevy::asset::UntypedAssetId, bevy::asset::UntypedAssetId, bool)>) {
        let mut seen = w.query::<(&Mesh3d, &MeshMaterial3d<M>, &ViewVisibility, Has<NotShadowCaster>)>();
        out.extend(seen.iter(w).filter(|s| s.2.get()).map(|s| (s.0.id().untyped(), s.1.id().untyped(), !s.3)));
    }
    let mut all = vec![];
    of::<StandardMaterial>(w, &mut all);
    of::<world::kit::FoliageMaterial>(w, &mut all);
    of::<crate::people::skin::SkinMaterial>(w, &mut all);
    of::<world::woods::WoodsMaterial>(w, &mut all);
    of::<world::land::GroundMaterial>(w, &mut all);
    of::<world::grass::GrassMaterial>(w, &mut all);
    of::<world::moving::FlowMaterial>(w, &mut all);
    all.sort();
    all.dedup_by_key(|p| (p.0, p.1));
    let paints: std::collections::HashSet<_> = all.iter().map(|p| p.1).collect();
    info!("{} different pieces with {} materials", all.len(), paints.len());
    let server = w.resource::<AssetServer>();
    let mut by = std::collections::BTreeMap::<String, (usize, usize)>::new();
    for (mesh, _, casts) in &all {
        let e = by.entry(server.get_path(*mesh).map_or("made here".into(), |p| p.path().display().to_string())).or_default();
        *e = (e.0 + 1, e.1 + *casts as usize);
    }
    let mut by: Vec<_> = by.into_iter().collect();
    by.sort_by_key(|a| std::cmp::Reverse(a.1));
    by.iter().take(60).for_each(|(n, (k, c))| info!("{k:4} pieces, {c} with a shadow, of {n}"));
}

fn census(w: &mut World) {
    use bevy::camera::visibility::VisibleEntities;
    // Corners and parts in the picture, those that only throw a shadow into it, and how near the nearest is.
    let mut all = std::collections::BTreeMap::<String, ([usize; 2], [usize; 2], f32)>::new();
    let mut eye = w.query_filtered::<(&VisibleEntities, &GlobalTransform), With<camera::Eye>>();
    let Ok((shown, eye)) = eye.single(w) else { return };
    let shown: std::collections::HashSet<Entity> = shown.get(std::any::TypeId::of::<Mesh3d>()).iter().copied().collect();
    let eye = eye.translation();
    let mut seen = w.query::<(Entity, &Mesh3d, &ViewVisibility, &GlobalTransform)>();
    let (server, meshes) = (w.resource::<AssetServer>(), w.resource::<Assets<Mesh>>());
    for (e, m, _, t) in seen.iter(w).filter(|s| s.2.get()) {
        let name = server.get_path(m.0.id()).map_or("made here".into(), |p| p.path().display().to_string());
        let size = meshes.get(&m.0).and_then(|m| m.try_attribute(Mesh::ATTRIBUTE_POSITION).ok()).map_or(0, |a| a.len());
        let k = !shown.contains(&e) as usize;
        let one = all.entry(name).or_insert(([0; 2], [0; 2], f32::MAX));
        (one.0[k], one.1[k], one.2) = (one.0[k] + size, one.1[k] + 1, one.2.min(t.translation().distance(eye)));
    }
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by_key(|a| std::cmp::Reverse(a.1.0));
    let sum = |k: usize| (all.iter().map(|a| a.1.0[k]).sum::<usize>(), all.iter().map(|a| a.1.1[k]).sum::<usize>());
    let ((a, b), (c, d)) = (sum(0), sum(1));
    info!("{a} corners in {b} parts in the picture, {c} in {d} for shadows only");
    for (n, (v, k, near)) in all.iter().take(34) {
        info!("{:6} corners in {} of {n}, nearest {near:.0} m; {} in {} for shadows", v[0], k[0], v[1], k[1]);
    }
    sorts(w);
    type Paint = (Has<ImageNode>, Has<BackgroundGradient>, Has<BoxShadow>, Has<Text>);
    let mut flat = w.query::<(&ComputedNode, &InheritedVisibility, Option<&BackgroundColor>, Paint)>();
    let mut flat: Vec<_> = (flat.iter(w).filter(|n| n.1.get()))
        .map(|(n, _, b, p)| (n.size, b.map_or(0.0, |b| b.0.alpha()), p))
        .filter(|(_, b, p)| *b > 0.0 || p.0 || p.1 || p.2 || p.3)
        .collect();
    flat.sort_by_key(|n| std::cmp::Reverse(n.0.element_product() as u32));
    info!("{} painted pieces of the interface", flat.len());
    for (size, back, (image, slope, shadow, text)) in flat.iter().take(24) {
        info!("{size} back {back:.2} image {image} slope {slope} shadow {shadow} text {text}");
    }
}

fn hide(w: &mut World, what: &str) {
    if what == "hud" {
        w.insert_resource(Bare);
        return;
    }
    fn of<M: Material>(w: &mut World) -> Vec<Entity> {
        w.query_filtered::<Entity, With<MeshMaterial3d<M>>>().iter(w).collect()
    }
    let list = match what {
        "ground" => of::<world::land::GroundMaterial>(w),
        "grass" => of::<world::grass::GrassMaterial>(w),
        "foliage" => of::<world::kit::FoliageMaterial>(w),
        "water" => of::<world::water::WaterMaterial>(w),
        "sky" => of::<world::sky::SkyMaterial>(w),
        "woods" => of::<world::woods::WoodsMaterial>(w),
        "skin" => of::<crate::people::skin::SkinMaterial>(w),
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
    (mut fake, mut pilot, mut finger): (ResMut<Fake>, ResMut<Pilot>, ResMut<Finger>),
    mut director: ResMut<Director>,
    (mut profile, mut roster): (ResMut<Profile>, ResMut<Roster>),
    mut acts: MessageWriter<Act>,
    mut next: ResMut<NextState<Screen>>,
    mut exit: MessageWriter<AppExit>,
    (game, round, loaded): (Option<Res<Game>>, Option<Res<Round>>, Option<Res<world::Loaded>>),
    (screen, pipes, time, target): (Res<State<Screen>>, Res<Pipes>, Res<Time>, Option<Res<Target>>),
    shop: Res<crate::shop::Shop>,
    mut clock: Local<Option<std::time::Instant>>,
) {
    let took = clock.replace(std::time::Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32());
    if *screen.get() == Screen::Loading {
        // A film may start with the loading picture.
        if let Some(d) = args.demo.as_mut().filter(|d| d.front().is_some_and(|l| l == "film on")) {
            d.pop_front();
            reel.film = true;
        }
        return;
    }
    reel.spent.push(took);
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
                    "{}: shot {} {:?} from {:?}, {:.0} m left",
                    r.players[r.turn].name,
                    p.strokes + 1,
                    g.club,
                    p.lie,
                    g.map.facts().pin.distance(p.ball.xz())
                );
                *fake = Fake::swing(g.guide(r.turn), 0.0, 0.0, 0.12);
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
    if reel.fetch {
        use crate::shop::State::{Coming, Later, Waiting};
        if shop.items.iter().any(|i| matches!(i.state, Coming(_) | Later(_) | Waiting(_))) {
            return;
        }
        reel.fetch = false;
    }
    if let Some((left, pause, rng)) = &mut reel.monkey {
        (*left, *pause) = (*left - time.delta_secs(), *pause - time.delta_secs());
        if *pause <= 0.0 {
            *pause = rng.range(0.05, 0.9) as f32;
            let pick = rng.unit();
            commands.queue(move |w: &mut World| monkey(w, pick));
        }
        if *left <= 0.0 {
            reel.monkey = None;
        }
        return;
    }
    if reel.wait > 0.0 {
        // After `halt` the clock of the game stands, and only pictures count.
        reel.wait -= if time.delta_secs() > 0.0 { time.delta_secs() } else { 1.0 / 30.0 };
        return;
    }
    if pilot.busy() || finger.busy() {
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
        // A controller and nothing else.
        "pad" => {
            if !pilot.order(&words[1..]) {
                warn!("no such thing on a controller: {line}");
            }
        }
        // A finger, a mouse or a keyboard and nothing else, see `finger.rs`.
        "finger" | "mouse" | "keys" => {
            let by = match words[0] {
                "mouse" => finger::By::Mouse,
                "keys" => finger::By::Keys,
                _ => finger::By::Finger,
            };
            if !finger.order(by, &words[1..], profile.settings.reach) {
                warn!("no such thing with a {}: {line}", words[0]);
            }
        }
        "auto" => reel.auto = (words.get(1) != Some(&"off")).then_some((0.0, 0, Stage::Loading)),
        "until" if words.get(1) == Some(&"results") => reel.result = true,
        "until" if words.get(1) == Some(&"fetched") => reel.fetch = true,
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
                Some("real") => Putting::Real,
                Some("own") => Putting::Own,
                _ => Putting::OnScreen,
            };
            // Without a word about it real balls have what anybody gets.
            if key("rule").is_some() {
                profile.settings.putting_real = Some(rule);
            }
            profile.settings.rule = PuttRule { putting: rule, fringe: false, tees: profile.settings.rule.tees, ..default() };
            let players = seats(&mut profile, &mut roster, key("golfer").unwrap_or("juno"));
            for (i, s) in players.iter().enumerate() {
                if let Some(p) = roster.edit(&mut profile, s.who) {
                    p.settings.thumb = i + 1 == reel.thumb;
                }
            }
            // One of the games of the range.
            use fairwhirl_core::games::{Grade, Sport};
            let grade = match key("grade") {
                Some("hard") => Grade::Hard,
                Some("medium") => Grade::Medium,
                _ => Grade::Easy,
            };
            let sport = match key("game") {
                Some("rings") => Some(Sport::Rings),
                Some("boats") => Some(Sport::Boats),
                Some("pin") => Some(Sport::Pin),
                Some("drive") => Some(Sport::Drive),
                Some("approach") => Some(Sport::Approach),
                Some("zone") => Some(Sport::Zone),
                Some("chips") => Some(Sport::Chips),
                Some("putts") => Some(Sport::Putts),
                _ => None,
            };
            let contest = sport.map(|s| (s, grade));
            let many = players.len();
            let flag = match sport {
                Some(Sport::Pin) => grade.flag().0,
                Some(_) => 6,
                _ => profile.settings.field.flag,
            };
            commands.insert_resource(Plan {
                course: key("course").map_or(
                    if sport.is_some() || key("mode") == Some("range") { fairwhirl_content::course::RANGE_AT } else { 0 },
                    course,
                ),
                first: knum("hole").map_or(0, |h| (h as usize).clamp(1, 18) - 1),
                holes: knum("holes").map_or(1, |h| (h as usize).clamp(1, 18)),
                mode: match key("mode") {
                    Some("practice") => Mode::Practice,
                    Some("range") => Mode::Range,
                    Some("lesson") => Mode::Lesson,
                    _ if sport.is_some() => Mode::Range,
                    _ => Mode::Stroke,
                },
                players,
                field: crate::app::Field {
                    flag,
                    goal: if sport.is_some() { Goal::Flag } else { profile.settings.field.goal },
                    ..profile.settings.field
                },
                fit: words.contains(&"fit"),
                chip: words.contains(&"chip"),
                seed: knum("seed").map_or(7, |s| s as u64),
                duel: key("rival").is_some(),
                rival: key("rival").map(|g| {
                    let fit = crate::play::rival::fit(&profile, g, false).0;
                    (g.to_string(), knum("form").map_or(fit, |form| crate::app::Bot { form, ..fit }))
                }),
                house: profile.settings.house,
                contest,
                friends: {
                    use fairwhirl_core::group::{Count, Friends};
                    Friends {
                        count: match key("count") {
                            Some("points") => Count::Points,
                            Some("skins") => Count::Skins,
                            _ => Count::Strokes,
                        },
                        sides: knum("teams").map_or(0, |n| n as u8),
                        small: words.contains(&"small"),
                        stake: knum("stake").map_or(0, |n| n as u32),
                        ..default()
                    }
                },
                teams: knum("teams").map_or_else(Vec::new, |n| (0..many).map(|i| (i % (n as usize).max(1)) as u8).collect()),
                ..default()
            });
            next.set(Screen::Play);
            reel.settle = 3;
        }
        "screen" => {
            let to = match words.get(1).copied().unwrap_or("home") {
                "title" => Screen::Title,
                "golfers" => Screen::Golfers,
                "who" => Screen::Who,
                "name" => Screen::Name,
                "players" => Screen::Players,
                "courses" => Screen::Courses,
                // With one of every kind where nothing can be fetched.
                "shelf" => {
                    commands.queue(|w: &mut World| {
                        if !w.resource::<crate::shop::Shop>().open {
                            let sample = crate::shop::Shop::sample(w.resource());
                            w.insert_resource(sample);
                        }
                    });
                    Screen::Shelf
                }
                "rules" => Screen::Rules,
                "friends" => Screen::Friends,
                "games" => Screen::Games,
                "drills" => Screen::Drills,
                "cup" => Screen::Cup,
                "results" => Screen::Results,
                "progress" => Screen::Progress,
                "settings" => Screen::Settings,
                "sensor" => Screen::Sensor,
                _ => Screen::Home,
            };
            next.set(to);
            reel.settle = 6;
        }
        // Presses the button with these words on it, as a player would.
        "tap" => {
            let said = words[1..].join(" ");
            commands.queue(move |w: &mut World| tap(w, &said));
        }
        // Presses anything for so many seconds.
        "monkey" => {
            let seed = knum("seed").map_or(1, |s| s as u64);
            reel.monkey = Some((num(1).unwrap_or(20.0) as f32, 0.0, fairwhirl_core::Rng::new(seed)));
        }
        // A shot from the simulated monitor. With numbers: ball mph, angle, direction, spin, axis, club mph, attack, path,
        // face, and the seconds of backswing and downswing.
        "fire" => {
            let mph = |i| num(i).map(|v| v * fairwhirl_core::units::MPH);
            let mut more = fairwhirl_core::Measured::default();
            more.set(fairwhirl_core::Value::Backswing, num(10));
            more.set(fairwhirl_core::Value::Downswing, num(11));
            let shot = mph(1).map(|v| fairwhirl_sensors::Measurements {
                ball_speed: Some(v),
                angle: num(2),
                direction: num(3),
                spin: num(4),
                axis: num(5),
                club_speed: mph(6),
                attack: num(7),
                path: num(8),
                face: num(9),
                more,
                ..default()
            });
            commands.queue(move |w: &mut World| _ = w.write_message(crate::sensor::Fire(shot)));
        }
        // The same numbers as a connector program sends them, over the network.
        "wire" => {
            let n = |i, or: f64| num(i).unwrap_or(or);
            let port = profile.settings.port;
            // Without numbers it only connects.
            if words.len() < 2 {
                wire(port, String::new());
                return;
            }
            let message = format!(
                r#"{{"DeviceID":"Script","Units":"Yards","ShotNumber":{},"APIversion":"1","BallData":{{"Speed":{},"VLA":{},"HLA":{},"TotalSpin":{},"SpinAxis":{}}},"ClubData":{{"Speed":{},"AngleOfAttack":{},"Path":{},"FaceToTarget":{}}},"ShotDataOptions":{{"ContainsBallData":true,"ContainsClubData":true,"LaunchMonitorIsReady":true,"LaunchMonitorBallDetected":true,"IsHeartBeat":false}}}}"#,
                reel.wired + 1,
                n(1, 150.0),
                n(2, 12.0),
                n(3, 0.0),
                n(4, 2600.0),
                n(5, 0.0),
                n(6, 105.0),
                n(7, 0.0),
                n(8, 0.0),
                n(9, 0.0),
            );
            reel.wired += 1;
            wire(port, message);
        }
        "mulligan" => _ = acts.write(Act::Mulligan),
        "next" => _ = acts.write(Act::Next),
        "view" => _ = acts.write(Act::View),
        "grid" => _ = acts.write(Act::Grid),
        "suggest" => _ = acts.write(Act::Suggest),
        "replay" => _ = acts.write(Act::Replay),
        "pause" => _ = acts.write(Act::Pause),
        "resume" => _ = acts.write(Act::Resume),
        // The balls of the range on the pause page, and one of them out: `out 3`.
        "listed" => _ = acts.write(Act::Balls),
        // What the clubs do, some balls with each one, and which picture: `picture 2`.
        "clubs" => _ = acts.write(Act::Clubs),
        "fit" => _ = acts.write(Act::Fit),
        "known" => commands.queue(|w: &mut World| {
            let times = ui::bag::made_up(&mut w.resource_mut::<Profile>());
            w.resource_mut::<ui::Desk>().times = Some(times);
        }),
        "picture" => _ = commands.write_message(ui::Tapped(ui::Tap::Picture(num(1).unwrap_or(1.0) as i32))),
        "out" => _ = acts.write(Act::Out(num(1).unwrap_or(1.0).max(1.0) as usize - 1)),
        // The next club, `club -1` the one before, or by name: `club iron`.
        "club" => {
            let club = match words.get(1).copied().unwrap_or_default() {
                "driver" => Some(Club::Driver),
                "iron" => Some(Club::Iron7),
                "wedge" => Some(Club::Sand),
                "putter" => Some(Club::Putter),
                _ => None,
            };
            if club.is_none() {
                acts.write(Act::Club(num(1).unwrap_or(1.0) as i32));
            } else {
                commands.queue(move |w: &mut World| {
                    if let Some(mut g) = w.get_resource_mut::<Game>() {
                        (g.club, g.chosen) = (club.unwrap_or(g.club), club);
                    }
                });
            }
        }
        "dropzone" => _ = acts.write(Act::Drop),
        "hitwith" => _ = acts.write(Act::HitWith(num(1).unwrap_or(0.0) as i32)),
        "aim" => _ = acts.write(Act::Aim(num(1).unwrap_or(0.0))),
        "shape" => _ = acts.write(Act::Shape(num(1).unwrap_or(0.0), num(2).unwrap_or(0.0))),
        "swing" | "best" => {
            let guide = game.as_ref().zip(round.as_ref()).map_or(1.0, |(g, r)| g.guide(r.turn));
            let power = num(1).unwrap_or(guide);
            *fake = Fake::swing(power, knum("line").unwrap_or(0.0), knum("tempo").unwrap_or(0.0), knum("hold").unwrap_or(0.12));
        }
        // Which variant of the effects is next: `effect 2`, or any again: `effect`.
        "effect" => {
            let n = num(1).map(|n| n as usize);
            commands.queue(move |w: &mut World| w.resource_mut::<crate::wow::Wow>().fixed = n);
        }
        // Into the hole, from anywhere.
        "sink" => commands.run_system_cached_with(crate::play::sink::sink, num(1).unwrap_or(0.0)),
        // A swipe while the ball flies: right, forward. 1 is all there is.
        "twist" => {
            let way = glam::DVec2::new(num(1).unwrap_or(0.0), num(2).unwrap_or(0.0));
            commands.queue(move |w: &mut World| {
                if let Some(mut g) = w.get_resource_mut::<Game>() {
                    g.push(crate::play::Push { ago: 0.0, way });
                }
                w.write_message(Moment::Twist);
            });
        }
        // Puts the ball so many metres right of and in front of the pin, or where the ground slopes: `drop uphill`.
        // `drop RIGHT FRONT SHOTS`: metres from the pin, and how many shots it took to get there.
        "drop" => {
            let before = num(3).map_or(1, |n| n as _);
            let (mut x, mut z) = (num(1).unwrap_or(0.0), num(2).unwrap_or(6.0));
            let left = profile.settings.left_handed;
            if let (None, Some(want), Some(g)) = (num(1), words.get(1), &game) {
                match sloping(&g.map, want, left) {
                    Some(at) => (x, z) = (at.x, at.y),
                    None => warn!("no ground for {want} on this hole"),
                }
            }
            commands.queue(move |w: &mut World| {
                let turn = w.resource::<Round>().turn;
                if let Some(mut g) = w.get_resource_mut::<Game>() {
                    let at = g.map.pin + glam::DVec2::new(x, z);
                    let y = g.map.height(at.x, at.y);
                    let lie = g.map.surface(at.x, at.y);
                    let play = &mut g.plays[turn];
                    (play.ball, play.lie) = (glam::DVec3::new(at.x, y, at.y), lie);
                    play.strokes = play.strokes.max(before);
                    g.stage = Stage::Rest;
                }
                w.write_message(Act::Next);
            });
            reel.settle = 3;
        }
        // `hold here`: the camera stays where it is, whatever happens.
        "hold" if words.get(1) == Some(&"here") => commands.queue(|w: &mut World| {
            let mut eyes = w.query_filtered::<(&Transform, &Projection), With<camera::Eye>>();
            if let Ok((t, p)) = eyes.single(w)
                && let Some(p) = camera::lens(p)
            {
                let view = View { eye: t.translation, look: t.translation + t.forward() * 5.0, fov: p.fov };
                w.resource_mut::<Director>().hold = Some(view);
            }
        }),
        "hold" => {
            // `hold flag degrees,far,up,fov` goes round the flag. At 0 the wind blows away from the camera.
            if let (Some(&"flag"), Some(w)) = (words.get(1), loaded.as_ref()) {
                let n: Vec<f32> = words.get(2).unwrap_or(&"").split(',').filter_map(|x| x.parse().ok()).collect();
                let n = |i: usize, or: f32| n.get(i).copied().unwrap_or(or);
                let at = |p: Vec3| p.with_y(w.map.height(p.x as f64, p.z as f64).max(0.0) as f32);
                let pin = at(Vec3::new(w.map.pin.x as f32, 0.0, w.map.pin.y as f32));
                let blows = Vec3::new(w.order.wind.x, 0.0, w.order.wind.y).normalize_or(Vec3::X);
                let eye = at(pin - Quat::from_rotation_y(n(0, 0.0).to_radians()) * blows * n(1, 6.0)) + Vec3::Y * n(2, 1.6);
                director.hold = Some(View { eye, look: pin + Vec3::Y * 1.2, fov: n(3, camera::FOV) });
                reel.settle = 4;
                return;
            }
            // `hold near x,y,z,...` counts from the ball: to the right, up, and back from the target.
            let near = words.get(1) == Some(&"near");
            let list = words.get(1 + near as usize).unwrap_or(&"");
            let mut n: Vec<f32> = list.split(',').filter_map(|x| x.parse().ok()).collect();
            if let (true, true, Some(g), Some(r)) = (near, n.len() >= 6, &game, &round) {
                let (b, f) = (g.play(r.turn).ball.as_vec3(), g.aim_dir());
                for i in [0, 3] {
                    let p = b + Vec3::new(-f.z, 0.0, f.x) * n[i] - f * n[i + 2];
                    (n[i], n[i + 2]) = (p.x, p.z);
                }
            }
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
            let mut v = std::mem::take(&mut reel.spent);
            v.sort_by(f32::total_cmp);
            let at = |k: f32| v.get((v.len() as f32 * k) as usize).map_or(0.0, |t| t * 1000.0);
            let work = worked();
            let each = (work - std::mem::replace(&mut reel.work, work)) * 1000.0 / v.len().max(1) as f32;
            let n = v.len();
            info!("{name}: {:.1} ms a frame, one in twenty over {:.1}, processor {each:.1}, {n} frames", at(0.5), at(0.95));
            let file = format!("{}/{name}.png", args.out);
            std::fs::remove_file(&file).ok();
            let shot = target.map_or_else(Screenshot::primary_window, |t| Screenshot(RenderTarget::Image(t.0.clone())));
            commands.spawn(shot).observe(save_to_disk(file.clone()));
            reel.files.push(file);
            reel.settle = 2;
        }
        // Everybody, or those named, one picture each.
        "portraits" => commands.insert_resource(Sitting::new(&words[1..])),
        // The work of the graphics card on one line.
        "cost" => {
            let name = words.get(1).copied().unwrap_or("cost").to_string();
            commands.queue(move |w: &mut World| {
                let all = w.resource::<bevy::diagnostic::DiagnosticsStore>();
                let mut v: Vec<_> = all
                    .iter()
                    .filter_map(|d| {
                        Some((d.path().to_string().strip_suffix("/elapsed_gpu")?.replace("render/", ""), d.average()?))
                    })
                    .collect();
                v.sort_by(|a, b| b.1.total_cmp(&a.1));
                let sum: f64 = v.iter().map(|x| x.1).sum();
                let list: Vec<_> = v.iter().take(6).map(|(n, t)| format!("{n} {t:.1}")).collect();
                info!("cost {name}: {sum:.1} ms, {}", list.join(", "));
            });
        }
        // Where the time of a frame goes, in milliseconds.
        "stats" => commands.queue(|w: &mut World| {
            crate::pace::costs(w.resource());
            // Pictures and shapes still held in memory beside the copies on the graphics card.
            let mb = |n: usize| n as f64 / 1e6;
            let held: usize = w.resource::<Assets<Image>>().iter().filter_map(|i| Some(i.1.data.as_ref()?.len())).sum();
            let shapes = w.resource::<Assets<Mesh>>();
            let kept = shapes
                .iter()
                .filter(|m| !m.1.asset_usage.is_empty() && m.1.asset_usage.contains(bevy::asset::RenderAssetUsages::MAIN_WORLD));
            let size: usize = kept.map(|m| m.1.get_vertex_buffer_size() + m.1.indices().map_or(0, |i| i.len() * 4)).sum();
            let own = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
            let rss = own.lines().find(|l| l.starts_with("VmRSS")).unwrap_or_default().to_string();
            info!("memory: {:.0} MB of pictures, {:.0} MB of shapes in {}, {rss}", mb(held), mb(size), shapes.len());
        }),
        // Draws depth first or not, to see what it costs.
        "prepass" => {
            let on = words.get(1) != Some(&"off");
            commands.queue(move |w: &mut World| {
                let eyes: Vec<_> = w.query_filtered::<Entity, With<camera::Eye>>().iter(w).collect();
                for e in eyes {
                    let mut e = w.entity_mut(e);
                    if on {
                        e.insert(bevy::core_pipeline::prepass::DepthPrepass)
                    } else {
                        e.remove::<bevy::core_pipeline::prepass::DepthPrepass>()
                    };
                }
            });
            reel.settle = 3;
        }
        // As if the window got another size: `window 2460 1080`.
        "window" => {
            let size = UVec2::new(num(1).unwrap_or(1280.0) as u32, num(2).unwrap_or(720.0) as u32);
            commands.queue(move |w: &mut World| fit(w, size));
        }
        // Smooth edges and soft shadows: `edges 4`, `soft off`.
        "edges" | "soft" => {
            let (edges, n, on) = (words[0] == "edges", num(1), words.get(1) != Some(&"off"));
            commands.queue(move |w: &mut World| {
                let eyes: Vec<_> = w.query_filtered::<Entity, With<camera::Eye>>().iter(w).collect();
                for e in eyes {
                    if edges {
                        w.entity_mut(e).insert(camera::edges(n.unwrap_or(1.0) as u32));
                    } else {
                        w.entity_mut(e).insert(camera::shade(on));
                    }
                }
            });
            reel.settle = 3;
        }
        // Metres from the camera where pictures replace tree models: `models 1` before `play`.
        "models" => {
            let far = num(1).unwrap_or(100.0) as f32;
            commands.queue(move |w: &mut World| w.resource_mut::<Quality>().models = far);
        }
        // Which models have the most corners on the screen.
        "census" => commands.queue(census),
        // Takes one kind of thing away, to see what it costs.
        // `sum -` begins, `sum NAME` writes what frames cost since then (with `--pace`).
        "sum" => _ = crate::pace::CALLED.lock().map(|mut c| *c = Some(words.get(1).unwrap_or(&"-").to_string())),
        // Parts of the quality one by one: `try pixels=0.3 edges=1 shadow=0 models=20 trees=0.2 crowd=0 grass=0`.
        "try" => {
            let v = ["pixels", "edges", "shadow", "models", "trees", "crowd", "grass"].map(&knum);
            commands.queue(move |w: &mut World| {
                let mut q = w.resource_mut::<Quality>();
                let [pixels, edges, shadow, models, trees, crowd, grass] = v.map(|v| v.map(|v| v as f32));
                q.pixels = pixels.unwrap_or(q.pixels);
                q.msaa = edges.map_or(q.msaa, |e| e as u32);
                q.shadow_size = shadow.map_or(q.shadow_size, |s| s as usize);
                q.models = models.unwrap_or(q.models);
                q.trees = trees.unwrap_or(q.trees);
                q.crowd = crowd.unwrap_or(q.crowd);
                q.grass_reach = grass.unwrap_or(q.grass_reach);
            });
        }
        "hide" => {
            let what = words.get(1).unwrap_or(&"").to_string();
            commands.queue(move |w: &mut World| hide(w, &what));
        }
        // The world stands still, and `finest on` shows no plainer shapes: two pictures of the same moment.
        "halt" => commands.queue(|w: &mut World| w.resource_mut::<Time<Virtual>>().pause()),
        "thaw" => commands.queue(|w: &mut World| w.resource_mut::<Time<Virtual>>().unpause()),
        "finest" => world::detail::FINEST.store(words.get(1) != Some(&"off"), Ordering::Relaxed),
        // As if another app came to the front, and back.
        "away" => commands.queue(|w: &mut World| {
            w.insert_resource(crate::away::Always);
            w.write_message(bevy::window::AppLifecycle::Suspended);
        }),
        "back" => commands.queue(|w: &mut World| {
            w.write_message(bevy::window::AppLifecycle::Running);
        }),
        "lost" => crate::away::PRETEND.store(true, Ordering::Relaxed),
        "memory" => commands.queue(|w: &mut World| {
            crate::memory::note("this moment", w.get_resource());
            crate::memory::largest(w.resource(), w.get_resource());
        }),
        // A phone with a camera hole: pixels from the left, top, right and bottom.
        "safe" => {
            let v: Vec<f32> = words.get(1).unwrap_or(&"").split(',').filter_map(|x| x.parse().ok()).collect();
            let v = Insets::new(v.try_into().unwrap_or_default());
            commands.queue(move |w: &mut World| safe(w, v));
            reel.settle = 6;
        }
        "film" => {
            let on = words.get(1) != Some(&"off");
            if on && !reel.film {
                reel.skip = 4;
            }
            reel.film = on;
        }
        "set" => {
            // Numbers of each club as an older version left them.
            if key("clubs") == Some("old") {
                let p = &mut profile.progress;
                p.counts.insert(fairwhirl_core::progress::Metric::SensorSwings, 34.0);
                p.bests.sensor.carry.insert(fairwhirl_core::Club::Iron6, 100.0);
                let shot = fairwhirl_core::progress::ClubShot {
                    day: 0,
                    carry: 128.0,
                    offline: 0.0,
                    good: true,
                    real: true,
                    all: default(),
                };
                p.loose.extend([shot; 10]);
            }
            let s = &mut profile.settings;
            if let Some(t) = knum("text") {
                s.text = t as f32;
            }
            if let Some(h) = key("screen") {
                s.hold = match h {
                    "upright" => Hold::Upright,
                    "sideways" => Hold::Sideways,
                    "free" => Hold::Free,
                    _ => Hold::Auto,
                };
            }
            if let Some(c) = knum("calm") {
                s.calm = c > 0.0;
            }
            if let Some(w) = key("effects") {
                s.wild = match w {
                    "some" => Wild::Some,
                    "off" => Wild::Off,
                    _ => Wild::Full,
                };
            }
            if let Some(m) = key("with") {
                s.with = match m {
                    "right" => Scheme::Right,
                    "clicks" => Scheme::Clicks,
                    _ => Scheme::Left,
                };
            }
            if let Some(m) = key("meter") {
                s.meter = match m {
                    "left" => MeterSide::Left,
                    "right" => MeterSide::Right,
                    _ => MeterSide::Hand,
                };
            }
            if let Some(k) = knum("short") {
                s.short = if k > 0.0 { Short::Screen } else { Short::Off };
            }
            if let Some(h) = key("help") {
                s.assist = match h {
                    "standard" => Assist::Standard,
                    "expert" => Assist::Expert,
                    "bare" => Assist::Bare,
                    _ => Assist::Relaxed,
                };
            }
            if let Some(l) = knum("left") {
                s.left_handed = l > 0.0;
            }
            if let Some((g, i)) = key("wear").and_then(|w| w.split_once(':')) {
                s.outfits.insert(g.into(), i.parse().unwrap_or(0));
            }
            if let Some(u) = key("units") {
                s.units = if u == "metres" { Units::Metres } else { Units::Yards };
            }
            // Only without `--quality`, which holds one for good.
            if let Some(q) = key("quality") {
                s.quality = Tier::named(q);
            }
            if let Some(g) = knum("shown") {
                s.camera = if g > 0.0 { crate::app::SensorView::Behind } else { crate::app::SensorView::Eyes };
            }
            if let Some(n) = knum("line") {
                s.line = n as f32 / 100.0;
            }
            // The range: `set flag=2 light=1 gust=4 to=3`, before `play course=range mode=range`.
            let f = &mut s.field;
            f.flag = knum("flag").map_or(f.flag, |n| n as usize);
            // A painted ring or fairway: `set ring=150`, `set lane=30`, `set every=3 near=60 long=120`.
            if let Some(n) = knum("ring") {
                (f.goal, f.far) = (Goal::Ring, n as u16);
            }
            if let Some(n) = knum("lane") {
                (f.goal, f.wide) = (Goal::Lane, n as u16);
            }
            f.every = knum("every").map_or(f.every, |n| n as u8);
            f.short = knum("near").map_or(f.short, |n| n as u16);
            f.long = knum("long").map_or(f.long, |n| n as u16);
            f.light = knum("light").map_or(f.light, |n| n as usize);
            f.wind = knum("gust").map_or(f.wind, |n| n as f32);
            f.to = knum("to").map_or(f.to, |n| n as u8);
            if let Some(n) = knum("stays") {
                s.stays = n > 0.0;
            }
            // Who of the group swings on the screen, by place: `set thumb=2`, before `play`.
            if let Some(n) = knum("thumb") {
                reel.thumb = n as usize;
            }
            // Most of the help for real balls: `set helped=1`.
            if knum("helped") == Some(1.0) {
                use fairwhirl_core::help::{Curve, Help, Power};
                s.help = Help { curve: Curve::Most, power: Power::ALL[Power::ALL.len() - 1], putts: true, lies: None };
            }
            if key("sensor") == Some("open") {
                s.sensor = crate::app::SensorKind::OpenConnect;
            }
            if key("sensor") == Some("sim") {
                s.sensor = crate::app::SensorKind::Simulated;
            }
            if let Some(n) = knum("tees") {
                s.rule.tees = fairwhirl_core::round::Tees::ALL[(n as usize).min(2)];
            }
            if let Some(x) = knum("xp") {
                profile.progress.xp = x as u64;
            }
        }
        // Friends with a month of golf behind them.
        "crew" => {
            let n = num(1).unwrap_or(4.0) as usize;
            commands.queue(move |w: &mut World| crew(w, n));
            reel.settle = 3;
        }
        // A cup with so many holes played, so much over par on every third: `cup 18 seed=3 over=1`, or its last day: `cup late`.
        "cup" => {
            let (holes, seed) = (num(1).unwrap_or(0.0) as usize, knum("seed").map_or(3, |s| s as u64));
            let (over, late) = (knum("over").map_or(0, |n| n as i32), words.contains(&"late"));
            commands.queue(move |w: &mut World| {
                w.resource_scope(|w, mut me: Mut<Profile>| {
                    let book = w.resource::<crate::app::Book>();
                    crate::play::cup::made_up(&mut me, book, seed, holes, over);
                    if late {
                        me.cup = crate::play::cup::new(&me, book, seed, true);
                    }
                });
            });
            reel.settle = 3;
        }
        // A course record, wherever the round is.
        "cheer" => commands.queue(|w: &mut World| {
            use fairwhirl_core::bests::Size;
            let line = |title: &str, new: &str, old: &str, size| crate::party::Line {
                title: title.into(),
                new: new.into(),
                old: old.into(),
                size,
            };
            let lines = vec![
                line("New course record", "71", "beat Eric\u{2019}s 74", Size::Biggest),
                line("Best back nine", "34", "was 36", Size::Big),
                line("New best on hole 18", "4", "was 5", Size::Big),
            ];
            w.write_message(crate::party::Cheer { who: Some(("Sam".into(), 2)), lines, late: false });
            w.write_message(crate::play::Moment::Cheer(Size::Biggest));
            if let Some(mut g) = w.get_resource_mut::<Game>() {
                g.cheer = Some(Size::Biggest);
                g.feeling = crate::play::Feeling::Record;
                g.motion = crate::play::Motion::Feel(g.feeling, 0.0);
                g.go(Stage::Rest);
            }
        }),
        // So many balls on the range already, of all clubs: `balls 500`.
        "balls" => {
            let n = num(1).unwrap_or(100.0) as usize;
            commands.queue(move |w: &mut World| {
                let Some(g) = w.get_resource::<Game>() else { return };
                let (map, tee) = (g.map.clone(), g.play(0).ball);
                let mut r = fairwhirl_core::Rng::new(5);
                let all: Vec<_> = (0..n)
                    .map(|i| {
                        let club = fairwhirl_core::Club::ALL[i % 14];
                        let (far, side) = (230.0 - (i % 14) as f64 * 13.0 + r.normal() * 7.0, r.normal() * 9.0);
                        let at = |k: f64| {
                            let (x, z) = (tee.x + side * k * k, tee.z - far * k);
                            glam::Vec3::new(x as f32, (map.height(x, z) + 110.0 * k * (1.0 - k)) as f32, z as f32)
                        };
                        let shot = crate::app::LastShot {
                            club,
                            carry: far,
                            total: far + 9.0,
                            offline: side,
                            ball_speed: 55.0,
                            launch: 16.0,
                            spin: 5000.0,
                            club_speed: None,
                            measured: None,
                            all: default(),
                        };
                        crate::app::Struck {
                            shot,
                            hole: 0,
                            path: (0..20).map(|i| at(i as f64 / 19.0)).collect(),
                            out: false,
                            at: None,
                            gone: None,
                            aimed: None,
                            off: false,
                        }
                    })
                    .collect();
                if let Some(mut round) = w.get_resource_mut::<Round>() {
                    round.shots = all;
                }
            });
        }
        // Earlier marks on every hole: `mark drive=200 score=5 pin=9 round=80 speed=60`, or `mark all=5`: a round of fives.
        "mark" => {
            let old = words.contains(&"old");
            let all = knum("all").map(|v| v as u32);
            let (drive, pin, score, round, speed) = (knum("drive"), knum("pin"), knum("score"), knum("round"), knum("speed"));
            commands.queue(move |w: &mut World| {
                let course = w.resource::<crate::app::Book>().courses[0].clone();
                let mut me = w.resource_mut::<Profile>();
                let key = fairwhirl_core::bests::rule_key(me.settings.rule);
                if let Some(n) = all {
                    let (rule, help) = (me.settings.rule, Some(me.settings.assist));
                    let at = |hole| Scene { course: course.id.clone(), hole, rule, sensor: false, counts: true, help };
                    let b = &mut me.progress.bests;
                    (0..18).for_each(|i| _ = b.hole(&at(i), n, 4, 1));
                    b.nine(&at(8), false, n * 9);
                    b.nine(&at(17), true, n * 9);
                    b.round(&at(17), &[n; 18]);
                }
                for sensor in [false, true] {
                    let b = me.progress.bests.book_mut(sensor);
                    (b.drive, b.pin, b.ball_speed) = (drive.or(b.drive), pin.or(b.pin), speed.or(b.ball_speed));
                    let c = b.courses.entry(course.id.clone()).or_default();
                    for i in 0..course.holes.len() as u32 {
                        let h = c.holes.entry(i).or_default();
                        (h.drive, h.pin) = (drive.or(h.drive), pin.or(h.pin));
                        h.score.extend(score.map(|v| (key.clone(), v as u32)));
                    }
                    c.round.extend(round.map(|v| (key.clone(), v as u32)));
                    c.pace.extend(round.map(|v| (key.clone(), vec![v as u32 / 18; 18])));
                }
                // As if all this came from an older version.
                if old {
                    me.progress.bests.air = false;
                    me.progress.bests.renew();
                }
            });
        }
        // The menus' own choices: `desk golfer=juno tab=1 look=2 versus=1 line=3 type=Sam keys=1`.
        // The rules of the next round, by the names they are kept under.
        "rules" => {
            let of = |v: &str| serde_json::from_str(v).unwrap_or_else(|_| serde_json::Value::from(v));
            let all: serde_json::Map<_, _> =
                words[1..].iter().filter_map(|w| w.split_once('=')).map(|(k, v)| (k.to_string(), of(v))).collect();
            match serde_json::from_value(all.into()) {
                Ok(house) => profile.settings.house = house,
                Err(e) => error!("rules: {e}"),
            }
        }
        "let" => {
            acts.write(Act::Let(1));
        }
        "side" => {
            acts.write(Act::Side(num(1).unwrap_or(1.0) as i32));
        }
        "desk" => {
            let holes = key("holes").map(|h| h.split(',').filter_map(|n| n.parse::<usize>().ok()?.checked_sub(1)).collect());
            if let Some(n) = knum("length") {
                commands.queue(move |w: &mut World| {
                    let mut d = w.resource_mut::<crate::ui::Desk>();
                    (d.length, d.picked) = (n as usize, holes.unwrap_or_default());
                });
            }
            let v = ["tab", "look", "versus", "line", "keys", "letters", "sure"].map(&knum);
            let typed = key("type").map(|s| s.replace('_', " "));
            if let Some(g) = key("golfer").map(String::from) {
                commands.queue(move |w: &mut World| {
                    let i = w.resource::<crate::app::Book>().golfers.iter().position(|x| x.id == g);
                    w.resource_mut::<crate::ui::Desk>().golfer = i.unwrap_or(0);
                });
            }
            if let Some(v) = key("trend").and_then(fairwhirl_core::Value::of) {
                commands.queue(move |w: &mut World| w.resource_mut::<crate::ui::Desk>().trend = v);
            }
            commands.queue(move |w: &mut World| desk(w, v, typed));
            reel.settle = 3;
        }
        "scroll" => {
            let y = num(1).unwrap_or(0.0) as f32;
            commands.queue(move |w: &mut World| w.query::<&mut ScrollPosition>().iter_mut(w).for_each(|mut s| s.0.y = y));
            reel.settle = 3;
        }
        // Tries out light and colour without a rebuild.
        "tune" => {
            let v = ["sun", "fill", "ev", "reach", "sat", "con", "sky", "dark"].map(&knum);
            let tone = key("tone").map(String::from);
            commands.queue(move |w: &mut World| tune(w, v, tone));
            reel.settle = 3;
        }
        // One moment of a swing, held: `freeze back 1`, `freeze down 0`, `freeze through 0.9`.
        "freeze" => {
            let (k, power) = (num(2).unwrap_or(0.0) as f32, num(3).unwrap_or(1.0) as f32);
            let motion = match words.get(1).copied().unwrap_or("back") {
                "down" => Motion::Down(k, power),
                "through" => Motion::Through(k, power),
                _ => Motion::Back(k),
            };
            commands.queue(move |w: &mut World| {
                if let Some(mut g) = w.get_resource_mut::<Game>() {
                    g.go(Stage::HoleOver);
                    g.motion = motion;
                }
            });
        }
        // The golfer of the menus holds a face: `pose smile=1 blink_l=1 turn=180 lamp=0`, `pose off`.
        "pose" => {
            let face = crate::people::rig::FACE.map(|n| knum(n).unwrap_or(0.0) as f32);
            director.posed =
                (words.get(1) != Some(&"off")).then(|| (knum("turn").unwrap_or(0.0) as f32, face, knum("lamp") == Some(0.0)));
        }
        // At address the head comes up and looks along the line: `look line smile=0.5`, turned towards the ball `turn=20`, `look ball`.
        "look" => {
            let face = crate::people::rig::FACE.map(|n| knum(n).unwrap_or(0.0) as f32);
            director.gaze = (words.get(1) != Some(&"ball")).then(|| (knum("turn").unwrap_or(0.0) as f32, face));
        }
        // A mood without the shot for it: `feel record`, seen from in front. `n=2` picks one of its ways.
        "feel" => {
            let f = match words.get(1).copied().unwrap_or("record") {
                "thrilled" => Feeling::Thrilled,
                "pleased" => Feeling::Pleased,
                "calm" => Feeling::Calm,
                "cross" => Feeling::Cross,
                "furious" => Feeling::Furious,
                _ => Feeling::Record,
            };
            let (holed, way) = (words.get(2) == Some(&"holed"), knum("n"));
            commands.queue(move |w: &mut World| {
                let turn = w.get_resource::<Round>().map_or(0, |r| r.turn);
                if let Some(mut g) = w.get_resource_mut::<Game>() {
                    g.go(Stage::HoleOver);
                    (g.motion, g.feeling) = (Motion::Feel(f, 0.0), f);
                    if holed {
                        g.plays[turn].finished = Some(Outcome::Holed);
                    }
                    if let Some(n) = way {
                        g.way = n as u32;
                    }
                }
                w.write_message(Moment::Rest { outcome: Outcome::InPlay, left: 1.0, feeling: f });
            });
        }
        // The hole is done, with the ball of everybody in it: `scores 4 5`.
        "scores" => {
            let scores: Vec<u32> = words[1..].iter().filter_map(|w| w.parse().ok()).collect();
            commands.queue(move |w: &mut World| {
                w.resource_scope(|w, mut round: Mut<Round>| {
                    let Some(mut g) = w.get_resource_mut::<Game>() else { return };
                    let (pin, holes, turn) = (g.map.pin, round.plan.holes, round.turn);
                    let place = glam::DVec3::new(pin.x, g.map.height(pin.x, pin.y), pin.y);
                    for (i, n) in scores.iter().enumerate().take(g.plays.len()) {
                        let p = &mut g.plays[i];
                        p.ball = place;
                        (p.lie, p.strokes, p.putts, p.finished) = (Surface::Green, *n, 2, Some(Outcome::Holed));
                        let (r, own) = (p.result(Putting::OnScreen), &mut round.players[i]);
                        // The game itself writes down whoever plays.
                        if i == turn {
                            continue;
                        }
                        if own.card.holes.len() < holes { own.card.holes.push(r) } else { own.extra.push(r) }
                    }
                    g.live = None;
                    g.go(Stage::Rest);
                    g.clock = 99.0;
                });
            });
        }
        "quit" => {
            // The last pictures must reach the disk first.
            let late = reel.files.iter().any(|f| std::fs::metadata(f).is_ok_and(|m| m.len() > 0).not());
            if late && reel.tries < 900 {
                args.demo = Some(VecDeque::from(["quit".to_string()]));
                (reel.film, reel.settle, reel.tries) = (false, 2, reel.tries + 1);
                return;
            }
            // A frame after this would start the film again.
            reel.film = false;
            close(&mut reel);
            exit.write(AppExit::Success);
        }
        w => warn!("unknown command {w}"),
    }
}

/// Sends a line to the game's own port, as a connector program does, and keeps the line open.
fn wire(port: u16, message: String) {
    use std::io::{Read, Write};
    static LINE: Mutex<Option<std::net::TcpStream>> = Mutex::new(None);
    let Ok(mut line) = LINE.lock() else { return };
    if line.is_none() {
        *line = std::net::TcpStream::connect(("127.0.0.1", port)).inspect_err(|e| warn!("port {port}: {e}")).ok();
        if let Some(mut answers) = line.as_ref().and_then(|l| l.try_clone().ok()) {
            std::thread::spawn(move || while answers.read(&mut [0; 4096]).is_ok_and(|n| n > 0) {});
        }
    }
    if let (Some(l), false) = (&mut *line, message.is_empty()) {
        if let Ok(mut sent) = crate::eyes::SENT.lock() {
            *sent = Some(std::time::Instant::now());
        }
        if let Err(e) = l.write_all(message.as_bytes()) {
            warn!("port {port}: {e}");
        }
    }
}

/// Even ground between 60 and 200 m from the pin that rises by a tenth the way a word says, from the pin.
fn sloping(map: &fairwhirl_content::terrain::HoleMap, want: &str, left: bool) -> Option<glam::DVec2> {
    let side = if left { -1.0 } else { 1.0 };
    let (ahead, across) = match want {
        "uphill" => (0.1, 0.0),
        "downhill" => (-0.1, 0.0),
        // The ball lies right of a player who hits from the right side.
        "above" => (0.0, 0.1 * side),
        "below" => (0.0, -0.1 * side),
        _ => (0.0, 0.0),
    };
    let off = |x: f64, z: f64| {
        let at = map.pin + glam::DVec2::new(x, z);
        let f = -glam::DVec2::new(x, z).normalize_or(glam::DVec2::NEG_Y);
        let r = glam::DVec2::new(-f.y, f.x);
        let high = |p: glam::DVec2| map.height(p.x, p.y);
        let good = |p: glam::DVec2| matches!(map.surface(p.x, p.y), Surface::Fairway | Surface::Rough);
        let feet = [at, at - r * side, at - r * side * 2.0 - f, at - r * side + f];
        let free = feet.iter().all(|p| good(*p)) && map.leaves(glam::DVec3::new(at.x, high(at) + 1.0, at.y)) <= 0.0;
        // Even enough for both feet and the ball.
        let rise = |by: f64| ((high(at + f * by) - high(at - f * by)) / by, (high(at + r * by) - high(at - r * by)) / by);
        let [a, b] = [rise(0.5), rise(1.5)].map(|(a, b)| (a * 0.5 - ahead).abs() + (b * 0.5 - across).abs());
        (free && at.distance(map.pin) > 60.0).then_some(a + b)
    };
    let all = (-100..=100).flat_map(|x| (-100..=100).map(move |z| (x as f64 * 2.0, z as f64 * 2.0)));
    all.filter_map(|(x, z)| Some((off(x, z)?, glam::DVec2::new(x, z))))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .filter(|b| b.0 < 0.08)
        .map(|b| b.1)
}

/// Every button that can be seen, with the words on it.
fn buttons(w: &mut World) -> Vec<(ui::Tap, String)> {
    let all: Vec<_> = w
        .query::<(Entity, &ui::kit::Press, &InheritedVisibility, &ComputedNode)>()
        .iter(w)
        .filter(|x| x.2.get() && x.3.size.x > 1.0)
        .map(|x| (x.0, x.1.tap))
        .collect();
    let words = |e: Entity| {
        let (mut out, mut todo) = (Vec::new(), vec![e]);
        while let Some(e) = todo.pop() {
            out.extend(w.get::<Text>(e).map(|t| t.0.clone()));
            todo.extend(w.get::<Children>(e).iter().flat_map(|c| c.iter().rev()));
        }
        out.join(" ")
    };
    all.into_iter().map(|(e, tap)| (tap, words(e))).collect()
}

fn tap(w: &mut World, said: &str) {
    let all = buttons(w);
    // Arrows have no words: `tap Course(1)`.
    let named = || all.iter().find(|b| format!("{:?}", b.0) == said);
    let found = all.iter().find(|b| b.1 == said).or_else(named).or_else(|| all.iter().find(|b| b.1.contains(said)));
    match (found, said) {
        (Some(b), _) => _ = w.write_message(ui::Tapped(b.0)),
        (None, "Back") => _ = w.write_message(ui::Tapped(ui::Tap::Back)),
        _ => warn!("no button says {said}, only {:?}", all.iter().map(|b| &b.1).collect::<Vec<_>>()),
    }
}

fn monkey(w: &mut World, pick: f64) {
    let mut all = buttons(w);
    all.retain(|b| !matches!(b.0, ui::Tap::Quit | ui::Tap::Update | ui::Tap::Export(_) | ui::Tap::Spin));
    if let Some((tap, said)) = all.get((pick * all.len() as f64) as usize) {
        info!("monkey: {tap:?} {said}");
        w.write_message(ui::Tapped(*tap));
    }
}

/// Fills the roster with people who have played, for pictures of the pages about them.
pub fn crew(w: &mut World, n: usize) {
    use crate::app::{CREW, Past, today};
    use fairwhirl_core::{
        Club, Rng, Surface,
        bests::Scene,
        progress::{Fact, Stamp},
        round::{Card, HoleResult, Outcome, ShotRecord},
        swing::Contact,
    };
    let book = w.remove_resource::<crate::app::Book>().expect("read at the start");
    let course = &book.courses[0];
    let people = [
        ("Eric", 1.8, 225.0),
        ("Sam", 0.4, 248.0),
        ("Mia", 0.9, 212.0),
        ("Zo\u{eb}", 2.6, 190.0),
        ("Bj\u{f8}rn", 1.4, 236.0),
        ("Nora", 1.1, 205.0),
        ("Theodore", 2.1, 219.0),
        ("Priya", 0.7, 198.0),
    ];
    let me_rule = PuttRule { putting: Putting::OnScreen, fringe: false, ..Default::default() };
    let mut made = Vec::new();
    for (i, (name, skill, far)) in people.into_iter().take(n).enumerate() {
        let mut r = Rng::new(41 + i as u64);
        let golfer = book.golfers[(i + 1) % book.golfers.len()].id.clone();
        let mut p = Profile {
            name: name.into(),
            colour: (i % CREW.len()) as u8,
            golfer: golfer.clone(),
            last: crate::app::now() - 86_400 * i as i64,
            taught: true,
            ..default()
        };
        for round in 0..14u64.saturating_sub(i as u64 * 2).max(2) {
            let day = today() - 2 * (14 - round as i32);
            let mut card = Card::default();
            let mut n = 0;
            let mut tell = |p: &mut Profile, f: &Fact| {
                p.progress.apply(Stamp { round, n, day }, f, &book.awards);
                n += 1;
            };
            let mut at = Scene { course: course.id.clone(), hole: 0, rule: me_rule, sensor: false, counts: true, help: None };
            for (i, h) in course.holes.iter().enumerate() {
                at.hole = i as u32;
                let tired = 1.0 - round as f64 * 0.03;
                let over = (r.normal() * 0.9 + skill * 0.55 * tired - 0.2).round().clamp(-2.0, 4.0) as i32;
                let score = (h.par as i32 + over).max(2) as u32;
                for (club, carry) in [(Club::Driver, far), (Club::Iron7, far * 0.63), (Club::Sand, far * 0.33)] {
                    let carry = carry * r.range(0.86, 1.06);
                    let shot = ShotRecord {
                        club,
                        carry,
                        total: carry * 1.06,
                        offline: r.normal() * 9.0,
                        speed: carry * 0.29,
                        from: if club == Club::Driver { Surface::Tee } else { Surface::Fairway },
                        end: if club == Club::Sand { Surface::Green } else { Surface::Fairway },
                        left: r.range(2.0, 14.0),
                        outcome: Outcome::InPlay,
                    };
                    tell(&mut p, &Fact::Struck { club, speed: 64.0 + shot.total * 0.03, at: at.clone() });
                    let stroke = if club == Club::Driver { 1 } else { 2 };
                    let contact = if r.unit() < 0.6 { Contact::Great } else { Contact::Fair };
                    tell(
                        &mut p,
                        &Fact::Shot {
                            sure: true,
                            shot,
                            contact,
                            range: false,
                            par: h.par,
                            stroke,
                            pin: false,
                            before: 100.0,
                            at: at.clone(),
                            all: default(),
                        },
                    );
                }
                let result = HoleResult {
                    par: h.par,
                    score,
                    putts: 1 + r.below(2) as u32,
                    penalties: 0,
                    gir: over <= 0 && r.unit() < 0.8,
                    fairway: (h.par > 3).then(|| r.unit() < 0.75 - skill * 0.12),
                    putting: Putting::OnScreen,
                };
                card.holes.push(result);
                tell(&mut p, &Fact::Hole { result, at: at.clone() });
                if at.hole == 8 || at.hole == 17 {
                    let score = card.holes[card.holes.len() - 9..].iter().map(|h| h.score).sum();
                    tell(&mut p, &Fact::Nine { back: at.hole == 17, score, at: at.clone() });
                }
            }
            tell(
                &mut p,
                &Fact::Round {
                    card: card.clone(),
                    golfer: golfer.clone(),
                    wind: 2.0,
                    holes_on_course: 18,
                    by_hole: Some(card.holes.iter().map(|h| h.score).collect()),
                    at,
                },
            );
            p.history.insert(0, Past { day, course: course.id.clone(), golfer: golfer.clone(), card, sensor: false, help: None });
        }
        made.push(p);
    }
    w.insert_resource(book);
    w.resource_scope(|w, mut roster: Mut<Roster>| {
        let mut me = w.resource_mut::<Profile>();
        let mut list = made.into_iter();
        if let Some(first) = list.next() {
            let (id, settings) = (me.id, me.settings.clone());
            *me = Profile { id, settings, ..first };
        }
        list.for_each(|p| _ = roster.add(&me, p));
    });
}

#[derive(Component)]
struct Hole;

/// Draws the hole on the side that has more room for it.
fn safe(w: &mut World, v: Insets) {
    w.insert_resource(v);
    w.query_filtered::<Entity, With<Hole>>().iter(w).collect::<Vec<_>>().into_iter().for_each(|e| _ = w.despawn(e));
    let far = v.left.max(v.right);
    if far <= 0.0 {
        return;
    }
    // The interface counts in its own units.
    let args = w.resource::<Args>();
    let (unit, high) = (args.scale * w.resource::<UiScale>().0, args.size.1 as f32);
    let d = far * 0.62;
    let side = px((far - d) * 0.5 / unit);
    w.spawn((
        Hole,
        GlobalZIndex(100),
        Node {
            position_type: PositionType::Absolute,
            left: if v.left >= v.right { side } else { auto() },
            right: if v.left >= v.right { auto() } else { side },
            top: px((high - d) * 0.5 / unit),
            width: px(d / unit),
            height: px(d / unit),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::BLACK),
    ));
}

fn desk(w: &mut World, [tab, look, versus, line, keys, letters, sure]: [Option<f64>; 7], typed: Option<String>) {
    w.resource_scope(|w, roster: Mut<Roster>| {
        let me = w.resource::<Profile>();
        let list: Vec<Seat> = roster.list(me).iter().map(|p| Seat { who: p.id, golfer: p.golfer.clone() }).collect();
        let who = |v: Option<f64>| v.and_then(|v| list.get((v as usize).checked_sub(1)?)).map(|s| s.who);
        let mut d = w.resource_mut::<crate::ui::Desk>();
        if let Some(t) = tab {
            d.tab = t as u8;
        }
        if look.is_some() {
            d.look = who(look);
        }
        if versus.is_some() {
            d.versus = who(versus);
        }
        if sure.is_some() {
            d.sure = who(sure);
        }
        if let Some(n) = line {
            d.line = list.iter().take(n as usize).cloned().collect();
        }
        if let Some(k) = keys {
            d.keys = k > 0.0;
        }
        if let Some(k) = letters {
            d.letters = k as u8;
        }
        if let Some(s) = typed {
            d.typed = s;
        }
    });
}

/// The first is whoever is in play, the others are made up as needed.
fn seats(me: &mut Profile, roster: &mut Roster, golfers: &str) -> Vec<Seat> {
    let mut out = Vec::new();
    for (i, g) in golfers.split(',').enumerate() {
        let known: Vec<u64> = roster.list(me).iter().map(|p| p.id).filter(|id| *id != me.id).collect();
        let who = match i {
            0 => me.id,
            i => known.get(i - 1).copied().unwrap_or_else(|| roster.guest(me, g)),
        };
        out.push(Seat { who, golfer: g.into() });
    }
    out
}

fn close(reel: &mut Reel) {
    if let Some(p) = reel.pipe.take()
        && let Ok(mut c) = p.into_inner()
    {
        drop(c.stdin.take());
        c.wait().ok();
    }
}

fn tune(w: &mut World, [sun, fill, ev, reach, sat, con, sky, dark]: [Option<f64>; 8], tone: Option<String>) {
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
        if let Some(v) = dark {
            g.shadows.gamma = v as f32;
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
