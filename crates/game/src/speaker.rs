// SPDX-License-Identifier: Apache-2.0
//! Plays the sounds of the game with the engine's own player.

use crate::{
    audio::{self, Hush, Loop, Sound},
    away, bundle,
};
use bevy::{
    audio::{PlaybackMode, Volume},
    platform::collections::HashMap,
    prelude::*,
};

pub struct SpeakerPlugin;

impl Plugin for SpeakerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Files>()
            .add_systems(Startup, load)
            .add_systems(PreUpdate, hush.after(away::turn).run_if(resource_changed::<Hush>))
            // The engine starts sounds after the transforms. What is faded out must be gone by then.
            .add_systems(PostUpdate, (once, begin, follow).chain().after(audio::fade).before(TransformSystems::Propagate));
    }
}

#[derive(Resource, Default)]
struct Files(HashMap<String, Handle<AudioSource>>);

fn load(mut files: ResMut<Files>, server: Res<AssetServer>) {
    files.0 = bundle::list("sound", ".ogg").into_iter().map(|f| (f.clone(), server.load(f))).collect();
}

fn once(mut commands: Commands, files: Res<Files>, mut news: MessageReader<Sound>) {
    for s in news.read() {
        let Some(h) = files.0.get(&s.file) else { continue };
        let volume = Volume::Linear(s.volume);
        commands.spawn((AudioPlayer(h.clone()), PlaybackSettings { volume, speed: s.speed, ..PlaybackSettings::DESPAWN }));
    }
}

fn begin(mut commands: Commands, files: Res<Files>, new: Query<(Entity, &Loop), Added<Loop>>) {
    for (e, l) in &new {
        let Some(h) = files.0.get(&l.file) else { continue };
        let volume = Volume::Linear(l.volume);
        commands.entity(e).insert((AudioPlayer(h.clone()), PlaybackSettings { mode: PlaybackMode::Loop, volume, ..default() }));
    }
}

fn follow(mut all: Query<(&Loop, &mut AudioSink)>) {
    all.iter_mut().for_each(|(l, mut s)| s.set_volume(Volume::Linear(l.volume)));
}

fn hush(hush: Res<Hush>, all: Query<&AudioSink>) {
    all.iter().for_each(|s| if hush.0 { s.pause() } else { s.play() });
}
