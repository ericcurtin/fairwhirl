// SPDX-License-Identifier: Apache-2.0
//! Yardages, caddie advice and computer players.

use crate::{shape::sq, terrain::HoleMap};
use alloc::{vec, vec::Vec};
use fairwhirl_core::{
    Air, Club, Ground, Launch, Phase, Rng, Sim, Surface,
    flight::yardage,
    ground::Lies,
    round::{HolePlay, HoleResult, PuttRule},
    swing::{Assist, Intent, ShotKind, Situation, Skill, Stance, Strike, resolve},
};
use glam::{DVec2, DVec3};

const POWERS: [f64; 8] = [0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0];

/// How far each club goes for one golfer, metres on the level.
#[derive(Clone, Debug)]
pub struct Bag {
    carry: Vec<[f64; 8]>,
    total: Vec<[f64; 8]>,
    pub skill: Skill,
    /// Real clubs, and what a bad lie costs them.
    real: Option<Lies>,
}

impl Bag {
    pub fn new(skill: Skill) -> Self {
        Self::fill(skill, None)
    }
    /// The clubs of somebody who hits real balls, `pace` times as fast as a tour player.
    pub fn real(pace: f64, lies: Lies) -> Self {
        Self::fill(Skill { strength: pace, recovery: 0.0, ..Skill::default() }, Some(lies))
    }
    fn fill(skill: Skill, real: Option<Lies>) -> Self {
        let mut bag = Self { carry: Vec::new(), total: Vec::new(), skill, real };
        for c in &Club::ALL[..14] {
            let y = POWERS.map(|p| yardage(bag.level(*c, p), Air::default()));
            bag.carry.push(y.map(|y| y.0));
            bag.total.push(y.map(|y| y.1));
        }
        bag
    }
    fn level(&self, club: Club, power: f64) -> Launch {
        match self.real {
            Some(_) => club.usual(power * self.skill.strength),
            None => club.launch(power, self.skill.strength),
        }
    }
    /// Share of ball speed left from a lie.
    pub fn keeps(&self, lie: Surface) -> f64 {
        self.real.map_or(lie.feel().speed, |l| l.keeps(lie).0)
    }
    /// The launch to expect. The slope under a mat is level, so it only counts on screen.
    pub fn launch(&self, club: Club, power: f64, lie: Surface, stance: Stance) -> Launch {
        match self.real {
            Some(l) => l.play(self.level(club, power), lie),
            None => expected(club, power, lie, self.skill, stance),
        }
    }
    pub fn carry(&self, club: Club, power: f64) -> f64 {
        self.carry.get(club as usize).map_or(0.0, |t| lookup(t, power))
    }
    pub fn total(&self, club: Club, power: f64) -> f64 {
        self.total.get(club as usize).map_or(0.0, |t| lookup(t, power))
    }
    /// Power for a carry, or full power if it is out of reach.
    pub fn power_for(&self, club: Club, carry: f64) -> f64 {
        let Some(t) = self.carry.get(club as usize) else { return 1.0 };
        if carry <= t[0] {
            return (POWERS[0] * libm::sqrt((carry / t[0]).max(0.0))).max(0.08);
        }
        for i in 0..7 {
            if carry <= t[i + 1] {
                return POWERS[i] + 0.1 * (carry - t[i]) / (t[i + 1] - t[i]).max(1e-6);
            }
        }
        1.0
    }
    /// The shortest club that carries this far, from a lie.
    pub fn club_for(&self, carry: f64, lie: Surface) -> Club {
        let keep = self.keeps(lie);
        let first = if lie == Surface::Tee { 0 } else { 1 };
        let longest = match lie {
            Surface::Sand => Club::Iron8,
            Surface::DeepRough => Club::Iron6,
            Surface::Rough => Club::Hybrid4,
            _ => Club::ALL[first],
        };
        (longest as usize..14).rev().map(|i| Club::ALL[i]).find(|c| self.carry(*c, 1.0) * keep >= carry * 1.01).unwrap_or(longest)
    }
}

fn lookup(t: &[f64; 8], p: f64) -> f64 {
    if p <= 0.3 {
        return t[0] * sq((p / 0.3).max(0.0));
    }
    let u = (p - 0.3) / 0.1;
    let i = (u as usize).min(6);
    t[i] + (t[i + 1] - t[i]) * (u - i as f64)
}

pub fn heading(from: DVec3, to: DVec2) -> f64 {
    libm::atan2(to.x - from.x, -(to.y - from.z))
}

/// Slope under the feet for a shot along a heading.
pub fn stance(ground: &impl Ground, p: DVec3, heading: f64) -> Stance {
    let n = ground.normal(p.x, p.z);
    let (s, c) = (libm::sin(heading), libm::cos(heading));
    let ahead = -(n.x * s - n.z * c) / n.y;
    // The golfer stands left of the line, so a fall to the left puts the ball above the feet.
    let right = -(n.x * c + n.z * s) / n.y;
    Stance { up: libm::atan(ahead).to_degrees(), side: libm::atan(right).to_degrees() }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub club: Club,
    pub power: f64,
    pub heading: f64,
    /// Where it should finish.
    pub target: DVec3,
}

/// Rough strokes still to play from a spot.
fn to_go(left: f64, lie: Surface, phase: Phase) -> f64 {
    if phase == Phase::Holed {
        return 0.0;
    }
    let on = match lie {
        Surface::Green => return 1.0 + (left / 16.0).min(1.3),
        Surface::Fringe => return 1.25 + (left / 16.0).min(1.3),
        Surface::Fairway | Surface::Tee | Surface::FirstCut => 0.0,
        Surface::Rough => 0.22,
        Surface::Waste => 0.32,
        Surface::Path | Surface::Beach | Surface::Sand => 0.5,
        Surface::DeepRough => 0.55,
        Surface::Rock => 0.9,
        Surface::Water => 1.6,
    };
    let lost = if phase == Phase::Lost { 1.8 } else { 0.0 };
    2.2 + left / 175.0 + on + lost
}

/// Picks a sensible shot by trying a few in the simulation. With `full` it keeps to full
/// swings, which is what people want from a real club.
pub fn plan(map: &HoleMap, ball: DVec3, lie: Surface, bag: &Bag, air: Air, full: bool) -> Plan {
    let at = DVec2::new(ball.x, ball.z);
    let pin = map.pin;
    let left = at.distance(pin);
    let long = bag.club_for(1e9, lie);
    let reach = bag.total(long, 1.0) * bag.keeps(lie);
    let mut goals = vec![pin];
    if left > reach * 0.96 {
        let axis = map.land.axis();
        let here = axis.near(at).along;
        goals = [0.98, 0.88, 0.76, 0.62].map(|k| axis.at((here + reach * k).min(axis.length()))).to_vec();
        goals.push(pin);
    }
    let mut best = (f64::MAX, Plan { club: long, power: 1.0, heading: heading(ball, pin), target: ball });
    for goal in goals {
        let d = at.distance(goal);
        let rise = map.height(goal.x, goal.y) - ball.y;
        let want = (d + rise * 0.9 - if d > 60.0 { 4.0 } else { 1.0 }).max(3.0);
        let first = bag.club_for(want, lie);
        let clubs = if full { vec![first] } else { vec![first, first.step(-1), first.step(1)] };
        for club in clubs {
            if lie != Surface::Tee && club == Club::Driver {
                continue;
            }
            let power = if full && club != Club::Lob { 1.0 } else { bag.power_for(club, want / bag.keeps(lie)) };
            // Close to a steep bank the power for the distance is too little to get over it.
            let harder: &[f64] = if left < 60.0 && rise > d * 0.12 { &[1.0, 1.3, 1.7] } else { &[1.0] };
            for (more, turn) in harder.iter().flat_map(|m| [0.0, -2.5, 2.5, -6.0, 6.0, -11.0, 11.0].map(|t| (*m, t))) {
                let power = (power * more).min(1.0);
                let aim = heading(ball, goal) + f64::to_radians(turn);
                let go = |power: f64| {
                    let l = bag.launch(club, power, lie, stance(map, ball, aim));
                    let mut sim = Sim::new(ball, l, aim, air, Some(pin));
                    sim.finish(map);
                    let end = sim.ball.pos;
                    let left = DVec2::new(end.x, end.z).distance(pin);
                    (to_go(left, map.surface(end.x, end.z), sim.ball.phase), end)
                };
                let (mut score, end) = go(power);
                // Trouble just past the landing spot counts too.
                for side in [-9.0, 9.0] {
                    let q = DVec2::new(end.x + side * libm::cos(aim), end.z + side * libm::sin(aim));
                    score += match map.surface(q.x, q.y) {
                        Surface::Water => 0.28,
                        Surface::Rock => 0.15,
                        _ if map.out_of_bounds(q.x, q.y) => 0.25,
                        _ => 0.0,
                    };
                }
                // Up a bank a ball a little short comes all the way back.
                if left < 60.0 {
                    score = score * 0.6 + go(power * 0.93).0 * 0.4;
                    // And one that lies where it lay was for nothing.
                    score += if end.distance(ball) < 4.0 && left > 5.0 { 0.6 } else { 0.0 };
                }
                if score < best.0 {
                    best = (score, Plan { club, power, heading: aim, target: end });
                }
            }
        }
    }
    best.1
}

/// The launch of a clean swing with no luck involved.
pub fn expected(club: Club, power: f64, lie: Surface, skill: Skill, stance: Stance) -> Launch {
    let steady = Skill { control: 1.0, ..skill };
    let sit =
        Situation { club, lie, stance, skill: steady, intent: Intent::default(), assist: Assist::Relaxed, kind: ShotKind::Full };
    let mut l = resolve(&Strike { power, line: 0.0, ..Default::default() }, &sit, &mut Rng::new(0)).0;
    l.direction = -stance.side.clamp(-20.0, 20.0) * 0.25;
    l
}

/// Plays a hole. `form` is 0 for a hacker, 1 for a tour player.
pub fn play_hole(map: &HoleMap, bag: &Bag, form: f64, air: Air, rule: PuttRule, rng: &mut Rng) -> HoleResult {
    play_from(map, 0, bag, form, air, rule, rng)
}

/// What somebody does with the boost and the spin in the air.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hands {
    /// Nothing.
    Calm,
    /// Both with every shot, the spin anywhere.
    Wild,
    /// The boost with every driver.
    Boost,
    /// The best spin of nine, as only a computer knows it.
    Spin,
}

/// The same from one of the three tees.
pub fn play_from(map: &HoleMap, tee: usize, bag: &Bag, form: f64, air: Air, rule: PuttRule, rng: &mut Rng) -> HoleResult {
    play_with(map, tee, bag, (form, Hands::Calm), air, rule, rng)
}

/// Turns the ball in the air, half a second after the strike.
fn spin(sim: &mut Sim, map: &HoleMap, hands: Hands, rng: &mut Rng) {
    if matches!(hands, Hands::Calm | Hands::Boost) {
        return;
    }
    for _ in 0..120 {
        sim.step(map, &mut |_| {});
    }
    let push = if hands == Hands::Wild {
        let a = rng.range(0.0, core::f64::consts::TAU);
        DVec2::new(libm::cos(a), libm::sin(a))
    } else {
        let all = (0..9).map(|i| DVec2::new((i % 3) as f64 - 1.0, (i / 3) as f64 - 1.0));
        let cost = |push: &DVec2| {
            let mut s = sim.clone();
            s.turn(*push);
            let end = s.finish(map).pos;
            let left = DVec2::new(end.x, end.z).distance(map.pin);
            to_go(left, map.surface(end.x, end.z), s.ball.phase)
        };
        all.min_by(|a, b| cost(a).total_cmp(&cost(b))).unwrap_or_default()
    };
    sim.turn(push);
}

pub fn play_with(
    map: &HoleMap,
    tee: usize,
    bag: &Bag,
    (form, hands): (f64, Hands),
    air: Air,
    rule: PuttRule,
    rng: &mut Rng,
) -> HoleResult {
    let mut play = HolePlay::new(map.facts_from(tee));
    let loose = 1.0 - form.clamp(0.0, 1.0);
    while play.finished.is_none() {
        let p = plan(map, play.ball, play.lie, bag, air, false);
        let off = p.power * (1.0 + rng.normal() * (0.012 + 0.05 * loose));
        let strike = Strike {
            // Going on to the end is easy, stopping before it is not.
            power: if p.power > 0.99 { 1.0 } else { off.clamp(0.02, 1.0) },
            tempo: rng.normal() * 0.6 * loose,
            line: rng.normal() * (0.8 + 4.5 * loose),
            bend: rng.normal() * 5.0 * loose,
            boost: match hands {
                Hands::Wild => 1.0,
                Hands::Boost if p.club == Club::Driver => 1.0,
                _ => 0.0,
            },
        };
        let sit = Situation {
            club: p.club,
            lie: play.lie,
            stance: stance(map, play.ball, p.heading),
            skill: bag.skill,
            intent: Intent::default(),
            assist: Assist::Standard,
            kind: ShotKind::Full,
        };
        let (l, _) = resolve(&strike, &sit, rng);
        let mut sim = Sim::new(play.ball, l, p.heading, air, Some(map.pin));
        if p.club != Club::Putter {
            sim.twist = strike.spare();
            spin(&mut sim, map, hands, rng);
        }
        sim.finish(map);
        play.apply(&sim, p.club, &l, p.heading, map, rule);
    }
    play.result(rule.putting)
}
