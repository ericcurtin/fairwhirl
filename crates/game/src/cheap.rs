// SPDX-License-Identifier: Apache-2.0
//! Simple light for the lowest quality. The engine's own light is written for bigger graphics
//! cards, so short functions take its place, and ground and water have shaders of their own.

use crate::quality::{Quality, Tier};
use bevy::{
    light::cluster::GlobalClusterSettings,
    prelude::*,
    render::{
        RenderApp, RenderStartup,
        batching::gpu_preprocessing::{GpuPreprocessingMode, GpuPreprocessingSupport},
        init_gpu_resource,
    },
    shader::Shader,
};

/// Short functions for a file of the engine. Each takes the place of one there, which is only
/// called something else meanwhile.
struct Short {
    file: &'static str,
    names: &'static [[&'static str; 2]],
    text: &'static str,
}

const ENGINE: [Short; 4] = [
    Short {
        file: "bevy_pbr/render/pbr_functions.wesl",
        names: &[["fn apply_pbr_lighting(", "fn full_pbr_lighting("], ["fn apply_fog(", "fn full_fog("]],
        text: include_str!("shaders/low/pbr.wesl"),
    },
    Short {
        file: "bevy_pbr/render/shadows.wesl",
        names: &[["fn fetch_directional_shadow(", "fn full_directional_shadow("]],
        text: include_str!("shaders/low/shadow.wesl"),
    },
    Short {
        file: "bevy_pbr/render/pbr_fragment.wesl",
        names: &[["fn pbr_input_from_standard_material(", "fn full_input_from_standard_material("]],
        text: include_str!("shaders/low/input.wesl"),
    },
    Short {
        file: "bevy_core_pipeline/tonemapping.wesl",
        names: &[["fn tone_mapping(", "fn full_tone_mapping("]],
        text: include_str!("shaders/low/tone.wesl"),
    },
];

/// Shaders of our own that are others altogether: the file, usually, on the lowest quality.
const OWN: [[&str; 3]; 3] = [
    ["shaders/ground.wesl", include_str!("shaders/ground.wesl"), GROUND],
    ["shaders/ground_vertex.wesl", include_str!("shaders/ground_vertex.wesl"), GROUND],
    ["shaders/water.wesl", include_str!("shaders/water.wesl"), include_str!("shaders/low/water.wesl")],
];

const GROUND: &str = concat!(include_str!("shaders/low/ground.wesl"), include_str!("shaders/low/light.wesl"));

pub struct CheapPlugin;

impl Plugin for CheapPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, (swap, flat));
        if crate::bundle::lean() {
            app.add_systems(Startup, |mut c: ResMut<GlobalClusterSettings>| c.gpu_clustering = None);
        }
    }
}

/// The soft shadow of a piece of the interface, while it is not drawn.
#[derive(Component)]
struct Shade(BoxShadow);

/// Soft shadows cover far more of the screen than the pieces they belong to.
fn flat(mut commands: Commands, q: Res<Quality>, drawn: Query<(Entity, &BoxShadow)>, kept: Query<(Entity, &Shade)>) {
    if q.tier == Tier::Lowest {
        drawn.iter().for_each(|(e, s)| _ = commands.entity(e).try_insert(Shade(s.clone())).try_remove::<BoxShadow>());
    } else {
        kept.iter().for_each(|(e, s)| _ = commands.entity(e).try_insert(s.0.clone()).try_remove::<Shade>());
    }
}

/// Without help of the graphics card in sorting what to draw. The plugin of the engine for this is
/// told in `studio.rs`, and the rest of the engine must know too.
fn unsorted(mut s: ResMut<GpuPreprocessingSupport>) {
    s.max_supported_mode = GpuPreprocessingMode::None;
}

/// On phones the processor sorts what to draw, unless `sort` leaves it to the graphics card.
pub fn lean(app: &mut App, sort: bool) {
    if !sort
        && crate::bundle::lean()
        && let Some(r) = app.get_sub_app_mut(RenderApp)
    {
        r.add_systems(RenderStartup, unsorted.after(init_gpu_resource::<GpuPreprocessingSupport>));
        crate::order::near_first(app);
    }
}

impl Short {
    /// The file for this quality, if it is another one than `now`.
    fn wanted(&self, now: &str, low: bool) -> Option<String> {
        match (low, now.strip_suffix(self.text)) {
            (true, None) => Some(self.names.iter().fold(now.to_string(), |t, [a, b]| t.replacen(a, b, 1)) + self.text),
            (false, Some(rest)) => Some(self.names.iter().fold(rest.to_string(), |t, [a, b]| t.replacen(b, a, 1))),
            _ => None,
        }
    }
}

fn wanted(path: &str, now: &str, low: bool) -> Option<String> {
    if let Some(s) = ENGINE.iter().find(|s| path.ends_with(s.file)) {
        return s.wanted(now, low);
    }
    let [_, usual, short] = OWN.iter().find(|o| path.starts_with("embedded://fairwhirl/") && path.ends_with(o[0]))?;
    let text = if low { short } else { usual };
    (*text != now).then(|| text.to_string())
}

/// Shaders arrive one after the other, and the quality can change later.
fn swap(q: Res<Quality>, mut news: MessageReader<AssetEvent<Shader>>, mut shaders: ResMut<Assets<Shader>>) {
    let fresh = news.read().any(|e| matches!(e, AssetEvent::Added { .. }));
    if !fresh && !q.is_changed() {
        return;
    }
    let low = q.tier == Tier::Lowest;
    let texts: Vec<_> = shaders
        .iter()
        .filter_map(|(id, s)| Some((id, Shader::from_wesl(wanted(&s.path, s.source.as_str(), low)?, s.path.clone()))))
        .collect();
    for (id, new) in texts {
        if let Some(mut s) = shaders.get_mut(id) {
            (s.source, s.imports) = (new.source, new.imports);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaders_are_swapped_and_back() {
        for s in &ENGINE {
            let full: String = s.names.iter().map(|[a, _]| format!("{a}\n    in: X,\n) {{}}\n")).collect();
            let low = wanted(s.file, &full, true).unwrap();
            assert!(s.names.iter().all(|[a, b]| low.matches(a).count() == 1 && low.contains(b)) && low.ends_with(s.text));
            assert_eq!(wanted(s.file, &low, true), None);
            assert_eq!(wanted(s.file, &low, false).unwrap(), full);
            assert_eq!(wanted(s.file, &full, false), None);
        }
        for [file, usual, short] in OWN {
            let path = format!("embedded://fairwhirl/{file}");
            assert_eq!(wanted(&path, usual, true).as_deref(), Some(short));
            assert_eq!(wanted(&path, short, false).as_deref(), Some(usual));
            assert_eq!(wanted(&path, usual, false), None);
        }
    }
}
