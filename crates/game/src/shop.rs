// SPDX-License-Identifier: Apache-2.0
//! Courses that the player fetches: which there are, how far each has come, and the thread that
//! does it. See `courses` in the crate `fairwhirl-update`.

use crate::app::{Book, Screen};
use bevy::prelude::*;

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
    Trouble(String),
    /// Made for a newer version of the game.
    TooNew,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub place: String,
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
            items.push(Item { id, name: name.into(), place, bytes: 17_025_960, state, newer, fetched });
        };
        more("Spyglass Hall", State::Coming(43), false, false);
        more("Royal County Dawn", State::Waiting(0), false, false);
        more("Auld Course", State::Stopped(71), false, false);
        more("Royal Treen", State::Trouble("No connection. What is here can be played.".into()), false, false);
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

/// The courses in the book, without a word about others.
fn own(book: &Book) -> Vec<Item> {
    let one = |c: &fairwhirl_content::Course| Item {
        id: c.id.clone(),
        name: c.name.clone(),
        place: c.place.clone(),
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
    use crate::{store, ui::Desk, update as from, world::Order};
    use fairwhirl_content::{course, pack::FORMAT};
    use fairwhirl_update::{
        Control, Fault,
        courses::{self as server, Offer, Offers},
        humble, known,
    };
    use std::{
        collections::{BTreeMap, VecDeque},
        path::PathBuf,
        sync::{
            Arc, Mutex, OnceLock,
            atomic::{AtomicBool, Ordering::Relaxed},
        },
        thread,
        time::{Duration, Instant},
    };

    /// The list is asked for again after this long, when somebody looks at it.
    const OLD: Duration = Duration::from_secs(600);

    #[derive(Default)]
    struct Said {
        offers: Offers,
        note: String,
        asked: Option<Instant>,
        look: bool,
        line: VecDeque<Offer>,
        now: Option<String>,
        trouble: BTreeMap<String, String>,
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
    }

    static COUNTER: OnceLock<Arc<Counter>> = OnceLock::new();

    pub fn plug(app: &mut App) {
        app.add_systems(PreStartup, open).add_systems(Update, follow);
    }

    fn open(folder: Option<Res<store::Folder>>) {
        let Some(dir) = folder.and_then(|f| f.0.clone()) else { return };
        let dir = dir.join("courses");
        let said = Said { offers: server::kept(&dir, &known()).unwrap_or_default(), ..default() };
        let c = Counter { dir, said: said.into(), control: default(), stop: default(), bell: default() };
        COUNTER.set(Arc::new(c)).ok();
    }

    pub fn wish(w: Wish) {
        let Some(c) = COUNTER.get() else { return };
        let Ok(mut s) = c.said.lock() else { return };
        match w {
            Wish::Look => s.look |= s.asked.is_none_or(|a| a.elapsed() > OLD),
            Wish::Get(id) => {
                s.trouble.remove(&id);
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
            Wish::Stop(id) => s.line.retain(|o| o.id != id),
            Wish::Delete(id) => {
                if let Err(e) = server::delete(&c.dir, &id) {
                    s.trouble.insert(id, words(&e));
                } else {
                    course::remove(&id);
                    s.come = true;
                }
            }
        }
        // The thread begins with the first wish and stays.
        static BEGUN: AtomicBool = AtomicBool::new(false);
        if !BEGUN.swap(true, Relaxed) {
            let own = c.clone();
            if let Err(e) = thread::Builder::new().name("courses".into()).spawn(move || own.work()) {
                warn!("no thread for courses: {e}");
            }
        }
        c.bell.notify_one();
    }

    impl Counter {
        fn work(&self) {
            humble();
            loop {
                let Ok(mut s) = self.said.lock() else { return };
                while !s.look && s.line.is_empty() {
                    let Ok(next) = self.bell.wait(s) else { return };
                    s = next;
                }
                if std::mem::take(&mut s.look) {
                    s.asked = Some(Instant::now());
                    s.note = "Looking for courses.".into();
                    drop(s);
                    let found = from::shop(self.dir.clone()).and_then(|p| p.look());
                    let Ok(mut s) = self.said.lock() else { return };
                    s.note.clear();
                    match found {
                        Ok(o) => s.offers = o,
                        Err(e) => {
                            info!("no list of courses: {e}");
                            (s.asked, s.note) = (None, words(&e));
                        }
                    }
                    continue;
                }
                let Some(o) = s.line.pop_front() else { continue };
                s.now = Some(o.id.clone());
                self.stop.store(false, Relaxed);
                self.control.stop.store(false, Relaxed);
                drop(s);
                let done = from::shop(self.dir.clone()).and_then(|p| p.load(&o, &self.control));
                let done = done.map_err(|e| (matches!(e, Fault::Stopped), words(&e))).and_then(|file| {
                    let open = course::add(course::Source::File(file.into()));
                    open.map_err(|e| {
                        error!("{} was fetched but cannot be opened: {e}", o.id);
                        server::delete(&self.dir, &o.id).ok();
                        (false, "It cannot be opened, so it was thrown away.".to_string())
                    })
                });
                let Ok(mut s) = self.said.lock() else { return };
                s.now = None;
                match done {
                    Ok(_) => s.come = true,
                    Err((true, _)) => {}
                    Err((_, e)) => {
                        info!("{} did not come: {e}", o.id);
                        s.trouble.insert(o.id, e);
                    }
                }
            }
        }
    }

    /// Passes on what the thread says. Nothing is fetched while somebody plays.
    fn follow(
        (mut book, mut shop, mut desk): (ResMut<Book>, ResMut<Shop>, ResMut<Desk>),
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
        let Ok(mut s) = c.said.try_lock() else { return };
        if std::mem::take(&mut s.come) {
            let id = book.courses.get(desk.course).map(|c| c.id.clone());
            book.courses = fairwhirl_content::courses();
            desk.course = book.courses.iter().position(|c| Some(&c.id) == id.as_ref()).unwrap_or(0);
            desk.hole = desk.hole.min(book.courses[desk.course].holes.len() - 1);
            // The places of the courses may have changed. The menus show the first one again.
            if order.is_some_and(|o| o.course > 0) {
                commands.remove_resource::<Order>();
            }
        } else if *screen.get() != Screen::Shelf && shop.open && !book.is_changed() {
            return;
        }
        let have = server::have(&c.dir);
        let mut items = own(&book);
        for i in &mut items {
            i.fetched = have.iter().any(|h| h.0 == i.id);
        }
        for o in &s.offers.courses {
            let part = server::begun(&c.dir, o) * 100 / o.bytes.max(1);
            let coming = if s.now.as_ref() == Some(&o.id) && !c.stop.load(Relaxed) {
                Some(State::Coming(c.control.share()))
            } else if s.line.iter().any(|l| l.id == o.id) {
                Some(State::Waiting(part))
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
