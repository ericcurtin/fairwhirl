// SPDX-License-Identifier: Apache-2.0
//! Models from the bundle and their parts.

use bevy::{
    ecs::system::SystemParam,
    gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode},
    pbr::ExtendedMaterial,
    platform::collections::HashMap,
    prelude::*,
};

/// Loaded models by name, such as `plants/pine_a`.
#[derive(Resource, Default)]
pub struct Kit {
    pub models: HashMap<String, Handle<Gltf>>,
}

#[derive(Clone)]
pub struct Piece {
    /// Names from the root down, joined with `/`.
    pub path: String,
    pub mesh: Handle<Mesh>,
    pub material: Option<Handle<GltfMaterial>>,
    pub place: Mat4,
}

impl Kit {
    pub fn load(&mut self, server: &AssetServer, folder: &str) {
        // The village once more, in one file for editing.
        for f in crate::bundle::list(folder, ".glb").into_iter().filter(|f| !f.contains("_kit")) {
            let name = f.trim_end_matches(".glb").to_string();
            self.models.entry(name).or_insert_with(|| server.load(f));
        }
    }
    /// Keeps exactly the models of `names` besides the people, and asks for those that are new.
    /// Returns whether anything changed.
    pub fn stock(&mut self, server: &AssetServer, names: &std::collections::BTreeSet<String>) -> bool {
        let before = self.models.len();
        self.models.retain(|n, _| n.starts_with("people/") || names.contains(n));
        let mut changed = self.models.len() != before;
        for n in names {
            if !self.models.contains_key(n) {
                self.models.insert(n.clone(), server.load(format!("{n}.glb")));
                changed = true;
            }
        }
        changed
    }
    pub fn loaded(&self, server: &AssetServer) -> bool {
        self.models.values().all(|h| {
            let s = server.recursive_dependency_load_state(h);
            s.is_loaded() || s.is_failed()
        })
    }
    /// Names in a folder that start with a word, in order.
    pub fn named(&self, start: &str) -> Vec<String> {
        let own = |n: &str| n.strip_prefix(start).is_some_and(|r| r.is_empty() || r.starts_with('_'));
        let mut v: Vec<_> = self.models.keys().filter(|n| own(n)).cloned().collect();
        v.sort();
        v
    }
}

pub fn pieces(gltf: &Gltf, nodes: &Assets<GltfNode>, meshes: &Assets<GltfMesh>) -> Vec<Piece> {
    let mut inner = std::collections::HashSet::new();
    for n in gltf.nodes.iter().filter_map(|h| nodes.get(h)) {
        inner.extend(n.children.iter().map(|c| c.id()));
    }
    let mut out = Vec::new();
    let mut todo: Vec<_> =
        gltf.nodes.iter().filter(|h| !inner.contains(&h.id())).map(|h| (h.clone(), Mat4::IDENTITY, String::new())).collect();
    while let Some((h, above, path)) = todo.pop() {
        let Some(n) = nodes.get(&h) else { continue };
        let place = above * n.transform.to_matrix();
        let path = format!("{path}/{}", n.name);
        if let Some(m) = n.mesh.as_ref().and_then(|m| meshes.get(m)) {
            for p in &m.primitives {
                out.push(Piece { path: path.clone(), mesh: p.mesh.clone(), material: p.material.clone(), place });
            }
        }
        todo.extend(n.children.iter().map(|c| (c.clone(), place, path.clone())));
    }
    out
}

pub type FoliageMaterial = ExtendedMaterial<StandardMaterial, super::plants::FoliageExt>;

/// Read access to the inside of loaded models.
#[derive(SystemParam)]
pub struct Parts<'w> {
    pub gltfs: Res<'w, Assets<Gltf>>,
    pub nodes: Res<'w, Assets<GltfNode>>,
    pub gmeshes: Res<'w, Assets<GltfMesh>>,
    pub gmats: Res<'w, Assets<GltfMaterial>>,
    pub meshes: Res<'w, Assets<Mesh>>,
}

impl Parts<'_> {
    pub fn of(&self, kit: &Kit, name: &str) -> Vec<Piece> {
        let g = kit.models.get(name).and_then(|h| self.gltfs.get(h));
        g.map(|g| pieces(g, &self.nodes, &self.gmeshes)).unwrap_or_default()
    }

    /// Pieces with engine materials.
    pub fn standard(
        &self,
        kit: &Kit,
        name: &str,
        plain: &mut Assets<StandardMaterial>,
    ) -> Vec<(Handle<Mesh>, Handle<StandardMaterial>, Transform)> {
        let mut done: HashMap<AssetId<GltfMaterial>, Handle<StandardMaterial>> = default();
        self.of(kit, name)
            .into_iter()
            .map(|p| {
                let mat = match p.material.as_ref().and_then(|h| Some((h.id(), self.gmats.get(h)?))) {
                    Some((id, m)) => done.entry(id).or_insert_with(|| plain.add(engine_material(m))).clone(),
                    None => plain.add(StandardMaterial::default()),
                };
                (p.mesh, mat, Transform::from_matrix(p.place))
            })
            .collect()
    }
}

pub fn engine_material(m: &GltfMaterial) -> StandardMaterial {
    let mut s = bevy::pbr::gltf::standard_material_from_gltf_material(m);
    if matches!(s.alpha_mode, AlphaMode::Mask(_)) {
        s.cull_mode = None;
    }
    s
}
