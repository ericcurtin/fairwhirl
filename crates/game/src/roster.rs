// SPDX-License-Identifier: Apache-2.0
//! Everybody who plays on this device, one file each.
//!
//! `device.json` holds what the device shares: picture, sound and launch
//! monitor. `players/<id>.json` holds one person, so a damaged file costs
//! nobody else anything. The single save of the first version becomes the
//! first player and is left where it was.

use crate::{
    app::{KEPT, Profile, Settings},
    save::{self, Loaded},
};
use bevy::prelude::Resource;
use fairwhirl_content::Course;
use fairwhirl_core::{names, progress::Day, round::Putting};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The end of an exported player's file name.
pub const EXPORT: &str = "fairwhirl";
/// The first player gets this number, so a move that was cut short can run again.
const FIRST: u64 = 1;

/// Everybody but the one in play.
#[derive(Resource, Clone, Debug, Default)]
pub struct Roster {
    pub others: Vec<Profile>,
}

/// What the device keeps.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Device {
    pub settings: Settings,
    /// In play when the game was closed.
    pub last: u64,
    /// The last line-up.
    pub line: Vec<u64>,
    /// The id of the last course.
    pub course: String,
}

/// A number nobody has yet.
pub fn fresh(taken: impl Fn(u64) -> bool) -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let mut r = fairwhirl_core::Rng::new(now ^ (std::process::id() as u64) << 40);
    loop {
        let id = r.next_u64() >> 11;
        if id > 999 && !taken(id) {
            return id;
        }
    }
}

impl Roster {
    /// Everybody, with the one in play first.
    pub fn all<'a>(&'a self, me: &'a Profile) -> impl Iterator<Item = &'a Profile> + Clone {
        std::iter::once(me).chain(&self.others)
    }
    pub fn find<'a>(&'a self, me: &'a Profile, id: u64) -> Option<&'a Profile> {
        self.all(me).find(|p| p.id == id)
    }
    pub fn edit<'a>(&'a mut self, me: &'a mut Profile, id: u64) -> Option<&'a mut Profile> {
        if me.id == id { Some(me) } else { self.others.iter_mut().find(|p| p.id == id) }
    }
    /// Those who can be picked, last played first.
    pub fn list<'a>(&'a self, me: &'a Profile) -> Vec<&'a Profile> {
        let mut v: Vec<_> = self.all(me).filter(|p| !p.guest && p.gone.is_none() && !p.name.is_empty()).collect();
        v.sort_by(|a, b| b.last.cmp(&a.last).then_with(|| a.name.cmp(&b.name)));
        v
    }
    /// Deleted, but still to be had back.
    pub fn gone<'a>(&'a self, me: &'a Profile) -> Vec<&'a Profile> {
        self.all(me).filter(|p| p.gone.is_some()).collect()
    }
    /// Names in use by anyone but `id`.
    pub fn names<'a>(&'a self, me: &'a Profile, id: u64) -> impl Iterator<Item = &'a str> + Clone {
        self.all(me).filter(move |p| p.id != id && !p.guest && p.gone.is_none()).map(|p| p.name.as_str())
    }

    /// Puts someone else in play. The device's settings stay as they are.
    pub fn turn_to(&mut self, me: &mut Profile, id: u64) -> bool {
        let Some(i) = self.others.iter().position(|p| p.id == id).filter(|_| me.id != id) else { return false };
        let mut next = self.others.swap_remove(i);
        let own = std::mem::replace(&mut next.settings, me.settings.clone());
        next.settings.own(&own);
        self.others.push(std::mem::replace(me, next));
        true
    }

    /// Adds someone and gives them a number.
    pub fn add(&mut self, me: &Profile, mut p: Profile) -> u64 {
        p.id = fresh(|id| self.find(me, id).is_some());
        let id = p.id;
        self.others.push(p);
        id
    }

    /// Someone who leaves no trace.
    pub fn guest(&mut self, me: &Profile, golfer: &str) -> u64 {
        let n = self.all(me).filter(|p| p.guest).count();
        let name = if n == 0 { "Guest".to_string() } else { format!("Guest {}", n + 1) };
        let colour = (self.all(me).count() % crate::app::CREW.len()) as u8;
        let mut p = Profile { name, colour, golfer: golfer.into(), guest: true, taught: true, ..Default::default() };
        p.settings.own(&me.settings);
        p.settings.putting_real = Some(Putting::None);
        self.add(me, p)
    }

    /// Takes someone off the lists. If they were in play, the last player takes over.
    pub fn delete(&mut self, me: &mut Profile, id: u64, today: Day) {
        if let Some(p) = self.edit(me, id) {
            p.gone = Some(today);
        }
        if me.id == id {
            let next = self.list(me).first().map(|p| p.id);
            let next = next.unwrap_or_else(|| self.add(me, Profile { golfer: me.golfer.clone(), ..Default::default() }));
            self.turn_to(me, next);
        }
    }
    pub fn restore(&mut self, me: &mut Profile, id: u64) {
        let Some(name) = self.find(me, id).map(|p| names::free(&p.name, self.names(me, id))) else { return };
        if let Some(p) = self.edit(me, id) {
            (p.gone, p.name) = (None, name);
        }
    }
}

fn file(dir: &Path, id: u64) -> PathBuf {
    dir.join("players").join(format!("{id:016x}.json"))
}

/// The book of their real shots.
pub fn book(dir: &Path, id: u64) -> PathBuf {
    file(dir, id).with_extension("shots")
}

/// Where it goes beside an exported player.
pub fn book_beside(player: &Path) -> PathBuf {
    player.with_extension(format!("{EXPORT}-shots"))
}

fn write(dir: &Path, p: &Profile) -> std::io::Result<()> {
    save::store(&file(dir, p.id), p)
}

/// Writes one player. Guests and people who never began leave no file.
pub fn keep(dir: &Path, p: &Profile) -> std::io::Result<()> {
    if p.guest || p.id == 0 || p.blank() { Ok(()) } else { write(dir, p) }
}

pub fn keep_device(dir: &Path, d: &Device) -> std::io::Result<()> {
    save::store(&dir.join("device.json"), d)
}

/// What reading found: who is in play, the rest, the line-up, and what to tell the player.
pub struct Found {
    pub me: Profile,
    pub roster: Roster,
    pub line: Vec<u64>,
    pub course: String,
    pub notes: Vec<String>,
    /// Off when the files are from a newer version.
    pub keep: bool,
}

/// What belongs to this device, or how it starts.
pub fn device(dir: &Path) -> Device {
    match save::load::<Device>(&dir.join("device.json")) {
        Loaded::Good(d) | Loaded::Restored(d) => d,
        _ => Device::default(),
    }
}

pub fn read(dir: &Path, today: Day) -> Found {
    let mut notes = Vec::new();
    let mut keep = true;
    let mut all: Vec<Profile> = Vec::new();
    // Every number with a file, or with only its spare copy left.
    let mut ids: Vec<u64> = std::fs::read_dir(dir.join("players"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let stem = name.strip_suffix(".json").or(name.strip_suffix(".json.bak"))?;
            u64::from_str_radix(stem, 16).ok().filter(|_| stem.len() == 16)
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let had = !ids.is_empty();
    for id in ids {
        let path = file(dir, id);
        match save::load::<Profile>(&path) {
            Loaded::Good(p) => all.push(Profile { id, ..p }),
            Loaded::Restored(p) => {
                notes.push(format!("{}'s save was damaged. The last good copy is in use.", p.called()));
                all.push(Profile { id, ..p });
            }
            Loaded::Damaged => {
                notes.push("One player's save could not be read. It was set aside, and the others are fine.".into());
                // Out of the way, so it is neither read again nor written over.
                for end in ["", ".bak"] {
                    let from = PathBuf::from(format!("{}{end}", path.display()));
                    std::fs::rename(&from, format!("{}{end}.damaged", path.display())).ok();
                }
            }
            Loaded::Newer => notes.push("One player's save is from a newer version and was left alone.".into()),
            Loaded::New => {}
        }
    }
    let mut device = Device::default();
    let mut first = false;
    match save::load::<Device>(&dir.join("device.json")) {
        Loaded::Good(d) | Loaded::Restored(d) => device = d,
        Loaded::Newer => {
            keep = false;
            notes.push("Your settings are from a newer version. Nothing will be saved.".into());
        }
        Loaded::Damaged => notes.push("The settings could not be read and are back to normal.".into()),
        Loaded::New => first = true,
    }
    // The single save of the first version.
    let old = dir.join("save.json");
    if first && !had {
        match save::load::<Profile>(&old) {
            Loaded::Good(p) | Loaded::Restored(p) => {
                device = Device { settings: p.settings.clone(), last: FIRST, line: vec![FIRST], ..Device::default() };
                let p = Profile { id: FIRST, ..p };
                match write(dir, &p).and_then(|_| keep_device(dir, &device)) {
                    Ok(()) => {}
                    Err(e) => notes.push(format!("Your save could not be moved: {e}")),
                }
                all.push(p);
            }
            Loaded::Damaged => notes.push("Your save could not be read. It was kept beside the new one.".into()),
            Loaded::Newer => notes.push("Your old save is from a newer version and was left alone.".into()),
            Loaded::New => {}
        }
    }
    // Really gone after a month.
    if keep {
        all.retain(|p| {
            let over = p.gone.is_some_and(|d| today - d > KEPT);
            if over {
                for end in ["", ".bak"] {
                    std::fs::remove_file(format!("{}{end}", file(dir, p.id).display())).ok();
                }
                std::fs::remove_file(book(dir, p.id)).ok();
            }
            !over
        });
    }
    let pick = all.iter().position(|p| p.id == device.last && p.gone.is_none());
    let pick = pick.or_else(|| (0..all.len()).filter(|i| all[*i].gone.is_none()).max_by_key(|i| all[*i].last));
    let mut me = match pick {
        Some(i) => all.swap_remove(i),
        None => Profile { id: fresh(|id| all.iter().any(|p| p.id == id)), ..Default::default() },
    };
    me.progress.move_records();
    all.iter_mut().for_each(|p| p.progress.move_records());
    for p in all.iter_mut().chain([&mut me]) {
        p.settings.part_putting(device.settings.sensor);
    }
    device.settings.part_putting(device.settings.sensor);
    let own = std::mem::replace(&mut me.settings, device.settings.clone());
    if pick.is_some() {
        me.settings.own(&own);
    }
    Found { me, roster: Roster { others: all }, line: device.line, course: device.course, notes, keep }
}

/// Where players are written to and looked for: the usual folders, then our own.
pub fn folders(dir: Option<&Path>) -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    let mut v: Vec<PathBuf> = home
        .into_iter()
        .filter(|_| cfg!(not(any(target_os = "android", target_os = "ios"))))
        .flat_map(|h| ["Documents", "Downloads", "Desktop"].map(|d| h.join(d)))
        .filter(|d| d.is_dir())
        .collect();
    v.extend(dir.map(|d| d.join("exports")));
    v
}

/// Writes a player to a file of its own and says where.
pub fn export(to: &Path, p: &Profile) -> std::io::Result<PathBuf> {
    let safe: String = p.called().chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let path = to.join(format!("{safe}.{EXPORT}"));
    save::store(&path, p)?;
    // A spare copy is of no use here.
    std::fs::remove_file(format!("{}.bak", path.display())).ok();
    Ok(path)
}

/// Exported players found in the usual folders, newest first.
pub fn exports(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = dirs
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|d| d.flatten())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == EXPORT))
        .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p)))
        .collect();
    v.sort_by(|a, b| b.cmp(a));
    v.into_iter().map(|x| x.1).take(8).collect()
}

/// Brings the records of an older version up to date.
pub fn mend(p: &mut Profile, courses: &[Course]) {
    p.progress.move_records();
    let bests = &mut p.progress.bests;
    // A book without courses is from a version that did not keep one.
    if !bests.air && bests.screen.courses.is_empty() && bests.sensor.courses.is_empty() {
        for past in p.history.iter().rev() {
            if let Some(c) = courses.iter().find(|c| c.id == past.course) {
                let pars: Vec<u32> = c.holes.iter().map(|h| h.par).collect();
                bests.adopt(&c.id, &pars, &past.card, past.sensor);
            }
        }
    }
    bests.renew();
}

impl Roster {
    /// Adds the player in a file as somebody new, so nobody here is written over.
    pub fn import(&mut self, me: &Profile, path: &Path) -> Result<(String, u64), &'static str> {
        const BAD: &str = "That file is not a Fairwhirl player.";
        if path.metadata().map_err(|_| "That file could not be opened.")?.len() > 40_000_000 {
            return Err(BAD);
        }
        match save::read_only::<Profile>(path) {
            Loaded::Good(mut p) if !p.blank() => {
                mend(&mut p, &fairwhirl_content::courses());
                p.settings.part_putting(p.settings.sensor);
                p.name = names::free(&p.name, self.names(me, 0));
                (p.gone, p.guest) = (None, false);
                let name = p.name.clone();
                let id = self.add(me, p);
                Ok((name, id))
            }
            Loaded::Newer => Err("That player is from a newer version of the game."),
            _ => Err(BAD),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Past, SensorKind};
    use fairwhirl_core::{round::PuttRule, units::Units};

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fairwhirl-roster-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn person(name: &str, xp: u64) -> Profile {
        let mut p = Profile { name: name.into(), ..Default::default() };
        p.progress.xp = xp;
        p
    }

    /// A save as the first version wrote it, with one round in the old form.
    fn old_save(d: &Path) {
        let body = r#"{"progress":PROGRESS,"settings":{"units":"Metres","left_handed":true,"music":0.1},"golfer":"saige","taught":true,"rounds":9,"history":[[20400,"porto-velara","saige",{"holes":[{"par":4,"score":3,"putts":1,"penalties":0,"gir":true,"fairway":true,"putting":"None"}]}]]}"#;
        let progress = r#"{"xp":4321,"records":{"longest_drive":251.5,"longest_hole_out":0.0,"closest_pin":null,"fastest_ball":0.0,"best_rounds":{}}}"#;
        let body = body.replace("PROGRESS", progress);
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        save::store(&d.join("save.json"), &v).unwrap();
    }

    #[test]
    fn the_old_save_becomes_the_first_player() {
        let d = dir("move");
        old_save(&d);
        for round in 0..3 {
            let f = read(&d, 20500);
            assert!(f.notes.is_empty(), "{:?}", f.notes);
            assert_eq!((f.me.id, f.me.progress.xp, f.me.rounds, f.me.golfer.as_str()), (1, 4321, 9, "saige"));
            assert_eq!(f.me.progress.bests.screen.drive, Some(251.5));
            assert_eq!((f.me.settings.units, f.me.settings.left_handed, f.me.settings.music), (Units::Metres, true, 0.1));
            assert_eq!((f.me.history.len(), f.me.history[0].card.holes[0].score), (1, 3));
            assert!(f.me.name.is_empty() && f.roster.others.is_empty(), "the name is asked for");
            if round == 1 {
                // As if it had stopped between the two files.
                std::fs::remove_file(d.join("device.json")).unwrap();
                keep_device(&d, &Device { settings: f.me.settings.clone(), last: 1, ..Device::default() }).unwrap();
            }
        }
        assert!(d.join("save.json").exists(), "the old file stays");
    }

    #[test]
    fn old_scores_are_put_aside_once_and_kept() {
        let courses = fairwhirl_content::courses();
        let c = &courses[0];
        let hole = |h: &fairwhirl_content::course::Hole| {
            let r = format!(
                r#"{{"par":{},"score":{},"putts":1,"penalties":0,"gir":true,"fairway":true,"putting":"None"}}"#,
                h.par, h.par
            );
            serde_json::from_str(&r).unwrap()
        };
        let card = fairwhirl_core::round::Card { holes: c.holes.iter().map(hole).collect() };
        let mut p = person("Sam", 5);
        p.progress.bests.air = false;
        p.history = vec![Past { day: 1, course: c.id.clone(), golfer: "juno".into(), card, sensor: false, help: None }];
        mend(&mut p, &courses);
        let par: u32 = c.holes.iter().map(|h| h.par).sum();
        let before = |p: &Profile| p.progress.bests.before.as_ref().map(|b| b.courses[&c.id].round["none"]);
        assert_eq!((before(&p), p.progress.bests.screen.courses.len()), (Some(par), 0));
        let once = p.clone();
        mend(&mut p, &courses);
        assert_eq!(p, once);
        // Through a file of an older version, as another device would bring it.
        let d = dir("before");
        let mut old = once.clone();
        old.progress.bests = Default::default();
        old.progress.bests.air = false;
        save::store(&d.join("sam.json"), &old).unwrap();
        let mut r = Roster::default();
        r.import(&person("Eric", 1), &d.join("sam.json")).unwrap();
        assert_eq!(before(&r.others[0]), Some(par));
    }

    #[cfg(feature = "upright")]
    #[test]
    fn an_old_save_is_upright_unless_somebody_chose() {
        use crate::turn::{Hold, Way, way};
        let d = dir("hold");
        old_save(&d);
        assert_eq!(read(&d, 1).me.settings.hold, Hold::Auto, "from before there was a device file");
        for (saved, want) in
            [("{}", Way::Upright), (r#"{"hold":"Auto"}"#, Way::Upright), (r#"{"hold":"Sideways"}"#, Way::Sideways)]
        {
            let body = format!(r#"{{"settings":{saved},"last":1}}"#);
            save::store(&d.join("device.json"), &serde_json::from_str::<serde_json::Value>(&body).unwrap()).unwrap();
            // The very first picture on Android, and the game itself.
            for hold in [device(&d).settings.hold, read(&d, 1).me.settings.hold] {
                assert_eq!(way(hold, false, false), want, "{saved}");
            }
        }
    }

    #[test]
    fn a_move_cut_short_runs_again() {
        let d = dir("short");
        old_save(&d);
        read(&d, 1);
        std::fs::remove_file(d.join("device.json")).unwrap();
        let f = read(&d, 1);
        assert_eq!((f.me.progress.xp, f.roster.others.len()), (4321, 0));
        assert!(f.me.settings.left_handed);
    }

    #[test]
    fn a_damaged_player_costs_nobody_else() {
        let d = dir("damage");
        for (i, n) in ["Sam", "Eric", "Mia"].iter().enumerate() {
            keep(&d, &Profile { id: 1000 + i as u64, last: i as i64, ..person(n, 10 + i as u64) }).unwrap();
        }
        std::fs::write(file(&d, 1001), "junk").unwrap();
        let f = read(&d, 1);
        assert_eq!(f.notes.len(), 1);
        let names: Vec<_> = f.roster.list(&f.me).iter().map(|p| p.name.clone()).collect();
        assert_eq!(names, ["Mia", "Sam"]);
        assert!(read(&d, 1).notes.is_empty(), "said once");
        // With a spare copy nothing is lost at all.
        keep(&d, &Profile { id: 1000, ..person("Sam", 99) }).unwrap();
        std::fs::write(file(&d, 1000), "junk").unwrap();
        let f = read(&d, 1);
        assert_eq!(f.roster.find(&f.me, 1000).unwrap().progress.xp, 10);
    }

    #[test]
    fn turns_keep_people_apart_and_the_device_the_same() {
        let mut me = person("Eric", 100);
        me.id = 7;
        me.settings.music = 0.3;
        let mut r = Roster::default();
        let mut sam = person("Sam", 5);
        (sam.settings.left_handed, sam.settings.music) = (true, 0.9);
        let sam = r.add(&me, sam);
        assert!(r.turn_to(&mut me, sam));
        assert_eq!((me.name.as_str(), me.settings.left_handed, me.settings.music), ("Sam", true, 0.3));
        me.progress.xp += 50;
        me.settings.music = 0.4;
        assert!(r.turn_to(&mut me, 7) && !r.turn_to(&mut me, 7) && !r.turn_to(&mut me, 12345));
        assert_eq!((me.name.as_str(), me.progress.xp, me.settings.left_handed, me.settings.music), ("Eric", 100, false, 0.4));
        assert_eq!(r.find(&me, sam).unwrap().progress.xp, 55);
    }

    #[test]
    fn deleting_can_be_undone_for_a_month() {
        let d = dir("gone");
        let mut me = Profile { id: 50, last: 9, ..person("Eric", 1) };
        let mut r = Roster::default();
        let sam = r.add(&me, person("Sam", 77));
        r.delete(&mut me, 50, 100);
        assert_eq!((me.name.as_str(), r.list(&me).len(), r.gone(&me).len()), ("Sam", 1, 1));
        r.delete(&mut me, sam, 100);
        assert!(me.blank() && r.list(&me).is_empty(), "a new face is in play");
        for p in r.all(&me) {
            keep(&d, p).unwrap();
        }
        let mut f = read(&d, 100 + KEPT);
        assert_eq!(f.roster.gone(&f.me).len(), 2);
        // Someone new took the name in the meantime.
        f.roster.add(&f.me, person("SAM", 1));
        f.roster.restore(&mut f.me, sam);
        let back = f.roster.find(&f.me, sam).unwrap();
        assert_eq!((back.progress.xp, back.name.as_str()), (77, "Sam 2"));
        assert!(read(&d, 101 + KEPT).roster.gone(&f.me).is_empty());
        assert!(!file(&d, 50).exists());
    }

    #[test]
    fn moving_a_player_to_another_device() {
        let d = dir("export");
        let mut p = person("Zo\u{eb} / ..", 640);
        p.history.push(Past {
            day: 3,
            course: "c".into(),
            golfer: "juno".into(),
            card: Default::default(),
            sensor: true,
            help: None,
        });
        let path = export(&d, &p).unwrap();
        assert_eq!(path.parent().unwrap(), d);
        assert_eq!(exports(std::slice::from_ref(&d)), std::slice::from_ref(&path));
        let me = Profile { id: 5, ..person("ZO\u{cb} / ..", 3) };
        let mut r = Roster::default();
        assert_eq!(r.import(&me, &path).unwrap().0, "Zo\u{eb} / .. 2");
        assert_eq!((r.others[0].progress.xp, r.others[0].history.len()), (640, 1));
        std::fs::write(d.join("x.fairwhirl"), "hello").unwrap();
        assert!(r.import(&me, &d.join("x.fairwhirl")).is_err() && r.import(&me, &d.join("none")).is_err());
        assert_eq!(r.others.len(), 1);
    }

    #[test]
    fn guests_leave_nothing() {
        let d = dir("guest");
        let me = person("Eric", 1);
        let mut r = Roster::default();
        let g = r.guest(&me, "juno");
        r.guest(&me, "juno");
        assert_eq!((r.others[0].name.as_str(), r.others[1].name.as_str()), ("Guest", "Guest 2"));
        r.others[0].progress.xp = 900;
        keep(&d, r.find(&me, g).unwrap()).unwrap();
        assert!(!d.join("players").exists());
        assert!(!r.list(&me).iter().any(|p| p.guest));
    }

    /// There was one putting rule for real balls and for the screen. With a monitor there everybody begins once with
    /// putts that are added, and has the screen back as it was meant.
    #[test]
    fn one_putting_rule_becomes_two() {
        let d = dir("two-rules");
        let put = |id: u64, putting: Putting, sensor: SensorKind| {
            let mut p = Profile { id, name: format!("P{id}"), taught: true, ..Default::default() };
            p.settings.rule.putting = putting;
            let mut v = serde_json::to_value(&p).unwrap();
            v["settings"].as_object_mut().unwrap().remove("putting_real").expect("a line of its own");
            save::store(&file(&d, id), &v).unwrap();
            let mut v = serde_json::to_value(Device { last: 1, ..Default::default() }).unwrap();
            v["settings"].as_object_mut().unwrap().remove("putting_real");
            v["settings"]["sensor"] = serde_json::to_value(sensor).unwrap();
            save::store(&d.join("device.json"), &v).unwrap();
        };
        let two = |found: &Found, id: u64| {
            let s = &found.roster.find(&found.me, id).expect("there").settings;
            (s.rule_with(true).putting, s.rule_with(false).putting)
        };
        let (auto, screen, gimme) = (Putting::None, Putting::OnScreen, Putting::Gimme(3.0));
        for (sensor, was, want) in [
            (SensorKind::OpenConnect, Putting::None, screen),
            (SensorKind::OpenConnect, Putting::Real, screen),
            (SensorKind::OpenConnect, screen, screen),
            (SensorKind::OpenConnect, gimme, gimme),
            // Without a monitor nobody but the player can have chosen it.
            (SensorKind::Off, Putting::None, Putting::None),
            (SensorKind::Off, screen, screen),
        ] {
            put(1, was, sensor);
            put(2, was, sensor);
            let mut found = read(&d, 100);
            assert_eq!([two(&found, 1), two(&found, 2)], [(auto, want); 2], "{sensor:?} {was:?}");
            // From then on it is theirs.
            let rule = PuttRule { putting: Putting::Real, ..found.me.settings.rule_with(true) };
            found.me.settings.choose(rule, true);
            keep(&d, &found.me).unwrap();
            assert_eq!(two(&read(&d, 100), 1), (Putting::Real, want), "{sensor:?} {was:?}");
        }
        std::fs::remove_dir_all(&d).ok();
    }
}
