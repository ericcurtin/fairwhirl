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
type Things<'w, 's> = Query<'w, 's, Thing<'static>, Without<NoFrustumCulling>>;

/// What was drawn so far for the hole that is there.
#[derive(Resource, Default)]
pub struct Row {
    root: Option<Entity>,
    seen: HashSet<(AssetId<Mesh>, bool, Option<Vec<usize>>)>,
    /// Something may still come, such as the people.
    open: bool,
}

pub fn begin(
    commands: Commands,
    loaded: Option<Res<Loaded>>,
    whole: Whole,
    kids: Query<&Children>,
    above: Query<&ChildOf>,
    things: Things,
    new: Query<Entity, Added<Mesh3d>>,
    mut row: ResMut<Row>,
) {
    let Some(l) = loaded else { return };
    row.open |= !whole.drawn();
    let list: Vec<_> = if l.is_changed() {
        *row = Row { root: Some(l.root), open: true, ..default() };
        kids.iter_descendants(l.root).collect()
    } else if row.open {
        new.iter().filter(|e| above.iter_ancestors(*e).any(|a| Some(a) == row.root)).collect()
    } else {
        return;
    };
    mark(commands, list, &things, &mut row);
}

fn mark(mut commands: Commands, list: Vec<Entity>, things: &Things, row: &mut Row) {
    for e in list {
        let Ok((mesh, range, layers)) = things.get(e) else { continue };
        let fades = range.is_some_and(|r| !r.is_abrupt());
        if !row.seen.insert((mesh.id(), fades, layers.map(|l| l.iter().collect()))) {
            continue;
        }
        let mut e = commands.entity(e);
        e.try_insert((Trial(range.cloned()), NoFrustumCulling));
        if let Some(r) = range {
            e.try_insert(everywhere(r));
        }
    }
}

/// The same kind of range, for its shader, from any distance.
fn everywhere(r: &VisibilityRange) -> VisibilityRange {
    let far = 1e6;
    let end = if r.is_abrupt() { far..far } else { far..far * 2.0 };
    VisibilityRange { start_margin: 0.0..0.0, end_margin: end, use_aabb: r.use_aabb }
}

pub fn end(commands: Commands, whole: Whole, all: Query<(Entity, &Trial)>, mut row: ResMut<Row>, mut calm: Local<u32>) {
    *calm = if row.open && whole.drawn() { *calm + 1 } else { 0 };
    // As long as a hole waits before it opens.
    if *calm >= 6 {
        (*calm, row.open) = (0, false);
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
        let first = move |commands: Commands, kids: Query<&Children>, things: Things, mut row: ResMut<Row>| {
            mark(commands, kids.iter_descendants(root).collect(), &things, &mut row);
        };
        w.init_resource::<Row>();
        w.run_system_once(first).unwrap();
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
