// SPDX-License-Identifier: Apache-2.0
//! Systems run one after another. There are nine hundred in a frame and nearly all
//! take a few microseconds, less than it costs to wake another thread for them.
//! The picture is still made beside the game, and long lists are still shared out.

use bevy::{
    ecs::schedule::{Schedules, SingleThreadedExecutor},
    prelude::*,
    render::RenderApp,
};

/// Call this when everything has been added.
pub fn calm(app: &mut App) {
    in_line(app.world_mut());
    // There the window may only be touched from the main thread, which this way it would not be.
    if !cfg!(any(target_os = "macos", target_os = "ios"))
        && let Some(r) = app.get_sub_app_mut(RenderApp)
    {
        in_line(r.world_mut());
    }
}

fn in_line(w: &mut World) {
    if let Some(mut all) = w.get_resource_mut::<Schedules>() {
        all.iter_mut().for_each(|(_, s)| _ = s.set_executor(SingleThreadedExecutor::new()));
    }
}
