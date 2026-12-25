// SPDX-License-Identifier: Apache-2.0
//! Picture quality, full screen and vsync.

use crate::{
    app::{Profile, Screen, Stage},
    camera::{self, Eye, Front, Mirror, Small},
    pipes::Pipes,
    play::Game,
    quality::{Quality, Tier},
    studio::{Args, Target},
    world::{Loaded, Order},
};
use bevy::{
    prelude::*,
    render::{render_resource::Extent3d, renderer::RenderAdapterInfo},
    window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode},
};

pub struct DisplayPlugin;

impl Plugin for DisplayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Gauge>().add_systems(Update, (window, choose, measure, apply, resize).chain());
    }
}

/// Finds a tier that runs well when the player leaves the choice to the game.
#[derive(Resource, Default)]
struct Gauge {
    pick: Option<Tier>,
    times: Vec<f32>,
    /// Seconds to wait before measuring again.
    rest: f32,
}

/// Slower than this and the picture gets simpler.
const SLOW: f32 = 1.0 / 52.0;

fn window(me: Res<Profile>, mut w: Query<&mut Window, With<PrimaryWindow>>) {
    let (true, Ok(mut w)) = (me.is_changed(), w.single_mut()) else { return };
    let s = &me.settings;
    let sync = if s.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
    if w.present_mode != sync {
        w.present_mode = sync;
    }
    if !cfg!(any(target_os = "android", target_os = "ios")) {
        let mode = if s.fullscreen { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
        if w.mode != mode {
            w.mode = mode;
        }
    }
}

/// A first guess from the kind of graphics card.
fn guess(kind: &str) -> Tier {
    match kind {
        _ if cfg!(any(target_os = "android", target_os = "ios")) => Tier::Low,
        "DiscreteGpu" => Tier::High,
        "Cpu" => Tier::Low,
        _ => Tier::Medium,
    }
}

fn choose(me: Res<Profile>, args: Res<Args>, card: Option<Res<RenderAdapterInfo>>, mut g: ResMut<Gauge>, mut q: ResMut<Quality>) {
    if g.pick.is_none() {
        g.pick = me.settings.measured.or(Some(card.map_or(Tier::Medium, |c| guess(&format!("{:?}", c.device_type)))));
        g.rest = 4.0;
    }
    let want = args.tier.or(me.settings.quality).or(if args.headless { Some(q.tier) } else { g.pick });
    if let Some(t) = want
        && t != q.tier
    {
        *q = Quality::new(t);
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
    q: Res<Quality>,
    mut g: ResMut<Gauge>,
) {
    let calm = match screen.get() {
        Screen::Loading => false,
        Screen::Play => game.is_some_and(|g| g.stage == Stage::Aim),
        _ => true,
    };
    let seen = windows.single().is_ok_and(|w| w.focused);
    if args.headless || args.tier.is_some() || me.settings.quality.is_some() || !calm || !seen || pipes.waiting() > 0 {
        g.times.clear();
        return;
    }
    let dt = time.delta_secs();
    if g.rest > 0.0 {
        g.rest -= dt;
        return;
    }
    g.times.push(dt);
    if g.times.iter().sum::<f32>() < 4.0 {
        return;
    }
    let slow = median(&mut g.times) > SLOW;
    g.times.clear();
    let lower = Tier::ALL.iter().rev().find(|t| **t < q.tier).copied();
    if let (true, Some(t)) = (slow, lower) {
        info!("this computer is slow at {}, trying {}", q.tier.label(), t.label());
        g.pick = Some(t);
        me.settings.measured = Some(t);
    }
    g.rest = 6.0;
}

fn median(v: &mut [f32]) -> f32 {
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
    loaded: Option<Res<Loaded>>,
    order: Option<ResMut<Order>>,
) {
    if !q.is_changed() || old.is_empty() || loaded.is_none() {
        return;
    }
    old.iter().for_each(|e| commands.entity(e).despawn());
    commands.remove_resource::<camera::MirrorPicture>();
    let size = target.as_ref().and_then(|t| images.get(&t.0)).map(|i| i.size());
    let size = size.or(windows.single().ok().map(|w| w.physical_size())).unwrap_or(UVec2::new(1600, 1000));
    camera::spawn(&mut commands, &mut images, &q, target.map(|t| t.0.clone()), size);
    if let Some(mut o) = order {
        o.set_changed();
    }
}

/// Keeps the smaller 3D picture in the shape of the window.
fn resize(
    q: Res<Quality>,
    windows: Query<&Window, (With<PrimaryWindow>, Changed<Window>)>,
    small: Query<&Small>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Ok(w), Ok(s)) = (windows.single(), small.single()) else { return };
    let mut want = q.picture(w.physical_size());
    want = want.max(UVec2::splat(64));
    if images.get(&s.0).is_some_and(|i| i.size() != want)
        && let Some(mut i) = images.get_mut(&s.0)
    {
        i.resize(Extent3d { width: want.x, height: want.y, depth_or_array_layers: 1 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_hitches_do_not_count_as_slow() {
        let mut v = vec![0.016; 90];
        v.extend([0.2; 20]);
        assert!(median(&mut v) < SLOW);
        assert!(median(&mut [0.03; 50]) > SLOW);
    }
}
