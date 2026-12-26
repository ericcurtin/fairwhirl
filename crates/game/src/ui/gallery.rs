// SPDX-License-Identifier: Apache-2.0
//! Pictures made while the game runs: medals, rings, hole plans and faces.

use super::{
    Desk,
    draw::{self, Icon},
    kit::*,
};
use crate::app::{Book, Profile, today};
use bevy::{
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use fairwhirl_core::progress::Metric;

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

pub fn metric_icon(m: Metric) -> Icon {
    use Metric::*;
    match m {
        Rounds | CoursesPlayed | BogeyFreeRounds | BestUnderPar | RoundsUnderPar => Icon::Flag,
        Holes | Pars | ParsInARow | Comebacks => Icon::Check,
        Swings | RangeBalls => Icon::Swing,
        GoodStrikes | PureStrikes | PureInARow => Icon::Bolt,
        Birdies | Eagles | Albatrosses | BirdiesInARow => Icon::Star,
        Aces | LongestHoleOut | ChipIns | ClosestPin | PinsHit => Icon::Target,
        FairwaysHit | GreensHit | GreensInARow => Icon::Arrow,
        LongestDrive | TotalDistance => Icon::Ruler,
        SandSaves | HoleOutsFromSand => Icon::Wedge,
        DryRounds => Icon::Drop,
        ActiveMinutes => Icon::Clock,
        RingsClosed | PerfectWeeks | WeekStreak => Icon::Flame,
        ChallengesDone | DailyEvents | TourWins | MatchWins | Level => Icon::Trophy,
        GolfersUsed => Icon::Person,
        SensorSwings | SensorRounds => Icon::Radar,
        ClubsUsed => Icon::Iron,
        WindyRounds => Icon::Arrow,
        Photos => Icon::Eye,
        PuttsHoled | LongestPutt | OnePuttsInARow => Icon::Putter,
    }
}

type Drawn = (Vec<((Icon, usize), Image)>, Vec<(Image, [f64; 3])>);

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
    mut g: ResMut<Gallery>,
    mut images: ResMut<Assets<Image>>,
    mut work: Local<Option<Task<Drawn>>>,
    mut begun: Local<bool>,
    mut seen: Local<Vec<[u8; 3]>>,
    mut coming: Local<Vec<Task<[(Handle<Image>, Image); 2]>>>,
) {
    let _t = crate::pace::took("gallery");
    if !*begun {
        *begun = true;
        let mut icons: Vec<Icon> = book.awards.iter().map(|a| metric_icon(a.metric)).collect();
        icons.sort_by_key(|i| *i as u8);
        icons.dedup();
        let course = book.courses[0].clone();
        *work = Some(AsyncComputeTaskPool::get().spawn(async move {
            let band = [draw::hex(CORAL), draw::hex(TEAL), draw::hex(SKY), draw::hex(0x7B5CD6)];
            let kinds: Vec<_> = icons.iter().flat_map(|i| (0..5).map(move |t| (*i, t))).collect();
            let medals = spread(kinds.len(), |i| {
                let k = kinds[i];
                (k, draw::medal(k.0, k.1, band[k.0 as usize % band.len()]))
            });
            let plans =
                spread(course.holes.len(), |i| draw::plan(&course.holes[i], fairwhirl_content::hole_seed(&course, i), 224, 388));
            (medals, plans)
        }));
    }
    if let Some(task) = work.as_mut()
        && let Some((medals, plans)) = block_on(poll_once(task))
    {
        *work = None;
        g.medals = medals.into_iter().map(|(k, i)| (k, images.add(i))).collect();
        g.lengths = plans.iter().map(|p| p.1).collect();
        g.plans = plans.into_iter().map(|p| images.add(p.0)).collect();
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
                    AsyncComputeTaskPool::get()
                        .spawn(async move { [(big, draw::rings(s, inks, 320)), (small, draw::rings(s, inks, 96))] }),
                );
            }
        }
        *seen = keys;
    }
}
