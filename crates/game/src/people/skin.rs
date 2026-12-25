// SPDX-License-Identifier: Apache-2.0
//! Skin and hair have a material of their own.

use bevy::{
    gltf::GltfMaterialName,
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::*,
    shader::ShaderRef,
};

pub type SkinMaterial = ExtendedMaterial<StandardMaterial, SkinExt>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct SkinExt {
    /// Soft edge of shadows, fill, sheen at the outline, light through hair.
    #[uniform(100)]
    pub look: Vec4,
}

impl MaterialExtension for SkinExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://fairwhirl/shaders/skin.wesl".into()
    }
}

const SKIN: Vec4 = Vec4::new(1.1, 0.16, 0.16, 0.0);
const HAIR: Vec4 = Vec4::new(0.35, 0.14, 0.10, 0.7);
/// Teeth, brows and lashes only get some fill.
const FACE: Vec4 = Vec4::new(0.0, 0.14, 0.0, 0.0);

/// Swaps the plain materials of new people, once for each picture.
pub fn dress(
    mut commands: Commands,
    new: Query<(Entity, &MeshMaterial3d<StandardMaterial>, &GltfMaterialName), Added<GltfMaterialName>>,
    plain: Res<Assets<StandardMaterial>>,
    mut skins: ResMut<Assets<SkinMaterial>>,
    mut done: Local<HashMap<AssetId<StandardMaterial>, Handle<SkinMaterial>>>,
) {
    for (e, m, name) in &new {
        let look = match name.0.as_str() {
            "skin" => SKIN,
            "hair" => HAIR,
            "brows" | "lashes" | "mouth" => FACE,
            _ => continue,
        };
        let Some(base) = plain.get(&m.0) else { continue };
        let skin = done.entry(m.0.id()).or_insert_with(|| {
            let mut base = base.clone();
            if look == SKIN {
                base.perceptual_roughness = base.perceptual_roughness.max(0.52);
            }
            skins.add(SkinMaterial { base, extension: SkinExt { look } })
        });
        commands.entity(e).try_remove::<MeshMaterial3d<StandardMaterial>>().try_insert(MeshMaterial3d(skin.clone()));
    }
}
