// SPDX-License-Identifier: Apache-2.0
//! Everything that can go wrong between a release and the disk.

mod server;

use fairwhirl_update::{Control, Fault, Home, Sum, Want, home::Kind, keep, make};
use server::{Faults, Server, folder, noise};
use std::{fs, path::Path, sync::atomic::Ordering::Relaxed};

fn put(dir: &Path, name: &str, bytes: &[u8]) {
    let to = dir.join(name);
    fs::create_dir_all(to.parent().unwrap()).unwrap();
    fs::write(to, bytes).unwrap();
}

/// A folder as it is installed. The program cannot be started, which is the last thing asked of it.
fn install(name: &str, n: u64) -> Home {
    let d = folder(name);
    fill(&d.join("game"), n);
    Home { program: d.join("game/fairwhirl"), kind: Kind::Folder, work: d.join("work") }
}

fn fill(d: &Path, n: u64) {
    let mut program = noise(3_000_000, 1);
    program[1_000_000..1_200_000].copy_from_slice(&noise(200_000, n));
    put(d, "fairwhirl", &program);
    put(d, "assets/large.ogg", &noise(9_000_000, 7));
    put(d, "assets/small.txt", b"small");
}

fn server(name: &str) -> Server {
    let s = Server::new(name);
    for n in [1, 2] {
        let d = folder(&format!("{name}-{n}"));
        fill(&d, n);
        s.publish(&format!("0.1.{n}"), &d);
    }
    s
}

#[test]
fn fetches_only_what_is_new() {
    let (s, h, c) = (server("new"), install("new-home", 1), Control::default());
    let u = s.updater("0.1.1");
    let n = u.look(&[]).unwrap().unwrap();
    let size = u.size(&n, &h, &c).unwrap();
    assert!(size > 200_000 && size < 1_000_000, "{size}");
    s.set(Faults::default());
    // All is right but the program, which is only noise.
    let e = u.load(&n, &h, &c).unwrap_err();
    assert!(e.to_string().contains("does not start"), "{e}");
    assert_eq!((c.done.load(Relaxed), c.all.load(Relaxed)), (size, size));
    assert!(!h.spare(n.version).exists() && h.ready().is_none());
    assert!(s.faults.lock().unwrap().asked.iter().all(|a| !a.0.contains("0.1.1")));

    // Without assets all of them come, from the release that brought them.
    fs::remove_dir_all(h.program.with_file_name("assets")).unwrap();
    assert!(u.size(&n, &h, &c).unwrap() > 9_000_000);
    u.load(&n, &h, &c).unwrap_err();
    assert!(s.faults.lock().unwrap().asked.iter().any(|a| a.0.contains("/v0.1.1/fairwhirl-pieces.bin")));
}

#[test]
fn nothing_when_nothing_is_newer() {
    let s = server("old");
    for own in ["0.1.2", "0.1.3", "1.0.0"] {
        assert!(s.updater(own).look(&[]).unwrap().is_none(), "{own}");
    }
    assert!(s.updater("0.1.1").look(&["0.1.2".parse().unwrap()]).unwrap().is_none());
    let mut other = s.updater("0.1.1");
    other.package = "toaster".into();
    assert!(other.look(&[]).unwrap().is_none());
}

#[test]
fn only_our_key_and_our_lists() {
    let s = server("key");
    let mut u = s.updater("0.1.1");
    u.keys = vec![server::key().public().leak()];
    assert!(matches!(u.look(&[]), Err(Fault::Bad(_))));
    u.keys = vec![];
    assert!(matches!(u.look(&[]), Err(Fault::Bad(_))));
    u.keys = vec!["", "x", server::key().public().leak(), s.key.public().leak()];
    assert!(u.look(&[]).unwrap().is_some());

    let (head, list) = (s.dir.join("v0.1.2/update.txt"), s.dir.join("v0.1.2/fairwhirl-test.xz"));
    let (h, l) = (fs::read_to_string(&head).unwrap(), fs::read(&list).unwrap());
    for bad in [h.replace("0.1.2", "0.1.9"), h.lines().nth(1).unwrap().into(), String::new(), "\n".into(), "x".repeat(100_000)] {
        fs::write(&head, bad).unwrap();
        assert!(matches!(u.look(&[]), Err(Fault::Bad(_))));
    }
    fs::write(&head, h).unwrap();
    fs::write(&list, [&l[..], b" "].concat()).unwrap();
    assert!(matches!(u.look(&[]), Err(Fault::Bad(_))));
    // An old list that was signed once, given out as the newest.
    fs::copy(s.dir.join("v0.1.1/update.txt"), &head).unwrap();
    assert!(u.look(&[]).unwrap().is_none());
}

#[test]
fn no_network() {
    let mut u = server("net").updater("0.1.1");
    for to in ["https://localhost:1/releases", "https://nowhere.invalid/releases"] {
        u.releases = to.into();
        assert!(matches!(u.look(&[]), Err(Fault::Net(_))));
    }
    // Somebody else's certificate.
    let s = server("net-2");
    u.releases = s.releases();
    assert!(matches!(u.look(&[]), Err(Fault::Net(_))));
    // From https to http is no way.
    let u = s.updater("0.1.1");
    s.set(Faults { plain: true, ..Default::default() });
    assert!(matches!(u.look(&[]), Err(Fault::Bad(_))));
}

#[test]
fn goes_on_where_it_broke_off() {
    let (s, d) = (Server::new("resume"), folder("resume-to"));
    let file = noise(3_000_000, 5);
    put(&s.dir, "v1/course.bin", &file);
    let url = format!("{}/download/v1/course.bin", s.releases());
    let want = Want { url: &url, at: 0, bytes: file.len() as u64, sha256: Sum::of(&file) };
    let (web, to, c) = (s.updater("0.1.1").web, d.join("a/course.bin"), Control::default());

    s.set(Faults { cut: Some((1_000_000, 2)), ..Default::default() });
    keep(&web, &want, &to, &c).unwrap();
    assert_eq!(fs::read(&to).unwrap(), file);
    let from: Vec<u64> = s.faults.lock().unwrap().asked.iter().filter(|a| a.0.contains("/store/")).map(|a| a.1).collect();
    assert_eq!(from, [0, 1_000_000, 2_000_000]);

    // The game was left in between, or the network went for good. Next time it goes on.
    fs::remove_file(&to).unwrap();
    s.set(Faults { cut: Some((500_000, 1)), ..Default::default() });
    c.stop.store(true, Relaxed);
    assert!(matches!(keep(&web, &want, &to, &c), Err(Fault::Stopped)));
    put(&d, "a/course.bin.part", &file[..700_000]);
    c.stop.store(false, Relaxed);
    keep(&web, &want, &to, &c).unwrap();
    assert_eq!(fs::read(&to).unwrap(), file);
    assert_eq!(s.faults.lock().unwrap().asked[0].1, 700_000);

    // It is there already.
    s.set(Faults::default());
    keep(&web, &want, &to, &c).unwrap();
    assert!(s.faults.lock().unwrap().asked.is_empty());

    // A server that starts anew each time.
    fs::remove_file(&to).unwrap();
    put(&d, "a/course.bin.part", &file[..700_000]);
    s.set(Faults { whole: true, ..Default::default() });
    keep(&web, &want, &to, &c).unwrap();
    assert_eq!(fs::read(&to).unwrap(), file);

    // Something else than the list says never gets its name.
    fs::remove_file(&to).unwrap();
    s.set(Faults { spoil: u32::MAX, ..Default::default() });
    assert!(matches!(keep(&web, &want, &to, &c), Err(Fault::Bad(_))));
    assert!(!to.exists() && !d.join("a/course.bin.part").exists());
}

#[test]
fn a_bad_line() {
    let (s, d) = (Server::new("line"), folder("line-to"));
    let file = noise(2_000_000, 5);
    put(&s.dir, "v1/course.bin", &file);
    let url = format!("{}/download/v1/course.bin", s.releases());
    let (web, to) = (s.updater("0.1.1").web, d.join("course.bin"));
    let get = |at: usize, bytes: usize| {
        let c = Control::default();
        fs::remove_file(&to).ok();
        let w = Want { url: &url, at: at as u64, bytes: bytes as u64, sha256: Sum::of(&file[at..at + bytes]) };
        keep(&web, &w, &to, &c).unwrap();
        assert!(fs::read(&to).unwrap() == file[at..at + bytes]);
        assert_eq!(c.done.load(Relaxed), bytes as u64);
    };
    // It breaks off again and again, at another place each time.
    for (i, n) in noise(20, 9).into_iter().enumerate() {
        s.set(Faults { cut: Some((n as usize * 997 + 1, 3)), whole: i % 5 == 4, ..Default::default() });
        get(i * 1000, 600_000);
    }
    // The address behind the first one was only good for a while.
    s.set(Faults { cut: Some((1_000_000, 1)), expired: 2, ..Default::default() });
    get(0, file.len());
    // One that came damaged is fetched again, alone.
    s.set(Faults { spoil: 1, ..Default::default() });
    get(500, 1_000_000);
    // What is here belongs to another file of the same name.
    put(&d, "course.bin.part", &noise(300_000, 6));
    s.set(Faults::default());
    get(0, file.len());
    put(&d, "course.bin.part", &noise(3_000_000, 6));
    get(0, file.len());
}

#[test]
#[ignore = "needs the internet"]
fn the_real_place() {
    let web = fairwhirl_update::Web::new().unwrap();
    let url = format!("{}/latest/download/SHA256SUMS.txt", fairwhirl_update::RELEASES);
    let all = web.small(&url, 10_000).unwrap();
    assert!(String::from_utf8_lossy(&all).contains("fairwhirl-android.apk"));
    let w = Want { url: &url, at: 64, bytes: 100, sha256: Sum::of(&all[64..164]) };
    keep(&web, &w, &folder("real").join("part"), &Control::default()).unwrap();
}

/// A phone: one file that is given to the system.
#[test]
fn hands_over_a_package() {
    let (s, d, c) = (Server::new("hand"), folder("hand-home"), Control::default());
    let make = |n| {
        let mut b = noise(3_000_000, 1);
        b[1_000_000..1_200_000].copy_from_slice(&noise(200_000, n));
        b
    };
    put(&d, "game.apk", &make(1));
    s.publish("0.1.1", &d.join("game.apk"));
    put(&d, "new/game.apk", &make(2));
    s.publish("0.1.2", &d.join("new/game.apk"));
    let h = Home { program: d.join("game.apk"), kind: Kind::System, work: d.join("work") };
    let u = s.updater("0.1.1");
    let n = u.look(&[]).unwrap().unwrap();
    s.set(Faults { cut: Some((100_000, 1)), ..Default::default() });
    let got = u.hand_over(&n, &h, &c, |size| Ok(Vec::with_capacity(size as usize))).unwrap();
    assert!(got == make(2));
    // It was not installed after all: nothing is fetched again.
    s.set(Faults::default());
    assert!(u.hand_over(&n, &h, &c, |_| Ok(Vec::new())).unwrap() == make(2));
    assert!(s.faults.lock().unwrap().asked.is_empty());
    // The system could not take it.
    assert!(matches!(u.hand_over(&n, &h, &c, |_| Err::<Vec<u8>, _>(Fault::Room(7))), Err(Fault::Room(7))));
    h.set_session(n.version, 5).unwrap();
    assert_eq!((h.ready(), h.session()), (Some(n.version), 5));
    h.title(u.own);
    assert_eq!(h.ready(), Some(n.version));
    h.title(n.version);
    assert_eq!(h.ready(), None);
    h.sweep();
    assert!(!h.work.join("blocks").exists());
}

/// Two packages with something in common, and something new in each.
#[test]
fn nobody_fetches_for_others() {
    let (s, d) = (Server::new("two"), folder("two-packages"));
    let make = |version: &str, n: u64, last: &str| {
        for (name, own) in [("a", 10), ("b", 20)] {
            let at = d.join(version).join(name);
            put(&at, "fairwhirl", b"the program");
            put(&at, "both.bin", &noise(1_000_000, 1 + n));
            put(&at, "own.bin", &noise(1_000_000, own + n));
        }
        let read = |name: &str| make::Package::read(name, &d.join(version).join(name)).unwrap();
        let last = make::last(&s.dir.join(last), &[&s.key.public()]).unwrap();
        make::make(version.parse().unwrap(), &last, &[read("a"), read("b")], &s.key, &s.dir.join(version), &|_| {
            Err(Fault::Stopped)
        })
        .unwrap();
    };
    make("0.1.1", 0, "none");
    make("0.1.2", 1, "0.1.1");
    for l in make::last(&s.dir.join("0.1.2"), &[&s.key.public()]).unwrap() {
        let bytes: u64 = l.blocks.iter().map(|b| b.unpacked()).sum();
        assert_eq!(bytes, l.files.iter().map(|f| f.bytes).sum::<u64>(), "{}", l.package);
    }
}

/// A program changes a little everywhere. Who has an older one only fetches the differences.
#[test]
fn the_short_way_to_a_program() {
    let (s, d, c) = (Server::new("short"), folder("short-home"), Control::default());
    let program = |n: u32| {
        let head = [&b"\x7fELF"[..], &[0; 14], &[183, 0]].concat();
        let code =
            (0..400_000_u32).flat_map(move |i| (i.wrapping_mul(0x9E37_79B9) / 7 + if i > 9000 { n } else { 0 }).to_le_bytes());
        [head, code.collect(), noise(n as usize * 100, 3)].concat()
    };
    for n in 1..=4 {
        put(&d, &format!("{n}/game"), &program(n));
        s.publish(&format!("0.1.{n}"), &d.join(format!("{n}/game")));
    }
    let get = |own: u32, spoiled: bool| {
        let h = Home { program: d.join(format!("{own}/game")), kind: Kind::System, work: d.join(format!("work-{own}")) };
        let u = s.updater(&format!("0.1.{own}"));
        let n = u.look(&[]).unwrap().unwrap();
        let mut n = n;
        if spoiled {
            // As if a difference led to something else.
            n.list.patches.iter_mut().for_each(|p| p.size -= 1);
        }
        let size = u.size(&n, &h, &c).unwrap();
        s.set(Faults::default());
        assert!(u.hand_over(&n, &h, &c, |_| Ok(Vec::new())).unwrap() == program(4));
        let asked = s.faults.lock().unwrap().asked.iter().filter(|a| a.0.contains("/store/") && a.0.contains(".bin")).count();
        h.sweep();
        (size, asked, n.list.blocks[0].bytes)
    };
    let (one, asked, whole) = get(3, false);
    assert!(one * 5 < whole && asked == 1, "{one} of {whole}, {asked}");
    let (three, asked, _) = get(1, false);
    assert!(three > one && three * 2 < whole && asked == 3, "{three} of {whole}, {asked}");
    // The long way, when the short one leads nowhere.
    assert_eq!(get(3, true).1, 2);
}

/// Two real packages of one file, such as the APKs of neighbouring releases.
#[test]
#[ignore = "needs FAIRWHIRL_OLD and FAIRWHIRL_NEW"]
fn real_packages() {
    let path = |k: &str| std::path::PathBuf::from(std::env::var_os(k).unwrap());
    let (old, new) = (path("FAIRWHIRL_OLD"), path("FAIRWHIRL_NEW"));
    let (s, d, c) = (Server::new("real-one"), folder("real-home"), Control::default());
    s.publish("0.1.1", &old);
    s.publish("0.1.2", &new);
    let h = Home { program: old, kind: Kind::System, work: d.join("work") };
    let u = s.updater("0.1.1");
    let n = u.look(&[]).unwrap().unwrap();
    println!("{} bytes to fetch", u.size(&n, &h, &c).unwrap());
    let begin = std::time::Instant::now();
    let to = d.join("new");
    drop(u.hand_over(&n, &h, &c, |_| Ok(fs::File::create(&to)?)).unwrap());
    println!("ready after {:.1} s", begin.elapsed().as_secs_f32());
    let sum = |p: &Path| Sum::read(fs::File::open(p).unwrap(), || Ok(())).unwrap();
    assert_eq!(sum(&to), sum(&new));
}

/// CI makes a very small disk for this, `FAIRWHIRL_SMALL_DISK` says where.
#[test]
fn a_full_disk() {
    let Some(small) = std::env::var_os("FAIRWHIRL_SMALL_DISK").map(std::path::PathBuf::from) else { return };
    let (s, mut h) = (server("full"), install("full-home", 1));
    let u = s.updater("0.1.1");
    let n = u.look(&[]).unwrap().unwrap();
    h.work = small.join("work");
    s.set(Faults::default());
    assert!(matches!(u.load(&n, &h, &Control::default()), Err(Fault::Room(b)) if b > 3_000_000));
    assert!(s.faults.lock().unwrap().asked.is_empty());
    // It fills up in the middle.
    let file = noise(8_000_000, 5);
    put(&s.dir, "v1/course.bin", &file);
    let url = format!("{}/download/v1/course.bin", s.releases());
    let w = Want { url: &url, at: 0, bytes: file.len() as u64, sha256: Sum::of(&file) };
    assert!(matches!(keep(&u.web, &w, &small.join("course.bin"), &Control::default()), Err(Fault::Room(_))));
    assert!(!small.join("course.bin").exists());
}

#[test]
fn spoiled_pieces_are_refused() {
    let (s, h, c) = (server("spoil"), install("spoil-home", 1), Control::default());
    let u = s.updater("0.1.1");
    let n = u.look(&[]).unwrap().unwrap();
    s.set(Faults { spoil: u32::MAX, ..Default::default() });
    let e = u.load(&n, &h, &c).unwrap_err();
    assert!(e.to_string().contains("not what the list says"), "{e}");
    assert!(h.ready().is_none() && !h.spare(n.version).exists());
    // One that was right and changed on the disk later is noticed, too.
    s.set(Faults::default());
    let block = h.work.join("blocks").join(n.list.blocks.iter().find(|b| b.release == n.version).unwrap().sha256.to_string());
    put(&h.work.join("blocks"), block.file_name().unwrap().to_str().unwrap(), b"nonsense");
    assert!(u.load(&n, &h, &c).unwrap_err().to_string().contains("does not start"));
}

#[test]
#[cfg(unix)]
fn a_place_that_cannot_be_written() {
    use std::os::unix::fs::PermissionsExt;
    let (s, h) = (server("place"), install("place-home", 1));
    let dir = h.program.parent().unwrap();
    fs::set_permissions(dir, PermissionsExt::from_mode(0o555)).unwrap();
    let u = s.updater("0.1.1");
    let n = u.look(&[]).unwrap().unwrap();
    s.set(Faults::default());
    let r = u.load(&n, &h, &Control::default());
    fs::set_permissions(dir, PermissionsExt::from_mode(0o755)).unwrap();
    assert!(matches!(r, Err(Fault::Place(_))));
    assert!(s.faults.lock().unwrap().asked.is_empty());
}
