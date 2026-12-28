// SPDX-License-Identifier: Apache-2.0
//! Picture quality, full screen and vsync.

use crate::{
    app::{Hud, Profile, Screen, Settings, Stage},
    beat::{self, Beat},
    camera::{self, Eye, Front, Mirror, Small},
    even::Even,
    opening,
    pipes::Pipes,
    play::Game,
    quality::{FOUR, Quality, SOFTWARE, Tier},
    still::{self, Change},
    studio::{Args, Target},
    world::{Loaded, Order, mips::SMALL},
};
use bevy::{
    camera::{CameraUpdateSystems, Viewport},
    light::{DirectionalLightShadowMap, PointLightShadowMap},
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureFormat},
        renderer::{RenderAdapter, RenderAdapterInfo},
    },
    window::{Monitor, MonitorSelection, PresentMode, PrimaryMonitor, PrimaryWindow, WindowMode},
};
use std::{
    sync::atomic::{
        AtomicU32,
        Ordering::{self, Relaxed},
    },
    time::{Duration, Instant},
};

pub const PHONE: bool = cfg!(any(target_os = "android", target_os = "ios"));

pub struct DisplayPlugin;

impl Plugin for DisplayPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((UiMaterialPlugin::<camera::Picture>::default(), UiMaterialPlugin::<crate::ui::kit::Shade>::default()))
            .add_plugins(still::plugin)
            .init_resource::<Gauge>()
            .insert_resource(Pace { most: if cfg!(target_os = "android") { EVEN } else { FAST }, tried: false, next: None })
            // No lamp casts a shadow, and the engine keeps 25 MB for it.
            .insert_resource(PointLightShadowMap { size: 16 })
            .add_systems(PreStartup, begin)
            .add_systems(Update, show)
            .add_systems(Update, shade.run_if(resource_changed::<Quality>))
            .add_systems(Update, (window, choose, measure, still::change, apply, resize).chain());
        if PHONE {
            app.add_systems(Last, rest.in_set(beat::Waits));
        }
        if crate::bundle::lean() {
            app.add_systems(PostUpdate, covered.before(CameraUpdateSystems));
        }
    }
}

/// Behind the loading picture the world is only drawn so that its shaders get ready. A small corner does
/// for that, and a phone spends its time on the hole instead.
fn covered(
    hud: Res<Hud>,
    screen: Res<State<Screen>>,
    mut eye: Query<&mut Camera, (With<Eye>, Without<Front>)>,
    mut frames: Local<u32>,
) {
    let loading = *screen.get() == Screen::Play && hud.stage == Stage::Loading;
    // The loading picture itself takes a frame to come.
    *frames = if loading { *frames + 1 } else { 0 };
    let Ok(mut c) = eye.single_mut() else { return };
    let small = c.physical_target_size().filter(|_| *frames > 3).map(|s| (s / 8).max(UVec2::splat(16)));
    if c.viewport.as_ref().map(|v| v.physical_size) != small {
        c.viewport = small.map(|physical_size| Viewport { physical_size, ..default() });
    }
}

/// Finds a tier that runs well when the player leaves the choice to the game.
#[derive(Resource, Default)]
struct Gauge {
    pick: Option<Quality>,
    times: Vec<f32>,
    /// Work in each of them, where the graphics card tells.
    work: Vec<f32>,
    /// Seconds to wait before measuring again.
    rest: f32,
    /// How often in a row it was too slow.
    slow: u32,
}

/// Seconds for a frame. Slower than this and the picture gets simpler. Phones are held at 30
/// frames a second when they cannot keep up 60, because an uneven picture looks worse.
pub fn slow() -> f32 {
    if PHONE || crate::handheld::on() { 1.0 / 27.0 } else { 1.0 / 52.0 }
}

/// Are 30 frames a second not held? A frame that misses one beat of the screen takes 44 ms on many
/// phones, and the next one makes up for it. That alone is no reason for a simpler picture.
fn uneven(mean: f32, one_in_ten: f32) -> bool {
    mean > 1.0 / 29.0 || one_in_ten > 0.046
}

/// Frames a second that a phone may draw.
#[derive(Resource)]
struct Pace {
    most: f32,
    /// Whether `FAST` was tried.
    tried: bool,
    next: Option<Instant>,
}

const FAST: f32 = 60.0;
const EVEN: f32 = 30.0;

/// Does the work of a frame leave room for more pictures? `due` is the time that one of them would
/// have. Trying it out would show late pictures, so that is only for cards that do not tell.
fn roomy(work: Option<f32>, due: f32) -> bool {
    work.is_none_or(|w| w < due * 0.7)
}

/// Microseconds the last frame had left, and how long it really slept for them.
static SPARE: AtomicU32 = AtomicU32::new(0);
static SLEPT: AtomicU32 = AtomicU32::new(0);

pub fn rested() -> [f32; 2] {
    [&SPARE, &SLEPT].map(|v| v.load(Relaxed) as f32 / 1000.0)
}

/// Waits until the next frame is due: at the beat of the screen where that is known, or by the clock.
fn rest(mut p: ResMut<Pace>, even: Res<Even>) {
    let step = Duration::from_secs_f32(1.0 / p.most);
    let now = Instant::now();
    let planned = even.wait(p.most).map(|ms| Duration::from_secs_f32(ms.max(0.0) / 1000.0));
    let due = planned.map(|w| now + w).or(p.next.filter(|t| *t + step > now)).unwrap_or(now);
    // By the clock a little early, the screen waits for its own beat.
    let early = Duration::from_millis(if planned.is_some() { 0 } else { 1 });
    let wait = due.saturating_duration_since(now).saturating_sub(early);
    std::thread::sleep(wait);
    SPARE.store(wait.as_micros() as u32, Relaxed);
    SLEPT.store(now.elapsed().as_micros() as u32, Relaxed);
    p.next = Some(due + step);
}

/// Size of the window at first.
pub fn first_size() -> (u32, u32) {
    if crate::handheld::on() { crate::handheld::SIZE } else { (1600, 1000) }
}

pub fn mode(windowed: bool) -> WindowMode {
    if windowed { WindowMode::Windowed } else { WindowMode::BorderlessFullscreen(MonitorSelection::Current) }
}

pub const KEYS: &str =
    if cfg!(target_os = "macos") { "Control, Command and F also switch." } else { "F11 or Alt+Enter also switch." };

/// The computer may have been busy at the first start, so the second one measures again, once.
fn look_again(s: &mut Settings, first: Tier) {
    if !s.again && s.measured.is_some_and(|m| m < first) {
        (s.measured, s.plain, s.again) = (None, false, true);
    }
}

/// The window comes with the whole loading picture, not black or only blue before it.
fn show(time: Res<Time<Real>>, mut w: Query<&mut Window, With<PrimaryWindow>>, screens: Query<(&Monitor, Has<PrimaryMonitor>)>) {
    let Ok(mut w) = w.single_mut() else { return };
    if w.visible {
        return;
    }
    // On X11 a hidden window fills the screen only once it is shown. Some drivers (NVIDIA) draw
    // nothing until its size is right, and that cost two seconds.
    if cfg!(target_os = "linux")
        && std::env::var_os("WAYLAND_DISPLAY").is_none()
        && w.mode != WindowMode::Windowed
        && let Some((m, _)) = screens.iter().max_by_key(|s| s.1)
        && w.physical_size() != m.physical_size()
    {
        w.resolution.set_physical_resolution(m.physical_width, m.physical_height);
    }
    if opening::out() || time.elapsed_secs() > 10.0 {
        w.visible = true;
    }
}

/// Full screen or a window, by the usual keys of each system.
pub fn switch(mut keys: ResMut<ButtonInput<KeyCode>>, mut me: ResMut<Profile>, mut args: ResMut<Args>) {
    let both = |k: &ButtonInput<KeyCode>, a, b| k.any_pressed(a) && k.any_pressed(b);
    use KeyCode::*;
    let mac = cfg!(target_os = "macos") && both(&keys, [ControlLeft, ControlRight], [SuperLeft, SuperRight]);
    // Both may come and go within one slow frame.
    let alt = [AltLeft, AltRight];
    let alt = !cfg!(target_os = "macos") && (keys.any_pressed(alt) || keys.any_just_pressed(alt));
    if keys.just_pressed(F11) || (alt && keys.just_pressed(Enter)) || (mac && keys.just_pressed(KeyF)) {
        // Nothing else may take it for a choice.
        keys.clear_just_pressed(Enter);
        me.settings.windowed = !args.windowed.take().unwrap_or(me.settings.windowed);
    }
}

fn window(me: Res<Profile>, args: Res<Args>, mut w: Query<&mut Window, With<PrimaryWindow>>, mut size: Local<Option<Vec2>>) {
    let (true, Ok(mut w)) = (me.is_changed() || args.is_changed(), w.single_mut()) else { return };
    let s = &me.settings;
    let sync = if s.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
    if w.present_mode != sync {
        w.present_mode = sync;
    }
    if !cfg!(any(target_os = "android", target_os = "ios")) {
        let mode = mode(args.windowed.unwrap_or(s.windowed));
        if w.mode != mode {
            // A game that began in full screen has no window to go back to, only a tiny one.
            let was = w.resolution.size();
            if mode == WindowMode::Windowed {
                let back = size.unwrap_or_else(|| UVec2::from(first_size()).as_vec2());
                w.resolution.set(back.x, back.y);
            } else {
                *size = Some(was);
            }
            w.mode = mode;
            w.decorations = true;
        }
    }
}

/// A first guess from the kind of graphics card.
fn guess(kind: &str) -> Tier {
    match kind {
        _ if cfg!(target_os = "android") => Tier::Lowest,
        _ if cfg!(target_os = "ios") => Tier::Low,
        "DiscreteGpu" => Tier::High,
        "Cpu" => Tier::Lowest,
        _ => Tier::Medium,
    }
}

/// Below Medium the shadows are drawn in less detail.
fn shade(q: Res<Quality>, mut map: ResMut<DirectionalLightShadowMap>) {
    map.size = q.shadow_size.clamp(16, 2048);
}

/// Before the cameras are made and anything is read.
fn begin(
    mut me: ResMut<Profile>,
    args: Res<Args>,
    card: Option<Res<RenderAdapterInfo>>,
    adapter: Option<Res<RenderAdapter>>,
    mut q: ResMut<Quality>,
) {
    if let Some(a) = adapter {
        let two = |f| a.get_texture_format_features(f).flags.sample_count_supported(2);
        FOUR.store(![TextureFormat::Rgba16Float, TextureFormat::Depth32Float].into_iter().all(two), Ordering::Relaxed);
    }
    let first = card.as_ref().map_or(Tier::Medium, |c| guess(&format!("{:?}", c.device_type)));
    let software = card.is_some_and(|c| c.device_type == wgpu::DeviceType::Cpu);
    SOFTWARE.store(software && !args.headless, Ordering::Relaxed);
    if !args.headless {
        look_again(&mut me.settings, first);
    }
    let own = if args.headless { Some(q.tier) } else { me.settings.measured };
    let t = args.tier.or(me.settings.quality).or(own).unwrap_or(first);
    let plain = args.plain
        || (SOFTWARE.load(Ordering::Relaxed) && args.tier.or(me.settings.quality).is_none())
        || (me.settings.plain && args.tier.or(me.settings.quality).is_none() && t == Tier::Lowest);
    *q = if plain { Quality::plain() } else { Quality::new(t) };
    SMALL.store(t <= Tier::Low, Ordering::Relaxed);
}

/// Follows the settings at once, and what was measured when the next hole hides the change.
fn choose(
    me: Res<Profile>,
    args: Res<Args>,
    screen: Res<State<Screen>>,
    order: Option<Res<Order>>,
    mut g: ResMut<Gauge>,
    mut change: ResMut<Change>,
    q: Res<Quality>,
) {
    if *screen.get() == Screen::Loading {
        g.rest = 4.0;
        return;
    }
    let hidden = order.is_some_and(|o| o.is_changed());
    let pick = if hidden { g.pick.take() } else { None };
    let set = if args.plain { Some(Quality::plain()) } else { args.tier.or(me.settings.quality).map(Quality::new) };
    if let Some(new) = set.or(pick.filter(|_| !args.headless))
        && !new.same(change.next(&q))
    {
        change.ask(new, &q);
        (g.rest, g.times) = (4.0, vec![]);
    }
}

/// Steps down after a few seconds of slow frames. Never up, so it cannot swing back and forth.
fn measure(
    mut me: ResMut<Profile>,
    args: Res<Args>,
    screen: Res<State<Screen>>,
    game: Option<Res<Game>>,
    pipes: Res<Pipes>,
    windows: Query<&Window, With<PrimaryWindow>>,
    time: Res<Time<Real>>,
    (q, change): (Res<Quality>, Res<Change>),
    mut g: ResMut<Gauge>,
    mut pace: ResMut<Pace>,
    (beat, even): (Option<Res<Beat>>, Res<Even>),
) {
    let calm = match screen.get() {
        Screen::Loading => false,
        Screen::Play => game.is_some_and(|g| g.stage == Stage::Aim),
        _ => true,
    };
    let seen = windows.single().is_ok_and(|w| w.focused);
    let fixed = args.tier.is_some() || me.settings.quality.is_some();
    if args.headless || (fixed && !PHONE) || g.pick.is_some() || !calm || !seen || change.busy() || pipes.waiting() > 0 {
        g.times.clear();
        g.work.clear();
        return;
    }
    let dt = time.delta_secs();
    if g.rest > 0.0 {
        g.rest -= dt;
        return;
    }
    g.times.push(dt);
    g.work.extend(beat::work());
    if g.times.iter().sum::<f32>() < 4.0 {
        return;
    }
    let mean = g.times.iter().sum::<f32>() / g.times.len() as f32;
    let typical = median(&mut g.times);
    // One frame in ten is slower than this.
    let worst = g.times[g.times.len() * 9 / 10];
    let work = (!g.work.is_empty()).then(|| median(&mut g.work));
    let hardest = g.work.get(g.work.len() * 9 / 10).copied();
    g.times.clear();
    g.work.clear();
    if let Some(m) = args.most {
        pace.most = m;
    } else if PHONE && pace.most > EVEN {
        // On a screen of 90 Hz every second beat is the most below 60.
        let due = even.stay(pace.most).unwrap_or(1.0 / FAST);
        if typical > due * 1.08 || worst > due * 1.35 {
            info!("{:.0} ms a frame, so 30 frames a second from here on", typical * 1000.0);
            pace.most = EVEN;
        }
        g.rest = 3.0;
        return;
    } else if PHONE && !pace.tried && roomy(hardest, even.stay(FAST).unwrap_or(1.0 / FAST)) {
        (pace.most, pace.tried) = (FAST, true);
        g.rest = 1.0;
        return;
    }
    let lower = q.simpler();
    // The last step is also there for a picture that is only uneven.
    let slow = if lower.as_ref().is_some_and(|l| l.plain) {
        uneven(mean, worst) && hardest.is_none_or(|w| w > 0.028)
    } else {
        beat::slow(typical, work, kept(beat.as_deref(), &me), slow())
    } && !fixed;
    g.slow = if slow { g.slow + 1 } else { 0 };
    // Another program that starts may take a few seconds. The last step stays for good, so that is no reason for it.
    let enough = if lower.as_ref().is_some_and(|l| l.plain) { 2 } else { 1 };
    if let (true, Some(l)) = (g.slow >= enough, lower) {
        g.slow = 0;
        info!("this computer is slow at {}, trying {}", q.label(), l.label());
        (me.settings.measured, me.settings.plain) = (Some(l.tier), l.plain);
        g.pick = Some(l);
    }
    g.rest = 6.0;
}

/// The beat of the screen that frames wait for.
pub fn kept(beat: Option<&Beat>, me: &Profile) -> Option<f32> {
    beat.and_then(|b| b.kept(me.settings.vsync))
}

pub fn median(v: &mut [f32]) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// Builds the cameras and the hole again with the new quality.
fn apply(
    mut commands: Commands,
    q: Res<Quality>,
    old: Query<Entity, Or<(With<Eye>, With<Mirror>, With<Front>)>>,
    target: Option<Res<Target>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut images: ResMut<Assets<Image>>,
    mut pictures: ResMut<Assets<camera::Picture>>,
    loaded: Option<Res<Loaded>>,
    order: Option<ResMut<Order>>,
) {
    if !q.is_changed() || q.is_added() || old.is_empty() || loaded.is_none() {
        return;
    }
    let _t = crate::pace::took("new quality");
    old.iter().for_each(|e| commands.entity(e).despawn());
    commands.remove_resource::<camera::MirrorPicture>();
    let size = target.as_ref().and_then(|t| images.get(&t.0.handle)).map(|i| i.size());
    let size = size.or(windows.single().ok().map(|w| w.physical_size())).unwrap_or(first_size().into());
    camera::spawn(&mut commands, &mut images, &mut pictures, &q, target.map(|t| t.0.clone()), size);
    if let Some(mut o) = order {
        o.set_changed();
    }
}

/// Keeps the smaller 3D picture in the shape of the window.
fn resize(
    q: Res<Quality>,
    windows: Query<&Window, (With<PrimaryWindow>, Changed<Window>)>,
    mut small: Query<(&Small, &mut Projection)>,
    mut images: ResMut<Assets<Image>>,
    mut pictures: ResMut<Assets<camera::Picture>>,
) {
    let (Ok(w), Ok(s)) = (windows.single(), small.single_mut()) else { return };
    fit(w.physical_size(), &q, s, &mut images, &mut pictures);
}

pub fn fit(
    screen: UVec2,
    q: &Quality,
    (small, mut lens): (&Small, Mut<Projection>),
    images: &mut Assets<Image>,
    pictures: &mut Assets<camera::Picture>,
) {
    let want = q.picture(screen);
    if images.get(&small.0).is_some_and(|i| i.size() != want)
        && let Some(mut i) = images.get_mut(&small.0)
    {
        i.resize(Extent3d { width: want.x, height: want.y, depth_or_array_layers: 1 });
        // What shows it holds on to the picture of before, which nobody draws any more.
        pictures.iter_mut().for_each(|(_, p)| p.renew(small));
        // The camera would hear of the new size one frame late, draw in the old one and end the game.
        lens.set_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        render::{camera::camera_system, texture::ManualTextureViews},
        window::{WindowCreated, WindowResized, WindowScaleFactorChanged},
    };

    #[test]
    fn a_few_hitches_do_not_count_as_slow() {
        let mut v = vec![0.016; 90];
        v.extend([0.2; 20]);
        assert!(median(&mut v) < slow());
        assert!(median(&mut [0.03; 50]) > slow());
    }

    #[test]
    fn a_phone_draws_more_pictures_only_with_room_to_spare() {
        // Every second beat of 90 Hz.
        let due = 1.0 / 45.0;
        assert!(!roomy(Some(0.029), due) && !roomy(Some(0.018), due));
        assert!(roomy(Some(0.012), due) && roomy(None, due));
    }

    #[test]
    fn a_missed_beat_does_not_count_as_uneven() {
        assert!(!uneven(0.0334, 0.0445));
        // 28 frames a second, or every tenth frame two beats late.
        assert!(uneven(0.0357, 0.0400) && uneven(0.0334, 0.0550));
    }

    #[test]
    fn a_new_size_reaches_what_shows_the_picture() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()));
        app.init_asset::<Image>().init_asset::<camera::Picture>();
        app.insert_resource(Quality::new(Tier::Lowest)).add_systems(Update, resize);
        app.add_message::<WindowResized>().add_message::<WindowCreated>().add_message::<WindowScaleFactorChanged>();
        app.init_resource::<ManualTextureViews>();
        app.add_systems(PostUpdate, camera_system.before(bevy::asset::AssetEventSystems));
        let window = app.world_mut().spawn((Window { resolution: (1080, 2460).into(), ..default() }, PrimaryWindow)).id();
        app.add_systems(
            Startup,
            |mut c: Commands, mut i: ResMut<Assets<Image>>, mut p: ResMut<Assets<camera::Picture>>, q: Res<Quality>| {
                camera::spawn(&mut c, &mut i, &mut p, &q, None, UVec2::new(1080, 2460));
            },
        );
        app.update();
        app.update();
        app.world_mut().resource_mut::<Messages<AssetEvent<camera::Picture>>>().clear();
        app.world_mut().get_mut::<Window>(window).unwrap().resolution.set_physical_resolution(2460, 1080);
        app.update();
        let news = app.world().resource::<Messages<AssetEvent<camera::Picture>>>();
        let told = news.iter_current_update_messages().any(|e| matches!(e, AssetEvent::Modified { .. }));
        assert!(told, "a phone turned at the start would show the picture of before");
        let small = app.world_mut().query::<&Small>().single(app.world()).unwrap().0.clone();
        let picture = app.world().resource::<Assets<Image>>().get(&small).unwrap();
        assert!(picture.width() > picture.height() && picture.data.is_none(), "nothing is sent for a turn");
        let size = picture.size();
        let eye = app.world_mut().query_filtered::<&Camera, With<Small>>().single(app.world()).unwrap();
        assert_eq!(eye.physical_target_size(), Some(size), "the camera draws in the size of before");
    }

    #[test]
    fn keys_switch_between_window_and_full_screen() {
        let old: Settings = serde_json::from_str(r#"{"fullscreen":false}"#).unwrap();
        assert!(!old.windowed, "a save from before fills the screen too");
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>().init_resource::<Profile>().insert_resource(Args::read());
        app.add_systems(Update, switch);
        let mut press = |held: &[KeyCode], key| {
            let mut k = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            k.reset_all();
            held.iter().chain([&key]).for_each(|k2| k.press(*k2));
            app.update();
            let w = app.world();
            (w.resource::<Profile>().settings.windowed, w.resource::<ButtonInput<KeyCode>>().just_pressed(KeyCode::Enter))
        };
        assert_eq!(press(&[], KeyCode::F11), (true, false));
        assert_eq!(press(&[KeyCode::AltLeft], KeyCode::Enter), (false, false));
        assert_eq!(press(&[], KeyCode::Enter), (false, true));
    }

    #[test]
    fn a_busy_first_start_does_not_decide_for_good() {
        let mut s = Settings { measured: Some(Tier::Lowest), plain: true, ..default() };
        look_again(&mut s, Tier::Medium);
        assert_eq!((s.measured, s.plain), (None, false));
        s.measured = Some(Tier::Low);
        look_again(&mut s, Tier::Medium);
        assert_eq!(s.measured, Some(Tier::Low), "only once");
        let mut s = Settings { measured: Some(Tier::Medium), ..default() };
        look_again(&mut s, Tier::Medium);
        assert_eq!(s.measured, Some(Tier::Medium), "nothing to win");
    }
}
