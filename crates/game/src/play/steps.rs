// SPDX-License-Identifier: Apache-2.0
use super::*;
use crate::app::{Past, ROUNDS_KEPT};
use crate::camera::{Eye, Front};
use crate::pipes::Pipes;
use crate::roster::Roster;
use crate::world::Loaded;
use bevy::tasks::{AsyncComputeTaskPool, block_on, poll_once};
use fairwhirl_core::{
    Ground, STEP,
    round::{Card, Putting, score_name},
    swing::{Situation, putt_power, resolve},
};

pub fn begin(
    mut commands: Commands,
    plan: Option<Res<Plan>>,
    mut profile: ResMut<Profile>,
    mut roster: ResMut<Roster>,
    monitor: Res<Monitor>,
    mut count: Local<u64>,
) {
    let Some(plan) = plan else { return };
    *count += 1;
    let mut players = Vec::new();
    for seat in &plan.players {
        let Some(p) = roster.edit(&mut profile, seat.who) else { continue };
        p.rounds += 1;
        p.last = crate::app::now();
        players.push(Player {
            who: p.id,
            name: p.called().to_string(),
            colour: p.colour,
            golfer: seat.golfer.clone(),
            card: Card::default(),
            number: p.rounds,
            gain: Gain::default(),
            level: p.progress.level_bar(),
        });
    }
    let Some(first) = players.first().map(|p| p.who) else { return };
    roster.turn_to(&mut profile, first);
    let mut rule = profile.settings.rule;
    let with_sensor = monitor.kind != SensorKind::Off;
    if plan.mode == Mode::Lesson {
        rule.putting = Putting::OnScreen;
    }
    commands.insert_resource(Round { id: *count, players, turn: 0, hole: plan.first, rule, with_sensor, plan: plan.clone() });
    commands.remove_resource::<Game>();
    commands.insert_resource(order(&plan, plan.first));
    commands.insert_resource(Hud::default());
}

pub fn leave(mut commands: Commands, round: Option<Res<Round>>, mut profile: ResMut<Profile>, mut roster: ResMut<Roster>) {
    // The menus belong to the first who is not a guest.
    let named = |id: &u64| roster.find(&profile, *id).is_some_and(|p| !p.guest);
    if let Some(id) = round.and_then(|r| r.players.iter().map(|p| p.who).find(named)) {
        roster.turn_to(&mut profile, id);
    }
    commands.remove_resource::<Game>();
    commands.insert_resource(Hud::default());
}

fn order(plan: &Plan, hole: usize) -> Order {
    let mut r = Rng::new(plan.seed).fork(hole as u64 + 100);
    let pin = r.below(4);
    let wind = if plan.mode == Mode::Lesson { Vec2::new(0.5, 0.0) } else { wind_for(plan.course, hole, plan.seed) };
    Order { course: plan.course, hole, pin, wind }
}

/// Starts the hole once its land is on screen.
pub fn open_hole(
    mut commands: Commands,
    round: Option<Res<Round>>,
    game: Option<Res<Game>>,
    loaded: Option<Res<Loaded>>,
    want: Option<Res<Order>>,
    pipes: Res<Pipes>,
    book: Res<Book>,
    (profile, roster): (Res<Profile>, Res<Roster>),
    mut hud: ResMut<Hud>,
    mut calm: Local<u32>,
) {
    let (Some(round), Some(loaded), Some(want)) = (round, loaded, want) else { return };
    if game.is_some() {
        return;
    }
    hud.stage = Stage::Loading;
    hud.hole = round.hole + 1;
    let hole = &book.courses[round.plan.course].holes[round.hole];
    hud.hole_name = hole.name.clone();
    hud.par = hole.par;
    hud.length = loaded.map.length();
    *calm = if loaded.order == *want && want.hole == round.hole && pipes.waiting() == 0 { *calm + 1 } else { 0 };
    if *calm < 4 {
        return;
    }
    *calm = 0;
    let map = loaded.map.clone();
    let course = &book.courses[round.plan.course];
    let skills = round.players.iter().map(|p| {
        let g = book.golfer(&p.golfer);
        if round.with_sensor {
            // Used for advice only: a real shot is never changed.
            Skill { strength: 0.82, ..g.skill(1) }
        } else {
            g.skill(roster.find(&profile, p.who).map_or(1, |o| o.progress.golfer_level(&p.golfer)))
        }
    });
    let bags: Vec<_> = skills.map(Bag::new).collect();
    let facts = map.facts();
    let wind = DVec2::new(loaded.order.wind.x as f64, loaded.order.wind.y as f64);
    let first = map.land.axis().at(150.0f64.min(map.length()));
    commands.insert_resource(Game {
        plays: round.players.iter().map(|_| HolePlay::new(facts)).collect(),
        booked: vec![None; round.players.len()],
        bags,
        air: Air::at(course.altitude, course.celsius, wind),
        stage: Stage::Flyover,
        clock: 0.0,
        heading: bot::heading(facts.tee, first),
        club: Club::Driver,
        intent: Intent::default(),
        advice: None,
        thinking: None,
        gesture: Gesture::default(),
        pending: None,
        motion: Motion::Wait,
        live: None,
        tape: None,
        best_tape: None,
        feeling: Feeling::Calm,
        over: None,
        rng: Rng::new(round.plan.seed).fork(round.hole as u64 * 977 + 5),
        view: 0,
        grid: false,
        pointer: default(),
        speech_left: 0.0,
        reach: None,
        reach_key: None,
        mulligan: None,
        map,
    });
}

impl Game {
    /// Power that should reach the target with the chosen club.
    pub fn guide(&self, turn: usize) -> f64 {
        guide(self, self.play(turn), turn)
    }

    /// Sets up the next shot of whoever is furthest from the hole.
    fn next_shot(&mut self, round: &mut Round, moments: &mut MessageWriter<Moment>) {
        let far = |i: &usize| {
            let p = &self.plays[*i];
            if p.strokes == 0 { 1e6 - *i as f64 } else { p.to_pin() }
        };
        let open = (0..self.plays.len()).filter(|i| self.plays[*i].finished.is_none());
        let Some(turn) = open.max_by(|a, b| far(a).total_cmp(&far(b))) else { return };
        round.turn = turn;
        let play = &self.plays[turn];
        let (ball, lie) = (play.ball, play.lie);
        self.live = None;
        self.pending = None;
        self.gesture.cancel();
        self.intent = Intent::default();
        self.motion = Motion::Address;
        self.view = 0;
        self.grid = lie == Surface::Green;
        self.heading = bot::heading(ball, self.map.pin);
        self.advice = None;
        self.reach_key = None;
        self.club = if lie == Surface::Green { Club::Putter } else { self.bag(turn).club_for(play.to_pin(), lie) };
        if self.club != Club::Putter {
            let (map, bag, air) = (self.map.clone(), self.bag(turn).clone(), self.air);
            self.thinking = Some(AsyncComputeTaskPool::get().spawn(async move { bot::plan(&map, ball, lie, &bag, air) }));
        } else {
            self.thinking = None;
        }
        self.go(Stage::Aim);
        moments.write(Moment::Setup);
    }

    fn situation(&self, round: &Round, profile: &Profile) -> Situation {
        let play = self.play(round.turn);
        Situation {
            club: self.club,
            lie: play.lie,
            stance: bot::stance(&*self.map, play.ball, self.heading),
            skill: self.bag(round.turn).skill,
            intent: self.intent,
            assist: profile.settings.assist,
        }
    }

    /// Lets go of the ball.
    fn launch(&mut self, launch: Launch, contact: Contact, power: f64, measured: Option<([bool; 4], Option<f64>)>, turn: usize) {
        let play = self.play(turn);
        let (ball, from) = (play.ball, play.lie);
        let start = DVec3::new(ball.x, self.map.height(ball.x, ball.z), ball.z);
        let lift = if from == Surface::Tee && self.club != Club::Putter { tee_height(self.club) } else { 0.0 };
        let sim = Sim::new(start + DVec3::Y * lift, launch, self.heading, self.air, Some(self.map.pin));
        let mut ahead = sim.clone();
        let mut land_time = None;
        while !ahead.ball.phase.done() {
            ahead.step(&*self.map, &mut |_| {});
            if ahead.landed.is_some() && land_time.is_none() {
                land_time = Some(ahead.time);
            }
        }
        self.live = Some(Live {
            path: vec![sim.ball.pos.as_vec3()],
            times: vec![0.0],
            end: ahead.ball.pos,
            end_time: ahead.time,
            land_time: land_time.unwrap_or(ahead.time),
            land: ahead.landed.unwrap_or(ahead.ball.pos),
            ends_in: ahead.ball.phase,
            sim,
            club: self.club,
            launch,
            contact,
            heading: self.heading,
            from,
            power,
            measured,
            before: ball,
            spare: 0.0,
            freeze: 0.0,
        });
        self.go(Stage::Flight);
    }
}

pub fn tee_height(c: Club) -> f64 {
    if c.is_wood() { 0.035 } else { 0.012 }
}

pub fn acts(
    mut commands: Commands,
    mut acts: MessageReader<Act>,
    game: Option<ResMut<Game>>,
    round: Option<ResMut<Round>>,
    mut hud: ResMut<Hud>,
    mut next: ResMut<NextState<Screen>>,
    mut profile: ResMut<Profile>,
    mut moments: MessageWriter<Moment>,
) {
    let (Some(mut round), acts) = (round, acts.read().copied().collect::<Vec<_>>()) else { return };
    let Some(mut g) = game else {
        if acts.contains(&Act::Leave) {
            commands.remove_resource::<Game>();
            next.set(Screen::Home);
        }
        return;
    };
    for a in acts {
        let aiming = g.stage == Stage::Aim;
        match a {
            Act::Club(by) if aiming => {
                if g.play(round.turn).lie == Surface::Green {
                    // Chipping from the green is allowed, by asking for it.
                    g.club = if g.club == Club::Putter { Club::Lob } else { Club::Putter };
                } else if g.club == Club::Putter {
                    g.club = if by < 0 { Club::Lob } else { Club::Driver };
                } else if by > 0 && g.club == Club::Lob {
                    g.club = Club::Putter;
                } else {
                    g.club = g.club.step(by);
                }
            }
            Act::Aim(deg) if aiming => g.heading += deg.to_radians(),
            Act::Shape(shape, spin) if aiming => g.intent = Intent { shape: shape.clamp(-1.0, 1.0), spin: spin.clamp(-1.0, 1.0) },
            Act::View if aiming => g.view = (g.view + 1) % 3,
            Act::Grid => g.grid = !g.grid,
            Act::Suggest if aiming => {
                if let Some(p) = g.advice {
                    (g.club, g.heading, g.intent) = (p.club, p.heading, Intent::default());
                } else {
                    g.heading = bot::heading(g.play(round.turn).ball, g.map.pin);
                }
            }
            Act::Next => match g.stage {
                Stage::Flyover => g.clock = 99.0,
                Stage::Flight => {
                    let map = g.map.clone();
                    if let Some(l) = &mut g.live
                        && l.sim.time > 0.4
                    {
                        while !l.sim.ball.phase.done() {
                            l.sim.step(&*map, &mut |_| {});
                            l.path.push(l.sim.ball.pos.as_vec3());
                            l.times.push(l.sim.time as f32);
                        }
                    }
                }
                Stage::Rest | Stage::HoleOver if g.clock > 0.5 => g.clock = 99.0,
                Stage::Replay => {
                    let over = g.over.is_some();
                    g.go(if over { Stage::HoleOver } else { Stage::Rest });
                }
                _ => {}
            },
            Act::Replay if matches!(g.stage, Stage::Rest | Stage::HoleOver) && g.tape.is_some() => g.go(Stage::Replay),
            Act::Pause => hud.paused = true,
            Act::Resume => hud.paused = false,
            Act::Rule(rule) => {
                round.rule = rule;
                let turn = round.turn;
                if turn == 0 {
                    profile.settings.rule = rule;
                }
                if aiming && g.plays[turn].recheck(rule).is_some() {
                    g.live = None;
                    g.go(Stage::Rest);
                }
            }
            Act::PickUp if aiming => {
                let turn = round.turn;
                let p = &mut g.plays[turn];
                p.penalties = fairwhirl_core::round::stroke_limit(p.facts.par).saturating_sub(p.strokes);
                p.finished = Some(Outcome::PickedUp);
                g.go(Stage::Rest);
            }
            Act::Mulligan if aiming && round.plan.mode == Mode::Practice => {
                if let Some(old) = g.mulligan.take() {
                    let turn = round.turn;
                    g.plays[turn] = old;
                    g.next_shot(&mut round, &mut moments);
                }
            }
            Act::Leave => {
                hud.paused = false;
                next.set(Screen::Home);
            }
            _ => {}
        }
    }
}

/// Collects the caddie's advice and works out how far the chosen club goes.
pub fn think(game: Option<ResMut<Game>>, round: Option<Res<Round>>, profile: Res<Profile>) {
    let (Some(mut g), Some(round)) = (game, round) else { return };
    if let Some(task) = &mut g.thinking
        && let Some(p) = block_on(poll_once(task))
    {
        g.thinking = None;
        g.advice = Some(p);
        if g.stage == Stage::Aim && g.clock < 4.0 {
            (g.club, g.heading) = (p.club, p.heading);
        }
    }
    if !matches!(g.stage, Stage::Aim) {
        return;
    }
    let r = |v: f64, k: f64| (v * k).round() as i64;
    let key = (g.club, r(g.heading, 700.0), r(g.intent.shape, 20.0), r(g.intent.spin, 20.0));
    if g.reach_key == Some(key) {
        return;
    }
    g.reach_key = Some(key);
    let play = g.play(round.turn).clone();
    if g.club == Club::Putter {
        let d = play.to_pin();
        g.reach = Some(Reach { carry: 0.0, total: d, land: play.ball, end: DVec3::new(g.map.pin.x, 0.0, g.map.pin.y) });
        return;
    }
    let mut sit = g.situation(&round, &profile);
    sit.skill.control = 1.0;
    let l = resolve(&Strike { power: guide(&g, &play, round.turn), ..default() }, &sit, &mut Rng::new(0)).0;
    let mut sim = Sim::new(play.ball, l, g.heading, g.air, None);
    sim.finish(&*g.map);
    let land = sim.landed.unwrap_or(sim.ball.pos);
    g.reach = Some(Reach { carry: sim.carry(), total: sim.total(), land, end: sim.ball.pos });
}

/// Power that should reach the target with this club.
fn guide(g: &Game, play: &HolePlay, turn: usize) -> f64 {
    if g.club == Club::Putter {
        // Uphill needs more, downhill less.
        let d = play.to_pin();
        let rise = g.map.height(g.map.pin.x, g.map.pin.y) - play.ball.y;
        let roll = Surface::Green.feel().roll;
        return putt_power((d + rise / roll * 0.95 + 0.35).max(0.3)).clamp(0.05, 1.0);
    }
    if let Some(p) = g.advice.filter(|p| p.club == g.club) {
        return p.power.clamp(0.05, 1.0);
    }
    let want = play.to_pin() / play.lie.feel().speed;
    g.bag(turn).power_for(g.club, want).clamp(0.05, 1.0)
}

/// Moves from stage to stage.
pub fn advance(
    mut commands: Commands,
    game: Option<ResMut<Game>>,
    round: Option<ResMut<Round>>,
    hud: Res<Hud>,
    time: Res<Time>,
    book: Res<Book>,
    (mut profile, mut roster): (ResMut<Profile>, ResMut<Roster>),
    mut next: ResMut<NextState<Screen>>,
    mut moments: MessageWriter<Moment>,
    mut toasts: MessageWriter<Toast>,
) {
    let (Some(mut g), Some(mut round)) = (game, round) else { return };
    if hud.paused {
        return;
    }
    let dt = time.delta_secs();
    g.clock += dt;
    let turn = round.turn;
    match g.stage {
        Stage::Flyover => {
            let long = if profile.settings.calm { 2.5 } else { 7.5 };
            if g.clock > long || round.plan.mode == Mode::Lesson {
                g.next_shot(&mut round, &mut moments);
            }
        }
        Stage::Swing => {
            if let Motion::Down(left, power) = g.motion {
                let left = left - dt;
                if left > 0.0 {
                    g.motion = Motion::Down(left, power);
                } else {
                    strike(&mut g, &round, &profile, &mut moments);
                }
            }
        }
        Stage::Flight => {
            if let Motion::Through(t, p) = g.motion {
                g.motion = Motion::Through(t + dt, p);
            }
            let done = g.live.as_ref().is_none_or(|l| l.sim.ball.phase.done());
            if done {
                settle(&mut g, &mut round, &mut profile, &book, &mut moments, &mut toasts);
            }
        }
        Stage::Rest => {
            if let Motion::Feel(f, t) = g.motion {
                g.motion = Motion::Feel(f, t + dt);
            }
            // Picked up, or ended by a change of rule.
            if g.plays[turn].finished.is_some() && g.booked[turn].is_none() {
                finish(&mut g, &mut round, &mut profile, &book, &mut toasts);
            }
            let wait = if g.plays[turn].finished.is_some() { 2.4 } else { 2.0 };
            if g.clock > wait {
                if g.plays.iter().all(|p| p.finished.is_some()) {
                    hole_over(&mut g, &round, &mut moments);
                } else {
                    g.next_shot(&mut round, &mut moments);
                }
            }
        }
        Stage::HoleOver => {
            if let Motion::Feel(f, t) = g.motion {
                g.motion = Motion::Feel(f, t + dt);
            }
            let wait = if round.with_sensor { 9.0 } else { 14.0 };
            if g.clock > wait {
                next_hole(&mut commands, &mut round, &mut profile, &book, &mut next);
            }
        }
        Stage::Replay => {
            let len = g.tape.as_ref().map_or(0.0, |t| t.live.end_time as f32 + 2.4);
            if g.clock > len {
                let over = g.over.is_some();
                g.go(if over { Stage::HoleOver } else { Stage::Rest });
            }
        }
        _ => {}
    }
    // Hands, units and the book follow the turn.
    if let Some(p) = round.players.get(round.turn)
        && p.who != profile.id
    {
        roster.turn_to(&mut profile, p.who);
    }
    // The clock for the active minutes ring only runs while someone plays.
    if round.plan.mode != Mode::Lesson && matches!(g.stage, Stage::Aim | Stage::Swing | Stage::Flight) && g.clock < 45.0 {
        g.speech_left -= dt;
    }
}

/// The club meets the ball.
fn strike(g: &mut Game, round: &Round, profile: &Profile, moments: &mut MessageWriter<Moment>) {
    let Some((strike, reading)) = g.pending.take() else {
        g.motion = Motion::Address;
        g.go(Stage::Aim);
        return;
    };
    let turn = round.turn;
    g.mulligan = Some(g.plays[turn].clone());
    let sit = g.situation(round, profile);
    let (launch, contact, measured) = match reading {
        Some(r) => (r.launch, real_contact(&r, g.club), Some((r.guessed, r.club_speed))),
        None => {
            let (l, c) = resolve(&strike, &sit, &mut g.rng);
            (l, c, None)
        }
    };
    let at = g.play(turn).ball.as_vec3();
    moments.write(Moment::Strike { club: g.club, contact, lie: sit.lie, speed: launch.speed as f32, at });
    g.motion = Motion::Through(0.0, strike.power as f32);
    g.launch(launch, contact, strike.power, measured, turn);
    if contact == Contact::Perfect
        && !profile.settings.calm
        && g.club != Club::Putter
        && measured.is_none()
        && let Some(l) = &mut g.live
    {
        l.freeze = 0.075;
    }
}

/// A word for a measured shot: how straight it left, and how well it was hit.
fn real_contact(r: &Reading, club: Club) -> Contact {
    let off = r.launch.direction.abs() + r.launch.axis.abs() * 0.15;
    let smash = r.club_speed.filter(|v| *v > 1.0).map(|v| r.launch.speed / v);
    let short = smash.map_or(0.0, |s| (1.44 - club.spec().loft * 0.006 - s).max(0.0) * 10.0);
    match off + short {
        v if v < 1.5 => Contact::Perfect,
        v if v < 3.5 => Contact::Great,
        v if v < 6.5 => Contact::Good,
        v if v < 11.0 => Contact::Fair,
        _ => Contact::Poor,
    }
}

/// Runs the ball on its fixed step.
pub fn fly(game: Option<ResMut<Game>>, hud: Res<Hud>, time: Res<Time>, mut moments: MessageWriter<Moment>) {
    let Some(mut g) = game else { return };
    if g.stage != Stage::Flight || hud.paused {
        return;
    }
    let map = g.map.clone();
    let Some(l) = &mut g.live else { return };
    let mut dt = time.delta_secs().min(0.1);
    if l.freeze > 0.0 {
        let used = l.freeze.min(dt);
        l.freeze -= used;
        dt -= used;
    }
    l.spare += dt as f64;
    while l.spare >= STEP && !l.sim.ball.phase.done() {
        l.spare -= STEP;
        let mut seen = Vec::new();
        l.sim.step(&*map, &mut |e| seen.push(e));
        let at = l.sim.ball.pos.as_vec3();
        for event in seen {
            moments.write(Moment::Ball { event, at });
        }
        let last = l.path.last().copied().unwrap_or(at);
        if at.distance(last) > if l.club == Club::Putter { 0.04 } else { 0.35 } || l.sim.ball.phase.done() {
            l.path.push(at);
            l.times.push(l.sim.time as f32);
        }
    }
}

/// The ball has stopped: rules, progress and feelings.
fn settle(
    g: &mut Game,
    round: &mut Round,
    profile: &mut Profile,
    book: &Book,
    moments: &mut MessageWriter<Moment>,
    toasts: &mut MessageWriter<Toast>,
) {
    let turn = round.turn;
    let Some(l) = g.live.clone() else { return };
    let map = g.map.clone();
    let before = g.plays[turn].to_pin();
    let stroke = g.plays[turn].strokes + 1;
    let practice = round.plan.mode != Mode::Stroke;
    let rule = round.rule;
    let outcome = g.plays[turn].apply(&l.sim, l.club, &l.launch, l.heading, &*map, rule);
    let play = &g.plays[turn];
    let left = if outcome == Outcome::Holed { 0.0 } else { play.to_pin() };
    let par = play.facts.par;
    if let Some(shot) = play.shots.last().copied()
        && round.plan.mode != Mode::Lesson
    {
        let pin = shot.end == Surface::Green && before < 230.0;
        let fact = Fact::Shot { shot, contact: l.contact, sensor: l.measured.is_some(), range: practice, par, stroke, pin };
        let group = round.players.len() > 1;
        let mut ledger = Ledger { profile, book, player: &mut round.players[turn], group };
        ledger.add(&fact, toasts);
        let seconds = (g.clock + 14.0).min(60.0) as u32;
        ledger.add(&Fact::Active { seconds }, toasts);
    }
    if g.plays[turn].finished.is_some() {
        finish(g, round, profile, book, toasts);
    }
    let play = &g.plays[turn];
    let over = play.score() as i32 - par as i32;
    let good = match l.club {
        Club::Putter => left < 0.5,
        _ => left < before * 0.12 || (left < before * 0.55 && matches!(play.lie, Surface::Fairway | Surface::Green)),
    };
    let bad = matches!(outcome, Outcome::Water | Outcome::OutOfBounds | Outcome::PickedUp);
    let feeling = match outcome {
        Outcome::Holed | Outcome::Conceded(_) if over < 0 => Feeling::Thrilled,
        Outcome::Holed if before > 9.0 => Feeling::Thrilled,
        Outcome::Holed | Outcome::Conceded(_) if over == 0 => Feeling::Pleased,
        Outcome::Holed | Outcome::Conceded(_) if over >= 2 => Feeling::Cross,
        Outcome::Holed | Outcome::Conceded(_) => Feeling::Calm,
        _ if bad => Feeling::Furious,
        _ if l.contact == Contact::Poor || play.lie == Surface::Sand => Feeling::Cross,
        _ if left < 2.5 && before > 60.0 => Feeling::Thrilled,
        _ if good => Feeling::Pleased,
        _ => Feeling::Calm,
    };
    g.feeling = feeling;
    g.motion = Motion::Feel(feeling, 0.0);
    let golfer = round.players[turn].golfer.clone();
    let tape = Tape { live: l, golfer };
    if feeling == Feeling::Thrilled {
        g.best_tape = Some(tape.clone());
    }
    g.tape = Some(tape);
    moments.write(Moment::Rest { outcome, left: left as f32, feeling });
    g.go(Stage::Rest);
}

/// The hole is over for whoever plays: score, and after the last hole the round, go into their book at once.
fn finish(g: &mut Game, round: &mut Round, profile: &mut Profile, book: &Book, toasts: &mut MessageWriter<Toast>) {
    let turn = round.turn;
    if g.booked[turn].is_some() {
        return;
    }
    let result = g.plays[turn].result(round.rule.putting);
    let course = &book.courses[round.plan.course];
    let (group, whole) = (round.players.len() > 1, round.plan.holes);
    let wind = g.air.wind.length();
    let player = &mut round.players[turn];
    player.card.holes.push(result);
    let mut gain = Gain::default();
    if round.plan.mode == Mode::Stroke && profile.id == player.who {
        let over = (player.card.holes.len() >= whole).then(|| Fact::Round {
            card: player.card.clone(),
            golfer: player.golfer.clone(),
            course: course.id.clone(),
            wind,
            sensor: round.with_sensor,
            holes_on_course: course.holes.len() as u32,
        });
        let mut ledger = Ledger { profile, book, player, group };
        gain = ledger.add(&Fact::Hole { result }, toasts);
        if let Some(over) = over {
            ledger.add(&over, toasts);
            let past = Past {
                day: crate::app::today(),
                course: course.id.clone(),
                golfer: ledger.player.golfer.clone(),
                card: ledger.player.card.clone(),
                sensor: round.with_sensor,
            };
            profile.history.insert(0, past);
            profile.history.truncate(ROUNDS_KEPT);
        }
    }
    g.booked[turn] = Some(gain);
}

fn hole_over(g: &mut Game, round: &Round, moments: &mut MessageWriter<Moment>) {
    let p = g.play(round.turn);
    let given = match p.finished {
        Some(Outcome::Conceded(n)) => Some(n),
        _ => None,
    };
    let (score, par) = (p.score(), p.facts.par);
    let name = if p.finished == Some(Outcome::PickedUp) { "Picked up" } else { score_name(score, par) };
    let gain = g.booked[round.turn].clone().unwrap_or_default();
    g.over = Some(HoleEnd { score, par, name, given, gain });
    moments.write(Moment::HoleOver { to_par: score as i32 - par as i32 });
    g.go(Stage::HoleOver);
}

fn next_hole(commands: &mut Commands, round: &mut Round, profile: &mut Profile, book: &Book, next: &mut NextState<Screen>) {
    let course = &book.courses[round.plan.course];
    let played = round.players[0].card.holes.len();
    if played < round.plan.holes {
        round.hole = (round.hole + 1) % course.holes.len();
        round.turn = 0;
        commands.remove_resource::<Game>();
        commands.insert_resource(order(&round.plan, round.hole));
        return;
    }
    match round.plan.mode {
        Mode::Practice => {
            for p in &mut round.players {
                p.card.holes.clear();
            }
            commands.remove_resource::<Game>();
            return;
        }
        Mode::Lesson => {
            profile.taught = true;
            next.set(Screen::Home);
            return;
        }
        Mode::Stroke => {}
    }
    next.set(Screen::Results);
}

impl Game {
    /// The player has swung, on screen or for real.
    pub fn commit(&mut self, strike: Strike, reading: Option<Reading>, style: SwingStyle) {
        let wait = if reading.is_some() { 0.05 } else { delay(style, self.club, strike.power) };
        self.pending = Some((strike, reading));
        self.motion = Motion::Down(wait, strike.power as f32);
        self.go(Stage::Swing);
    }
}

/// Fills in what the screens show.
pub fn report(
    game: Option<Res<Game>>,
    round: Option<Res<Round>>,
    mut hud: ResMut<Hud>,
    book: Res<Book>,
    (eye, front): (Query<(&Camera, &GlobalTransform), With<Eye>>, Query<&Camera, With<Front>>),
    lesson: Res<lesson::Lesson>,
    mut moments: MessageReader<Moment>,
    mut talk: Local<(u32, f32)>,
    time: Res<Time>,
) {
    let (Some(g), Some(round)) = (game, round) else { return };
    let play = g.play(round.turn);
    let h = &mut *hud;
    h.stage = g.stage;
    h.length = g.map.length();
    h.to_pin = match &g.live {
        Some(l) => DVec2::new(l.sim.ball.pos.x, l.sim.ball.pos.z).distance(g.map.pin),
        None => play.to_pin(),
    };
    h.rise = g.map.height(g.map.pin.x, g.map.pin.y) - play.ball.y;
    h.strokes = play.score();
    h.to_par = round.players[round.turn].card.to_par();
    h.wind = g.air.wind.length();
    h.wind_turn = g.air.wind.x.atan2(-g.air.wind.y) - g.heading;
    h.lie = play.lie;
    h.club = Some(g.club);
    if let Some(r) = g.reach {
        (h.carry, h.total) = (r.carry, r.total);
    }
    h.guide = guide(&g, play, round.turn);
    (h.pull, h.power) = match g.motion {
        Motion::Back(p) => (p as f64, g.gesture.power().max(p as f64)),
        Motion::Flick(k, p) => ((p * (1.0 - k)) as f64, p as f64),
        Motion::Down(_, p) => (0.0, p as f64),
        Motion::Through(t, p) if t < 1.5 => (0.0, p as f64),
        _ => (0.0, 0.0),
    };
    (h.shape, h.spin) = (g.intent.shape, g.intent.spin);
    let st = bot::stance(&*g.map, play.ball, g.heading);
    h.slope = (st.up, st.side);
    h.putting = g.club == Club::Putter;
    h.grid = g.grid && play.lie == Surface::Green;
    if h.putting {
        let (b, r) = read_putt(&g, play);
        (h.putt_break, h.putt_rise) = (b, r);
    }
    h.over = g.over.clone();
    h.go_on = round.with_sensor.then_some(9.0 - g.clock).filter(|_| g.stage == Stage::HoleOver);
    match &g.live {
        Some(l) => {
            h.contact = Some(l.contact);
            h.flown = l.sim.total();
            h.apex = l.sim.apex;
            h.ball_speed = l.launch.speed;
            if l.sim.ball.phase.done() && matches!(g.stage, Stage::Rest | Stage::HoleOver) {
                let s = play.shots.last();
                h.last = Some(LastShot {
                    club: l.club,
                    carry: l.sim.carry(),
                    total: l.sim.total(),
                    offline: s.map_or(0.0, |s| s.offline),
                    ball_speed: l.launch.speed,
                    launch: l.launch.angle,
                    spin: l.launch.spin,
                    axis: l.launch.axis,
                    club_speed: l.measured.and_then(|m| m.1),
                    apex: l.sim.apex,
                    outcome: s.map_or(Outcome::InPlay, |s| s.outcome),
                    measured: l.measured.map(|m| m.0),
                });
            }
        }
        None => h.contact = None,
    }
    // The 3D picture may be smaller than the screen.
    let screen = front.single().ok().and_then(|c| c.logical_target_size());
    let spot = |p: Vec3| {
        let (c, t) = eye.single().ok()?;
        Some(c.world_to_viewport(t, p).ok()? / c.logical_target_size()? * screen?)
    };
    let ground = |x: f64, z: f64| g.map.height(x, z).max(if g.map.land.has_sea() { 0.0 } else { f64::MIN }) as f32;
    let pin = g.map.pin;
    h.flag = spot(Vec3::new(pin.x as f32, ground(pin.x, pin.y) + 2.5, pin.y as f32));
    h.mark = g.reach.filter(|_| g.stage == Stage::Aim && !h.putting).and_then(|r| {
        let p = Vec3::new(r.land.x as f32, ground(r.land.x, r.land.z) + 0.6, r.land.z as f32);
        Some((spot(p)?, r.carry))
    });
    h.lesson = lesson.line();

    // A line now and then, never the same twice in a row.
    let golfer = book.golfer(&round.players[round.turn].golfer);
    talk.1 -= time.delta_secs();
    for m in moments.read() {
        let list = match m {
            Moment::Setup if g.play(round.turn).strokes == 0 && round.hole % 3 == 0 => &golfer.lines.tee,
            Moment::Rest { outcome: Outcome::Water, .. } => &golfer.lines.water,
            Moment::Rest { feeling: Feeling::Furious | Feeling::Cross, .. } => &golfer.lines.bad,
            Moment::Strike { contact: Contact::Perfect, club, .. } if *club != Club::Putter => &golfer.lines.pure,
            Moment::HoleOver { to_par } if *to_par < 0 => &golfer.lines.birdie,
            Moment::HoleOver { to_par } if *to_par > 0 => &golfer.lines.bogey,
            _ => continue,
        };
        talk.0 = talk.0.wrapping_add(1);
        if let Some(line) = list.get(talk.0 as usize % list.len().max(1)) {
            h.speech = Some((golfer.name.clone(), line.clone()));
            talk.1 = 3.6;
        }
    }
    if g.stage == Stage::Aim && play.strokes == 0 && g.clock < 6.0 && h.speech.is_none() && talk.1 < -1.0 {
        h.speech = Some(("Bruno Testa".into(), g.map.hole.tip.clone()));
        talk.1 = 6.0;
    }
    if talk.1 <= 0.0 {
        h.speech = None;
    }
}

/// Break in cup widths to the right, and rise in centimetres, for a putt at the hole.
fn read_putt(g: &Game, play: &HolePlay) -> (f64, f64) {
    let (a, b) = (DVec2::new(play.ball.x, play.ball.z), g.map.pin);
    let along = (b - a).normalize_or(DVec2::NEG_Y);
    let right = DVec2::new(-along.y, along.x);
    let mut push = 0.0;
    for i in 0..12 {
        let p = a.lerp(b, (i as f64 + 0.5) / 12.0);
        let n = g.map.normal(p.x, p.y);
        push += DVec2::new(n.x, n.z).dot(right) / 12.0;
    }
    let d = a.distance(b);
    // Sideways pull acts for the whole roll; slope over rolling resistance.
    let curve = push / Surface::Green.feel().roll * d * 0.5;
    (curve / 0.108, (g.map.height(b.x, b.y) - play.ball.y) * 100.0)
}
