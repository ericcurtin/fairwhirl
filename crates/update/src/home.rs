// SPDX-License-Identifier: Apache-2.0
//! Where this copy of the game is, and how another version takes its place.
//!
//! The program always has the same path, so shortcuts and what the system remembers about it stay
//! right. A folder such as `v0.1.32` beside it has everything else of a version, and its program
//! while another one is in place. An AppImage is one file; others lie hidden beside it.
//!
//! The first start of a new version is a trial: the program starts itself once more and watches.
//! If that one ends badly before the title, the old version comes back. On a Mac, where two
//! programs would show two pictures in the Dock, it comes back after two such starts.

use crate::{Fault, File, List, Result, Sum, Version, system};
use serde::{Deserialize, Serialize};
use std::{
    ffi::{OsStr, OsString},
    fs, io,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

/// The program in an app.
const APP: &str = "Contents/MacOS/fairwhirl";
/// Tells the one that plays that it is on trial.
const TRIAL: &str = "FAIRWHIRL_TRIAL";
/// Starts without a title, after which a version counts as broken.
const TRIES: u32 = 2;
/// So long may the first start take. Without a graphics driver it takes minutes.
const PATIENCE: Duration = Duration::from_secs(20 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A program among its files.
    Folder,
    /// One file that is everything.
    File,
    /// A folder that is everything, `Fairwhirl.app` of a Mac. Nothing in it may change by itself,
    /// because it is signed as a whole.
    App,
    /// One file that only the system can change, as on a phone. There is no way back to an older one.
    System,
}

#[derive(Clone, Debug)]
pub struct Home {
    pub program: PathBuf,
    pub kind: Kind,
    /// For notes and for downloads that are not finished.
    pub work: PathBuf,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    /// Complete and tested, takes its place at the next start.
    ready: Option<Version>,
    trial: Option<Trial>,
    /// Did not reach the title.
    bad: Vec<Version>,
    /// The number the system has for what is ready.
    session: i32,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Trial {
    new: Version,
    old: Version,
    starts: u32,
}

/// What the program does now.
#[derive(Debug, PartialEq, Eq)]
pub enum Begin {
    Play,
    /// Another one has played.
    Leave(i32),
}

/// Open while the game runs, so that no other one takes its files away.
static RUNNING: Mutex<Option<fs::File>> = Mutex::new(None);

/// Whether this is the first start of a new version.
pub fn on_trial() -> bool {
    std::env::var_os(TRIAL).is_some()
}

fn bare(program: &Path) -> Command {
    let mut c = Command::new(program);
    c.env_remove(TRIAL);
    // An AppImage that had to unpack itself has to do so again.
    if std::env::var_os("APPDIR").is_some_and(|d| d.to_string_lossy().contains("appimage_extracted")) {
        c.env("APPIMAGE_EXTRACT_AND_RUN", "1");
    }
    c
}

/// Starts a version of the game with what this one was started with.
fn command(program: &Path) -> Command {
    system::step_aside();
    let mut c = bare(program);
    c.args(std::env::args_os().skip(1));
    c
}

/// Ends this program and starts that one. Comes back if it cannot.
fn start(program: &Path) -> Begin {
    #[cfg(unix)]
    let failed = std::os::unix::process::CommandExt::exec(&mut command(program));
    #[cfg(not(unix))]
    let failed = match command(program).spawn() {
        Ok(_) => return Begin::Leave(0),
        Err(e) => e,
    };
    eprintln!("cannot start {}: {failed}", program.display());
    Begin::Play
}

/// Another one may hold it for the moment in which it tidies up. Nobody waits longer than that.
fn shared(f: &fs::File) -> bool {
    (0..20).any(|_| {
        f.try_lock_shared().is_ok() || {
            thread::sleep(Duration::from_millis(100));
            false
        }
    })
}

/// Each gets the name of the other in one step.
#[cfg(target_os = "macos")]
fn exchange(a: &Path, b: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let text = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap_or_default();
    let (a, b) = (text(a), text(b));
    // SAFETY: both end with a zero and live until it returns.
    unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) == 0 }
}
#[cfg(not(target_os = "macos"))]
fn exchange(_: &Path, _: &Path) -> bool {
    false
}

fn remove(p: &Path) -> io::Result<()> {
    let gone = if p.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) };
    gone.or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
}

/// `by` takes the place of `program`, which is kept as `aside`.
fn replace(program: &Path, aside: &Path, by: &Path) -> io::Result<()> {
    if !by.exists() {
        return Err(io::ErrorKind::NotFound.into());
    }
    fs::create_dir_all(aside.parent().unwrap_or(aside))?;
    remove(aside)?;
    if program.is_dir() && exchange(program, by) {
        return fs::rename(by, aside);
    }
    // This way there is always a program. Windows does not let go of one that runs, but renames it.
    if cfg!(unix) && fs::hard_link(program, aside).is_ok() {
        return fs::rename(by, program);
    }
    fs::rename(program, aside)?;
    fs::rename(by, program).inspect_err(|_| _ = fs::rename(aside, program))
}

/// A text that is either the old one or the new one, whatever happens.
fn write_whole(to: &Path, text: &[u8]) -> io::Result<()> {
    let new = to.with_extension("new");
    let mut f = fs::File::create(&new)?;
    io::Write::write_all(&mut f, text)?;
    f.sync_all()?;
    drop(f);
    fs::rename(new, to)
}

impl Home {
    /// This copy, if it came in one of our packages. `work` is a folder for this alone.
    pub fn find(work: PathBuf) -> Option<Self> {
        let (program, kind) = if cfg!(target_os = "linux") {
            (PathBuf::from(std::env::var_os("APPIMAGE")?).canonicalize().ok()?, Kind::File)
        } else if cfg!(windows) {
            (std::env::current_exe().ok()?, Kind::Folder)
        } else if cfg!(target_os = "macos") {
            let app = std::env::current_exe().ok()?.ancestors().nth(3)?.to_path_buf();
            app.extension().filter(|e| *e == "app")?;
            (app, Kind::App)
        } else {
            return None;
        };
        Some(Self { program, kind, work })
    }

    fn dir(&self) -> &Path {
        self.program.parent().unwrap_or(Path::new("."))
    }

    fn name(&self) -> &OsStr {
        self.program.file_name().unwrap_or_default()
    }

    /// What is started when `at` is the program, the app or another version of it.
    fn inner(&self, at: PathBuf) -> PathBuf {
        if self.kind == Kind::App { at.join(APP) } else { at }
    }

    /// The program itself, whose rights the next one gets.
    pub fn main(&self) -> PathBuf {
        self.inner(self.program.clone())
    }

    /// Everything of a version but the program in place.
    fn folder(&self, v: Version) -> PathBuf {
        self.dir().join(format!("v{v}"))
    }

    /// Where the program of a version is while another one is in place.
    pub fn spare(&self, v: Version) -> PathBuf {
        match self.kind {
            Kind::Folder => self.folder(v).join(self.name()),
            Kind::File | Kind::App => {
                let mut n = OsString::from(".");
                n.push(self.name());
                n.push(format!(".{v}"));
                self.dir().join(n)
            }
            Kind::System => self.program.clone(),
        }
    }

    /// Where a file of a new version goes.
    pub fn place(&self, v: Version, f: &File) -> PathBuf {
        match self.kind {
            Kind::App => self.spare(v).join(&f.path),
            _ if f.program => self.spare(v),
            _ => self.folder(v).join(&f.path),
        }
    }

    /// The same file of the version that runs, if there is one.
    pub fn have(&self, own: Version, f: &File) -> Option<PathBuf> {
        if self.kind == Kind::App {
            return Some(self.program.join(&f.path)).filter(|p| p.is_file());
        }
        if f.program {
            return Some(self.program.clone());
        }
        [self.folder(own).join(&f.path), self.dir().join(&f.path)].into_iter().find(|p| p.is_file())
    }

    /// Several copies can share the folder for notes.
    fn note(&self, what: &str) -> PathBuf {
        let own = Sum::of(self.program.as_os_str().as_encoded_bytes()).to_string();
        self.work.join(format!("{what}-{}.json", &own[..8]))
    }

    fn state(&self) -> State {
        fs::read(self.note("state")).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
    }

    fn save(&self, s: &State) -> io::Result<()> {
        fs::create_dir_all(&self.work)?;
        write_whole(&self.note("state"), &serde_json::to_vec(s)?)
    }

    /// Whether the game may change itself.
    pub fn writable(&self) -> Result {
        let f = self.dir().join(format!(".fairwhirl-{}", std::process::id()));
        fs::write(&f, "").and_then(|_| fs::remove_file(&f)).map_err(|_| Fault::Place(self.dir().into()))
    }

    /// Only one at a time may load.
    pub fn alone(&self) -> Result<fs::File> {
        fs::create_dir_all(&self.work)?;
        let f = fs::File::create(self.note("loading"))?;
        match f.try_lock() {
            Err(fs::TryLockError::WouldBlock) => Err(Fault::Busy),
            // Android knows no locks here, and no second copy either.
            _ => Ok(f),
        }
    }

    pub fn ready(&self) -> Option<Version> {
        self.state().ready.filter(|v| self.spare(*v).exists())
    }

    /// Versions that did not reach the title.
    pub fn bad(&self) -> Vec<Version> {
        self.state().bad
    }

    pub fn set_ready(&self, v: Version) -> Result {
        Ok(self.save(&State { ready: Some(v), ..self.state() })?)
    }

    /// The system has it and waits for a word.
    pub fn set_session(&self, v: Version, session: i32) -> Result {
        Ok(self.save(&State { ready: Some(v), session, ..self.state() })?)
    }

    pub fn session(&self) -> i32 {
        self.state().session
    }

    /// Takes away downloads that nobody needs any more.
    pub fn sweep(&self) {
        fs::remove_dir_all(self.work.join("blocks")).ok();
    }

    /// Takes away what there is of a version that is not complete.
    pub fn clear(&self, v: Version) -> Result {
        let mut s = self.state();
        if s.ready == Some(v) {
            s.ready = None;
            self.save(&s)?;
        }
        match self.kind {
            Kind::Folder if self.folder(v).exists() => fs::remove_dir_all(self.folder(v))?,
            Kind::File | Kind::App => remove(&self.spare(v))?,
            _ => {}
        }
        Ok(())
    }

    /// The first thing a program does. Changes over to a version that is ready, watches one that is
    /// on trial, or just lets the game be played.
    pub fn begin(&self, own: Version) -> Begin {
        if self.kind == Kind::System {
            return self.play();
        }
        let mut s = self.state();
        if let Some(t) = s.trial {
            if t.new == own {
                if on_trial() {
                    return self.play();
                }
                if t.starts >= TRIES {
                    return self.back(t);
                }
                s.trial = Some(Trial { starts: t.starts + 1, ..t });
                let noted = self.save(&s).is_ok();
                return if noted && self.kind != Kind::App { self.watch(t) } else { self.play() };
            }
            // It was cut off before the change, or somebody has installed another version.
            s.trial = None;
            s.ready = s.ready.or(Some(t.new).filter(|v| t.old == own && !s.bad.contains(v)));
            self.save(&s).ok();
        }
        match self.change(own) {
            Ok(true) => return start(&self.main()),
            Ok(false) => {}
            Err(e) => eprintln!("cannot change over: {e}"),
        }
        self.play()
    }

    /// The player has left the game in the usual way. Before the title that says nothing about it.
    pub fn left(&self) {
        let mut s = self.state();
        if let (Kind::App, Some(t)) = (self.kind, &mut s.trial) {
            t.starts = t.starts.saturating_sub(1);
            self.save(&s).ok();
        }
    }

    /// Puts the version that is ready in place of this one. False: there is none.
    pub fn change(&self, own: Version) -> Result<bool> {
        let mut s = self.state();
        let Some(new) = self.ready().filter(|v| *v > own && self.kind != Kind::System) else { return Ok(false) };
        (s.ready, s.trial) = (None, Some(Trial { new, old: own, starts: 0 }));
        self.save(&s)?;
        if let Err(e) = replace(&self.program, &self.spare(own), &self.spare(new)) {
            (s.ready, s.trial) = (Some(new), None);
            self.save(&s)?;
            return Err(e.into());
        }
        Ok(true)
    }

    fn play(&self) -> Begin {
        if let Ok(f) = fs::File::create(self.note("running"))
            && shared(&f)
            && let Ok(mut r) = RUNNING.lock()
        {
            *r = Some(f);
        }
        Begin::Play
    }

    fn watch(&self, t: Trial) -> Begin {
        let end = command(&self.main()).env(TRIAL, t.new.to_string()).spawn().and_then(|c| self.wait(c));
        let code = |s: ExitStatus| s.code().unwrap_or(1);
        let mut s = self.state();
        match end {
            Ok(e) if s.trial.is_none() => Begin::Leave(code(e)),
            // The player left while it was loading.
            Ok(e) if e.success() => {
                s.trial = Some(t);
                self.save(&s).ok();
                Begin::Leave(0)
            }
            _ => self.back(t),
        }
    }

    /// Until the one that plays has ended. If it hangs before the title it is ended.
    fn wait(&self, mut c: Child) -> io::Result<ExitStatus> {
        let begin = Instant::now();
        while begin.elapsed() < PATIENCE {
            if let Some(end) = c.try_wait()? {
                return Ok(end);
            }
            thread::sleep(Duration::from_millis(250));
        }
        if self.state().trial.is_some() {
            eprintln!("no title for {} minutes", PATIENCE.as_secs() / 60);
            c.kill()?;
        }
        c.wait()
    }

    /// The old version comes back.
    fn back(&self, t: Trial) -> Begin {
        eprintln!("{} did not reach the title, going back to {}", t.new, t.old);
        let mut s = self.state();
        s.trial = None;
        s.bad.push(t.new);
        let done = replace(&self.program, &self.spare(t.new), &self.spare(t.old));
        self.save(&s).ok();
        match done {
            Ok(()) => start(&self.main()),
            Err(e) => {
                eprintln!("cannot go back: {e}");
                self.play()
            }
        }
    }

    /// The title is there: this version works. The one before it can go.
    pub fn title(&self, own: Version) {
        let mut s = self.state();
        if self.kind == Kind::System {
            s.ready = s.ready.filter(|v| *v > own);
            self.save(&s).ok();
            return;
        }
        if s.trial.is_some_and(|t| t.new == own) {
            s.trial = None;
            s.bad.clear();
            if self.save(&s).is_err() {
                return;
            }
            system::tell(&self.program, own);
        }
        // Another copy that was open may have fetched this very version once more.
        s.ready = s.ready.filter(|v| *v > own);
        self.tidy(own, &s);
    }

    fn tidy(&self, own: Version, s: &State) {
        let Ok(mut running) = RUNNING.lock() else { return };
        // Another one may still read its files. Then they go another time.
        *running = None;
        let Ok(f) = fs::File::create(self.note("running")) else { return };
        if f.try_lock().is_ok() {
            let keep = |v: Version| v == own || Some(v) == s.ready;
            let hidden = format!(".{}.", self.name().to_string_lossy());
            for e in fs::read_dir(self.dir()).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let start = if self.kind == Kind::Folder { "v" } else { &hidden };
                let Some(v) = name.strip_prefix(start).and_then(|v| v.parse::<Version>().ok()) else { continue };
                if keep(v) {
                    // Its program is in place, so this may be all there was.
                    fs::remove_dir(e.path()).ok();
                } else {
                    remove(&e.path()).ok();
                }
            }
            // What the installer brought is not needed any more.
            if self.kind == Kind::Folder && self.folder(own).join("assets").exists() {
                fs::remove_dir_all(self.dir().join("assets")).ok();
            }
            f.unlock().ok();
        }
        if shared(&f) {
            *running = Some(f);
        }
    }

    /// Starts the game again, which changes over if a new version is ready. Call it last.
    pub fn again(&self) {
        RUNNING.lock().map(|mut r| *r = None).ok();
        start(&self.main());
    }

    /// Whether the new program starts at all here and is what it should be.
    pub fn test(&self, l: &List) -> Result {
        let bad = |s: String| Fault::Bad(format!("{} does not start: {s}", l.version));
        let mut c = bare(&self.inner(self.spare(l.version)));
        c.arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        // Another thread that starts something may hold the new file open for a moment.
        let mut child = (0..5)
            .find_map(|i| match c.spawn() {
                Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy && i < 4 => {
                    thread::sleep(Duration::from_millis(200));
                    None
                }
                r => Some(r),
            })
            .expect("the last one counts")
            .map_err(|e| bad(e.to_string()))?;
        for _ in 0..1200 {
            if let Some(end) = child.try_wait()? {
                let mut said = String::new();
                child.stdout.take().map(|o| io::Read::read_to_string(&mut io::Read::take(o, 1000), &mut said));
                let right = end.success() && said.trim() == l.version.to_string();
                return if right { Ok(()) } else { Err(bad(format!("{end}, it said {said:?}"))) };
            }
            thread::sleep(Duration::from_millis(100));
        }
        child.kill().ok();
        child.wait().ok();
        Err(bad("nothing happened for two minutes".into()))
    }
}
