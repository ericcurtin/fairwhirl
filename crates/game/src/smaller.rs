// SPDX-License-Identifier: Apache-2.0
//! On the simplest quality an Android phone gets a smaller picture than its screen has, and the
//! screen itself stretches it, which costs nothing. The interface keeps its size: the scale goes
//! down with the pixels. The window system still speaks in pixels of the screen, so what it says
//! about fingers and camera holes is brought down too.

use crate::{
    quality::{Quality, Tier},
    splash,
};
use bevy::{
    app::MainScheduleOrder,
    ecs::schedule::ScheduleLabel,
    input::touch::TouchInput,
    prelude::*,
    window::{PrimaryWindow, WindowEvent, WindowResized},
};

/// Lines of the picture.
const LINES: f32 = 720.0;

/// Size of the picture as a share of the screen.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Share(pub f32);

/// Size of the screen as the window system told it last.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Whole(UVec2);

#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct AfterLast;

pub struct SmallerPlugin;

impl Plugin for SmallerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Share(1.0)).init_resource::<Whole>();
        if !cfg!(target_os = "android") {
            return;
        }
        // At the start for a screen that has just turned, or one picture would be laid out for the wrong size.
        app.init_schedule(AfterLast).add_systems(First, (begin, shrink, touches).chain()).add_systems(AfterLast, shrink);
        // The engine puts the size of the screen back at the end of a frame, whenever the window has changed.
        app.world_mut().resource_mut::<MainScheduleOrder>().insert_after(Last, AfterLast);
    }
}

fn wanted(screen: UVec2, tier: Tier) -> f32 {
    if tier > Tier::Lowest { 1.0 } else { (LINES / screen.min_element().max(1) as f32).min(1.0) }
}

/// The first pictures would be as large as a window on a computer, and Android would squeeze them into the screen,
/// with the picture that lies over the window.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn begin(windows: Query<(Entity, &mut Window), With<PrimaryWindow>>, news: MessageWriter<WindowResized>, mut known: Local<bool>) {
    #[cfg(target_os = "android")]
    let real = splash::size();
    #[cfg(not(target_os = "android"))]
    let real = None;
    if !*known {
        *known = real.is_some_and(|r| settle(r, windows, news));
    }
}

/// Gives the window its real size, once it is there.
fn settle(
    real: UVec2,
    mut windows: Query<(Entity, &mut Window), With<PrimaryWindow>>,
    mut news: MessageWriter<WindowResized>,
) -> bool {
    let Ok((window, mut w)) = windows.single_mut() else { return false };
    if w.physical_size() != real {
        // Quietly, as below.
        let w = w.bypass_change_detection();
        w.resolution.set_physical_resolution(real.x, real.y);
        news.write(WindowResized { window, width: w.width(), height: w.height() });
    }
    true
}

pub fn shrink(
    q: Res<Quality>,
    mut windows: Query<(Entity, &mut Window), With<PrimaryWindow>>,
    mut share: ResMut<Share>,
    mut screen: ResMut<Whole>,
    mut news: MessageWriter<WindowResized>,
) {
    let Ok((window, mut w)) = windows.single_mut() else { return };
    let now = w.physical_size();
    if now != (screen.0.as_vec2() * share.0).round().as_uvec2() {
        // The window system has spoken.
        screen.0 = now;
    }
    // The system would stretch what lies over the window as well.
    let k = if splash::gone() { wanted(screen.0, q.tier) } else { 1.0 };
    let size = (screen.0.as_vec2() * k).round().as_uvec2();
    share.set_if_neq(Share(k));
    let scale = w.resolution.base_scale_factor() * k;
    if now == size && (w.scale_factor() - scale).abs() < 1e-4 {
        return;
    }
    // Quietly, or the engine would ask the window system about it.
    let w = w.bypass_change_detection();
    w.resolution.set_scale_factor_override((k < 1.0).then_some(scale));
    w.resolution.set_physical_resolution(size.x, size.y);
    news.write(WindowResized { window, width: w.width(), height: w.height() });
}

fn touches(share: Res<Share>, mut one: MessageMutator<TouchInput>, mut all: MessageMutator<WindowEvent>) {
    one.read().for_each(|t| t.position *= share.0);
    for e in all.read() {
        if let WindowEvent::TouchInput(t) = e {
            t.position *= share.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_shrinks_once_and_comes_back() {
        let mut app = App::new();
        app.insert_resource(Share(1.0))
            .init_resource::<Whole>()
            .insert_resource(Quality::new(Tier::Lowest))
            .add_message::<WindowResized>();
        app.add_systems(First, shrink).add_systems(Last, shrink);
        let mut w = Window { resolution: (2460, 1080).into(), ..default() };
        w.resolution.set_scale_factor(2.75);
        let id = app.world_mut().spawn((w, PrimaryWindow)).id();
        let seen = |app: &App| {
            let w = app.world().get::<Window>(id).unwrap();
            (w.physical_size(), w.size().round())
        };
        let whole = seen(&app).1;
        for _ in 0..3 {
            app.update();
            assert_eq!(seen(&app), (UVec2::new(1640, 720), whole));
        }
        // The engine puts the old size back.
        app.world_mut().get_mut::<Window>(id).unwrap().resolution.set_physical_resolution(2460, 1080);
        app.update();
        assert_eq!(seen(&app), (UVec2::new(1640, 720), whole));
        // The phone turns.
        app.world_mut().get_mut::<Window>(id).unwrap().resolution.set_physical_resolution(1080, 2460);
        for _ in 0..3 {
            app.update();
            assert_eq!(seen(&app), (UVec2::new(720, 1640), whole.yx()));
        }
        app.world_mut().get_mut::<Window>(id).unwrap().resolution.set_physical_resolution(2460, 1080);
        app.insert_resource(Quality::new(Tier::Low));
        app.update();
        assert_eq!(seen(&app), (UVec2::new(2460, 1080), whole));
    }
}
