// SPDX-License-Identifier: Apache-2.0
use super::woods::{Card, Papers, Woods, card};
use super::{
    kit::{FoliageMaterial, Kit, Parts, engine_material},
    water::{MAIN_ONLY, mirrored},
};
use crate::quality::Quality;
use bevy::{
    camera::visibility::{RenderLayers, VisibilityRange},
    gltf::GltfMaterial,
    light::NotShadowCaster,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::*,
    shader::{ShaderDefVal, ShaderRef},
};
use fairwhirl_content::{HoleMap, Kind, terrain::Plant};
use fairwhirl_core::Ground;
use std::ops::Range;

/// Where the card can choose the material by itself, all plants are drawn in one go.
#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
#[data(100, FoliageLook, binding_array(102))]
#[bindless(index_table(range(100..101), binding(101)))]
pub struct FoliageExt {
    /// Wind x, z, strength, 1 for leaves.
    pub wind: Vec4,
    /// Colour scale, then how much it varies.
    pub tint: Vec4,
}

#[derive(ShaderType, Clone, Default)]
pub struct FoliageLook {
    wind: Vec4,
    tint: Vec4,
}

impl From<&FoliageExt> for FoliageLook {
    fn from(f: &FoliageExt) -> Self {
        Self { wind: f.wind, tint: f.tint }
    }
}

const FOLIAGE: &str = "embedded://fairwhirl/shaders/foliage.wesl";

impl MaterialExtension for FoliageExt {
    fn vertex_shader() -> ShaderRef {
        FOLIAGE.into()
    }
    fn fragment_shader() -> ShaderRef {
        FOLIAGE.into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        FOLIAGE.into()
    }
    /// Trees on the way to their simpler model stood as holes in the picture when their depth came first.
    fn enable_prepass() -> bool {
        false
    }
    fn specialize(
        _: &MaterialExtensionPipeline,
        d: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        unseen_early(d);
        Ok(())
    }
}

/// What is not drawn in the early pass must not read it: against the sky it held no normal at
/// all, and trees were black there.
pub fn unseen_early(d: &mut RenderPipelineDescriptor) {
    let early = ["LOAD_PREPASS_NORMALS", "SCREEN_SPACE_AMBIENT_OCCLUSION"];
    if let Some(f) = &mut d.fragment {
        f.shader_defs.retain(|def| !matches!(def, ShaderDefVal::Bool(name, _) if early.contains(&&**name)));
    }
}

/// From where to where a model is shown. Without fades on simple graphics cards: the engine has
/// room for few of them there, and draws nothing past the last.
fn seen(model: (bool, bool, usize), swap: f32, end: Range<f32>, bare: bool) -> VisibilityRange {
    let (start_margin, end_margin) = match model {
        (false, true, 0) => (0.0..0.0, swap..swap * 1.15),
        (false, true, _) => (swap..swap * 1.15, end),
        _ => (0.0..0.0, end),
    };
    if bare {
        return VisibilityRange::abrupt(start_margin.start, end_margin.start);
    }
    VisibilityRange { start_margin, end_margin, use_aabb: false }
}

/// Drawable parts of one variant: near, middle and far.
#[derive(Clone, Default)]
struct Model {
    lods: [Vec<(Handle<Mesh>, Handle<FoliageMaterial>, Transform)>; 2],
    /// Metres tall in the file.
    height: f32,
    card: Option<Card>,
}

#[derive(Resource, Default)]
pub struct Nursery {
    models: HashMap<Kind, Vec<Model>>,
    pub materials: Vec<Handle<FoliageMaterial>>,
    pub papers: Papers,
}

impl Nursery {
    /// Takes up the models of a kind of plant.
    pub fn learn(&mut self, kind: Kind, kit: &Kit, parts: &Parts, foliage: &mut Assets<FoliageMaterial>) {
        let fans = if kind == Kind::Palm { kit.named("plants/fanpalm") } else { vec![] };
        for name in kit.named(&format!("plants/{}", kind.file())).into_iter().chain(fans) {
            let mut model = Model { card: card(name.trim_start_matches("plants/")), ..default() };
            let mut done: HashMap<AssetId<GltfMaterial>, Handle<FoliageMaterial>> = default();
            for p in parts.of(kit, &name) {
                let Some(mh) = &p.material else { continue };
                let Some(src) = parts.gmats.get(mh) else { continue };
                let mat = done.entry(mh.id()).or_insert_with(|| {
                    let mut base = engine_material(src);
                    let leaf = !matches!(base.alpha_mode, AlphaMode::Opaque) || base.double_sided || !kind.is_tree();
                    if leaf {
                        base.alpha_mode = AlphaMode::Mask(0.42);
                        base.double_sided = false;
                        base.cull_mode = None;
                        base.perceptual_roughness = base.perceptual_roughness.max(0.62);
                    }
                    base.metallic = 0.0;
                    let tint = Vec4::new(1.0, 1.0, 1.0, if leaf { 0.22 } else { 0.1 });
                    let h = foliage.add(ExtendedMaterial {
                        base,
                        extension: FoliageExt { wind: Vec4::new(1.0, 0.0, 0.6, leaf as u32 as f32), tint },
                    });
                    self.materials.push(h.clone());
                    h
                });
                if let Some(m) = parts.meshes.get(&p.mesh)
                    && let Some(pos) = m.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3())
                {
                    let top = pos.iter().map(|v| p.place.transform_point3(Vec3::from_array(*v)).y).fold(0.0, f32::max);
                    model.height = model.height.max(top);
                }
                let lod = p.path.contains("lod1") as usize;
                model.lods[lod].push((p.mesh.clone(), mat.clone(), Transform::from_matrix(p.place)));
            }
            if model.lods[0].is_empty() && model.lods[1].is_empty() {
                continue;
            }
            if model.height <= 0.0 {
                model.height = kind.build().height as f32;
            }
            // A young one as high as a grown tree would lie on the ground with leaves as large as a car.
            if kind.is_tree() && model.height < kind.build().height as f32 * 0.4 {
                continue;
            }
            self.models.entry(kind).or_default().push(model);
        }
    }

    pub fn cards(&self) -> impl Iterator<Item = Card> + '_ {
        self.models.values().flatten().filter_map(|m| m.card)
    }

    /// For the next `most` materials after `from`: each one goes to the graphics card again. False after the last.
    pub fn set_wind(&self, wind: Vec2, foliage: &mut Assets<FoliageMaterial>, from: usize, most: usize) -> bool {
        let d = wind.normalize_or(Vec2::X);
        let s = (wind.length() / 4.0).clamp(0.35, 1.8);
        for h in self.materials.iter().skip(from).take(most) {
            let new = foliage
                .get(h)
                .map(|m| Vec4::new(d.x, d.y, s, m.extension.wind.w))
                .filter(|n| foliage.get(h).is_some_and(|m| m.extension.wind != *n));
            if let Some((n, mut m)) = new.zip(foliage.get_mut(h)) {
                m.extension.wind = n;
            }
        }
        from + most < self.materials.len()
    }

    pub fn plant(
        &self,
        commands: &mut Commands,
        parent: Entity,
        (map, list): (&HoleMap, &[Plant]),
        q: &Quality,
        near: bool,
        woods: &mut Woods,
    ) {
        let lean = crate::bundle::lean();
        for p in list {
            let Some(models) = self.models.get(&p.kind) else { continue };
            let m = &models[p.variant as usize % models.len()];
            let b = p.kind.build();
            // On a phone they would be two dots high, and a desert has thousands of them.
            if lean && b.height * p.scale < 2.0 && p.off > 150.0 {
                continue;
            }
            let size = (b.height * p.scale) as f32 / m.height;
            let turn = Quat::from_rotation_y(p.turn as f32);
            let place = Transform {
                translation: p.pos.as_vec3() - Vec3::Y * 0.05,
                rotation: if p.kind.is_mat() {
                    Quat::from_rotation_arc(Vec3::Y, map.normal(p.pos.x, p.pos.z).as_vec3().normalize()) * turn
                } else {
                    turn
                },
                scale: Vec3::splat(size),
            };
            let swap = if p.kind.is_tree() { 48.0 } else { 26.0 } * q.trees * (b.height as f32 / 8.0).clamp(0.7, 1.4);
            // Where the picture takes over. Trees differ, so that they do not all change at once.
            let jitter = 0.9 + 0.2 * (p.pos.x * 0.713 + p.pos.z * 0.391).rem_euclid(1.0) as f32;
            let paper = m
                .card
                .filter(|_| b.height > 2.0 || !near)
                .map(|c| (c, q.models * (b.height as f32 / 8.0).clamp(0.6, 1.3) * jitter));
            if let Some((c, from)) = paper {
                let light = 1.16 + 0.18 * (p.turn as f32 * 7.0).fract();
                woods.add(c, place.translation, size, p.turn as f32, from, light);
                // Too far away ever to be seen as a model.
                if !near && p.off > from as f64 + 30.0 {
                    continue;
                }
            }
            let end = if let Some((_, from)) = paper {
                from
            } else if p.kind.is_tree() {
                9000.0
            } else {
                190.0 * q.trees * (b.height as f32).max(1.0)
            };
            let tail = if paper.is_some() { end } else { end * 1.1 };
            let single = m.lods[1].is_empty() || m.lods[0].is_empty();
            for (i, parts) in m.lods.iter().enumerate() {
                if parts.is_empty() || (!near && i == 0 && !single) {
                    continue;
                }
                let range = seen((single, near, i), swap, end..tail, crate::card::bare());
                for (mesh, mat, t) in parts {
                    let mut e = commands.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(mat.clone()),
                        place * *t,
                        range.clone(),
                        ChildOf(parent),
                    ));
                    if !near {
                        e.insert(NotShadowCaster);
                    }
                    if p.kind.is_tree() {
                        e.insert(mirrored());
                    } else {
                        e.insert(RenderLayers::layer(MAIN_ONLY));
                        if b.height < 1.0 {
                            e.insert(NotShadowCaster);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_graphics_cards_get_no_fades() {
        for model in [(true, true, 0), (false, true, 0), (false, true, 1), (false, false, 1)] {
            let (rich, bare) = (seen(model, 40.0, 90.0..99.0, false), seen(model, 40.0, 90.0..99.0, true));
            assert!(!rich.is_abrupt() && bare.is_abrupt());
            assert_eq!((rich.start_margin.start, rich.end_margin.start), (bare.start_margin.start, bare.end_margin.end));
        }
    }

    #[test]
    fn every_plant_of_the_courses_has_a_model() {
        let list = include_str!("../../../../assets.toml");
        let used: std::collections::HashSet<Kind> = fairwhirl_content::courses()
            .iter()
            .flat_map(|c| c.holes.iter())
            .flat_map(|h| {
                let rows = h.rows.iter().map(|r| r.kind);
                let woods = h.woods.iter().flat_map(|w| w.mix.iter().copied());
                rows.chain(woods).chain(h.scenery.iter().map(|s| s.0)).collect::<Vec<_>>()
            })
            .collect();
        for k in used {
            assert!(list.contains(&format!("path = \"plants/{}_a.glb\"", k.file())), "{k:?}");
        }
    }
}
