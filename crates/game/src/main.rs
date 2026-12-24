// SPDX-License-Identifier: Apache-2.0
#![allow(clippy::too_many_arguments, clippy::type_complexity)]
#![allow(dead_code)]

mod app;
mod bundle;
mod camera;
mod pipes;
mod quality;
mod studio;
mod world;

use bevy::{asset::embedded_asset, prelude::*};

fn main() {
    let args = studio::Args::read();
    let mut app = App::new();
    studio::engine(&mut app, &args);
    embedded_asset!(app, "shaders/ground.wesl");
    embedded_asset!(app, "shaders/sky.wesl");
    embedded_asset!(app, "shaders/water.wesl");
    embedded_asset!(app, "shaders/grass.wesl");
    embedded_asset!(app, "shaders/foliage.wesl");
    app.insert_resource(quality::Quality::new(args.tier))
        .add_plugins((world::WorldPlugin, pipes::PipesPlugin))
        .add_systems(PostUpdate, camera::reflect.before(TransformSystems::Propagate));
    studio::still(&mut app, &args);
    app.run();
}
