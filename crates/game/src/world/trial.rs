// SPDX-License-Identifier: Apache-2.0
//! Shaders are only asked for when something is drawn. What stands beside or behind the first view
//! would be a dark shape for a moment when the camera turns to it, so while the loading picture is up one
//! of every kind is drawn wherever it stands.

use super::{Loaded, Whole};
use bevy::{
    camera::visibility::{NoFrustumCulling, RenderLayers, VisibilityRange},
    platform::collections::HashSet,
    prelude::*,
};

/// Drawn whatever the camera sees, with the distances from which it is shown otherwise.
#[derive(Component)]
pub struct Trial(Option<VisibilityRange>);

type Thing<'a> = (&'a Mesh3d, Option<&'a VisibilityRange>, Option<&'a RenderLayers>);

pub fn begin(
    commands: Commands,
    loaded: Option<Res<Loaded>>,
    kids: Query<&Children>,
    things: Query<Thing, Without<NoFrustumCulling>>,
) {
    if let Some(l) = loaded.filter(|l| l.is_changed()) {
        mark(In(l.root), commands, kids, things);
    }
}

fn mark(In(root): In<Entity>, mut commands: Commands, kids: Query<&Children>, things: Query<Thing, Without<NoFrustumCulling>>) {
    let mut seen = HashSet::new();
    for e in kids.iter_descendants(root) {
        let Ok((mesh, range, layers)) = things.get(e) else { continue };
        let fades = range.is_some_and(|r| !r.is_abrupt());
        if !seen.insert((mesh.id(), fades, layers.map(|l| l.iter().collect::<Vec<_>>()))) {
            continue;
        }
        let mut e = commands.entity(e);
        e.insert((Trial(range.cloned()), NoFrustumCulling));
        if let Some(r) = range {
            e.insert(everywhere(r));
        }
    }
}

/// The same kind of range, for its shader, from any distance.
fn everywhere(r: &VisibilityRange) -> VisibilityRange {
    let far = 1e6;
    let end = if r.is_abrupt() { far..far } else { far..far * 2.0 };
    VisibilityRange { start_margin: 0.0..0.0, end_margin: end, use_aabb: r.use_aabb }
}

pub fn end(commands: Commands, whole: Whole, all: Query<(Entity, &Trial)>, mut calm: Local<u32>) {
    *calm = if !all.is_empty() && whole.ready() { *calm + 1 } else { 0 };
    // As long as a hole waits before it opens.
    if *calm >= 6 {
        *calm = 0;
        give_back(commands, all);
    }
}

fn give_back(mut commands: Commands, all: Query<(Entity, &Trial)>) {
    for (e, t) in &all {
        let mut e = commands.entity(e);
        e.try_remove::<(Trial, NoFrustumCulling)>();
        if let Some(r) = &t.0 {
            e.try_insert(r.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// One of every kind, also far away, and each gets back what it had.
    #[test]
    fn one_of_every_kind_is_drawn_at_first() {
        let near = VisibilityRange::abrupt(0.0, 40.0);
        let fading = VisibilityRange { start_margin: 40.0..46.0, end_margin: 90.0..99.0, use_aabb: false };
        let mut meshes = Assets::<Mesh>::default();
        let [a, b] = [0, 1].map(|_| Mesh3d(meshes.add(Cuboid::default())));
        let mut w = World::new();
        let root = w.spawn_empty().id();
        let mut put = |m: &Mesh3d, r: Option<&VisibilityRange>| {
            let e = w.spawn((m.clone(), ChildOf(root))).id();
            if let Some(r) = r {
                w.entity_mut(e).insert(r.clone());
            }
            e
        };
        let all = [put(&a, None), put(&a, None), put(&b, Some(&near)), put(&b, Some(&near)), put(&b, Some(&fading))];
        w.run_system_once_with(mark, root).unwrap();
        assert_eq!(all.map(|e| w.get::<NoFrustumCulling>(e).is_some()), [true, false, true, false, true]);
        for (e, was) in [(all[2], &near), (all[4], &fading)] {
            let now = w.get::<VisibilityRange>(e).unwrap();
            assert_eq!(now.is_abrupt(), was.is_abrupt(), "another shader");
            assert!([0.0, 30.0, 2000.0].iter().all(|d| now.is_visible_at_all(*d)));
        }
        w.run_system_once(give_back).unwrap();
        assert!(all.iter().all(|e| w.get::<NoFrustumCulling>(*e).is_none() && w.get::<Trial>(*e).is_none()));
        assert!(w.get::<VisibilityRange>(all[2]) == Some(&near) && w.get::<VisibilityRange>(all[4]) == Some(&fading));
        assert!(w.get::<VisibilityRange>(all[0]).is_none());
    }
}
