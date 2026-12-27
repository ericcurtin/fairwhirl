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
        use chrono::Offset;
        chrono::Local::now().offset().fix().local_minus_utc() as i64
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
