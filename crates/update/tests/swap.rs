// SPDX-License-Identifier: Apache-2.0
//! Whole updates, start by start. This program plays the game: copies of it with a version and a
//! temper at their end install each other, fail and come back.

mod server;

use fairwhirl_update::{Begin, Control, Home, Updater, Version, Web, home::Kind};
use server::{Server, folder, noise};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, exit},
    sync::atomic::{AtomicU32, Ordering::Relaxed},
    thread,
    time::Duration,
};

const MAIN: &str = "Contents/MacOS/fairwhirl";
const PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>io.github.ericcurtin.fairwhirl.test</string>
<key>CFBundleExecutable</key><string>fairwhirl</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>
"#;
const MARK: &str = "\nI am version ";
/// Takes a while to fetch.
const LONG: &str = "0.1.7";
/// Goes up with everything that gets done.
static MOVED: AtomicU32 = AtomicU32::new(0);

fn main() {
    let own = env::current_exe().unwrap();
    let mut all = fs::read(&own).unwrap();
    // An app has its name beside the program, or its signature would break.
    if let Ok(beside) = fs::read(own.with_file_name("../Resources/i-am.txt")) {
        all = beside;
    }
    if let Some((version, temper)) =
        std::str::from_utf8(&all[all.len() - 40..]).ok().and_then(|t| t.split_once(MARK)?.1.trim_end().split_once(' '))
    {
        game(version, temper, own);
    }
    // Whatever goes wrong here must not hold up anybody for hours. How long all of it takes says
    // nothing: other work may need the computer.
    thread::spawn(|| {
        let mut last = 0;
        loop {
            thread::sleep(Duration::from_secs(900));
            let now = MOVED.load(Relaxed);
            if now == last {
                eprintln!("nothing has moved for too long");
                exit(1);
            }
            last = now;
        }
    });
    for kind in [Kind::Folder, Kind::File, Kind::App] {
        // An AppImage and an app change over in a way that only works where programs that run can be
        // replaced. On a Mac a program with something at its end has a broken signature.
        if if cfg!(target_os = "macos") { kind == Kind::App } else { kind == Kind::Folder || cfg!(unix) } {
            updates(kind);
            println!("updates of a {kind:?}: ok");
        }
    }
}

fn game(version: &str, temper: &str, own: PathBuf) {
    if env::args().any(|a| a == "--version") {
        if temper == "mute" {
            exit(3);
        }
        println!("{version}");
        exit(0);
    }
    let get = |k: &str| env::var(k).unwrap();
    let say = |s: &str| {
        let mut f = fs::OpenOptions::new().append(true).create(true).open(get("T_LOG")).unwrap();
        writeln!(f, "{version} {s}").unwrap();
    };
    let (program, kind) = match &*get("T_KIND") {
        "File" => (own, Kind::File),
        "App" => (own.ancestors().nth(3).unwrap().into(), Kind::App),
        _ => (own, Kind::Folder),
    };
    let home = Home { program, kind, work: get("T_WORK").into() };
    let v: Version = version.parse().unwrap();
    if let Begin::Leave(code) = home.begin(v) {
        exit(code);
    }
    assert_eq!(env::args().nth(1).as_deref(), Some("--an-option"));
    match temper {
        "crash" => {
            say("crashes");
            exit(101)
        }
        "hang" => {
            say("hangs");
            while !Path::new(&get("T_GO")).exists() {
                thread::sleep(Duration::from_millis(20));
            }
            exit(9)
        }
        "early" if !Path::new(&get("T_STAY")).exists() => {
            say("is left early");
            home.left();
            exit(0)
        }
        _ => {}
    }
    home.title(v);
    say("shows the title");
    let u = Updater {
        web: Web::trusting(fs::read(get("T_CERT")).unwrap()),
        releases: get("T_FROM"),
        keys: vec![get("T_KEY").leak()],
        package: "test".into(),
        own: v,
    };
    match u.look(&home.bad()) {
        Ok(None) => {}
        Ok(Some(n)) => match u.load(&n, &home, &Control::default()) {
            Ok(()) => say(&format!("has loaded {}", n.version)),
            Err(e) => say(&format!("refuses {}: {}", n.version, e.to_string().split(':').next().unwrap())),
        },
        Err(e) => say(&e.to_string()),
    }
    exit(7)
}

/// This program without what only a debugger reads. That is most of it, and packing and comparing it
/// for every release takes minutes. Without the tool it is as it is.
fn small() -> Vec<u8> {
    let (own, to) = (env::current_exe().unwrap(), folder("small").join("game"));
    if cfg!(target_os = "linux") && Command::new("strip").arg("-o").arg(&to).arg(&own).status().is_ok_and(|s| s.success()) {
        return fs::read(to).unwrap();
    }
    fs::read(own).unwrap()
}

struct Player {
    server: Server,
    dir: PathBuf,
    kind: Kind,
    program: PathBuf,
    /// What every version of the program begins with.
    game: Vec<u8>,
}

impl Player {
    /// The package of a version, as a file or as a folder.
    fn package(&self, version: &str, temper: &str) -> PathBuf {
        let d = folder(&format!("{:?}-{version}", self.kind));
        let mut all = self.game.clone();
        let more = if version == LONG { noise(3_000_000, 7) } else { vec![] };
        // Always as long, so that it can be found.
        let name = format!("{:>40}", format!("{MARK}{version} {temper}"));
        if self.kind == Kind::App {
            let inner = d.join("Fairwhirl.app/Contents");
            for (path, b) in [
                ("MacOS/fairwhirl", all),
                ("Resources/i-am.txt", name.into_bytes()),
                ("Resources/assets/more.bin", more),
                ("Resources/assets/day.jpg", noise(500_000, 1)),
                ("Info.plist", PLIST.into()),
            ] {
                fs::create_dir_all(inner.join(path).parent().unwrap()).unwrap();
                fs::write(inner.join(path), b).unwrap();
            }
            let app = d.join("Fairwhirl.app");
            #[cfg(unix)]
            fs::set_permissions(app.join(MAIN), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
            if cfg!(target_os = "macos") {
                let done = Command::new("codesign").args(["--force", "--sign", "-"]).arg(&app).status().unwrap();
                assert!(done.success());
            }
            return app;
        }
        all.extend(more);
        all.extend(name.bytes());
        fs::write(d.join("fairwhirl.exe"), &all).unwrap();
        if self.kind == Kind::File {
            return d.join("fairwhirl.exe");
        }
        fs::create_dir_all(d.join("assets/sky")).unwrap();
        fs::write(d.join("assets/sky/day.jpg"), noise(500_000, 1)).unwrap();
        fs::write(d.join("assets/version.txt"), version).unwrap();
        d
    }

    fn publish(&self, version: &str, temper: &str) {
        self.server.publish(version, &self.package(version, temper));
        MOVED.fetch_add(1, Relaxed);
    }

    fn command(&self) -> Command {
        let mut c = Command::new(if self.kind == Kind::App { self.program.join(MAIN) } else { self.program.clone() });
        c.arg("--an-option").env("T_LOG", self.dir.join("log")).env("T_WORK", self.dir.join("work"));
        c.env("T_KIND", format!("{:?}", self.kind))
            .env("T_GO", self.dir.join("go"))
            .env("T_STAY", self.dir.join("stay"))
            .env("T_CERT", self.dir.join("cert"));
        c.env("T_FROM", self.server.releases()).env("T_KEY", self.server.key.public());
        c
    }

    fn log(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("log")).unwrap_or_default().lines().map(String::from).collect()
    }

    /// Starts the game once. What was written down until it ended.
    fn start(&self) -> Vec<String> {
        fs::remove_file(self.dir.join("log")).ok();
        let end = self.command().status().unwrap();
        MOVED.fetch_add(1, Relaxed);
        // On Windows the first program leaves when the next one has started.
        for _ in 0..200 {
            let l = self.log();
            if end.code() == Some(7) || !cfg!(windows) || l.last().is_some_and(|l| l.contains("title") || l.contains("early")) {
                thread::sleep(Duration::from_millis(if cfg!(windows) { 1500 } else { 0 }));
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        self.log()
    }

    /// Waits until no game runs any more: each holds this file while it does.
    fn all_gone(&self) {
        let notes = fs::read_dir(self.dir.join("work")).unwrap().map(|e| e.unwrap().path());
        let held = notes.into_iter().find(|p| p.file_name().unwrap().to_string_lossy().starts_with("running")).unwrap();
        while fs::File::open(&held).unwrap().try_lock().is_err() {
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn names(&self) -> Vec<String> {
        let mut v: Vec<_> =
            fs::read_dir(self.dir.join("game")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    }
}

fn updates(kind: Kind) {
    let step = |s: &str| println!("{kind:?}: {s}");
    let server = Server::new(&format!("swap-{kind:?}"));
    let dir = folder(&format!("player-{kind:?}"));
    fs::write(dir.join("cert"), &server.cert).unwrap();
    // A name of the player's own.
    let program = dir.join("game").join(match kind {
        Kind::File => "My golf (1).exe",
        Kind::App => "My golf.app",
        _ => "fairwhirl.exe",
    });
    let p = Player { server, dir, kind, program, game: small() };
    p.publish("0.1.1", "good");
    let first = p.package("0.1.1", "good");
    if kind == Kind::File {
        fs::create_dir_all(p.dir.join("game")).unwrap();
        fs::copy(first, &p.program).unwrap();
    } else if kind == Kind::App {
        fs::create_dir_all(p.dir.join("game")).unwrap();
        fs::rename(first, &p.program).unwrap();
    } else {
        fs::rename(first, p.dir.join("game")).unwrap();
    }
    #[cfg(unix)]
    let main = if kind == Kind::App { p.program.join(MAIN) } else { p.program.clone() };
    #[cfg(unix)]
    let rights = {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&main, PermissionsExt::from_mode(0o750)).unwrap();
        || fs::metadata(&main).unwrap().permissions().mode() & 0o777
    };
    let tidy = |v: &str| {
        let own = p.program.file_name().unwrap().to_str().unwrap();
        let want: Vec<String> = if kind == Kind::Folder { vec![own.into(), format!("v{v}")] } else { vec![own.into()] };
        if cfg!(windows) && p.names() != want {
            // Something may still look at the old files. Then the next start takes them away.
            p.start();
        }
        assert_eq!(p.names(), want);
        if cfg!(target_os = "macos") {
            let whole = Command::new("codesign").args(["--verify", "--deep", "--strict"]).arg(&p.program).status().unwrap();
            assert!(whole.success(), "the signature of {v} is broken");
        }
        if kind == Kind::Folder {
            assert_eq!(fs::read_to_string(p.dir.join(format!("game/v{v}/assets/version.txt"))).unwrap(), v);
            assert_eq!(fs::read(p.dir.join(format!("game/v{v}/assets/sky/day.jpg"))).unwrap(), noise(500_000, 1));
        }
    };
    assert_eq!(p.start(), ["0.1.1 shows the title"]);

    step("an ordinary one");
    p.publish("0.1.2", "good");
    assert_eq!(p.start(), ["0.1.1 shows the title", "0.1.1 has loaded 0.1.2"]);
    assert_eq!(p.start(), ["0.1.2 shows the title"]);
    tidy("0.1.2");
    assert_eq!(p.start(), ["0.1.2 shows the title"]);

    // It goes back at once and is not tried again.
    step("one that falls over");
    p.publish("0.1.3", "crash");
    assert_eq!(p.start(), ["0.1.2 shows the title", "0.1.2 has loaded 0.1.3"]);
    if kind == Kind::App {
        // Nobody watches there: it goes back after the second time.
        assert_eq!(p.start(), ["0.1.3 crashes"]);
        assert_eq!(p.start(), ["0.1.3 crashes"]);
        assert_eq!(p.start(), ["0.1.2 shows the title"]);
    } else {
        assert_eq!(p.start(), ["0.1.3 crashes", "0.1.2 shows the title"]);
    }
    assert_eq!(p.start(), ["0.1.2 shows the title"]);
    tidy("0.1.2");

    // It is never put in place.
    step("one that does not even start");
    p.publish("0.1.4", "mute");
    assert_eq!(p.start(), ["0.1.2 shows the title", "0.1.2 refuses 0.1.4: refused"]);
    assert_eq!(p.start()[0], "0.1.2 shows the title");

    // That says nothing about the version.
    step("the player leaves before the title");
    p.publish("0.1.5", "early");
    p.start();
    for _ in 0..4 {
        assert_eq!(p.start(), ["0.1.5 is left early"]);
    }
    fs::write(p.dir.join("stay"), "").unwrap();
    assert_eq!(p.start(), ["0.1.5 shows the title"]);
    tidy("0.1.5");

    // Nobody is there to watch.
    step("the power goes while a new one starts, twice");
    p.publish("0.1.6", "hang");
    p.start();
    let cut_off = || {
        fs::remove_file(p.dir.join("log")).ok();
        // The first start changes over, on Windows as another program.
        let mut c = p.command().spawn().unwrap();
        while !p.log().iter().any(|l| l == "0.1.6 hangs") {
            assert!(cfg!(windows) || c.try_wait().unwrap().is_none(), "0.1.6 never came: {:?}", p.log());
            thread::sleep(Duration::from_millis(20));
        }
        if cfg!(windows) {
            Command::new("taskkill").args(["/F", "/IM", "fairwhirl.exe"]).output().unwrap();
        }
        c.kill().ok();
        c.wait().ok();
    };
    cut_off();
    cut_off();
    fs::write(p.dir.join("go"), "").unwrap();
    p.all_gone();
    assert_eq!(p.start(), ["0.1.5 shows the title"]);
    tidy("0.1.5");

    // What is here stays.
    step("the game is ended in the middle of a download, four times");
    p.publish(LONG, "good");
    p.server.set(server::Faults { hold: Some(200_000), ..Default::default() });
    let mut sizes = Vec::new();
    while sizes.len() < 4 {
        let mut c = p.command().spawn().unwrap();
        let part = || {
            let all = fs::read_dir(p.dir.join("work/blocks")).ok()?;
            let one = all.flatten().find(|e| e.file_name().to_string_lossy().ends_with(".part"))?;
            // What the folder says of a file that is being written is old on Windows.
            fs::metadata(one.path()).ok().map(|m| m.len())
        };
        // On a Mac small patches come first. They are whole at once and lose the name.
        while part().unwrap_or(0) <= sizes.last().unwrap_or(&0) + 100_000 {
            assert!(c.try_wait().unwrap().is_none(), "it ended before it was killed, {sizes:?}: {:?}", p.log());
            thread::sleep(Duration::from_millis(5));
        }
        c.kill().unwrap();
        c.wait().unwrap();
        sizes.push(part().unwrap());
    }
    p.server.set(Default::default());
    assert!(p.start().last().unwrap().ends_with("has loaded 0.1.7"));
    let from: Vec<u64> = p
        .server
        .faults
        .lock()
        .unwrap()
        .asked
        .iter()
        .filter(|a| a.0.contains("/store/v0.1.7/fairwhirl-pieces"))
        .map(|a| a.1)
        .collect();
    assert!(from[0] >= sizes[3], "{from:?} {sizes:?}");
    assert_eq!(p.start(), ["0.1.7 shows the title"]);

    step("several versions later");
    p.publish("0.1.8", "good");
    p.publish("0.1.9", "good");
    assert_eq!(p.start().last().unwrap(), "0.1.7 has loaded 0.1.9");
    assert_eq!(p.start(), ["0.1.9 shows the title"]);
    tidy("0.1.9");
    #[cfg(unix)]
    assert_eq!(rights(), 0o750);
}
