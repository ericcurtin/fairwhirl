// SPDX-License-Identifier: Apache-2.0
//! The map of the chosen hole, drawn anew with as many dots as the screen has for it.

use super::{
    Desk,
    draw::{self, Painter},
};
use crate::{app::Book, bundle::lean};
use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future::yield_now, poll_once},
};

/// More dots than this from top to bottom are not worth their memory.
const HIGH: f32 = 2048.0;

/// Where the map of this hole goes, over the small picture of it.
#[derive(Component)]
pub struct Map(pub usize);

/// A hole and the dots of its map.
type Order = (usize, UVec2);

/// Maps of the course on the page, the newest last.
#[derive(Resource, Default)]
pub struct Maps {
    course: usize,
    ready: Vec<(Order, Handle<Image>)>,
    /// Only what is wanted now. To drop it stops it.
    work: Option<(Order, Task<Image>)>,
}

impl Maps {
    /// The first of these holes that has no map of this size.
    fn next(&self, holes: [usize; 3], size: UVec2) -> Option<Order> {
        holes.into_iter().map(|i| (i, size)).find(|o| self.ready.iter().all(|r| r.0 != *o))
    }
}

fn dots(size: Vec2) -> UVec2 {
    (size * (HIGH / size.y.max(1.0)).min(1.0)).round().as_uvec2()
}

pub fn sharpen(
    book: Res<Book>,
    desk: Res<Desk>,
    mut maps: ResMut<Maps>,
    mut images: ResMut<Assets<Image>>,
    mut shown: Query<(&Map, &ComputedNode, &mut ImageNode)>,
) {
    let Ok((Map(hole), node, mut image)) = shown.single_mut() else {
        // Nothing of it stays in memory during a round.
        if maps.work.is_some() || !maps.ready.is_empty() {
            *maps = default();
        }
        return;
    };
    let _t = crate::pace::took("map");
    if book.is_changed() || maps.course != desk.course {
        *maps = Maps { course: desk.course, ..default() };
    }
    let n = book.courses[desk.course].holes.len();
    // The ones beside it are drawn ahead.
    let holes = [*hole, (hole + 1) % n, (hole + n - 1) % n];
    // A page that was just built does not know its size yet.
    let size = match dots(node.size()) {
        s if s.min_element() > 0 => Some(s),
        _ => maps.work.as_ref().map(|w| w.0.1),
    };
    let next = size.and_then(|s| maps.next(holes, s));
    maps.work.take_if(|w| Some(w.0) != next);
    if let Some((order, task)) = &mut maps.work
        && let Some(map) = block_on(poll_once(task))
    {
        let order = *order;
        maps.work = None;
        // In the place of one of another size, which is seen until then.
        let at = maps.ready.iter().position(|r| r.0.0 == order.0);
        let handle = match at.map(|i| maps.ready.remove(i).1) {
            Some(h) => images.insert(&h, map).map(|_| h).unwrap_or_default(),
            None => images.add(map),
        };
        maps.ready.push((order, handle));
        let most = if lean() { 8 << 20 } else { 24 << 20 };
        while maps.ready.iter().map(|r| r.0.1.element_product() * 4).sum::<u32>() > most
            && let Some(i) = maps.ready.iter().position(|r| !holes.contains(&r.0.0))
        {
            maps.ready.remove(i);
        }
    }
    if let Some((_, h)) = maps.ready.iter().find(|r| r.0.0 == *hole)
        && image.image != *h
    {
        image.image = h.clone();
    }
    if maps.work.is_none()
        && let Some(order) = size.and_then(|s| maps.next(holes, s))
    {
        let course = book.courses[desk.course].clone();
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let (hole, size) = order;
            let begun = std::time::Instant::now();
            let mut p = Painter::new(&course, hole, size.x as usize, size.y as usize);
            while p.rows() {
                yield_now().await;
            }
            let map = draw::exact(&p.done());
            debug!("map of hole {} with {size} dots: {:.0?}", hole + 1, begun.elapsed());
            map
        });
        maps.work = Some((order, task));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::Screen,
        insets::Insets,
        ui::{
            Gallery,
            fits::{go, phone},
        },
    };

    /// The page of a course on a screen, with small pictures that are only told apart.
    fn page(size: UVec2, scale: f32) -> App {
        let mut app = phone(size, scale, Insets::default());
        let small = (0..18).map(|_| app.world_mut().resource_mut::<Assets<Image>>().add(Image::default())).collect();
        app.world_mut().resource_mut::<Gallery>().plans = small;
        go(&mut app, Screen::Courses);
        app.update();
        app
    }

    /// The hole, its place on the screen in dots, and the picture there.
    fn seen(app: &mut App) -> (usize, UVec2, Handle<Image>) {
        let w = app.world_mut();
        let (m, n, i) = w.query::<(&Map, &ComputedNode, &ImageNode)>().single(w).expect("one map");
        (m.0, n.size().round().as_uvec2(), i.image.clone())
    }

    /// Goes on until the map has as many dots as its place.
    fn sharp(app: &mut App) -> Handle<Image> {
        let begun = std::time::Instant::now();
        loop {
            app.update();
            let (_, size, i) = seen(app);
            if app.world().resource::<Assets<Image>>().get(&i).is_some_and(|i| i.size() == size && size.x > 1) {
                return i;
            }
            assert!(begun.elapsed().as_secs() < 120, "no map of {size}");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn is_plan_of(app: &App, i: &Handle<Image>, hole: usize) -> bool {
        let i = app.world().resource::<Assets<Image>>().get(i).expect("a map");
        let course = &app.world().resource::<Book>().courses[0];
        let mut p = Painter::new(course, hole, i.width() as usize, i.height() as usize);
        while p.rows() {}
        i.data == Some(p.done().bytes())
    }

    #[test]
    fn the_small_picture_is_there_first_and_then_one_as_large_as_its_place() {
        for (size, scale) in [((1280, 720), 1.0), ((1920, 1080), 1.0), ((2880, 1800), 1.0), ((1080, 2340), 2.6)] {
            let mut app = page(size.into(), scale);
            let (hole, _, i) = seen(&mut app);
            assert_eq!(i, ImageNode::default().image, "{size:?}: nothing is over the small picture yet");
            let small = app.world().resource::<Gallery>().plans[hole].clone();
            let w = app.world_mut();
            let (map, parent) = w.query_filtered::<(Entity, &ChildOf), With<Map>>().single(w).expect("one map");
            let all: Vec<Entity> = w.get::<Children>(parent.0).expect("pictures").iter().collect();
            assert_eq!(all.len(), 2);
            assert_eq!((w.get::<ImageNode>(all[0]).map(|i| &i.image), all[1]), (Some(&small), map), "{size:?}");
            sharp(&mut app);
            let high = seen(&mut app).1.y as f32 / size.0.min(size.1) as f32;
            assert!(high > 0.3, "{size:?}: only {high} of the screen");
        }
        assert_eq!(dots(Vec2::new(0.577, 1.0) * 5000.0), UVec2::new(1182, 2048), "there is an end to it");
    }

    #[test]
    fn what_was_wanted_before_never_comes_over_what_is_wanted_now() {
        let mut app = page(UVec2::new(1280, 720), 1.0);
        let empty = ImageNode::default().image;
        for hole in (0..18).chain([4]) {
            app.world_mut().resource_mut::<Desk>().hole = hole;
            for _ in 0..3 {
                app.update();
                let (at, _, i) = seen(&mut app);
                assert_eq!(at, hole);
                let maps = app.world().resource::<Maps>();
                assert!(i == empty || maps.ready.iter().any(|r| r.0.0 == hole && r.1 == i), "hole {hole} shows another");
                assert!(maps.work.as_ref().is_none_or(|w| [hole, (hole + 1) % 18, (hole + 17) % 18].contains(&w.0.0)));
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        let i = sharp(&mut app);
        assert!(is_plan_of(&app, &i, 4));

        // Another size and back again, before or after the map of the other size is there.
        let size = seen(&mut app).1;
        for wait in [0, 5, 50] {
            for larger in [true, false] {
                let w = app.world_mut();
                for mut n in w.query_filtered::<&mut Node, With<Map>>().iter_mut(w) {
                    n.width = percent(if larger { 130 } else { 100 });
                }
                for _ in 0..wait.max(1) {
                    app.update();
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
            let i = sharp(&mut app);
            for _ in 0..40 {
                app.update();
                std::thread::sleep(std::time::Duration::from_millis(5));
                assert_eq!(seen(&mut app), (4, size, i.clone()));
                assert_eq!(app.world().resource::<Assets<Image>>().get(&i).map(|i| i.size()), Some(size));
            }
            assert!(is_plan_of(&app, &i, 4));
        }

        go(&mut app, Screen::Title);
        app.update();
        app.update();
        let maps = app.world().resource::<Maps>();
        assert!(maps.ready.is_empty() && maps.work.is_none(), "maps are kept where none is shown");
    }
}
