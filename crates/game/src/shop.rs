// SPDX-License-Identifier: Apache-2.0
//! Courses that the player fetches: which there are, how far each has come, and the thread that
//! does it. See `courses` in the crate `fairwhirl-update`.

use crate::app::Book;
use bevy::prelude::*;
use std::{collections::BTreeMap, sync::Mutex};

/// Whether this build can fetch courses, and has the page for it.
pub const OPEN: bool = cfg!(feature = "desktop");

/// How it stands with a course.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Can be played, also without a network.
    Here,
    /// On the server only.
    Away,
    /// Comes after another one, or after the round.
    Waiting(u64),
    /// Percent.
    Coming(u64),
    /// Broken off. The rest comes when it is asked for again.
    Stopped(u64),
    /// No connection. It is tried again by itself.
    Later(u64),
    Trouble(String),
    /// Made for a newer version of the game.
    TooNew,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub place: String,
    pub holes: usize,
    pub par: u32,
    /// Metres from the back tees, 0 if nobody said.
    pub long: f64,
    pub bytes: u64,
    pub state: State,
    /// The one that is here is not the newest.
    pub newer: bool,
    /// It was fetched and can be deleted.
    pub fetched: bool,
}

/// What the page with the courses shows.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Shop {
    pub items: Vec<Item>,
    /// About the list as a whole.
    pub note: String,
    /// This copy can fetch courses.
    pub open: bool,
}

impl Shop {
    /// One of every kind, with long names, for tests and for pictures.
    pub fn sample(book: &Book) -> Self {
        let mut items = own(book);
        let mut more = |name: &str, state: State, newer: bool, fetched: bool| {
            let (id, place) = (name.to_lowercase().replace(' ', "-"), "Dunes, wind and long shadows by a cold sea".into());
            let (name, holes, par, long) = (name.into(), 18, 72, 6234.0);
            items.push(Item { id, name, place, holes, par, long, bytes: 17_025_960, state, newer, fetched });
        };
        more("Spyglass Hall", State::Coming(43), false, false);
        more("Royal County Dawn", State::Waiting(0), false, false);
        more("Auld Course", State::Stopped(71), false, false);
        more("Royal Treen", State::Trouble("The disk is too full. 49 MB have to be free.".into()), false, false);
        more("Pebbly Beach", State::Later(12), false, false);
        more("Torrey Pine", State::Here, true, true);
        more("Sawgrace", State::Away, false, false);
        more("Scotsdale", State::TooNew, false, false);
        Self { items, note: "Looking for courses.".into(), open: true }
    }
}

/// What a press asks for.
#[cfg_attr(not(feature = "desktop"), allow(dead_code))]
#[derive(Clone, Debug)]
pub enum Wish {
    /// The newest list.
    Look,
    Get(String),
    Stop(String),
    Delete(String),
}

/// Metres of a whole course from the back tees, whole ones as in the list of the server. Asked for
/// with every picture, so it is worked out once.
fn long(c: &fairwhirl_content::Course) -> f64 {
    static KNOWN: Mutex<BTreeMap<(String, u32), f64>> = Mutex::new(BTreeMap::new());
    let sum = || (0..c.holes.len()).map(|i| c.lengths(i)[0]).sum::<f64>().round();
    match KNOWN.lock() {
        Ok(mut k) => *k.entry((c.id.clone(), c.version)).or_insert_with(sum),
        Err(_) => sum(),
    }
}

/// The courses in the book, without a word about others.
fn own(book: &Book) -> Vec<Item> {
    let one = |c: &fairwhirl_content::Course| Item {
        id: c.id.clone(),
        name: c.name.clone(),
        place: c.place.clone(),
        holes: c.holes.len(),
        par: c.holes.iter().map(|h| h.par).sum(),
        long: long(c),
        bytes: 0,
        state: State::Here,
        newer: false,
        fetched: false,
    };
    book.courses.iter().map(one).collect()
}

#[cfg(not(feature = "desktop"))]
mod work {
    use super::*;
    pub fn wish(_: Wish) {}
    pub fn plug(app: &mut App) {
        app.add_systems(Update, |book: Res<Book>, mut shop: ResMut<Shop>| {
            if book.is_changed() {
                shop.items = own(&book);
            }
        });
    }
}

#[cfg(feature = "desktop")]
mod work {
    use super::*;
    use crate::{
        app::Screen,
        bundle::phone,
        play::kept::{self, Unfinished},
        store,
        ui::Desk,
        update as from,
        world::Order,
    };
    use fairwhirl_content::{course, pack::FORMAT};
    use fairwhirl_update::{
        Control, Fault,
        courses::{self as server, Offer, Offers},
        humble, known,
    };
    use std::{
        collections::VecDeque,
        path::{Path, PathBuf},
        sync::{
            Arc, OnceLock,
            atomic::{AtomicBool, Ordering::Relaxed},
        },
        thread,
        time::{Duration, Instant},
    };

    /// The list is asked for again after this long, when somebody looks at it.
    const OLD: Duration = Duration::from_secs(600);

    /// How long after a broken connection it is tried again.
    pub(super) fn pause(tries: usize) -> Duration {
        Duration::from_secs([60, 120, 300, 600][tries.min(3)])
    }

    /// What the network did not give, a course or the list.
    #[derive(Default)]
    struct Again {
        tries: usize,
        /// None while it is being tried.
        at: Option<Instant>,
    }

    /// The list among the courses that are tried again.
    const ALL: &str = "";

    #[derive(Default)]
    struct Said {
        offers: Offers,
        note: String,
        asked: Option<Instant>,
        look: bool,
        line: VecDeque<Offer>,
        now: Option<String>,
        trouble: BTreeMap<String, String>,
        again: BTreeMap<String, Again>,
        /// What lies in the folder: whole courses, and percent of others.
        have: Vec<(String, u32)>,
        part: BTreeMap<String, u64>,
        /// A course has come: the book is read again.
        come: bool,
    }

    struct Counter {
        dir: PathBuf,
        said: Mutex<Said>,
        control: Control,
        /// The one that is just fetched is not wanted now.
        stop: AtomicBool,
        bell: std::sync::Condvar,
        /// Nothing can be fetched until the next start.
        fell: AtomicBool,
    }

    impl Said {
        /// Reads the folder. Not for every picture.
        fn count(&mut self, dir: &Path) {
            self.have = server::have(dir);
            let part = |o: &Offer| (o.id.clone(), server::begun(dir, o) * 100 / o.bytes.max(1));
            self.part = self.offers.courses.iter().map(part).collect();
        }

        /// It is tried again after a while.
        fn later(&mut self, id: &str) {
            let a = self.again.entry(id.into()).or_default();
            a.at = Some(Instant::now() + pause(a.tries));
            a.tries += 1;
        }

        /// Puts into the line what has waited long enough.
        fn due(&mut self) {
            let now = Instant::now();
            for (id, a) in self.again.iter_mut().filter(|(_, a)| a.at.is_some_and(|t| t <= now)) {
                a.at = None;
                if id == ALL {
                    self.look = true;
                } else {
                    self.line.extend(self.offers.courses.iter().find(|o| o.id == *id).cloned());
                }
            }
        }
    }

    static COUNTER: OnceLock<Arc<Counter>> = OnceLock::new();

    pub fn plug(app: &mut App) {
        app.add_systems(PreStartup, open).add_systems(Update, follow);
    }

    fn open(folder: Option<Res<store::Folder>>, mut shop: ResMut<Shop>) {
        let Some(dir) = folder.and_then(|f| f.0.clone()).filter(|_| OPEN) else { return };
        let dir = dir.join("courses");
        let mut said = Said { offers: server::kept(&dir, &known()).unwrap_or_default().fit(phone()), ..default() };
        said.count(&dir);
        let c = Counter { dir, said: said.into(), control: default(), stop: default(), bell: default(), fell: default() };
        COUNTER.set(Arc::new(c)).ok();
        // The first page already has the button for it.
        shop.open = true;
    }

    pub fn wish(w: Wish) {
        let Some(c) = COUNTER.get() else { return };
        let Ok(mut s) = c.said.lock() else { return };
        match w {
            Wish::Look => s.look |= s.asked.is_none_or(|a| a.elapsed() > OLD),
            Wish::Get(id) => {
                s.trouble.remove(&id);
                s.again.remove(&id);
                let offer = s.offers.courses.iter().find(|o| o.id == id).cloned();
                if s.now.as_ref() != Some(&id) || c.stop.load(Relaxed) {
                    s.line.retain(|o| o.id != id);
                    s.line.extend(offer);
                }
            }
            Wish::Stop(id) | Wish::Delete(id) if s.now.as_ref() == Some(&id) => {
                c.stop.store(true, Relaxed);
                c.control.stop.store(true, Relaxed);
            }
            Wish::Stop(id) => {
                s.again.remove(&id);
                s.line.retain(|o| o.id != id);
            }
            Wish::Delete(id) => {
                s.again.remove(&id);
                s.line.retain(|o| o.id != id);
                if let Err(e) = server::delete(&c.dir, &id) {
                    s.trouble.insert(id, words(&e));
                } else {
                    course::remove(&id);
                    s.come = true;
                }
                s.count(&c.dir);
            }
        }
        drop(s);
        // The thread begins with the first wish and stays.
        static BEGUN: AtomicBool = AtomicBool::new(false);
        if !BEGUN.swap(true, Relaxed) {
            let own = c.clone();
            // Under this name it may fall, and the game goes on.
            let work = move || {
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| own.work())).is_err() {
                    warn!("no courses until the next start: the thread fell");
                    own.fell.store(true, Relaxed);
                }
            };
            if let Err(e) = thread::Builder::new().name(from::THREAD.into()).spawn(work) {
                warn!("no thread for courses: {e}");
                c.fell.store(true, Relaxed);
            }
        }
        c.bell.notify_one();
    }

    impl Counter {
        fn work(&self) {
            humble();
            loop {
                let Ok(mut s) = self.said.lock() else { return };
                loop {
                    let hold = self.control.hold.load(Relaxed);
                    if !hold {
                        s.due();
                    }
                    if s.look || !s.line.is_empty() {
                        break;
                    }
                    // Whoever plays is not disturbed: what is due waits for the end of the round.
                    let next = s.again.values().filter_map(|a| a.at).min().map(|t| t.saturating_duration_since(Instant::now()));
                    let least = Duration::from_secs(if hold { 5 } else { 0 });
                    s = match next {
                        Some(t) => match self.bell.wait_timeout(s, t.max(least)) {
                            Ok(next) => next.0,
                            Err(_) => return,
                        },
                        None => match self.bell.wait(s) {
                            Ok(next) => next,
                            Err(_) => return,
                        },
                    };
                }
                if std::mem::take(&mut s.look) {
                    s.asked = Some(Instant::now());
                    s.note = "Looking for courses.".into();
                    drop(s);
                    let found = from::shop(self.dir.clone()).and_then(|p| p.look());
                    let Ok(mut s) = self.said.lock() else { return };
                    s.note.clear();
                    match found {
                        Ok(o) => {
                            s.offers = o.fit(phone());
                            s.again.remove(ALL);
                        }
                        Err(e) => {
                            info!("no list of courses: {e}");
                            (s.asked, s.note) = (None, words(&e));
                            if matches!(e, Fault::Net(_)) {
                                s.later(ALL);
                            }
                        }
                    }
                    s.count(&self.dir);
                    continue;
                }
                let Some(o) = s.line.pop_front() else { continue };
                s.now = Some(o.id.clone());
                self.stop.store(false, Relaxed);
                self.control.stop.store(false, Relaxed);
                drop(s);
                let done = from::shop(self.dir.clone()).and_then(|p| p.load(&o, &self.control));
                let done =
                    done.map_err(|e| (matches!(e, Fault::Stopped), matches!(e, Fault::Net(_)), words(&e))).and_then(|file| {
                        let open = course::add(course::Source::File(file.into()));
                        open.map_err(|e| {
                            error!("{} was fetched but cannot be opened: {e}", o.id);
                            server::delete(&self.dir, &o.id).ok();
                            (false, false, "It cannot be opened, so it was thrown away.".to_string())
                        })
                    });
                let Ok(mut s) = self.said.lock() else { return };
                s.now = None;
                if let Err((_, true, e)) = &done {
                    info!("{} did not come, once more later: {e}", o.id);
                    s.later(&o.id);
                } else {
                    s.again.remove(&o.id);
                }
                match done {
                    Ok(_) => s.come = true,
                    Err((false, false, e)) => {
                        info!("{} did not come: {e}", o.id);
                        s.trouble.insert(o.id, e);
                    }
                    Err(_) => {}
                }
                s.count(&self.dir);
            }
        }
    }

    /// Passes on what the thread says. Nothing is fetched while somebody plays.
    fn follow(
        (mut book, mut shop, mut desk, mut left): (ResMut<Book>, ResMut<Shop>, ResMut<Desk>, ResMut<Unfinished>),
        (screen, order): (Res<bevy::prelude::State<Screen>>, Option<Res<Order>>),
        mut commands: Commands,
    ) {
        let play = *screen.get() == Screen::Play;
        let Some(c) = COUNTER.get() else {
            if book.is_added() {
                shop.items = own(&book);
            }
            return;
        };
        c.control.hold.store(play, Relaxed);
        if screen.is_changed() && *screen.get() == Screen::Shelf {
            wish(Wish::Look);
        }
        if play || *screen.get() == Screen::Loading {
            return;
        }
        if c.fell.load(Relaxed) {
            let note = "No more courses can be fetched until the next start.".into();
            shop.set_if_neq(Shop { items: own(&book), note, open: true });
            return;
        }
        let Ok(mut s) = c.said.try_lock() else { return };
        if std::mem::take(&mut s.come) {
            let id = book.courses.get(desk.course).map(|c| c.id.clone());
            book.courses = fairwhirl_content::courses();
            desk.course = book.courses.iter().position(|c| Some(&c.id) == id.as_ref()).unwrap_or(0);
            let now = &book.courses[desk.course];
            if Some(&now.id) != id.as_ref() {
                desk.moved(&now.holes);
            }
            desk.hole = desk.hole.min(now.holes.len() - 1);
            // The places of the courses may have changed. The menus show the first one again.
            if order.is_some_and(|o| o.course > 0) {
                commands.remove_resource::<Order>();
            }
            // A round may have waited for this course.
            if left.0.is_none()
                && let Some(dir) = c.dir.parent()
            {
                left.0 = kept::read(dir, &book, &mut vec![]).filter(|k| !k.over).map(Arc::new);
            }
        } else if *screen.get() != Screen::Shelf && shop.open && !book.is_changed() {
            return;
        }
        let mut items = own(&book);
        for i in &mut items {
            i.fetched = s.have.iter().any(|h| h.0 == i.id);
        }
        for o in &s.offers.courses {
            let part = s.part.get(&o.id).copied().unwrap_or(0);
            let coming = if s.now.as_ref() == Some(&o.id) && !c.stop.load(Relaxed) {
                Some(State::Coming(c.control.share()))
            } else if s.line.iter().any(|l| l.id == o.id) {
                Some(State::Waiting(part))
            } else if s.again.contains_key(&o.id) {
                Some(State::Later(part))
            } else {
                s.trouble.get(&o.id).map(|t| State::Trouble(t.clone()))
            };
            let version = book.courses.iter().find(|c| c.id == o.id).map(|c| c.version);
            match items.iter_mut().find(|i| i.id == o.id) {
                Some(i) => {
                    i.bytes = o.bytes;
                    // One that is part of the program is as new as the program.
                    i.newer = i.fetched && version < Some(o.version) && o.format <= FORMAT;
                    if let Some(s) = coming.filter(|_| i.newer) {
                        i.state = s;
                    }
                }
                None => items.push(Item {
                    id: o.id.clone(),
                    name: o.name.clone(),
                    place: o.place.clone(),
                    holes: o.holes,
                    par: o.par,
                    long: o.long,
                    bytes: o.bytes,
                    state: match coming {
                        _ if o.format > FORMAT => State::TooNew,
                        Some(s) => s,
                        None if part > 0 => State::Stopped(part),
                        None => State::Away,
                    },
                    newer: false,
                    fetched: false,
                }),
            }
        }
        shop.set_if_neq(Shop { items, note: s.note.clone(), open: true });
    }

    fn words(e: &Fault) -> String {
        match e {
            Fault::Net(s) if s.contains("certificate") => "No safe connection. Is the clock of this device right?".into(),
            Fault::Net(_) => "No connection. What is here can be played.".into(),
            Fault::Bad(_) => "What came is not what it should be, so it was thrown away.".into(),
            Fault::Room(b) => format!("The disk is too full. {} MB have to be free.", b.div_ceil(1_000_000)),
            Fault::Place(_) | Fault::Disk(_) => "It could not be written to the disk.".into(),
            Fault::Busy => "Another copy of the game is loading something.".into(),
            Fault::Stopped => String::new(),
        }
    }
}

pub use work::wish;

pub struct ShopPlugin;

impl Plugin for ShopPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shop>();
        work::plug(app);
    }
}

#[cfg(all(test, feature = "desktop"))]
mod tests {
    use super::*;

    #[test]
    fn a_broken_connection_is_tried_again_less_and_less_often() {
        let minutes = [0, 1, 2, 3, 4, 50].map(|n| work::pause(n).as_secs() / 60);
        assert_eq!(minutes, [1, 2, 5, 10, 10, 10]);
    }
}
