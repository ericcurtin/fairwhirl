// SPDX-License-Identifier: Apache-2.0
use super::contest;
use super::cup;
use super::kept::{Resume, Unfinished};
use super::put::{Put, Then};
use super::rival::{self, Asked, Duel, Ended};
use super::*;
use crate::app::{Conditions, FIT, Field, Here, LIGHTS, PREVIEWS, Past, ROUNDS_KEPT, Struck};
use crate::camera::{Eye, Front};
use crate::party::Cheer;
use crate::people::act::{calm, draw, says, stay};
use crate::quality::SOFTWARE;
use crate::roster::Roster;
use crate::ui::first_name;
use crate::world::{Loaded, Missing, Whole};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use fairwhirl_content::course::RANGE_AT;
use fairwhirl_core::{
    Ground, STEP, Value,
    bag::{CLUBS, Habits},
    bests::{Feat, Scene, Size, rule_key},
    games::Sport,
    ground::Lies,
    group::Small,
    house::{Blow, Flag},
    likely::{Clues, Numbers, USUAL_PACE},
    progress::ClubShot,
    range::{Goal, another},
    round::{Card, HolePlay, Putting, Tees, score_name},
    shots::{Known, RealShot, round as cents},
    swing::{Assist, FULL, LONG_PUTT, Situation, putt_power, putt_speed, resolve, word},
    tips::{self, Swing},
    units::{MPH, Units, YARD},
};

/// The short ball of the lesson: metres to the hole, and where its mark may be.
const SHORT: (f64, std::ops::Range<f64>) = (52.0, 0.45..0.72);

pub fn begin(
    mut commands: Commands,
    plan: Option<Res<Plan>>,
    mut profile: ResMut<Profile>,
    mut roster: ResMut<Roster>,
    monitor: Res<Monitor>,
    resume: Option<Res<Resume>>,
    waiting: Option<ResMut<crate::ui::Waiting>>,
    (mut toasts, book): (MessageWriter<Toast>, Res<Book>),
    mut count: Local<u64>,
) {
    let Some(plan) = plan else { return };
    *count += 1;
    if let Some(k) = resume.map(|r| r.0.clone()) {
        let mut players = k.people(&mut profile, &mut roster);
        let Some(first) = players.first().map(|p| p.who) else { return };
        roster.turn_to(&mut profile, first);
        let with_sensor = monitor.kind != SensorKind::Off && players.iter().any(|p| p.real);
        if with_sensor != k.sensor {
            // Only for those who play another way from here on.
            players.iter_mut().filter(|p| p.real).for_each(|p| p.whole = false);
            let title = if with_sensor { "Real balls from here on" } else { "On screen from here on" }.into();
            let text = match players.iter().all(|p| p.real) {
                true => "The round began the other way, so its total is no record.",
                _ => "Whoever began the other way sets no record with the total.",
            };
            toasts.write(Toast { kind: ToastKind::Note, title, text: text.into() });
            for p in players.iter_mut().filter(|p| !with_sensor && p.rule.putting == Putting::Real) {
                p.rule.putting = Putting::OnScreen;
            }
        }
        if let Some(mut w) = waiting {
            w.0.extend(k.waiting.iter().cloned());
        }
        commands.insert_resource(k.order(plan.course));
        commands.insert_resource(Round {
            id: *count,
            players,
            turn: 0,
            hole: k.hole,
            with_sensor,
            shots: vec![],
            near: None,
            ended: k.ended.clone(),
            agreed: false,
            log: default(),
            fitting: None,
            contest: None,
            put: default(),
            plan: plan.clone(),
        });
        commands.remove_resource::<Game>();
        commands.insert_resource(Hud::default());
        return;
    }
    let mut players = Vec::new();
    // Whoever is in a team wears its colour.
    let team = |i: usize| plan.teams.get(i).copied().filter(|_| plan.mode == Mode::Stroke && !plan.duel);
    for (i, seat) in plan.players.iter().enumerate() {
        let Some(p) = roster.edit(&mut profile, seat.who) else { continue };
        p.rounds += 1;
        p.last = crate::app::now();
        let real = !p.settings.thumb || plan.players.len() < 2;
        players.push(Player {
            who: p.id,
            name: p.called().to_string(),
            colour: team(i).map_or(p.colour, |t| plan.friends.team(t as usize).colour),
            golfer: seat.golfer.clone(),
            card: Card::default(),
            number: p.rounds,
            gain: Gain::default(),
            level: p.progress.level_bar(),
            whole: true,
            rules: Vec::new(),
            tees: p.settings.rule.tees,
            felt: default(),
            previews: PREVIEWS,
            help: None,
            news: false,
            facts: vec![],
            bot: None,
            extra: vec![],
            team: team(i),
            tries: vec![],
            view: p.settings.camera,
            real,
            rule: p.settings.rule_with(monitor.kind != SensorKind::Off && real),
        });
    }
    if let Some((golfer, bot)) = plan.rival.as_ref().filter(|_| rival::fits(&plan))
        && let Some(me) = players.first()
    {
        players.push(sit_down(golfer, *bot, me, &book, &profile, &mut roster));
    }
    let Some(first) = players.first().map(|p| p.who) else { return };
    roster.turn_to(&mut profile, first);
    let with_sensor = monitor.kind != SensorKind::Off && players.iter().any(|p| p.real);
    // On the screen the first of them says how all of them putt.
    let shared = players.iter().find(|p| !(with_sensor && p.real)).map(|p| p.rule);
    for p in &mut players {
        if let Some(rule) = shared.filter(|_| !(with_sensor && p.real)) {
            p.rule = rule;
        }
        p.rule.limit = plan.house.limit;
        // Nobody comes to a short game for putts that are only counted.
        let short = plan.chip || plan.contest.is_some_and(|c| c.0.is_drill());
        if plan.mode == Mode::Lesson || short && p.rule.putting != Putting::Real {
            (p.rule.putting, p.rule.short) = (Putting::OnScreen, false);
        }
    }
    let hole = plan.at(0, book.course(plan.course).holes.len());
    // Every number of a game is a round one in the units of whoever begins.
    let step = 5.0 * if profile.settings.units == Units::Metres { 1.0 } else { YARD };
    let contest = contest::begin(plan.contest, &players, with_sensor, plan.seed, step);
    commands.insert_resource(Round {
        id: *count,
        players,
        turn: 0,
        hole,
        with_sensor,
        shots: vec![],
        near: None,
        ended: None,
        agreed: false,
        log: default(),
        fitting: plan.fit.then_some(0),
        contest,
        put: Put::new(if plan.mode == Mode::Range && !plan.chip { Then::Again } else { Then::On }),
        plan: plan.clone(),
    });
    commands.remove_resource::<Game>();
    commands.insert_resource(order(&plan, hole));
    commands.insert_resource(Hud::default());
}

/// The rival takes his place, like a guest.
fn sit_down(golfer: &str, bot: crate::app::Bot, me: &Player, book: &Book, profile: &Profile, roster: &mut Roster) -> Player {
    let g = book.golfer(golfer);
    let colour = (me.colour + 1) % crate::app::CREW.len() as u8;
    roster.others.retain(|p| p.id != rival::ID);
    let mut o =
        Profile { id: rival::ID, name: g.name.clone(), golfer: g.id.clone(), colour, guest: true, taught: true, ..default() };
    o.settings.own(&profile.settings);
    (o.settings.left_handed, o.settings.rule.tees) = (false, me.tees);
    let level = o.progress.level_bar();
    roster.others.push(o);
    Player {
        who: rival::ID,
        name: g.name.clone(),
        colour,
        golfer: g.id.clone(),
        card: Card::default(),
        number: 1,
        gain: Gain::default(),
        level,
        rules: vec![],
        felt: default(),
        facts: vec![],
        real: false,
        bot: Some(bot),
        ..me.clone()
    }
}

pub fn leave(
    mut commands: Commands,
    round: Option<Res<Round>>,
    mut profile: ResMut<Profile>,
    mut roster: ResMut<Roster>,
    mut left: ResMut<Unfinished>,
) {
    // The first page tells what was earned, so carrying on does not tell it again.
    if left.0.as_ref().is_some_and(|k| k.over) {
        left.0 = None;
    }
    if let Some(k) = left.0.as_ref().filter(|k| !k.waiting.is_empty()) {
        left.0 = Some(Arc::new(super::kept::Kept { waiting: vec![], ..(**k).clone() }));
    }
    commands.remove_resource::<Resume>();
    // The menus belong to the first who is not a guest.
    let named = |id: &u64| roster.find(&profile, *id).is_some_and(|p| !p.guest);
    if let Some(id) = round.and_then(|r| r.players.iter().map(|p| p.who).find(named)) {
        roster.turn_to(&mut profile, id);
    }
    // The rival goes home.
    roster.others.retain(|p| p.id != rival::ID);
    commands.remove_resource::<Game>();
    commands.insert_resource(Hud::default());
}

pub fn order(plan: &Plan, hole: usize) -> Order {
    if plan.course == RANGE_AT {
        let sky = Some(LIGHTS[plan.field.light % LIGHTS.len()].0);
        return Order { course: RANGE_AT, hole: 0, pin: 0, wind: plan.field.blows(), sky };
    }
    let mut r = Rng::new(plan.seed).fork(hole as u64 + 100);
    let chance = r.below(4);
    if plan.mode == Mode::Lesson {
        return Order { course: plan.course, hole, pin: chance, wind: Vec2::new(0.5, 0.0), sky: None };
    }
    let pin = match fairwhirl_content::course::place(plan.course).filter(|_| plan.house.flag != Flag::Chance) {
        Some(c) => {
            let places: Vec<f64> = c.holes[hole].green.pins.iter().map(|p| p.0.hypot(p.1)).collect();
            plan.house.flag.pick(&places, chance)
        }
        None => chance,
    };
    let mut wind = wind_for(plan.course, hole, plan.seed);
    if let Some(v) = plan.house.blow.speed() {
        // From where it always comes here, and never quite the same.
        wind = wind.normalize_or(Vec2::X) * (v * r.range(0.85, 1.15)) as f32;
    }
    Order { course: plan.course, hole, pin, wind, sky: None }
}

/// Starts the hole once its land is on screen.
pub fn open_hole(
    mut commands: Commands,
    round: Option<Res<Round>>,
    game: Option<Res<Game>>,
    loaded: Option<Res<Loaded>>,
    want: Option<Res<Order>>,
    (whole, change): (Whole, Option<Res<crate::still::Change>>),
    book: Res<Book>,
    (profile, roster): (Res<Profile>, Res<Roster>),
    mut hud: ResMut<Hud>,
    (resume, mut toasts): (Option<Res<Resume>>, MessageWriter<Toast>),
    (mut calm, mut making): (Local<u32>, Local<Option<((Entity, u64), Task<Game>)>>),
) {
    let (Some(round), Some(loaded), Some(want)) = (round, loaded, want) else { return };
    if game.is_some() {
        *making = None;
        return;
    }
    hud.stage = Stage::Loading;
    hud.hole = round.hole + 1;
    let hole = &book.course(round.plan.course).holes[round.hole];
    hud.hole_name = hole.name.clone();
    hud.par = hole.par;
    hud.length = loaded.map.length_from(round.players[round.turn].tees as usize);
    let ready = whole.ready() && change.is_none_or(|c| !c.waits());
    *calm = if want.hole == round.hole && ready { *calm + 1 } else { 0 };
    if loaded.order != *want {
        return;
    }
    // How far every club goes takes a phone two frames, so it is worked out while people still come.
    // Another round on the same land has other players.
    let this = (loaded.root, round.id);
    if making.as_ref().is_none_or(|m| m.0 != this) {
        let balls = resume.as_ref().and_then(|r| r.0.balls(round.hole, &loaded.map));
        if balls.as_ref().is_some_and(|b| b.1) {
            let title = "This hole has changed".into();
            let text = "The game is a newer one than when you began it. You start this hole again.".into();
            toasts.write(Toast { kind: ToastKind::Note, title, text });
        }
        let balls = balls.map(|b| b.0);
        *making = Some((this, make_game(&round, &loaded, &book, &profile, &roster, balls)));
    }
    if *calm < 6 {
        return;
    }
    let Some(game) = making.as_mut().and_then(|m| block_on(poll_once(&mut m.1))) else { return };
    (*calm, *making) = (0, None);
    commands.insert_resource(game);
    commands.remove_resource::<Resume>();
}

/// So long may a hole take before nobody believes in it any more, in seconds. Without a graphics driver it takes minutes.
const PATIENCE: f32 = 150.0;

/// A hole that never comes: says why, and goes back to the menu.
pub fn give_up(
    mut commands: Commands,
    (missing, order, game): (Option<Res<Missing>>, Option<Res<Order>>, Option<Res<Game>>),
    (round, book, screen): (Option<Res<Round>>, Res<Book>, Res<State<Screen>>),
    time: Res<Time<Real>>,
    mut next: ResMut<NextState<Screen>>,
    mut toasts: MessageWriter<Toast>,
    mut waited: Local<f32>,
) {
    let play = *screen.get() == Screen::Play;
    let waits = play && round.is_some() && game.is_none() && !SOFTWARE.load(std::sync::atomic::Ordering::Relaxed);
    // After a rest in the background the first frame seems long.
    *waited = if waits { *waited + time.delta_secs().min(0.25) } else { 0.0 };
    let late = || Missing { why: "It does not get ready. Please try again.".into(), playable: false };
    let Some(m) = missing.map(|m| m.clone()).or_else(|| (*waited > PATIENCE).then(late)) else { return };
    commands.remove_resource::<Missing>();
    *waited = 0.0;
    let name = order.as_ref().and_then(|o| book.courses.get(o.course)).map_or("This course", |c| c.name.as_str());
    let title = if m.playable { "A file is missing".into() } else { format!("{name} cannot be played") };
    toasts.write(Toast { kind: ToastKind::Note, title, text: m.why });
    if play && !m.playable {
        commands.remove_resource::<Order>();
        next.set(Screen::Home);
    }
}

fn make_game(
    round: &Round,
    loaded: &Loaded,
    book: &Book,
    profile: &Profile,
    roster: &Roster,
    balls: Option<Vec<(HolePlay, bool)>>,
) -> Task<Game> {
    let map = loaded.map.clone();
    let course = book.course(round.plan.course);
    // For the caddie's advice only, from the player's own shots: a real shot is never changed.
    let real = |who: Option<&Profile>| {
        (who.map_or_else(Habits::default, Profile::habits), round.lies(who, profile.settings.conditions.lies))
    };
    let owners = round.players.iter().map(|p| (p, roster.find(profile, p.who)));
    let measured: Vec<_> = owners.clone().map(|(p, who)| (round.with_sensor && p.real).then(|| real(who))).collect();
    let skills: Vec<_> = owners
        .map(|(p, who)| {
            book.golfer(&p.golfer).skill(p.bot.map_or_else(|| who.map_or(1, |o| o.progress.golfer_level(&p.golfer)), |b| b.level))
        })
        .collect();
    // The golfer on the screen leaves the same clubs at home. A rival brings all of his.
    let out: Vec<_> = round
        .players
        .iter()
        .map(|p| roster.find(profile, p.who).map_or([false; CLUBS], |o| o.settings.sets.left_out()))
        .collect();
    let wind = DVec2::new(loaded.order.wind.x as f64, loaded.order.wind.y as f64);
    let hit: u32 = balls.iter().flatten().map(|b| b.0.strokes).sum();
    // The holes of a play-off come a second time, with other luck.
    let again = round.players[0].beyond(round.plan.holes);
    let rng = Rng::new(round.plan.seed).fork(round.hole as u64 * 977 + 5 + hit as u64 * 100_003 + again as u64 * 7_000_003);
    let tees: Vec<_> = round.players.iter().map(|p| p.tees).collect();
    let air = Air::at(course.altitude, course.celsius, wind);
    let (turns, rank) = starts(round);
    let house = round.plan.house;
    // One day for everybody.
    let conditions = round.with_sensor.then_some(profile.settings.conditions);
    let alone = round.alone(&profile.settings);
    let range = round.plan.course == RANGE_AT;
    let target = round.plan.field.target(profile.settings.units);
    let contest = round.contest.clone();
    let put = (contest.is_none() && round.plan.mode.free()).then_some((round.put, round.chips()));
    AsyncComputeTaskPool::get().spawn(async move {
        let bags = measured.into_iter().zip(skills).zip(out).map(|((m, skill), out)| match m {
            Some((habits, lies)) => Bag::real(habits, lies),
            None => Bag::new(skill).without(out),
        });
        let map = if range { Arc::new(aim_at(&map, target)) } else { map };
        let mut game = Game::new(map, bags.collect(), &tees, air, rng);
        if range {
            game.target = target;
        }
        (game.turns, game.rank) = (turns, rank);
        if let Some(balls) = balls {
            game.go_on(balls);
        }
        if let Some(c) = &contest {
            game.enter(c);
        }
        if let Some((put, chips)) = put {
            game.put_up(put, chips);
        }
        match conditions {
            // The wind of the range is the one that was chosen there.
            Some(c) if range => {
                let lies = if house.bare { Lies::Realistic } else { c.lies };
                game.prepare(&Conditions { lies, wind: None, ..c }, wind);
            }
            Some(c) => {
                let lies = if house.bare { Lies::Realistic } else { c.lies };
                // The wind of the rules is already in it.
                let own = if house.blow == Blow::Course { c.wind } else { None };
                game.prepare(&Conditions { lies, wind: own, ..c }, wind);
            }
            None if alone => {}
            None => game.plan_ahead(),
        }
        game.turf = house.turf(game.turf);
        game
    })
}

/// The same ground, played at something else.
fn aim_at(map: &HoleMap, t: Target) -> HoleMap {
    match t {
        Target::Flag(i) => map.toward(i),
        Target::Ring(r) => map.aimed(r.mid),
        Target::Place(p) => map.aimed(p),
        // The flag at the end of it.
        Target::Lane(_) => map.toward(map.hole.targets.len()),
    }
}

/// Who plays next on this hole, and in which order they start. A match keeps its own: whoever won a hole last hits first.
fn starts(round: &Round) -> (Turns, Vec<usize>) {
    let n = round.players.len();
    if round.plan.duel || round.players.iter().any(|p| p.bot.is_some()) {
        let first = rival::honour(round);
        return (Turns::Farthest, (0..n).map(|i| (first + i) % n).collect());
    }
    let turns = round.plan.house.turns;
    let played = round.players.iter().map(|p| p.card.holes.len()).min().unwrap_or(0);
    let holes: Vec<Vec<u32>> = (0..played).map(|h| round.players.iter().map(|p| p.card.holes[h].score).collect()).collect();
    (turns, turns.rank(n, holes.iter().map(Vec::as_slice)))
}

impl Game {
    /// A hole that nobody has played yet, one bag for each player.
    pub(crate) fn new(map: Arc<HoleMap>, bags: Vec<Bag>, tees: &[Tees], air: Air, rng: Rng) -> Self {
        let plays: Vec<_> = tees.iter().map(|t| HolePlay::new(map.facts_from(*t as usize))).collect();
        let (tee, n) = (plays[0].facts.tee, bags.len());
        let first = map.first_look(tees[0] as usize);
        Game {
            plays,
            booked: vec![None; n],
            bags,
            air,
            turf: Turf::default(),
            lies: Lies::default(),
            stage: Stage::Flyover,
            clock: 0.0,
            heading: bot::heading(tee, first),
            club: Club::Driver,
            intent: Intent::default(),
            kind: ShotKind::Full,
            far: 0.0,
            eased: None,
            preview: None,
            advice: None,
            tip: None,
            thinking: None,
            gesture: Gesture::default(),
            pending: None,
            motion: Motion::Wait,
            live: None,
            tape: None,
            feeling: Feeling::Calm,
            way: 0,
            whose: 0,
            cheer: None,
            clean: vec![true; n],
            line: None,
            over: None,
            rng,
            rival: default(),
            fixed: None,
            hurry: false,
            turns: Turns::Farthest,
            rank: (0..n).collect(),
            taken: 0.0,
            late: false,
            count: 2,
            view: 0,
            again: false,
            kept: false,
            turning: None,
            target: Target::Place(map.pin),
            home: map.pin,
            next: None,
            after: None,
            grid: false,
            pointer: default(),
            bar: None,
            load: 0.0,
            nudge: 0.0,
            pushes: Vec::new(),
            ahead: None,
            stale: false,
            bout: default(),
            last: None,
            speech_left: 0.0,
            reach: None,
            reach_key: None,
            reaching: None,
            undo: None,
            chosen: None,
            same: None,
            guess: None,
            map,
        }
    }

    /// A hole that was begun before the game ended. Nobody flies over it again.
    fn go_on(&mut self, balls: Vec<(HolePlay, bool)>) {
        self.booked = balls.iter().map(|b| b.0.finished.map(|_| Gain::default())).collect();
        (self.plays, self.clean) = balls.into_iter().unzip();
        self.clock = 99.0;
    }

    /// Power that should reach the target with the chosen club.
    pub fn guide(&self, turn: usize) -> f64 {
        guide(self, self.play(turn), turn)
    }

    /// The conditions the player chose for measured shots. `wind` is the wind of the course.
    pub fn prepare(&mut self, d: &Conditions, wind: DVec2) {
        let wind = d.wind.map_or(wind, |v| wind.normalize_or(DVec2::X) * v);
        self.air = Air::new(d.altitude, d.celsius, d.humidity, wind);
        self.turf = Turf { firm: d.firm, stimp: d.stimp, green: None };
        self.lies = d.lies;
    }

    /// Sets up the next shot of whoever is next.
    pub(super) fn next_shot<'a>(
        &mut self,
        round: &mut Round,
        who: impl Fn(u64) -> Option<&'a Profile>,
        moments: &mut MessageWriter<Moment>,
    ) {
        let Some(turn) = self.up_next() else { return };
        round.turn = turn;
        self.set_up(round, who, moments);
    }

    /// The first shot is worked out before the hole opens, so that nothing turns once everybody stands there.
    fn plan_ahead(&mut self) {
        let Some(turn) = self.up_next() else { return };
        let play = &self.plays[turn];
        // A round that goes on may do so with a putt, and that needs no plan.
        if play.lie == Surface::Green {
            return;
        }
        let p = contest::advice(&self.map, (play.ball, play.lie), self.bag(turn), self.air, self.bout.goal, false);
        (self.club, self.heading) = (p.club, p.heading);
        self.advice = Some(p);
    }

    /// In the lesson every ball is a new one, where its step can be learned best: on the tee, on the fairway or on the
    /// green. A putt that is on its way to the hole goes on from where it stopped.
    fn lesson_ball(&mut self, step: usize) {
        let play = &self.plays[0];
        let putts = step >= lesson::STEPS - 1;
        if putts && play.lie == Surface::Green {
            return;
        }
        let (map, pin) = (self.map.clone(), self.map.pin);
        let back = (play.facts.tee.xz() - pin).normalize_or(DVec2::Y);
        let near = |far: f64, turn: f64, on: Surface| map.lie_near(back, far, turn, on, 0);
        let place = match step {
            // A short one, so that its mark is in the middle of the meter.
            1 => near(SHORT.0, 0.0, Surface::Fairway),
            2 => near(150.0, 0.0, Surface::Fairway),
            5 => near(115.0, 0.35, Surface::Fairway),
            // Longer and shorter clubs on both sides of this one.
            6 => near(135.0, -0.2, Surface::Fairway),
            _ if putts => near(4.0, 0.3, Surface::Green),
            _ => None,
        };
        let mut play = HolePlay::new(play.facts);
        if let Some(p) = place {
            (play.ball, play.lie) = (DVec3::new(p.x, self.map.height(p.x, p.y), p.y), self.map.surface(p.x, p.y));
        }
        self.plays[0] = play;
    }

    /// The club with its mark in the middle of the meter.
    fn lesson_club(&mut self) {
        let fits = |g: &mut Self, c: Club| {
            g.club = c;
            SHORT.1.contains(&g.guide(0))
        };
        let clubs = [Club::Lob, Club::Sand, Club::Gap, Club::Pitching, Club::Iron9];
        let club = clubs.into_iter().find(|c| fits(self, *c)).unwrap_or(Club::Sand);
        (self.club, self.chosen, self.heading) = (club, Some(club), bot::heading(self.plays[0].ball, self.map.pin));
    }

    /// The next ball lies where it has to, and from the same place club and line are those of the last one.
    fn range_ball<'a>(
        &mut self,
        round: &mut Round,
        who: impl Fn(u64) -> Option<&'a Profile>,
        moments: &mut MessageWriter<Moment>,
    ) {
        let (club, heading) = (self.club, self.heading);
        let told = self.guess.filter(|q| q.told && q.club != Club::Putter).map(|q| q.club);
        if !round.goes_on(&self.plays[round.turn]) {
            let field = &mut round.plan.field;
            if round.put.then == Then::Chance && round.put.ball.is_none() && !round.plan.chip && round.plan.course == RANGE_AT {
                round.put.flag = None;
                field.step(1 + self.rng.below(self.map.hole.targets.len()) as i32, self.map.hole.targets.len() + 1);
            }
            self.lay(round.turn, round.put, round.chips());
        }
        self.next_shot(round, who, moments);
        if round.put.then != Then::Again || round.chips() {
            return;
        }
        (self.club, self.heading, self.kept) = (club, heading, true);
        // What the player said about it holds for the next ones.
        (self.chosen, self.same) = (told, (club != Club::Putter).then_some(club));
        self.fit(round, club);
        // After so many balls the ring is somewhere else.
        let f = &mut round.plan.field;
        let (every, (short, long)) = (f.every as usize, f.reach());
        if f.goal == Goal::Ring && every > 0 && self.next.is_none() && round.row(self.target) >= every {
            round.plan.field.far = another(&mut self.rng, round.plan.field.far.clamp(short, long), short, long);
        }
    }

    /// While the clubs are hit one after the other: the one whose turn it is.
    fn fit(&mut self, round: &Round, now: Club) {
        if round.fitting.is_some()
            && let Some(due) = round.due(now, self.clubs(round.turn))
        {
            (self.club, self.chosen, self.same) = (due, Some(due), None);
        }
    }

    fn clubs(&self, turn: usize) -> impl Iterator<Item = Club> {
        let bag = self.bag(turn);
        Club::ALL[..CLUBS].iter().copied().filter(|c| bag.carries(*c))
    }

    /// Something else on the range is to be played at: its map is made beside the game.
    fn turn_to(&mut self, t: Target) {
        if self.next.unwrap_or(self.target) == t {
            return;
        }
        let map = self.map.clone();
        self.next = Some(t);
        self.turning = Some(AsyncComputeTaskPool::get().spawn(async move { Arc::new(aim_at(&map, t)) }));
    }

    /// Plays at it, once its map is made.
    fn turn_to_flag(&mut self, round: &mut Round, moments: &mut MessageWriter<Moment>) {
        let Some(map) = self.turning.as_mut().and_then(|t| block_on(poll_once(t))) else { return };
        (self.turning, self.map) = (None, map);
        self.target = self.next.take().unwrap_or(self.target);
        let pin = self.map.pin;
        self.plays.iter_mut().for_each(|p| p.facts.pin = pin);
        if !matches!(self.target, Target::Place(_)) {
            self.lay(round.turn, Put { then: Then::Again, ..round.put }, round.chips());
        }
        round.near = None;
        self.next_shot(round, |_| None, moments);
        self.kept = false;
    }

    /// Whoever's turn it is walks up to the ball.
    fn set_up<'a>(&mut self, round: &Round, who: impl Fn(u64) -> Option<&'a Profile>, moments: &mut MessageWriter<Moment>) {
        let turn = round.turn;
        let play = &self.plays[turn];
        let (ball, lie) = (play.ball, play.lie);
        let known = self.advice.take().filter(|_| self.stage == Stage::Flyover);
        self.live = None;
        self.last = None;
        self.line = None;
        self.cheer = None;
        self.tip = None;
        self.pending = None;
        (self.fixed, self.hurry) = (None, false);
        self.gesture.cancel();
        self.intent = Intent::default();
        (self.kind, self.far, self.preview) = (ShotKind::Full, 0.0, None);
        self.motion = Motion::Address;
        self.view = 0;
        self.grid = lie == Surface::Green;
        self.heading = bot::heading(ball, self.goal().xz());
        self.advice = None;
        (self.reach, self.reach_key, self.reaching) = (None, None, None);
        (self.chosen, self.same) = (None, None);
        self.club = self.first_club(turn);
        (self.taken, self.late, self.count) = (0.0, false, 2);
        let me = who(round.players[turn].who);
        let alone = me.map_or(round.plan.house.bare, |p| round.alone(&p.settings));
        if alone && !rival::his(round) {
            self.grid = false;
            // Nobody tells which club it takes.
            let any = if lie == Surface::Tee && self.plays[turn].facts.par > 3 { Club::Driver } else { Club::Iron7 };
            if self.club != Club::Putter && self.bag(turn).carries(any) {
                self.club = any;
            }
            self.thinking = None;
        } else if let Some(p) = known {
            (self.club, self.heading) = (p.club, p.heading);
            self.advice = Some(p);
        } else if rival::his(round) {
            // He has his own plan, and nobody else needs one now.
            self.thinking = None;
        } else if self.club != Club::Putter {
            let (map, bag, air, full) = (self.map.clone(), self.bag(turn).clone(), self.air, round.real());
            let habits = me.map(Profile::habits).filter(|h| full && !bag.habits().is_some_and(|b| b.like(h)));
            let (lies, goal) = (round.lies(me, self.lies), self.bout.goal);
            self.thinking = Some(AsyncComputeTaskPool::get().spawn(async move {
                let new = habits.map(|h| Bag::real(h, lies));
                (contest::advice(&map, (ball, lie), new.as_ref().unwrap_or(&bag), air, goal, full), new)
            }));
        } else if me.is_some_and(|p| p.settings.aims) && !round.real() {
            let (map, turf) = (self.map.clone(), self.turf);
            self.thinking = Some(AsyncComputeTaskPool::get().spawn(async move { (bot::putt(&map, ball, turf), None) }));
        } else {
            self.thinking = None;
        }
        // The short ones are kind to somebody who has not warmed up yet.
        self.fit(round, Club::Lob);
        self.go(Stage::Aim);
        moments.write(Moment::Setup);
    }

    /// Whether the clock for a shot runs now.
    fn times(&self, round: &Round) -> bool {
        let waits = self.stage == Stage::Aim || self.stage == Stage::Flyover && self.again;
        waits && round.plan.house.clock > 0 && round.plan.mode == Mode::Stroke && !rival::his(round)
    }

    /// One stroke, once for each shot.
    fn too_late(&mut self, round: &mut Round, toasts: &mut MessageWriter<Toast>) {
        let p = &mut self.plays[round.turn];
        p.penalties += 1;
        let title = "Time is up".into();
        toasts.write(Toast { kind: ToastKind::Note, title, text: "One stroke is added. Take your time now.".into() });
        if round.plan.house.limit.strokes(p.facts.par).is_some_and(|most| p.score() >= most) {
            p.finished = Some(Outcome::PickedUp);
            round.players[round.turn].whole = false;
            self.gesture.cancel();
            self.again = false;
            self.go(Stage::Rest);
        }
    }

    /// Whoever plays putts wherever they like, and says how many it were.
    pub fn counts(&self, round: &Round) -> bool {
        self.stage == Stage::Aim && !rival::his(round) && self.play(round.turn).counts(round.rule_of(round.turn))
    }

    /// The ball has not left the tee, so it can go to another place on it.
    pub fn teeing(&self, round: &Round) -> bool {
        let p = self.play(round.turn);
        let free = round.plan.mode != Mode::Lesson && round.plan.course != RANGE_AT && !rival::his(round);
        self.stage == Stage::Aim && free && p.lie == Surface::Tee && p.strokes == 0
    }

    /// Somebody else waits who may play first.
    pub fn lets(&self, round: &Round) -> bool {
        let free = self.stage == Stage::Aim && self.pending.is_none() && rival::seat(round).is_none() && round.contest.is_none();
        free && self.plays.iter().filter(|p| p.finished.is_none()).count() > 1
    }

    /// So far to the right of the middle of the tee.
    fn aside(&self, turn: usize) -> f64 {
        let p = &self.plays[turn];
        let look = bot::heading(p.facts.tee, self.map.first_look(0));
        (p.ball.xz() - p.facts.tee.xz()).dot(DVec2::new(look.cos(), look.sin()))
    }

    /// A step to the side on the tee, as far as it is a tee. The line goes on to the same place.
    fn side_step(&mut self, turn: usize, by: i32) {
        let p = &self.plays[turn];
        let look = bot::heading(p.facts.tee, self.map.first_look(0));
        let right = DVec2::new(look.cos(), look.sin());
        let now = self.aside(turn);
        let to = ((now / STEP_ASIDE).round() + by as f64) * STEP_ASIDE;
        let at = p.facts.tee.xz() + right * to;
        if to.abs() > ASIDE || self.map.surface(at.x, at.y) != Surface::Tee {
            return;
        }
        let far = self.advice.map_or(200.0, |p| p.target.distance(self.plays[turn].ball));
        let goal = p.ball.xz() + DVec2::new(self.heading.sin(), -self.heading.cos()) * far;
        self.plays[turn].ball = DVec3::new(at.x, self.map.height(at.x, at.y), at.y);
        self.heading = bot::heading(self.plays[turn].ball, goal);
        self.reach_key = None;
    }

    fn situation(&self, round: &Round, profile: &Profile) -> Situation {
        let play = self.play(round.turn);
        let mut skill = self.bag(round.turn).skill;
        skill.putting = calm(skill.putting, self, round);
        Situation {
            club: self.club,
            lie: play.lie,
            stance: bot::stance(&*self.map, play.ball, self.heading),
            skill,
            intent: self.intent,
            assist: round.assist(&profile.settings),
            kind: self.kind.with(self.club),
        }
    }

    /// The rest of the way of the ball in one go: every step of it, so it ends where it would have ended.
    fn finish_flight(&mut self) {
        let map = self.map.clone();
        let Some(l) = &mut self.live else { return };
        while !l.sim.ball.phase.done() {
            l.sim.step(&*map, &mut |_| {});
            l.path.push(l.sim.ball.pos.as_vec3());
            l.times.push(l.sim.time as f32);
        }
    }

    /// Lets go of the ball.
    fn launch(&mut self, launch: Launch, contact: Contact, strike: &Strike, measured: Option<Reading>, turn: usize) {
        let play = self.play(turn);
        let (ball, from) = (play.ball, play.lie);
        let start = DVec3::new(ball.x, self.map.height(ball.x, ball.z), ball.z);
        let lift = match (from, &measured) {
            // Never the club: a measured shot must not depend on it.
            (Surface::Tee, Some(_)) => MAT_TEE,
            (Surface::Tee, None) if self.club != Club::Putter => tee_height(self.club),
            _ => 0.0,
        };
        let set_off = if measured.is_some() { Sim::measured } else { Sim::new };
        // Rings and boats have no hole.
        let hole = (!self.bout.open).then_some(self.map.pin);
        let mut sim = set_off(start + DVec3::Y * lift, launch, self.heading, self.air, hole);
        sim.turf = self.turf;
        sim.twist = if measured.is_some() { 0.0 } else { strike.spare() };
        (self.pushes, self.ahead, self.stale) = (Vec::new(), None, false);
        self.last = measured.is_none().then_some(*strike);
        self.live = Some(Live {
            club: self.club,
            launch,
            contact,
            heading: self.heading,
            from,
            power: strike.power,
            measured,
            before: ball,
            ..Live::new(sim, &self.map)
        });
        self.go(Stage::Flight);
    }
}

/// Metres that the ball can go to each side on the tee, and in one step.
const ASIDE: f64 = 3.0;
const STEP_ASIDE: f64 = 0.5;

/// How high every measured shot starts on a tee.
const MAT_TEE: f64 = 0.02;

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
    (mut profile, mut roster): (ResMut<Profile>, ResMut<Roster>),
    mut moments: MessageWriter<Moment>,
    mut toasts: MessageWriter<Toast>,
    book: Res<Book>,
) {
    let (Some(mut round), acts) = (round, acts.read().copied().collect::<Vec<_>>()) else { return };
    let Some(mut g) = game else {
        if acts.contains(&Act::Leave) {
            commands.remove_resource::<Game>();
            next.set(Screen::Home);
        }
        return;
    };
    // Nobody plays for the rival.
    let own = |a: &Act| {
        matches!(
            a,
            Act::Next | Act::Pause | Act::Resume | Act::Leave | Act::Rule(_) | Act::Help | Act::View | Act::Balls | Act::Clubs
        )
    };
    let acts = acts.into_iter().filter(|a| own(a) || !rival::his(&round) || g.stage == Stage::HoleOver).collect::<Vec<_>>();
    for a in acts {
        let aiming = g.stage == Stage::Aim;
        // There is nothing to hit while somebody counts putts.
        let counts = g.counts(&round);
        // A game has an order of its own, and nothing in it is taken back.
        let set = matches!(a, Act::Fly | Act::Fit | Act::Out(_) | Act::PickUp | Act::Drop | Act::Rule(_) | Act::OtherRule);
        if set && round.contest.is_some() {
            continue;
        }
        match a {
            Act::Club(by) if counts => g.count = (g.count as i32 - by).clamp(1, 9) as u32,
            Act::Next if counts => {
                let turn = round.turn;
                let n = g.count;
                if g.plays[turn].putted(n, round.rule_of(turn)).is_some() {
                    g.live = None;
                    g.go(Stage::Rest);
                }
            }
            Act::Putter | Act::Aim(_) | Act::Far(_) | Act::Preview | Act::Shape(..) if counts => {}
            Act::Let(by) if g.lets(&round) => {
                let n = g.plays.len() as i32;
                let others = (1..n).map(|k| (round.turn as i32 + k * by.signum()).rem_euclid(n) as usize);
                if let Some(i) = others.into_iter().find(|i| g.plays[*i].finished.is_none()) {
                    round.turn = i;
                    roster.turn_to(&mut profile, round.players[i].who);
                    g.guess = None;
                    g.set_up(&round, |who| roster.find(&profile, who), &mut moments);
                }
            }
            Act::Side(by) if aiming && g.teeing(&round) => g.side_step(round.turn, by),
            Act::Club(by) if aiming => {
                if g.play(round.turn).lie == Surface::Green {
                    // Chipping from the green is allowed, by asking for it.
                    g.club = if g.club == Club::Putter { g.bag(round.turn).next(Club::Putter, -1) } else { Club::Putter };
                } else {
                    g.club = g.bag(round.turn).next(g.club, by);
                }
                g.chosen = Some(g.club);
                g.kind = g.kind.with(g.club);
                g.preview = None;
            }
            Act::Aim(deg) if aiming => {
                g.heading += deg.to_radians();
                g.preview = None;
            }
            Act::Far(by) if aiming && !round.real() => {
                let most = if g.club == Club::Putter { 6.0 } else { 80.0 };
                g.far = (g.far + by).clamp(-most, most);
                g.preview = None;
            }
            Act::Kind if aiming && !round.real() && g.club != Club::Putter => g.kind = g.kind.next(g.club),
            Act::Preview
                if aiming
                    && g.club == Club::Putter
                    && !round.real()
                    && g.preview.is_none()
                    && !round.alone(&profile.settings) =>
            {
                let turn = round.turn;
                if round.players[turn].previews > 0 {
                    round.players[turn].previews -= 1;
                    g.preview = Some((roll_ahead(&g, turn), 0.0));
                }
            }
            Act::Shape(shape, spin) if aiming => g.intent = Intent { shape: shape.clamp(-1.0, 1.0), spin: spin.clamp(-1.0, 1.0) },
            Act::View if aiming => g.view = (g.view + 1) % 3,
            Act::Green if aiming => g.view = if g.view == 2 { 0 } else { 2 },
            Act::Fly if aiming => {
                g.go(Stage::Flyover);
                g.again = true;
            }
            Act::Putter if aiming => {
                let bag = g.bag(round.turn);
                let sand = if bag.carries(Club::Sand) { Club::Sand } else { bag.next(Club::Putter, -1) };
                let back = g.advice.map(|p| p.club).filter(|c| *c != Club::Putter).unwrap_or(sand);
                g.club = if g.club == Club::Putter { back } else { Club::Putter };
                g.chosen = Some(g.club);
            }
            Act::Help => {
                if hud.quick {
                    hud.play_on();
                    continue;
                }
                hud.quick = !hud.paused;
                hud.help = !(hud.paused && hud.help);
                (hud.paused, hud.balls, hud.clubs) = (true, false, false);
            }
            Act::Balls => (hud.balls, hud.clubs, hud.help, hud.quick) = (hud.paused && !hud.balls, false, false, false),
            Act::Clubs => {
                if hud.quick {
                    hud.play_on();
                    continue;
                }
                hud.quick = !hud.paused;
                hud.clubs = !(hud.paused && hud.clubs);
                (hud.paused, hud.balls, hud.help) = (true, false, false);
            }
            Act::Fit if round.plan.mode == Mode::Range => {
                if round.fitting.take().is_some() {
                    // Enough of it, or done: this is what came out.
                    (hud.paused, hud.clubs, hud.balls, hud.help, hud.quick) = (true, true, false, false, true);
                    continue;
                }
                hud.play_on();
                if aiming && (round.plan.chip || round.put != default()) {
                    // For that every ball lies on the tee.
                    (round.plan.chip, round.put) = (false, default());
                    g.lay(round.turn, default(), false);
                    g.set_up(&round, |who| roster.find(&profile, who), &mut moments);
                }
                round.fitting = Some(round.shots.len());
                g.bags[round.turn].leave_out(profile.settings.sets.left_out());
                if aiming {
                    g.fit(&round, Club::Lob);
                }
            }
            Act::Out(i) if round.plan.mode == Mode::Range => {
                let r = &mut *round;
                let Some(s) = r.shots.get_mut(i) else { continue };
                s.out = !s.out;
                if let Some(at) = s.at {
                    r.log.out(at, s.out);
                }
                if profile.id == r.players[r.turn].who {
                    let me = &mut profile.progress;
                    if s.out {
                        s.gone = me.take_out(s.shot.club, s.shot.carry, s.shot.offline);
                    } else if let Some((club, shot)) = s.gone.take() {
                        me.put_back(club.map(|_| s.shot.club), shot);
                    }
                }
            }
            Act::Hole(by) if round.contest.is_some() => {
                if aiming {
                    g.other_boat(&round, by);
                }
            }
            Act::Hole(by) if round.plan.course == RANGE_AT => {
                if aiming {
                    round.put = Put::new(round.put.then);
                    let f = &mut round.plan.field;
                    f.step(by, g.map.hole.targets.len() + 1);
                    let (flag, far, wide) = (f.flag, f.far, f.wide);
                    profile.settings.field = Field { flag, far, wide, ..profile.settings.field };
                }
            }
            Act::Hole(by) if round.plan.mode == Mode::Range => {
                let all = book.course(round.plan.course).holes.len() as i32;
                round.hole = (round.hole as i32 + by).rem_euclid(all) as usize;
                round.put = Put::new(round.put.then);
                commands.remove_resource::<Game>();
                commands.insert_resource(order(&round.plan, round.hole));
                return;
            }
            Act::Put(what) if g.puts(&round) => match g.put(what, &mut round, profile.settings.units) {
                Ok(true) => {
                    let view = g.view;
                    g.set_up(&round, |who| roster.find(&profile, who), &mut moments);
                    g.view = view;
                }
                Ok(false) => {}
                Err((title, text)) => {
                    toasts.write(Toast { kind: ToastKind::Note, title: title.into(), text: text.into() });
                }
            },
            Act::Hide => hud.hide = !hud.hide,
            Act::Sign => hud.no_sign = !hud.no_sign,
            Act::Grid if !round.alone(&profile.settings) => g.grid = !g.grid,
            Act::HitWith(by) => {
                let (who, sea) = (round.players[round.turn].who, g.bout.goal.is_some());
                let Some(q) = g.guess.as_mut().filter(|q| q.turn == round.turn && q.club != Club::Putter && profile.id == who)
                else {
                    continue;
                };
                q.club = q.club.step(by);
                q.told = true;
                let club = q.club;
                // Balls at sea and those with help are in no book.
                let r = &mut *round;
                if let Some(s) = r.shots.last_mut().filter(|_| !sea) {
                    s.shot.club = club;
                    if s.at.is_some() {
                        r.log.change(who, |s| (s.club, s.known) = (club, Known::Told));
                    }
                }
                let me = &mut profile.progress;
                if let Some(f) = q.filed.as_mut().filter(|_| !round.shots.last().is_some_and(|s| s.out)) {
                    // The marks stay quiet here: the ball has long stopped.
                    me.refile(f, q.club);
                }
                me.pace = q.pace;
                me.pace_from(q.speed / (q.club.spec().speed * MPH));
            }
            // It sails on, so the caddie looks again.
            Act::Suggest if aiming && !round.alone(&profile.settings) && g.bout.goal.is_some() => g.other_boat(&round, 0),
            Act::Suggest if aiming && !round.alone(&profile.settings) => {
                g.chosen = None;
                if let Some(p) = g.advice {
                    (g.club, g.heading, g.intent) = (p.club, p.heading, Intent::default());
                    (g.kind, g.far) = (ShotKind::Full, 0.0);
                } else {
                    g.heading = bot::heading(g.play(round.turn).ball, g.map.pin);
                }
            }
            Act::Next if rival::his(&round) && matches!(g.stage, Stage::Aim | Stage::Swing | Stage::Flight) => g.hurry = true,
            Act::Enough if g.stage == Stage::HoleOver && round.ended.is_some() => {
                // The card ends here.
                let me = &round.players[0];
                let (card, golfer) = (me.card.clone(), me.golfer.clone());
                if profile.id == me.who && !profile.guest && card.holes.len() < round.plan.holes {
                    // Not a whole round, but how somebody plays is seen in it, too.
                    let course = book.course(round.plan.course).id.clone();
                    let past = Past { day: crate::app::today(), course, golfer, card, sensor: round.with_sensor, help: me.help };
                    profile.history.insert(0, past);
                    profile.history.truncate(ROUNDS_KEPT);
                }
                round.plan.holes = round.players[0].card.holes.len();
                g.clock = 999.0;
            }
            Act::Enough if g.stage == Stage::HoleOver && round.tied() => {
                round.agreed = true;
                g.clock = 999.0;
            }
            Act::Next => match g.stage {
                Stage::Flyover => g.clock = 99.0,
                Stage::Flight => {
                    if g.live.as_ref().is_some_and(|l| l.sim.time > 0.4) {
                        g.finish_flight();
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
            Act::Resume => hud.play_on(),
            Act::Rule(_) | Act::OtherRule => {
                let rule = if let Act::Rule(r) = a {
                    r
                } else {
                    let old = round.rule();
                    let next = match old.putting.next() {
                        Putting::Real if !round.real() => Putting::Real.next(),
                        p => p,
                    };
                    fairwhirl_core::round::PuttRule { putting: next, ..old }
                };
                if a == Act::OtherRule {
                    let (title, text) = (rule.putting.label().to_string(), rule.says(profile.settings.units));
                    toasts.write(Toast { kind: ToastKind::Note, title, text });
                }
                round.set_rule(rule);
                let turn = round.turn;
                // Kept by whoever it belongs to.
                let real = round.real();
                if real || !(0..turn).any(|i| !round.hits_real(i)) {
                    profile.settings.choose(rule, real);
                }
                if aiming && g.plays[turn].recheck(rule).is_some() {
                    g.live = None;
                    g.go(Stage::Rest);
                }
            }
            Act::PickUp if aiming => {
                let turn = round.turn;
                let p = &mut g.plays[turn];
                p.penalties = round.plan.house.limit.picked_up(p.facts.par, p.score()) - p.strokes;
                p.finished = Some(Outcome::PickedUp);
                round.players[turn].whole = false;
                g.go(Stage::Rest);
            }
            Act::Mulligan if g.can_undo(&round) => {
                let Some(old) = g.undo.take() else { continue };
                let turn = old.turn;
                roster.turn_to(&mut profile, round.players[turn].who);
                let practice = round.plan.mode.free();
                round.shots.pop();
                if g.tape.as_ref().is_some_and(|t| t.live.measured.is_some()) {
                    let who = round.players[turn].who;
                    round.log.change(who, |s| s.again = true);
                    round.log.coaches.entry(who).or_default().undo(old.coach);
                }
                let me = &mut round.players[turn];
                // Whatever the shot earned goes with it, records too.
                if profile.id == me.who {
                    profile.progress = old.progress;
                }
                (me.gain, me.level) = (old.gain, old.level);
                if g.booked[turn].take().is_some() && me.extra.pop().is_none() {
                    if me.card.holes.len() >= round.plan.holes && !practice {
                        profile.history.remove(0);
                    }
                    let me = &mut round.players[turn];
                    me.card.holes.pop();
                    me.rules.pop();
                }
                g.plays[turn] = old.play;
                if g.plays[turn].strokes == 0 {
                    round.players[turn].untee();
                }
                // The flag may have been moved since.
                g.plays[turn].facts.pin = g.map.pin;
                (g.clean[turn], round.players[turn].whole) = (false, false);
                g.over = None;
                g.guess = None;
                g.next_shot(&mut round, |who| roster.find(&profile, who), &mut moments);
            }
            Act::Drop if aiming || g.stage == Stage::Rest => {
                let map = g.map.clone();
                if g.plays[round.turn].swap_drop(&*map) && aiming {
                    g.set_up(&round, |who| roster.find(&profile, who), &mut moments);
                }
            }
            Act::Hurry => {
                hud.play_on();
                match g.stage {
                    Stage::Flyover | Stage::Rest | Stage::HoleOver => g.clock = 99.0,
                    Stage::Flight => g.finish_flight(),
                    Stage::Swing => {
                        if let Motion::Down(left, _) = &mut g.motion {
                            *left = 0.0;
                        }
                    }
                    Stage::Replay => {
                        let over = g.over.is_some();
                        g.go(if over { Stage::HoleOver } else { Stage::Rest });
                        g.clock = 99.0;
                    }
                    _ => {}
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
pub fn think(game: Option<ResMut<Game>>, round: Option<Res<Round>>, profile: Res<Profile>, time: Res<Time>) {
    let (Some(mut g), Some(round)) = (game, round) else { return };
    if let Some(task) = &mut g.thinking
        && let Some((p, bag)) = block_on(poll_once(task))
    {
        g.thinking = None;
        g.advice = Some(p);
        if let Some(b) = bag {
            let i = round.turn.min(g.bags.len() - 1);
            g.bags[i] = b;
            g.reach_key = None;
        }
        // A real player sees advice when it comes. On screen it must not change the club in the hand.
        if g.stage == Stage::Aim && g.chosen.is_none() && !g.kept && (g.clock < 4.0 || round.real()) {
            let on = g.bout.sailed(g.play(round.turn).ball, &p);
            (g.club, g.heading) = (p.club, p.heading + on);
        }
    }
    if !matches!(g.stage, Stage::Aim) {
        return;
    }
    let r = |v: f64, k: f64| (v * k).round() as i64;
    if let Some(p) = &mut g.preview {
        p.1 += time.delta_secs();
        if p.1 > PREVIEW {
            g.preview = None;
        }
    }
    ease(&mut g, &round, &profile);
    let bend = r(g.intent.shape, 20.0) * 1000 + r(g.intent.spin, 20.0);
    let key = (g.club, r(g.heading, 700.0), bend, r(g.far, 5.0) * 10 + g.kind as i64);
    if let Some(task) = &mut g.reaching {
        let Some(r) = block_on(poll_once(task)) else { return };
        (g.reach, g.reaching) = (Some(r), None);
    }
    if g.reach_key == Some(key) {
        return;
    }
    g.reach_key = Some(key);
    let _t = crate::pace::took("reach");
    let play = g.play(round.turn).clone();
    if g.club == Club::Putter {
        let d = play.to_pin();
        g.reach = Some(Reach { carry: 0.0, total: d, land: play.ball, end: DVec3::new(g.map.pin.x, 0.0, g.map.pin.y) });
        return;
    }
    let power = if round.real() && g.club != Club::Lob { 1.0 } else { guide(&g, &play, round.turn) };
    let l = if round.real() {
        g.bag(round.turn).launch(g.club, power, play.lie, default())
    } else {
        let mut sit = g.situation(&round, &profile);
        sit.skill.control = 1.0;
        resolve(&Strike { power, ..default() }, &sit, &mut Rng::new(0)).0
    };
    let mut sim = Sim::new(play.ball, l, g.heading, g.air, None);
    sim.turf = g.turf;
    let map = g.map.clone();
    let mut run = move || {
        sim.finish(&*map);
        let land = sim.landed.unwrap_or(sim.ball.pos);
        Reach { carry: sim.carry(), total: sim.total(), land, end: sim.ball.pos }
    };
    // A whole flight is too long for one frame of a small processor.
    if crate::bundle::lean() {
        g.reaching = Some(AsyncComputeTaskPool::get().spawn(async move { run() }));
    } else {
        g.reach = Some(run());
    }
}

/// Power that should reach the target with this club.
fn guide(g: &Game, play: &HolePlay, turn: usize) -> f64 {
    if g.club == Club::Putter {
        // Uphill needs more, downhill less.
        if let Some(p) = g.advice.filter(|p| p.club == Club::Putter && g.far == 0.0) {
            return p.power.clamp(0.05, 1.0);
        }
        let d = play.to_pin() + g.far;
        let rise = g.map.height(g.map.pin.x, g.map.pin.y) - play.ball.y;
        let roll = Surface::Green.feel().roll;
        return putt_power((d + rise / roll * 0.95 + 0.35).max(0.3)).clamp(0.05, 1.0);
    }
    if g.kind.with(g.club) != ShotKind::Full {
        return g.eased.map_or(1.0, |e| e.1);
    }
    let (bag, keeps) = (g.bag(turn), g.bag(turn).keeps(play.lie));
    if let Some(p) = g.advice.filter(|p| p.club == g.club) {
        if g.far == 0.0 {
            return p.power.clamp(0.05, 1.0);
        }
        return bag.power_for(g.club, (bag.carry(g.club, p.power) + g.far / keeps).max(1.0)).clamp(0.05, 1.0);
    }
    // From here the caddie would only go so far. A target that was moved is meant from there.
    let goal = g.advice.filter(|_| g.far != 0.0).map_or(play.to_pin(), |p| p.target.distance(play.ball)) + g.far;
    // A ball goes further to what lies lower.
    let goal = goal + if g.bout.goal.is_some() { g.rise(play) * 0.9 } else { 0.0 };
    bag.power_for(g.club, goal.max(1.0) / keeps).clamp(0.05, 1.0)
}

/// The pull for a pitch, a chip and so on: tried out on level ground, as the lie and the slope let it fly.
fn ease(g: &mut Game, round: &Round, profile: &Profile) {
    let kind = g.kind.with(g.club);
    if kind == ShotKind::Full || round.real() {
        return;
    }
    let play = g.play(round.turn);
    let rise = g.rise(play);
    let goal = (play.to_pin() + g.far + rise * 0.9).max(1.0);
    let key = (g.club, kind as i64, (goal * 5.0) as i64, (g.heading * 200.0) as i64);
    if g.eased.is_some_and(|e| e.0 == key) {
        return;
    }
    let mut sit = g.situation(round, profile);
    sit.skill.control = 1.0;
    // A chip and a punch run to the flag, the others fly there.
    let runs = matches!(kind, ShotKind::Chip | ShotKind::Punch);
    let far = |power: f64| {
        let l = resolve(&Strike { power, ..default() }, &sit, &mut Rng::new(0)).0;
        let mut sim = Sim::new(DVec3::ZERO, l, 0.0, Air { wind: DVec2::ZERO, ..g.air }, None);
        let ground = fairwhirl_core::ground::Flat(if runs { Surface::Green } else { Surface::Fairway });
        sim.finish(&ground);
        if runs { sim.total() } else { sim.carry() + 0.5 }
    };
    let (mut low, mut high) = (0.05, 1.0);
    for _ in 0..8 {
        let mid = (low + high) * 0.5;
        if far(mid) < goal { low = mid } else { high = mid }
    }
    g.eased = Some((key, high));
}

/// Seconds that the way of a putt is shown.
pub const PREVIEW: f32 = 6.0;
/// How long somebody has only just come to the ball.
const FRESH: f32 = 1.5;

/// A putt to the mark, struck straight, as it would roll from here.
fn roll_ahead(g: &Game, turn: usize) -> Vec<Vec3> {
    let play = g.play(turn);
    let power = guide(g, play, turn);
    let l = Launch { speed: putt_speed(power * power * LONG_PUTT), ..default() };
    let mut sim = Sim::new(play.ball, l, g.heading, g.air, Some(g.map.pin));
    sim.turf = g.turf;
    let mut path = vec![play.ball.as_vec3()];
    while !sim.ball.phase.done() {
        sim.step(&*g.map, &mut |_| {});
        let p = sim.ball.pos.as_vec3();
        if p.distance(path[path.len() - 1]) > 0.08 {
            path.push(p);
        }
    }
    path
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
    (mut toasts, mut cheers): (MessageWriter<Toast>, MessageWriter<Cheer>),
    lesson: Option<Res<lesson::Lesson>>,
    mut acts: MessageWriter<Act>,
) {
    let (Some(mut g), Some(mut round)) = (game, round) else { return };
    if hud.paused {
        // A flag that was moved on that page stands there at once: the way to it is on the page.
        if g.puts(&round) {
            let to = g.wants(&round, profile.settings.units);
            g.turn_to(to);
            if g.turning.as_ref().is_some_and(|t| t.is_finished()) {
                g.turn_to_flag(&mut round, &mut moments);
            }
        }
        return;
    }
    macro_rules! desk {
        () => {
            Desk { profile: &mut profile, roster: &roster, book: &book, toasts: &mut toasts, cheers: &mut cheers }
        };
    }
    // Another light or wind was chosen while it paused: the place is made anew.
    if round.plan.course == RANGE_AT && round.contest.is_none() {
        let Field { flag, far, .. } = round.plan.field;
        let want = Field { flag, far, ..profile.settings.field };
        let same = round.plan.field.same_place(&want);
        if round.plan.field != want {
            round.plan.field = want;
            if want.goal != Goal::Flag && (round.plan.chip || round.put != default()) {
                // Rings and fairways are for balls from the tee.
                (round.plan.chip, round.put) = (false, default());
            }
        }
        if !same {
            commands.remove_resource::<Game>();
            commands.insert_resource(order(&round.plan, 0));
            return;
        }
    }
    if g.stage == Stage::Aim && round.contest.is_none() && round.plan.mode.free() {
        let to = g.wants(&round, profile.settings.units);
        g.turn_to(to);
    }
    if round.plan.mode == Mode::Range {
        // The bag can be packed anew while it pauses.
        g.bags[round.turn].leave_out(profile.settings.sets.left_out());
    }
    let dt = time.delta_secs();
    g.clock += dt;
    if g.times(&round) {
        g.taken += dt;
        if g.taken >= round.plan.house.clock as f32 && !std::mem::replace(&mut g.late, true) {
            g.too_late(&mut round, &mut toasts);
        }
    }
    g.sail(&mut round, dt as f64);
    if g.turning.is_some() && g.stage == Stage::Aim {
        g.turn_to_flag(&mut round, &mut moments);
    }
    let turn = round.turn;
    match g.stage {
        Stage::Flyover => {
            let long = if profile.settings.calm { 2.5 } else { 7.5 };
            if g.clock > long && !g.again && !rivals_turn(&mut g, &mut round, &mut desk!()) {
                return;
            }
            let habits = |who| roster.find(&profile, who);
            if g.clock > long && std::mem::take(&mut g.again) {
                // Seen again: club and line are as they were.
                g.go(Stage::Aim);
            } else if g.clock > long || round.plan.mode == Mode::Lesson || round.plan.course == RANGE_AT {
                g.next_shot(&mut round, habits, &mut moments);
            }
        }
        // The rival stands there for a moment, and hits it.
        Stage::Aim if rival::his(&round) && (g.clock > 0.9 || g.hurry) => {
            let style = book.golfer(&round.players[turn].golfer).style;
            g.hits(turn, style);
        }
        Stage::Swing => {
            if let Motion::Down(left, power) = g.motion {
                let left = left - dt;
                if left > 0.0 {
                    g.motion = Motion::Down(left, power);
                } else {
                    let mut desk =
                        Desk { profile: &mut profile, roster: &roster, book: &book, toasts: &mut toasts, cheers: &mut cheers };
                    strike(&mut g, &mut round, &mut desk, &mut moments);
                }
            }
        }
        Stage::Flight => {
            if let Motion::Through(t, p) = g.motion {
                g.motion = Motion::Through(t + dt, p);
            }
            if g.hurry {
                g.finish_flight();
            }
            let done = g.live.as_ref().is_none_or(|l| l.sim.ball.phase.done());
            if done {
                let mut desk =
                    Desk { profile: &mut profile, roster: &roster, book: &book, toasts: &mut toasts, cheers: &mut cheers };
                settle(&mut g, &mut round, &mut desk, &mut moments);
            }
        }
        Stage::Rest => {
            if let Motion::Feel(f, t) = g.motion {
                g.motion = Motion::Feel(f, t + dt);
            }
            // Picked up, or ended by a change of rule.
            let range = round.plan.mode == Mode::Range || round.loose();
            if g.plays[turn].finished.is_some() && g.booked[turn].is_none() && !range {
                let mut desk =
                    Desk { profile: &mut profile, roster: &roster, book: &book, toasts: &mut toasts, cheers: &mut cheers };
                let feats = finish(&mut g, &mut round, &mut desk);
                desk.cheer(&mut g, &round, &feats, &mut moments);
            }
            let wait: f32 = if rival::his(&round) {
                // A look at him only when it was worth one.
                if g.hurry {
                    0.3
                } else if matches!(g.feeling, Feeling::Thrilled | Feeling::Furious) {
                    3.0
                } else {
                    0.95
                }
            } else if round.stays(Some(&profile)) {
                1.6
            } else if round.bare() {
                crate::eyes::stay(&g, &round)
            } else if g.plays[turn].finished.is_some() {
                2.4
            } else {
                stay(book.golfer(&round.players[turn].golfer), &g, &round, profile.settings.calm, profile.settings.left_handed)
                    .max(2.0)
            };
            // Time to read what the lesson says about the ball.
            let wait = if round.plan.mode == Mode::Lesson { wait.max(3.6) } else { wait };
            // Time to read a tip from where the ball was hit. The next real shot cuts it short.
            let wait = if g.tip.is_some() { wait.max(6.5) } else { wait };
            // Time to enjoy a record. Any press, or the next real shot, cuts it short.
            let wait = wait.max(g.cheer.map_or(0.0, crate::party::length));
            if g.clock > wait {
                if round.contest.is_some() {
                    let more = g.next_ball(&mut round, |who| roster.find(&profile, who), &mut moments);
                    if !more && g.up_next().is_none() {
                        contest::finish(&mut round, &mut profile, &mut roster, &mut toasts);
                        next.set(Screen::Results);
                    }
                } else if range {
                    let before = g.club;
                    g.range_ball(&mut round, |who| roster.find(&profile, who), &mut moments);
                    if round.fitting.is_some() {
                        if round.due(before, g.clubs(round.turn)).is_none() {
                            acts.write(Act::Fit);
                        } else if g.club != before {
                            let title = format!("Now the {}", g.club.name().to_lowercase());
                            let text = format!("{} balls, as you always hit them.", FIT - round.fitted(g.club));
                            toasts.write(Toast { kind: ToastKind::Note, title, text });
                        }
                    }
                } else if g.plays.iter().all(|p| p.finished.is_some()) {
                    // What was won goes into the book of whoever plays, not into the rival's.
                    if let Some(i) = rival::seat(&round) {
                        roster.turn_to(&mut profile, round.players[1 - i].who);
                    }
                    hole_over(&mut g, &mut round, &mut desk!(), &mut moments);
                } else {
                    let step = lesson.as_ref().filter(|_| round.plan.mode == Mode::Lesson).map(|l| l.step());
                    if let Some(step) = step {
                        g.lesson_ball(step);
                    }
                    if !rivals_turn(&mut g, &mut round, &mut desk!()) {
                        return;
                    }
                    let habits = |who| roster.find(&profile, who);
                    g.next_shot(&mut round, habits, &mut moments);
                    if step == Some(1) {
                        g.lesson_club();
                    }
                }
            }
        }
        Stage::HoleOver => {
            if let Motion::Feel(f, t) = g.motion {
                g.motion = Motion::Feel(f, t + dt);
            }
            // They leave it at that.
            if round.agreed && round.ended.is_none() {
                settle_match(&mut round, &mut desk!());
            }
            // The last card waits for whoever reads it: the results come where a finger may be on its way to it.
            let last = round.done() || round.tied() || round.ended.is_some() && round.players.len() > 1;
            let wait = match (round.with_sensor, last) {
                (true, _) => 9.0,
                (_, true) => 90.0,
                _ => 14.0,
            };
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

/// What a finished shot is written into, and how it is told.
pub struct Desk<'a, 'w> {
    pub profile: &'a mut Profile,
    pub roster: &'a Roster,
    pub book: &'a Book,
    pub toasts: &'a mut MessageWriter<'w, Toast>,
    pub cheers: &'a mut MessageWriter<'w, Cheer>,
}

impl Desk<'_, '_> {
    fn scene(&self, g: &Game, round: &Round, sensor: bool) -> Scene {
        let counts = round.plan.mode == Mode::Stroke && !self.profile.guest && g.clean[round.turn];
        let course = self.book.course(round.plan.course).id.clone();
        let help = round.players[round.turn].help.filter(|_| !sensor);
        Scene { course, hole: round.hole as u32, rule: round.rule_of(round.turn), sensor, counts, help }
    }
    fn add(&mut self, round: &mut Round, fact: &Fact) -> Gain {
        let group = round.players.iter().filter(|p| p.bot.is_none()).count() > 1;
        let turn = round.turn;
        // Nobody keeps a book for the rival.
        if round.players[turn].bot.is_some() {
            return Gain::default();
        }
        Ledger { profile: self.profile, book: self.book, player: &mut round.players[turn], group }.add(fact, self.toasts)
    }
    /// Celebrates in the same moment the marks are certain.
    fn cheer(&mut self, g: &mut Game, round: &Round, feats: &[Feat], moments: &mut MessageWriter<Moment>) {
        let at = self.scene(g, round, round.real());
        let group = round.players.len() > 1;
        let units = self.profile.settings.units;
        if let Some(c) = crate::party::judge(feats, self.profile, self.roster, &at, group, units) {
            let size = c.size();
            g.cheer = Some(size.max(g.cheer.unwrap_or(size)));
            if size > Size::Short {
                (g.feeling, g.way) = (Feeling::Record, 0);
                g.motion = Motion::Feel(Feeling::Record, 0.0);
            }
            moments.write(Moment::Cheer(size));
            self.cheers.write(c);
        }
    }
}

/// The club meets the ball.
fn strike(g: &mut Game, round: &mut Round, desk: &mut Desk, moments: &mut MessageWriter<Moment>) {
    let Some((strike, reading)) = g.pending.take() else {
        g.motion = Motion::Address;
        g.go(Stage::Aim);
        return;
    };
    let turn = round.turn;
    let hole = desk.profile.progress.bests.book(round.real());
    g.line = hole.hole(&desk.book.course(round.plan.course).id, round.hole as u32).and_then(|h| h.drive);
    let me = &round.players[turn];
    g.undo = Some(Undo {
        turn,
        play: g.plays[turn].clone(),
        progress: desk.profile.progress.clone(),
        gain: me.gain.clone(),
        level: me.level,
        coach: round.log.coaches.get(&me.who).cloned().unwrap_or_default(),
    });
    let sit = g.situation(round, desk.profile);
    let mut helped = false;
    let (launch, contact, measured) = match reading {
        None if g.fixed.is_some() => {
            let (l, c) = g.fixed.take().unwrap_or_default();
            (l, c, None)
        }
        // As measured. Only the lie takes its fixed share, and there is help for whoever asked for it.
        Some(r) => {
            let help = round.helps(Some(&*desk.profile));
            let l = help.play(r.launch, sit.lie, g.lies, g.club == Club::Putter);
            helped = l != g.lies.play(r.launch, sit.lie);
            (l, real_contact(&r), Some(r))
        }
        None => {
            let (l, c) = resolve(&strike, &sit, &mut g.rng);
            (l, c, None)
        }
    };
    if measured.is_none() {
        g.guess = None;
    }
    let at = g.play(turn).ball.as_vec3();
    // The words are for people: Perfect is rare. The ball does not know them.
    let said = if measured.is_none() { word(&strike, contact) } else { contact };
    if measured.is_none() {
        // A putt that the game has aimed is no work of an expert.
        let now = if g.advice.is_some_and(|p| p.club == Club::Putter) { Assist::Relaxed } else { sit.assist };
        let help = &mut round.players[turn].help;
        *help = Some(help.map_or(now, |h| h.min(now)));
    }
    moments.write(Moment::Strike { club: g.club, contact: said, lie: sit.lie, speed: launch.speed as f32, at });
    g.motion = Motion::Through(0.0, strike.power as f32);
    if helped {
        // It is no record, and neither is what it is a part of.
        (g.clean[turn], round.players[turn].whole) = (false, false);
    }
    g.bout.leaves(round, g.club, g.heading);
    let air = g.air;
    if measured.is_none() && desk.book.golfer(&round.players[turn].golfer).style == SwingStyle::Punch {
        // Her low ball slips under much of the wind.
        g.air.wind *= 0.6;
    }
    g.launch(launch, contact, &strike, measured, turn);
    g.air = air;
    g.after = None;
    if round.with_sensor && round.contest.is_some() {
        g.foresee_game(round);
    } else if round.with_sensor {
        g.foresee(round);
    }
    if let Some(l) = &mut g.live {
        (l.said, l.helped) = (said, helped);
        l.brief = rival::his(round);
    }
    if rival::his(round) {
        // Nobody wants to know how he pulled.
        g.last = None;
    }
    if round.plan.mode != Mode::Lesson && !helped {
        // The ball's speed is certain at once.
        let at = desk.scene(g, round, measured.is_some());
        // As it was measured, before the lie took its share.
        let speed = measured.map_or(launch.speed, |r| r.launch.speed);
        let gain = desk.add(round, &Fact::Struck { club: g.club, speed, at });
        desk.cheer(g, round, &gain.feats, moments);
    }
    if said == Contact::Perfect
        && !desk.profile.settings.calm
        && g.club != Club::Putter
        && measured.is_none()
        && let Some(l) = &mut g.live
    {
        l.freeze = 0.075;
    }
}

/// A word for a measured shot: how straight it left, and how well it was hit.
fn real_contact(r: &Reading) -> Contact {
    let off = r.launch.direction.abs() + r.launch.axis.abs() * 0.15;
    let seen = |i: usize, v: f64| (!r.guessed[i]).then_some(v);
    let smash = r.club_speed.and_then(|v| seen(3, v)).filter(|v| *v > 1.0).map(|v| r.launch.speed / v);
    // What to expect from the club follows from how the ball flew, not from how fast.
    let n = Numbers { speed: r.launch.speed, angle: seen(0, r.launch.angle), spin: seen(1, r.launch.spin), club_speed: None };
    let short = smash.map_or(0.0, |s| (1.44 - n.likely(&Clues::default()).loft * 0.006 - s).max(0.0) * 10.0);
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
    let g = &mut *g;
    if let Some(a) = g.ahead.as_mut().and_then(|t| block_on(poll_once(t))) {
        g.ahead = None;
        if let Some(l) = &mut g.live {
            (l.end, l.end_time, l.land, l.land_time, l.busy) = (a.end, a.end_time, a.land, a.land_time, a.busy);
        }
    }
    let Some(l) = &mut g.live else { return };
    let mut dt = time.delta_secs().min(0.1);
    if l.freeze > 0.0 {
        let used = l.freeze.min(dt);
        l.freeze -= used;
        dt -= used;
    }
    l.spare += (dt * l.pace()) as f64;
    // Of a rival's long shot the strike is seen, and where it comes down.
    let soon = l.land_time - 1.7;
    if l.brief && l.sim.time > 1.3 && l.sim.time < soon {
        l.spare = l.spare.max(soon - l.sim.time);
    }
    // At the step of its time, whatever the length of the frame.
    let until = l.sim.time + l.spare;
    let mut pushes = g.pushes.drain(..).map(|p| (until - p.ago, p.way)).peekable();
    let was = l.twist;
    while l.spare >= STEP && !l.sim.ball.phase.done() {
        l.spare -= STEP;
        while let Some((_, way)) = pushes.next_if(|p| p.0 <= l.sim.time + STEP) {
            l.twist += l.sim.turn(way);
        }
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
    // Between two steps.
    pushes.for_each(|p| l.twist += l.sim.turn(p.1));
    // The camera wants to know where it goes now. One flight at a time, beside the game.
    g.stale |= l.twist != was;
    if g.stale && g.ahead.is_none() {
        g.stale = false;
        let sim = l.sim.clone();
        g.ahead = Some(AsyncComputeTaskPool::get().spawn(async move { Ahead::of(sim, &map) }));
    }
}

/// The ball has stopped: rules, progress and feelings.
fn settle(g: &mut Game, round: &mut Round, desk: &mut Desk, moments: &mut MessageWriter<Moment>) {
    let turn = round.turn;
    let Some(l) = g.live.clone() else { return };
    let map = g.map.clone();
    let before = g.plays[turn].to_pin();
    let stroke = g.plays[turn].strokes + 1;
    let practice = round.plan.mode != Mode::Stroke;
    let rule = round.rule_of(turn);
    let outcome = g.plays[turn].apply(&l.sim, l.club, &l.launch, l.heading, &*map, rule);
    if round.plan.mode == Mode::Lesson && l.from != Surface::Green {
        // A lucky one from the fairway does not end the lesson.
        g.plays[turn].finished = None;
    }
    let play = &g.plays[turn];
    let left = if outcome == Outcome::Holed { 0.0 } else { play.to_pin() };
    let par = play.facts.par;
    let mut feats = Vec::new();
    let mut booked = None;
    // Down on the sea a ball flies further, and one with help is not what somebody hits.
    let sea = g.bout.goal.is_some();
    let own = !l.helped && !sea;
    g.tip = None;
    if let Some(shot) = play.shots.last().copied()
        && round.plan.mode != Mode::Lesson
    {
        let pin = shot.end == Surface::Green && before < 230.0;
        let at = desk.scene(g, round, l.measured.is_some());
        let guess = g.guess.filter(|_| l.measured.is_some());
        let sure = guess.is_none_or(|q| q.told || q.clear);
        let marks = desk.profile.progress.bests.book(true).carry.get(&l.club).copied();
        let mark = (at.counts && !matches!(outcome, Outcome::Water | Outcome::OutOfBounds)).then_some((shot.carry, at.hole + 1));
        let all = if l.measured.is_some() { last_shot(&l, shot.offline).all } else { default() };
        let fact = Fact::Shot { shot, sure, contact: l.said, range: practice, par, stroke, pin, before, at, all };
        if own {
            feats = desk.add(round, &fact).feats;
        }
        if let Some(q) = g.guess.as_mut().filter(|_| own && guess.is_some() && l.club != Club::Putter) {
            q.filed = Some(Filed {
                club: sure.then_some(l.club),
                shot: ClubShot::of(&shot, l.contact, true, &all, crate::app::today()),
                before: marks,
                mark,
            });
        }
        // With the clock of the boats nobody has time to read.
        if let Some(q) = guess.filter(|_| !sea && l.club != Club::Putter && desk.profile.settings.tips)
            && tips::full(q.speed, q.share, q.pace.unwrap_or(USUAL_PACE))
        {
            // On the green or close enough to it for what was left.
            let well = shot.end == Surface::Green || outcome == Outcome::Holed || shot.left < before * 0.12;
            let club = (q.told || q.clear).then_some(l.club);
            let (left_handed, teed) = (desk.profile.settings.left_handed, shot.from == Surface::Tee);
            let coach = round.log.coaches.entry(round.players[turn].who).or_default();
            g.tip = coach.look(&Swing { all: &all, club, left_handed, teed, well }).map(Arc::new);
        }
        if l.measured.is_some() && own && !desk.profile.guest {
            let known = match guess {
                Some(q) if q.told => Known::Told,
                Some(q) if q.clear || l.club == Club::Putter => Known::Clear,
                _ => Known::Guess,
            };
            let flag = map.pin - DVec2::new(l.before.x, l.before.z);
            let (along, right) = (DVec2::new(l.heading.sin(), -l.heading.cos()), DVec2::new(l.heading.cos(), l.heading.sin()));
            let wind = g.air.wind;
            booked = Some(round.log.add(
                round.players[turn].who,
                RealShot {
                    at: crate::app::now(),
                    round: round.plan.seed,
                    course: desk.book.course(round.plan.course).id.clone(),
                    hole: round.hole as u32 + 1,
                    par,
                    stroke: g.plays[turn].shots.len() as u32,
                    practice,
                    club: l.club,
                    known,
                    left_handed: desk.profile.settings.left_handed,
                    from: shot.from,
                    end: shot.end,
                    outcome: shot.outcome,
                    pin: cents(before),
                    left: cents(shot.left),
                    rise: cents(map.height(map.pin.x, map.pin.y) - l.before.y),
                    aim: cents(-flag.dot(right).atan2(flag.dot(along)).to_degrees()),
                    wind: [cents(wind.dot(along)), cents(wind.dot(right))],
                    air: cents(g.air.density),
                    lie_keeps: cents(g.lies.keeps(shot.from).0),
                    monitor: crate::ui::kind_name(desk.profile.settings.sensor).into(),
                    again: false,
                    out: false,
                    all,
                },
            ));
        }
        let seconds = (g.clock + 14.0).min(60.0) as u32;
        desk.add(round, &Fact::Active { seconds });
    }
    let shot = last_shot(&l, g.plays[turn].shots.last().map_or(0.0, |s| s.offline));
    let off = round.plan.mode == Mode::Range && l.from != Surface::Tee;
    if !sea {
        round.shots.push(Struck {
            shot,
            hole: round.hole,
            path: trail(&l),
            out: l.helped,
            at: booked,
            gone: None,
            aimed: None,
            off,
        });
    }
    round.near = None;
    let free = round.plan.course == RANGE_AT && round.contest.is_none();
    if let Some(s) = round.shots.last_mut().filter(|_| free && !sea) {
        // One that never left the ground came down where it stopped.
        let (land, end) = (s.land().map_or(l.sim.ball.pos.xz(), |p| p.as_dvec3().xz()), l.sim.ball.pos.xz());
        s.aimed = g.target.holds(land, end).map(|good| (g.target, good));
        if let Target::Ring(r) = g.target {
            round.near = Some(r.off(land, end) as f32);
        }
    }
    let lies = l.club != Club::Putter && !matches!(outcome, Outcome::Water | Outcome::OutOfBounds);
    // Another flag was chosen just before the hit: how far it lies from the old one says nothing.
    if matches!(g.target, Target::Flag(_) | Target::Place(_)) && free && lies && g.turning.is_none() && !l.helped {
        round.near = Some(left as f32);
    }
    if let Target::Flag(flag) = g.target
        && round.near.is_some()
        && !off
    {
        let all = &mut desk.profile.flags[l.measured.is_some() as usize];
        all.resize(all.len().max(flag + 1), None);
        all[flag] = Some(all[flag].map_or(left as f32, |v| v.min(left as f32)));
    }
    let shot = g.plays[turn].shots.last().copied().filter(|_| stroke == 1);
    if let Some(toast) = shot.and_then(|s| round.teed(par, &s, desk.profile.settings.units)) {
        desk.toasts.write(toast);
    }
    if g.plays[turn].finished.is_some() && !round.loose() {
        feats.extend(finish(g, round, desk));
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
    let feeling = if round.contest.is_some() { g.judge(round, &l, outcome) } else { feeling };
    g.feeling = feeling;
    g.whose = turn;
    g.way = draw(desk.book.golfer(&round.players[turn].golfer).style, feeling, round);
    g.motion = Motion::Feel(feeling, 0.0);
    g.tape = Some(Tape { live: l });
    // Where boats are played the sea is where a ball belongs.
    let sea = round.contest.as_ref().is_some_and(|c| c.sport == Sport::Boats);
    let outcome = if sea { Outcome::InPlay } else { outcome };
    moments.write(Moment::Rest { outcome, left: left as f32, feeling });
    if g.plays[turn].freed {
        moments.write(Moment::Freed);
    }
    g.go(Stage::Rest);
    g.cheer = None;
    desk.cheer(g, round, &feats, moments);
}

/// The hole is over for whoever plays: score, and after the last hole the round, go into their book at once.
/// Returns the marks that were set.
fn finish(g: &mut Game, round: &mut Round, desk: &mut Desk) -> Vec<Feat> {
    let turn = round.turn;
    if g.booked[turn].is_some() {
        return Vec::new();
    }
    let result = g.plays[turn].result(round.rule_of(turn).putting);
    let picked = g.plays[turn].finished == Some(Outcome::PickedUp);
    let (course, golfer) = (desk.book.course(round.plan.course), round.players[turn].golfer.clone());
    let (whole, count) = (round.plan.holes, course.holes.len());
    let key = rule_key(round.rule_of(turn));
    // A hole of a play-off belongs to the match and to no card.
    let extra = round.plan.duel && round.players[turn].card.holes.len() >= whole;
    if extra {
        round.players[turn].extra.push(result);
    } else {
        round.players[turn].card.holes.push(result);
        round.players[turn].rules.push(key);
    }
    let mut gain = Gain::default();
    if round.plan.mode == Mode::Stroke && desk.profile.id == round.players[turn].who {
        let mut at = desk.scene(g, round, round.real());
        at.counts &= !picked;
        gain = desk.add(round, &Fact::Hole { result, at: at.clone() });
        if extra {
            let feats = gain.feats.clone();
            g.booked[turn] = Some(gain);
            return feats;
        }
        at.counts = round.players[turn].whole && !desk.profile.guest;
        // Strokes by hole of the course, so nines and rounds may start anywhere.
        let me = &round.players[turn];
        let (card, rules) = (me.card.clone(), me.rules.clone());
        let mut by_hole = vec![None; count];
        for (i, (h, rule)) in card.holes.iter().zip(&rules).enumerate() {
            by_hole[round.plan.at(i, count)] = Some((h.score, rule));
        }
        let total = |part: &[Option<(u32, &String)>]| -> Option<Vec<u32>> {
            let rule = part.first()?.as_ref()?.1;
            part.iter().map(|x| x.filter(|x| x.1 == rule).map(|x| x.0)).collect()
        };
        for back in [false, true] {
            let nine = if back { 9..18 } else { 0..9 };
            if count == 18
                && nine.contains(&round.hole)
                && let Some(s) = total(&by_hole[nine])
            {
                gain.merge(desk.add(round, &Fact::Nine { back, score: s.iter().sum(), at: at.clone() }));
            }
        }
        if card.holes.len() >= whole {
            let (id, sensor, help) = (at.course.clone(), at.sensor, at.help);
            let over = Fact::Round {
                card: card.clone(),
                golfer: golfer.clone(),
                wind: g.air.wind.length(),
                holes_on_course: count as u32,
                by_hole: total(&by_hole),
                at,
            };
            gain.merge(desk.add(round, &over));
            let past = Past { day: crate::app::today(), course: id, golfer, card, sensor, help };
            desk.profile.history.insert(0, past);
            desk.profile.history.truncate(ROUNDS_KEPT);
        }
    }
    let feats = gain.feats.clone();
    g.booked[turn] = Some(gain);
    feats
}

/// The rival plays what is only told, until it is somebody else's turn or one of his shots is worth a look. False while he
/// thinks.
fn rivals_turn(g: &mut Game, round: &mut Round, desk: &mut Desk) -> bool {
    loop {
        match g.ask(round) {
            Asked::No | Asked::Plays => return true,
            Asked::Waits => return false,
            Asked::Told(words, over) => {
                desk.toasts.write(Toast { kind: ToastKind::Note, title: words, text: String::new() });
                if over {
                    let he = rival::seat(round).unwrap_or_default();
                    let turn = std::mem::replace(&mut round.turn, he);
                    finish(g, round, desk);
                    round.turn = turn;
                }
                if g.plays.iter().all(|p| p.finished.is_some()) {
                    // The card comes in the next frame.
                    return false;
                }
            }
        }
    }
}

/// The match is settled: into the book of whoever plays against the computer, and only once.
fn settle_match(round: &mut Round, desk: &mut Desk) {
    let Some(duel) = Duel::of(round).filter(|d| d.over && round.ended.is_none()) else { return };
    let (me, other) = (round.players[0].who, &round.players[1]);
    round.ended = Some(Ended { duel, holes: round.plan.holes, name: other.name.clone(), golfer: other.golfer.clone() });
    let golfer = other.golfer.clone();
    if other.bot.is_none() || desk.profile.id != me || desk.profile.guest {
        return;
    }
    desk.profile.duels.entry(golfer).or_default().add(duel.up);
    let turn = std::mem::replace(&mut round.turn, 0);
    desk.add(round, &Fact::Match { up: duel.up, holes: round.plan.holes as u32 });
    round.turn = turn;
}

/// From the cards to the board of the cup, and what there is to say about it.
fn settle_cup(g: &mut Game, round: &mut Round, desk: &mut Desk, moments: &mut MessageWriter<Moment>) {
    for n in cup::note_round(desk.profile, round) {
        let x = match n {
            cup::News::Through(place) => {
                let title = format!("Through to the last day, {place}");
                desk.toasts.write(Toast { kind: ToastKind::Challenge, title, text: "The lower half goes home.".into() });
                continue;
            }
            cup::News::Over(x) => x,
        };
        if !x.won {
            let (title, text) = if x.out {
                ("You go home after two days", "You may play the last day for your card.")
            } else {
                ("The cup is over", "The board has the rest.")
            };
            let title = format!("{title}: {}", x.place);
            desk.toasts.write(Toast { kind: ToastKind::Challenge, title, text: text.into() });
            continue;
        }
        // One day is not enough for a medal.
        if !x.late {
            desk.add(round, &Fact::TourWin);
        }
        g.cheer = Some(Size::Biggest);
        (g.feeling, g.way) = (Feeling::Record, 0);
        g.motion = Motion::Feel(Feeling::Record, 0.0);
        moments.write(Moment::Cheer(Size::Biggest));
        desk.cheers.write(Cheer { who: None, lines: vec![cup::banner(x.to_par)], late: true });
    }
}

fn hole_over(g: &mut Game, round: &mut Round, desk: &mut Desk, moments: &mut MessageWriter<Moment>) {
    if let Some(i) = rival::seat(round) {
        // The card is about whoever plays, and so is the picture.
        round.turn = 1 - i;
        g.whose = round.turn;
        let (me, he) = (g.plays[1 - i].score(), g.plays[i].score());
        let f = match he.cmp(&me) {
            std::cmp::Ordering::Greater => Feeling::Pleased,
            std::cmp::Ordering::Equal => Feeling::Calm,
            std::cmp::Ordering::Less => Feeling::Cross,
        };
        if !matches!(g.feeling, Feeling::Record) {
            (g.feeling, g.way) = (f, 0);
            g.motion = Motion::Feel(f, 0.0);
        }
    }
    settle_match(round, desk);
    settle_cup(g, round, desk, moments);
    let p = g.play(round.turn);
    let given = match p.finished {
        Some(Outcome::Conceded(n)) => Some(n),
        _ => None,
    };
    let (score, par) = (p.score(), p.facts.par);
    let name = if p.finished == Some(Outcome::PickedUp) { "Picked up" } else { score_name(score, par) };
    let gain = g.booked[round.turn].clone().unwrap_or_default();
    g.over = Some(HoleEnd { score, par, name, given, gain });
    // The lesson ends with one putt from nowhere: polite applause will do.
    let to_par = if round.plan.mode == Mode::Lesson { 0 } else { score as i32 - par as i32 };
    moments.write(Moment::HoleOver { to_par });
    g.go(Stage::HoleOver);
}

fn next_hole(commands: &mut Commands, round: &mut Round, profile: &mut Profile, book: &Book, next: &mut NextState<Screen>) {
    round.players.iter_mut().for_each(|p| (p.news, p.facts) = (false, vec![]));
    // Decided, and the round goes on: the rival is not needed for that.
    if round.ended.is_some() && round.players[0].card.holes.len() < round.plan.holes {
        round.players.retain(|p| p.bot.is_none());
        round.plan.duel = false;
    }
    let course = book.course(round.plan.course);
    if !round.done() {
        round.hole = round.plan.at(round.ahead(), course.holes.len());
        round.turn = 0;
        commands.remove_resource::<Game>();
        commands.insert_resource(order(&round.plan, round.hole));
        return;
    }
    match round.plan.mode {
        Mode::Practice | Mode::Range => {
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
        let wait = if reading.is_some() { 0.05 } else { delay(style, self.club) };
        self.pending = Some((strike, reading));
        self.motion = Motion::Down(wait, strike.power as f32);
        self.go(Stage::Swing);
    }
}

/// The way through the air in so few points that many of them can be drawn at once.
fn trail(l: &Live) -> Vec<Vec3> {
    const POINTS: usize = 20;
    let air = l.times.partition_point(|t| *t < l.land_time as f32);
    if l.club == Club::Putter || air < 2 || l.sim.carry() < 2.0 {
        return vec![];
    }
    let some = (0..POINTS - 1).map(|i| l.path[i * (air - 1) / (POINTS - 1)]);
    some.chain([l.land.as_vec3()]).collect()
}

fn last_shot(l: &Live, offline: f64) -> LastShot {
    // As measured, before the lie took its share.
    let seen = l.measured.map_or(l.launch, |m| m.launch);
    let mut all = l.measured.map_or(default(), |m| m.all);
    for (v, x) in
        [(Value::Carry, l.sim.carry()), (Value::Total, l.sim.total()), (Value::Offline, offline), (Value::Apex, l.sim.apex)]
    {
        all.set(v, x);
    }
    // None if it never left the ground.
    all.set(Value::Landing, (l.sim.descent > 0.0).then_some(l.sim.descent));
    LastShot {
        club: l.club,
        carry: l.sim.carry(),
        total: l.sim.total(),
        offline,
        ball_speed: seen.speed,
        launch: l.launch.angle,
        spin: seen.spin,
        club_speed: l.measured.and_then(|m| m.club_speed),
        measured: l.measured.map(|m| m.guessed),
        all,
    }
}

/// Fills in what the screens show.
pub fn report(
    game: Option<Res<Game>>,
    round: Option<Res<Round>>,
    mut hud: ResMut<Hud>,
    (book, profile): (Res<Book>, Res<Profile>),
    (eye, front): (Query<(&Camera, &GlobalTransform), With<Eye>>, Query<&Camera, With<Front>>),
    (lesson, pads): (Res<lesson::Lesson>, Res<crate::pad::Pads>),
    mut moments: MessageReader<Moment>,
    mut talk: Local<(u32, f32)>,
    time: Res<Time>,
) {
    let (Some(g), Some(round)) = (game, round) else { return };
    let play = g.play(round.turn);
    let h = &mut *hud;
    let came = !matches!(h.stage, Stage::Aim | Stage::Swing);
    // While the rival stands at his ball there is nothing to pull and nothing to choose, only to skip.
    h.watches = rival::his(&round) && matches!(g.stage, Stage::Aim | Stage::Swing);
    (h.stage, h.typed) = (if h.watches { Stage::Flyover } else { g.stage }, pads.typed);
    let goal = g.goal();
    h.length = g.map.length_from(round.players[round.turn].tees as usize);
    h.to_pin = match &g.live {
        Some(l) => l.sim.ball.pos.xz().distance(goal.xz()),
        None => play.to_pin(),
    };
    h.rise = g.rise(play);
    (h.strokes, h.finished) = (play.score(), play.finished.is_some());
    h.to_par = round.players[round.turn].card.to_par();
    // Seen by whoever is named beside it.
    h.tally = round.tally().filter(|_| round.special());
    h.small = round.small(h.par).filter(|_| h.strokes == 0).map(|small| {
        let lead = round.leads(small, round.players[round.turn].card.holes.len());
        let words = if small == Small::Nearest { "Nearest" } else { "Longest" };
        let by = |(i, far): (usize, f64)| {
            format!("{words}: {}, {}", first_name(&round.players[i].name), friends::measure(small, far, profile.settings.units))
        };
        lead.map_or(small.label().into(), by)
    });
    h.duel = Duel::of(&round).map(|d| if round.turn == 1 { Duel { up: -d.up, ..d } } else { d });
    h.cup = cup::stand(&profile, &round, h.cup.take());
    h.lie_keeps = if round.real() { round.lies(Some(&*profile), g.lies).keeps(play.lie).0 } else { play.lie.feel().speed };
    h.wind = g.air.wind.length();
    h.wind_turn = g.air.wind.x.atan2(-g.air.wind.y) - g.heading;
    h.lie = play.lie;
    h.club = Some(g.club);
    h.alone = round.alone(&profile.settings);
    h.advice = round.real() && g.chosen.is_none() && !h.alone;
    h.guess = g.guess.filter(|q| q.turn == round.turn && q.club != Club::Putter).map(|q| (q.club, q.told));
    if let Some(r) = g.reach {
        (h.carry, h.total) = (r.carry, r.total);
    } else if g.stage == Stage::Aim && g.club != Club::Putter {
        // Until the flight is worked out, what the club usually does from here: never the number of another club.
        let bag = g.bag(round.turn);
        h.carry = bag.carry(g.club, g.guide(round.turn)) * bag.keeps(play.lie);
        h.total = h.carry;
    }
    h.guide = guide(&g, play, round.turn);
    (h.pull, h.power) = match g.motion {
        Motion::Back(p) => (p as f64, g.gesture.power().max(p as f64)),
        Motion::Flick(k, p) => ((p * (1.0 - k)) as f64, p as f64),
        Motion::Down(_, p) => (0.0, p as f64),
        Motion::Through(t, p) if t < 1.5 => (0.0, p as f64),
        _ => (0.0, 0.0),
    };
    if let Some((at, _)) = g.bar {
        h.pull = at as f64;
    }
    h.bar = g.bar.map(|b| b.1);
    h.taps = if g.bar.is_none() { (g.load * 3.0).round() as u8 } else { 0 };
    let whole = g.can_boost() && h.power >= FULL;
    h.nudge = g.nudge;
    h.heat = g.gesture.heat().max(g.load) * whole as u8 as f64;
    h.slant = if g.stage == Stage::Swing { g.gesture.slant() } else { 0.0 };
    h.way_up = g.last.filter(|_| g.stage == Stage::Flight && g.clock < 0.75).map(|s| (s.line, s.boosted() > 0.0));
    h.twist = g
        .live
        .as_ref()
        .filter(|l| l.measured.is_none() && l.club != Club::Putter && l.sim.landed.is_none())
        .map(|l| (l.twist, l.sim.twist));
    (h.shape, h.spin) = (g.intent.shape, g.intent.spin);
    let st = bot::stance(&*g.map, play.ball, g.heading);
    h.slope = (st.up, st.side);
    h.putting = g.club == Club::Putter;
    h.by_club = round.real() && (!h.putting || round.rule().putting == Putting::Real);
    h.above = g.view == 1;
    (h.kind, h.previews) = (g.kind.with(g.club), round.players[round.turn].previews);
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
            h.tip = g.tip.clone().filter(|_| !h.alone);
            if l.sim.ball.phase.done() && matches!(g.stage, Stage::Rest | Stage::HoleOver) {
                h.last = Some(last_shot(l, play.shots.last().map_or(0.0, |s| s.offline)));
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
    let pin = goal.xz();
    h.flag = spot(Vec3::new(pin.x as f32, ground(pin.x, pin.y) + 2.5, pin.y as f32));
    let foot = Vec3::new(pin.x as f32, ground(pin.x, pin.y), pin.y as f32);
    h.pole = spot(foot).zip(spot(foot + Vec3::Y * 2.2)).map(|(a, b)| {
        let wide = (a.y - b.y).abs() * 0.27;
        Rect::from_corners(a.min(b) - Vec2::X * wide, a.max(b) + Vec2::X * wide)
    });
    h.mark = g.reach.filter(|_| g.stage == Stage::Aim && !h.putting && !h.alone).and_then(|r| {
        let p = Vec3::new(r.land.x as f32, ground(r.land.x, r.land.z) + 0.6, r.land.z as f32);
        Some((spot(p)?, r.carry))
    });
    h.target = g.target;
    h.patches.clear();
    if h.above && round.plan.course == RANGE_AT && round.contest.is_none() {
        for (i, c) in Club::ALL[..CLUBS].iter().enumerate() {
            let l = round.pattern(*c);
            let Some(e) = l.ellipse else { continue };
            // By turns to the right and to the left of it: neighbours lie close behind each other.
            let side = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            let x = e.mid.x + side as f64 * (e.long.x.abs().max(e.wide.x.abs()) + 4.0);
            h.patches.extend(spot(Vec3::new(x as f32, ground(x, e.mid.y), e.mid.y as f32)).map(|p| (*c, p, side, l.carry)));
        }
    }
    // What this player has done here before, and the line to beat.
    let sensor = round.real();
    let course = book.course(round.plan.course);
    let marks = profile.progress.bests.book(sensor);
    let hole = marks.hole(&course.id, round.hole as u32).filter(|_| round.plan.mode == Mode::Stroke);
    h.again = g.can_undo(&round);
    h.left = match round.contest.as_ref().filter(|c| c.sport == Sport::Boats) {
        Some(c) => c.sheets.get(round.turn).map(|s| s.left as f32),
        None => g.times(&round).then(|| (round.plan.house.clock as f32 - g.taken).max(0.0)),
    };
    h.helped = g.live.as_ref().is_some_and(|l| l.helped);
    h.count = g.counts(&round).then_some(g.count);
    h.teeing = g.teeing(&round).then(|| g.aside(round.turn) as f32);
    h.lets = g.lets(&round);
    h.puts = g.puts(&round);
    h.feast = g.stage == Stage::Rest && g.cheer.is_some_and(|s| s > Size::Short);
    h.drop = g.play(round.turn).drop.map(|d| d.past);
    h.here = Here {
        score: hole.and_then(|x| x.score.get(&rule_key(round.rule_of(round.turn))).copied()),
        drive: hole.and_then(|x| x.drive).filter(|_| play.facts.par > 3),
    };
    let first = play.strokes == 0 || (play.strokes == 1 && g.stage == Stage::Rest && g.live.is_some());
    h.best_line = h.here.drive.filter(|_| first).and_then(|d| {
        // As it was before this shot, so that beating it can be seen. The first drive has nothing to beat.
        let d = if play.strokes == 0 { g.line.unwrap_or(d) } else { g.line? };
        let tee = play.facts.tee;
        let p = g.map.land.axis().at(g.map.land.axis().near(tee.xz()).along + d);
        let run = g.live.as_ref().filter(|l| l.sim.time > 1.0).map(|l| l.sim.total());
        Some((spot(Vec3::new(p.x as f32, ground(p.x, p.y) + 1.4, p.y as f32))?, d, run))
    });
    h.lesson = lesson.card();
    h.settled = g.stage == Stage::Aim && g.clock > 2.2;
    h.fresh = g.stage == Stage::Aim && g.clock < FRESH && (h.fresh || came);

    // A line now and then, never the same twice in a row.
    let golfer = book.golfer(&round.players[round.turn].golfer);
    talk.1 -= time.delta_secs();
    if g.stage == Stage::Swing {
        talk.1 = 0.0;
    }
    if round.bare() {
        moments.clear();
        h.speech = None;
        return;
    }
    for m in moments.read() {
        let match_words = matches!(m, Moment::HoleOver { .. }).then(|| rival::words(&round, &book)).flatten();
        // Of the rival's own round only the worst is heard.
        let quiet = rival::his(&round) && !matches!(m, Moment::Rest { feeling: Feeling::Furious, .. });
        let own = || says(m, &g, &round, golfer, talk.0 + 1).filter(|_| !quiet);
        if let Some((who, line)) = match_words.or_else(own) {
            talk.0 += 1;
            h.speech = Some((who.into(), line.into()));
            talk.1 = 3.6;
        }
    }
    if g.stage == Stage::Aim && play.strokes == 0 && g.clock < 6.0 && h.speech.is_none() && talk.1 < -1.0 && !rival::his(&round) {
        let me = &round.players[round.turn];
        let (played, so_far) = (me.card.holes.len(), me.card.total());
        let same = me.whole && me.rules.iter().all(|r| *r == rule_key(round.rule_of(round.turn)));
        let pace = marks
            .pace(&course.id, round.rule_of(round.turn), played)
            .filter(|_| same && !profile.guest && round.plan.whole(course.holes.len()) && played * 3 >= round.plan.holes * 2);
        let line = match pace {
            Some((then, best)) if so_far < then => format!("You are on course-record pace. {best} is the number to beat."),
            _ if round.contest.is_some() => String::new(),
            _ if h.alone => String::new(),
            _ => g.map.hole.tip.clone(),
        };
        h.speech = Some((golfer.caddie_name().into(), line)).filter(|s| !s.1.is_empty());
        talk.1 = 6.0;
    }
    if talk.1 <= 0.0 || (g.cheer.is_some() && g.stage == Stage::Rest) {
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

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{app::Seat, party};
    use bevy::time::TimeUpdateStrategy;
    use fairwhirl_core::{
        Launch,
        bests::What,
        house::{Again, House},
        round::{HoleResult, Limit, PuttRule},
        tips::{Cause, Fault},
        units::Units,
    };

    const FRAME: f32 = 1.0 / 60.0;

    /// The first hole, ready on the tee, with the systems that run a round.
    pub fn app(sensor: bool, old_drive: Option<f64>) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(FRAME)))
            .init_state::<Screen>()
            .init_resource::<Hud>()
            .init_resource::<Roster>()
            .init_resource::<Monitor>()
            .add_message::<Act>()
            .add_message::<Moment>()
            .add_message::<Toast>()
            .add_message::<Cheer>()
            .add_systems(Update, (crate::sensor::deliver, acts, advance, fly).chain());
        let book = Book {
            courses: fairwhirl_content::courses(),
            golfers: fairwhirl_content::golfers(),
            awards: fairwhirl_content::awards::achievements(),
        };
        let mut me = Profile { id: 5, name: "Eric".into(), ..default() };
        let id = book.courses[0].id.clone();
        if let Some(d) = old_drive {
            let b = me.progress.bests.book_mut(sensor);
            b.drive = Some(d);
            b.courses.entry(id).or_default().holes.entry(0).or_default().drive = Some(d);
        }
        let seat = Seat { who: 5, golfer: "juno".into() };
        let plan = Plan { course: 0, first: 0, holes: 18, players: vec![seat], mode: Mode::Stroke, seed: 7, ..default() };
        let player = Player {
            who: 5,
            name: "Eric".into(),
            colour: 0,
            golfer: "juno".into(),
            card: Card::default(),
            number: 1,
            gain: Gain::default(),
            level: (1, 0, 250),
            whole: true,
            rules: vec![],
            tees: Tees::Back,
            felt: default(),
            view: default(),
            real: true,
            rule: me.settings.rule_with(false),
            previews: PREVIEWS,
            help: None,
            news: false,
            facts: vec![],
            bot: None,
            extra: vec![],
            team: None,
            tries: vec![],
        };
        app.insert_resource(Round {
            id: 1,
            players: vec![player],
            turn: 0,
            hole: 0,
            with_sensor: sensor,
            shots: vec![],
            near: None,
            ended: None,
            agreed: false,
            log: default(),
            fitting: None,
            contest: None,
            put: default(),
            plan,
        });
        let map = Arc::new(HoleMap::new(&book.courses[0].holes[0], 3, 0));
        let bag = Bag::new(book.golfers[0].skill(1));
        let mut g = Game::new(map, vec![bag], &[Tees::Back], Air::default(), Rng::new(3));
        g.go(Stage::Aim);
        app.insert_resource(g).insert_resource(book).insert_resource(me);
        app.update();
        app
    }

    fn shot(speed: f64) -> (Strike, Option<Reading>) {
        let launch = Launch { speed, angle: 12.0, direction: 0.0, spin: 2600.0, axis: 0.0 };
        (Strike { power: 0.9, ..default() }, Some(Reading { launch, club_speed: None, guessed: [false; 5], all: default() }))
    }

    fn hit(app: &mut App, speed: f64) {
        let (s, r) = shot(speed);
        app.world_mut().resource_mut::<Game>().commit(s, r, SwingStyle::Smooth);
    }

    /// A shot from the launch monitor.
    pub fn real(app: &mut App, measured: fairwhirl_sensors::Measurements) {
        let ball_speed = measured.ball_speed.unwrap();
        let putt = fairwhirl_core::likely::is_putt(ball_speed, measured.angle);
        let shot = fairwhirl_sensors::Shot { id: 9, source: "t", device: "t".into(), putt, ball_speed, measured };
        app.world_mut().resource_mut::<Monitor>().waiting.push_back(shot);
    }

    pub fn numbers(mph: f64, angle: f64, spin: f64, club: f64) -> fairwhirl_sensors::Measurements {
        fairwhirl_sensors::Measurements {
            ball_speed: Some(mph * MPH),
            angle: Some(angle),
            direction: Some(1.0),
            spin: Some(spin),
            axis: Some(2.0),
            club_speed: Some(club * MPH),
            ..default()
        }
    }

    fn news(app: &mut App) -> Vec<Cheer> {
        app.world_mut().resource_mut::<Messages<Cheer>>().drain().collect()
    }

    pub fn stage(app: &App) -> Stage {
        app.world().resource::<Game>().stage
    }

    /// Runs until the ball is at rest. Returns what was celebrated before, and in that very frame.
    pub fn to_rest(app: &mut App) -> (Vec<Cheer>, Vec<Cheer>) {
        let mut before = Vec::new();
        for _ in 0..4000 {
            let was_down = app.world().resource::<Game>().live.as_ref().is_some_and(|l| l.sim.ball.phase.done());
            app.update();
            let c = news(app);
            if stage(app) == Stage::Rest {
                assert!(was_down);
                return (before, c);
            }
            before.extend(c);
        }
        panic!("the ball never stopped");
    }

    #[test]
    fn a_record_is_celebrated_in_the_frame_the_ball_stops() {
        let mut a = app(true, Some(120.0));
        hit(&mut a, 66.0);
        let (early, now) = to_rest(&mut a);
        assert!(early.is_empty(), "nothing is certain while the ball rolls: {early:?}");
        assert_eq!(now.len(), 1, "one celebration for all of it");
        assert!(now[0].lines.iter().any(|l| l.title == "Longest drive on hole 1" && l.old.starts_with("was 131")), "{now:?}");
        let g = a.world().resource::<Game>();
        assert!(g.cheer == Some(Size::Big) && matches!(g.motion, Motion::Feel(Feeling::Record, _)));
        // It gets its time, and the numbers of a real shot theirs, then the game goes on by itself.
        let mut t = 0.0;
        while stage(&a) == Stage::Rest {
            a.update();
            t += FRAME;
        }
        assert!((t - party::length(Size::Big).max(4.5)).abs() < 0.1, "{t}");
    }

    #[test]
    fn a_first_mark_is_kept_without_a_celebration() {
        let mut a = app(true, None);
        hit(&mut a, 66.0);
        let (early, now) = to_rest(&mut a);
        assert!(early.is_empty() && now.is_empty());
        let me = a.world().resource::<Profile>();
        assert!(me.progress.bests.sensor.drive.is_some());
        assert!(a.world().resource::<Game>().cheer.is_none());
    }

    #[test]
    fn a_real_shot_in_a_celebration_flies_at_once() {
        let mut a = app(true, Some(120.0));
        hit(&mut a, 66.0);
        let (_, now) = to_rest(&mut a);
        assert_eq!(now.len(), 1);
        for _ in 0..20 {
            a.update();
        }
        real(&mut a, fairwhirl_sensors::Measurements { ball_speed: Some(41.0), ..default() });
        let mut frames = 0;
        while stage(&a) != Stage::Flight {
            a.update();
            frames += 1;
            assert!(frames < 40, "{:?}", stage(&a));
        }
        assert!(frames as f32 * FRAME < 0.3, "{frames} frames");
        let g = a.world().resource::<Game>();
        assert_eq!((g.live.as_ref().unwrap().launch.speed, g.plays[0].strokes), (41.0, 1));
    }

    /// Whoever hits the next ball early loses neither: the one in the air ends where it would have ended, and is written
    /// down, and the new one is on its way. Three in a row are three strokes.
    #[test]
    fn no_real_ball_is_thrown_away() {
        let drive = || numbers(150.0, 12.0, 2600.0, 105.0);
        let mut watched = app(true, None);
        real(&mut watched, drive());
        (0..5).for_each(|_| watched.update());
        to_rest(&mut watched);
        let mut a = app(true, None);
        real(&mut a, drive());
        (0..60).for_each(|_| a.update());
        assert_eq!(stage(&a), Stage::Flight);
        assert!(matches!(a.world().resource::<Game>().after, Some(Some((0, ..)))), "somebody plays on");
        real(&mut a, numbers(110.0, 18.0, 6000.0, 80.0));
        let mut frames = 0;
        while a.world().resource::<Game>().live.as_ref().is_none_or(|l| (l.launch.speed - 110.0 * MPH).abs() > 14.0) {
            a.update();
            frames += 1;
            assert!(frames < 6, "{:?}", stage(&a));
        }
        let first = |a: &App| {
            let (g, r) = (a.world().resource::<Game>(), a.world().resource::<Round>());
            (g.plays[0].shots[0], r.shots[0].shot.total, a.world().resource::<Profile>().progress.bests.sensor.drive)
        };
        assert_eq!(format!("{:?}", first(&a)), format!("{:?}", first(&watched)), "the same end, the same marks");
        // Two at once while that one flies.
        real(&mut a, numbers(60.0, 30.0, 6000.0, 50.0));
        real(&mut a, numbers(50.0, 30.0, 6000.0, 45.0));
        (0..30).for_each(|_| a.update());
        let g = a.world().resource::<Game>();
        assert_eq!(g.plays[0].shots.len() + g.live.is_some() as usize, 4);
        assert!(a.world().resource::<Monitor>().waiting.is_empty());
    }

    /// Medals and XP go by the word that is said, and what was won before stays.
    #[test]
    fn medals_follow_the_word() {
        use fairwhirl_core::progress::Metric::PureStrikes;
        let pure = |line: f64, tempo: f64| {
            let mut a = app(false, None);
            a.world_mut().resource_mut::<Profile>().progress.counts.insert(PureStrikes, 3.0);
            let strike = Strike { power: 0.9, line, tempo, ..default() };
            assert_eq!(fairwhirl_core::swing::grade(&strike), Contact::Perfect, "the ball knows no difference");
            a.world_mut().resource_mut::<Game>().commit(strike, None, SwingStyle::Smooth);
            to_rest(&mut a);
            a.update();
            a.world().resource::<Profile>().progress.counts[&PureStrikes]
        };
        assert_eq!((pure(0.0, 0.0), pure(2.0, 0.2)), (4.0, 3.0));
    }

    #[test]
    fn a_mulligan_takes_its_records_back() {
        let mut a = app(true, Some(120.0));
        hit(&mut a, 90.0);
        to_rest(&mut a);
        let old = |a: &App| a.world().resource::<Profile>().progress.bests.sensor.drive;
        assert!(old(&a).unwrap() > 250.0);
        a.world_mut().write_message(Act::Mulligan);
        a.update();
        assert_eq!((old(&a), stage(&a), a.world().resource::<Game>().plays[0].strokes), (Some(120.0), Stage::Aim, 0));
        // And the second ball counts for nothing.
        hit(&mut a, 66.0);
        let (early, now) = to_rest(&mut a);
        assert!(early.is_empty() && now.is_empty());
        assert_eq!(old(&a), Some(120.0));
    }

    #[test]
    fn a_best_on_the_hole_is_celebrated_when_the_hole_ends() {
        let mut a = app(true, None);
        let id = a.world().resource::<Book>().courses[0].id.clone();
        a.world_mut().resource_mut::<Round>().players[0].rule.putting = Putting::None;
        let rule = rule_key(a.world().resource::<Round>().rule());
        let mut me = a.world_mut().resource_mut::<Profile>();
        me.progress.bests.sensor.courses.entry(id).or_default().holes.entry(0).or_default().score.insert(rule, 9);
        // A short one from beside the green ends the hole under Auto-putt.
        let mut g = a.world_mut().resource_mut::<Game>();
        let pin = g.map.pin;
        g.plays[0].ball = DVec3::new(pin.x, g.map.height(pin.x, pin.y + 6.0), pin.y + 6.0);
        g.plays[0].strokes = 2;
        g.heading = bot::heading(g.plays[0].ball, pin);
        g.club = Club::Lob;
        let r = Reading {
            launch: Launch { speed: 5.0, angle: 40.0, direction: 0.0, spin: 3000.0, axis: 0.0 },
            club_speed: None,
            guessed: [false; 5],
            all: default(),
        };
        g.commit(Strike { power: 0.2, ..default() }, Some(r), SwingStyle::Smooth);
        let (_, now) = to_rest(&mut a);
        assert!(a.world().resource::<Game>().plays[0].finished.is_some(), "{:?}", a.world().resource::<Game>().plays[0]);
        assert!(now.len() == 1 && now[0].lines.iter().any(|l| l.title == "New best on hole 1" && l.old == "was 9"), "{now:?}");
        assert_eq!(What::HoleScore.value(3.0, Units::Yards, false), "3");
    }

    /// Golfer, level, difficulty and seed change nothing about a measured shot, from any lie.
    #[test]
    fn a_measured_shot_depends_on_nothing_but_its_data() {
        let play = |golfer: usize, xp: u64, assist, seed: u64, lie: Surface| {
            let mut a = app(true, None);
            let book = a.world().resource::<Book>().golfers.clone();
            let mut me = a.world_mut().resource_mut::<Profile>();
            (me.progress.xp, me.settings.assist) = (xp, assist);
            a.world_mut().resource_mut::<Round>().players[0].golfer = book[golfer].id.clone();
            let mut g = a.world_mut().resource_mut::<Game>();
            g.rng = Rng::new(seed);
            g.bags = vec![Bag::new(book[golfer].skill(1 + xp as u32 / 1000))];
            // The spin and shape controls have no say either.
            g.intent = Intent { shape: (seed % 3) as f64 - 1.0, spin: 1.0 };
            g.plays[0].lie = lie;
            let launch = Launch { speed: 58.3, angle: 14.2, direction: -1.7, spin: 4321.0, axis: 6.5 };
            let r = Reading { launch, club_speed: Some(41.0), guessed: [false; 5], all: default() };
            g.commit(Strike { power: 0.8, ..default() }, Some(r), book[golfer].style);
            to_rest(&mut a);
            let l = a.world().resource::<Game>().tape.clone().unwrap().live;
            (l.launch, l.sim.ball.pos, l.sim.time, l.sim.apex)
        };
        let golfers = fairwhirl_content::golfers().len();
        for lie in [Surface::Tee, Surface::Fairway, Surface::Rough, Surface::Sand] {
            let base = play(0, 0, fairwhirl_core::swing::Assist::Relaxed, 1, lie);
            for i in 1..golfers {
                assert_eq!(play(i, i as u64 * 9000, fairwhirl_core::swing::Assist::Expert, 40 + i as u64, lie), base, "{lie:?}");
            }
            let l = base.0;
            assert_eq!((l.angle, l.direction, l.axis), (14.2, -1.7, 6.5));
            if matches!(lie, Surface::Tee | Surface::Fairway) {
                assert_eq!((l.speed, l.spin), (58.3, 4321.0));
            } else {
                assert!((l.speed / 58.3 - lie.feel().speed).abs() < 1e-12);
            }
        }
    }

    /// The fastest ball is the one that was measured, whatever the rough leaves of it.
    #[test]
    fn a_record_of_speed_is_the_measured_one() {
        let mut a = app(true, None);
        a.world_mut().resource_mut::<Game>().plays[0].lie = Surface::DeepRough;
        real(&mut a, numbers(150.0, 13.0, 2600.0, 105.0));
        to_rest(&mut a);
        let kept = a.world().resource::<Profile>().progress.bests.sensor.ball_speed.unwrap();
        assert!((kept - 150.0 * MPH).abs() < 1e-9, "{}", kept / MPH);
        let flew = a.world().resource::<Game>().tape.clone().unwrap().live.launch.speed;
        assert!(flew < 120.0 * MPH, "{}", flew / MPH);
    }

    /// A real putt slides first, so it needs more speed than one on the screen.
    #[test]
    fn a_real_putt_slides_and_one_on_the_screen_rolls() {
        let spin = |sensor: bool| {
            let mut a = app(sensor, None);
            let mut g = a.world_mut().resource_mut::<Game>();
            g.club = Club::Putter;
            let l = Launch { speed: 2.0, ..default() };
            let r = sensor.then_some(Reading { launch: l, club_speed: None, guessed: [false; 5], all: default() });
            g.launch(l, Contact::Good, &Strike::default(), r, 0);
            let sim = &g.live.as_ref().unwrap().sim;
            sim.ball.spin.length()
        };
        assert!(spin(true) == 0.0 && spin(false) > 90.0, "{} {}", spin(true), spin(false));
    }

    /// A push in the air belongs to its moment and not to the frame it came in.
    #[test]
    fn a_ball_is_turned_the_same_at_every_frame_rate() {
        let play = |frame: f32, way: DVec2| {
            let mut a = app(false, None);
            a.insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(frame)));
            a.world_mut().resource_mut::<Profile>().settings.calm = true;
            let s = Strike { power: 0.9, ..default() };
            a.world_mut().resource_mut::<Game>().commit(s, None, SwingStyle::Smooth);
            for _ in 0..20_000 {
                let mut g = a.world_mut().resource_mut::<Game>();
                if let Some(l) = &g.live {
                    let (from, to) = (l.sim.time + l.spare, l.sim.time + l.spare + frame as f64);
                    for at in [0.7013, 0.9021] {
                        if from < at && at <= to {
                            g.push(Push { ago: to - at, way: way * 0.5 });
                        }
                    }
                }
                a.update();
                if stage(&a) == Stage::Rest {
                    let l = a.world().resource::<Game>().tape.clone().unwrap().live;
                    return (l.sim.ball.pos, l.twist);
                }
            }
            panic!("the ball never stopped");
        };
        let base = play(1.0 / 60.0, DVec2::X);
        assert!((base.1.x - 1.0).abs() < 1e-9 && base.0.distance(play(1.0 / 60.0, DVec2::ZERO).0) > 1.5, "{base:?}");
        for fps in [24.0, 30.0, 90.0, 144.0] {
            assert_eq!(play(1.0 / fps, DVec2::X), base, "{fps}");
        }
    }

    #[test]
    fn nobody_turns_a_measured_ball() {
        let play = |push: bool| {
            let mut a = app(true, None);
            hit(&mut a, 60.0);
            while stage(&a) != Stage::Rest {
                if push {
                    a.world_mut().resource_mut::<Game>().push(Push { ago: 0.0, way: DVec2::new(1.0, 1.0) });
                }
                a.update();
            }
            let l = a.world().resource::<Game>().tape.clone().unwrap().live;
            (l.sim.ball.pos, l.sim.time, l.twist)
        };
        assert_eq!(play(true), play(false));
    }

    /// The player hits what they like. What the game shows, suggests or was told is only shown.
    #[test]
    fn the_club_on_the_screen_changes_nothing() {
        let full = numbers(96.0, 20.0, 5600.0, 74.0);
        let bare = fairwhirl_sensors::Measurements { ball_speed: full.ball_speed, ..default() };
        let half = fairwhirl_sensors::Measurements { spin: None, club_speed: None, ..full };
        for lie in [Surface::Tee, Surface::Fairway, Surface::DeepRough, Surface::Sand] {
            for m in [full, half, bare] {
                let play = |club: Club, chosen: bool| {
                    let mut a = app(true, None);
                    let mut g = a.world_mut().resource_mut::<Game>();
                    g.plays[0].lie = lie;
                    (g.club, g.chosen) = (club, chosen.then_some(club));
                    real(&mut a, m);
                    let (_, news) = to_rest(&mut a);
                    let l = a.world().resource::<Game>().tape.clone().unwrap().live;
                    (l.launch, l.sim.ball.pos, l.sim.time, l.sim.apex, l.contact, news.len())
                };
                let base = play(Club::Driver, false);
                for club in [Club::Driver, Club::Iron7, Club::Lob, Club::Putter] {
                    assert_eq!(play(club, false), base, "{club:?} shown, {lie:?}");
                    assert_eq!(play(club, true), base, "{club:?} chosen, {lie:?}");
                }
            }
        }
    }

    #[test]
    fn the_club_of_a_real_shot_is_a_guess_until_the_player_says() {
        let mut a = app(true, None);
        a.world_mut().resource_mut::<Game>().plays[0].lie = Surface::Fairway;
        real(&mut a, numbers(92.0, 21.0, 6300.0, 71.0));
        to_rest(&mut a);
        let q = a.world().resource::<Game>().guess.unwrap();
        assert!((Club::Iron6..=Club::Iron9).contains(&q.club) && !q.told && !q.clear, "{q:?}");
        let me = a.world().resource::<Profile>();
        assert!(me.progress.trends.is_empty() && me.progress.loose.len() == 1, "neighbours cannot be told apart");
        let pace = me.progress.pace.unwrap();
        assert!((0.68..0.88).contains(&pace), "{pace}");
        // One press puts it right, also when the next shot is already waited for.
        while stage(&a) == Stage::Rest {
            a.update();
        }
        a.world_mut().write_message(Act::HitWith(1));
        a.update();
        let club = q.club.step(1);
        let me = a.world().resource::<Profile>();
        assert_eq!((me.progress.loose.len(), me.progress.trends[&club].len()), (0, 1));
        assert!(me.progress.bests.sensor.carry.contains_key(&club));
        let g = a.world().resource::<Game>();
        assert!(g.guess.unwrap().told && g.chosen.is_none());
        // The book of shots has it as it was hit, and once more with the right club.
        let log = &a.world().resource::<Round>().log.due;
        let [(who, first), (_, second)] = &log[..] else { panic!("{log:?}") };
        assert_eq!((*who, first.club, first.known, first.hole, first.stroke), (me.id, q.club, Known::Guess, 1, 1));
        assert_eq!(*second, RealShot { club, known: Known::Told, ..first.clone() });
        assert_eq!(
            (first.from, first.all.sure(Value::BallSpeed).map(f64::round)),
            (Surface::Fairway, Some((92.0 * MPH).round()))
        );
        assert!(
            first.all.sure(Value::Carry).is_some_and(|c| c > 60.0) && first.pin > first.left && first.left > 0.0,
            "{first:?}"
        );
        assert!(first.all.get(Value::Attack).is_none(), "{first:?}");
        a.world_mut().write_message(Act::Mulligan);
        a.update();
        let log = &a.world().resource::<Round>().log.due;
        assert_eq!((log.len(), log[2].1.at, log[2].1.again), (3, log[0].1.at, true));
    }

    /// One tip after a full real shot that went wrong, none after a good one or a putt, and none when they are not wanted.
    #[test]
    fn a_real_shot_that_goes_wrong_gets_a_tip() {
        let hit = |a: &mut App, m: fairwhirl_sensors::Measurements| {
            while stage(a) != Stage::Aim {
                a.update();
            }
            real(a, m);
            to_rest(a);
            a.world().resource::<Game>().tip.clone()
        };
        let slice = fairwhirl_sensors::Measurements {
            direction: Some(3.0),
            axis: Some(22.0),
            face: Some(4.0),
            path: Some(-1.0),
            ..numbers(140.0, 12.0, 2900.0, 97.0)
        };
        let good = fairwhirl_sensors::Measurements { direction: Some(0.5), axis: Some(1.0), ..slice };
        let mut a = app(true, None);
        let t = hit(&mut a, slice).unwrap();
        assert_eq!((t.fault, t.cause), (Fault::Slice, Cause::Face(5)), "{t:?}");
        assert!(t.cure.is_some());
        // Long enough to be read.
        let mut time = 0.0;
        while stage(&a) == Stage::Rest {
            a.update();
            time += FRAME;
        }
        assert!(time > 6.0, "{time}");
        // Taken back at once: nothing is remembered.
        a.world_mut().write_message(Act::Mulligan);
        a.update();
        assert!(a.world().resource::<Game>().tip.is_none());
        assert_eq!(hit(&mut a, good), None);
        // The next ball is given up: the tip for the one before does not come back.
        let mut a = app(true, None);
        assert!(hit(&mut a, slice).is_some());
        while stage(&a) != Stage::Aim {
            a.update();
        }
        a.world_mut().write_message(Act::PickUp);
        a.update();
        assert_eq!((stage(&a), a.world().resource::<Game>().tip.is_none()), (Stage::Rest, true));
        assert_eq!(hit(&mut app(true, None), numbers(6.0, 2.0, 60.0, 4.0)), None, "a putt");
        let mut a = app(true, None);
        a.world_mut().resource_mut::<Profile>().settings.tips = false;
        assert_eq!(hit(&mut a, slice), None);
    }

    /// The line aimed at and the wind in the book of shots: right of the flag and from the left are positive.
    #[test]
    fn a_shot_is_written_down_beside_the_line_it_was_aimed_at() {
        let mut a = app(true, None);
        let mut g = a.world_mut().resource_mut::<Game>();
        let ball = g.plays[0].ball;
        g.heading = bot::heading(ball, g.map.pin) + 10f64.to_radians();
        let h = g.heading;
        g.air.wind = DVec2::new(h.cos(), h.sin()) * 4.0;
        real(&mut a, numbers(92.0, 21.0, 6300.0, 71.0));
        to_rest(&mut a);
        let s = a.world().resource::<Round>().log.due[0].1.clone();
        assert_eq!((s.aim, s.wind), (10.0, [0.0, 4.0]), "{s:?}");
    }

    #[test]
    fn a_club_chosen_by_hand_counts_if_the_numbers_allow_it() {
        let hit = |chosen| {
            let mut a = app(true, None);
            let mut g = a.world_mut().resource_mut::<Game>();
            g.plays[0].lie = Surface::Fairway;
            g.chosen = Some(chosen);
            real(&mut a, numbers(92.0, 21.0, 6300.0, 71.0));
            to_rest(&mut a);
            a.world().resource::<Game>().guess.unwrap()
        };
        let q = hit(Club::Iron7);
        assert!(q.told && q.club == Club::Iron7);
        assert!(!hit(Club::Driver).told && !hit(Club::Putter).told);
    }

    /// One club again and again, never quite the same: on the range its balls stay together, and another club is still noticed.
    #[test]
    fn balls_of_one_club_stay_together_on_the_range() {
        let mut a = app(true, None);
        a.world_mut().resource_mut::<Round>().plan.mode = Mode::Range;
        let mut r = Rng::new(3);
        let hit = |a: &mut App, m| {
            real(a, m);
            to_rest(a);
            let club = a.world().resource::<Game>().guess.unwrap().club;
            for _ in 0..4000 {
                if stage(a) == Stage::Aim {
                    break;
                }
                a.update();
            }
            assert_eq!(stage(a), Stage::Aim);
            club
        };
        let clubs: Vec<_> = (0..10)
            .map(|_| numbers(116.0 + r.normal() * 3.0, 17.0 + r.normal() * 1.2, 6300.0 + r.normal() * 350.0, 86.0))
            .map(|m| hit(&mut a, m))
            .collect();
        assert!(clubs.iter().all(|c| *c == clubs[0]), "{clubs:?}");
        assert_eq!(hit(&mut a, numbers(160.0, 12.0, 2500.0, 108.0)), Club::Driver);
        // What the player says holds for the balls after it.
        assert!(!matches!(hit(&mut a, numbers(116.0, 17.0, 6300.0, 86.0)), Club::Driver));
        let told = |a: &mut App| {
            real(a, numbers(116.0, 17.0, 6300.0, 86.0));
            to_rest(a);
        };
        told(&mut a);
        let one = a.world().resource::<Game>().guess.unwrap().club.step(1);
        a.world_mut().write_message(Act::HitWith(1));
        a.update();
        for _ in 0..4000 {
            if stage(&a) == Stage::Aim {
                break;
            }
            a.update();
        }
        told(&mut a);
        let q = a.world().resource::<Game>().guess.unwrap();
        assert!(q.told && q.club == one, "{:?} {}", q.club, q.told);
    }

    /// It leaves the averages and is marked in the book of shots, and one more press brings it back.
    #[test]
    fn a_ball_of_the_range_can_be_taken_out() {
        let mut a = app(true, None);
        a.world_mut().resource_mut::<Round>().plan.mode = Mode::Range;
        for speed in [116.0, 100.0] {
            real(&mut a, numbers(speed, 17.0, 6300.0, 86.0));
            to_rest(&mut a);
            for _ in 0..4000 {
                if stage(&a) == Stage::Aim {
                    break;
                }
                a.update();
            }
        }
        let club = a.world().resource::<Round>().shots[1].shot.club;
        let state = |a: &App| {
            let r = a.world().resource::<Round>();
            (r.shots.len(), r.balls().count(), r.struck(club).count(), r.pattern(club).balls)
        };
        let before = state(&a);
        assert_eq!((before.0, before.1), (2, 2));
        a.world_mut().resource_mut::<Hud>().paused = true;
        for out in [true, false] {
            a.world_mut().write_message(Act::Out(1));
            a.update();
            let less = out as usize;
            assert_eq!(state(&a), (2, 2 - less, before.2 - less, before.3 - less), "out {out}");
            let r = a.world().resource::<Round>();
            let (_, last) = r.log.due.last().unwrap();
            assert_eq!((last.out, Some(last.at)), (out, r.shots[1].at));
        }
        // No ball has this place.
        a.world_mut().write_message(Act::Out(9));
        a.update();
        assert_eq!(state(&a), before);
    }

    /// Some balls with each club, from the shortest to the longest; what is not in the bag is left out.
    #[test]
    fn the_clubs_are_hit_one_after_the_other() {
        let mut a = app(true, None);
        a.world_mut().resource_mut::<Round>().plan.mode = Mode::Range;
        // Two clubs are enough to see it.
        let bag = &mut a.world_mut().resource_mut::<Profile>().settings.sets;
        for c in Club::ALL.into_iter().filter(|c| !matches!(c, Club::Putter | Club::Iron7 | Club::Lob)) {
            bag.turn(c);
        }
        a.world_mut().write_message(Act::Fit);
        a.update();
        let mut hit = Vec::new();
        for _ in 0..2 * FIT + 1 {
            let now = a.world().resource::<Game>().club;
            // A lazy swing with either: what is asked for is believed.
            real(&mut a, numbers(60.0, 30.0, 6000.0, 50.0));
            to_rest(&mut a);
            let of = a.world().resource::<Round>().shots.last().unwrap().shot.club;
            assert_eq!(of, now);
            hit.push(of);
            for _ in 0..4000 {
                if stage(&a) == Stage::Aim {
                    break;
                }
                a.update();
            }
            (0..3).for_each(|_| a.update());
            if a.world().resource::<Round>().fitting.is_none() {
                break;
            }
        }
        assert_eq!(hit, [[Club::Lob; FIT], [Club::Iron7; FIT]].concat());
        // And then there is the picture of them.
        let h = a.world().resource::<Hud>();
        assert!(h.paused && h.clubs && h.quick);
    }

    #[test]
    fn a_slow_low_ball_on_the_green_is_a_putt_without_being_told() {
        let play = |angle: f64| {
            let mut a = app(true, None);
            a.world_mut().resource_mut::<Round>().players[0].rule.putting = Putting::Real;
            let mut g = a.world_mut().resource_mut::<Game>();
            let pin = g.map.pin;
            g.plays[0].ball = DVec3::new(pin.x, g.map.height(pin.x, pin.y + 5.0), pin.y + 5.0);
            (g.plays[0].lie, g.club) = (Surface::Green, Club::Sand);
            real(&mut a, numbers(4.5, angle, 60.0, 3.0));
            to_rest(&mut a);
            let g = a.world().resource::<Game>();
            (g.plays[0].putts, g.guess.unwrap().club == Club::Putter)
        };
        assert_eq!(play(2.0), (1, true));
        assert_eq!(play(35.0), (0, false));
    }

    #[test]
    fn a_ball_in_the_water_has_two_places_to_go_on_from() {
        for real in [false, true] {
            let mut a = app(real, None);
            let mut g = a.world_mut().resource_mut::<Game>();
            let (pin, near) = (g.map.pin, g.plays[0].ball);
            let past = DVec3::new(pin.x, g.map.height(pin.x, pin.y + 60.0), pin.y + 60.0);
            (g.plays[0].strokes, g.plays[0].penalties) = (1, 1);
            g.plays[0].drop = Some(fairwhirl_core::round::DropZone { at: past, past: true });
            for (ball, other) in [(past, false), (near, true)] {
                a.world_mut().write_message(Act::Drop);
                a.update();
                let g = a.world().resource::<Game>();
                let p = &g.plays[0];
                assert_eq!((g.stage, p.ball, p.score(), p.drop.map(|d| d.past)), (Stage::Aim, ball, 2, Some(other)));
                assert!(g.club != Club::Putter);
            }
        }
    }

    /// The same for several players, with rules of their own.
    fn group(n: usize, house: House, sensor: bool, rule: Putting) -> App {
        let mut a = app(sensor, None);
        let map = a.world().resource::<Game>().map.clone();
        let bag = Bag::new(a.world().resource::<Book>().golfers[0].skill(1));
        for i in 1..n as u64 {
            a.world_mut().resource_mut::<Roster>().others.push(Profile { id: 5 + i, guest: true, ..default() });
        }
        let mut round = a.world_mut().resource_mut::<Round>();
        round.plan.house = house;
        round.players[0].rule = PuttRule { putting: rule, limit: house.limit, ..round.players[0].rule };
        let me = round.players[0].clone();
        (1..n as u64).for_each(|i| round.players.push(Player { who: 5 + i, ..me.clone() }));
        let mut g = Game::new(map, vec![bag; n], &vec![Tees::Back; n], Air::default(), Rng::new(3));
        g.go(Stage::Aim);
        a.insert_resource(g);
        a.update();
        a
    }

    fn ask(a: &mut App, act: Act) {
        a.world_mut().write_message(act);
        a.update();
    }

    fn turn(a: &App) -> usize {
        a.world().resource::<Round>().turn
    }

    /// Puts the ball of whoever plays on the green, so many metres short.
    fn on_green(a: &mut App, far: f64) {
        let t = turn(a);
        let mut g = a.world_mut().resource_mut::<Game>();
        let pin = g.map.pin;
        g.plays[t].ball = DVec3::new(pin.x, g.map.height(pin.x, pin.y + far), pin.y + far);
        (g.plays[t].lie, g.plays[t].strokes, g.club) = (Surface::Green, 2, Club::Putter);
        a.update();
    }

    #[test]
    fn a_shot_that_takes_too_long_costs_one_stroke_and_no_more() {
        let mut a = group(1, House { clock: 30, ..default() }, false, Putting::OnScreen);
        let left = a.world().resource::<Game>();
        assert!(left.times(a.world().resource::<Round>()));
        for _ in 0..(70.0 / FRAME) as u32 {
            a.update();
        }
        let g = a.world().resource::<Game>();
        assert_eq!((g.stage, g.plays[0].score(), g.plays[0].strokes), (Stage::Aim, 1, 0));
        // The next shot has a time of its own.
        hit(&mut a, 60.0);
        to_rest(&mut a);
        while stage(&a) == Stage::Rest {
            a.update();
        }
        let g = a.world().resource::<Game>();
        assert!(g.taken < 0.1 && !g.late, "{}", g.taken);
        // Without a clock nobody hurries.
        let mut a = group(1, House::default(), false, Putting::OnScreen);
        (0..6000).for_each(|_| a.update());
        assert_eq!(a.world().resource::<Game>().plays[0].score(), 0);
    }

    #[test]
    fn the_clock_can_end_a_hole_that_is_over_at_five() {
        let mut a = group(1, House { clock: 30, limit: Limit::Five, ..default() }, false, Putting::OnScreen);
        let par = a.world().resource::<Game>().plays[0].facts.par;
        a.world_mut().resource_mut::<Game>().plays[0].strokes = Limit::Five.strokes(par).unwrap() - 1;
        for _ in 0..(31.0 / FRAME) as u32 {
            a.update();
        }
        let p = &a.world().resource::<Game>().plays[0];
        assert_eq!((p.finished, Some(p.score())), (Some(Outcome::PickedUp), Limit::Five.strokes(par)));
    }

    #[test]
    fn whoever_counts_their_own_putts_says_how_many() {
        for sensor in [false, true] {
            let mut a = group(1, default(), sensor, Putting::Own);
            assert!(!a.world().resource::<Game>().counts(a.world().resource::<Round>()), "not on the tee");
            on_green(&mut a, 6.0);
            assert_eq!(a.world().resource::<Game>().count, 2);
            // What else a hand may press there does nothing.
            for act in [Act::Aim(5.0), Act::Putter, Act::Club(-1)] {
                ask(&mut a, act);
            }
            if sensor {
                // The putt itself is nobody's business.
                real(&mut a, numbers(4.5, 1.0, 60.0, 3.0));
                (0..30).for_each(|_| a.update());
            }
            let g = a.world().resource::<Game>();
            assert_eq!((g.stage, g.count, g.club, g.plays[0].putts), (Stage::Aim, 3, Club::Putter, 0));
            ask(&mut a, Act::Next);
            let p = &a.world().resource::<Game>().plays[0];
            assert_eq!((p.finished, p.putts, p.score()), (Some(Outcome::Conceded(3)), 3, 5));
        }
    }

    #[test]
    fn a_full_shot_waits_until_the_putts_are_counted() {
        let mut a = group(1, default(), true, Putting::Own);
        on_green(&mut a, 6.0);
        real(&mut a, numbers(120.0, 14.0, 5000.0, 90.0));
        (0..30).for_each(|_| a.update());
        assert_eq!(a.world().resource::<Monitor>().waiting.len(), 1);
        assert_eq!(a.world().resource::<Game>().plays[0].strokes, 2);
    }

    #[test]
    fn somebody_else_can_be_let_through() {
        let mut a = group(3, default(), false, Putting::OnScreen);
        assert_eq!(turn(&a), 0);
        for want in [1, 2, 0] {
            ask(&mut a, Act::Let(1));
            assert_eq!(turn(&a), want);
        }
        ask(&mut a, Act::Let(-1));
        assert_eq!((turn(&a), a.world().resource::<Profile>().id), (2, 7));
        // Not to one who is through with the hole, and not when alone.
        a.world_mut().resource_mut::<Game>().plays[0].finished = Some(Outcome::PickedUp);
        ask(&mut a, Act::Let(1));
        assert_eq!(turn(&a), 1);
        a.world_mut().resource_mut::<Game>().plays[2].finished = Some(Outcome::PickedUp);
        ask(&mut a, Act::Let(1));
        assert_eq!(turn(&a), 1);
        assert!(!a.world().resource::<Game>().lets(a.world().resource::<Round>()));
    }

    #[test]
    fn the_ball_can_go_to_a_side_of_the_tee_and_no_farther() {
        let mut a = group(1, default(), true, Putting::OnScreen);
        let middle = a.world().resource::<Game>().plays[0].ball;
        ask(&mut a, Act::Side(1));
        let g = a.world().resource::<Game>();
        assert!((g.aside(0) - 0.5).abs() < 1e-6, "{}", g.aside(0));
        assert!((g.plays[0].ball.distance(middle) - 0.5).abs() < 0.05);
        (0..20).for_each(|_| ask(&mut a, Act::Side(-1)));
        let g = a.world().resource::<Game>();
        let most = g.aside(0);
        assert!((-ASIDE - 1e-6..-0.9).contains(&most), "{most}");
        assert_eq!(g.map.surface(g.plays[0].ball.x, g.plays[0].ball.z), Surface::Tee);
        // Once it is hit it stays where it is.
        a.world_mut().resource_mut::<Game>().plays[0].strokes = 1;
        ask(&mut a, Act::Side(1));
        assert_eq!(a.world().resource::<Game>().aside(0), most);
    }

    #[test]
    fn without_help_nobody_is_told_anything() {
        for sensor in [false, true] {
            let mut a = group(1, House { bare: true, ..default() }, sensor, Putting::OnScreen);
            a.world_mut().resource_mut::<Game>().grid = false;
            ask(&mut a, Act::Grid);
            on_green(&mut a, 6.0);
            ask(&mut a, Act::Preview);
            let (g, round) = (a.world().resource::<Game>(), a.world().resource::<Round>());
            assert!(!g.grid && g.preview.is_none());
            assert_eq!(round.players[0].previews, PREVIEWS);
            assert!(round.alone(&a.world().resource::<Profile>().settings));
        }
    }

    #[test]
    fn everybody_may_take_a_mulligan_if_the_rules_say_so() {
        for (again, sensor, want) in [
            (Again::Real, false, false),
            (Again::Real, true, true),
            (Again::Everybody, false, true),
            (Again::Nobody, true, false),
        ] {
            let mut a = group(1, House { again, ..default() }, sensor, Putting::OnScreen);
            hit(&mut a, 60.0);
            to_rest(&mut a);
            assert_eq!(a.world().resource::<Game>().can_undo(a.world().resource::<Round>()), want, "{again:?} {sensor}");
        }
    }

    #[test]
    fn flag_and_wind_are_those_of_the_rules() {
        let plan = Plan { holes: 18, seed: 7, ..default() };
        for hole in 0..18 {
            let usual = order(&plan, hole);
            let with = |house| order(&Plan { house, ..plan.clone() }, hole);
            assert_eq!(with(House::default()), usual);
            assert_eq!(with(House { blow: Blow::Calm, ..default() }).wind, Vec2::ZERO);
            let strong = with(House { blow: Blow::Strong, ..default() });
            assert!((7.6..10.4).contains(&strong.wind.length()) && strong.pin == usual.pin, "{strong:?}");
            assert!(usual.wind == Vec2::ZERO || strong.wind.angle_to(usual.wind).abs() < 1e-3, "it comes from the same side");
            // Each day has its own place, and it is the same for everybody.
            let days = [Flag::Thursday, Flag::Friday, Flag::Saturday, Flag::Sunday];
            let mut pins = days.map(|flag| with(House { flag, ..default() }).pin);
            pins.sort();
            assert_eq!(pins, [0, 1, 2, 3]);
        }
    }

    #[test]
    fn a_round_goes_over_the_holes_that_were_chosen() {
        let plan = Plan { first: 2, holes: 3, list: vec![2, 11, 16], ..default() };
        assert_eq!([0, 1, 2].map(|i| plan.at(i, 18)), [2, 11, 16]);
        assert!(!plan.whole(18) && !Plan { list: (0..18).collect(), holes: 18, ..default() }.whole(18));
        let round = |scores: [&[u32]; 2], turns| {
            let mut a = group(2, House { turns, ..default() }, false, Putting::OnScreen);
            let facts = a.world().resource::<Game>().plays[0].facts;
            let mut r = a.world_mut().resource_mut::<Round>();
            for (p, s) in r.players.iter_mut().zip(scores) {
                let any = HolePlay::new(facts).result(Putting::OnScreen);
                p.card.holes = s.iter().map(|s| HoleResult { score: *s, ..any }).collect();
            }
            starts(&r).1
        };
        assert_eq!(round([&[5], &[4]], Turns::Honour), [1, 0]);
        assert_eq!(round([&[5, 3], &[4, 5]], Turns::Honour), [0, 1]);
        assert_eq!(round([&[5], &[4]], Turns::Farthest), [0, 1]);
    }
}
