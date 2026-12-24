// SPDX-License-Identifier: Apache-2.0
#![allow(clippy::too_many_arguments, clippy::type_complexity)]
#![allow(dead_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod bundle;
mod camera;
mod director;
mod fx;
mod people;
mod pipes;
mod play;
mod quality;
mod store;
mod studio;
mod world;

use bevy::{asset::embedded_asset, prelude::*};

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
    app.init_state::<app::Screen>()
        .insert_resource(quality::Quality::new(args.tier.unwrap_or(quality::Tier::High)))
        .add_plugins((
            store::StorePlugin { keep: args.demo.is_none() },
            world::WorldPlugin,
            pipes::PipesPlugin,
            play::PlayPlugin,
            director::DirectorPlugin,
            fx::FxPlugin,
            people::PeoplePlugin,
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
