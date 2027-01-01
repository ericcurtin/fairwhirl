// SPDX-License-Identifier: Apache-2.0
//! How often a round brings special effects. Too seldom is dull, too often is nothing special.

use fairwhirl_content::{HoleMap, bot, courses, golfers, hole_seed};
use fairwhirl_core::{
    Club, Rng,
    flight::{Air, Sim},
    round::{HolePlay, PuttRule, Putting},
    wow::{Bird, Row, Shot, judge},
};

/// In all rounds of one sort.
#[derive(Default, Debug)]
struct Seen {
    rounds: f64,
    steps: [f64; 4],
    /// Holes with at least one.
    holes: f64,
    birds: [f64; 4],
    fires: f64,
    strokes: f64,
}

impl Seen {
    fn per_round(&self, x: f64) -> f64 {
        x / self.rounds
    }
}

fn play(maps: &[HoleMap], bag: &bot::Bag, form: f64, seed: u64, seen: &mut Seen) {
    let rule = PuttRule { putting: Putting::OnScreen, ..Default::default() };
    let mut row = Row::default();
    seen.rounds += 1.0;
    for (i, map) in maps.iter().enumerate() {
        let mut rng = Rng::new(seed * 977 + i as u64 * 31 + 5);
        let mut play = HolePlay::new(map.facts_from(0));
        let mut any = false;
        while play.finished.is_none() {
            let before = play.to_pin();
            let s = bot::swing(map, &play, bag, (form, bot::Hands::Calm), Air::default(), Default::default(), rule, &mut rng);
            let mut sim = Sim::new(play.ball, s.launch, s.plan.heading, Air::default(), Some(map.pin));
            if s.plan.club != Club::Putter {
                sim.twist = s.strike.spare();
            }
            sim.finish(map);
            play.apply(&sim, s.plan.club, &s.launch, s.plan.heading, map, rule);
            let r = play.shots[play.shots.len() - 1];
            let shot = Shot {
                club: r.club,
                contact: fairwhirl_core::swing::word(&s.strike, s.contact),
                from: r.from,
                end: r.end,
                outcome: r.outcome,
                before,
                left: r.left,
                total: r.total,
                usual: bag.total(r.club, 1.0),
                over: play.finished.map(|_| (play.score(), play.score() as i32 - play.facts.par as i32)),
            };
            if let Some(v) = judge(&shot) {
                seen.steps[v.step as usize] += 1.0;
                any = true;
                if let Some(b) = v.bird {
                    seen.birds[b as usize] += 1.0;
                }
            }
            seen.fires += row.add(&shot) as u8 as f64;
        }
        seen.strokes += play.score() as f64;
        seen.holes += any as u8 as f64;
    }
}

fn many(level: u32, form: f64, rounds: u64) -> Seen {
    let c = &courses()[0];
    let maps: Vec<_> = (0..18).map(|i| HoleMap::new(&c.holes[i], hole_seed(c, i), 1)).collect();
    let bag = bot::Bag::new(golfers()[0].skill(level));
    let mut seen = Seen::default();
    for seed in 0..rounds {
        play(&maps, &bag, form, seed, &mut seen);
    }
    seen
}

#[test]
#[ignore = "prints a table"]
fn table() {
    std::thread::scope(|s| {
        for level in [1, 20] {
            for form in [-2.0, -1.0, 0.0, 0.5, 1.0] {
                s.spawn(move || {
                    let n = many(level, form, 24);
                    let p = |x: f64| format!("{:6.2}", n.per_round(x));
                    println!(
                        "WOW level {level:2} form {form:4}: strokes {} holes with some {} | steps {:?} | {:?}.. {:?} | fires {}",
                        p(n.strokes),
                        p(n.holes),
                        n.steps.map(p),
                        Bird::Birdie,
                        n.birds.map(p),
                        p(n.fires)
                    );
                });
            }
        }
    });
}
