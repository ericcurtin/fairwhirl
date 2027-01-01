// SPDX-License-Identifier: Apache-2.0
//! Skin and hair have a material of their own.

use crate::quality::{Quality, Tier};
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
#[data(100, SkinLook, binding_array(102))]
#[bindless(index_table(range(100..101), binding(101)))]
pub struct SkinExt {
    /// Soft edge of shadows, fill, sheen at the outline, light through hair or, below zero, how much strong light is held back.
    pub look: Vec4,
}

#[derive(ShaderType, Clone, Default)]
pub struct SkinLook {
    look: Vec4,
}

impl From<&SkinExt> for SkinLook {
    fn from(s: &SkinExt) -> Self {
        Self { look: s.look }
    }
}

impl MaterialExtension for SkinExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://fairwhirl/shaders/skin.wesl".into()
    }
}

const SKIN: Vec4 = Vec4::new(0.75, 0.30, 0.09, 0.0);
/// Skin with a picture of its own for the shine: satin, deep in the shade, without the red edge.
const SATIN: Vec4 = Vec4::new(0.24, 0.14, 0.03, -1.20);
/// The same for fair skin: it holds back less and stays light in the shade.
const FAIR: Vec4 = Vec4::new(0.62, 0.34, 0.05, -0.30);
const HAIR: Vec4 = Vec4::new(0.35, 0.22, 0.08, 0.6);
/// Loose long hair, marked as one-sided in its file: seen from both sides, but never turned away from the light, so that no dark slits open between its locks.
const LOOSE: Vec4 = Vec4::new(0.35, 0.22, 0.08, 0.7);
const EYES: Vec4 = Vec4::new(0.0, 0.16, 0.0, 0.0);
/// Teeth, brows and lashes only get some fill.
const FACE: Vec4 = Vec4::new(0.0, 0.10, 0.0, 0.0);

/// Spectators, clothes and all: against the sun they are no darker than the golfer beside them.
const PERSON: Vec4 = Vec4::new(0.30, 0.24, 0.05, 0.0);

/// The same on simple graphics cards, where every pixel counts: what they wear shines a little by itself.
/// Candela per square metre, a share of the sun.
const GLOW: LinearRgba = LinearRgba { red: 940.0, green: 880.0, blue: 850.0, alpha: 1.0 };

/// Swaps the plain materials of new people, once for each picture.
pub fn dress(
    mut commands: Commands,
    new: Query<(Entity, &MeshMaterial3d<StandardMaterial>, &GltfMaterialName), Added<GltfMaterialName>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
    mut skins: ResMut<Assets<SkinMaterial>>,
    q: Res<Quality>,
    mut done: Local<HashMap<AssetId<StandardMaterial>, AssetId<SkinMaterial>>>,
) {
    for (e, m, name) in &new {
        let look = match name.0.as_str() {
            "skin" => SKIN,
            "hair" | "hairline" | "moustache" => HAIR,
            "eyes" => EYES,
            "brows" | "lashes" | "mouth" => FACE,
            "person" if q.tier > Tier::Low => PERSON,
            "person" => {
                if plain.get(&m.0).is_some_and(|b| b.emissive == LinearRgba::BLACK)
                    && let Some(mut b) = plain.get_mut(&m.0)
                {
                    (b.emissive, b.emissive_exposure_weight) = (GLOW, 1.0);
                    b.emissive_texture = b.base_color_texture.clone();
                }
                continue;
            }
            _ => continue,
        };
        let Some(base) = plain.get(&m.0) else { continue };
        let known = done.get(&m.0.id()).and_then(|s| skins.get_strong_handle(*s));
        let satin = look == SKIN && base.metallic_roughness_texture.is_some();
        let look = match satin {
            true if base.metallic == 0.0 => FAIR,
            true => SATIN,
            false if look == HAIR && !base.double_sided => LOOSE,
            false => look,
        };
        let skin = known.unwrap_or_else(|| {
            let mut base = base.clone();
            if look == PERSON {
                (base.emissive, base.emissive_texture) = (LinearRgba::BLACK, None);
            }
            if satin {
                base.reflectance = 0.35;
            } else if look == SKIN {
                base.perceptual_roughness = base.perceptual_roughness.max(0.55);
                // Little shine at flat angles, so that the sky does not turn cheeks grey.
                base.reflectance = 0.2;
            } else if look == HAIR || look == LOOSE {
                base.reflectance = 0.28;
                base.cull_mode = None;
                if name.0 == "hairline" {
                    base.alpha_mode = AlphaMode::Blend;
                }
            } else if look == EYES {
                // The light in the eye is painted, a second one would veil the pupil.
                base.reflectance = 0.12;
            } else if look == FACE && name.0 != "mouth" {
                base.alpha_mode = AlphaMode::Blend;
            }
            skins.add(SkinMaterial { base, extension: SkinExt { look } })
        });
        done.insert(m.0.id(), skin.id());
        commands.entity(e).try_remove::<MeshMaterial3d<StandardMaterial>>().try_insert(MeshMaterial3d(skin));
    }
}
