// SPDX-License-Identifier: Apache-2.0
#![allow(clippy::too_many_arguments, clippy::needless_range_loop, clippy::type_complexity)]
#![allow(dead_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod audio;
mod bundle;
mod camera;
mod director;
mod display;
mod fx;
mod party;
mod people;
mod pipes;
mod play;
mod quality;
mod roster;
mod sensor;
mod store;
mod studio;
mod ui;
mod world;

use bevy::{asset::embedded_asset, prelude::*};

/// Android starts here, with this program built as a library.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: bevy::android::android_activity::AndroidApp) {
    bevy::android::ANDROID_APP.set(android).ok();
    main();
}

fn main() -> AppExit {
    let args = studio::Args::read();
    if args.help {
        return AppExit::Success;
    }
    let mut app = App::new();
    studio::engine(&mut app, &args);
    embedded_asset!(app, "shaders/ground.wesl");
    embedded_asset!(app, "shaders/sky.wesl");
    embedded_asset!(app, "shaders/water.wesl");
    embedded_asset!(app, "shaders/grass.wesl");
    embedded_asset!(app, "shaders/foliage.wesl");
    embedded_asset!(app, "shaders/woods.wesl");
    app.init_state::<app::Screen>()
        .insert_resource(quality::Quality::new(args.tier.unwrap_or(quality::Tier::High)))
        .add_plugins((
            store::StorePlugin { keep: args.demo.is_none() || std::env::var_os("FAIRWHIRL_DATA").is_some() },
            world::WorldPlugin,
            pipes::PipesPlugin,
            play::PlayPlugin,
            director::DirectorPlugin,
            fx::FxPlugin,
            party::PartyPlugin,
            people::PeoplePlugin,
            sensor::SensorPlugin,
            ui::UiPlugin,
            audio::SoundPlugin,
            display::DisplayPlugin,
        ))
        .add_systems(Update, (play::input::rumble, loading.run_if(in_state(app::Screen::Loading))))
        .add_systems(PostUpdate, camera::reflect.after(director::direct).before(TransformSystems::Propagate))
        .add_plugins(studio::StudioPlugin(args));
    app.run()
}

fn loading(ready: Res<world::Ready>, mut next: ResMut<NextState<app::Screen>>) {
    if ready.0 {
        next.set(app::Screen::Title);
    }
}
