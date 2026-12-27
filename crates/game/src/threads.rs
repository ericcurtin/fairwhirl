// SPDX-License-Identifier: Apache-2.0
//! Systems run one after another. There are nine hundred in a frame and nearly all
//! take a few microseconds, less than it costs to wake another thread for them.
//! The picture is still made beside the game, and long lists are still shared out.

use bevy::{
    ecs::schedule::{Schedules, SingleThreadedExecutor},
    prelude::*,
    render::RenderApp,
};

/// Call this when everything has been added. `many` leaves the drawing as the engine has it.
pub fn calm(app: &mut App, many: bool) {
    in_line(app.world_mut());
    // There the window may only be touched from the main thread, which this way it would not be.
    if !many
        && !cfg!(any(target_os = "macos", target_os = "ios"))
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

/// Other apps start in the background of a phone all the time, and each takes most of the processors for
/// a second. Android lets the thread that draws an app go before them, but only knows the one that the
/// app began with. A picture of this game waits for these too, by the beginnings of their names.
#[cfg(target_os = "android")]
const FIRST: [(&str, i32); 5] =
    [("android_main", -10), ("Render thread", -10), ("mali-cmar", -10), ("Compute Task", -8), ("sound", -8)];

/// Some of them begin much later than the game does, so it keeps looking.
#[cfg(target_os = "android")]
pub fn first() {
    let look = || {
        let mut seen = std::collections::HashSet::new();
        loop {
            for e in std::fs::read_dir("/proc/self/task").into_iter().flatten().flatten() {
                let Some(id) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
                let name = std::fs::read_to_string(e.path().join("comm")).unwrap_or_default();
                if let Some((_, n)) = FIRST.iter().find(|(f, _)| name.starts_with(f))
                    && seen.insert(id)
                {
                    // SAFETY: changes nothing but how this thread is scheduled.
                    let done = unsafe { libc::setpriority(libc::PRIO_PROCESS, id, *n) } == 0;
                    info!("{} goes first: {done}", name.trim());
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    };
    if let Err(e) = std::thread::Builder::new().name("first".into()).spawn(look) {
        warn!("no thread to put others first: {e}");
    }
}
