// SPDX-License-Identifier: Apache-2.0
//! A made-up course of plain fields: from a drawing and heights alone to a course that passes.

use fairwhirl_content::{
    HoleMap,
    pack::{Packed, Source, Tiles},
};
use fairwhirl_core::{Ground, Surface};
use fairwhirl_course::{
    Building, Folder, Plant, check,
    files::{About, What},
    guess,
    heights::{Grid, Land},
    pack,
    svg::{Drawing, Shape},
};
use glam::DVec2;
use std::path::PathBuf;

const SIZE: [f64; 2] = [1024.0, 1024.0];

fn oval(what: What, layer: u32, at: DVec2, r: DVec2) -> Shape {
    let ring = (0..24).map(|i| at + DVec2::from_angle(i as f64 * 0.2618) * r).collect();
    Shape { what, layer: Some(layer), name: format!("{}-{layer}-{:.0}", what.label(), at.x), rings: vec![ring] }
}

fn plain() -> Folder {
    field(18)
}

/// Nine rows, a hole each way. The holes 2 and 3 share a green.
fn field(holes: u32) -> Folder {
    let mut shapes = vec![oval(What::Water, 99, DVec2::new(400.0, -300.0), DVec2::new(40.0, 25.0))];
    for n in 1..=holes {
        let y = -440.0 + f64::from((n - 1) / 2) * 110.0;
        let way = if n % 2 == 0 { 1.0 } else { -1.0 };
        let x = |d: f64| way * (40.0 + d);
        let long = if n % 3 == 0 { 150.0 } else { 340.0 };
        for t in [0.0, 18.0, 36.0] {
            shapes.push(oval(What::Tee, n, DVec2::new(x(t), y), DVec2::new(5.0, 4.0)));
        }
        if long > 200.0 {
            shapes.push(oval(What::Fairway, n, DVec2::new(x(220.0), y + 6.0), DVec2::new(110.0, 16.0)));
        }
        if n != 3 {
            shapes.push(oval(What::Green, n, DVec2::new(x(long), y), DVec2::new(14.0, 12.0)));
        }
    }
    let about = About {
        format: 1,
        id: "plain-field".into(),
        name: "Plain Field".into(),
        version: 1,
        size: SIZE,
        sources: vec![Default::default()],
        ..About::default()
    };
    let hill = |p: DVec2| 20.0 + p.x * 0.012 + (p.y * 0.01).sin() * 2.0;
    let land = Land { inner: Grid::new(DVec2::splat(-512.0), 1.0, 1025, 1025, hill), ..Land::default() };
    let mut f = Folder { about, drawing: Drawing { shapes, notes: vec![] }, land, ..Folder::default() };
    f.about.sources[0].licence = "CC0-1.0".into();
    f.holes.beside = 85.0;
    // Hole 3 goes to the far half of the green of hole 2.
    f.holes.holes.push(fairwhirl_course::files::Hole { number: 3, green: Some([388.0, -440.0]), ..Default::default() });
    f
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fairwhirl-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    dir
}

#[test]
fn a_drawing_and_heights_are_enough() {
    let dir = folder("plain");
    plain().write(&dir).unwrap();
    let mut f = Folder::read(&dir).unwrap();
    assert!(!check::check(&f).faults.is_empty(), "nothing is guessed yet");
    let said = guess::fill(&mut f);
    f.write_holes(&dir).unwrap();
    let again = Folder::read(&dir).unwrap();
    assert_eq!(again.holes.holes, f.holes.holes);
    let r = check::check(&again);
    println!("{}\n{}\n{}", said.join("\n"), r.card.join("\n"), r.notes.join("\n"));
    assert!(r.faults.is_empty(), "{}", r.faults.join("\n"));
    let h = &again.holes.holes;
    assert_eq!((h[0].par, h[5].par, h[0].tees.len(), h[0].pins.len()), (Some(4), Some(3), 3, 4));
    let long = guess::lengths(&h[0]);
    assert!((long[0] - 340.0).abs() < 3.0 && (long[0] - long[2] - 36.0).abs() < 2.0, "{long:?}");
    assert!(r.card[1].contains("shared with 3"), "{}", r.card[1]);
    // On a shared green each hole has its own half.
    let half = |n: usize, m: usize| {
        h[n].pins.iter().all(|p| {
            let d = |g: [f64; 2]| DVec2::from(*p).distance(DVec2::from(g));
            d(h[n].green.unwrap()) <= d(h[m].green.unwrap()) + 0.2
        })
    };
    assert!(half(1, 2) && half(2, 1));
    // What a creator has set stays.
    let mut own = again.clone();
    own.holes.holes[0].par = Some(5);
    own.holes.holes[0].pins.clear();
    guess::fill(&mut own);
    assert_eq!((own.holes.holes[0].par, own.holes.holes[0].pins.len()), (Some(5), 4));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn nine_holes_are_a_course_too() {
    let mut f = field(9);
    guess::fill(&mut f);
    let r = check::check(&f);
    assert!(r.faults.is_empty(), "{}", r.faults.join("\n"));
    let mut index: Vec<u32> = f.holes.holes.iter().filter_map(|h| h.index).collect();
    index.sort();
    assert_eq!(index, (1..=9).collect::<Vec<_>>());
    let bytes = pack::pack(&f).unwrap();
    assert_eq!(fairwhirl_content::course::open(&bytes).unwrap().holes.len(), 9);
    // A program from before takes every course for one of 18, and has to leave this one alone.
    let says = |bytes: &[u8], format: &[u8]| bytes.windows(format.len()).any(|w| w == format);
    let mut whole = plain();
    guess::fill(&mut whole);
    assert!(says(&bytes, b"format.txt3\n") && says(&pack::pack(&whole).unwrap(), b"format.txt2\n"));
    let faults = |change: &dyn Fn(&mut Folder)| {
        let mut g = f.clone();
        change(&mut g);
        check::check(&g).faults.join("\n")
    };
    assert!(faults(&|g| _ = g.holes.holes.pop()).contains("1 to 18 or 1 to 9"));
    assert!(faults(&|g| g.holes.holes[3].index = Some(10)).contains("not 1 to 9"));
}

#[test]
fn a_broken_folder_is_told_in_plain_words() {
    let dir = folder("broken");
    assert_eq!(Folder::read(&dir).unwrap_err(), "course.toml is missing");
    plain().write(&dir).unwrap();
    let mut f = Folder::read(&dir).unwrap();
    guess::fill(&mut f);
    let faults = |change: &dyn Fn(&mut Folder)| {
        let mut g = f.clone();
        change(&mut g);
        check::check(&g).faults.join("\n")
    };
    assert!(faults(&|g| g.holes.holes[6].pins[1] = [0.0, 0.0]).contains("hole 7: pin 2 is off the green"));
    assert!(faults(&|g| g.holes.holes[6].tees[0] = [0.0, 0.0]).contains("hole 7: the back tee (0, 0) is not on a tee"));
    assert!(faults(&|g| _ = g.holes.holes.pop()).contains("this one has [1, 2"));
    assert!(faults(&|g| g.about.sources.clear()).contains("licence"));
    let bush = |g: &mut Folder| {
        let at = g.holes.holes[6].green.unwrap().into();
        g.plants.push(Plant { kind: "bush".into(), at, height: 1.0, turn: 0.0, low: true });
    };
    assert!(faults(&bush).contains("1 plants stand on greens"));
    let toml = std::fs::read_to_string(dir.join("course.toml")).unwrap();
    std::fs::write(dir.join("course.toml"), toml.replace("format = 1", "format = 9")).unwrap();
    assert_eq!(Folder::read(&dir).unwrap_err(), "this course needs a newer version of the game");
    std::fs::write(dir.join("course.toml"), toml.replace("1024.0, 1024.0", "2048.0, 1024.0")).unwrap();
    assert!(Folder::read(&dir).unwrap_err().contains("the drawing is 1024 x 1024 mm, course.toml says 2048 x 1024 m"));
    std::fs::write(dir.join("course.toml"), toml).unwrap();
    std::fs::write(dir.join("plants.csv"), "kind,east,north,height,turn,low\noak,1,x,0,0,0\n").unwrap();
    assert_eq!(Folder::read(&dir).unwrap_err(), "plants.csv, line 2: x is not a number");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_packed_course_is_the_same_land() {
    let mut f = plain();
    // A finer piece on the first green, and one tree beside the first fairway.
    let hill = |p: DVec2| 20.0 + p.x * 0.012 + (p.y * 0.01).sin() * 2.0;
    f.land.fine.push(Grid::new(DVec2::new(-400.0, -460.0), 0.25, 161, 161, hill));
    f.plants.push(Plant { kind: "oak_b".into(), at: DVec2::new(-250.0, -412.0), height: 12.0, turn: 90.0, low: false });
    f.buildings.push(Building { model: "bench".into(), at: DVec2::new(-30.0, -455.0), turn: 270.0, size: 1.0 });
    guess::fill(&mut f);
    let bytes = pack::pack(&f).unwrap();
    println!("{} KB", bytes.len() / 1024);
    assert_eq!(bytes, pack::pack(&f).unwrap(), "the same folder gives the same file");
    // No height is changed by the packing.
    let same = |g: &Grid| {
        let t = Tiles::open(pack::tiles(g).into()).unwrap().whole().unwrap();
        (t.cells == g.cells, t.unit == g.unit, t.low == g.low) == (true, true, true)
    };
    assert!(same(&f.land.inner) && same(&f.land.fine[0]));
    let c = fairwhirl_content::course::open(&bytes).unwrap();
    for i in [0, 1, 2, 9] {
        let m = HoleMap::of(&c, i, 0);
        let (h, b) = (&f.holes.holes[i], m.land.baked().unwrap());
        assert!((m.length() - guess::lengths(h)[0]).abs() < 0.05, "hole {}", i + 1);
        assert_eq!(m.surface(0.0, 0.0), Surface::Tee);
        assert_eq!(m.surface(m.pin.x, m.pin.y), Surface::Green);
        assert!(b.out(m.pin).distance(h.pins[0].into()) < 0.01);
        for k in 0..400 {
            let p = DVec2::new((k % 20) as f64 * 9.7 - 90.0, -(k / 20) as f64 * 21.3 + 20.0);
            let q = b.out(p);
            assert!(b.own(q).distance(p) < 1e-9);
            if f.land.inner.within(q) < 2.0 {
                continue;
            }
            assert!((m.height(p.x, p.y) - hill(q)).abs() < 0.006, "{p} {}", m.height(p.x, p.y) - hill(q));
            let real = f.drawing.shapes.iter().filter(|s| s.what == What::Fairway).map(|s| s.distance(q)).fold(1e9, f64::min);
            if real.abs() < 40.0 && m.covers(p.x, p.y) {
                assert!((m.land.spot(p).fairway as f64 - real).abs() < 0.02, "{p}");
            }
        }
    }
    let m = HoleMap::of(&c, 0, 0);
    let b = m.land.baked().unwrap();
    assert_eq!((m.plants.len(), m.sites.len(), m.solids.len()), (1, 1, 1));
    let tree = m.plants[0].pos;
    assert!(m.post(tree + glam::DVec3::Y).is_some() && b.out(DVec2::new(tree.x, tree.z)).distance(f.plants[0].at) < 0.01);
    // The second shape, and its lee side south on the property, whichever way the hole goes.
    let t = &m.plants[0];
    let lee = b.out(DVec2::new(tree.x + t.turn.cos(), tree.z - t.turn.sin())) - b.out(DVec2::new(tree.x, tree.z));
    assert!((t.kind.file(), t.variant % 3) == ("oak", 1) && lee.distance(DVec2::NEG_Y) < 1e-6, "{lee}");
    assert!(m.out_of_bounds(0.0, 90.0) && !m.out_of_bounds(0.0, 70.0), "metres from the line of play");
    let mut edge = f.clone();
    let ring = [(-500.0, -500.0), (500.0, -500.0), (500.0, 500.0), (-500.0, 500.0)].map(DVec2::from).to_vec();
    edge.drawing.shapes.push(Shape { what: What::Bounds, layer: None, name: "boundary".into(), rings: vec![ring] });
    let e = HoleMap::of(&fairwhirl_content::course::open(&pack::pack(&edge).unwrap()).unwrap(), 0, 0);
    let at = |x: f64, y: f64| e.land.baked().unwrap().own(DVec2::new(x, y));
    assert!(
        e.out_of_bounds(at(-300.0, -505.0).x, at(-300.0, -505.0).y)
            && !e.out_of_bounds(at(-300.0, -300.0).x, at(-300.0, -300.0).y)
    );
    // Rock, white water and dry grass where they were drawn.
    let mut coast = f.clone();
    coast.holes.waters[0].level = 0.0;
    let rock = DVec2::new(-250.0, -395.0);
    for (what, at) in [(What::Rock, rock), (What::Surf, DVec2::new(400.0, -315.0)), (What::Waste, DVec2::new(-250.0, -385.0))] {
        coast.drawing.shapes.push(oval(what, 99, at, DVec2::new(9.0, 6.0)));
    }
    let w = HoleMap::of(&fairwhirl_content::course::open(&pack::pack(&coast).unwrap()).unwrap(), 0, 0);
    let l = w.land.baked().unwrap();
    let (stone, wave) = (l.own(rock), l.own(DVec2::new(400.0, -315.0)));
    assert!(w.surface(stone.x, stone.y) == Surface::Rock && w.land.spot(stone).beach < -0.99);
    assert!(l.has_surf() && !b.has_surf() && l.surf(wave) > 0.8 && l.surf(stone) == 0.0);
    assert!(l.waste(l.own(DVec2::new(-250.0, -382.0))) > Some(0.4) && l.waste(wave) == Some(0.0) && b.waste(stone).is_none());
    let far = b.own(DVec2::new(400.0, -300.0));
    assert!(m.land.spot(far).shore < -20.0 && m.land.spot(b.own(DVec2::new(400.0, -200.0))).shore > 50.0);
    // Any damage is found.
    for at in [40, bytes.len() / 3, bytes.len() / 2, bytes.len() - 30] {
        let mut bad = bytes.clone();
        bad[at] ^= 0x55;
        assert!(fairwhirl_content::course::open(&bad).is_err(), "byte {at}");
    }
    assert!(fairwhirl_content::course::open(&bytes[..bytes.len() / 2]).unwrap_err().contains("damaged"));
}

#[test]
fn a_whole_course_brings_its_files_along() {
    let mut f = plain();
    guess::fill(&mut f);
    let source = |who: &str| fairwhirl_course::files::Source { author: who.into(), licence: "x".into(), ..Default::default() };
    f.about.sources = ["OpenStreetMap contributors", "Fairwhirl", "A survey", "A survey"].map(source).into();
    let land = pack::pack(&f).unwrap();
    let noise: Vec<u8> = (0..70_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let files = [("village/hut.glb", noise.clone()), ("ground/clay_c.jpg", b"red".to_vec())].map(|(n, b)| (n.to_string(), b));
    let luggage = pack::Luggage {
        files: files.clone().into(),
        phone: true,
        leans: vec!["props/ball.glb".into(), "sky/day.jpg".into()],
        made: vec!["village/hut.glb".into()],
    };
    let bytes = pack::whole(land.clone(), &luggage).unwrap();
    let path = std::env::temp_dir().join(format!("fairwhirl-whole-{}.fwcourse", std::process::id()));
    std::fs::write(&path, &bytes).unwrap();
    // From memory, from the disk and piece by piece out of an app.
    let all = bytes.clone();
    let ask = Source::Ask(bytes.len(), std::sync::Arc::new(move |from, n| Some(all.get(from..from + n)?.to_vec())));
    for from in [Source::Bytes(bytes.as_slice().into()), Source::File(path.as_path().into()), ask] {
        let (_, p) = Packed::look(from).unwrap();
        assert!(p.phone && p.leans.iter().eq(["props/ball.glb", "sky/day.jpg"]));
        assert!(p.files().eq(["ground/clay_c.jpg", "village/hut.glb"]) && p.made.iter().eq(["village/hut.glb"]));
        assert!(p.thanks.iter().eq(["OpenStreetMap contributors", "A survey"]), "each once, and not us");
        files.iter().for_each(|(n, b)| assert_eq!(p.bring(n).unwrap().as_ref(), Ok(b)));
        assert!(p.bring("village/villa.glb").is_none() && !p.has("village/villa.glb"));
        p.land().unwrap();
    }
    // A wrong byte in a model is told when that is read. The land can still be opened.
    let name = b"files/village/hut.glb";
    let at = bytes.windows(name.len()).position(|w| w == name).unwrap() + name.len() + 40;
    let mut bad = bytes.clone();
    bad[at] ^= 1;
    let (_, p) = Packed::look(Source::Bytes(bad.as_slice().into())).unwrap();
    assert!(p.bring("village/hut.glb").unwrap().is_err() && p.bring("ground/clay_c.jpg").unwrap().is_ok());
    p.land().unwrap();
    // Half of it is no course.
    assert!(Packed::look(Source::Bytes(bytes[..bytes.len() / 2].into())).is_err());
    assert_eq!(pack::whole(land, &luggage).unwrap(), bytes, "always the same bytes");
    std::fs::remove_file(path).ok();
}
