// SPDX-License-Identifier: Apache-2.0
//! In the bundle for phones a model has all of its faces, and beside them a short list of those that a
//! simple phone draws (`xtask/src/phone.rs`). The way to a file tells which of them are wanted.

use super::kit::FULL;
use bevy::{
    asset::LoadContext,
    gltf::{
        GltfAssetLabel, GltfMesh,
        extensions::{ErasedGltfExtensionHandler, GltfExtensionHandler},
        gltf,
    },
    mesh::{Indices, MeshVertexAttribute, VertexAttributeValues},
    platform::collections::HashMap,
    prelude::*,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Extras {
    /// Number of the list, and how many corners from the first on it needs.
    few: [usize; 2],
}

/// Takes the short lists of a model, unless the whole model is asked for.
#[derive(Clone, Default)]
pub struct Few(Vec<(usize, Indices, usize)>);

fn short(gltf: &gltf::Gltf, p: &gltf::Primitive, data: &[Vec<u8>]) -> Option<(Indices, usize)> {
    let [list, corners] = serde_json::from_str::<Extras>(p.extras().as_ref()?.get()).ok()?.few;
    let list = gltf.accessors().nth(list)?;
    let view = list.view()?;
    let from = view.offset() + list.offset();
    let bytes = data.get(view.buffer().index())?.get(from..from + list.count() * list.size())?;
    let faces = match list.size() {
        2 => Indices::U16(bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect()),
        4 => Indices::U32(bytes.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()),
        _ => return None,
    };
    Some((faces, corners))
}

/// Forgets all corners but the first `n`.
fn cut(mesh: &mut Mesh, n: usize) {
    let all = mesh.count_vertices();
    if n == 0 || n >= all {
        return;
    }
    // Those of one way to move stand behind those of the one before.
    if let Some(m) = mesh.get_morph_targets() {
        let few = m.chunks(all).flat_map(|m| &m[..n]).copied().collect();
        mesh.set_morph_targets(few);
    }
    for (_, v) in mesh.attributes_mut() {
        truncate(v, n);
    }
}

macro_rules! truncate {
    ($($kind:ident)*) => {
        fn truncate(v: &mut VertexAttributeValues, n: usize) {
            match v {
                $(VertexAttributeValues::$kind(v) => { v.truncate(n); v.shrink_to_fit() })*
            }
        }
    };
}
truncate!(Uint8 Uint8x2 Uint8x4 Sint8 Sint8x2 Sint8x4 Unorm8 Unorm8x2 Unorm8x4 Snorm8 Snorm8x2 Snorm8x4 Uint16 Uint16x2 Uint16x4 Sint16 Sint16x2 Sint16x4 Unorm16 Unorm16x2 Unorm16x4 Snorm16 Snorm16x2 Snorm16x4 Float16 Float16x2 Float16x4 Float32 Float32x2 Float32x3 Float32x4 Uint32 Uint32x2 Uint32x3 Uint32x4 Sint32 Sint32x2 Sint32x3 Sint32x4 Float64 Float64x2 Float64x3 Float64x4 Unorm8x4Bgra Unorm10_10_10_2 );

impl GltfExtensionHandler for Few {
    fn dyn_clone(&self) -> Box<dyn ErasedGltfExtensionHandler> {
        Box::new(self.clone())
    }

    fn on_gltf_primitive(
        &mut self,
        at: &mut LoadContext<'_>,
        gltf: &gltf::Gltf,
        _: &gltf::Mesh,
        p: &gltf::Primitive,
        data: &[Vec<u8>],
        _: &HashMap<Box<str>, MeshVertexAttribute>,
        _: bool,
        _: bool,
        _: &mut Option<Mesh>,
    ) -> impl bevy::tasks::ConditionalSendFuture<Output = ()> {
        let full = at.path().source().as_str() == Some(FULL);
        if let Some((faces, corners)) = (!full).then(|| short(gltf, p, data)).flatten() {
            self.0.push((p.index(), faces, corners));
        }
        async {}
    }

    /// The parts are there now, and nobody else has them yet.
    fn on_gltf_mesh(&mut self, at: &mut LoadContext<'_>, m: &gltf::Mesh, _: Handle<GltfMesh>) {
        for (primitive, faces, corners) in std::mem::take(&mut self.0) {
            let name = GltfAssetLabel::Primitive { mesh: m.index(), primitive }.to_string();
            let Some(mut mesh) = at.get_labeled(&name).and_then(|a| a.get::<Mesh>()).cloned() else { continue };
            mesh.insert_indices(faces);
            cut(&mut mesh, corners);
            at.add_labeled_asset(name, mesh);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{asset::RenderAssetUsages, mesh::morph::MorphAttributes, render::render_resource::PrimitiveTopology};

    #[test]
    fn only_the_first_corners_stay_and_move_as_before() {
        let spots = |n: usize| (0..n).map(|i| [i as f32, 0.0, 1.0]).collect::<Vec<_>>();
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, spots(5))
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.5f32, 0.25]; 5]);
        let move_by = |x: f32| MorphAttributes { position: Vec3::splat(x), ..default() };
        m.set_morph_targets((0..10).map(|i| move_by(i as f32)).collect());
        cut(&mut m, 3);
        assert_eq!(m.count_vertices(), 3);
        assert_eq!(m.attribute(Mesh::ATTRIBUTE_UV_0).unwrap().len(), 3);
        let left: Vec<f32> = m.get_morph_targets().unwrap().iter().map(|t| t.position.x).collect();
        assert_eq!(left, [0.0, 1.0, 2.0, 5.0, 6.0, 7.0]);
        cut(&mut m, 9);
        assert_eq!(m.count_vertices(), 3);
    }
}
