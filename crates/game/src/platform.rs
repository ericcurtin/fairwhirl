// SPDX-License-Identifier: Apache-2.0
//! What the game needs from the machine below it. The program uses [`Desktop`], another
//! program can bring its own to [`crate::run`].

use bevy::{app::PluginGroupBuilder, prelude::*, render::settings::RenderResources};
use std::{
    path::PathBuf,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

/// The answers given here need no window, no sound and no local time.
pub trait Platform: Send + Sync + 'static {
    /// The folder for everything saved. Without one nothing is kept.
    fn saves(&self) -> Option<PathBuf> {
        crate::store::usual()
    }
    /// The folder with the asset bundle.
    fn assets(&self) -> String {
        crate::bundle::usual()
    }
    /// Seconds since 1970.
    fn now(&self) -> i64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
    }
    /// Seconds that local time is ahead of UTC.
    fn zone(&self) -> i64 {
        0
    }
    /// Changes the window that is about to open, such as its size. False: there is none, and
    /// the game only draws pictures.
    fn window(&self, _: &mut Window) -> bool {
        false
    }
    /// Opens a page of the web in front of the game. False: it cannot.
    fn browse(&self, _: &str) -> bool {
        false
    }
    /// A graphics device that is ready. Otherwise the engine looks for one.
    fn graphics(&self) -> Option<RenderResources> {
        None
    }
    /// Adds what runs the app, passes on controllers as the engine's own messages, keeps
    /// [`crate::Insets`] right and plays every [`crate::Sound`] and [`crate::Loop`] unless [`crate::Hush`] says so.
    fn build(&self, _: &mut App) {}
}

/// Computers and phones. Without the feature `desktop` it has no window and no sound.
pub struct Desktop;

#[cfg(feature = "desktop")]
impl Platform for Desktop {
    fn zone(&self) -> i64 {
        zone()
    }
    fn window(&self, _: &mut Window) -> bool {
        true
    }
    fn browse(&self, page: &str) -> bool {
        browse(page)
    }
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::speaker::SpeakerPlugin);
    }
}
#[cfg(not(feature = "desktop"))]
impl Platform for Desktop {}

/// Seconds that the clock on the wall is ahead of the world's.
#[cfg(all(feature = "desktop", unix))]
fn zone() -> i64 {
    // SAFETY: plain numbers, zero is a time. Both pointers are good for the call.
    unsafe {
        let mut wall: libc::tm = std::mem::zeroed();
        let now = libc::time(std::ptr::null_mut());
        if libc::localtime_r(&now, &mut wall).is_null() { 0 } else { wall.tm_gmtoff as i64 }
    }
}
#[cfg(all(feature = "desktop", windows))]
fn zone() -> i64 {
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    // SAFETY: plain numbers, and the pointer is good for the call.
    let (kind, z) = unsafe {
        let mut z: TIME_ZONE_INFORMATION = std::mem::zeroed();
        (GetTimeZoneInformation(&mut z), z)
    };
    // 1 is winter time, 2 summer time.
    let more = match kind {
        1 => z.StandardBias,
        2 => z.DaylightBias,
        _ => 0,
    };
    -60 * (z.Bias + more) as i64
}

/// Asks the system, which knows the player's browser.
#[cfg(all(feature = "desktop", not(any(target_os = "android", target_os = "ios"))))]
fn browse(page: &str) -> bool {
    let mut ask = if cfg!(target_os = "windows") {
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" })
    };
    ask.arg(page).spawn().is_ok()
}

#[cfg(all(feature = "desktop", any(target_os = "android", target_os = "ios")))]
fn browse(_: &str) -> bool {
    false
}

static HERE: OnceLock<Box<dyn Platform>> = OnceLock::new();

/// Only the first one counts.
pub fn choose(p: impl Platform) {
    HERE.set(Box::new(p)).ok();
}

pub fn here() -> &'static dyn Platform {
    &**HERE.get_or_init(|| Box::new(Desktop))
}

/// The engine without a window.
pub fn bare(plugins: PluginGroupBuilder) -> PluginGroupBuilder {
    #[cfg(feature = "desktop")]
    let plugins = plugins.disable::<bevy::winit::WinitPlugin>();
    plugins
}

#[cfg(all(test, feature = "desktop", unix))]
mod tests {
    #[test]
    fn the_wall_clock_is_that_of_the_system() {
        let said = std::process::Command::new("date").arg("+%z").output().unwrap().stdout;
        let said: i64 = String::from_utf8(said).unwrap().trim().parse().unwrap();
        assert_eq!(super::zone(), (said / 100 * 60 + said % 100) * 60);
    }
}
