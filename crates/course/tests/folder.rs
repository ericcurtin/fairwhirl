// SPDX-License-Identifier: Apache-2.0
//! A made-up course of plain fields: from a drawing and heights alone to a course that passes.

use fairwhirl_course::{
    Folder, check,
    files::{About, What},
    guess,
    heights::{Grid, Land},
    svg::{Drawing, Shape},
};
use glam::DVec2;
use std::path::PathBuf;

const SIZE: [f64; 2] = [1024.0, 1024.0];

fn oval(what: What, layer: u32, at: DVec2, r: DVec2) -> Shape {
    let ring = (0..24).map(|i| at + DVec2::from_angle(i as f64 * 0.2618) * r).collect();
    Shape { what, layer: Some(layer), name: format!("{}-{layer}-{:.0}", what.label(), at.x), rings: vec![ring] }
}

/// Nine rows, a hole each way. The holes 2 and 3 share a green.
fn plain() -> Folder {
    let mut shapes = vec![oval(What::Water, 99, DVec2::new(400.0, -300.0), DVec2::new(40.0, 25.0))];
    for n in 1..=18u32 {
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
    let toml = std::fs::read_to_string(dir.join("course.toml")).unwrap();
    std::fs::write(dir.join("course.toml"), toml.replace("format = 1", "format = 9")).unwrap();
    assert_eq!(Folder::read(&dir).unwrap_err(), "this course needs a newer version of the game");
    std::fs::write(dir.join("course.toml"), toml.replace("1024.0, 1024.0", "2048.0, 1024.0")).unwrap();
    assert!(Folder::read(&dir).unwrap_err().contains("the drawing is 1024 x 1024 mm, course.toml says 2048 x 1024 m"));
    std::fs::write(dir.join("course.toml"), toml).unwrap();
    std::fs::write(dir.join("plants.csv"), "kind,east,north,height,turn\noak,1,x,0,0\n").unwrap();
    assert_eq!(Folder::read(&dir).unwrap_err(), "plants.csv, line 2: x is not a number");
    std::fs::remove_dir_all(&dir).ok();
}
