// SPDX-License-Identifier: Apache-2.0
//! Real blades around the camera, drawn as copies of a few patches.

use super::{land::Fields, look::Palette, water::MAIN_ONLY};
use crate::{
    camera::Eye,
    quality::{Quality, Tier},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::{
        primitives::Aabb,
        visibility::{NoAutoAabb, RenderLayers},
    },
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::*,
    shader::ShaderRef,
};
use fairwhirl_content::HoleMap;
use fairwhirl_core::{Ground, Rng};

const PATCH: f32 = 4.0;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct GrassMaterial {
    #[uniform(0)]
    pub origin: Vec2,
    #[uniform(0)]
    pub size: Vec2,
    #[uniform(0)]
    pub wind: Vec4,
    #[uniform(0)]
    pub fair: Vec4,
    #[uniform(0)]
    pub rough: Vec4,
    #[uniform(0)]
    pub reach: Vec4,
    #[texture(1, visibility(vertex, fragment))]
    #[sampler(3, visibility(vertex, fragment))]
    pub field_a: Handle<Image>,
    #[texture(2, visibility(vertex, fragment))]
    pub field_b: Handle<Image>,
    #[texture(4, sample_type = "float", filterable = false, visibility(vertex, fragment))]
    pub height: Handle<Image>,
    #[texture(5, visibility(vertex, fragment))]
    #[sampler(6, visibility(vertex, fragment))]
    pub noise: Handle<Image>,
}

impl Material for GrassMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://fairwhirl/shaders/grass.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://fairwhirl/shaders/grass.wesl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        d: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

fn patch(per_m2: f32, width: f32, joints: usize, seed: u64) -> Mesh {
    let mut r = Rng::new(seed);
    let n = (per_m2 * PATCH * PATCH) as usize;
    let (mut pos, mut side, mut uv, mut index) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for _ in 0..n {
        let (x, z) = (r.unit() as f32 * PATCH - PATCH / 2.0, r.unit() as f32 * PATCH - PATCH / 2.0);
        let a = r.range(0.0, std::f64::consts::TAU) as f32;
        let w = width * (0.7 + 0.6 * r.unit() as f32) * 0.5;
        let s = Vec3::new(a.cos() * w, 0.0, a.sin() * w);
        let id = [r.unit() as f32, r.unit() as f32];
        let first = pos.len() as u32;
        for j in 0..joints {
            let up = j as f32 / joints as f32;
            for k in [-1.0, 1.0] {
                pos.push([x, up, z]);
                side.push((s * k).to_array());
                uv.push(id);
            }
        }
        pos.push([x, 1.0, z]);
        side.push([0.0; 3]);
        uv.push(id);
        for j in 0..joints as u32 {
            let i = first + j * 2;
            if j + 1 < joints as u32 {
                index.extend([i, i + 1, i + 2, i + 2, i + 1, i + 3]);
            } else {
                index.extend([i, i + 1, i + 2]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, side)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(index))
}

#[derive(Resource)]
pub struct Lawn {
    pub material: Handle<GrassMaterial>,
    lods: [Handle<Mesh>; 3],
    cells: HashMap<IVec2, (Entity, usize)>,
    parent: Entity,
    at: IVec2,
}

impl Lawn {
    pub fn new(
        parent: Entity,
        q: &Quality,
        f: &Fields,
        p: &Palette,
        noise: Handle<Image>,
        wind: Vec2,
        meshes: &mut Assets<Mesh>,
        grasses: &mut Assets<GrassMaterial>,
    ) -> Self {
        let d = wind.normalize_or(Vec2::X);
        let material = grasses.add(GrassMaterial {
            origin: f.origin,
            size: f.size,
            wind: Vec4::new(d.x, d.y, (wind.length() / 4.0).clamp(0.3, 1.6), q.grass_reach),
            fair: p.fairway.extend(p.stripes()),
            rough: p.rough.extend(p.tall),
            reach: p.reach,
            field_a: f.a.clone(),
            field_b: f.b.clone(),
            height: f.height.clone(),
            noise,
        });
        let lods = [
            // Fewer and broader ones where corners are dear.
            meshes.add(if q.tier == Tier::Lowest {
                patch(q.grass * 1.5, 0.019, 1, 1)
            } else {
                patch(q.grass * 3.4, 0.0085, 2, 1)
            }),
            meshes.add(patch(q.grass, 0.017, 1, 2)),
            meshes.add(patch(q.grass * 0.3, 0.036, 1, 3)),
        ];
        Self { material, lods, cells: default(), parent, at: IVec2::MAX }
    }
}

/// Keeps patches around the camera.
pub fn tend(
    mut commands: Commands,
    lawn: Option<ResMut<Lawn>>,
    map: Option<Res<super::Loaded>>,
    q: Res<Quality>,
    eye: Query<&Transform, With<Eye>>,
) {
    let (Some(mut lawn), Some(map), Ok(eye)) = (lawn, map, eye.single()) else { return };
    let c = Vec2::new(eye.translation.x, eye.translation.z);
    let here = (c / (PATCH * 0.5)).floor().as_ivec2();
    if here == lawn.at {
        return;
    }
    lawn.at = here;
    let mid = (c / PATCH).round().as_ivec2();
    let n = (q.grass_reach / PATCH).ceil() as i32 + 1;
    let mut keep: HashMap<IVec2, usize> = default();
    for i in -n..=n {
        for j in -n..=n {
            let cell = mid + IVec2::new(i, j);
            let p = cell.as_vec2() * PATCH;
            let d = p.distance(c);
            if d > q.grass_reach + PATCH || !has_grass(&map.map, p) {
                continue;
            }
            keep.insert(
                cell,
                if d < 6.5 {
                    0
                } else if d < 15.0 {
                    1
                } else {
                    2
                },
            );
        }
    }
    let gone: Vec<_> = lawn.cells.iter().filter(|(k, v)| keep.get(*k) != Some(&v.1)).map(|(k, v)| (*k, v.0)).collect();
    for (k, e) in gone {
        commands.entity(e).try_despawn();
        lawn.cells.remove(&k);
    }
    for (cell, lod) in keep {
        if lawn.cells.contains_key(&cell) {
            continue;
        }
        let p = cell.as_vec2() * PATCH;
        let y = map.map.height(p.x as f64, p.y as f64) as f32;
        let e = commands
            .spawn((
                Mesh3d(lawn.lods[lod].clone()),
                MeshMaterial3d(lawn.material.clone()),
                Transform::from_xyz(p.x, y, p.y),
                Aabb { center: Vec3::ZERO.into(), half_extents: Vec3::new(2.3, 3.5, 2.3).into() },
                NoAutoAabb,
                NotShadowCaster,
                RenderLayers::layer(MAIN_ONLY),
                ChildOf(lawn.parent),
            ))
            .id();
        lawn.cells.insert(cell, (e, lod));
    }
}

fn has_grass(map: &HoleMap, p: Vec2) -> bool {
    [(0.0, 0.0), (-2.0, -2.0), (2.0, -2.0), (-2.0, 2.0), (2.0, 2.0)].iter().any(|(x, z)| {
        let (x, z) = ((p.x + x) as f64, (p.y + z) as f64);
        if !map.covers(x, z) {
            return false;
        }
        let s = map.spot(x, z);
        s.green > 1.4 && s.bunker > 0.0 && s.shore > 2.0 && s.path > 0.0
    })
}
