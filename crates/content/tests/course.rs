// SPDX-License-Identifier: Apache-2.0
use fairwhirl_content::{
    HoleMap,
    awards::achievements,
    bot::{self, Bag, Hands, play_with},
    course, golfers, hole_seed, review, solids,
};
use fairwhirl_core::{
    Air, BallEvent, Ground, Launch, Phase, Rng, Sim, Surface,
    round::{PuttRule, Putting, Tees, has_room, past_water, relief, tees_for},
    units::YARD,
};
use glam::{DVec2, DVec3, Vec3Swizzles};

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
    assert!(g.len() >= 5);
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

/// Somebody who cannot carry the water still gets round.
#[test]
fn water_in_the_way_has_a_drop_zone_past_it() {
    let c = &all()[0];
    let mut found = vec![];
    for (i, h) in c.holes.iter().enumerate() {
        let m = HoleMap::new(h, hole_seed(c, i), 0);
        for tee in 0..3 {
            let f = m.facts_from(tee);
            let Some(p) = past_water(f.tee, f.pin, &m) else { continue };
            let left = p.xz().distance(f.pin);
            assert!(m.water(p.x, p.z).is_none() && !m.out_of_bounds(p.x, p.z) && left < f.tee.xz().distance(f.pin));
            found.push((i + 1, tee));
        }
    }
    assert!(found.contains(&(7, 0)), "{found:?}");
}

#[test]
fn tees_suit_the_carries_of_the_player() {
    let c = &all()[0];
    let holes: Vec<_> = (0..c.holes.len())
        .map(|i| {
            let m = HoleMap::new(&c.holes[i], hole_seed(c, i), 0);
            (m.hole.par, [0, 1, 2].map(|t| m.length_from(t)))
        })
        .collect();
    let best = |yards: f64| tees_for(yards * YARD, holes.iter().copied());
    assert_eq!((best(120.0), best(235.0), best(280.0)), (Some(Tees::Front), Some(Tees::Middle), Some(Tees::Back)));
    assert_eq!(tees_for(140.0 * YARD, [holes[6]].into_iter()), None, "hole 7 has one tee");
}

fn maps() -> Vec<(String, HoleMap)> {
    let holes = |c: course::Course| (0..c.holes.len()).map(move |i| (i, HoleMap::new(&c.holes[i], hole_seed(&c, i), 0)));
    all().into_iter().flat_map(holes).map(|(i, m)| (format!("hole {}", i + 1), m)).collect()
}

/// The houses that only packed courses have, each alone on the first fairway.
fn houses() -> Vec<(String, HoleMap)> {
    let c = &all()[0];
    let stand = |name: &str| {
        let mut h = c.holes[0].clone();
        h.sites = vec![course::Site(name.into(), 0.0, 170.0, 30.0, 1.0)];
        h.woods.clear();
        h.rows.clear();
        (name.to_string(), HoleMap::new(&h, hole_seed(c, 0), 0))
    };
    ["villa_a", "villa_b", "villa_c", "villa_d", "villa_e", "garage_a", "garage_b"].map(stand).into()
}

/// Balls rolled and struck at every building, wall and rock of every hole, from all sides.
#[test]
fn nothing_solid_lets_a_ball_through() {
    let (mut moved, mut tight) = (0, 0);
    let (mut bad, mut stopped, mut longest, mut taken) = (vec![], std::collections::BTreeMap::new(), 0.0f64, vec![]);
    for (hole, map) in maps().into_iter().chain(houses()) {
        for (name, ..) in &map.sites {
            let known = map.solids.iter().any(|s| s.name == *name) || solids::GIVES_WAY.contains(&name.as_str());
            assert!(known, "{hole}: a ball passes {name}, run `cargo xtask solids`");
        }
        for s in map.solids.iter().filter(|s| map.covers(s.at.x, s.at.z)) {
            // The middle of a ball, seen from the model.
            let within_of = |s: &solids::Solid, p: DVec3| {
                let p = p + DVec3::Y * 0.021;
                s.blocks.iter().any(|b| {
                    let [x, y, z] = [DVec3::X, DVec3::Y, DVec3::Z].map(|a| (s.place(a) - s.at).normalize());
                    let k = (s.place(DVec3::X) - s.at).length();
                    let q = DVec3::new((p - s.at).dot(x), (p - s.at).dot(y), (p - s.at).dot(z)) / k;
                    q.cmpgt(b.lo + 0.002).all() && q.cmplt(b.hi - 0.002).all()
                })
            };
            let within = |p: DVec3| within_of(s, p);
            let ends = |b: &solids::Block| b.lo.xz().abs().max(b.hi.xz().abs()).length() * 1.2;
            let wide = s.blocks.iter().map(ends).fold(0.0, f64::max);
            // There is no rolling on the sea.
            let wet = map.water(s.at.x, s.at.z).is_some();
            let hits = stopped.entry((hole.clone(), s.name.clone())).or_insert(0);
            for i in 0..24 {
                let a = i as f64 * 0.2618;
                let far = wide + 1.5;
                let way = DVec2::from_angle(a);
                let side = way.perp() * ((i * 7 % 11) as f64 / 5.0 - 1.0) * (wide * 0.5).min(3.0);
                let from = DVec2::new(s.at.x, s.at.z) - way * far + side;
                let start =
                    DVec3::new(from.x, map.height(from.x, from.y).max(map.water(from.x, from.y).unwrap_or(-99.0)), from.y);
                for (speed, up, high) in
                    [(6.0, 0.0, 0.0), (14.0, 0.0, 0.0), (25.0, 3.0, 0.3), (60.0, 1.0, 0.2), (22.0, 48.0, 0.0)]
                {
                    let launch = Launch { speed, angle: up, ..Launch::default() };
                    let heading = libm::atan2(way.x, -way.y);
                    let mut sim =
                        Sim::new(start + DVec3::Y * if wet { 0.4 + high } else { high }, launch, heading, Air::default(), None);
                    let mut met = false;
                    // Nor in the next piece of a wall.
                    if map.solids.iter().any(|s| within_of(s, sim.ball.pos)) {
                        continue;
                    }
                    let (mut inside, mut near) = (None, 0.0);
                    while !sim.ball.phase.done() {
                        let was = sim.ball.pos;
                        sim.step(&map, &mut |e| met |= e == BallEvent::Post);
                        if sim.ball.phase == Phase::Resting && sim.ball.pos.distance(was) > 0.1 {
                            taken.push(format!("{hole}: {} at {:.2}, {speed} m/s, {up} degrees, side {i}", s.name, s.find(was)));
                        }
                        if (sim.ball.pos - s.at).xz().length() < wide + 1.0 {
                            near = sim.time;
                        }
                        if within(sim.ball.pos) {
                            inside = inside.or(Some(sim.ball.pos));
                        }
                    }
                    *hits += met as u32;
                    longest = longest.max(near);
                    bad.extend(inside.map(|p| format!("{hole}: in {} at {p:.2}, {speed} m/s, {up} degrees, side {i}", s.name)));
                    if sim.ball.phase == Phase::Resting {
                        let y = map.height(sim.ball.pos.x, sim.ball.pos.z);
                        assert!((sim.ball.pos.y - y).abs() < 0.01, "{hole}: rests on {}", s.name);
                        // From there it can be played, or it is dropped where it can.
                        let on = relief(sim.ball.pos, map.pin, &map);
                        moved += u32::from(on.is_some());
                        let p = on.unwrap_or(sim.ball.pos);
                        tight += u32::from(!has_room(p.xz(), &map));
                    }
                }
            }
        }
    }
    println!("{stopped:?}\nat most {longest:.1} s at one place, {moved} moved, {tight} without room");
    assert!(tight == 0, "no room to play {tight} balls");
    assert!(longest < 20.0 && taken.is_empty(), "caught for {longest:.1} s, never came down: {taken:?}");
    assert!(bad.is_empty(), "{} times\n{}", bad.len(), bad[..bad.len().min(30)].join("\n"));
    let missed: Vec<_> = stopped.iter().filter(|s| *s.1 == 0).collect();
    assert!(missed.is_empty(), "never hit: {missed:?}");
}

/// A ball beside or in a bush of any hole: whoever plays it, from either side, does not stand in the bush.
#[test]
fn nobody_stands_in_a_bush() {
    let (mut all, mut moved, mut furthest, mut stuck) = (0, 0, 0.0f64, vec![]);
    for (hole, map) in maps() {
        let bushes: Vec<_> = map.plants.iter().filter(|p| p.kind.build().bushy()).collect();
        for b in bushes.iter().step_by(bushes.len().div_ceil(150).max(1)) {
            for i in 0..16 {
                let p = b.pos.xz() + DVec2::from_angle(i as f64 * 2.4) * (i as f64 * 0.25);
                let lie = map.surface(p.x, p.y);
                if !map.covers(p.x, p.y) || map.out_of_bounds(p.x, p.y) || lie == Surface::Water {
                    continue;
                }
                let ball = DVec3::new(p.x, map.height(p.x, p.y), p.y);
                all += 1;
                let on = relief(ball, map.pin, &map);
                let q = on.map_or(p, |o| o.xz());
                if !has_room(q, &map) {
                    stuck.push(format!("{hole} at {p:.1}"));
                    continue;
                }
                moved += u32::from(on.is_some());
                furthest = furthest.max(q.distance(p));
                assert!(q.distance(map.pin) >= p.distance(map.pin) - 1e-9, "{hole}: nearer the hole");
                for left in [-1.0, 1.0] {
                    let way = (map.pin - q).normalize_or(DVec2::NEG_Y);
                    let foot = q + way.perp() * 0.75 * left;
                    // A twig at the elbow is no harm.
                    let foot = foot + (q - foot) * 0.1;
                    let up = DVec3::new(foot.x, map.height(foot.x, foot.y) + 0.9, foot.y);
                    assert!(!map.thicket(up), "{hole}: stands in a bush at {foot:.1}");
                }
            }
        }
    }
    println!("{all} balls, {moved} moved, at most {furthest:.1} m, {} without a place: {stuck:?}", stuck.len());
    assert!(all > 1000 && moved * 10 > all && stuck.len() * 200 <= all as usize, "{all}, {moved}, {stuck:?}");
}

/// The same land, with or without its walls, and whether a ball met one.
struct Land<'a>(&'a HoleMap, bool, std::cell::Cell<bool>);

impl Ground for Land<'_> {
    fn wall(&self, a: DVec3, b: DVec3) -> Option<fairwhirl_core::ground::Wall> {
        let w = self.0.wall(a, b).filter(|_| self.1);
        self.2.set(self.2.get() || w.is_some());
        w
    }
    fn height(&self, x: f64, z: f64) -> f64 {
        self.0.height(x, z)
    }
    fn surface(&self, x: f64, z: f64) -> Surface {
        self.0.surface(x, z)
    }
    fn water(&self, x: f64, z: f64) -> Option<f64> {
        self.0.water(x, z)
    }
    fn out_of_bounds(&self, x: f64, z: f64) -> bool {
        self.0.out_of_bounds(x, z)
    }
    fn leaves(&self, p: DVec3) -> f64 {
        self.0.leaves(p)
    }
    fn post(&self, p: DVec3) -> Option<fairwhirl_core::ground::Post> {
        self.0.post(p)
    }
    fn thicket(&self, p: DVec3) -> bool {
        self.0.thicket(p)
    }
}

/// A shot that meets no wall ends exactly where it would without any.
#[test]
fn walls_change_no_other_shot() {
    let (mut same, mut met) = (0, 0);
    for (hole, map) in maps() {
        for i in 0..60 {
            let along = map.length() * (i / 12) as f64 / 5.0;
            let from = map.land.axis().at(along);
            let to = map.land.axis().at(along + 10.0) - from;
            let heading = libm::atan2(to.x, -to.y) + ((i % 12) as f64 - 5.5) * 0.09;
            let start = DVec3::new(from.x, map.height(from.x, from.y), from.y);
            let launch = Launch {
                speed: 30.0 + (i * 13 % 45) as f64,
                angle: 8.0 + (i * 7 % 30) as f64,
                spin: 3500.0,
                ..Launch::default()
            };
            let play = |walls| {
                let land = Land(&map, walls, false.into());
                let mut sim = Sim::new(start, launch, heading, Air::default(), Some(map.pin));
                sim.finish(&land);
                (sim.ball.pos, sim.landed, sim.time, land.2.get())
            };
            let (a, b) = (play(true), play(false));
            if a.3 {
                met += 1;
            } else {
                same += 1;
                assert_eq!(a, b, "{hole}, shot {i}");
            }
        }
    }
    println!("{same} the same, {met} met a wall");
    assert!(same > met * 10);
}

/// Larger galleries stand behind a rope.
#[test]
fn a_rope_is_in_front_of_every_large_gallery() {
    let mut bare = vec![];
    for (name, map) in maps() {
        for (x, d, n) in map.hole.crowd.iter().filter(|c| c.2 >= 14) {
            let at = fairwhirl_content::terrain::world((*x, *d));
            let near = |p: DVec3, room: f64| DVec2::new(p.x, p.z).distance(at) < room;
            let people = map.people.iter().filter(|p| near(p.pos, 9.0)).count();
            // Not only two posts beside each other.
            let posts: Vec<_> = map.ropes.iter().flatten().filter(|p| near(**p, 9.0)).collect();
            let long = posts.iter().flat_map(|a| posts.iter().map(|b| a.distance(**b))).fold(0.0, f64::max);
            if people >= 8 && long < 3.5 {
                bare.push(format!("{name}: {n} people at ({x}, {d}), {people} there, rope {long:.1} m"));
            }
        }
    }
    assert!(bare.is_empty(), "{} galleries without a rope\n{}", bare.len(), bare.join("\n"));
}

/// Balls, those on steep sand, seconds, shots out of it, and faults.
type Found = (u32, u32, f64, u32, Vec<String>);

/// Balls that fall into every bunker, all over it: none stays on its wall, and a player gets out from there.
#[test]
fn no_ball_lies_on_the_wall_of_a_bunker() {
    let bag = Bag::new(golfers::golfers()[0].skill(1));
    let one = |hole: &str, map: &HoleMap| {
        let (mut all, mut steep, mut longest, mut shots, mut bad) = (0, 0, 0.0f64, 0, vec![]);
        for (n, b) in map.hole.bunkers.iter().enumerate() {
            let (mid, size) = (fairwhirl_content::terrain::world(b.at()), b.size().0.max(b.size().1));
            let slope = |p: DVec3| map.normal(p.x, p.z).y.acos().to_degrees();
            let mut kept: Vec<DVec3> = vec![];
            let far = (size / 1.1).ceil() as i32;
            for (i, j) in (-far..=far).flat_map(|i| (-far..=far).map(move |j| (i, j))) {
                let p = mid + DVec2::new(i as f64, j as f64) * 1.1;
                if map.surface(p.x, p.y) != Surface::Sand {
                    continue;
                }
                let at = DVec3::new(p.x, map.height(p.x, p.y), p.y);
                // Straight down, and flat across the sand.
                for (speed, up, high) in [(0.0, 0.0, 0.3), (9.0, 6.0, 0.05)] {
                    let launch = Launch { speed, angle: up, ..Launch::default() };
                    let mut sim = Sim::new(at + DVec3::Y * high, launch, (i * 7 + j) as f64, Air::default(), None);
                    let mut time = 0.0;
                    while !sim.ball.phase.done() {
                        sim.step(map, &mut |_| ());
                        time += f64::from(map.surface(sim.ball.pos.x, sim.ball.pos.z) == Surface::Sand) / 240.0;
                    }
                    let end = sim.ball.pos;
                    all += 1;
                    steep += u32::from(slope(at) > 30.0);
                    longest = longest.max(time);
                    if sim.ball.phase != Phase::Resting || map.surface(end.x, end.z) != Surface::Sand {
                        continue;
                    }
                    if slope(end) > 30.5 {
                        bad.push(format!("{hole}, bunker {n}: rests on {:.0} degrees at {end:.1}", slope(end)));
                    }
                    if kept.iter().all(|k| k.distance(end) > 2.5) {
                        kept.push(end);
                    }
                }
            }
            for from in kept {
                let mut ball = from;
                for stroke in 1.. {
                    let plan = bot::plan(map, ball, Surface::Sand, &bag, Air::default(), false);
                    let stance = bot::stance(map, ball, plan.heading);
                    let mut sim = Sim::new(
                        ball,
                        bag.launch(plan.club, plan.power, Surface::Sand, stance),
                        plan.heading,
                        Air::default(),
                        None,
                    );
                    sim.finish(map);
                    (ball, shots) = (sim.ball.pos, shots + 1);
                    if map.surface(ball.x, ball.z) != Surface::Sand {
                        break;
                    }
                    if stroke > 3 {
                        bad.push(format!("{hole}, bunker {n}: still in it after {stroke} from {from:.1}"));
                        break;
                    }
                }
            }
        }
        (all, steep, longest, shots, bad)
    };
    let maps = maps();
    let found: Vec<_> = std::thread::scope(|s| {
        let all: Vec<_> = maps.iter().map(|(hole, map)| s.spawn(|| one(hole, map))).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let sum = |f: fn(&Found) -> u32| found.iter().map(f).sum::<u32>();
    let longest = found.iter().map(|f| f.2).fold(0.0, f64::max);
    println!(
        "{} balls, {} fell on steep sand, {} shots out of it, at most {longest:.1} s in it",
        sum(|f| f.0),
        sum(|f| f.1),
        sum(|f| f.3)
    );
    let bad: Vec<_> = found.iter().flat_map(|f| f.4.clone()).collect();
    assert!(bad.is_empty(), "{} times\n{}", bad.len(), bad[..bad.len().min(30)].join("\n"));
    assert!(sum(|f| f.1) > 100 && longest < 15.0, "{longest:.1} s in the sand");
}

/// A round of `n` tries on every hole: strokes on average.
fn average(form: f64, hands: Hands, n: u64) -> f64 {
    let course = &all()[0];
    let skill = golfers().iter().find(|g| g.id == "juno").unwrap().skill(5);
    let bag = Bag::new(skill);
    let rule = PuttRule { putting: Putting::None, ..Default::default() };
    let hole = |i: usize| {
        let map = HoleMap::new(&course.holes[i], hole_seed(course, i), i % 4);
        let one = |k: u64| {
            // The same luck for everybody.
            let mut rng = Rng::new(900 + k).fork(i as u64);
            let wind = DVec2::from_angle(k as f64) * 3.0;
            play_with(&map, 0, &bag, (form, hands), Air::at(0.0, 22.0, wind), rule, &mut rng).score as f64
        };
        (0..n).map(one).sum::<f64>() / n as f64
    };
    std::thread::scope(|s| {
        let all: Vec<_> = (0..course.holes.len()).map(|i| s.spawn(move || hole(i))).collect();
        all.into_iter().map(|t| t.join().unwrap()).sum()
    })
}

/// Pressing everything all the time loses against the same swing without it.
#[test]
fn a_good_swing_beats_pressing_everything() {
    let [calm, wild] = [Hands::Calm, Hands::Wild].map(|h| average(0.6, h, 4));
    assert!(wild > calm + 3.0, "calm {calm:.1}, everything {wild:.1}");
}

/// What the best use of the boost and of the spin in the air is worth in a round.
#[test]
#[ignore = "minutes"]
fn worth_of_boost_and_spin() {
    for form in [0.4, 0.6, 0.85, 1.0] {
        let [calm, boost, spin] = [Hands::Calm, Hands::Boost, Hands::Spin].map(|h| average(form, h, 40));
        println!("form {form}: {calm:.1} without, boost {:+.1}, spin {:+.1}", boost - calm, spin - calm);
        assert!((-1.0..1.5).contains(&(boost - calm)));
    }
}

#[test]
fn the_flags_of_the_range_stand_where_their_signs_say() {
    let c = course::range().expect("the range loads");
    let map = HoleMap::of(&c, 0, 0);
    let mut all: Vec<(DVec2, f64)> = c.holes[0].targets.iter().map(|g| (DVec2::new(g.at.0, -g.at.1), g.size.0)).collect();
    all.push((map.land.green_at(), c.holes[0].green.size.0));
    let flags: Vec<DVec3> =
        map.flags().into_iter().chain([DVec3::new(map.pin.x, map.spot(map.pin.x, map.pin.y).height as f64, map.pin.y)]).collect();
    for (i, yards) in [50.0, 75.0, 100.0, 125.0, 150.0, 200.0, 250.0].into_iter().enumerate() {
        let far = flags[i].xz().length() / 0.9144;
        assert!((far - yards).abs() < 1.0, "the flag for {yards} yd is {far:.1} yd away");
        let s = map.spot(flags[i].x, flags[i].z);
        assert!(s.green < -4.0 && s.bunker > 4.0, "the flag for {yards} yd stands on its green");
        // From the tee every green has a gap of its own, and nothing grows before it.
        let (at, wide) = all[i];
        for (j, (other, w)) in all.iter().enumerate().filter(|(j, _)| *j != i) {
            let apart = at.angle_to(*other).abs();
            assert!(apart > (wide * 0.8 / at.length() + w * 0.8 / other.length()), "{i} and {j} hide each other");
        }
        for p in &map.plants {
            let q = p.pos.xz();
            let (along, side) = (q.dot(at) / at.length(), q.perp_dot(at).abs() / at.length());
            assert!(
                !(along > 8.0 && along < at.length() && side < wide * along / at.length() + 2.0),
                "{:?} before {yards}",
                p.kind
            );
        }
        // Nearly level: a carry on it is a carry.
        assert!((flags[i].y - map.spot(0.0, 0.0).height as f64).abs() < 3.0, "{yards} yd: {:.1} m", flags[i].y);
    }
    assert!(map.people.is_empty());
    assert!(map.spot(13.0, 0.0).tee < 0.0 && map.spot(-13.0, 0.0).tee < 0.0, "room for everybody side by side");
    assert!(map.land.tees().iter().all(|t| t.at == DVec2::ZERO));
}

#[test]
fn only_the_range_writes_down_its_targets() {
    let text = |c: &course::Course| ron::to_string(&c.holes[0]).unwrap();
    assert!(!text(&all()[0]).contains("targets") && !text(&all()[0]).contains("tee:"), "older games would refuse the file");
    assert!(text(&course::range().unwrap()).contains("targets"));
}
