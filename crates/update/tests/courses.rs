// SPDX-License-Identifier: Apache-2.0
//! Everything that can go wrong with a course that is fetched.

mod server;

use fairwhirl_update::{
    Control, Fault, Sum,
    courses::{LIST, Offer, Offers, Shop, Small, begun, delete, have, kept},
};
use server::{Faults, Server, folder, noise};
use std::{fs, sync::atomic::Ordering::Relaxed, thread, time::Duration};

fn offer(id: &str, version: u32, data: &[u8]) -> Offer {
    let (name, place) = (id.to_uppercase(), "By the sea".into());
    Offer {
        id: id.into(),
        name,
        place,
        holes: 18,
        par: 72,
        long: 6000.0,
        version,
        format: 1,
        bytes: data.len() as u64,
        sha256: Sum::of(data),
        phone: None,
        small: false,
    }
}

fn give_out(s: &Server, number: u64, all: &[(Offer, Vec<u8>)]) -> Vec<u8> {
    let d = s.dir.join("courses");
    fs::create_dir_all(&d).unwrap();
    all.iter().for_each(|(o, data)| fs::write(d.join(o.file()), data).unwrap());
    let list = Offers { number, courses: all.iter().map(|a| a.0.clone()).collect() };
    let text = s.key.sign(&serde_json::to_vec(&list).unwrap());
    fs::write(d.join(LIST), &text).unwrap();
    text
}

fn shop(s: &Server, name: &str) -> Shop {
    let u = s.updater("0.1.1");
    Shop { web: u.web, releases: u.releases, keys: u.keys, dir: folder(name).join("courses") }
}

fn asked(s: &Server) -> Vec<u64> {
    s.faults.lock().unwrap().asked.iter().filter(|a| a.0.contains("/store/") && a.0.contains(".fwcourse")).map(|a| a.1).collect()
}

#[test]
fn fetched_once_it_stays() {
    let (s, data) = (Server::new("course"), noise(2_000_000, 3));
    let o = offer("two-bays", 1, &data);
    give_out(&s, 1, &[(o.clone(), data.clone())]);
    let (mut p, c) = (shop(&s, "course-to"), Control::default());
    let list = p.look().unwrap();
    assert_eq!(list.courses, std::slice::from_ref(&o));
    assert!(have(&p.dir).is_empty());
    let to = p.load(&o, &c).unwrap();
    assert!(fs::read(&to).unwrap() == data && c.share() == 100);
    assert_eq!(have(&p.dir), [("two-bays".to_string(), 1)]);

    // Without a network the list of the last time and the course are still there.
    p.releases = "https://localhost:1/releases".into();
    assert!(matches!(p.look(), Err(Fault::Net(_))));
    assert_eq!(kept(&p.dir, &p.keys), Some(list));
    assert_eq!(p.load(&o, &c).unwrap(), to);

    delete(&p.dir, "two-bays").unwrap();
    assert!(have(&p.dir).is_empty() && !to.exists());
}

#[test]
fn the_first_start_without_a_network() {
    let mut p = shop(&Server::new("lonely"), "lonely-to");
    p.releases = "https://nowhere.invalid/releases".into();
    assert!(matches!(p.look(), Err(Fault::Net(_))));
    assert!(kept(&p.dir, &p.keys).is_none() && have(&p.dir).is_empty());
}

#[test]
fn stops_and_goes_on() {
    let (s, data) = (Server::new("stop"), noise(3_000_000, 4));
    let o = offer("long-walk", 2, &data);
    give_out(&s, 1, &[(o.clone(), data.clone())]);
    let p = shop(&s, "stop-to");
    s.set(Faults { slow: 5, ..Default::default() });
    let c = Control::default();
    thread::scope(|t| {
        t.spawn(|| {
            while c.done.load(Relaxed) < 700_000 {
                thread::sleep(Duration::from_millis(1));
            }
            c.stop.store(true, Relaxed);
        });
        assert!(matches!(p.load(&o, &c), Err(Fault::Stopped)));
    });
    let half = begun(&p.dir, &o);
    assert!((700_000..3_000_000).contains(&half) && have(&p.dir).is_empty());

    // Another start of the game, a line that breaks twice, and an address that is good no more.
    s.set(Faults { cut: Some((600_000, 2)), expired: 1, ..Default::default() });
    let c = Control::default();
    p.load(&o, &c).unwrap();
    assert!(fs::read(p.dir.join(o.file())).unwrap() == data);
    assert_eq!(asked(&s)[0], half);
    assert!(asked(&s).windows(2).all(|w| w[0] <= w[1]), "nothing is fetched twice");
    assert_eq!(c.done.load(Relaxed), o.bytes);
}

#[test]
fn only_what_the_signed_list_says() {
    let (s, data) = (Server::new("wrong"), noise(900_000, 5));
    let o = offer("sand-hills", 1, &data);
    let text = give_out(&s, 5, &[(o.clone(), data.clone())]);
    let (p, c, at) = (shop(&s, "wrong-to"), Control::default(), s.dir.join("courses").join(LIST));
    for bad in [text[1..].to_vec(), text.iter().map(|b| if *b == b'S' { b'T' } else { *b }).collect(), vec![], b"x\n{}".to_vec()]
    {
        fs::write(&at, bad).unwrap();
        assert!(matches!(p.look(), Err(Fault::Bad(_))));
    }
    // An id that would lead out of the folder, though signed.
    let evil = Offers { number: 6, courses: vec![Offer { id: "../../up".into(), ..o.clone() }] };
    fs::write(&at, s.key.sign(&serde_json::to_vec(&evil).unwrap())).unwrap();
    assert!(matches!(p.look(), Err(Fault::Bad(_))));
    // An older list does not take the place of a newer one.
    fs::write(&at, &text).unwrap();
    assert_eq!(p.look().unwrap().number, 5);
    give_out(&s, 4, &[]);
    assert_eq!(p.look().unwrap().courses.len(), 1);

    // Damaged for good: it never gets its name. Damaged once: it is fetched again.
    s.set(Faults { spoil: u32::MAX, ..Default::default() });
    assert!(matches!(p.load(&o, &c), Err(Fault::Bad(_))));
    assert!(have(&p.dir).is_empty() && begun(&p.dir, &o) == 0);
    s.set(Faults { spoil: 1, ..Default::default() });
    assert!(fs::read(p.load(&o, &c).unwrap()).unwrap() == data);
}

#[test]
fn a_newer_version_takes_over_when_it_is_there() {
    let (s, one, two) = (Server::new("newer"), noise(700_000, 6), noise(800_000, 7));
    let (a, b) = (offer("old-links", 1, &one), offer("old-links", 2, &two));
    give_out(&s, 1, &[(a.clone(), one)]);
    let (p, c) = (shop(&s, "newer-to"), Control::default());
    p.load(&a, &c).unwrap();
    give_out(&s, 2, &[(b.clone(), two.clone())]);
    s.set(Faults { spoil: u32::MAX, ..Default::default() });
    p.load(&b, &c).unwrap_err();
    assert_eq!(have(&p.dir), [("old-links".to_string(), 1)], "the old one is still good");
    s.set(Faults::default());
    p.load(&b, &c).unwrap();
    assert_eq!(have(&p.dir), [("old-links".to_string(), 2)]);
}

/// CI makes a very small disk for this, `FAIRWHIRL_SMALL_DISK` says where.
#[test]
fn a_full_disk() {
    let Some(small) = std::env::var_os("FAIRWHIRL_SMALL_DISK").map(std::path::PathBuf::from) else { return };
    let (s, data) = (Server::new("full-course"), noise(900_000, 8));
    let o = offer("wide-moor", 1, &data);
    give_out(&s, 1, &[(o.clone(), data)]);
    let p = Shop { dir: small.join("courses"), ..shop(&s, "full-course-to") };
    assert!(matches!(p.load(&o, &Control::default()), Err(Fault::Room(b)) if b > 900_000));
    assert!(asked(&s).is_empty() && have(&p.dir).is_empty());
}

#[test]
fn a_phone_fetches_its_own_file() {
    let s = Server::new("small");
    let (large, small) = (noise(900_000, 5), noise(300_000, 6));
    let mut o = offer("two-bays", 3, &large);
    o.phone = Some(Small { bytes: small.len() as u64, sha256: Sum::of(&small) });
    let only = offer("for-computers", 1, &large);
    give_out(&s, 1, &[(o, large.clone()), (only, large.clone())]);
    fs::write(s.dir.join("courses/two-bays-3-phone.fwcourse"), &small).unwrap();
    for (phone, want, n) in [(true, &small, 1), (false, &large, 2)] {
        let p = shop(&s, if phone { "small-phone" } else { "small-computer" });
        let list = p.look().unwrap().fit(phone);
        assert_eq!(list.courses.len(), n);
        let to = p.load(&list.courses[0], &Control::default()).unwrap();
        assert!(&fs::read(&to).unwrap() == want);
        assert_eq!(have(&p.dir), [("two-bays".to_string(), 3)]);
    }
}
