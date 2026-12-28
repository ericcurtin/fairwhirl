// SPDX-License-Identifier: Apache-2.0
//! Keeps whoever stands behind a page whole in the picture and clear of what the page puts over it. The free
//! places come from the page itself as it is laid out, whatever its shape, its letters or the keyboard of a phone.

use crate::{
    camera::Front,
    director::{View, lens},
    insets::Insets,
    ui::{
        Page,
        hints::Foot,
        hud::{OverRoot, TOLD, Told},
        kit::{Enter, Theme},
    },
};
use bevy::{prelude::*, ui::UiSystems};

/// Somebody seen from the front: metres to the left and to the right of where they stand, up from the ground, and
/// towards the camera, where a hand or a club is larger and lower in the picture.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub left: f32,
    pub right: f32,
    pub high: f32,
    pub near: f32,
}

/// Air between a body and a panel or the edge, as a share of the height of the picture.
const AIR: f32 = 0.012;
/// Units of the interface.
const NOTICE: f32 = 78.0;
/// How fast the picture follows a page that changes under the player's hands.
const PACE: f32 = 9.0;

/// Rectangles are shares of the picture, from its upper left corner.
#[derive(Resource, Clone, Debug, Default)]
pub struct Room {
    pub panels: Vec<Rect>,
    /// What camera holes, bars and a keyboard leave.
    pub free: Rect,
    root: Option<Entity>,
    /// Goes up with every change.
    round: u32,
    /// The place that was found, for which panels and which shape of the picture.
    found: Option<(u32, f32, Option<Rect>)>,
    now: Option<Rect>,
}

pub struct RoomPlugin;

impl Plugin for RoomPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Room>().add_systems(PostUpdate, measure.after(UiSystems::Layout).before(crate::director::direct));
    }
}

type Part = (
    &'static ComputedNode,
    &'static UiGlobalTransform,
    Option<&'static BackgroundColor>,
    Has<BackgroundGradient>,
    Has<ImageNode>,
    Option<&'static Text>,
    Option<&'static UiTransform>,
    Has<Enter>,
);

pub fn measure(
    mut room: ResMut<Room>,
    roots: Query<(Entity, Has<Foot>), Or<(With<Page>, With<OverRoot>, With<Foot>)>>,
    told: Query<(Entity, &ComputedNode, &UiGlobalTransform), With<Told>>,
    (parts, kids): (Query<Part>, Query<&Children>),
    changed: Query<(), (Changed<ComputedNode>, With<Node>)>,
    front: Query<&Camera, With<Front>>,
    (insets, t, over): (Res<Insets>, Option<Res<Theme>>, Query<(), With<OverRoot>>),
) {
    let page = roots.iter().find(|r| !r.1).map(|r| r.0);
    let told = told.iter().find(|n| page.is_none() && n.1.size.min_element() > 1.0);
    let root = page.or(told.map(|n| n.0));
    if root == room.root && (root.is_none() || changed.is_empty() && !insets.is_changed()) {
        return;
    }
    let Some(size) = front.single().ok().and_then(|c| c.physical_target_size()).map(|s| s.as_vec2()) else { return };
    let mut panels = vec![];
    // A page slides in: it counts where it will be.
    let mut todo: Vec<(Entity, Vec2)> = if page.is_some() { roots.iter().map(|r| (r.0, Vec2::ZERO)).collect() } else { vec![] };
    while let Some((e, off)) = todo.pop() {
        let Ok((n, at, back, slope, image, text, moved, slides)) = parts.get(e) else { continue };
        let off = match moved.filter(|_| slides).map(|m| m.translation) {
            Some(Val2 { x: Val::Px(x), y: Val::Px(y) }) => off + Vec2::new(x, y) / n.inverse_scale_factor,
            _ => off,
        };
        let r = Rect::from_center_size(at.translation - off, n.size);
        let r = Rect { min: r.min / size, max: r.max / size };
        let drawn = slope || image || back.is_some_and(|b| b.0.alpha() > 0.25) || text.is_some_and(|t| !t.is_empty());
        // Shades go from edge to edge and hide nobody.
        let shade = r.width() > 0.98 || r.height() > 0.98;
        if drawn && !shade && n.size.min_element() > 1.0 {
            panels.push(r);
            // What is on a panel is inside of it.
            continue;
        }
        todo.extend(kids.get(e).into_iter().flatten().map(|k| (*k, off)));
    }
    // Upright what was earned slides in above the card of a hole, over nobody's head.
    if let Some(t) = t.as_ref().filter(|t| t.tall && !over.is_empty()) {
        panels.push(Rect::new(0.0, 0.0, 1.0, (t.rim.top + NOTICE) / t.high()));
    }
    if let Some((_, n, at)) = told {
        panels.push(Rect::new(0.0, 0.0, 1.0, (at.translation.y + n.size.y * 0.5) / size.y));
        panels.extend(t.map(|t| Rect::new(0.0, 1.0 - (t.rim.bottom + TOLD) / t.high(), 1.0, 1.0)));
    }
    let i = insets.scaled(1.0);
    let free = Rect::new(i.left / size.x, i.top / size.y, 1.0 - i.right / size.x, 1.0 - i.bottom / size.y);
    let near = |a: &Rect, b: &Rect| (a.min - b.min).abs().max((a.max - b.max).abs()).max_element() < 0.002;
    let same = room.panels.len() == panels.len() && room.panels.iter().zip(&panels).all(|(a, b)| near(a, b));
    if root != room.root {
        // Another page: no gliding from the place on the one before.
        room.now = None;
    }
    if !same || !near(&room.free, &free) || root != room.root {
        room.round += 1;
        (room.panels, room.free) = (panels, free);
    }
    room.root = root;
}

/// Where a body is in the picture, as shares of it.
pub fn seen(v: &View, foot: Vec3, b: Body, wide: f32) -> Option<Rect> {
    let to = (v.look - v.eye).with_y(0.0).normalize_or(Vec3::NEG_Z);
    let right = to.cross(Vec3::Y);
    let (l, r) = (-b.left, b.right);
    let low = b.high * 0.6;
    let back = [(l, 0.0, 0.0), (r, 0.0, 0.0), (l, b.high, 0.0), (r, b.high, 0.0)];
    // In front there may be a hand with a club, but no head.
    let front = [(l, 0.0, b.near), (r, 0.0, b.near), (l, low, b.near), (r, low, b.near)];
    back.into_iter()
        .chain(front)
        .map(|(x, y, z)| v.sees(foot + right * x + Vec3::Y * y - to * z, wide).map(|p| (p * Vec2::new(1.0, -1.0) + 1.0) * 0.5))
        .try_fold(None, |r: Option<Rect>, p| p.map(|p| Some(r.map_or(Rect::from_corners(p, p), |r| r.union_point(p)))))?
}

impl Room {
    /// The largest free place for a body of the shape of `r`, no larger than it, and as near to it as can be.
    /// None when it is free where it is.
    pub fn place(&self, r: Rect, wide: f32) -> Option<Rect> {
        let air = Vec2::new(AIR / wide, AIR);
        let hits = |r: Rect, p: &Rect| !r.intersect(*p).is_empty();
        let all = self.free;
        if all.contains(r.min) && all.contains(r.max) && !self.panels.iter().any(|p| hits(r, p)) {
            return None;
        }
        let panels: Vec<Rect> = self.panels.iter().map(|p| Rect { min: p.min - air, max: p.max + air }).collect();
        let edges = |a: f32, b: f32, of: &dyn Fn(&Rect) -> [f32; 2]| {
            let mut v: Vec<f32> = panels.iter().flat_map(of).filter(|x| (a..b).contains(x)).chain([a, b]).collect();
            v.sort_by(f32::total_cmp);
            v.dedup();
            v
        };
        let (a, b) = (all.min + air, all.max - air);
        let (xs, ys) = (edges(a.x, b.x, &|p| [p.min.x, p.max.x]), edges(a.y, b.y, &|p| [p.min.y, p.max.y]));
        let mut best: Option<(f32, Rect)> = None;
        for (i, left) in xs.iter().enumerate() {
            for right in &xs[i + 1..] {
                for (j, top) in ys.iter().enumerate() {
                    for low in &ys[j + 1..] {
                        let part = Rect::new(*left, *top, *right, *low);
                        let k = (part.size() / r.size()).min_element().min(1.0);
                        let size = r.size() * k;
                        // As near as it gets to where they stood.
                        let half = size * 0.5;
                        let at = r.center().clamp(part.min + half, (part.max - half).max(part.min + half));
                        let score = k - at.distance(r.center()) * 0.15;
                        if best.is_none_or(|b| score > b.0) && !panels.iter().any(|p| hits(part, p)) {
                            best = Some((score, Rect::from_center_size(at, size)));
                        }
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    /// The same view, but from further away, turned and moved to a side until the body stands in its free place.
    pub fn fit(&mut self, v: View, foot: Vec3, b: Body, wide: f32, dt: f32) -> View {
        let Some(usual) = seen(&v, foot, b, wide).filter(|_| self.root.is_some()) else { return v };
        let place = match self.found {
            // After a turn the page has its new shape first, and the camera a moment later.
            Some((round, shape, place)) if (round, shape) == (self.round, wide) => place,
            _ => self.place(usual, wide),
        };
        if self.found.is_some_and(|f| f.1 != wide) {
            // Another shape: at once, no gliding there.
            self.now = None;
        }
        self.found = Some((self.round, wide, place));
        let want = place.unwrap_or(usual);
        let now = self.now.map_or(want, |n| {
            let k = 1.0 - (-dt * PACE).exp();
            Rect { min: n.min.lerp(want.min, k), max: n.max.lerp(want.max, k) }
        });
        self.now = Some(now);
        if place.is_none() && (now.min - want.min).abs().max((now.max - want.max).abs()).max_element() < 0.001 {
            return v;
        }
        stand(v, foot, b, wide, now)
    }
}

/// Moves the camera until the body fills `want` from its feet to its head.
fn stand(mut v: View, foot: Vec3, b: Body, wide: f32, want: Rect) -> View {
    let high = 2.0 * (lens(v.fov, wide) * 0.5).tan();
    for _ in 0..8 {
        let Some(r) = seen(&v, foot, b, wide) else { return v };
        let (to, far) = ((v.look - v.eye).normalize_or(Vec3::NEG_Z), v.eye.distance(foot + Vec3::Y * b.high * 0.5));
        let right = to.with_y(0.0).normalize_or(Vec3::NEG_Z).cross(Vec3::Y);
        let back = (r.height() / want.height().max(0.05)).max(r.width() / want.width().max(0.05)) - 1.0;
        let side = right * (r.center().x - want.center().x) * high * wide * far - to.with_y(0.0) * far * back;
        v = View { eye: v.eye + side, look: v.look + side, ..v };
        // Up and down by turning, for the horizon stays where it is.
        let off = (r.max.y - want.max.y) * high * v.eye.distance(v.look);
        v.look.y -= off;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(panels: &[Rect]) -> Room {
        Room { panels: panels.to_vec(), free: Rect::new(0.0, 0.0, 1.0, 1.0), root: Some(Entity::PLACEHOLDER), ..default() }
    }

    const BODY: Body = Body { left: 0.5, right: 0.7, high: 2.0, near: 0.5 };

    #[test]
    fn whoever_is_free_stays_where_they_are() {
        let v = View { eye: Vec3::new(0.0, 1.3, 4.3), look: Vec3::Y * 0.9, fov: 0.66 };
        let mut r = room(&[Rect::new(0.7, 0.1, 1.0, 0.9)]);
        assert_eq!(r.fit(v, Vec3::ZERO, BODY, 1.78, 0.03), v);
    }

    /// The page has its new shape one picture before the camera: what was found in between counts for nothing.
    #[test]
    fn after_a_turn_they_are_as_large_as_before() {
        let v = View { eye: Vec3::new(0.0, 1.3, 4.0), look: Vec3::Y * 0.9, fov: 0.66 };
        let panels = [Rect::new(0.03, 0.66, 0.97, 0.98), Rect::new(0.03, 0.02, 0.97, 0.17)];
        let mut turned = room(&panels);
        turned.fit(v, Vec3::ZERO, BODY, 2.28, 0.03);
        let after = turned.fit(v, Vec3::ZERO, BODY, 0.44, 0.03);
        assert_eq!(after, room(&panels).fit(v, Vec3::ZERO, BODY, 0.44, 0.03));
    }

    #[test]
    fn they_stand_in_what_is_left() {
        let v = View { eye: Vec3::new(0.0, 1.3, 4.0), look: Vec3::Y * 0.9, fov: 0.66 };
        for (wide, panels) in [
            (2.28, vec![Rect::new(0.36, 0.2, 0.94, 0.95), Rect::new(0.03, 0.03, 0.3, 0.14)]),
            (1.33, vec![Rect::new(0.45, 0.2, 0.98, 0.95)]),
            // The card begins just above the lower edge of the name.
            (1.78, vec![Rect::new(0.44, 0.181, 0.98, 0.98), Rect::new(0.09, 0.03, 0.47, 0.159)]),
            (0.44, vec![Rect::new(0.03, 0.55, 0.97, 0.98), Rect::new(0.03, 0.03, 0.6, 0.09)]),
        ] {
            let mut r = room(&panels);
            let v = r.fit(v, Vec3::ZERO, BODY, wide, 0.03);
            let at = seen(&v, Vec3::ZERO, BODY, wide).unwrap();
            let hit = panels.iter().any(|p| !p.intersect(at).is_empty());
            assert!(!hit && at.min.min_element() > 0.0 && at.max.max_element() < 1.0, "{wide}: {at:?} among {panels:?}");
            assert!(at.height() > if wide > 1.0 { 0.5 } else { 0.25 }, "{wide}: {at:?}");
        }
    }
}
