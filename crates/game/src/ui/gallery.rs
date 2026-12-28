// SPDX-License-Identifier: Apache-2.0
//! Pictures made while the game runs: medals, rings, hole plans and faces.

use super::{
    Desk,
    draw::{self, Icon, Piece},
    kit::*,
};
use crate::{
    app::{Book, Profile, today},
    world::mips::blocks,
};
use bevy::{
    image::CompressedImageFormatSupport,
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};

#[derive(Resource, Default)]
pub struct Gallery {
    pub medals: HashMap<(Icon, usize), Handle<Image>>,
    pub plans: Vec<Handle<Image>>,
    /// Metres from tee to green.
    pub lengths: Vec<[f64; 3]>,
    pub faces: HashMap<String, Handle<Image>>,
    rings: HashMap<[u8; 3], (Handle<Image>, Handle<Image>)>,
}

impl Gallery {
    /// Everything that is drawn at the start is there.
    pub fn full(&self) -> bool {
        !self.medals.is_empty()
    }
    pub fn ring(&self, share: [f32; 3], big: bool) -> Handle<Image> {
        self.rings.get(&key(share)).map(|r| if big { r.0.clone() } else { r.1.clone() }).unwrap_or_default()
    }
}

fn key(s: [f32; 3]) -> [u8; 3] {
    s.map(|v| (v.clamp(0.0, 1.0) * 100.0).round() as u8)
}

type Drawn = (Vec<(Piece, Image)>, Vec<[f64; 3]>);

/// Does `n` pieces of work on half of the cores.
pub fn spread<T: Send>(n: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let hands = (bevy::tasks::available_parallelism() / 2).max(1);
    let mut out: Vec<(usize, T)> = std::thread::scope(|s| {
        let own = |h: usize| (h..n).step_by(hands);
        let jobs: Vec<_> = (0..hands)
            .map(|h| (own(h), &work))
            .map(|(own, work)| s.spawn(move || own.map(|i| (i, work(i))).collect::<Vec<_>>()))
            .collect();
        jobs.into_iter().filter_map(|j| j.join().ok()).flatten().collect()
    });
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}

pub fn stock(
    book: Res<Book>,
    me: Res<Profile>,
    desk: Res<Desk>,
    can: Option<Res<CompressedImageFormatSupport>>,
    mut g: ResMut<Gallery>,
    mut images: ResMut<Assets<Image>>,
    mut work: Local<Option<Task<Drawn>>>,
    mut begun: Local<Option<usize>>,
    mut seen: Local<Vec<[u8; 3]>>,
    mut coming: Local<Vec<Task<[(Handle<Image>, Image); 2]>>>,
) {
    let _t = crate::pace::took("gallery");
    if *begun != Some(desk.course) && work.is_none() {
        *begun = Some(desk.course);
        // Those of the last course are wrong here.
        g.plans.clear();
        g.lengths.clear();
        let (course, blocks) = (book.courses[desk.course].clone(), blocks(can.as_deref()));
        *work = Some(AsyncComputeTaskPool::get().spawn(async move {
            let all = draw::later(&course);
            let made = draw::pictures("drawn/later.bin", &all, &course, blocks);
            let lengths = (0..course.holes.len()).map(|i| draw::lengths(&course, i)).collect();
            (all.into_iter().zip(made).collect(), lengths)
        }));
    }
    if let Some(task) = work.as_mut()
        && let Some((made, lengths)) = block_on(poll_once(task))
    {
        *work = None;
        g.lengths = lengths;
        for (piece, img) in made {
            match piece {
                Piece::Medal(i, tier) => _ = g.medals.insert((i, tier), images.add(img)),
                _ => g.plans.push(images.add(img)),
            }
        }
    }
    coming.retain_mut(|task| {
        let Some(done) = block_on(poll_once(task)) else { return true };
        for (h, i) in done {
            _ = images.insert(&h, i);
        }
        false
    });
    if !(me.is_changed() || desk.is_changed()) && !seen.is_empty() {
        return;
    }
    // Rings of the last two weeks.
    let day = today();
    let p = &me.progress;
    let keys: Vec<[u8; 3]> = (0..14).map(|d| key(p.day(day - d).rings(&p.goals))).collect();
    if *seen != keys {
        let inks = [draw::hex(CORAL), draw::hex(SUN), draw::hex(TEAL)];
        for k in &keys {
            if !g.rings.contains_key(k) {
                // Too long for one frame of a phone, and it happens in the middle of a hole.
                let s = k.map(|v| v as f32 / 100.0);
                let [big, small] = [(); 2].map(|_| images.add(Image::transparent()));
                g.rings.insert(*k, (big.clone(), small.clone()));
                coming.push(
                    AsyncComputeTaskPool::get().spawn(async move {
                        [(big, 320), (small, 96)].map(|(h, px)| (h, draw::image(&draw::rings(s, inks, px))))
                    }),
                );
            }
        }
        // Every shot changes the rings of today, and nobody looks at the old ones again.
        g.rings.retain(|k, _| *k == [0; 3] || keys.contains(k) || seen.contains(k));
        *seen = keys;
    }
}
