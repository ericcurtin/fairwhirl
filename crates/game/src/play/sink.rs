// SPDX-License-Identifier: Apache-2.0
//! For demo scripts: a shot that goes into the hole, from wherever the ball lies.

use super::*;
use fairwhirl_content::bot::Hands;
use fairwhirl_core::{flight::Phase, swing::Contact};

/// Looks for a launch near a good one that ends in the cup, or `off` metres from it, and hits it.
pub fn sink(In(off): In<f64>, mut g: ResMut<Game>, r: Res<Round>) {
    let (turn, mut rng) = (r.turn, Rng::new(5));
    let (map, play) = (g.map.clone(), g.plays[turn].clone());
    let s = bot::swing(&map, &play, g.bag(turn), (1.0, Hands::Calm), g.air, g.turf, r.rule_of(turn), &mut rng);
    let (club, heading) = (s.plan.club, s.plan.heading);
    let tee = play.lie == Surface::Tee && club != Club::Putter;
    let up = map.height(play.ball.x, play.ball.z) + if tee { tee_lift(club) } else { 0.0 };
    let left = |l: &Launch| {
        let mut sim = Sim::new(glam::DVec3::new(play.ball.x, up, play.ball.z), *l, heading, g.air, Some(map.pin));
        sim.turf = g.turf;
        sim.twist = s.strike.spare();
        let end = sim.finish(&*map).pos;
        let d = (end.x - map.pin.x).hypot(end.z - map.pin.y);
        match sim.ball.phase == Phase::Holed {
            true if off == 0.0 => 0.0,
            true => 9.0,
            false if off > 0.0 && (d - off).abs() < 0.1 => 0.0,
            false => (d - off).abs(),
        }
    };
    let (mut best, mut wide) = ((left(&s.launch), s.launch), 1.0);
    for _ in 0..20_000 {
        if best.0 == 0.0 {
            break;
        }
        let mut l = best.1;
        l.speed *= 1.0 + rng.normal() * 0.03 * wide;
        l.direction += rng.normal() * 1.2 * wide;
        if club != Club::Putter {
            l.angle += rng.normal() * wide;
        }
        let d = left(&l);
        if d < best.0 { best = (d, l) } else { wide = if wide < 0.02 { 1.0 } else { wide * 0.97 } }
    }
    info!("sink: {:.2} m left", best.0);
    (g.club, g.heading) = (club, heading);
    g.fixed = Some((best.1, Contact::Perfect));
    g.commit(s.strike, None, SwingStyle::Smooth);
}
