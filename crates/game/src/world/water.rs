// SPDX-License-Identifier: Apache-2.0
use super::{land::Fields, look::Palette, sky::Weather};
use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::*,
    shader::ShaderRef,
};
use fairwhirl_content::{HoleMap, shape::outline};
use glam::DVec2;

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct WaterLook {
    pub origin: Vec2,
    pub size: Vec2,
    pub far_origin: Vec2,
    pub far_size: Vec2,
    pub haze: Vec4,
    pub sun: Vec4,
    pub sun_colour: Vec4,
    pub look: Vec4,
    pub shallow: Vec4,
    pub deep: Vec4,
    /// Corner of the picture of the white water, 1 / its size, 1 where there is any.
    pub surf: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct WaterMaterial {
    #[uniform(0)]
    pub look: WaterLook,
    #[texture(1, sample_type = "float", filterable = false)]
    pub near: Handle<Image>,
    #[texture(2, sample_type = "float", filterable = false)]
    pub far: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    pub waves: Handle<Image>,
    #[texture(5)]
    pub foam: Handle<Image>,
    #[texture(6)]
    #[sampler(7)]
    pub pano: Handle<Image>,
    #[texture(8)]
    pub mirror: Handle<Image>,
    #[texture(9)]
    pub surf: Handle<Image>,
}

impl Material for WaterMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://fairwhirl/shaders/water.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// Water is hidden from the mirror camera with this layer.
pub const MAIN_ONLY: usize = 1;
/// All that the mirror camera sees: the land and what stands on it, without people.
pub const MIRRORED: usize = 2;

/// Layers of a thing that shows in the water too.
pub fn mirrored() -> bevy::camera::visibility::RenderLayers {
    bevy::camera::visibility::RenderLayers::from_layers(&[0, MIRRORED])
}

/// Flat rectangles: corner and size.
fn sheet(cells: impl Iterator<Item = (Vec2, Vec2)>) -> Mesh {
    let (mut pos, mut index) = (Vec::new(), Vec::new());
    for (at, size) in cells {
        let i = pos.len() as u32;
        let (Vec2 { x, y: z }, to) = (at, at + size);
        pos.extend([[x, 0.0, z], [to.x, 0.0, z], [x, 0.0, to.y], [to.x, 0.0, to.y]]);
        index.extend([i, i + 2, i + 1, i + 1, i + 2, i + 3]);
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
        .with_inserted_indices(Indices::U32(index))
}

/// The squares for which `wet` says yes as few rectangles: first and last square of each.
fn joined(n: IVec2, wet: impl Fn(IVec2) -> bool) -> Vec<(IVec2, IVec2)> {
    let mut done = Vec::new();
    // Those that reach the row before.
    let mut open: Vec<(IVec2, IVec2)> = Vec::new();
    for y in 0..n.y {
        let mut row = Vec::new();
        let mut x = 0;
        while x < n.x {
            let from = x;
            while x < n.x && wet(IVec2::new(x, y)) {
                x += 1;
            }
            if x > from {
                let above = open.iter().position(|o| (o.0.x, o.1.x) == (from, x - 1));
                row.push((above.map_or(IVec2::new(from, y), |i| open.swap_remove(i).0), IVec2::new(x - 1, y)));
            }
            x += 1;
        }
        done.append(&mut open);
        open = row;
    }
    done.append(&mut open);
    done
}

#[derive(Component)]
pub struct Sea;

pub fn spawn(
    commands: &mut Commands,
    parent: Entity,
    map: &HoleMap,
    f: &Fields,
    w: &Weather,
    palette: &Palette,
    mirror: Option<Handle<Image>>,
    server: &AssetServer,
    meshes: &mut Assets<Mesh>,
    waters: &mut Assets<WaterMaterial>,
) {
    let [r, g, b] = w.mood.haze;
    let [sr, sg, sb] = w.mood.sun_colour;
    let make = |pond: bool| {
        let (shallow, deep) = if pond { palette.pond } else { palette.sea };
        WaterMaterial {
            look: WaterLook {
                origin: f.origin,
                size: f.size,
                far_origin: f.far_origin,
                far_size: f.far_size,
                haze: Vec4::new(r, g, b, 1.0),
                sun: w.to_sun().extend(w.mood.sky),
                sun_colour: Vec4::new(sr, sg, sb, 1.0),
                look: Vec4::new(w.turn, w.mood.haze_reach, pond as u32 as f32, (mirror.is_some() && !pond) as u32 as f32),
                shallow: shallow.extend(if pond { 1.0 } else { palette.murk }),
                deep: deep.extend(1.0),
                surf: f.far_origin.extend(1.0 / f.far_size.x.max(1.0)).extend((f.surf.is_some() && !pond) as u32 as f32),
            },
            near: f.height.clone(),
            far: f.far.clone(),
            waves: server.load("ground/waves_n.png"),
            foam: server.load("ground/foam.png"),
            pano: server.load(format!("sky/{}_low.jpg", w.mood.file)),
            mirror: mirror.clone().unwrap_or_else(|| server.load("ground/foam.png")),
            surf: f.surf.clone().unwrap_or_else(|| server.load("ground/foam.png")),
        }
    };
    let still = (NotShadowCaster, NotShadowReceiver, bevy::camera::visibility::RenderLayers::layer(MAIN_ONLY));
    if map.land.has_sea() {
        let mid = map.land.axis().at(map.length() * 0.5).as_vec2();
        commands.spawn((
            Sea,
            Mesh3d(meshes.add(sheet([(Vec2::splat(-9000.0), Vec2::splat(18000.0))].into_iter()))),
            MeshMaterial3d(waters.add(make(false))),
            Transform::from_xyz(mid.x, 0.0, mid.y),
            still.clone(),
            ChildOf(parent),
        ));
    }
    for (edge, level) in map.land.ponds() {
        let (lo, hi) = edge.iter().fold((DVec2::MAX, DVec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
        let n = ((hi - lo) / 2.0).ceil().as_ivec2() + 4;
        let at = |c: IVec2| c.as_dvec2() * 2.0 + lo - 4.0;
        // They lie a little over each other, so that no dot between them stays free.
        let cells = joined(n, |c| outline(edge, at(c) + 1.0) < 4.5);
        let cells = cells.into_iter().map(|(a, b)| (at(a).as_vec2(), (b - a + 1).as_vec2() * 2.0 + 0.01));
        commands.spawn((
            Mesh3d(meshes.add(sheet(cells))),
            MeshMaterial3d(waters.add(make(true))),
            Transform::from_xyz(0.0, *level as f32, 0.0),
            still.clone(),
            ChildOf(parent),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wet_square_is_covered_once() {
        // A lake with an island and a long arm.
        let wet = |c: IVec2| {
            let far = (c - 20).as_vec2().length();
            (4.0..16.0).contains(&far) || (c.y == 20 && c.x > 20) || (30..34).contains(&c.y) && c.x > 10
        };
        let n = IVec2::new(60, 45);
        let all = joined(n, wet);
        for y in 0..n.y {
            for x in 0..n.x {
                let c = IVec2::new(x, y);
                let over = all.iter().filter(|(a, b)| c.cmpge(*a).all() && c.cmple(*b).all()).count();
                assert_eq!(over, wet(c) as usize, "{c}");
            }
        }
        assert!(all.len() < 60, "{}", all.len());
    }
}
