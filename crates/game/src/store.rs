// SPDX-License-Identifier: Apache-2.0
//! Reads the players when the game starts and writes them when they change.

use crate::{
    app::{Book, Profile, Round, Toast, ToastKind},
    platform::here,
    play::kept::{self, Kept, Unfinished},
    roster::{self, Device, Roster},
    shots::Shelf,
};
use bevy::{app::AppExit, platform::collections::HashMap, prelude::*};
use fairwhirl_content::course::Source;
use fairwhirl_core::shots::RealShot;
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    thread::JoinHandle,
};

/// The folder for everything saved. `None` in demos: nothing is read or written.
#[derive(Resource)]
pub struct Folder(pub Option<PathBuf>);

/// The last line-up and the id of the last course, for the next round.
#[derive(Resource, Default)]
pub struct Line(pub Vec<u64>, pub String);

pub fn folder() -> Option<PathBuf> {
    here().saves()
}

/// `FAIRWHIRL_DATA`, or where each system keeps such things.
pub fn usual() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let dir = if let Some(d) = var("FAIRWHIRL_DATA") {
        d
    } else if cfg!(target_os = "windows") {
        var("APPDATA")?.join("Fairwhirl")
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support/Fairwhirl")
    } else if cfg!(target_os = "ios") {
        var("HOME")?.join("Documents")
    } else if cfg!(target_os = "android") {
        android()?
    } else {
        var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?.join("fairwhirl")
    };
    Some(dir)
}

#[cfg(target_os = "android")]
fn android() -> Option<PathBuf> {
    bevy::android::ANDROID_APP.get()?.internal_data_path()
}
#[cfg(not(target_os = "android"))]
fn android() -> Option<PathBuf> {
    None
}

/// Composed shaders of this version, so that the next start is quick. Those of other versions go.
pub fn cache() -> Option<PathBuf> {
    let all = folder()?.join("shaders");
    let own = all.join(crate::VERSION);
    for old in std::fs::read_dir(&all).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| *p != own) {
        let _ = std::fs::remove_dir_all(old);
    }
    Some(own)
}

/// The window is made before the players are read.
pub fn windowed() -> bool {
    folder().is_some_and(|d| roster::device(&d).settings.windowed)
}

/// So are the pictures chosen.
pub fn handheld() -> bool {
    folder().is_some_and(|d| roster::device(&d).settings.handheld)
}

pub struct StorePlugin {
    pub keep: bool,
}

impl Plugin for StorePlugin {
    fn build(&self, app: &mut App) {
        open(app, if self.keep { folder() } else { None });
    }
}

/// Reads everything there is in the folder and keeps it up to date from now on.
pub fn open(app: &mut App, mut dir: Option<PathBuf>) {
    let today = crate::app::today();
    let mut found = match &dir {
        Some(d) => roster::read(d, today),
        None => roster::read(std::path::Path::new("/nowhere"), today),
    };
    if !found.keep {
        dir = None;
    }
    shelve(dir.as_deref());
    let book = Book {
        courses: fairwhirl_content::courses(),
        golfers: fairwhirl_content::golfers(),
        awards: fairwhirl_content::awards::achievements(),
    };
    // What a shot earned may have reached the round and not the player.
    let left = dir.as_ref().and_then(|d| kept::read(d, &book, &mut found.notes));
    for p in std::iter::once(&mut found.me).chain(&mut found.roster.others) {
        if !book.golfers.iter().any(|g| g.id == p.golfer) {
            p.golfer = book.golfers[0].id.clone();
        }
        if let Some(k) = &left {
            kept::redo(p, k, &book.awards);
        }
        p.progress.roll_over(today);
        roster::mend(p, &book.courses);
    }
    if let Some(d) = dir.clone() {
        let (tx, rx) = channel();
        let hand = std::thread::Builder::new().name("saves".into()).spawn(move || write(&d, &rx)).ok();
        app.insert_resource(Pen { tx: Mutex::new(Some(tx)), hand: Mutex::new(hand) });
    }
    app.insert_resource(book)
        .insert_resource(found.me)
        .insert_resource(found.roster)
        .insert_resource(Line(found.line, found.course))
        .insert_resource(Folder(dir))
        .insert_resource(Unfinished(left.filter(|k| !k.over).map(Arc::new)))
        .add_systems(Last, keep);
    let notes = found.notes;
    if !notes.is_empty() {
        app.add_systems(Startup, move |mut t: MessageWriter<Toast>| {
            for text in &notes {
                t.write(Toast { kind: ToastKind::Note, title: "Save".into(), text: text.clone() });
            }
        });
    }
}

/// Packed courses: those in the bundle, then those the player has fetched.
fn shelve(saves: Option<&std::path::Path>) {
    let own = crate::bundle::list("courses", ".fwcourse").into_iter().filter_map(|f| crate::bundle::course(&f));
    let mut fetched: Vec<PathBuf> = saves.and_then(|d| std::fs::read_dir(d.join("courses")).ok()).map_or(vec![], |all| {
        all.flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "fwcourse")).collect()
    });
    fetched.sort();
    for file in own.chain(fetched.into_iter().map(|f| Source::File(f.into()))) {
        if let Err(e) = fairwhirl_content::course::add(file) {
            error!("a course could not be read: {e}");
        }
    }
    if MOVED && !fairwhirl_content::course::settle(FIRST) {
        error!("{FIRST} is not in the bundle");
    }
}

/// Whether [`FIRST`] is the course in the app. The one that is part of the program is then fetched like all
/// others, from the page that this opens.
pub const MOVED: bool = false;
const FIRST: &str = "pebbly-beach";

enum Page {
    Player(Box<Profile>),
    Device(Box<Device>),
    Round(Option<Arc<Kept>>),
    Shot(u64, Box<RealShot>),
    /// A book of shots that goes with a player to another place.
    Book(PathBuf, PathBuf),
}

/// Files are written on a thread of their own, because waiting for a disk would be seen.
#[derive(Resource)]
pub struct Pen {
    tx: Mutex<Option<Sender<Page>>>,
    hand: Mutex<Option<JoinHandle<()>>>,
}

impl Pen {
    /// The shots of a player go along, behind whatever is still to be written.
    pub fn copy(&self, from: PathBuf, to: PathBuf) {
        if let Ok(Some(tx)) = self.tx.lock().as_deref() {
            _ = tx.send(Page::Book(from, to));
        }
    }
}

fn write(dir: &std::path::Path, rx: &Receiver<Page>) {
    let mut shelf = Shelf::default();
    while let Ok(first) = rx.recv() {
        // Only the newest state of each is worth writing.
        let (mut people, mut device, mut round) = (HashMap::<u64, Box<Profile>>::default(), None, None);
        for page in std::iter::once(first).chain(rx.try_iter()) {
            match page {
                Page::Player(p) => _ = people.insert(p.id, p),
                Page::Device(d) => device = Some(d),
                Page::Round(r) => round = Some(r),
                Page::Shot(who, s) => {
                    if let Err(e) = shelf.add(&roster::book(dir, who), &s) {
                        error!("could not save a shot: {e}");
                    }
                }
                Page::Book(from, to) => shelf.copy(&from, &to),
            }
        }
        // The round before the players it carries facts for, and gone only when they have them.
        if let Some(Err(e)) = round.as_ref().and_then(Option::as_deref).map(|k| kept::write(dir, k)) {
            error!("could not save the round: {e}");
        }
        for p in people.values() {
            if let Err(e) = roster::keep(dir, p) {
                error!("could not save {}: {e}", p.name);
            }
        }
        if let Some(Err(e)) = device.map(|d| roster::keep_device(dir, &d)) {
            error!("could not save the settings: {e}");
        }
        if matches!(round, Some(None)) {
            kept::remove(dir);
        }
    }
}

/// Hands over whatever changed, a moment later, and always on the way out.
fn keep(
    me: Res<Profile>,
    others: Res<Roster>,
    (line, left): (Res<Line>, Res<Unfinished>),
    round: Option<ResMut<Round>>,
    pen: Option<Res<Pen>>,
    time: Res<Time<Real>>,
    mut exit: MessageReader<AppExit>,
    mut due: Local<Option<f32>>,
    mut last: Local<HashMap<u64, Profile>>,
    mut device: Local<Option<Device>>,
) {
    let Some(pen) = pen else { return };
    if let Some(mut r) = round.filter(|r| !r.log.due.is_empty())
        && let Ok(Some(tx)) = pen.tx.lock().as_deref()
    {
        for (who, s) in r.log.due.drain(..) {
            _ = tx.send(Page::Shot(who, Box::new(s)));
        }
    }
    if due.is_none() && (me.is_changed() || others.is_changed() || line.is_changed() || left.is_changed()) {
        // The next frame: what was earned survives whatever happens next.
        *due = Some(0.0);
    }
    let leaving = exit.read().next().is_some();
    if let Some(t) = due.as_mut() {
        *t -= time.delta_secs();
        if *t <= 0.0 || leaving {
            *due = None;
            let Ok(tx) = pen.tx.lock() else { return };
            let send = |p| _ = tx.as_ref().map(|t| t.send(p));
            if left.is_changed() || leaving {
                send(Page::Round(left.0.clone()));
            }
            for p in others.all(&me).filter(|p| !p.guest) {
                if last.get(&p.id) != Some(p) {
                    last.insert(p.id, p.clone());
                    send(Page::Player(Box::new(p.clone())));
                }
            }
            let now = Device { settings: me.settings.clone(), last: me.id, line: line.0.clone(), course: line.1.clone() };
            if device.as_ref() != Some(&now) {
                send(Page::Device(Box::new(now.clone())));
                *device = Some(now);
            }
        }
    }
    if leaving {
        // Everything reaches the disk before the program ends.
        _ = pen.tx.lock().map(|mut t| t.take());
        if let Ok(Some(h)) = pen.hand.lock().map(|mut h| h.take()) {
            h.join().ok();
        }
    }
}
