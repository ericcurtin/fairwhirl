// SPDX-License-Identifier: Apache-2.0
//! Trees far away: one mesh of cards that turn to the camera, with pictures
//! of every tree from two sides. Close trees are real models.

use super::{cards_dry, cards_n1, cards_n1b, cards_n2, cards_west, plants::unseen_early};
use bevy::{
    asset::RenderAssetUsages,
    camera::{primitives::Aabb, visibility::NoAutoAabb},
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::*,
    shader::ShaderRef,
};
use std::collections::BTreeMap;

pub type WoodsMaterial = ExtendedMaterial<StandardMaterial, WoodsExt>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct WoodsExt {
    /// Normals of the pictures, facing the camera.
    #[texture(101)]
    pub normals: Handle<Image>,
}

const SHADER: &str = "embedded://fairwhirl/shaders/woods.wesl";

impl MaterialExtension for WoodsExt {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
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
    fn enable_shadows() -> bool {
        false
    }
}

/// Plants in `plants/impostors.png` in the order `tools/nature/impostors.py`
/// drew them, two pictures each, eight in a row. Width and height in metres.
const CARDS: [(&str, f32, f32); 30] = [
    ("pine_a", 13.25, 11.72),
    ("pine_b", 15.39, 14.29),
    ("pine_c", 11.76, 9.20),
    ("cypress_a", 3.79, 11.79),
    ("cypress_b", 3.99, 14.46),
    ("cypress_c", 3.68, 8.41),
    ("olive_a", 7.77, 6.33),
    ("olive_b", 9.68, 7.26),
    ("olive_c", 6.53, 5.51),
    ("oak_a", 12.37, 10.96),
    ("oak_b", 14.54, 12.76),
    ("oak_c", 10.38, 8.16),
    ("citrus_a", 4.88, 3.97),
    ("citrus_b", 4.20, 3.68),
    ("jacaranda_a", 11.91, 9.62),
    ("jacaranda_b", 15.44, 11.29),
    ("jacaranda_c", 11.25, 8.14),
    ("oleander_a", 5.17, 3.90),
    ("oleander_b", 4.23, 3.36),
    ("blossom_a", 7.57, 5.85),
    ("blossom_b", 6.72, 5.32),
    ("blossom_c", 8.90, 6.94),
    ("datepalm_a", 7.88, 11.77),
    ("datepalm_b", 9.20, 14.28),
    ("datepalm_c", 7.64, 9.23),
    ("fanpalm_a", 4.55, 9.52),
    ("bougainvillea_a", 5.01, 2.46),
    ("bougainvillea_b", 7.42, 1.94),
    ("bush_a", 3.92, 1.86),
    ("bush_b", 5.07, 1.73),
];

/// Picture files, each with its list of plants.
const SHEETS: [(&str, &[(&str, f32, f32)]); 6] = [
    ("impostors", &CARDS),
    ("impostors_n1", &cards_n1::CARDS),
    ("impostors_n2", &cards_n2::CARDS),
    ("impostors_west", &cards_west::CARDS),
    ("impostors_n1b", &cards_n1b::CARDS),
    ("impostors_dry", &cards_dry::CARDS),
];

/// A picture and the size of what it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    sheet: usize,
    cell: usize,
    wide: f32,
    tall: f32,
}

/// The picture file with the cards of a plant.
pub fn sheet(name: &str) -> Option<&'static str> {
    card(name).map(|c| SHEETS[c.sheet].0)
}

pub fn card(name: &str) -> Option<Card> {
    SHEETS.iter().enumerate().find_map(|(sheet, (_, list))| {
        let i = list.iter().position(|c| c.0 == name)?;
        Some(Card { sheet, cell: i * 2, wide: list[i].1, tall: list[i].2 })
    })
}

/// Cards of a whole hole, one mesh for each picture file. On phones one for each square of land too,
/// so that those out of view are left out and near ones are drawn before those that they hide.
#[derive(Default)]
pub struct Woods(BTreeMap<usize, Vec<Tree>>);

/// A card and where it stands.
#[derive(Clone, Copy)]
struct Tree {
    card: Card,
    at: Vec3,
    size: f32,
    turn: f32,
    begins: f32,
    light: f32,
}

/// Sides of the largest and the smallest square in metres.
const SQUARES: (f32, f32) = (512.0, 256.0);
/// Trees that are worth a draw of their own. Squares with more are cut in four.
const MANY: usize = 1000;
/// Trees that are not: what a draw costs is more than what is saved when they are out of view.
const FEW: usize = 120;

/// Squares of land with enough trees each, and wider ones for the lonely trees between them.
fn groups(trees: Vec<Tree>) -> Vec<Vec<Tree>> {
    let mut out = Vec::new();
    squares(trees, SQUARES.0, &mut out);
    let (few, mut out): (Vec<_>, Vec<_>) = out.into_iter().partition(|s| s.len() < FEW);
    let mut wide = BTreeMap::<[i32; 2], Vec<Tree>>::new();
    for t in few.into_iter().flatten() {
        wide.entry((t.at.xz() / (SQUARES.0 * 4.0)).floor().as_ivec2().to_array()).or_default().push(t);
    }
    out.extend(wide.into_values());
    out
}

fn squares(trees: Vec<Tree>, side: f32, out: &mut Vec<Vec<Tree>>) {
    let mut parts = BTreeMap::<[i32; 2], Vec<Tree>>::new();
    for t in trees {
        parts.entry((t.at.xz() / side).floor().as_ivec2().to_array()).or_default().push(t);
    }
    for p in parts.into_values() {
        if p.len() > MANY && side > SQUARES.1 {
            squares(p, side * 0.5, out);
        } else {
            out.push(p);
        }
    }
}

/// Materials of the picture files that the course needs.
pub type Papers = [Option<Handle<WoodsMaterial>>; SHEETS.len()];

pub fn papers(server: &AssetServer, materials: &mut Assets<WoodsMaterial>, used: impl Iterator<Item = Card>) -> Papers {
    let mut out = Papers::default();
    for c in used {
        out[c.sheet].get_or_insert_with(|| materials.add(material(server, SHEETS[c.sheet].0)));
    }
    out
}

impl Woods {
    pub fn add(&mut self, c: Card, at: Vec3, size: f32, turn: f32, begins: f32, light: f32) {
        self.0.entry(c.sheet).or_default().push(Tree { card: c, at, size, turn, begins, light });
    }

    /// What becomes one mesh each.
    pub fn sheets(self) -> impl Iterator<Item = Wood> {
        self.0.into_iter().flat_map(|(file, trees)| {
            let parts = if crate::bundle::lean() { groups(trees) } else { vec![trees] };
            parts.into_iter().map(move |trees| Wood { file, trees })
        })
    }
}

/// Trees of one picture file that stand together.
pub struct Wood {
    file: usize,
    trees: Vec<Tree>,
}

impl Wood {
    pub fn spawn(
        self,
        commands: &mut Commands,
        parent: Entity,
        papers: &Papers,
        meshes: &Assets<Mesh>,
        later: &mut super::Later,
    ) {
        let Some(m) = &papers[self.file] else { return };
        let mut sheet = Sheet::default();
        for t in self.trees {
            sheet.add(t.card, t.at, t.size, t.turn, t.begins, t.light);
        }
        sheet.spawn(commands, parent, m, |m| later.add(meshes, m));
    }
}

#[derive(Default)]
struct Sheet {
    pos: Vec<[f32; 3]>,
    /// Turn of the tree, distance where its card begins, brightness.
    extra: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    /// Offset of the corner in metres, to the right and up.
    corner: Vec<[f32; 2]>,
    index: Vec<u32>,
    /// What the cards can cover, however they turn.
    room: Option<(Vec3, Vec3)>,
}

impl Sheet {
    fn add(&mut self, c: Card, at: Vec3, size: f32, turn: f32, begins: f32, light: f32) {
        let first = self.pos.len() as u32;
        let (u, v) = ((c.cell % 8) as f32 / 8.0, (c.cell / 8) as f32 / 8.0);
        for (x, y) in [(0.0f32, 0.0f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            self.pos.push(at.to_array());
            self.extra.push([turn, begins, light]);
            let inset = |k: f32| (0.006 + k * 0.988) / 8.0;
            self.uv.push([u + inset(x), v + inset(1.0 - y)]);
            self.corner.push([(x - 0.5) * c.wide * size, y * c.tall * size]);
        }
        self.index.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        let side = Vec3::new(0.5, 0.0, 0.5) * c.wide * size;
        let (low, high) = self.room.unwrap_or((at, at));
        self.room = Some((low.min(at - side), high.max(at + side + Vec3::Y * c.tall * size)));
    }

    fn spawn(
        self,
        commands: &mut Commands,
        parent: Entity,
        material: &Handle<WoodsMaterial>,
        mut add: impl FnMut(Mesh) -> Handle<Mesh>,
    ) {
        let Some((low, high)) = self.room else { return };
        let room = Aabb::from_min_max(low, high);
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.extra)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.corner)
            .with_inserted_indices(Indices::U32(self.index));
        commands.spawn((
            Mesh3d(add(mesh)),
            MeshMaterial3d(material.clone()),
            crate::order::Order::Wood(room.center.into()),
            room,
            NoAutoAabb,
            NotShadowCaster,
            super::water::mirrored(),
            ChildOf(parent),
        ));
    }
}

fn material(server: &AssetServer, file: &str) -> WoodsMaterial {
    let linear = |s: &mut bevy::image::ImageLoaderSettings| s.is_srgb = false;
    ExtendedMaterial {
        base: StandardMaterial {
            base_color_texture: Some(server.load(format!("plants/{file}.png"))),
            alpha_mode: AlphaMode::Mask(0.42),
            cull_mode: None,
            perceptual_roughness: 0.75,
            ..default()
        },
        extension: WoodsExt { normals: server.load_builder().with_settings(linear).load(format!("plants/{file}_n.png")) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_and_cards_glow_alike() {
        let glow = |s: &'static str| s.split_once("fn glow(").unwrap().1.split_once("\n}").unwrap().0;
        assert_eq!(glow(include_str!("../shaders/foliage.wesl")), glow(include_str!("../shaders/woods.wesl")));
    }

    #[test]
    fn few_trees_share_a_square() {
        let card = card("oak_a").unwrap();
        let tree = |x: f32| Tree { card, at: Vec3::new(x, 0.0, 9.0), size: 1.0, turn: 0.0, begins: 0.0, light: 1.0 };
        let thick = (0..MANY + 80).map(|i| tree(i as f32 * 0.25));
        let thin = (0..30).map(|i| tree(600.0 + i as f32 * 10.0));
        let far = [900.0, 1000.0].map(tree);
        let out = groups(thick.chain(thin).chain(far).collect());
        assert_eq!(out.iter().map(Vec::len).sum::<usize>(), MANY + 112);
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn every_tree_has_its_own_pictures() {
        assert_eq!(card("pine_a").unwrap().cell, 0);
        assert_eq!(card("bush_b").unwrap().cell, 58);
        assert_eq!(card("reeds_a"), None);
        // Without one a tree is a model as far as one can see: 287 alders cost a phone 265 thousand corners.
        for n in [
            "alder_a",
            "beech_a",
            "thorn_a",
            "scotspine_a",
            "windcypress_a",
            "coastpine_a",
            "aspen_a",
            "maplered_a",
            "mesquite_a",
            "greypine_a",
            "eucalyptus_a",
            "cabbagepalm_a",
        ] {
            assert!(card(n).is_some(), "{n}");
        }
        let mut w = Sheet::default();
        w.add(card("oak_a").unwrap(), Vec3::X, 1.0, 0.0, 100.0, 1.0);
        assert_eq!((w.pos.len(), w.index.len()), (4, 6));
        assert!(w.uv.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
    }
}
