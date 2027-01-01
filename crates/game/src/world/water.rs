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

/// Rectangles: corner, size and the heights of their corners.
fn sheet(cells: impl IntoIterator<Item = (Vec2, Vec2, [f32; 4])>) -> Mesh {
    let (mut pos, mut index) = (Vec::new(), Vec::new());
    for (at, size, [a, b, c, d]) in cells {
        let i = pos.len() as u32;
        let (Vec2 { x, y: z }, to) = (at, at + size);
        pos.extend([[x, a, z], [to.x, b, z], [x, c, to.y], [to.x, d, to.y]]);
        index.extend([i, i + 2, i + 1, i + 1, i + 2, i + 3]);
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
        .with_inserted_indices(Indices::U32(index))
}

/// The squares for which `wet` says yes as few rectangles: first and last square of each.
fn joined(n: IVec2, mut wet: impl FnMut(IVec2) -> bool) -> Vec<(IVec2, IVec2)> {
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
    let ponds = map.land.ponds();
    let all = || ponds.iter().flat_map(|(edge, _)| edge);
    // Squares of 2 m, the same for every pond.
    let low = (all().fold(DVec2::MAX, |l, p| l.min(*p)) / 2.0).floor() * 2.0 - 4.0;
    let n = if ponds.is_empty() {
        IVec2::ZERO
    } else {
        ((all().fold(DVec2::MIN, |h, p| h.max(*p)) - low) / 2.0).ceil().as_ivec2() + 3
    };
    let at = |c: IVec2| c.as_dvec2() * 2.0 + low;
    let nearest = nearest(ponds, low, n);
    let mut inland = vec![false; (n.x * n.y) as usize];
    // All ponds are one thing to draw: a creek can be dozens of them.
    let mut pools = Vec::new();
    for (i, (edge, level)) in ponds.iter().enumerate() {
        // Below the sea there is only sea.
        let level = if map.land.has_sea() { level.max(0.0) } else { *level };
        let (first, size) = squares(edge, low);
        // They lie a little over each other, so that no dot between them stays free.
        let cells = joined(size, |c| {
            let cell = first + c;
            let c = cell.dot(IVec2::new(1, n.x)) as usize;
            let (off, owner) = nearest[c];
            if owner != i {
                return false;
            }
            if off > -1.42 && map.land.bank(level) < 2.0 {
                let ends = SQUARE.map(|k| {
                    let p = at(cell + k);
                    dip(outline(edge, p), level - map.spot(p.x, p.y).height as f64)
                });
                if ends.iter().any(|(y, _)| *y < 0.0) {
                    if ends.iter().any(|(_, seen)| *seen) {
                        pools.push((at(cell).as_vec2(), Vec2::splat(2.01), ends.map(|(y, _)| (level + y) as f32)));
                    }
                    return false;
                }
            }
            // The bank of a pond as low as the sea is under water with it.
            if off < if level < 0.6 { 4.0 } else { 0.0 } {
                inland[c] = true;
            }
            true
        });
        pools.extend(
            cells.into_iter().map(|(a, b)| (at(first + a).as_vec2(), (b - a + 1).as_vec2() * 2.0 + 0.01, [level as f32; 4])),
        );
    }
    if !pools.is_empty() {
        commands.spawn((
            Mesh3d(meshes.add(sheet(pools))),
            MeshMaterial3d(waters.add(make(true))),
            Transform::default(),
            still.clone(),
            ChildOf(parent),
        ));
    }
    if map.land.has_sea() {
        let mid = map.land.axis().at(map.length() * 0.5).as_vec2();
        let low = if ponds.is_empty() { Vec2::ZERO } else { low.as_vec2() - mid };
        commands.spawn((
            Sea,
            Mesh3d(meshes.add(sheet(open_sea(low, n, &inland).into_iter().map(|(at, size)| (at, size, [0.0; 4]))))),
            MeshMaterial3d(waters.add(make(false))),
            Transform::from_xyz(mid.x, 0.0, mid.y),
            still.clone(),
            ChildOf(parent),
        ));
    }
}

/// The first square of a pond with its banks and how many there are, in squares of 2 m from `low` on.
fn squares(edge: &[DVec2], low: DVec2) -> (IVec2, IVec2) {
    let (lo, hi) = edge.iter().fold((DVec2::MAX, DVec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
    (((lo - low) / 2.0).floor().as_ivec2() - 2, ((hi - lo) / 2.0).ceil().as_ivec2() + 5)
}

/// The corners of a square in the order of `sheet`.
const SQUARE: [IVec2; 4] = [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE];

/// How far the water goes down `off` metres past the edge of its pond, where the ground is `over` metres under the level:
/// it ends in the ground there and does not hang in the air. Then whether any of it may still be seen.
fn dip(off: f64, over: f64) -> (f64, bool) {
    if off <= 0.0 || over <= 0.02 {
        return (0.0, true);
    }
    let part = (off / 1.5).min(1.0);
    (-(over + 0.15) * part, part < 1.0)
}

/// How far each square is from the nearest pond, and which one that is. A steep creek is a row of ponds, each a step
/// lower: with two in one square the upper one would hang in the air over the lower one.
fn nearest(ponds: &[(Vec<DVec2>, f64)], low: DVec2, n: IVec2) -> Vec<(f64, usize)> {
    let mut all = vec![(4.5, usize::MAX); (n.x * n.y) as usize];
    for (i, (edge, _)) in ponds.iter().enumerate() {
        let (first, size) = squares(edge, low);
        for c in (0..size.y).flat_map(|y| (0..size.x).map(move |x| first + IVec2::new(x, y))) {
            let Some(best) = all.get_mut(c.dot(IVec2::new(1, n.x)) as usize) else { continue };
            let off = outline(edge, c.as_dvec2() * 2.0 + low + 1.0);
            if off < best.0 {
                *best = (off, i);
            }
        }
    }
    all
}

/// The sea all around, but not under the ponds: its white lines would shine through them. `low` is the corner of the squares.
fn open_sea(low: Vec2, n: IVec2, inland: &[bool]) -> Vec<(Vec2, Vec2)> {
    let (far, high) = (9000.0, low + n.as_vec2() * 2.0);
    let sides = [
        (Vec2::splat(-far), Vec2::new(far, low.y)),
        (Vec2::new(-far, high.y), Vec2::splat(far)),
        (Vec2::new(-far, low.y), Vec2::new(low.x, high.y)),
        (Vec2::new(high.x, low.y), Vec2::new(far, high.y)),
    ];
    let between = joined(n, |c| !inland[(c.y * n.x + c.x) as usize]);
    let between = between.into_iter().map(|(a, b)| (low + a.as_vec2() * 2.0, (b - a + 1).as_vec2() * 2.0 + 0.01));
    sides.map(|(a, b)| (a, b - a)).into_iter().chain(between).collect()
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

    #[test]
    fn the_sea_leaves_the_ponds_free() {
        let (low, n) = (Vec2::new(-40.0, 10.0), IVec2::new(30, 20));
        let pond = |c: IVec2| (c - 9).as_vec2().length() < 6.0;
        let inland: Vec<_> = (0..n.x * n.y).map(|i| pond(IVec2::new(i % n.x, i / n.x))).collect();
        let sea = open_sea(low, n, &inland);
        let over = |p: Vec2| sea.iter().filter(|(a, size)| p.cmpge(*a).all() && p.cmplt(*a + *size).all()).count();
        for i in 0..n.x * n.y {
            let c = IVec2::new(i % n.x, i / n.x);
            assert_eq!(over(low + c.as_vec2() * 2.0 + 1.0), !pond(c) as usize, "{c}");
        }
        for p in
            [Vec2::splat(-8000.0), Vec2::new(-100.0, 20.0), Vec2::new(500.0, 20.0), Vec2::new(0.0, 5.0), Vec2::new(0.0, 700.0)]
        {
            assert_eq!(over(p), 1, "{p}");
        }
        assert_eq!(open_sea(Vec2::ZERO, IVec2::ZERO, &[]).len(), 4);
    }

    #[test]
    fn a_pond_ends_where_the_ground_falls_away() {
        // In the pond, and where the bank is higher, the water is flat.
        assert_eq!([dip(-1.0, 2.0), dip(3.0, -1.0)], [(0.0, true); 2]);
        // Beside it, it goes down into the ground.
        let (y, seen) = dip(1.5, 2.0);
        assert!(y < -2.0 && !seen);
        assert!(dip(0.5, 2.0).0 > -1.0 && dip(0.5, 2.0).1);
    }

    #[test]
    fn a_step_of_a_creek_does_not_hang_over_the_next() {
        let pond = |x: f64| [(0.0, 0.0), (6.0, 0.0), (6.0, 5.0), (0.0, 5.0)].map(|(a, b)| DVec2::new(x + a, 20.0 + b)).to_vec();
        let (ponds, low, n) = ([(pond(10.0), 3.0), (pond(16.5), 2.0)], DVec2::new(6.0, 16.0), IVec2::new(12, 9));
        for (i, (off, owner)) in nearest(&ponds, low, n).into_iter().enumerate() {
            let p = low + IVec2::new(i as i32 % n.x, i as i32 / n.x).as_dvec2() * 2.0 + 1.0;
            let [a, b] = [0, 1].map(|k: usize| outline(&ponds[k].0, p));
            if a.min(b) < 4.5 {
                assert_eq!((off, owner), if a <= b { (a, 0) } else { (b, 1) }, "{p}");
            } else {
                assert_eq!(owner, usize::MAX, "{p}");
            }
        }
    }
}
