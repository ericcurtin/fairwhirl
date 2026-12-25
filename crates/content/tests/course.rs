// SPDX-License-Identifier: Apache-2.0
use fairwhirl_content::{HoleMap, awards::achievements, bot, course, golfers, hole_seed};
use fairwhirl_core::{Air, Ground, Rng, Surface, round::PuttRule, swing::Skill};

fn all() -> Vec<course::Course> {
    course::COURSES.iter().map(|t| course::load(t).unwrap()).collect()
}

#[test]
fn courses_are_full_and_par_72ish() {
    for c in all() {
        assert_eq!(c.holes.len(), 18);
        let par: u32 = c.holes.iter().map(|h| h.par).sum();
        assert!((70..=73).contains(&par), "{} is par {par}", c.name);
        let mut index: Vec<u32> = c.holes.iter().map(|h| h.index).collect();
        index.sort();
        assert_eq!(index, (1..=18).collect::<Vec<_>>());
    }
}

#[test]
fn every_hole_is_sound_and_playable() {
    let bag = bot::Bag::new(Skill::default());
    for c in all() {
        let mut total = 0;
        let (mut report, mut bad) = (String::new(), Vec::new());
        for (i, h) in c.holes.iter().enumerate() {
            for pin in 0..h.green.pins.len() {
                let m = HoleMap::new(h, hole_seed(&c, i), pin);
                if m.surface(m.pin.x, m.pin.y) != Surface::Green {
                    bad.push(format!("{} pin {pin} is off the green", h.name));
                }
                let n = m.normal(m.pin.x, m.pin.y);
                let slope = n.x.hypot(n.z) / n.y * 100.0;
                if slope > 4.5 {
                    bad.push(format!("{} pin {pin} is on a {slope:.1}% slope", h.name));
                }
                assert!(m.surface(0.0, 0.0) == Surface::Tee);
                if pin > 0 {
                    continue;
                }
                let (len, par) = (m.length(), h.par);
                let ok = match par {
                    3 => 100.0..200.0,
                    4 => 230.0..420.0,
                    _ => 420.0..540.0,
                };
                assert!(ok.contains(&len), "{}: {len:.0} m is odd for a par {par}", h.name);
                let mut scores = Vec::new();
                for seed in 0..3 {
                    let r = bot::play_hole(&m, &bag, 0.8, Air::default(), PuttRule::default(), &mut Rng::new(seed));
                    scores.push(r.score);
                }
                let best = *scores.iter().min().unwrap();
                report += &format!("{:2} {:16} par {par} {len:4.0} m  bot {scores:?}\n", i + 1, h.name);
                if best > par + 1 || scores.iter().any(|s| *s > par + 3) {
                    bad.push(format!("{} plays too hard: {scores:?}", h.name));
                }
                total += scores.iter().sum::<u32>();
            }
        }
        println!("{report}");
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        println!("average round {:.1}", total as f64 / 3.0);
        assert!((60.0..86.0).contains(&(total as f64 / 3.0)), "{} plays to {total}/3", c.name);
    }
}

#[test]
fn land_is_the_same_every_time() {
    let c = &all()[0];
    let (a, b) = (HoleMap::new(&c.holes[2], 5, 0), HoleMap::new(&c.holes[2], 5, 0));
    assert!(a.grid == b.grid && a.plants == b.plants && a.people == b.people);
}

#[test]
fn golfers_and_achievements_load() {
    let g = golfers();
    assert_eq!(g.len(), 3);
    for who in &g {
        assert!(who.skill(20).control > who.skill(1).control && who.lines.hello.len() > 1);
    }
    let longest = g.iter().max_by(|a, b| a.start.strength.total_cmp(&b.start.strength)).unwrap();
    assert_eq!(longest.name, "Crappy Gilmoor");
    let a = achievements();
    assert!(a.len() >= 60, "{} achievements", a.len());
    let mut ids: Vec<_> = a.iter().map(|x| x.id.clone()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), a.len());
    for x in &a {
        let up = !x.metric.lower_is_better();
        assert!(x.tiers.windows(2).all(|w| (w[1] > w[0]) == up), "{} tiers out of order", x.id);
    }
}

/// Shorter tees are on dry, level ground, really shorter, and playable.
#[test]
fn every_hole_plays_from_three_tees() {
    let bag = bot::Bag::new(Skill { strength: 0.75, ..Skill::default() });
    for c in all() {
        let (mut bad, mut short, mut totals) = (Vec::new(), 0, [0.0; 3]);
        for (i, h) in c.holes.iter().enumerate() {
            let m = HoleMap::new(h, hole_seed(&c, i), 0);
            let mut line = format!("{:2} {:16}", i + 1, h.name);
            for (tee, total) in totals.iter_mut().enumerate() {
                let f = m.facts_from(tee);
                *total += m.length_from(tee);
                line += &format!("{:5.0}", m.length_from(tee));
                if m.surface(f.tee.x, f.tee.z) != Surface::Tee {
                    bad.push(format!("{} tee {tee}: ball on {:?}", h.name, m.surface(f.tee.x, f.tee.z)));
                }
                let n = m.normal(f.tee.x, f.tee.z);
                if n.x.hypot(n.z) / n.y > 0.03 {
                    bad.push(format!("{} tee {tee} slopes {:.1}%", h.name, n.x.hypot(n.z) / n.y * 100.0));
                }
                if tee > 0 {
                    short += (m.length_from(tee) < m.length_from(tee - 1) - 8.0) as i32;
                    let r = bot::play_from(&m, tee, &bag, 0.7, Air::default(), PuttRule::default(), &mut Rng::new(3));
                    line += &format!(" ({})", r.score);
                    if r.score > h.par + 4 {
                        bad.push(format!("{} tee {tee}: the bot needs {}", h.name, r.score));
                    }
                }
            }
            println!("{line}");
        }
        println!("{totals:.0?} m, {short} of 36 shorter tees");
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        assert!(short >= 28 && totals[1] < totals[0] * 0.93 && totals[2] < totals[1] * 0.94);
    }
}
