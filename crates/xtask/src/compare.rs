// SPDX-License-Identifier: Apache-2.0
//! Holds a packed course against the same course by the formula, hole by hole.

use crate::Result;
use fairwhirl_content::{HoleMap, bot, course, courses, hole_seed};
use fairwhirl_core::{
    Air, Ground, Rng, Sim, Surface,
    round::{HolePlay, PuttRule},
    swing::Skill,
};
use glam::DVec2;
use std::fs;

struct Row {
    text: String,
    scores: [u32; 2],
}

fn slope(m: &HoleMap, p: DVec2) -> DVec2 {
    let n = m.normal(p.x, p.y);
    DVec2::new(n.x, n.z) / n.y * 100.0
}

/// Every stroke of the bot in one try.
fn shots(m: &HoleMap, bag: &bot::Bag) -> String {
    let mut play = HolePlay::new(m.facts());
    let mut out = String::new();
    while play.finished.is_none() && out.len() < 900 {
        let p = bot::plan(m, play.ball, play.lie, bag, Air::default(), false);
        let l = bag.launch(p.club, p.power, play.lie, bot::stance(m, play.ball, p.heading));
        let mut sim = Sim::new(play.ball, l, p.heading, Air::default(), Some(m.pin));
        sim.finish(m);
        play.apply(&sim, p.club, &l, p.heading, m, PuttRule::default());
        out += &format!("| {:?} {:.0}% to ({:.0}, {:.0}) {:?} ", p.club, p.power * 100.0, play.ball.x, -play.ball.z, play.lie);
    }
    out
}

pub fn run(file: &str, rounds: u64) -> Result {
    let new = course::open(&fs::read(file)?)?;
    let all = courses();
    let old = all.iter().find(|c| c.id == new.id && c.pack.is_none()).ok_or("the older course is not there")?;
    let bag = bot::Bag::new(Skill::default());
    let one = |i: usize, h: &course::Hole| {
        let (a, b) = (HoleMap::new(h, hole_seed(old, i), 0), HoleMap::of(&new, i, 0));
        // Points a little off the grid of a metre, as far as play goes.
        let points = (0..a.cols * a.rows).map(|k| a.origin + DVec2::new((k % a.cols) as f64 + 0.37, (k / a.cols) as f64 + 0.61));
        let points: Vec<DVec2> = points.filter(|p| a.covers(p.x, p.y) && a.land.spot(*p).off < 45.0).collect();
        let (mut same, mut worst) = (0, [[0.0f64; 2]; 3]);
        let mut other = std::collections::BTreeMap::<String, usize>::new();
        for p in &points {
            let on = a.surface(p.x, p.y);
            let now = b.surface(p.x, p.y);
            same += (on == now) as usize;
            if on != now {
                *other.entry(format!("{on:?} to {now:?}")).or_default() += 1;
            }
            let k = match on {
                Surface::Green => 0,
                Surface::Fairway => 1,
                _ => 2,
            };
            worst[k][0] = worst[k][0].max((a.height(p.x, p.y) - b.height(p.x, p.y)).abs() * 1000.0);
            worst[k][1] = worst[k][1].max((slope(&a, *p) - slope(&b, *p)).length());
        }
        let steep = |m: &HoleMap| slope(m, m.pin).length();
        let play = |m: &HoleMap| -> Vec<u32> {
            let one = |s| bot::play_hole(m, &bag, 0.8, Air::default(), PuttRule::default(), &mut Rng::new(s)).score;
            (0..rounds).map(one).collect()
        };
        if std::env::var_os("SHOTS").is_some() {
            println!("{} {}\n{} {}", h.name, shots(&a, &bag), h.name, shots(&b, &bag));
        }
        let (x, y) = (play(&a), play(&b));
        let mut most: Vec<_> = other.into_iter().collect();
        most.sort_by_key(|m| std::cmp::Reverse(m.1));
        let most: String = most.iter().take(4).map(|(t, n)| format!("\n      {t}: {n} m2")).collect();
        let text = format!(
            "{:2} {:16} par {} {}  {:5.1} {:5.1} m  pin {:4.2} {:4.2} %  green {:4.1} mm {:4.2} %  fairway {:5.1} mm {:4.1} %  same ground {:5.1} %  plants {:3} {:3}  people {:3} {:3}  bot {x:?} {y:?}{}",
            i + 1,
            h.name,
            h.par,
            b.hole.par,
            a.length(),
            b.length(),
            steep(&a),
            steep(&b),
            worst[0][0],
            worst[0][1],
            worst[1][0],
            worst[1][1],
            100.0 * same as f64 / points.len() as f64,
            a.plants.len(),
            b.plants.len(),
            a.people.len(),
            b.people.len(),
            most,
        );
        Row { text, scores: [x.iter().sum(), y.iter().sum()] }
    };
    let rows = fairwhirl_content::review::each_hole(old, one);
    println!("    before and after; largest differences within 45 m of the line of play");
    rows.iter().for_each(|r| println!("{}", r.text));
    let sum = |k: usize| rows.iter().map(|r| r.scores[k]).sum::<u32>() as f64 / rounds as f64;
    println!("   bot {:.1} and {:.1} strokes a round", sum(0), sum(1));
    Ok(())
}
