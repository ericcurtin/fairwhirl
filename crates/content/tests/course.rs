// SPDX-License-Identifier: Apache-2.0
use fairwhirl_content::{HoleMap, awards::achievements, course, golfers, review};

fn all() -> Vec<course::Course> {
    course::COURSES.iter().map(|t| course::load(t).unwrap()).collect()
}

/// Par, lengths, pins, three tees, a bot on every hole, no walls, nobody in the line of play.
#[test]
fn every_course_is_sound_and_playable() {
    let mut bad = Vec::new();
    for c in all() {
        let r = review::review(&c);
        println!("{}: {:.1}\n{}", c.name, r.average, r.notes.join("\n"));
        bad.extend(r.faults.iter().map(|f| format!("{}, {f}", c.name)));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn no_two_holes_are_alike() {
    let all = all();
    let twins = review::twins(&all, review::TWINS);
    assert!(twins.is_empty(), "{twins:#?}");
    // A copy with small changes, or turned round, is found out.
    let mut copy = all[0].clone();
    copy.id = "copy".into();
    for h in &mut copy.holes {
        h.fairway.iter_mut().for_each(|p| *p = (-p.0 * 1.05, p.1 * 1.03, p.2));
        h.green.at = (-h.green.at.0 * 1.05, h.green.at.1 * 1.03);
        h.bunkers.iter_mut().for_each(|b| (b.0, b.1) = (-b.0 + 3.0, b.1 + 5.0));
        h.sea.iter_mut().flatten().for_each(|p| p.0 = -p.0);
        h.ponds.iter_mut().flat_map(|p| &mut p.edge).for_each(|p| p.0 = -p.0);
        h.woods.iter_mut().for_each(|w| w.at.0 = -w.at.0);
        h.green.tilt.1 = 360.0 - h.green.tilt.1;
        h.green.swells.iter_mut().for_each(|s| s.0 = -s.0);
    }
    let found = review::twins(&[all[0].clone(), copy], review::TWINS);
    assert!(found.len() >= 18, "only {} copies found", found.len());
}

/// Names, places and words are used once.
#[test]
fn courses_have_their_own_words() {
    let all = all();
    let mut seen = std::collections::HashSet::new();
    for c in &all {
        assert!(seen.insert(c.id.clone()) && seen.insert(c.name.clone()) && seen.insert(c.blurb.clone()), "{}", c.name);
        for h in &c.holes {
            assert!(seen.insert(h.name.clone()), "{}: {} is used twice", c.name, h.name);
            assert!(seen.insert(h.tip.clone()), "{}: a tip is used twice", c.name);
            assert!(h.tip.len() < 110, "{}: the tip of {} is long", c.name, h.name);
        }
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
    assert!(g.len() >= 3);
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
