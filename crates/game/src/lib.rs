// SPDX-License-Identifier: Apache-2.0
//! Fairwhirl, an arcade golf game. The program itself is `main.rs`.

#![allow(clippy::too_many_arguments, clippy::needless_range_loop, clippy::type_complexity)]

mod app;
mod audio;
mod away;
mod beat;
mod bundle;
mod camera;
mod card;
mod cheap;
mod crash;
mod director;
mod display;
mod even;
mod eyes;
mod finger;
mod fx;
mod handheld;
mod insets;
mod memory;
mod opening;
mod order;
mod pace;
mod pad;
mod party;
mod passes;
mod people;
mod pilot;
mod pipes;
pub mod platform;
mod play;
mod portraits;
mod quality;
mod room;
mod roster;
mod save;
mod sensor;
mod shop;
mod short;
mod shots;
mod smaller;
#[cfg(feature = "desktop")]
mod speaker;
mod splash;
#[cfg(feature = "steps")]
mod steps;
mod still;
mod store;
mod studio;
mod targets;
mod threads;
mod turn;
mod ui;
mod update;
mod world;
mod wow;

pub use audio::{Hush, Loop, Sound};
pub use bevy;
pub use insets::Insets;
pub use platform::{Desktop, Platform};

use bevy::{asset::embedded_asset, prelude::*, shader::finished};

/// Published builds get their own number, see `.github/version.sh`.
pub const VERSION: &str = match option_env!("FAIRWHIRL_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

/// Where the manual of just this version is. Others read the newest one.
pub fn manual() -> String {
    let at = option_env!("FAIRWHIRL_VERSION").map_or("main".into(), |v| format!("v{v}"));
    format!("https://github.com/ericcurtin/fairwhirl/blob/{at}/docs/manual.md")
}

/// Android starts here, see `main.rs`.
#[cfg(target_os = "android")]
pub fn on_android(android: bevy::android::android_activity::AndroidApp) {
    if bevy::android::ANDROID_APP.set(android).is_err() {
        away::android::leave();
    }
    run(Desktop);
}

/// Hands big blocks back to the system as soon as they are free. Reading the pictures leaves
/// gigabytes of holes otherwise.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn tidy_memory() {
    // SAFETY: called first thing, before any other thread runs.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 256 * 1024);
        libc::mallopt(libc::M_ARENA_MAX, 4);
    }
}

/// Plays the game on this platform until it is left.
pub fn run(platform: impl Platform) -> AppExit {
    opening::since();
    platform::choose(platform);
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    tidy_memory();
    let mut args = studio::Args::read();
    if args.help {
        return AppExit::Success;
    }
    if args.update {
        return update::now();
    }
    if let Some(end) = update::begin(&args) {
        return end;
    }
    handheld::begin(&mut args);
    if let Some(id) = &args.files {
        let all = fairwhirl_content::courses();
        return match all.iter().find(|c| c.id == *id) {
            Some(c) => {
                world::files(c, &all).iter().for_each(|f| println!("{f}"));
                AppExit::Success
            }
            None => AppExit::error(),
        };
    }
    let (pace, watch, sort, many) = (args.pace, args.watch, args.sort, args.many);
    if let Some(dir) = store::cache() {
        bevy::shader::keep_composed_in(dir);
    }
    if let Some(pack) = bundle::read("shaders.bin").and_then(finished::Pack::read) {
        finished::ship(pack);
    }
    if let Some(e) = args.shaders.as_ref().and_then(|f| finished::list_in(f.as_ref()).err()) {
        eprintln!("no list of shaders: {e}");
    }
    let mut app = App::new();
    // A fault in one system is written down and does not end a round.
    app.set_error_handler(bevy::ecs::error::error);
    studio::engine(&mut app, &mut args);
    opening::mark("engine");
    #[cfg(target_os = "android")]
    threads::first();
    embedded_asset!(app, "shaders/ground.wesl");
    embedded_asset!(app, "shaders/ground_vertex.wesl");
    embedded_asset!(app, "shaders/sky.wesl");
    embedded_asset!(app, "shaders/water.wesl");
    embedded_asset!(app, "shaders/grass.wesl");
    embedded_asset!(app, "shaders/foliage.wesl");
    embedded_asset!(app, "shaders/woods.wesl");
    embedded_asset!(app, "shaders/skin.wesl");
    embedded_asset!(app, "shaders/flow.wesl");
    embedded_asset!(app, "shaders/picture.wesl");
    embedded_asset!(app, "shaders/shade.wesl");
    app.init_state::<app::Screen>()
        .insert_resource(quality::Quality::new(args.tier.unwrap_or(quality::Tier::High)))
        .add_plugins((
            store::StorePlugin { keep: args.demo.is_none() || std::env::var_os("FAIRWHIRL_DATA").is_some() },
            world::WorldPlugin,
            pipes::PipesPlugin,
            play::PlayPlugin,
            director::DirectorPlugin,
            fx::FxPlugin,
            targets::TargetsPlugin,
            (party::PartyPlugin, wow::WowPlugin),
            people::PeoplePlugin,
            sensor::SensorPlugin,
            ui::UiPlugin,
            audio::SoundPlugin,
            (
                display::DisplayPlugin,
                even::EvenPlugin,
                insets::InsetsPlugin,
                memory::MemoryPlugin,
                crash::CrashPlugin,
                away::AwayPlugin,
                cheap::CheapPlugin,
                smaller::SmallerPlugin,
                update::UpdatePlugin,
                turn::TurnPlugin,
                shop::ShopPlugin,
            ),
            opening::OpeningPlugin,
            room::RoomPlugin,
        ))
        .add_systems(Update, play::input::rumble)
        .add_systems(PostUpdate, camera::reflect.after(director::direct).before(TransformSystems::Propagate))
        .add_plugins((studio::StudioPlugin(args), beat::BeatPlugin));
    if pace {
        app.add_plugins(pace::PacePlugin);
    }
    if watch {
        app.add_plugins(people::watch::WatchPlugin);
    }
    platform::here().build(&mut app);
    cheap::lean(&mut app, sort);
    if bundle::lean() {
        passes::few(&mut app);
    }
    threads::calm(&mut app, many);
    opening::mark("game");
    let end = app.run();
    update::leave();
    end
}
