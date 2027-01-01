// SPDX-License-Identifier: Apache-2.0
//! Yardages, caddie advice and computer players.

use crate::{shape::sq, terrain::HoleMap};
use alloc::{vec, vec::Vec};
use fairwhirl_core::{
    Air, Club, Ground, Launch, Phase, Rng, Sim, Surface,
    bag::{CLUBS, Habits},
    flight::{Turf, yardage},
    ground::Lies,
    round::{HolePlay, HoleResult, PuttRule},
    swing::{Assist, Contact, Intent, LONG_PUTT, ShotKind, Situation, Skill, Stance, Strike, putt_power, putt_speed, resolve},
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
    real: Option<(Habits, Lies)>,
    /// Clubs that stayed at home.
    out: [bool; CLUBS],
}

impl Bag {
    pub fn new(skill: Skill) -> Self {
        Self::fill(skill, None)
    }
    /// The clubs of somebody who hits real balls, each as far as they hit it.
    pub fn real(habits: Habits, lies: Lies) -> Self {
        let skill = Skill { strength: habits.pace, recovery: 0.0, ..Skill::default() };
        Self::fill(skill, Some((habits, lies))).without(habits.out)
    }
    /// The same with some clubs left out.
    pub fn without(self, out: [bool; CLUBS]) -> Self {
        Self { out, ..self }
    }
    pub fn leave_out(&mut self, out: [bool; CLUBS]) {
        self.out = out;
    }
    pub fn habits(&self) -> Option<&Habits> {
        self.real.as_ref().map(|r| &r.0)
    }
    fn fill(skill: Skill, real: Option<(Habits, Lies)>) -> Self {
        let mut bag = Self { carry: Vec::new(), total: Vec::new(), skill, real, out: [false; CLUBS] };
        for c in &Club::ALL[..14] {
            let y = POWERS.map(|p| yardage(bag.level(*c, p), Air::default()));
            bag.carry.push(y.map(|y| y.0));
            bag.total.push(y.map(|y| y.1));
        }
        bag
    }
    fn level(&self, club: Club, power: f64) -> Launch {
        match &self.real {
            Some((h, _)) => h.launch(club, power),
            None => club.launch(power, self.skill.strength),
        }
    }
    /// Share of ball speed left from a lie.
    pub fn keeps(&self, lie: Surface) -> f64 {
        self.real.as_ref().map_or(lie.feel().speed, |r| r.1.keeps(lie).0)
    }
    /// The launch to expect. The slope under a mat is level, so it only counts on screen.
    pub fn launch(&self, club: Club, power: f64, lie: Surface, stance: Stance) -> Launch {
        match &self.real {
            Some((_, l)) => l.play(self.level(club, power), lie),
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
    pub fn carries(&self, club: Club) -> bool {
        self.out.get(club as usize).is_none_or(|out| !out)
    }
    /// The next shorter (1) or longer (-1) club that is there, and the putter after the last one.
    pub fn next(&self, club: Club, by: i32) -> Club {
        let mut all = Club::ALL[..CLUBS].iter().copied().filter(|c| self.carries(*c));
        let next = match (club, by < 0) {
            (Club::Putter, true) => all.next_back(),
            (Club::Putter, false) => all.next(),
            (_, true) => all.rfind(|c| *c < club).or(Some(club)),
            (_, false) => all.find(|c| *c > club).or(Some(Club::Putter)),
        };
        next.unwrap_or(club)
    }
    /// The shortest club that carries this far, from a lie. If none does, the one that goes farthest.
    pub fn club_for(&self, carry: f64, lie: Surface) -> Club {
        let keep = self.keeps(lie);
        let longest = match lie {
            Surface::Tee => Club::Driver,
            Surface::Sand => Club::Iron8,
            Surface::DeepRough => Club::Iron6,
            Surface::Rough => Club::Hybrid4,
            _ => Club::Wood3,
        };
        let all = || Club::ALL[..CLUBS].iter().copied().filter(|c| self.carries(*c));
        let fits = || all().filter(|c| *c >= longest);
        let far = |a: &Club, b: &Club| self.total(*a, 1.0).total_cmp(&self.total(*b, 1.0));
        let enough = fits().rfind(|c| self.carry(*c, 1.0) * keep >= carry * 1.01);
        // Whoever left out all that suit the lie takes the shortest there is.
        enough.or_else(|| fits().rev().max_by(far)).or_else(|| all().next_back()).unwrap_or(longest)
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
        // Farther off it is the green of another hole.
        Surface::Green if left < 80.0 => return 1.0 + (left / 16.0).min(1.3),
        Surface::Fringe if left < 80.0 => return 1.25 + (left / 16.0).min(1.3),
        Surface::Green | Surface::Fringe => 0.4,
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
    let shortest = bag.next(Club::Putter, -1);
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
        let aside = |by| Some(bag.next(first, by)).filter(|c| *c != Club::Putter).unwrap_or(first);
        let clubs = if full { vec![first] } else { vec![first, aside(-1), aside(1)] };
        for club in clubs {
            if lie != Surface::Tee && club == Club::Driver {
                continue;
            }
            let power = if full && club != shortest { 1.0 } else { bag.power_for(club, want / bag.keeps(lie)) };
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

/// The line and the power of a putt that would go in, or as near as can be: rolled a few times and put right each time.
/// It is meant to go a little past.
pub fn putt(map: &HoleMap, ball: DVec3, turf: Turf) -> Plan {
    let at = DVec2::new(ball.x, ball.z);
    let left = at.distance(map.pin);
    let straight = heading(ball, map.pin);
    let past = 0.25 + left * 0.02;
    let (mut turn, mut far) = (0.0f64, left + past);
    let mut best = (f64::MAX, Plan { club: Club::Putter, power: putt_power(far), heading: straight, target: ball });
    for _ in 0..9 {
        let power = putt_power(far).clamp(0.02, 1.0);
        let l = Launch { speed: putt_speed(power * power * LONG_PUTT), ..Default::default() };
        let mut sim = Sim::new(ball, l, straight + turn, Air { wind: DVec2::ZERO, ..Air::default() }, Some(map.pin));
        sim.turf = turf;
        // Where it passes the hole, seen along the straight line, or how short it stays.
        let (on, side) =
            (DVec2::new(libm::sin(straight), -libm::cos(straight)), DVec2::new(libm::cos(straight), libm::sin(straight)));
        let mut miss = None;
        while !sim.ball.phase.done() {
            sim.step(map, &mut |_| {});
            let p = DVec2::new(sim.ball.pos.x, sim.ball.pos.z) - at;
            if miss.is_none() && p.dot(on) >= left {
                miss = Some(p.dot(side));
            }
        }
        let end = DVec2::new(sim.ball.pos.x, sim.ball.pos.z);
        let plan = Plan { club: Club::Putter, power, heading: straight + turn, target: sim.ball.pos };
        if sim.ball.phase == Phase::Holed {
            return plan;
        }
        let off = end.distance(map.pin);
        if off < best.0 {
            best = (off, plan);
        }
        let along = (end - at).dot(on);
        turn -= libm::atan2(miss.unwrap_or((end - at).dot(side)), left.max(0.3)) * 0.9;
        far = (far + (left + past - along) * 0.8).clamp(0.1, LONG_PUTT * 1.2);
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

/// One shot of a computer player: what was meant, and what became of it.
#[derive(Clone, Copy, Debug)]
pub struct Swing {
    pub plan: Plan,
    pub strike: Strike,
    pub launch: Launch,
    pub contact: Contact,
}

/// The next shot from where the ball lies. `form` is 0 for a hacker and 1 for a tour player; below 0, down to -2, for
/// somebody who has only begun.
#[allow(clippy::too_many_arguments)]
pub fn swing(
    map: &HoleMap,
    play: &HolePlay,
    bag: &Bag,
    (form, hands): (f64, Hands),
    air: Air,
    turf: Turf,
    rule: PuttRule,
    rng: &mut Rng,
) -> Swing {
    let loose = 1.0 - form.clamp(-2.0, 1.0);
    let putts = play.lie == Surface::Green && rule.putting.played_by_hand();
    let mut p = if putts { putt(map, play.ball, turf) } else { plan(map, play.ball, play.lie, bag, air, false) };
    let strike = if putts {
        // The slope is seen, but not all of it, and the pace is a feeling.
        let straight = heading(play.ball, map.pin);
        let bends = p.heading - straight;
        p.heading = straight + bends * (1.0 + rng.normal() * 0.14 * loose) + rng.normal() * f64::to_radians(0.25 + 0.75 * loose);
        let far = p.power * p.power * (1.0 + rng.normal() * (0.035 + 0.075 * loose));
        Strike { power: libm::sqrt(far.max(0.0004)).min(1.0), tempo: 0.0, line: 0.0, bend: 0.0, boost: 0.0 }
    } else {
        let off = p.power * (1.0 + rng.normal() * (0.012 + 0.05 * loose));
        Strike {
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
        }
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
    let (launch, contact) = resolve(&strike, &sit, rng);
    Swing { plan: p, strike, launch, contact }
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
    while play.finished.is_none() {
        let s = swing(map, &play, bag, (form, hands), air, Turf::default(), rule, rng);
        let mut sim = Sim::new(play.ball, s.launch, s.plan.heading, air, Some(map.pin));
        if s.plan.club != Club::Putter {
            sim.twist = s.strike.spare();
            spin(&mut sim, map, hands, rng);
        }
        sim.finish(map);
        play.apply(&sim, s.plan.club, &s.launch, s.plan.heading, map, rule);
    }
    play.result(rule.putting)
}

#[cfg(all(test, feature = "std"))]
mod strength {
    use super::*;

    /// How a computer golfer scores at each form. For whoever plans a rival.
    #[test]
    #[ignore = "prints a table"]
    fn scores_by_form() {
        let c = &crate::courses()[0];
        let maps: Vec<_> = (0..18).map(|i| HoleMap::new(&c.holes[i], crate::hole_seed(c, i), 1)).collect();
        let jobs: Vec<_> =
            crate::golfers().into_iter().flat_map(|g| [1, 10, 20].map(|l| (g.id.clone(), l, g.skill(l)))).collect();
        std::thread::scope(|s| {
            for (id, level, skill) in jobs {
                let maps = &maps;
                s.spawn(move || {
                    let bag = Bag::new(skill);
                    let mut line = std::format!("FORM {id:8} level {level:2}:");
                    for form in [-2.0, -1.0, 0.0, 0.5, 1.0] {
                        let (n, mut all, mut worst) = (4, std::vec![], 0);
                        let t = std::time::Instant::now();
                        for r in 0..n {
                            let mut sum = 0;
                            for (i, m) in maps.iter().enumerate() {
                                let mut rng = Rng::new(r * 977 + i as u64 * 31 + 5);
                                let rule = PuttRule { putting: fairwhirl_core::round::Putting::OnScreen, ..Default::default() };
                                let h = play_from(m, 0, &bag, form, Air::default(), rule, &mut rng);
                                sum += h.score as i32 - h.par as i32;
                                worst = worst.max(h.score);
                            }
                            all.push(sum as f64);
                        }
                        let mean = all.iter().sum::<f64>() / n as f64;
                        let sd = (all.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64).sqrt();
                        line += &std::format!(
                            "  {form:.2}: {mean:+5.1} +-{sd:3.1} ({:.2} s a hole)",
                            t.elapsed().as_secs_f64() / (n as f64 * 18.0)
                        );
                    }
                    std::println!("{line}");
                });
            }
        });
    }

    #[test]
    fn the_caddie_knows_what_this_player_does_with_each_club() {
        let usual = Bag::real(Habits::default(), Lies::default());
        let mut habits = Habits::default();
        // Slow with the 7 iron, and hits it high.
        let seven = Club::Iron7.usual(0.6);
        habits.own[Club::Iron7 as usize] = Some(Launch { angle: seven.angle + 4.0, ..seven });
        habits.own[Club::Iron5 as usize] = Some(Club::Iron5.usual(0.9));
        let own = Bag::real(habits, Lies::default());
        let far = |b: &Bag, c| b.carry(c, 1.0);
        assert!(far(&own, Club::Iron7) < far(&usual, Club::Iron7) - 20.0);
        assert!(far(&own, Club::Iron5) > far(&usual, Club::Iron5) + 8.0);
        // The distance the 7 iron had: now it takes a longer club.
        let d = far(&usual, Club::Iron7) * 0.98;
        assert_eq!(usual.club_for(d, Surface::Fairway), Club::Iron7);
        assert!(own.club_for(d, Surface::Fairway) < Club::Iron7);
        for c in [Club::Driver, Club::Iron7, Club::Lob] {
            assert!((own.power_for(c, own.carry(c, 0.75)) - 0.75).abs() < 1e-6);
        }
    }

    #[test]
    fn nobody_is_told_to_take_a_club_that_stayed_at_home() {
        let mut out = [false; CLUBS];
        for c in [Club::Driver, Club::Iron7, Club::Lob] {
            out[c as usize] = true;
        }
        let bag = Bag::real(Habits { out, ..Habits::default() }, Lies::default());
        let all = Bag::real(Habits::default(), Lies::default());
        for lie in [Surface::Tee, Surface::Fairway, Surface::Rough, Surface::DeepRough, Surface::Sand] {
            for d in (5..300).step_by(3) {
                let c = bag.club_for(d as f64, lie);
                assert!(bag.carries(c), "{c:?} for {d} from {lie:?}");
                let usual = all.club_for(d as f64, lie);
                assert!(c == usual || !bag.carries(usual), "{c:?} instead of {usual:?} for {d} from {lie:?}");
            }
        }
        // Up and down through what is there, the putter behind the last.
        let way = |from, by| std::iter::successors(Some(from), |c| Some(bag.next(*c, by))).take(14).collect::<Vec<_>>();
        let down = way(Club::Wood3, 1);
        assert_eq!((down[6], down[10], down[11], down[12]), (Club::Iron8, Club::Sand, Club::Putter, Club::Wood3));
        assert!(!down.contains(&Club::Iron7));
        assert_eq!((way(Club::Putter, -1)[1], *way(Club::Putter, -1).last().unwrap()), (Club::Sand, Club::Wood3));
        // Even from the sand with nothing but a driver.
        let mut only = [true; CLUBS];
        only[0] = false;
        assert_eq!(Bag::new(Skill::default()).without(only).club_for(60.0, Surface::Sand), Club::Driver);
    }

    /// Of forty putts from each distance, how many go in, and how many it takes.
    #[test]
    fn he_putts_like_a_person() {
        let c = &crate::courses()[0];
        let maps: Vec<_> = [0usize, 4, 8, 13].iter().map(|i| HoleMap::new(&c.holes[*i], crate::hole_seed(c, *i), 1)).collect();
        let bag = Bag::new(crate::golfers()[0].skill(10));
        let rule = PuttRule { putting: fairwhirl_core::round::Putting::OnScreen, ..Default::default() };
        let mut table = vec![];
        for form in [1.0, 0.0, -2.0] {
            let mut line = vec![];
            for far in [1.0f64, 2.0, 4.0, 8.0, 14.0] {
                let (mut one, mut all, mut n) = (0, 0, 0);
                for k in 0..40u64 {
                    let map = &maps[k as usize % maps.len()];
                    let at = map.pin + DVec2::from_angle(k as f64 * 2.4) * far;
                    if map.surface(at.x, at.y) != Surface::Green {
                        continue;
                    }
                    let mut play = HolePlay::new(map.facts());
                    (play.ball, play.lie) = (DVec3::new(at.x, map.height(at.x, at.y), at.y), Surface::Green);
                    let mut rng = Rng::new(k * 31 + 7);
                    while play.finished.is_none() {
                        let s = swing(map, &play, &bag, (form, Hands::Calm), Air::default(), Turf::default(), rule, &mut rng);
                        let mut sim = Sim::new(play.ball, s.launch, s.plan.heading, Air::default(), Some(map.pin));
                        sim.finish(map);
                        play.apply(&sim, s.plan.club, &s.launch, s.plan.heading, map, rule);
                    }
                    n += 1;
                    one += (play.strokes == 1) as u32;
                    all += play.strokes;
                }
                line.push((one as f64 / n as f64, all as f64 / n as f64));
            }
            std::println!(
                "PUTTS form {form:4.1}: {}",
                line.iter().map(|l| std::format!("{:3.0} % {:.2}   ", l.0 * 100.0, l.1)).collect::<std::string::String>()
            );
            table.push(line);
        }
        assert!(table[0][0].0 > 0.85 && table[0][4].1 < 2.3, "a tour player putts like that: {:?}", table[0]);
        assert!(table.windows(2).all(|w| w[0][2].1 < w[1][2].1), "better form, fewer putts");
        assert!(table[2][4].1 < 4.5, "nobody putts for ever: {:?}", table[2]);
    }
}
