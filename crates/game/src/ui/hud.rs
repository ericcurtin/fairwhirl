// SPDX-License-Identifier: Apache-2.0
//! What you see during a round. Built once, then every part follows [`Hud`].

use super::{
    Ctx, Desk, Style, Tap, Tapped, Theme,
    draw::Icon,
    gallery::Gallery,
    kit::*,
    numbers::{ABOUT, MISSING, bare, label, say, sided},
};
use crate::{
    app::{Act, Book, CREW, FIT, Hud, MeterSide, Mode, Monitor, Profile, Round, Scheme, Screen, SensorKind, Stage},
    insets::Insets,
    play::{Feeling, Moment, put},
    roster::Roster,
};
use bevy::prelude::{State, *};
use fairwhirl_content::course::RANGE_AT;
use fairwhirl_core::{
    Club, Shown, Surface, Value,
    bag::CLUBS,
    bests::Size,
    games::{Contest, POINTS, Sport},
    group::MOST,
    house::Again,
    range::Target,
    round::{Outcome, par_text},
    swing::{Contact, ShotKind},
    units::{Units, YARD},
};
use fairwhirl_sensors::{State as Link, Status};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pop>()
            .init_resource::<Word>()
            .add_systems(Update, (build, letters, over, follow, pop, aside, hide).chain().after(super::pages));
    }
}

/// What the parts look at.
struct See<'a> {
    h: &'a Hud,
    t: &'a Theme,
    me: &'a Profile,
    r: &'a Round,
    m: &'a Monitor,
    /// The word after a strike or a ball is there.
    word: bool,
}

impl See<'_> {
    fn u(&self) -> Units {
        self.me.settings.units
    }
    fn far(&self, m: f64) -> String {
        format!("{:.0} {}", self.u().distance(m), self.u().short())
    }
    fn aiming(&self) -> bool {
        matches!(self.h.stage, Stage::Aim | Stage::Swing) && !self.h.paused && self.h.count.is_none()
    }
    fn real(&self) -> bool {
        self.m.kind != SensorKind::Off && self.r.real()
    }
}

#[derive(Component)]
struct Words(fn(&See) -> String);
/// Height above the lower edge, usually, above the numbers of a measured shot, and above those to be read from far away.
#[derive(Component)]
struct Lift(Val, Val, Val);
#[derive(Component)]
struct When(fn(&See) -> bool);
/// Height as a share of the parent.
#[derive(Component)]
struct Tall(fn(&See) -> f32);
#[derive(Component)]
pub struct Turn(fn(&See) -> f32);
/// Place on screen in logical pixels.
#[derive(Component)]
struct Spot(fn(&See) -> Option<Vec2>);
#[derive(Component)]
struct Tint(fn(&See) -> Color);
#[derive(Component)]
struct Glyph(fn(&See) -> Icon);
#[derive(Component)]
struct HudRoot;
#[derive(Component)]
pub struct OverRoot;
/// The numbers of a measured shot in an upright picture. Whoever hit it stands below them.
#[derive(Component)]
pub struct Told;
/// What stands at the bottom then: the club to put right, and the buttons.
pub const TOLD: f32 = 186.0;

/// The word that jumps out after a strike.
#[derive(Resource, Default)]
struct Pop {
    text: String,
    ink: u32,
    age: f32,
}
#[derive(Component)]
struct PopText;

/// Whether that word is on the screen.
#[derive(Resource, Default)]
pub struct Word(pub bool);

/// Words in the middle that go to one side while the golfer's face is behind them.
#[derive(Component, Default)]
struct Aside {
    /// The right side.
    side: Option<bool>,
    off: Vec2,
    said: String,
    stage: Option<Stage>,
    /// Frames until the words are measured: so long they do not slide.
    fresh: u8,
}

/// From the top, of the height. Upright in units.
const WORD_TOP: f32 = 0.17;
const WORD_UNDER: f32 = 138.0;
/// Words are not squeezed into less than this.
const LEAST: f32 = 230.0;

fn live(p: &mut Kids, t: &Theme, size: f32, f: Face, c: Color, w: fn(&See) -> String) -> Entity {
    let e = over_text(p, t, size, f, c);
    p.commands_mut().entity(e).insert(Words(w));
    e
}
fn over_text(p: &mut Kids, t: &Theme, size: f32, f: Face, c: Color) -> Entity {
    super::kit::over(p, t, "", size, f, c)
}

const DIM: f32 = 0.78;

/// The display of a hole has all of its parts. While it is made only the loading picture has to be there.
#[derive(Component)]
struct Complete;

/// To lay out all of it takes a phone four frames, so behind the loading picture it comes part by part.
fn build(
    mut commands: Commands,
    (screen, hud): (Res<State<Screen>>, Res<Hud>),
    t: Res<Theme>,
    old: Query<Entity, With<HudRoot>>,
    round: Option<Res<Round>>,
    mut made: Local<Option<(u64, u32, u32, Insets)>>,
    mut next: Local<Option<(Entity, usize)>>,
    (mut tall, mut slow): (Local<Option<bool>>, Local<bool>),
) {
    let playing = *screen.get() == Screen::Play;
    let key = round.as_ref().filter(|_| playing).map(|r| {
        (
            r.id,
            (t.unit * 1000.0) as u32 ^ (t.size.x as u32) << 12,
            (t.text * 100.0) as u32 + t.safe as u32 + ((((t.line + 1.0) * 100.0) as u32) << 10),
            t.rim,
        )
    });
    if *made != key {
        *made = key;
        old.iter().for_each(|e| commands.entity(e).despawn());
        // The phone was turned in the middle of a hole: behind a veil it comes part by part, too.
        let turned = playing && hud.stage != Stage::Loading && tall.is_some_and(|was| was != t.tall);
        *slow = turned;
        if turned && !t.calm {
            crate::opening::veil(&mut commands);
        }
        *tall = key.map(|_| t.tall);
        *next = key.map(|_| (commands.spawn((HudRoot, GlobalZIndex(2), t.area(), Visibility::default())).id(), 0));
    }
    let (Some((root, from)), Some(round)) = (*next, round) else { return };
    let to = match hud.stage {
        Stage::Loading => from + 1,
        _ if *slow => from + 2,
        _ => PARTS,
    };
    let to = to.min(PARTS);
    commands.entity(root).with_children(|p| (from..to).for_each(|n| part(n, p, &t, &round)));
    *next = (to < PARTS).then_some((root, to));
    if next.is_none() {
        commands.entity(root).insert(Complete);
    }
}

const PARTS: usize = 15;

/// Space kept free at the upper and lower edge.
fn low(t: &Theme) -> f32 {
    match (t.tall, t.small) {
        (true, _) => 16.0,
        (_, true) => 12.0,
        _ => 22.0,
    }
}

/// Upright: what is said, and the lesson, stand under the hole, and as wide as the wind beside them allows.
const UNDER: f32 = 98.0;
fn beside_wind(t: &Theme) -> f32 {
    t.size.x - t.edge * 2.0 - 92.0
}

/// The game played on the range.
fn game<'a>(s: &'a See) -> Option<&'a Contest> {
    s.r.contest.as_ref()
}

/// Which ball of a game this is, counted from 0. One that lies still is on the sheet already.
fn nth(s: &See) -> usize {
    let n = game(s).map_or(0, |c| c.sheets[s.r.turn].balls.len());
    if matches!(s.h.stage, Stage::Rest | Stage::HoleOver | Stage::Replay) { n.saturating_sub(1) } else { n }
}

/// What a ball of a game is played at.
fn aim_words(s: &See) -> String {
    let Some(c) = game(s) else { return String::new() };
    match c.sport {
        Sport::Rings => format!("Ring at {}", s.far(c.rings(nth(s)).mid.length())),
        Sport::Boats => match s.h.stage {
            Stage::Aim | Stage::Swing => format!("Boat at {}", s.far(s.h.to_pin)),
            _ => c.sport.label().into(),
        },
        Sport::Pin => format!("Flag at {}", s.far(c.grade.flag().1 as f64 * YARD)),
        Sport::Drive => format!("Fairway of {}", s.far(c.lane().wide)),
        _ => to_flag(s),
    }
}

/// How everybody stands in a game, whoever plays now in bright letters. A name, and what it is worth.
fn sheet(p: &mut Kids, t: &Theme, many: usize) {
    fn ink<const I: usize>(s: &See) -> Color {
        fade(WHITE, if s.r.turn == I { 1.0 } else { DIM })
    }
    fn dot<const I: usize>(s: &See) -> Color {
        s.r.players.get(I).map_or(Color::NONE, |p| hue(CREW[p.colour as usize % CREW.len()]))
    }
    fn name<const I: usize>(s: &See) -> String {
        let Some(p) = s.r.players.get(I) else { return String::new() };
        let first = p.name.split(' ').next().unwrap_or(&p.name);
        // Beside the clock and the wind there is little room.
        first.chars().take(10).collect()
    }
    fn worth<const I: usize>(s: &See) -> String {
        match (game(s), s.r.players.get(I)) {
            (Some(c), Some(_)) => super::games::score(s.u(), c.sport, c.score(I)),
            _ => String::new(),
        }
    }
    // On a phone the numbers for real balls need the room before the shot.
    fn there<const I: usize>(s: &See) -> bool {
        let tight = s.t.small && s.h.stage != Stage::Rest;
        let few = !(tight && s.r.bare() && s.r.players.len() > 2);
        s.r.turn == I || I < s.r.players.len() && few && (s.r.players.len() < 5 || best(s, I))
    }
    /// Of many only whoever plays and the three best of the others.
    fn best(s: &See, i: usize) -> bool {
        let places = game(s).map(|c| c.places()).unwrap_or_default();
        places.iter().map(|x| x.0).filter(|x| *x != s.r.turn).take(3).any(|x| x == i)
    }
    type Row = (fn(&See) -> Color, fn(&See) -> Color, fn(&See) -> String, fn(&See) -> String, fn(&See) -> bool);
    let rows: [Row; MOST] = [
        (ink::<0>, dot::<0>, name::<0>, worth::<0>, there::<0>),
        (ink::<1>, dot::<1>, name::<1>, worth::<1>, there::<1>),
        (ink::<2>, dot::<2>, name::<2>, worth::<2>, there::<2>),
        (ink::<3>, dot::<3>, name::<3>, worth::<3>, there::<3>),
        (ink::<4>, dot::<4>, name::<4>, worth::<4>, there::<4>),
        (ink::<5>, dot::<5>, name::<5>, worth::<5>, there::<5>),
        (ink::<6>, dot::<6>, name::<6>, worth::<6>, there::<6>),
        (ink::<7>, dot::<7>, name::<7>, worth::<7>, there::<7>),
    ];
    p.spawn((
        Node { padding: UiRect::axes(px(14), px(9)), border_radius: super::kit::round(18.0), ..col(4.0) },
        glass(),
        // Upright the numbers of a real ball take its place.
        When(|s| !talks(s) && beside_tip(s) && !worded(s) && !(s.t.tall && s.h.stage == Stage::Rest && told(s))),
    ))
    .with_children(|p| {
        for (ink, dot, name, worth, there) in rows.into_iter().take(many) {
            p.spawn((row(8.0), When(there))).with_children(|p| {
                if many > 1 {
                    p.spawn((
                        Node {
                            width: px(12),
                            height: px(12),
                            border_radius: super::kit::round(6.0),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(Color::WHITE),
                        Tint(dot),
                    ));
                    let e = live(p, t, SMALL, Face::Bold, Color::WHITE, name);
                    p.commands_mut().entity(e).insert((Tint(ink), TextLayout::no_wrap()));
                    p.spawn(Node { flex_grow: 1.0, min_width: px(6), ..default() });
                }
                let e = live(p, t, if many > 1 { BODY } else { LEAD }, Face::Heavy, Color::WHITE, worth);
                p.commands_mut().entity(e).insert((Tint(ink), TextLayout::no_wrap()));
            });
        }
        if many == 1 {
            live(p, t, SMALL, Face::Semi, fade(WHITE, DIM), |s| {
                let Some(c) = game(s) else { return String::new() };
                match s.me.games.of(c.sport, c.grade, c.sheets[0].real) {
                    Some(b) => format!("Best {}", super::games::score(s.u(), c.sport, Some(b))),
                    None => "No mark yet".into(),
                }
            });
        }
    });
}

/// This ball flies with help from the game: nobody shall take it for what they hit.
fn helped(p: &mut Kids, t: &Theme) {
    p.spawn((
        Node { padding: UiRect::axes(px(12), px(6)), border_radius: super::kit::round(18.0), ..row(8.0) },
        glass(),
        When(|s| s.h.helped && !talks(s) && !worded(s)),
    ))
    .with_children(|p| {
        icon(p, t, Icon::Heart, 18.0, hue(SUN));
        let e = text(p, t, "With help", BODY, Face::Bold, Color::WHITE);
        p.commands_mut().entity(e).insert(TextLayout::no_wrap());
    });
}

/// The seconds left for this shot, large for who stands far away, and red at the end.
fn clock(p: &mut Kids, t: &Theme, on: fn(&See) -> bool) {
    let ink = |s: &See| if s.h.left.is_some_and(|l| l <= 10.0) { hue(0xFF8A7F) } else { Color::WHITE };
    p.spawn((
        Node { padding: UiRect::axes(px(12), px(5)), border_radius: super::kit::round(18.0), ..row(8.0) },
        glass(),
        When(on),
    ))
    .with_children(|p| {
        icon(p, t, Icon::Clock, 20.0, hue(SUN));
        let own = if t.tall { LEAD / t.text.max(1.0) } else { LEAD };
        let far = match (t.tall, t.small) {
            (true, _) => own,
            (_, true) => 30.0,
            _ => 40.0,
        };
        // It stands still while a ball lies there, and nobody has to read it from far away.
        let large: fn(&See) -> bool = |s| s.r.bare() && s.h.stage != Stage::Rest;
        let usual: fn(&See) -> bool = |s| !(s.r.bare() && s.h.stage != Stage::Rest);
        for (size, on) in [(own, usual), (far, large)] {
            let e = live(p, t, size, Face::Heavy, Color::WHITE, |s| format!("{:.0} s", s.h.left.unwrap_or(0.0).ceil()));
            p.commands_mut().entity(e).insert((Tint(ink), When(on), TextLayout::no_wrap()));
        }
    });
}

/// Upright a word stands where the score of a game is.
fn worded(s: &See) -> bool {
    s.t.tall && s.word
}

/// Upright with a monitor its words and numbers are where the clock is otherwise: it stands above the distance, in the
/// corner below the buttons, or for a putt under the menu button, where no wind is.
fn clock_apart(p: &mut Kids, t: &Theme, edge: f32, low: f32) {
    let place = |s: &See| {
        let up = match s.h.stage {
            // Above the buttons, and above the club where that is on this side.
            Stage::Rest if told(s) && !s.r.bare() => 178.0,
            Stage::Rest => 66.0,
            _ if far(s) => OVER_FAR,
            _ => 0.0,
        };
        UiTransform::from_translation(Val2::px(0.0, -up))
    };
    p.spawn((
        pinned(Node { right: px(edge), bottom: px(low), ..row(0.0) }),
        Firm,
        When(|s| s.h.left.is_some() && s.real() && !s.h.putting),
        UiTransform::default(),
        Place(place),
    ))
    .with_children(|p| clock(p, t, |_| true));
    p.spawn((
        pinned(Node { right: px(edge), top: px(low + 66.0), ..row(0.0) }),
        Firm,
        When(|s| s.h.left.is_some() && s.real() && s.h.putting),
    ))
    .with_children(|p| clock(p, t, |_| true));
}

/// So high is the distance to be read from far away, with the tag on it.
const OVER_FAR: f32 = 220.0;

/// Somebody speaks there, in the place of the score, or a record is celebrated.
fn talks(s: &See) -> bool {
    let card = s.h.lesson.as_ref().is_some_and(|l| l.shown);
    let talk = !s.real() && (s.h.stage != Stage::Flight && s.h.speech.is_some() || card);
    s.t.tall && (talk || s.h.feast)
}
/// Upright the banner for a record has the place of the wind, the monitor and its numbers.
fn feast(s: &See) -> bool {
    s.t.tall && s.h.feast
}

/// What comes later lies on top.
fn part(n: usize, p: &mut Kids, t: &Theme, round: &Round) {
    let (edge, low) = (t.edge, low(t));
    match n {
        0 => loading(p, t),
        1 => markers(p, t),
        // Hole and score.
        2 => {
            let most = if t.tall { px(beside_wind(t)) } else { auto() };
            p.spawn((
                pinned(Node { left: px(edge), top: px(low), max_width: most, align_items: AlignItems::Start, ..col(8.0) }),
                Firm,
                When(|s| s.h.watches || !matches!(s.h.stage, Stage::Loading | Stage::Flyover | Stage::HoleOver | Stage::Replay)),
            ))
            .with_children(|p| corner(p, t, round));
        }
        3 => wind(p, t, edge, low),
        4 => side(p, t, edge, low),
        5 => {
            club(p, t, edge, low);
            distant(p, t, edge, low);
            if t.tall {
                clock_apart(p, t, edge, low);
            }
            counter(p, t, edge, low);
            result(p, t, edge, low);
        }
        6 => gauge(p, t),
        7 => {
            spin(p, t, edge, low);
            twist(p, t, edge, low);
        }
        8 => flight(p, t, low),
        9 => intro(p, t, edge, low),
        10 => speech(p, t, low),
        11 => lesson(p, t, low),
        12 => sensor(p, t, low, round),
        13 => skip(p, t, edge, low),
        _ => {
            // Upright at the left, under the score: the ball flies beside it.
            let place = if t.tall {
                Node { left: px(edge), width: px(beside_wind(t)), top: px(WORD_UNDER), ..row(0.0) }
            } else {
                Node { width: percent(100), top: percent(WORD_TOP * 100.0), justify_content: JustifyContent::Center, ..row(0.0) }
            };
            p.spawn((pinned(place), UiTransform::default(), PopText, Aside::default())).with_children(|p| {
                over_text(p, t, if t.tall { 42.0 / t.text.max(1.0) } else { HUGE }, Face::Slant, hue(SUN));
            });
        }
    }
}

/// All that may stand in a line.
const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,:;!?%+-/'()\u{b7}\u{b0}\u{2019}";
/// The same for the largest ones, which only `pop` and the length of a shot use.
const LARGE: &str = "Perfct!GasikodplInthewbuOFM 0123456789ydm.WRL-SNgABCDEHJKQTUVYZ?'";

/// Those letters in portions for one picture each. The larger a letter, the longer it takes.
fn portions(font: &TextFont) -> Vec<String> {
    let size = if let FontSize::Px(s) = font.font_size { s } else { BODY };
    let (all, n) = match size {
        s if s >= 50.0 => (LARGE, 5),
        s if s >= 30.0 => (LETTERS, 7),
        _ => (LETTERS, 27),
    };
    all.chars().collect::<Vec<_>>().chunks(n).map(|c| c.iter().collect()).collect()
}

/// The kinds of letters in the display and the menus, those that are needed first at the end.
const KINDS: [(Face, f32); 21] = [
    (Face::Slant, HEAD),
    (Face::Slant, 44.0),
    (Face::Regular, SMALL),
    (Face::Regular, BODY),
    (Face::Heavy, HEAD),
    (Face::Slant, 50.0),
    (Face::Slant, 60.0),
    (Face::Slant, 56.0),
    (Face::Slant, HUGE),
    (Face::Heavy, SMALL),
    (Face::Heavy, BODY),
    (Face::Heavy, LEAD),
    (Face::Semi, BODY),
    (Face::Bold, BODY),
    (Face::Slant, 34.0),
    (Face::Slant, 25.0),
    (Face::Slant, LEAD),
    (Face::Semi, LEAD),
    (Face::Semi, SMALL),
    (Face::Bold, SMALL),
    (Face::Slant, TITLE),
];

/// The player wants to see nothing but the picture.
fn hide(hud: Res<Hud>, mut root: Query<&mut Visibility, With<HudRoot>>) {
    for mut vis in &mut root {
        vis.set_if_neq(if hud.hide { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// A letter is drawn when it is first needed, and all of a new line together take a phone more than a
/// frame. So behind the loading pictures every kind of letter is used once, where nobody sees it: all
/// that are known at the start, and before each hole what the display really has.
fn letters(
    mut commands: Commands,
    (screen, hud, t): (Res<State<Screen>>, Res<Hud>, Res<Theme>),
    root: Query<Entity, (With<HudRoot>, With<Complete>)>,
    (kids, fonts): (Query<&Children>, Query<&TextFont>),
    mut of: Local<Option<Option<Entity>>>,
    mut left: Local<Vec<(TextFont, String)>>,
    mut now: Local<Option<Entity>>,
) {
    if let Some(e) = now.take() {
        commands.entity(e).try_despawn();
    }
    let (start, root) = (*screen.get() == Screen::Loading, root.single().ok());
    if !(start && t.known || root.is_some() && hud.stage == Stage::Loading) {
        left.clear();
        return;
    }
    if of.replace(root) != Some(root) {
        let mut all: Vec<TextFont> = vec![];
        if let Some(root) = root {
            for f in kids.iter_descendants(root).filter_map(|e| fonts.get(e).ok()) {
                if !all.contains(f) {
                    all.push(f.clone());
                }
            }
        } else {
            all.extend(KINDS.map(|(f, size)| t.font(f, size)));
        }
        *left = all.into_iter().flat_map(|f| portions(&f).into_iter().map(move |l| (f.clone(), l))).collect();
        if root.is_none() {
            left.extend(super::menus::title_letters(&t));
        }
    }
    if let Some((font, letters)) = left.pop() {
        let hidden = pinned(Node { display: Display::None, ..default() });
        *now = Some(commands.spawn((hidden, Text::new(letters), font)).id());
    }
}

/// Covers the course while it is made.
fn loading(p: &mut Kids, t: &Theme) {
    p.spawn((
        pinned(Node {
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..col(18.0)
        }),
        GlobalZIndex(5),
        When(|s| s.h.stage == Stage::Loading),
    ))
    .with_children(|p| {
        let deep = ImageNode { image: t.deep.clone(), image_mode: NodeImageMode::Stretch, ..default() };
        p.spawn((t.whole(), deep));
        let e = image(p, t.emblem.clone(), 120.0, 120.0);
        p.commands_mut().entity(e).insert((UiTransform::default(), Turn(|s| if s.t.calm { 0.0 } else { spin_clock() })));
        live(p, t, TITLE, Face::Slant, Color::WHITE, |s| s.h.hole_name.clone());
        // The first frame comes before the hole is known.
        live(p, t, LEAD, Face::Semi, fade(WHITE, 0.8), |s| match s.h.hole {
            0 => String::new(),
            n => format!("Hole {n}  \u{b7}  Par {}", s.h.par),
        });
    });
}

fn spin_clock() -> f32 {
    use std::time::Instant;
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f32() * 1.7
}

/// Tags that hang over the flag and the landing spot.
fn markers(p: &mut Kids, t: &Theme) {
    let mut order = 0;
    let mut tag = |p: &mut Kids, spot: fn(&See) -> Option<Vec2>, i: Icon, ink: u32, w: fn(&See) -> String| {
        order += 1;
        p.spawn((
            pinned(Node { ..row(0.0) }),
            Spot(spot),
            Drift { order, ..default() },
            UiTransform { translation: Val2::percent(-50.0, -100.0), ..default() },
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    padding: UiRect { left: px(6), right: px(12), top: px(4), bottom: px(4) },
                    border_radius: round(20.0),
                    margin: UiRect::bottom(px(8)),
                    ..row(7.0)
                },
                glass(),
            ))
            .with_children(|p| {
                p.spawn((
                    Node {
                        width: px(24),
                        height: px(24),
                        justify_content: JustifyContent::Center,
                        border_radius: round(12.0),
                        ..row(0.0)
                    },
                    BackgroundColor(hue(ink)),
                ))
                .with_children(|p| {
                    icon(p, t, i, 15.0, if ink == SUN { hue(INK) } else { Color::WHITE });
                });
                live(p, t, BODY, Face::Heavy, Color::WHITE, w);
            });
        });
    };
    tag(
        p,
        // The way of a real putt stays free: how far it is stands large at the left.
        |s| s.h.flag.filter(|_| s.aiming() && !s.h.no_sign && !(s.r.bare() && s.h.putting)),
        Icon::Flag,
        CORAL,
        |s| {
            if s.h.putting {
                return s.u().putt(s.h.to_pin);
            }
            let rise = s.h.rise;
            let up = if rise.abs() < 0.6 {
                String::new()
            } else {
                format!("  {} {}", s.u().putt(rise.abs()), if rise > 0.0 { "up" } else { "down" })
            };
            format!("{}{up}", s.far(s.h.to_pin))
        },
    );
    tag(
        p,
        |s| s.h.mark.filter(|_| s.h.stage == Stage::Aim && !s.r.bare()).map(|m| m.0),
        Icon::Target,
        SUN,
        |s| s.far(s.h.mark.map_or(0.0, |m| m.1)),
    );
    // The line at the longest drive counts up once the ball is past it.
    tag(
        p,
        |s| {
            let (at, d, run) = s.h.best_line?;
            let show = match s.h.stage {
                Stage::Aim => {
                    s.h.mark.is_none_or(|m| m.0.distance(at) > 60.0 * s.t.unit)
                        && s.h.flag.is_none_or(|f| f.distance(at) > 60.0 * s.t.unit)
                }
                Stage::Flight | Stage::Rest => run.is_some_and(|r| r > d * 0.8),
                _ => false,
            };
            show.then_some(at)
        },
        Icon::Star,
        SUN,
        |s| match s.h.best_line {
            Some((_, d, Some(run))) if run > d => format!("+{}", s.far(run - d)),
            Some((_, d, _)) => format!("Your longest: {}", s.far(d)),
            None => String::new(),
        },
    );
    patches(p, t);
}

/// How the balls at a painted target went.
fn painted(s: &See) -> String {
    match s.h.target {
        Target::Lane(_) => {
            let (good, all) = s.r.good(s.h.target, s.h.club);
            if all == 0 {
                "Stay between the lines".into()
            } else {
                format!("{good} of {all} on it, {:.0} %", good as f64 * 100.0 / all as f64)
            }
        }
        _ => {
            let (good, all) = s.r.good(s.h.target, None);
            match s.r.near {
                Some(d) if all > 0 => format!("{} off, {good} of {all} in it", s.u().putt(d as f64)),
                _ if all > 0 => format!("{good} of {all} in it"),
                _ => "Land or stop in it".into(),
            }
        }
    }
}

/// The names of the clubs on the whole range from above, each in its colour.
fn patches(p: &mut Kids, t: &Theme) {
    fn at<const I: usize>(s: &See) -> Option<Vec2> {
        let p = s.h.patches.iter().find(|p| p.0 == Club::ALL[I]).filter(|_| s.aiming())?;
        // Its middle is half its width away from the balls.
        Some(p.1 + Vec2::X * p.2 * 44.0 * s.t.unit)
    }
    fn ink<const I: usize>(_: &See) -> Color {
        crate::app::club_ink(Club::ALL[I])
    }
    fn words<const I: usize>(s: &See) -> String {
        let far = s.h.patches.iter().find(|p| p.0 == Club::ALL[I]).map_or(0.0, |p| p.3);
        format!("{} {:.0}", Club::ALL[I].spec().code, s.u().distance(far))
    }
    type Tag = (fn(&See) -> Option<Vec2>, fn(&See) -> Color, fn(&See) -> String);
    macro_rules! tags {
        ($($i:literal)*) => { [$((at::<$i>, ink::<$i>, words::<$i>)),*] };
    }
    let all: [Tag; CLUBS] = tags!(0 1 2 3 4 5 6 7 8 9 10 11 12 13);
    for (i, (at, ink, words)) in all.into_iter().enumerate() {
        p.spawn((
            pinned(Node { padding: UiRect::axes(px(9), px(2)), border_radius: round(12.0), ..row(5.0) }),
            Spot(at),
            Drift { order: NAMES + i as u8, ..default() },
            UiTransform { translation: Val2::percent(-50.0, -100.0), ..default() },
            glass(),
        ))
        .with_children(|p| {
            let dot = Node { width: px(10), height: px(10), border_radius: round(5.0), flex_shrink: 0.0, ..default() };
            p.spawn((dot, BackgroundColor(Color::WHITE), Tint(ink)));
            live(p, t, SMALL, Face::Bold, Color::WHITE, words);
        });
    }
}

fn on_range(s: &See) -> bool {
    s.r.plan.course == RANGE_AT
}

/// How far the flag is, on the green as for a putt.
fn to_flag(s: &See) -> String {
    let far = if s.h.lie == Surface::Green { s.u().putt(s.h.to_pin) } else { s.far(s.h.to_pin) };
    format!("Flag at {far}")
}

/// A flag is played at, and nothing painted.
fn at_flag(s: &See) -> bool {
    matches!(s.h.target, Target::Flag(_) | Target::Place(_))
}

fn corner(p: &mut Kids, t: &Theme, round: &Round) {
    // Which flag of the range, for a finger or a mouse. Keys and controllers have their own.
    let sport = round.contest.as_ref().map(|c| c.sport);
    let flags = round.plan.course == RANGE_AT && sport.is_none_or(|s| s == Sport::Boats);
    let turn = |p: &mut Kids, icon, by, on| {
        p.spawn((row(0.0), When(on))).with_children(|p| _ = knob(p, t, icon, t.touch(44.0), Tap::Act(Act::Hole(by))));
    };
    // Where somebody speaks beside it, or the wind is close by, they stand under it.
    let within: fn(&See) -> bool = |s| s.h.stage == Stage::Aim && s.r.bare() && !s.t.tall;
    let under: fn(&See) -> bool = |s| s.h.stage == Stage::Aim && !(s.r.bare() && !s.t.tall) && !talks(s);
    p.spawn((
        Node {
            padding: UiRect { left: px(7), right: px(if flags { 10 } else { 20 }), top: px(7), bottom: px(7) },
            border_radius: super::kit::round(22.0),
            ..row(if flags { 9.0 } else { 13.0 })
        },
        glass(),
    ))
    .with_children(|p| {
        if flags {
            turn(p, Icon::Left, -1, within);
        }
        p.spawn((
            Node {
                min_width: px(58),
                height: px(58),
                justify_content: JustifyContent::Center,
                border_radius: super::kit::round(16.0),
                padding: UiRect::horizontal(px(6)),
                ..row(0.0)
            },
            slope(0xFF7467, 0xF2463A),
        ))
        .with_children(|p| {
            // On the range the number of the flag, or a sign for what is painted there.
            let sign: fn(&See) -> bool = |s| on_range(s) && s.r.contest.is_none() && !at_flag(s);
            p.spawn((row(0.0), When(sign))).with_children(|p| _ = icon(p, t, Icon::Target, 40.0, Color::WHITE));
            live(p, t, 34.0, Face::Slant, Color::WHITE, |s| match on_range(s) {
                true if s.r.contest.is_some() => match game(s) {
                    Some(c) if c.sport == Sport::Boats => c.score(s.r.turn).unwrap_or(0.0).to_string(),
                    _ => (nth(s) + 1).to_string(),
                },
                true if at_flag(s) => (s.r.plan.field.flag + 1).to_string(),
                true => String::new(),
                _ => s.h.hole.to_string(),
            });
        });
        p.spawn(col(2.0)).with_children(|p| {
            // The words of the range are longer, so large letters grow less.
            let size = if flags || sport.is_some() { LEAD * (1.1 / t.text).min(1.0) } else { LEAD };
            live(p, t, size, Face::Heavy, Color::WHITE, |s| match on_range(s) {
                true if s.r.contest.is_some() => aim_words(s),
                true if !at_flag(s) => match s.h.target {
                    Target::Lane(l) => format!("Fairway of {}", s.far(l.wide)),
                    Target::Ring(r) => format!("Ring at {}", s.far(r.mid.length())),
                    _ => String::new(),
                },
                true if s.h.stage == Stage::Aim => to_flag(s),
                true => s.h.hole_name.clone(),
                _ => format!("Par {}  \u{b7}  {}", s.h.par, s.far(s.h.length)),
            });
            live(p, t, SMALL, Face::Semi, fade(WHITE, DIM), |s| {
                if !on_range(s) {
                    return s.h.hole_name.clone();
                }
                if let Some(c) = game(s) {
                    return match c.sport.balls() {
                        Some(n) => format!("{}, ball {} of {n}", c.grade.label(), nth(s) + 1),
                        None => format!("{}, boats sunk", c.grade.label()),
                    };
                }
                if !at_flag(s) {
                    return painted(s);
                }
                if s.r.put.ball.is_some() || s.r.put.flag.is_some() || s.r.plan.chip {
                    return match s.r.near {
                        Some(d) => format!("{} off", s.u().putt(d as f64)),
                        _ => "Ball and flag where you like".into(),
                    };
                }
                let best = s.me.flags[s.real() as usize].get(s.r.plan.field.flag).copied().flatten();
                match (s.r.near, best) {
                    (Some(d), Some(b)) => format!("{} off, best {}", s.u().putt(d as f64), s.u().putt(b as f64)),
                    (None, Some(b)) => format!("Nearest {}", s.u().putt(b as f64)),
                    _ => "Seven flags to aim at".into(),
                }
            });
        });
        if flags {
            turn(p, Icon::Right, 1, within);
        }
    });
    if flags {
        p.spawn((row(8.0), When(under))).with_children(|p| {
            turn(p, Icon::Left, -1, under);
            turn(p, Icon::Right, 1, under);
        });
    }
    let ready = |p: &mut Kids| _ = p.spawn((row(0.0), When(status_tall))).with_children(|p| status(p, t, beside_wind(t)));
    let ranges = round.plan.course == RANGE_AT;
    if t.tall && ranges {
        // Between those buttons and the list, whichever of them are there.
        ready(p);
    }
    let solo = round.players.len() == 1;
    let few = if t.tall && !solo { t.text.max(1.0) } else { 1.0 };
    p.spawn((
        Node { padding: UiRect::axes(px(14), px(7)), border_radius: super::kit::round(18.0), ..row(10.0) },
        glass(),
        When(|s| s.r.plan.mode == Mode::Stroke && !talks(s)),
    ))
    .with_children(|p| {
        if !solo {
            // Whose turn it is, in their colour.
            p.spawn((
                Node { width: px(16), height: px(16), border_radius: super::kit::round(8.0), ..default() },
                BackgroundColor(Color::WHITE),
                Tint(|s| hue(CREW[s.r.players[s.r.turn].colour as usize % CREW.len()])),
            ));
            live(p, t, LEAD / few, Face::Heavy, Color::WHITE, |s| {
                let name = &s.r.players[s.r.turn].name;
                // Upright the wind is close by.
                if s.t.tall && s.h.duel.is_some() { name.split(' ').next().unwrap_or(name).into() } else { name.clone() }
            });
        }
        let shot = || When(|s| !(s.t.tall && s.h.duel.is_some()));
        let e = live(p, t, BODY, Face::Bold, Color::WHITE, |s| format!("Shot {}", s.h.strokes + !s.h.finished as u32));
        p.commands_mut().entity(e).insert(shot());
        p.spawn((Node { width: px(2), height: px(16), ..default() }, BackgroundColor(fade(WHITE, 0.25)), shot()));
        let e = live(p, t, BODY / few, Face::Heavy, Color::WHITE, |s| match s.h.duel {
            Some(d) if s.t.tall => d.short(),
            Some(d) => d.words(),
            None if let Some(k) = s.h.cup.as_ref().filter(|_| s.r.turn == 0) => format!("{}, {}", k.place, par_text(k.to_par)),
            None => s.h.tally.as_ref().map_or(par_text(s.h.to_par), |y| y.count.short(y.worth[y.side(s.r.turn)])),
        });
        let ink = |s: &See| {
            let cup = s.h.cup.as_ref().filter(|_| s.r.turn == 0);
            let par = s.h.tally.as_ref().map_or(s.h.to_par, |y| y.under(s.r.turn));
            let par = cup.map_or(par, |k| k.to_par);
            if s.h.duel.map_or(par < 0, |d| d.up > 0) { hue(0xFF8A7F) } else { Color::WHITE }
        };
        p.commands_mut().entity(e).insert(Tint(ink));
        if !solo {
            // Whoever is ready may play first.
            p.spawn((row(0.0), When(|s| s.h.lets))).with_children(|p| {
                knob(p, t, Icon::Swap, t.touch(36.0), Tap::Act(Act::Let(1)));
            });
        }
    });
    if t.tall && !ranges {
        ready(p);
    }
    clock(p, t, |s| s.h.left.is_some() && !(s.t.tall && (s.real() || talks(s))));
    if sport.is_some() {
        sheet(p, t, round.players.len());
    } else {
        range(p, t);
    }
    helped(p, t);
    // The marks to beat, on the tee.
    p.spawn((
        Node { padding: UiRect::axes(px(12), px(6)), border_radius: super::kit::round(18.0), ..row(8.0) },
        glass(),
        When(|s| {
            let on =
                s.h.stage == Stage::Aim && s.h.strokes == 0 && (s.h.here != default() || s.h.small.is_some()) && !on_range(s);
            on && !talks(s) && !(s.t.tall && s.real())
        }),
    ))
    .with_children(|p| {
        icon(p, t, Icon::Star, 18.0, hue(SUN));
        live(p, t, BODY, Face::Bold, Color::WHITE, |s| {
            if let Some(small) = &s.h.small {
                return small.clone();
            }
            let score = s.h.here.score.map(|v| format!("Best {v}"));
            let drive = s.h.here.drive.map(|d| format!("Drive {}", s.far(d)));
            [score, drive].into_iter().flatten().collect::<Vec<_>>().join("  \u{b7}  ")
        });
    });
}

fn wind(p: &mut Kids, t: &Theme, edge: f32, low: f32) {
    p.spawn((
        pinned(if t.tall {
            // The button first, then the wind under it.
            let down = Node { flex_direction: FlexDirection::ColumnReverse, align_items: AlignItems::Center, ..col(8.0) };
            Node { right: px(edge), top: px(low), ..down }
        } else {
            Node { right: px(edge), top: px(low), align_items: AlignItems::Start, ..row(10.0) }
        }),
        Firm,
        When(|s| s.h.watches || !matches!(s.h.stage, Stage::Loading | Stage::Flyover | Stage::HoleOver)),
    ))
    .with_children(|p| {
        p.spawn((
            Node { align_items: AlignItems::Center, ..col(4.0) },
            When(|s| !s.h.putting && s.h.club != Some(Club::Putter) && !feast(s)),
        ))
        .with_children(|p| {
            p.spawn((ImageNode { image: t.dial.clone(), ..default() }, Node { width: px(78), height: px(78), ..default() }))
                .with_children(|p| {
                    p.spawn((
                        ImageNode { image: t.needle.clone(), color: hue(SUN), ..default() },
                        Node { width: px(78), height: px(78), ..default() },
                        UiTransform::default(),
                        Turn(|s| s.h.wind_turn as f32),
                        When(|s| s.h.wind > 0.25),
                    ));
                });
            let word = |s: &See| if s.h.wind < 0.25 { "Calm".into() } else { s.u().speed(s.h.wind) };
            let e = live(p, t, if t.tall { BODY / t.text.max(1.0) } else { BODY }, Face::Heavy, Color::WHITE, word);
            p.commands_mut().entity(e).insert(When(|s| !s.r.bare()));
            // Upright the numbers of a shot are right below.
            let far = if t.tall {
                25.0 / t.text.max(1.0)
            } else if t.small {
                27.0
            } else {
                40.0
            };
            let e = live(p, t, far, Face::Heavy, Color::WHITE, word);
            p.commands_mut().entity(e).insert((When(|s| s.r.bare()), TextLayout::no_wrap()));
        });
        knob(p, t, Icon::Menu, if t.tall { 60.0 } else { 54.0 }, Tap::Act(Act::Pause));
    });
}

/// The last shot may be hit again, and there is a button for it. In practice it is on the pause page.
fn again(s: &See) -> bool {
    let all = s.r.plan.mode == Mode::Stroke && s.r.plan.house.again == Again::Everybody;
    s.h.again && (s.real() || all)
}

fn side(p: &mut Kids, t: &Theme, edge: f32, low: f32) {
    let top = low + if t.small { 112.0 } else { 150.0 } + (t.text - 1.0).max(0.0) * 45.0;
    let place = if t.tall {
        // Above the ball for the curve, where a thumb gets to.
        Node { right: px(edge), bottom: px(low + 166.0), align_items: AlignItems::End, ..col(8.0) }
    } else {
        Node { right: px(edge), top: px(top), align_items: AlignItems::End, ..col(10.0) }
    };
    // Upright a left-handed golfer stands on that side: they change over, above the club.
    let over = Place(|s| {
        let to = match (s.t.tall, far(s)) {
            // Above the large numbers.
            (true, true) => Val2::px(0.0, -90.0),
            (true, _) if s.me.settings.left_handed => Val2::px(2.0 * s.t.edge + 60.0 - s.t.size.x, -84.0),
            _ => Val2::ZERO,
        };
        UiTransform::from_translation(to)
    });
    p.spawn((pinned(place), Firm, When(|s| s.h.stage == Stage::Aim), UiTransform::default(), over)).with_children(|p| {
        let one = |p: &mut Kids, i, s: &str, tap, w: fn(&See) -> bool| {
            p.spawn((Node { ..row(9.0) }, When(w))).with_children(|p| {
                if !t.small && !t.tall {
                    super::kit::over(p, t, s, SMALL, Face::Bold, Color::WHITE);
                }
                knob(p, t, i, if t.tall { 60.0 } else { 50.0 }, tap);
            });
        };
        one(p, Icon::Bulb, "Caddie", Tap::Act(Act::Suggest), |s| !s.h.putting && !s.h.alone);
        one(p, Icon::Eye, "View", Tap::Act(Act::View), |_| true);
        // Upright there is no height for it beside the two that put ball and flag.
        one(p, Icon::Replay, "Mulligan", Tap::Act(Act::Mulligan), |s| again(s) && !(s.t.tall && s.h.puts && s.h.above));
        one(p, Icon::Putter, "Preview", Tap::Act(Act::Preview), |s| {
            s.aiming() && s.h.putting && s.h.previews > 0 && !s.real() && !s.h.alone
        });
        one(p, Icon::Grid, "Slope", Tap::Act(Act::Grid), |s| s.h.lie == Surface::Green && !s.h.alone);
        // From above, with the mark where one of them is to go.
        // A phone held sideways has no height left for one below the other.
        let two = if t.small && !t.tall { row(8.0) } else { Node { align_items: AlignItems::End, ..col(10.0) } };
        p.spawn((two, When(|s| s.h.puts && s.h.above))).with_children(|p| {
            for (label, what) in [("Ball here", put::Place::Ball), ("Flag here", put::Place::Flag)] {
                if t.tall {
                    lines(p, t, 72.0, label.replacen(' ', "\n", 1), Tap::Act(Act::Put(what)));
                } else {
                    button(p, t, Style::Light, None, label, Tap::Act(Act::Put(what)));
                }
            }
        });
        if !t.tall {
            // Seen from far away the numbers are there, and it goes to the other side.
            p.spawn((row(0.0), When(|s| !s.r.bare()))).with_children(|p| drops(p, t, Stage::Aim));
        }
    });
}

/// Upright: two short lines beside the other buttons.
fn lines(p: &mut Kids, t: &Theme, wide: f32, label: String, tap: Tap) {
    let n = Node { width: px(wide), min_height: px(60), justify_content: JustifyContent::Center, ..row(0.0) };
    pad(p, Style::Light, n, tap, |p| {
        let e = text(p, t, label, SMALL, Face::Bold, hue(INK));
        p.commands_mut().entity(e).insert(TextLayout::justify(Justify::Center));
    });
}

/// After a ball in the water there are two places to go on from.
fn drops(p: &mut Kids, t: &Theme, at: Stage) {
    let on: [fn(&See) -> bool; 2] = match at {
        Stage::Aim => [|s| s.h.drop == Some(true), |s| s.h.drop == Some(false)],
        _ => [|s| s.h.stage == Stage::Rest && s.h.drop == Some(true), |s| s.h.stage == Stage::Rest && s.h.drop == Some(false)],
    };
    for (label, on) in ["Drop past the water", "Drop before the water"].into_iter().zip(on) {
        p.spawn((Node { ..row(0.0) }, When(on))).with_children(|p| {
            if t.tall {
                lines(p, t, 118.0, label.replacen(" the", "\nthe", 1), Tap::Act(Act::Drop));
            } else {
                button(p, t, Style::Light, None, label, Tap::Act(Act::Drop));
            }
        });
    }
}

fn lie_ink(s: Surface) -> u32 {
    match s {
        Surface::Tee | Surface::Fairway => 0x8ED04B,
        Surface::Green => 0xC4F07A,
        Surface::Sand | Surface::Beach | Surface::Waste => 0xF3DDA6,
        Surface::Water => 0x2E8BFF,
        Surface::Path => 0xD8D0BE,
        _ => 0x3F8A3A,
    }
}

fn club_icon(c: Club) -> Icon {
    match c {
        Club::Putter => Icon::Putter,
        Club::Hybrid4 => Icon::Hybrid,
        c if c.is_wood() => Icon::Wood,
        c if c.is_wedge() => Icon::Wedge,
        _ => Icon::Iron,
    }
}

/// Upright: the kind of shot, the club and its arrows below each other, as large as a thumb.
fn club_tall(p: &mut Kids, t: &Theme, edge: f32, low: f32) {
    p.spawn((
        pinned(Node { left: px(edge), bottom: px(low), width: px(CLUB), ..col(8.0) }),
        Firm,
        When(|s| s.aiming() && !far(s)),
        UiTransform::default(),
        // The meter may want this side.
        Place(|s| {
            let on = s.me.settings.meter == MeterSide::Left;
            UiTransform::from_translation(Val2::px(if on { GAUGE + GAP } else { 0.0 }, 0.0))
        }),
    ))
    .with_children(|p| {
        p.spawn(Node { align_items: AlignItems::Stretch, ..row(8.0) }).with_children(|p| {
            let flat = Node {
                min_height: px(60),
                flex_grow: 1.0,
                padding: UiRect::axes(px(10), px(7)),
                justify_content: JustifyContent::Center,
                border_radius: round(18.0),
                ..row(8.0)
            };
            p.spawn((
                flat.clone(),
                glass(),
                Press { tap: Tap::Act(Act::Kind), grow: 1.03 },
                UiTransform::default(),
                When(has_kinds),
            ))
            .with_children(|p| {
                icon(p, t, Icon::Replay, 16.0, hue(SUN));
                live(p, t, BODY, Face::Bold, Color::WHITE, |s| match s.h.drop {
                    Some(_) => s.h.kind.name().into(),
                    None => format!("{} shot", s.h.kind.name()),
                });
            });
            p.spawn((
                flat,
                slope(WHITE, 0xF2F4F8),
                Press { tap: Tap::Act(Act::Drop), grow: 1.03 },
                UiTransform::default(),
                When(|s| s.h.stage == Stage::Aim && s.h.drop.is_some()),
            ))
            .with_children(|p| {
                let e = text(p, t, "", SMALL, Face::Bold, hue(INK));
                p.commands_mut().entity(e).insert(Words(|s| match s.h.drop {
                    Some(true) => "Drop past the water".into(),
                    _ => "Drop before the water".into(),
                }));
            });
        });
        p.spawn((Node { padding: UiRect::axes(px(11), px(9)), border_radius: round(20.0), ..col(1.0) }, glass(), Solid))
            .with_children(|p| {
                let e = live(p, t, SMALL, Face::Semi, fade(WHITE, DIM), |s| {
                    if s.h.advice { "Suggested:" } else { "Your choice:" }.into()
                });
                p.commands_mut().entity(e).insert(When(|s| s.real() && !s.h.putting));
                let e = live(p, t, 22.0 / t.text.max(1.0), Face::Slant, Color::WHITE, |s| {
                    s.h.club.map_or(String::new(), |c| c.name().into())
                });
                p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                live(p, t, BODY, Face::Semi, fade(WHITE, 0.88), |s| {
                    if s.h.putting { s.u().putt(s.h.to_pin) } else { format!("{} carry", s.far(s.h.carry)) }
                });
                p.spawn(row(7.0)).with_children(|p| {
                    p.spawn((
                        Node { width: px(12), height: px(12), border_radius: round(6.0), flex_shrink: 0.0, ..default() },
                        BackgroundColor(Color::WHITE),
                        Tint(|s| hue(lie_ink(s.h.lie))),
                    ));
                    live(p, t, SMALL, Face::Bold, Color::WHITE, lie_words);
                });
                let e = live(p, t, SMALL, Face::Semi, fade(WHITE, 0.88), slope_words);
                p.commands_mut().entity(e).insert(When(|s| !slope_words(s).is_empty()));
            });
        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(8.0) }).with_children(|p| {
            let arrow = |p: &mut Kids, i, by| {
                let n = Node {
                    width: px((CLUB - 8.0) * 0.5),
                    height: px(60),
                    justify_content: JustifyContent::Center,
                    border_radius: round(20.0),
                    ..row(0.0)
                };
                p.spawn((n, glass(), Press { tap: Tap::Act(Act::Club(by)), grow: 1.03 }, UiTransform::default()))
                    .with_children(|p| _ = icon(p, t, i, 28.0, Color::WHITE));
            };
            arrow(p, Icon::Left, -1);
            arrow(p, Icon::Right, 1);
        });
    });
}

fn has_kinds(s: &See) -> bool {
    s.h.stage == Stage::Aim && !s.h.putting && !s.real() && s.h.kind.next(s.h.club.unwrap_or(Club::Driver)) != s.h.kind
}

fn lie_words(s: &See) -> String {
    let lost = (1.0 - s.h.lie_keeps) * 100.0;
    let name = s.h.lie.label().to_string();
    if lost > 1.0 { format!("{name}  \u{2212}{lost:.0}%") } else { name }
}

fn club(p: &mut Kids, t: &Theme, edge: f32, low: f32) {
    if t.tall {
        return club_tall(p, t, edge, low);
    }
    p.spawn((
        pinned(Node { left: px(edge), bottom: px(low), align_items: AlignItems::Start, ..col(9.0) }),
        Firm,
        When(|s| s.aiming() && !s.r.bare()),
    ))
    .with_children(|p| {
        // Lie, and the slope over it: beside it they would lie over the golfer's feet.
        let up = Node { flex_direction: FlexDirection::ColumnReverse, align_items: AlignItems::Start, ..col(6.0) };
        p.spawn(up).with_children(|p| {
            p.spawn((Node { padding: UiRect::axes(px(12), px(6)), border_radius: round(18.0), ..row(8.0) }, glass()))
                .with_children(|p| {
                    p.spawn((
                        Node {
                            width: px(16),
                            height: px(16),
                            border_radius: round(8.0),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BorderColor::all(Color::WHITE),
                        BackgroundColor(Color::WHITE),
                        Tint(|s| hue(lie_ink(s.h.lie))),
                    ));
                    live(p, t, SMALL, Face::Bold, Color::WHITE, lie_words);
                });
            p.spawn((
                Node { padding: UiRect::axes(px(12), px(6)), border_radius: round(18.0), ..row(8.0) },
                glass(),
                When(|s| !slope_words(s).is_empty()),
            ))
            .with_children(|p| {
                live(p, t, SMALL, Face::Bold, Color::WHITE, slope_words);
            });
        });
        // The kind of shot: a press takes the next one.
        p.spawn((
            Node { padding: UiRect::axes(px(12), px(7)), border_radius: round(18.0), ..row(8.0) },
            glass(),
            Solid,
            Press { tap: Tap::Act(Act::Kind), grow: 1.05 },
            UiTransform::default(),
            When(has_kinds),
        ))
        .with_children(|p| {
            icon(p, t, Icon::Replay, 15.0, hue(SUN));
            live(p, t, SMALL, Face::Bold, Color::WHITE, |s| format!("{} shot", s.h.kind.name()));
        });
        // Club.
        p.spawn(Node { ..row(8.0) }).with_children(|p| {
            knob(p, t, Icon::Left, 48.0, Tap::Act(Act::Club(-1)));
            p.spawn((
                Node {
                    padding: UiRect { left: px(8), right: px(20), top: px(8), bottom: px(8) },
                    min_width: px(if t.small { 176.0 } else { 206.0 }),
                    border_radius: round(24.0),
                    ..row(13.0)
                },
                glass(),
                Solid,
            ))
            .with_children(|p| {
                p.spawn((
                    Node {
                        width: px(62),
                        height: px(62),
                        justify_content: JustifyContent::Center,
                        border_radius: round(18.0),
                        ..row(0.0)
                    },
                    slope(0xFFD75E, 0xFFB51F),
                ))
                .with_children(|p| {
                    let e = icon(p, t, Icon::Wood, 40.0, hue(INK));
                    p.commands_mut().entity(e).insert(Glyph(|s| club_icon(s.h.club.unwrap_or(Club::Driver))));
                });
                p.spawn(col(1.0)).with_children(|p| {
                    // A real player takes any club. This one is only advice.
                    let e = live(p, t, SMALL, Face::Semi, fade(WHITE, DIM), |s| {
                        if s.h.advice { "Suggested:" } else { "Your choice:" }.into()
                    });
                    p.commands_mut().entity(e).insert(When(|s| s.real() && !s.h.putting));
                    live(p, t, 25.0, Face::Slant, Color::WHITE, |s| s.h.club.map_or(String::new(), |c| c.name().into()));
                    live(p, t, BODY, Face::Semi, fade(WHITE, 0.85), |s| {
                        if s.h.putting { s.u().putt(s.h.to_pin) } else { format!("{} carry", s.far(s.h.carry)) }
                    });
                });
            });
            knob(p, t, Icon::Right, 48.0, Tap::Act(Act::Club(1)));
        });
    });
}

fn slope_words(s: &See) -> String {
    if s.h.putting && s.h.alone {
        return String::new();
    }
    if s.h.putting {
        let b = s.h.putt_break;
        let rise = s.h.putt_rise;
        let mut v = Vec::new();
        if b.abs() >= 0.5 {
            // The ball drifts to the low side, so aim to the high side.
            v.push(format!(
                "Breaks {:.0} cup{} {}",
                b.abs(),
                if b.abs() < 1.5 { "" } else { "s" },
                if b > 0.0 { "right" } else { "left" }
            ));
        }
        if rise.abs() >= 2.0 {
            let much =
                if s.u() == Units::Yards { format!("{:.0} in", rise.abs() / 2.54) } else { format!("{:.0} cm", rise.abs()) };
            v.push(format!("{} {much}", if rise > 0.0 { "uphill" } else { "downhill" }));
        }
        let mut out = v.join(", ");
        if out.is_empty() {
            return "Straight and flat".into();
        }
        out[..1].make_ascii_uppercase();
        return out;
    }
    at_the_feet(s.h.slope, s.me.settings.left_handed)
}

/// The slope at the ball for somebody who hits from the right or the left side of it.
fn at_the_feet((up, side): (f64, f64), left: bool) -> String {
    let side = if left { -side } else { side };
    let mut v = Vec::new();
    if up.abs() >= 1.5 {
        v.push(format!("{} {:.0}\u{b0}", if up > 0.0 { "Uphill" } else { "Downhill" }, up.abs()));
    }
    if side.abs() >= 1.5 {
        v.push(if side > 0.0 { "Ball above feet".into() } else { "Ball below feet".into() });
    }
    v.join("  \u{b7}  ")
}

/// Tags keep clear of it.
#[derive(Component)]
pub struct Firm;

const WAYS: [Vec2; 4] = [Vec2::NEG_X, Vec2::X, Vec2::NEG_Y, Vec2::Y];

/// How far `tag` has to go one way until it is clear of everything. None if that leads out of `room`.
fn clear(tag: Rect, blocks: &[Rect], way: Vec2, room: Rect) -> Option<Vec2> {
    let mut off = Vec2::ZERO;
    for _ in 0..12 {
        let now = Rect { min: tag.min + off, max: tag.max + off };
        let Some(b) = blocks.iter().find(|b| !now.intersect(**b).is_empty()) else {
            return (off == Vec2::ZERO || room.contains(now.min) && room.contains(now.max)).then_some(off);
        };
        let far = (b.max - now.min) * way.max(Vec2::ZERO) + (now.max - b.min) * (-way).max(Vec2::ZERO);
        off += way * (far.max_element() + 0.5);
    }
    None
}

/// Tags in view and what they keep clear of, in the measure of the interface.
#[cfg(test)]
pub fn tags(w: &mut World) -> (Vec<Rect>, Vec<Rect>) {
    let place = |(n, g): (&ComputedNode, &UiGlobalTransform)| {
        Rect::from_center_size(g.translation * n.inverse_scale_factor, n.size * n.inverse_scale_factor)
    };
    let mut all = w.query_filtered::<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<Drift>>();
    let tags = all.iter(w).filter(|t| t.2.get()).map(|t| place((t.0, t.1))).collect();
    let mut firm = w.query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Firm>>();
    (tags, firm.iter(w).filter(|f| !f.0.is_empty()).map(place).collect())
}

/// What is said and the word after a strike, as large as they are drawn, in the measure of the interface.
#[cfg(test)]
pub fn said(w: &mut World) -> [Option<Rect>; 2] {
    let mut all = w.query::<(&Aside, &Children, Has<PopText>)>();
    let rows: Vec<_> = all.iter(w).map(|(_, k, word)| (k[0], word)).collect();
    [false, true].map(|word| {
        // Whoever speaks and the lesson have a row each, and one of them is there.
        rows.iter().filter(|r| r.1 == word).find_map(|r| {
            let (n, g) = (w.get::<ComputedNode>(r.0)?, w.get::<UiGlobalTransform>(r.0)?);
            let k = n.inverse_scale_factor;
            let shown = g.to_scale_angle_translation().0 * n.size * k;
            (shown.min_element() > 1.0).then(|| Rect::from_center_size(g.translation * k, shown))
        })
    })
}

const NAMES: u8 = 10;

/// How a tag gives way. It stays on its side for as long as it needs one.
#[derive(Component, Default)]
struct Drift {
    /// From [`NAMES`] on they are names of clubs, which say nothing far from their balls.
    order: u8,
    way: Option<usize>,
    off: Vec2,
    /// Too far from its point to say anything about it.
    lost: bool,
}

impl Drift {
    fn aim(&mut self, tag: Rect, blocks: &[Rect], room: Rect) -> Option<Vec2> {
        let [left, right, up, down] = WAYS.map(|w| clear(tag, blocks, w, room));
        // Under something wide and over the golfer: down first, then to a side.
        let bent = |side: Vec2| {
            if left == Some(Vec2::ZERO) {
                return left;
            }
            let steps = blocks.iter().map(|b| Vec2::Y * (b.max.y - tag.min.y + 0.5)).filter(|d| d.y > 0.0);
            let turn = |d: Vec2| Some(d + clear(Rect { min: tag.min + d, max: tag.max + d }, blocks, side, room)?);
            let fits = |o: &Vec2| room.contains(tag.min + *o) && room.contains(tag.max + *o);
            steps.filter_map(turn).filter(fits).min_by(|a, b| a.length().total_cmp(&b.length()))
        };
        let ways = [left, right, up, down, bent(Vec2::NEG_X), bent(Vec2::X)];
        // Not into a corner where the next wave of an arm would drive it out again.
        let tight =
            |o: Vec2| room.width() > 600.0 && o != Vec2::ZERO && (tag.min.x + o.x < 150.0 || tag.max.x + o.x > room.max.x - 80.0);
        // Nor down to the feet of the golfer, where it says nothing about the flag.
        let deep = |o: Vec2| o.y > 100.0 && tag.max.y + o.y > room.max.y * 0.62;
        let cost = |i: usize| {
            ways[i].map(|o| {
                let bad = [tight(o), deep(o)].into_iter().filter(|b| *b).count() as f32;
                o.length() * [1.0, 1.0, 1.1, 1.3, 1.6, 1.6][i] + 200.0 * bad
            })
        };
        let best = (0..6).filter(|i| cost(*i).is_some()).min_by(|a, b| cost(*a).partial_cmp(&cost(*b)).unwrap());
        let stays =
            self.way.filter(|w| ways[*w].is_some_and(|o| o != Vec2::ZERO && o.length() < room.width() * 0.35 && !deep(o)));
        let way = stays.or(best)?;
        let to = ways[way].unwrap_or_default();
        self.way = (to != Vec2::ZERO).then_some(way);
        Some(to)
    }
}

const GAUGE: f32 = 80.0;
/// Upright the club, the meter and the ball for the curve stand side by side in the lower part.
const CLUB: f32 = 192.0;
const GAP: f32 = 10.0;

/// Stands before the golfer, on the other side for the left-handed, or where the player wants it.
#[derive(Component)]
struct Beside {
    middle: f32,
    off: f32,
    low: [f32; 2],
}

impl Beside {
    /// How far right of the middle its left edge is, and how far up from the lower edge.
    fn at(&self, s: &See) -> (f32, f32) {
        let left = s.me.settings.left_handed;
        if s.t.tall {
            let (half, edge) = (s.t.size.x * 0.5, s.t.edge);
            let x = match s.me.settings.meter {
                MeterSide::Left => edge - half,
                MeterSide::Right => half - edge - GAUGE,
                MeterSide::Hand => edge + CLUB + GAP - half,
            };
            return (x, low(s.t));
        }
        match column(s) {
            None => (self.middle + if left { -self.off - GAUGE } else { self.off }, self.low[left as usize]),
            Some(right) => {
                // Past the buttons and tags at the edge.
                let x = s.t.edge + if s.t.small { 122.0 } else { 150.0 };
                let half = s.t.size.x * 0.5;
                (if right { half - x - GAUGE } else { x - half }, if s.t.small { 142.0 } else { 236.0 })
            }
        }
    }
}

/// On the side where the golfer stands the meter keeps to the edge. Whether that is the right one.
fn column(s: &See) -> Option<bool> {
    match (s.me.settings.meter, s.me.settings.left_handed) {
        (MeterSide::Left, false) => Some(false),
        (MeterSide::Right, true) => Some(true),
        _ => None,
    }
}

/// How long the meter is.
fn span(s: &See) -> f32 {
    if s.t.tall {
        return 150.0;
    }
    match (s.t.small, column(s)) {
        (true, Some(_)) => 116.0,
        (true, None) => 184.0,
        _ => 250.0,
    }
}

/// The other way round for the left-handed, and this much further right.
#[derive(Component)]
struct Flip(f32);

/// Moved and turned, but nothing around it is laid out again.
#[derive(Component)]
struct Place(fn(&See) -> UiTransform);

/// As long as the meter.
#[derive(Component)]
struct Span;

/// Down for power, up to strike. The ball in it goes where the thumb goes.
fn gauge(p: &mut Kids, t: &Theme) {
    const WIDE: f32 = 40.0;
    const BALL: f32 = 34.0;
    p.spawn((
        pinned(Node {
            left: percent(50),
            // Beside the golfer, who stands in the middle of the whole screen.
            width: px(GAUGE),
            align_items: AlignItems::Center,
            ..col(8.0)
        }),
        When(|s| (s.aiming() && !s.h.by_club) || s.h.way_up.is_some() && !s.h.paused),
        Beside {
            middle: (t.rim.right - t.rim.left) * 0.5,
            off: if t.small { 90.0 } else { 126.0 },
            // On a small screen a long name of a club reaches under it on the left.
            low: if t.small { [50.0, 86.0] } else { [94.0; 2] },
        },
        Firm,
    ))
    .with_children(|p| {
        let e = live(p, t, LEAD, Face::Slant, Color::WHITE, |s| {
            let own = s.h.power > 0.02 || s.h.way_up.is_some() || s.h.alone;
            let v = if own { s.h.power } else { s.h.guide };
            format!("{:.0}%", v * 100.0)
        });
        p.commands_mut().entity(e).insert(Tint(|s| if boosted(s) { hue(0xFF8A7F) } else { Color::WHITE }));
        p.spawn((
            Node {
                width: px(WIDE),
                height: px(184),
                border_radius: round(WIDE * 0.5),
                // Room for the ball at rest.
                margin: UiRect::top(px(9)),
                border: UiRect::all(px(3)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            glass(),
            Span,
        ))
        .with_children(|p| {
            let fill = |top: bool| Node {
                left: px(0),
                right: px(0),
                top: if top { px(0) } else { auto() },
                bottom: if top { auto() } else { px(0) },
                border_radius: if top { round(16.0) } else { BorderRadius::bottom(px(17)) },
                ..default()
            };
            // Held at the end, the boost loads.
            p.spawn((
                pinned(Node { height: percent(13), ..fill(false) }),
                BackgroundColor(Color::NONE),
                Tint(|s| {
                    if s.h.putting || s.h.kind != ShotKind::Full {
                        Color::NONE
                    } else {
                        fade(0xFF3B30, 0.30 + 0.70 * s.h.heat as f32)
                    }
                }),
            ));
            p.spawn((pinned(fill(true)), slope(0xFFE08A, 0xFFB51F), Tall(|s| s.h.pull as f32), When(|s| !boosted(s))));
            p.spawn((pinned(fill(true)), slope(0xFF8A5C, 0xFF2D2D), Tall(|s| s.h.pull as f32), When(boosted)));
            for q in [25, 50, 75] {
                p.spawn((
                    pinned(Node { left: px(6), right: px(6), height: px(2), top: percent(q), ..default() }),
                    BackgroundColor(fade(WHITE, 0.35)),
                ));
            }
            // Deepest pull.
            p.spawn((
                pinned(Node { left: px(-4), right: px(-4), top: px(0), border: UiRect::bottom(px(4)), ..default() }),
                BorderColor::all(Color::WHITE),
                Tall(|s| s.h.power as f32),
                When(|s| s.h.power > 0.02),
            ));
            // The way up, straight or with a slant.
            p.spawn((
                pinned(Node { width: px(5), top: px(0), bottom: px(0), border_radius: round(3.0), ..default() }),
                BackgroundColor(Color::WHITE),
                Tint(|s| match s.h.way_up {
                    Some((line, _)) if line.abs() < 3.0 => hue(s.t.good()),
                    Some((line, _)) if line.abs() < 12.0 => hue(SUN),
                    _ => hue(CORAL),
                }),
                UiTransform::default(),
                Place(|s| {
                    let a = s.h.way_up.map_or(0.0, |w| w.0 as f32).clamp(-28.0, 28.0).to_radians();
                    UiTransform { rotation: Rot2::radians(a), translation: Val2::px(a.sin() * span(s) * 0.5, 0.0), ..default() }
                }),
                When(|s| s.h.way_up.is_some()),
            ));
            // Target.
            p.spawn((
                pinned(Node { left: px(-25), right: px(-4), top: px(0), border: UiRect::bottom(px(5)), ..default() }),
                UiTransform::default(),
                Flip(21.0),
                BorderColor::all(hue(SUN)),
                Tall(|s| s.h.guide as f32),
                When(|s| s.h.way_up.is_none() && !s.h.alone),
            ))
            .with_children(|p| {
                p.spawn((
                    pinned(Node { left: px(-18), bottom: px(-15), width: px(24), height: px(24), ..default() }),
                    ImageNode { image: t.icons.get(&Icon::Play).cloned().unwrap_or_default(), color: hue(SUN), ..default() },
                ));
            });
            // The ball goes with the thumb.
            p.spawn((
                pinned(Node { width: px(BALL), height: px(BALL), top: px(-BALL * 0.5), ..default() }),
                ImageNode { image: t.ball.clone(), ..default() },
                UiTransform::default(),
                Place(|s| {
                    let x = (s.h.slant as f32).clamp(-0.35, 0.35) * span(s);
                    // Down and up twice, as the stick should go.
                    let t = 1.0 - s.h.nudge / crate::play::NUDGED;
                    let show = if s.h.nudge > 0.0 { 0.6 * (t * std::f32::consts::TAU).sin().powi(2) } else { 0.0 };
                    UiTransform::from_translation(Val2::px(x, (s.h.pull as f32).max(show) * span(s)))
                }),
                When(|s| s.h.way_up.is_none()),
            ));
        });
        p.spawn((
            Node {
                padding: UiRect::axes(px(12), px(5)),
                margin: UiRect::top(px(10)),
                border_radius: round(16.0),
                flex_shrink: 0.0,
                ..row(6.0)
            },
            glass(),
        ))
        .with_children(|p| {
            let e = icon(p, t, Icon::Down, 15.0, Color::WHITE);
            p.commands_mut().entity(e).insert(When(|s| s.h.stage == Stage::Aim && !s.h.typed));
            let e = live(p, t, SMALL, Face::Bold, Color::WHITE, |s| {
                match s.h.stage {
                    _ if s.h.way_up.is_some() => bent(s),
                    Stage::Aim if s.h.nudge > 0.0 => "Left stick",
                    Stage::Aim if s.h.above => "Move",
                    Stage::Aim if s.h.typed => "Space",
                    Stage::Aim if s.me.settings.with == Scheme::Clicks => "Press",
                    Stage::Aim => "Pull",
                    _ if s.h.bar == Some(true) => "At the top",
                    _ if s.h.bar == Some(false) => "At the mark",
                    _ if boosted(s) => "Boost! Up",
                    _ if s.h.taps > 0 => return format!("Boost {} of 3", s.h.taps),
                    _ if s.h.heat > 0.0 => "Up, or hold",
                    _ if s.me.settings.with == Scheme::Clicks => "At the top",
                    _ => "Flick up",
                }
                .into()
            });
            p.commands_mut().entity(e).insert(TextLayout::no_wrap());
        });
    });
}

/// What the slant of the way up makes of the shot. A power that was not enough for the target, or too much, comes first.
fn bent(s: &See) -> &'static str {
    match s.h.power / s.h.guide.max(0.05) {
        _ if s.h.alone => {}
        k if k < 0.9 => return "Too soft",
        k if k > 1.12 => return "Too hard",
        _ => {}
    }
    let line = s.h.way_up.map_or(0.0, |w| w.0);
    let draw = (line > 0.0) != s.me.settings.left_handed;
    match (line.abs(), draw) {
        (v, _) if v < 3.0 || s.h.putting => "Straight",
        (v, _) if v > 12.0 => "Too much",
        (_, true) => "Draw",
        _ => "Fade",
    }
}

fn boosted(s: &See) -> bool {
    s.h.heat >= 1.0 || s.h.way_up.is_some_and(|w| w.1)
}

/// Upright: how wide the spin in the air is, and the button on the other side.
const SPIN: f32 = 96.0 + 9.0 + 12.0;
const NEXT: f32 = 60.0;

/// The spin in the air: how the ball was turned, and what is left for this shot.
fn twist(p: &mut Kids, t: &Theme, edge: f32, low: f32) {
    let d = if t.small { 74.0 } else { 96.0 };
    p.spawn((
        pinned(Node { left: px(edge), bottom: px(low), align_items: AlignItems::Start, ..col(7.0) }),
        Firm,
        When(|s| s.h.stage == Stage::Flight && s.h.twist.is_some()),
    ))
    .with_children(|p| {
        live(p, t, SMALL, Face::Bold, Color::WHITE, |s| {
            match s.h.twist {
                // With a controller the line at the bottom says how.
                Some((_, left)) if left > 0.02 && s.t.foot > 0.0 => "Spin in the air",
                Some((_, left)) if left > 0.02 && s.h.typed => "Arrow keys: spin",
                Some((_, left)) if left > 0.02 => "Swipe to spin",
                _ => "No spin left",
            }
            .into()
        });
        p.spawn(row(9.0)).with_children(|p| {
            // Four ways to swipe. It is no ball, or it would look like the one for the curve before the shot.
            p.spawn((
                Node { width: px(d), height: px(d), border_radius: round(d), border: UiRect::all(px(2)), ..default() },
                glass(),
            ))
            .with_children(|p| {
                let (size, mid) = (d * 0.26, d * 0.37 - 2.0);
                for (i, x, y) in [(Icon::Up, 0.0, -1.0), (Icon::Down, 0.0, 1.0), (Icon::Left, -1.0, 0.0), (Icon::Right, 1.0, 0.0)]
                {
                    let (left, top) = (px(mid + x * d * 0.33), px(mid + y * d * 0.33));
                    p.spawn((
                        pinned(Node { width: px(size), height: px(size), left, top, ..default() }),
                        ImageNode { image: t.icons.get(&i).cloned().unwrap_or_default(), color: fade(WHITE, 0.75), ..default() },
                    ));
                }
                dot(p, d - 4.0, SUN, |s| s.h.twist.map_or(Vec2::ZERO, |w| w.0.as_vec2()));
            });
            p.spawn((
                Node {
                    width: px(SPIN - 105.0),
                    height: px(d),
                    border_radius: round(6.0),
                    border: UiRect::all(px(2)),
                    ..default()
                },
                glass(),
            ))
            .with_children(|p| {
                p.spawn((
                    pinned(Node { left: px(0), right: px(0), bottom: px(0), border_radius: round(4.0), ..default() }),
                    slope(0xFFE08A, 0xFFB51F),
                    Tall(|s| s.h.twist.map_or(0.0, |w| w.1 as f32)),
                ));
            });
        });
    });
}

/// The mark on a ball.
fn dot(p: &mut Kids, d: f32, ink: u32, at: fn(&See) -> Vec2) {
    p.spawn((
        pinned(Node {
            width: px(22),
            height: px(22),
            left: px(d * 0.5 - 11.0),
            top: px(d * 0.5 - 11.0),
            border_radius: round(11.0),
            border: UiRect::all(px(3)),
            ..default()
        }),
        BackgroundColor(hue(ink)),
        BorderColor::all(Color::WHITE),
        BoxShadow::new(fade(INK, 0.4), px(0), px(2), px(0), px(5)),
        UiTransform::default(),
        Dot(d * 0.42, at),
    ));
}

/// Which way the ball should curve, and whether it flies high and stops or low and runs.
fn spin(p: &mut Kids, t: &Theme, edge: f32, low: f32) {
    let d = if t.small { 88.0 } else { 104.0 };
    let mut all = p.spawn((
        // Beside the corner where one goes on: who presses there once more than needed bends no shot.
        pinned(Node {
            right: px(edge + if t.tall { 0.0 } else { CORNER }),
            bottom: px(low),
            align_items: AlignItems::Center,
            ..col(7.0)
        }),
        Firm,
        // Upright there is no room beside it, so the ball comes a moment later.
        When(|s| s.aiming() && !s.h.putting && !s.real() && !(s.t.tall && s.h.fresh)),
    ));
    if t.tall {
        let place = |s: &See| {
            let on = s.me.settings.meter == MeterSide::Right;
            // The arrow at the meter points from this side.
            UiTransform::from_translation(Val2::px(if on { -GAUGE - GAP - 16.0 } else { 0.0 }, 0.0))
        };
        all.insert((UiTransform::default(), Place(place)));
    }
    all.with_children(|p| {
        let e = live(p, t, SMALL, Face::Bold, Color::WHITE, |s| {
            let mut v = Vec::new();
            if s.h.shape.abs() > 0.04 {
                v.push(if (s.h.shape > 0.0) != s.me.settings.left_handed { "Fade" } else { "Draw" });
            }
            if s.h.spin.abs() > 0.04 {
                v.push(if s.h.spin > 0.0 { "High" } else { "Low" });
            }
            match v.is_empty() {
                true if s.t.tall => "Curve,\nheight".into(),
                true => "Curve and height".into(),
                _ => v.join(", "),
            }
        });
        p.commands_mut().entity(e).insert(TextLayout::justify(Justify::Center));
        p.spawn((
            ImageNode { image: t.ball.clone(), ..default() },
            Node { width: px(d), height: px(d), border_radius: round(d), ..default() },
            BoxShadow::new(fade(0x05101F, 0.45), px(0), px(4), px(0), px(14)),
            Press { tap: Tap::Spin, grow: 1.0 },
            UiTransform::default(),
        ))
        .with_children(|p| dot(p, d, CORAL, |s| Vec2::new(s.h.shape as f32, s.h.spin as f32)));
    });
}
/// How far it goes, and where it is, right and up.
#[derive(Component)]
struct Dot(f32, fn(&See) -> Vec2);

fn flight(p: &mut Kids, t: &Theme, low: f32) {
    let up = if t.tall {
        // Above what turns the ball, and the number between that and the button.
        Node { flex_direction: FlexDirection::ColumnReverse, ..col(86.0) }
    } else {
        col(2.0)
    };
    p.spawn((
        pinned(Node { width: percent(100), bottom: px(low), align_items: AlignItems::Center, ..up }),
        // Upright the meter is still there for a moment.
        When(|s| {
            let early = s.t.tall && s.h.way_up.is_some();
            s.h.stage == Stage::Flight && s.h.club != Some(Club::Putter) && !early && !s.r.bare()
        }),
    ))
    .with_children(|p| {
        let flown =
            live(p, t, if t.tall { 52.0 / t.text.max(1.0) } else { 60.0 }, Face::Slant, Color::WHITE, |s| s.far(s.h.flown));
        p.commands_mut().entity(flown).insert((Firm, TextLayout::no_wrap()));
        if t.tall {
            // In the middle between what turns the ball and the button, which is not the middle of the screen.
            let more = SPIN - NEXT;
            p.commands_mut().entity(flown).insert(Node { margin: UiRect::left(px(more)), ..default() });
        }
        p.spawn((Node { padding: UiRect::axes(px(14), px(6)), border_radius: round(18.0), ..row(14.0) }, glass(), Firm))
            .with_children(|p| {
                live(p, t, SMALL, Face::Bold, Color::WHITE, |s| format!("Height {}", s.far(s.h.apex)));
                live(p, t, SMALL, Face::Bold, Color::WHITE, |s| format!("Ball {}", s.u().speed(s.h.ball_speed)));
                live(p, t, SMALL, Face::Bold, hue(0xFFB4AD), |s| {
                    let to = match game(s).map(|c| c.sport) {
                        Some(Sport::Boats) => "To boat",
                        Some(Sport::Rings) => "To middle",
                        _ => "To pin",
                    };
                    format!("{to} {}", if s.h.to_pin < 20.0 { s.u().putt(s.h.to_pin) } else { s.far(s.h.to_pin) })
                });
            });
    });
    // The numbers of the finished shot, on a small screen between the golfer and the buttons.
    let sides = if t.small { UiRect { left: px(345), right: px(150), ..default() } } else { default() };
    p.spawn((
        pinned(Node {
            width: percent(100),
            bottom: px(low + if t.tall { 72.0 } else { 0.0 }),
            padding: sides,
            justify_content: JustifyContent::Center,
            ..row(0.0)
        }),
        When(|s| s.h.stage == Stage::Rest && !s.real() && s.h.last.is_some_and(|l| l.club != Club::Putter)),
    ))
    .with_children(|p| {
        p.spawn((Node { padding: UiRect::axes(px(8), px(12)), border_radius: round(24.0), ..row(0.0) }, glass(), Firm))
            .with_children(|p| {
                let cell = |p: &mut Kids, name: &str, w: fn(&See) -> String, on: fn(&See) -> bool| {
                    p.spawn((
                        Node {
                            padding: UiRect::horizontal(px(match (t.tall, t.small) {
                                (true, _) => 7.0,
                                (_, true) => 13.0,
                                _ => 18.0,
                            })),
                            align_items: AlignItems::Center,
                            ..col(1.0)
                        },
                        When(on),
                    ))
                    .with_children(|p| {
                        let e = live(p, t, if t.tall { 23.0 / t.text.max(1.0) } else { 25.0 }, Face::Slant, Color::WHITE, w);
                        p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                        text(p, t, name, if t.tall { SMALL / t.text.max(1.0) } else { SMALL }, Face::Semi, fade(WHITE, DIM));
                    });
                };
                cell(p, "Carry", |s| s.far(s.h.last.map_or(0.0, |l| l.carry)), |_| true);
                cell(p, "Total", |s| s.far(s.h.last.map_or(0.0, |l| l.total)), |_| true);
                cell(
                    p,
                    "Off line",
                    |s| {
                        let d = s.h.last.map_or(0.0, |l| l.offline);
                        let v = s.u().distance(d.abs()).round();
                        if v < 1.0 { "Straight".into() } else { format!("{v:.0} {}", if d > 0.0 { "right" } else { "left" }) }
                    },
                    |_| true,
                );
                cell(p, "Ball speed", |s| s.u().speed(s.h.last.map_or(0.0, |l| l.ball_speed)), |_| true);
                cell(
                    p,
                    "Launch",
                    |s| format!("{}{:.1}\u{b0}", tilde(s, 0), s.h.last.map_or(0.0, |l| l.launch)),
                    |s| s.h.last.is_some_and(|l| l.measured.is_some()) || !(s.t.small || s.t.tall),
                );
                cell(
                    p,
                    "Spin",
                    |s| format!("{}{:.0}", tilde(s, 1), s.h.last.map_or(0.0, |l| l.spin)),
                    |s| s.h.last.is_some_and(|l| l.measured.is_some()) || !(s.t.small || s.t.tall),
                );
                cell(
                    p,
                    "Club speed",
                    |s| format!("{}{}", tilde(s, 3), s.u().speed(s.h.last.and_then(|l| l.club_speed).unwrap_or(0.0))),
                    |s| s.h.last.is_some_and(|l| l.club_speed.is_some()) && !s.t.tall,
                );
            });
    });
    numbers(p, t, low);
}

/// Narrow windows have less room beside each other.
fn room(t: &Theme) -> f32 {
    (t.size.x / if t.small { 900.0 } else { 1340.0 }).min(1.0)
}

/// Whoever aims stands two or three steps away. Upright the meter for a putt on the screen needs the room.
fn far(s: &See) -> bool {
    s.r.bare() && (!s.t.tall || s.h.by_club)
}

/// So far to the left or to the right of the middle the line comes to the distance, or to the numbers of the last shot.
const LEFT: f32 = 0.02;
const RIGHT: f32 = 0.03;
/// How high the numbers of the last shot are, and the distance with a button over it: large and small.
const NUMBERS_HIGH: [f32; 2] = [284.0, 198.0];
const DISTANCE_HIGH: [f32; 2] = [306.0, 230.0];
/// And what stands at the left after the shot.
const AFTER: [f32; 2] = [142.0, 118.0];

/// The line has left the middle so far that something has to make room.
fn moved(t: &Theme) -> bool {
    !(-LEFT..=RIGHT).contains(&t.line)
}
/// No room for one above the other: a phone held sideways.
fn flat(t: &Theme) -> bool {
    t.size.y < 500.0
}

/// In the place of the club: how many putts it were, said by whoever putted them.
fn counter(p: &mut Kids, t: &Theme, edge: f32, low: f32) {
    p.spawn((
        pinned(Node { left: px(edge), bottom: px(low), width: px(if t.tall { CLUB } else { 230.0 }), ..row(0.0) }),
        Firm,
        When(|s| s.h.count.is_some() && !s.h.paused),
    ))
    .with_children(|p| {
        let n = Node { padding: UiRect::all(px(12)), border_radius: round(24.0), flex_grow: 1.0, ..col(8.0) };
        p.spawn((n, BackgroundColor(fade(INK, 0.86)), Solid)).with_children(|p| {
            live(p, t, BODY, Face::Bold, Color::WHITE, |_| "How many putts?".into());
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(6.0) }).with_children(|p| {
                let size = t.touch(48.0);
                // Up is more, as with the keys.
                knob(p, t, Icon::Minus, size, Tap::Act(Act::Club(1)));
                let words = |s: &See| s.h.count.unwrap_or(2).to_string();
                live(p, t, 56.0 / t.text.max(1.0), Face::Slant, Color::WHITE, words);
                knob(p, t, Icon::Plus, size, Tap::Act(Act::Club(-1)));
            });
            let e = button(p, t, Style::Main, Some(Icon::Check), "That is it", Tap::Act(Act::Next));
            super::course::fill(p, e);
        });
    });
}

/// The same for somebody who stands two or three metres away with a club: how far, which club, and the lie.
fn distant(p: &mut Kids, t: &Theme, edge: f32, low: f32) {
    // As large as fits. The text setting would only push them over each other.
    let k = room(t);
    let size = |small: f32, large: f32, tall: f32| match (t.tall, t.small) {
        (true, _) => tall / t.text,
        (_, true) => small * k / t.text,
        _ => large * k / t.text,
    };
    // Where the line would run through it, it stands above the numbers at the other side.
    let away = t.line < -LEFT;
    let place = if away {
        // Beside the buttons at the edge, whose words grow with the text.
        let right = edge + if t.small { 60.0 } else { 124.0 * t.text };
        let up = if flat(t) { 0.0 } else { NUMBERS_HIGH[t.small as usize] * k };
        Node { right: px(right), bottom: px(low + up), align_items: AlignItems::End, ..default() }
    } else {
        Node { left: px(edge), bottom: px(low), align_items: AlignItems::Start, ..default() }
    };
    let gap = col(if t.small { 4.0 } else { 8.0 });
    p.spawn((
        pinned(Node { flex_direction: gap.flex_direction, row_gap: gap.row_gap, ..place }),
        Firm,
        When(|s| s.aiming() && far(s)),
    ))
    .with_children(|p| {
        p.spawn(row(0.0)).with_children(|p| drops(p, t, Stage::Aim));
        p.spawn((Node { padding: UiRect::axes(px(12), px(3)), border_radius: round(18.0), ..row(0.0) }, glass())).with_children(
            |p| {
                let e = live(p, t, size(19.0, 30.0, 24.0), Face::Bold, Color::WHITE, |s| {
                    let lost = (1.0 - s.h.lie_keeps) * 100.0;
                    let lie = if lost > 1.0 { format!("{} \u{2212}{lost:.0}%", s.h.lie.label()) } else { s.h.lie.label().into() };
                    let rise = s.h.rise;
                    if s.h.putting || rise.abs() < 0.6 {
                        return lie;
                    }
                    format!("{lie}  \u{b7}  {} {}", s.u().putt(rise.abs()), if rise > 0.0 { "up" } else { "down" })
                });
                p.commands_mut().entity(e).insert(TextLayout::no_wrap());
            },
        );
        p.spawn((
            Node {
                padding: UiRect { left: px(14), right: px(22), top: px(2), bottom: px(if t.tall { 4.0 } else { 8.0 }) },
                border_radius: round(24.0),
                align_items: AlignItems::Start,
                // Upright the tail of the "y" would reach the button.
                ..col(if t.tall { 4.0 } else { 0.0 })
            },
            // Nothing of the course shines through the name of the club.
            BackgroundColor(fade(INK, 0.90)),
        ))
        .with_children(|p| {
            let e = live(p, t, size(66.0, 112.0, 88.0), Face::Slant, Color::WHITE, |s| {
                // The putter in the hand on a tee, or from far off the green.
                if s.h.putting && s.h.to_pin < 40.0 { s.u().putt(s.h.to_pin) } else { s.far(s.h.to_pin) }
            });
            p.commands_mut().entity(e).insert(TextLayout::no_wrap());
            p.spawn(row(10.0)).with_children(|p| {
                let knobs = t.touch(if t.small { 44.0 } else { 52.0 });
                knob(p, t, Icon::Left, knobs, Tap::Act(Act::Club(-1)));
                // At the other side a long name would reach the line again.
                let name = if away { size(28.0, 40.0, 31.0) } else { size(33.0, 48.0, 31.0) };
                let e = live(p, t, name, Face::Slant, Color::WHITE, |s| s.h.club.map_or(String::new(), |c| c.name().into()));
                p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                knob(p, t, Icon::Right, knobs, Tap::Act(Act::Club(1)));
            });
        });
    });
    // On its way.
    p.spawn((
        pinned(match away {
            // Left of the button that goes on.
            true => Node { right: px(edge + if t.small { 60.0 } else { 72.0 }), bottom: px(low), ..row(0.0) },
            _ => Node { left: px(edge), bottom: px(low), ..row(0.0) },
        }),
        When(|s| s.h.stage == Stage::Flight && s.h.club != Some(Club::Putter) && s.r.bare()),
    ))
    .with_children(|p| {
        // On a ground of its own: sand and sky are as pale as the number.
        p.spawn((
            Node {
                padding: UiRect { left: px(16), right: px(24), top: px(0), bottom: px(6) },
                border_radius: round(24.0),
                ..row(0.0)
            },
            BackgroundColor(fade(INK, 0.80)),
            Firm,
        ))
        .with_children(|p| {
            let e = live(p, t, size(76.0, 122.0, 82.0), Face::Slant, Color::WHITE, |s| s.far(s.h.flown));
            p.commands_mut().entity(e).insert(TextLayout::no_wrap());
        });
    });
}

/// Upright the row for whose turn it is grows by the button for another player.
fn under_lets(s: &See) -> UiTransform {
    UiTransform::from_translation(Val2::px(0.0, if s.t.tall && s.h.lets { 40.0 } else { 0.0 }))
}

/// Upright: from side to side, the four that matter most low, where nothing of the course is, and the others high.
fn result_tall(p: &mut Kids, t: &Theme, low: f32, cells: impl Fn(&mut Kids, &[Number], f32, f32, f32)) {
    let wide = t.size.x - 2.0 * t.edge - 12.0;
    let own = 1.0 / t.text;
    let place = |bottom: f32| Node { left: px(t.edge), right: px(t.edge), bottom: px(bottom), ..col(5.0) };
    let rest: fn(&See) -> bool = |s| s.h.stage == Stage::Rest && told(s) && s.r.bare() && !feast(s);
    p.spawn((pinned(Node { align_items: AlignItems::Center, ..place(low + 176.0) }), When(rest))).with_children(|p| {
        if t.high() < 900.0 {
            // The ball lies right above.
            cells(p, &NUMBERS[..4], wide * 0.25, 42.0 * own, 15.0 * own);
        } else {
            for two in [&NUMBERS[..2], &NUMBERS[2..4]] {
                cells(p, two, wide * 0.5, 66.0 * own, 21.0 * own);
            }
        }
        estimated(p, t);
    });
    p.spawn((pinned(Node { align_items: AlignItems::Start, ..place(low + 72.0) }), When(rest))).with_children(|p| hit_with(p, t));
    p.spawn((pinned(Node { left: px(t.edge), bottom: px(low), ..row(0.0) }), When(rest))).with_children(|p| {
        drops(p, t, Stage::Rest);
        p.spawn((row(0.0), When(|s| s.h.again && s.h.drop.is_none())))
            .with_children(|p| _ = button(p, t, Style::Light, None, "Mulligan", Tap::Act(Act::Mulligan)));
    });
    // On a short screen the ball lies close below.
    let high = UNDER + if t.high() < 900.0 { 96.0 } else { 100.0 };
    let top = Node { left: px(t.edge), right: px(t.edge), top: px(high), align_items: AlignItems::Center, ..col(5.0) };
    let alone: fn(&See) -> bool = |s| {
        let rest = s.h.stage == Stage::Rest && s.h.golfer.is_none();
        // On the range the list has the place, and the same numbers.
        told(s) && s.r.bare() && !feast(s) && (rest || s.h.stage == Stage::Aim && !on_range(s))
    };
    p.spawn((pinned(top), When(alone), UiTransform::default(), Place(under_lets))).with_children(|p| {
        // Before the next ball the four of the last one.
        p.spawn((row(0.0), When(|s| s.h.stage == Stage::Aim)))
            .with_children(|p| cells(p, &NUMBERS[..4], wide * 0.25, 38.0 * own, 15.0 * own));
        p.spawn((col(5.0), When(|s| s.h.stage == Stage::Rest))).with_children(|p| {
            tip(p, t, wide, 23.0 * own);
            // With a tip there is less room above the ball.
            let first: fn(&See) -> bool = |s| s.h.tip.is_none() || s.t.high() >= 900.0;
            for (part, on) in [(&NUMBERS[4..8], first), (&NUMBERS[8..], |s| s.h.tip.is_none())] {
                p.spawn((row(0.0), When(on))).with_children(|p| cells(p, part, wide * 0.25, 30.0 * own, 14.0 * own));
            }
        });
    });
}

/// What became of a real shot, to be read from where it was hit: the four numbers that matter most, at the right. The
/// middle stays free, there the ball leaves and there it comes to rest. The other numbers stand below while it is looked at.
fn result(p: &mut Kids, t: &Theme, edge: f32, low: f32) {
    let k = if t.tall { 1.0 } else { room(t) };
    let size = |small: f32, large: f32| if t.small { small } else { large } * k / t.text;
    let cells = |p: &mut Kids, part: &[Number], wide: f32, value: f32, name: f32| {
        p.spawn((
            Node { padding: UiRect::axes(px(6), px(3)), border_radius: round(20.0), ..row(0.0) },
            BackgroundColor(fade(INK, 0.80)),
            Firm,
            When(part[0].2),
        ))
        .with_children(|p| {
            for (label, words, on) in part {
                p.spawn((Node { width: px(wide), align_items: AlignItems::Center, ..col(0.0) }, When(*on))).with_children(|p| {
                    let e = live(p, t, value, Face::Slant, Color::WHITE, *words);
                    p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                    let e = live(p, t, name, Face::Semi, fade(WHITE, 0.88), *label);
                    p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                });
            }
        });
    };
    if t.tall {
        return result_tall(p, t, low, cells);
    }
    // Clear of the buttons at the right edge, where these would come under them.
    let right = edge + if t.small || t.line > RIGHT { 60.0 } else { 0.0 };
    // At the left on the range the list has the place, and the same numbers. On a phone there is room for one of them.
    fn ball_too(s: &See) -> bool {
        !(s.t.line > RIGHT && s.r.plan.mode == Mode::Range || moved(s.t) && flat(s.t))
    }
    let places: [(f32, fn(&See) -> bool); 2] = [
        (low, |s| s.h.stage == Stage::Aim && told(s) && s.r.bare() && ball_too(s)),
        (low + if t.small { 56.0 } else { 72.0 }, |s| s.h.stage == Stage::Rest && told(s) && s.r.bare()),
    ];
    for (bottom, on) in places {
        let node = if t.line > RIGHT {
            // Above the distance, and after the shot above the club it was hit with.
            let up = bottom + if bottom > low { AFTER } else { DISTANCE_HIGH }[t.small as usize] * k;
            Node { left: px(edge), bottom: px(up), align_items: AlignItems::Start, ..col(4.0) }
        } else {
            Node { right: px(right), bottom: px(bottom), align_items: AlignItems::End, ..col(4.0) }
        };
        p.spawn((pinned(node), When(on))).with_children(|p| {
            // Three digits and the side fit in.
            let wide = if t.small { 156.0 } else { 236.0 } * k;
            // Before the next ball the smaller ones stand above, for the row below is the ball's.
            // Where the line is far to a side the distance stands there instead, and they come after the shot.
            for few in [&NUMBERS[4..8], &NUMBERS[8..]].into_iter().filter(|_| !moved(t)) {
                p.spawn((row(0.0), When(|s| s.h.stage == Stage::Aim)))
                    .with_children(|p| cells(p, few, wide * 0.5, size(19.0, 30.0), size(13.4, 14.2)));
            }
            // Under the hole there is no height for all four before the next ball, and on a phone never.
            let right = t.line > RIGHT;
            if right && flat(t) {
                cells(p, &NUMBERS[..4], wide * 0.6, size(31.0, 80.0), size(13.4, 24.0));
            } else {
                for (i, two) in [&NUMBERS[..2], &NUMBERS[2..4]].into_iter().enumerate() {
                    p.spawn((row(0.0), When(if right && i > 0 { |s| s.h.stage == Stage::Rest } else { |_| true })))
                        .with_children(|p| cells(p, two, wide, size(50.0, 80.0), size(16.0, 24.0)));
                }
            }
            estimated(p, t);
        });
    }
    let after: fn(&See) -> bool = |s| s.h.stage == Stage::Rest && told(s) && s.r.bare();
    let above = low + if t.small { 56.0 } else { 72.0 };
    let letters = if flat(t) { size(19.0, 38.0) } else { size(23.0, 38.0) };
    // The numbers and the tip change sides together.
    let aside = t.line > RIGHT;
    if aside {
        let node = Node { right: px(right), bottom: px(above), align_items: AlignItems::End, ..col(0.0) };
        p.spawn((pinned(node), When(after))).with_children(|p| tip(p, t, t.size.x * (0.44 - t.line) - right, letters));
    }
    // Not over the shoes and the club of a golfer who comes into the picture.
    let alone: fn(&See) -> bool = |s| s.h.stage == Stage::Rest && told(s) && s.r.bare() && s.h.golfer.is_none();
    p.spawn((pinned(Node { width: percent(100), bottom: px(low), align_items: AlignItems::Center, ..col(0.0) }), When(alone)))
        .with_children(|p| cells(p, &NUMBERS[4..], if t.small { 84.0 } else { 140.0 } * k, size(22.0, 33.0), 14.2 / t.text));
    let left = Node { left: px(edge), bottom: px(above), align_items: AlignItems::Start, ..col(6.0) };
    p.spawn((pinned(left), When(after))).with_children(|p| {
        // Up to where the ball lies on the line.
        if !aside {
            tip(p, t, t.size.x * (0.44 + t.line.min(0.0)) - edge, letters);
        }
        drops(p, t, Stage::Rest);
        p.spawn((row(0.0), When(|s| s.h.again)))
            .with_children(|p| _ = button(p, t, Style::Light, None, "Mulligan", Tap::Act(Act::Mulligan)));
        hit_with(p, t);
    });
}

/// Everything the launch monitor and the flight tell about the last shot, large enough
/// to read from where the ball is hit. It stays until the next one.
fn numbers(p: &mut Kids, t: &Theme, low: f32) {
    // Already as large as fits, so the text setting does not grow it further.
    let k = if t.small { 0.76 } else { 1.0 };
    let own = 1.0 / t.text;
    // Under the golfer after the shot, in the sky before the next one.
    if t.tall {
        return numbers_tall(p, t, low);
    }
    let places: [(Val, Val, f32, fn(&See) -> bool); 2] = [
        (auto(), px(low), 0.0, |s| s.h.stage == Stage::Rest && told(s) && !s.r.bare()),
        // Not before the golfer has bent down: they would lie on the face.
        (px(low + 46.0), auto(), if t.small { 98.0 } else { 130.0 }, |s| {
            s.h.stage == Stage::Aim && s.h.settled && told(s) && !s.r.bare()
        }),
    ];
    // Beside the golfer, under the hole and the score.
    let beside = Node { left: px(t.edge), top: px(low + if t.small { 122.0 } else { 160.0 }), ..row(0.0) };
    p.spawn((pinned(beside), When(|s| told(s) && !s.r.bare())))
        .with_children(|p| tip(p, t, t.size.x * if t.small { 0.32 } else { 0.30 }, if t.small { 20.0 } else { 27.0 } * own));
    for (top, bottom, left, on) in places {
        let aim = top != auto();
        let tight = left > 0.0 && t.small;
        let wide = match (tight, t.small) {
            (true, _) => 90.0,
            (_, true) => 114.0,
            _ => 130.0,
        };
        // Past the hole and score on the left, and short of the wind on a small screen.
        let node = Node {
            width: percent(100),
            align_items: AlignItems::Center,
            padding: UiRect::left(px(left)),
            top,
            bottom,
            ..col(5.0 * k)
        };
        p.spawn((pinned(node), When(on))).with_children(|p| {
            for part in [&NUMBERS[..6], &NUMBERS[6..]].into_iter().take(if tight { 1 } else { 2 }) {
                p.spawn((
                    Node { padding: UiRect::axes(px(6), px(5.0 * k)), border_radius: round(20.0), ..row(0.0) },
                    BackgroundColor(fade(INK, 0.80)),
                    Firm,
                    When(part[0].2),
                ))
                .with_children(|p| {
                    for (name, value, on) in part {
                        p.spawn((Node { width: px(wide), align_items: AlignItems::Center, ..col(0.0) }, When(*on)))
                            .with_children(|p| {
                                live(p, t, 33.0 * k * own, Face::Slant, Color::WHITE, *value);
                                let e = live(p, t, 13.6 * own, Face::Semi, fade(WHITE, 0.88), *name);
                                p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                            });
                    }
                });
            }
            // Beside the head at address, on the free side.
            let free: [(AlignSelf, UiRect, fn(&See) -> bool); 2] = [
                (AlignSelf::End, UiRect::right(px(if t.small { 150 } else { 170 })), |s| !s.me.settings.left_handed),
                (AlignSelf::Start, UiRect::left(px(if t.small { 42 } else { 100 })), |s| s.me.settings.left_handed),
            ];
            let middle: [(AlignSelf, UiRect, fn(&See) -> bool); 1] = [(AlignSelf::Auto, UiRect::ZERO, |_| true)];
            for (side, margin, on) in if aim { &free[..] } else { &middle[..] } {
                p.spawn((Node { align_self: *side, margin: *margin, ..row(10.0) }, When(*on))).with_children(|p| {
                    hit_with(p, t);
                    estimated(p, t);
                });
            }
        });
    }
}

/// Upright: four in a row in the sky, all of them after the shot, and the first ones before the next.
fn numbers_tall(p: &mut Kids, t: &Theme, low: f32) {
    let own = 1.0 / t.text;
    let wide = (t.size.x - 2.0 * t.edge - 12.0) * 0.25;
    let line = |p: &mut Kids, part: &[Number]| {
        let n = Node { padding: UiRect::axes(px(6), px(4)), border_radius: round(18.0), ..row(0.0) };
        p.spawn((n, BackgroundColor(fade(INK, 0.80)), Firm, When(part[0].2))).with_children(|p| {
            for (name, value, on) in part {
                let n = Node { width: px(wide), align_items: AlignItems::Center, ..col(0.0) };
                p.spawn((n, When(*on))).with_children(|p| {
                    live(p, t, 27.0 * own, Face::Slant, Color::WHITE, *value);
                    let e = live(p, t, 13.6 * own, Face::Semi, fade(WHITE, 0.88), *name);
                    p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                });
            }
        });
    };
    let place = Node { left: px(t.edge), right: px(t.edge), top: px(UNDER + 88.0), align_items: AlignItems::Center, ..col(5.0) };
    // At address the head of the golfer is there on a short screen.
    let on: fn(&See) -> bool = |s| {
        let again = s.h.stage == Stage::Aim && s.h.settled && s.t.high() > 960.0 && !on_range(s);
        told(s) && !s.r.bare() && !feast(s) && (s.h.stage == Stage::Rest || again)
    };
    p.spawn((Told, pinned(place), When(on), UiTransform::default(), Place(under_lets))).with_children(|p| {
        tip(p, t, t.size.x - 2.0 * t.edge, 21.0 * own);
        line(p, &NUMBERS[..4]);
        line(p, &NUMBERS[4..8]);
        // On a short screen with a tip the golfer needs the place.
        let last: fn(&See) -> bool = |s| s.h.stage == Stage::Rest && (s.h.tip.is_none() || s.t.high() >= 900.0);
        p.spawn((row(0.0), When(last))).with_children(|p| line(p, &NUMBERS[8..]));
        estimated(p, t);
    });
    // The club is put right in the lower part, before the next shot where the meter is otherwise.
    for (bottom, stage) in [(low, Stage::Aim), (low + 70.0, Stage::Rest)] {
        let on: fn(&See) -> bool = if stage == Stage::Aim {
            |s| told(s) && !s.r.bare() && s.h.stage == Stage::Aim
        } else {
            |s| told(s) && !s.r.bare() && s.h.stage == Stage::Rest
        };
        p.spawn((pinned(Node { right: px(t.edge), bottom: px(bottom), ..row(0.0) }), When(on))).with_children(|p| hit_with(p, t));
    }
}

/// What happened and one thing to try, to be read from where the ball was hit.
fn tip(p: &mut Kids, t: &Theme, wide: f32, letters: f32) {
    p.spawn((
        Node {
            max_width: px(wide),
            padding: UiRect::axes(px(letters * 0.6), px(letters * 0.35)),
            border_radius: round(letters * 0.7),
            align_items: AlignItems::Start,
            ..col(letters * 0.1)
        },
        BackgroundColor(fade(INK, 0.86)),
        Firm,
        When(|s| s.h.stage == Stage::Rest && s.h.tip.is_some()),
    ))
    .with_children(|p| {
        let e = live(p, t, letters * 0.82, Face::Semi, Color::WHITE, |s| {
            let Some(t) = &s.h.tip else { return String::new() };
            t.why.iter().fold(t.what.clone(), |all, w| all + " " + w)
        });
        // With the line at a side a phone has room for what to try, and no more, and so have a narrow strip beside it and
        // a short screen held upright.
        fn whole(s: &See) -> bool {
            !(s.t.tall && s.t.high() < 900.0 || s.r.bare() && (moved(s.t) && flat(s.t) || !(-0.125..=0.15).contains(&s.t.line)))
                || s.h.tip.as_ref().is_some_and(|t| t.cure.is_none())
        }
        p.commands_mut().entity(e).insert(When(whole));
        let e = live(p, t, letters, Face::Heavy, hue(SUN), |s| s.h.tip.as_ref().and_then(|t| t.cure).unwrap_or_default().into());
        p.commands_mut().entity(e).insert(When(|s| s.h.tip.as_ref().is_some_and(|t| t.cure.is_some())));
    });
}

/// What the two signs among the numbers mean, when they are there.
fn estimated(p: &mut Kids, t: &Theme) {
    fn any(s: &See, guess: bool) -> bool {
        let Some(l) = s.h.last.filter(|l| l.measured.is_some()) else { return false };
        s.me.settings.numbers.iter().any(|v| match l.all.get(*v) {
            Some(x) => guess && x.1,
            None => !guess,
        })
    }
    p.spawn((
        Node { padding: UiRect::axes(px(10), px(2)), border_radius: round(12.0), ..row(0.0) },
        BackgroundColor(fade(INK, 0.80)),
        Firm,
        When(|s| any(s, true) || any(s, false)),
    ))
    .with_children(|p| {
        live(p, t, SMALL, Face::Semi, Color::WHITE, |s| match (any(s, true), any(s, false)) {
            (true, true) => format!("{ABOUT} estimated   {MISSING} not measured"),
            (true, _) => format!("{ABOUT} estimated, not measured"),
            _ => format!("{MISSING} not measured"),
        });
    });
}

/// The club of the last measured shot, as a guess. One press puts it right.
fn hit_with(p: &mut Kids, t: &Theme) {
    let words = |s: &See| match s.h.guess {
        Some((c, true)) => format!("Hit with: {}", c.name().to_lowercase()),
        Some((c, false)) => {
            format!("Probably {} {}", if c == Club::Iron8 { "an" } else { "a" }, c.name().to_lowercase())
        }
        None => String::new(),
    };
    if t.tall {
        let n = Node { padding: UiRect::all(px(6)), border_radius: round(24.0), align_items: AlignItems::Center, ..col(4.0) };
        p.spawn((n, BackgroundColor(fade(INK, 0.80)), Solid, Firm, When(|s| s.h.guess.is_some()))).with_children(|p| {
            let e = live(p, t, SMALL / t.text.max(1.0), Face::Heavy, Color::WHITE, words);
            p.commands_mut().entity(e).insert(TextLayout::no_wrap());
            p.spawn(row(6.0)).with_children(|p| {
                knob(p, t, Icon::Left, 60.0, Tap::Act(Act::HitWith(-1)));
                p.spawn((row(0.0), When(|s| s.h.guess.is_some_and(|g| !g.1)))).with_children(|p| {
                    knob(p, t, Icon::Check, 60.0, Tap::Act(Act::HitWith(0)));
                });
                knob(p, t, Icon::Right, 60.0, Tap::Act(Act::HitWith(1)));
            });
        });
        return;
    }
    p.spawn((
        Node { padding: UiRect::axes(px(6), px(4)), border_radius: round(24.0), ..row(10.0) },
        BackgroundColor(fade(INK, 0.80)),
        Solid,
        Firm,
        When(|s| s.h.guess.is_some()),
    ))
    .with_children(|p| {
        let size = if t.small { 38.0 } else { 40.0 };
        knob(p, t, Icon::Left, size, Tap::Act(Act::HitWith(-1)));
        live(p, t, LEAD, Face::Heavy, Color::WHITE, words);
        p.spawn((row(0.0), When(|s| s.h.guess.is_some_and(|g| !g.1)))).with_children(|p| {
            knob(p, t, Icon::Check, size, Tap::Act(Act::HitWith(0)));
        });
        knob(p, t, Icon::Right, size, Tap::Act(Act::HitWith(1)));
    });
}

/// Measured numbers are there to be shown.
fn told(s: &See) -> bool {
    s.real() && !s.h.putting && s.h.last.is_some_and(|l| l.measured.is_some() && l.club != Club::Putter)
}

/// A place for a number: its name with the unit, the value, and whether something stands there.
type Number = (fn(&See) -> String, fn(&See) -> String, fn(&See) -> bool);

const fn place<const I: usize>() -> Number {
    (
        |s| chosen(s, I).map_or(String::new(), |v| label(v, s.u(), s.t.small || s.t.tall)),
        |s| match (chosen(s, I), s.h.last) {
            (Some(v), Some(l)) => say(&l.all, v, |v, x| bare(v, x, s.u())),
            _ => String::new(),
        },
        |s| chosen(s, I).is_some(),
    )
}

fn chosen(s: &See, i: usize) -> Option<Value> {
    s.me.settings.numbers.get(i).copied()
}

/// Filled with what the player wants to see, the most important first.
const NUMBERS: [Number; Shown::MOST] = [
    place::<0>(),
    place::<1>(),
    place::<2>(),
    place::<3>(),
    place::<4>(),
    place::<5>(),
    place::<6>(),
    place::<7>(),
    place::<8>(),
    place::<9>(),
    place::<10>(),
    place::<11>(),
];

fn pace(s: &See, v: f64) -> String {
    s.u().speed(v).split(' ').next().unwrap_or_default().to_string()
}

fn tilde(s: &See, i: usize) -> &'static str {
    if s.h.last.and_then(|l| l.measured).is_some_and(|m| m[i]) { "\u{2248}" } else { "" }
}

/// Title of the hole during the flyover.
fn intro(p: &mut Kids, t: &Theme, edge: f32, low: f32) {
    let place = if t.tall {
        // Beside the button that skips it.
        Node { left: px(edge), right: px(edge + 70.0), bottom: px(low), ..col(6.0) }
    } else {
        Node { left: px(edge + 12.0), bottom: px(low + 10.0), max_width: percent(62), align_items: AlignItems::Start, ..col(6.0) }
    };
    p.spawn((pinned(place), When(|s| s.h.stage == Stage::Flyover && !s.h.watches))).with_children(|p| {
        p.spawn(Node { align_items: AlignItems::Center, ..row(if t.tall { 14.0 } else { 18.0 }) }).with_children(|p| {
            p.spawn((
                Node {
                    min_width: px(92),
                    height: px(92),
                    padding: UiRect::horizontal(px(8)),
                    justify_content: JustifyContent::Center,
                    border_radius: round(24.0),
                    ..row(0.0)
                },
                slope(0xFF7467, 0xF2463A),
                BoxShadow::new(fade(0x05101F, 0.4), px(0), px(6), px(0), px(18)),
            ))
            .with_children(|p| {
                live(p, t, 56.0, Face::Slant, Color::WHITE, |s| s.h.hole.to_string());
            });
            p.spawn(Node { min_width: px(0), flex_shrink: 1.0, ..col(2.0) }).with_children(|p| {
                live(p, t, if t.tall { 32.0 } else { 50.0 }, Face::Slant, Color::WHITE, |s| s.h.hole_name.clone());
                live(p, t, LEAD + 1.0, Face::Bold, Color::WHITE, |s| format!("Par {}   {}", s.h.par, s.far(s.h.length)));
            });
        });
    });
}

fn speech(p: &mut Kids, t: &Theme, low: f32) {
    let place = if t.tall {
        Node { left: px(t.edge), top: px(UNDER), align_items: AlignItems::Start, ..col(8.0) }
    } else {
        Node { width: percent(100), top: px(low), justify_content: JustifyContent::Center, ..row(0.0) }
    };
    p.spawn((
        pinned(place),
        When(|s| {
            // Upright the ball flies there.
            s.h.speech.is_some()
                && !(s.t.tall && s.h.stage == Stage::Flight)
                && !s.real()
                && s.h.lesson.is_none()
                && s.h.stage != Stage::Swing
                && s.h.stage != Stage::Flyover
        }),
        UiTransform::default(),
        Aside::default(),
    ))
    .with_children(|p| {
        // On a short upright screen the golfer's head is right below: large letters are a little smaller there.
        let own = if t.tall && t.high() < 900.0 { (1.05 / t.text).min(1.0) } else { 1.0 };
        p.spawn((
            Node {
                max_width: px(talk_width(t)),
                padding: UiRect {
                    left: px(12),
                    right: px(22),
                    top: px(if t.small { 6.0 } else { 10.0 }),
                    bottom: px(if t.small { 7.0 } else { 11.0 }),
                },
                border_radius: round(22.0),
                ..row(13.0)
            },
            paper(),
            Talk,
            Firm,
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    width: px(54),
                    height: px(54),
                    border_radius: round(27.0),
                    overflow: Overflow::clip(),
                    flex_shrink: 0.0,
                    ..default()
                },
                slope(0x9ADBFF, 0x4AA8E8),
            ))
            .with_children(|p| {
                p.spawn((ImageNode::default(), Node { width: px(54), height: px(54), ..default() }, Portrait));
            });
            p.spawn(Node { flex_shrink: 1.0, ..col(1.0) }).with_children(|p| {
                let e = text(p, t, "", SMALL * own, Face::Heavy, hue(CORAL));
                p.commands_mut().entity(e).insert(Words(|s| s.h.speech.as_ref().map_or(String::new(), |x| x.0.clone())));
                let e = text(p, t, "", BODY * own, Face::Semi, hue(INK));
                p.commands_mut().entity(e).insert(Words(|s| s.h.speech.as_ref().map_or(String::new(), |x| x.1.clone())));
            });
        });
        if t.tall {
            // Its own place is behind the words.
            clock(p, t, |s| s.h.left.is_some());
        }
    });
}
fn talk_width(t: &Theme) -> f32 {
    match (t.tall, t.small) {
        (true, _) => beside_wind(t),
        (_, true) => 430.0,
        _ => 470.0,
    }
}
#[derive(Component)]
struct Talk;
/// Face of whoever is speaking.
#[derive(Component)]
struct Portrait;

/// Like whoever speaks, the card keeps off the golfer's face.
fn lesson(p: &mut Kids, t: &Theme, low: f32) {
    let place = if t.tall {
        Node { left: px(t.edge), top: px(UNDER), ..row(0.0) }
    } else {
        Node { width: percent(100), top: px(low), justify_content: JustifyContent::Center, ..row(0.0) }
    };
    let shown = When(|s| s.h.lesson.as_ref().is_some_and(|l| l.shown));
    p.spawn((pinned(place), shown, UiTransform::default(), Aside::default())).with_children(|p| {
        p.spawn((
            Node { max_width: px(talk_width(t)), padding: UiRect::axes(px(18), px(13)), border_radius: round(22.0), ..row(15.0) },
            paper(),
            Talk,
            Firm,
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    width: px(50),
                    height: px(50),
                    justify_content: JustifyContent::Center,
                    border_radius: round(16.0),
                    flex_shrink: 0.0,
                    ..row(0.0)
                },
                BackgroundColor(hue(0x0F9C8F)),
                Tint(|s| match s.h.lesson.as_ref().and_then(|l| l.good) {
                    Some(true) => hue(s.t.good()),
                    Some(false) => hue(CORAL),
                    None => hue(0x0F9C8F),
                }),
            ))
            .with_children(|p| {
                let e = icon(p, t, Icon::Lesson, 31.0, Color::WHITE);
                p.commands_mut().entity(e).insert(Glyph(|s| match s.h.lesson.as_ref().and_then(|l| l.good) {
                    Some(true) => Icon::Check,
                    Some(false) => Icon::Replay,
                    None => Icon::Lesson,
                }));
            });
            p.spawn(Node { flex_shrink: 1.0, min_width: px(0), ..col(2.0) }).with_children(|p| {
                let e = text(p, t, "", SMALL, Face::Heavy, hue(0x0B7C72));
                p.commands_mut().entity(e).insert(Words(|s| {
                    let l = s.h.lesson.as_ref();
                    l.map_or(String::new(), |l| format!("Lesson {} of {}", l.step, crate::play::lesson::STEPS))
                }));
                let e = text(p, t, "", BODY + 1.0, Face::Semi, hue(INK));
                p.commands_mut().entity(e).insert(Words(|s| s.h.lesson.as_ref().map_or(String::new(), |l| l.text.clone())));
            });
        });
    });
}

pub fn state_ink(t: &Theme, s: Link) -> u32 {
    match s {
        Link::Ready => t.good(),
        Link::Error => t.bad(),
        Link::Off => MUTED,
        _ => SUN,
    }
}

/// The tip has the place under the corner first, except where there is room for both.
fn beside_tip(s: &See) -> bool {
    let tip = s.h.tip.is_some() && (s.t.small || s.t.tall || !s.r.bare() || moved(s.t));
    s.h.stage != Stage::Rest || !tip && !(s.t.line > RIGHT && s.r.bare())
}

/// The last balls on the range, the newest first, and how the club in the hand does on the whole.
fn range(p: &mut Kids, t: &Theme) {
    // Large letters turn over before they reach who speaks beside it.
    let wide = if t.text > 1.15 && !flat(t) && !t.tall { px(t.size.x * 0.25) } else { Val::Auto };
    p.spawn((
        Node { padding: UiRect::axes(px(14), px(9)), border_radius: super::kit::round(18.0), max_width: wide, ..col(5.0) },
        glass(),
        When(|s| {
            // Upright one thing at a time: what is said, the numbers after a real shot, or the list.
            let after = beside_tip(s) && !(s.t.tall && (s.word || told(s)));
            let on = (s.h.stage == Stage::Aim || s.h.stage == Stage::Rest && after) && !talks(s);
            // On a phone the whole field from above has the numbers of all clubs where their balls lie.
            let there = s.t.tall && !s.h.patches.is_empty();
            s.r.plan.mode == Mode::Range && (s.r.balls().next().is_some() || s.r.fitting.is_some()) && on && !there
        }),
    ))
    .with_children(|p| {
        p.spawn((row(if t.text > 1.15 { 6.0 } else { 14.0 }), When(|s| s.r.balls().next().is_some()))).with_children(|p| {
            let columns: [(&str, fn(&See) -> String); 4] = [
                ("Club", |s| listed(s, |_, l| l.club.name().into())),
                ("Carry", |s| listed(s, |s, l| format!("{:.0}", s.u().distance(l.carry)))),
                ("Offline", |s| listed(s, |s, l| sided(s.u().distance(l.offline), 0))),
                ("Ball", |s| listed(s, |s, l| pace(s, l.ball_speed))),
            ];
            for (name, words) in columns {
                p.spawn(col(2.0)).with_children(|p| {
                    text(p, t, name, SMALL, Face::Semi, fade(WHITE, DIM));
                    let e = live(p, t, SMALL, Face::Bold, Color::WHITE, words);
                    p.commands_mut().entity(e).insert(TextLayout::no_wrap());
                });
            }
        });
        // The colour its balls have on the ground.
        p.spawn(row(8.0)).with_children(|p| {
            p.spawn((
                Node { width: px(12), height: px(12), border_radius: super::kit::round(6.0), flex_shrink: 0.0, ..default() },
                BackgroundColor(Color::WHITE),
                Tint(|s| lying(s).map_or(Color::NONE, crate::app::club_ink)),
            ));
            live(p, t, SMALL, Face::Semi, hue(SUN), |s| {
                let Some(club) = lying(s) else { return String::new() };
                let (l, d) = (s.r.pattern(club), |m: f64| s.u().distance(m));
                if s.r.fitting.is_some() {
                    let so_far = format!("{}, {} of {}", club.name(), s.r.fitted(club).min(FIT), FIT);
                    return match l.balls {
                        0 | 1 => so_far,
                        _ => format!("{so_far}: {:.0} \u{b1} {:.0} {}", d(l.carry), d(l.carry_off), s.u().short()),
                    };
                }
                match l.balls {
                    0 | 1 => format!("{}, {} ball", club.name(), l.balls.max(1)),
                    n => format!("{}, {n} balls: {:.0} \u{b1} {:.0} {}", club.name(), d(l.carry), d(l.carry_off), s.u().short()),
                }
            });
        });
        let e = live(p, t, SMALL, Face::Semi, fade(WHITE, 0.9), |s| {
            let Some(l) = lying(s).map(|c| s.r.pattern(c)).filter(|l| l.balls > 1) else { return String::new() };
            let (side, off) = (s.u().distance(l.offline), s.u().distance(l.offline_off));
            let on = match side.round() {
                0.0 => "On line on average".into(),
                v => format!("{:.0} {} {} on average", v.abs(), s.u().short(), if v > 0.0 { "right" } else { "left" }),
            };
            format!("{on}, \u{b1} {off:.0}")
        });
        p.commands_mut().entity(e).insert(When(|s| {
            let room = !(flat(s.t) && s.t.text > 1.15);
            room && lying(s).is_some_and(|c| s.r.struck(c).nth(1).is_some())
        }));
    });
}

/// The club whose balls are told about: the one in the hand if it has hit any here, else the last one.
fn lying(s: &See) -> Option<Club> {
    if s.r.fitting.is_some() && s.h.club.is_some() {
        return s.h.club;
    }
    s.h.club.filter(|c| s.r.struck(*c).next().is_some()).or(s.r.balls().last().map(|l| l.shot.club))
}

/// One line for each of the last balls.
fn listed(s: &See, word: fn(&See, &crate::app::LastShot) -> String) -> String {
    // With large letters it would reach what stands below it.
    let n = match s.t.small {
        true if s.t.text > 1.15 => 1,
        true if flat(s.t) => 2,
        true => 4,
        // Over the head of the golfer.
        _ if s.t.tall => 4,
        _ if s.h.stage == Stage::Rest && s.h.tip.is_some() => 4,
        _ if s.t.line > RIGHT => 6,
        _ => 8,
    };
    s.r.balls().rev().take(n).map(|l| word(s, &l.shot)).collect::<Vec<_>>().join("\n")
}

/// What the monitor does, short enough to read on the way to the ball.
/// Its page has the whole sentence.
pub fn brief(s: &Status) -> String {
    if s.message.chars().count() <= 40 {
        return s.message.clone();
    }
    match s.state {
        Link::Off => "The monitor is off.",
        Link::Searching => "Looking for the monitor.",
        Link::Connecting => "Connecting to the monitor.",
        Link::Connected => "The monitor is getting ready.",
        Link::Ready => "Ready",
        Link::Asleep => "The monitor is asleep. Wake it.",
        Link::Error => "The monitor needs help. See its page.",
    }
    .into()
}

/// The same in as few words as "Ready", for somebody who stands at the ball.
pub fn from_afar(s: Link) -> &'static str {
    match s {
        Link::Off | Link::Searching => "No monitor",
        Link::Connecting => "Connecting",
        Link::Connected => "Not ready",
        Link::Ready => "Ready",
        Link::Asleep => "Asleep",
        Link::Error => "Monitor fault",
    }
}

/// The launch monitor is always in view when it is used.
fn sensor(p: &mut Kids, t: &Theme, low: f32, round: &Round) {
    // In first person the flag stands in the middle, up to the upper edge: there it is between the middle and the wind.
    let wind = if t.small { 190.0 } else { 240.0 } + (t.text - 1.0).max(0.0) * 90.0;
    let usual = (t.size.x - if t.small { 530.0 } else { 560.0 }).max(300.0);
    let beside = t.size.x * (0.5 - t.line) - wind - t.edge - (t.size.x * 0.03).max(30.0);
    // With no room left there, on the other side, right of the hole.
    let enough = if t.small { 150.0 } else { 220.0 };
    // The range has the buttons for its flags there.
    let corner = 330.0 + if round.plan.course == RANGE_AT { 90.0 } else { 0.0 };
    let other = t.line > 0.0 && beside < enough;
    let beside = if other { t.size.x * (0.5 + t.line) - corner - t.edge - 30.0 } else { beside }.max(150.0);
    let eyes = if other {
        (UiRect::left(px(t.edge + corner)), JustifyContent::Start)
    } else {
        (UiRect::right(px(t.edge + wind)), JustifyContent::End)
    };
    if t.tall {
        // It stands in the corner, under the score.
        return;
    }
    let places: [(UiRect, JustifyContent, f32, fn(&See) -> bool); 2] = [
        (UiRect::left(px(if t.small { 110.0 } else { 0.0 })), JustifyContent::Center, usual, |s| status_on(s) && !s.r.bare()),
        (eyes.0, eyes.1, beside, |s| status_on(s) && s.r.bare()),
    ];
    for (padding, justify_content, most, on) in places {
        let row = Node { width: percent(100), top: px(low), justify_content, padding, ..row(0.0) };
        p.spawn((pinned(row), When(on))).with_children(|p| status(p, t, most));
    }
}

fn status_on(s: &See) -> bool {
    // Nobody hits a ball because it says Ready while the last one still flies.
    let idle = s.m.status.state == Link::Ready && !s.m.armed && s.m.refused.as_ref().is_none_or(|r| r.1 >= 6.0);
    s.real()
        && !idle
        && !feast(s)
        && s.h.lesson.is_none()
        && !matches!(s.h.stage, Stage::Loading | Stage::Flyover | Stage::HoleOver)
}

/// Upright the ball flies there, and then a word stands there.
fn status_tall(s: &See) -> bool {
    status_on(s) && s.h.stage != Stage::Flight && !s.word
}

fn status(p: &mut Kids, t: &Theme, most: f32) {
    p.spawn((
        Node {
            padding: UiRect::axes(px(18), px(9)),
            border_radius: round(22.0),
            align_items: AlignItems::Center,
            // The hole on the left, wind and menu on the right.
            max_width: px(most),
            ..col(2.0)
        },
        glass(),
        Firm,
    ))
    .with_children(|p| {
        let far = if t.tall {
            27.0 / t.text.max(1.0)
        } else if t.small {
            27.0
        } else {
            40.0
        };
        // One of the two at a time, there is little room.
        p.spawn((Node { max_width: percent(100), ..row(9.0) }, When(|s| s.m.refused.as_ref().is_none_or(|r| r.1 >= 6.0))))
            .with_children(|p| {
                for (size, on) in [(14.0, (|s| !s.r.bare()) as fn(&See) -> bool), (far * 0.62, |s| s.r.bare())] {
                    p.spawn((
                        Node {
                            width: px(size),
                            height: px(size),
                            flex_shrink: 0.0,
                            border_radius: round(size * 0.5),
                            ..default()
                        },
                        BackgroundColor(Color::WHITE),
                        Tint(|s| hue(state_ink(s.t, s.m.status.state))),
                        When(on),
                    ));
                }
                // In first person all of it is for somebody two or three steps away: few words, large.
                let e = live(p, t, far, Face::Heavy, Color::WHITE, |_| "Ready".into());
                p.commands_mut().entity(e).insert(When(|s| s.r.bare() && s.m.status.state == Link::Ready));
                p.spawn((
                    Node { flex_shrink: 1.0, min_width: px(0), ..col(0.0) },
                    When(|s| s.r.bare() && s.m.status.state != Link::Ready),
                ))
                .with_children(|p| {
                    live(p, t, far, Face::Heavy, Color::WHITE, |s| from_afar(s.m.status.state).into());
                });
                let e = live(p, t, if t.tall { (SMALL + 1.0) / t.text.max(1.0) } else { BODY }, Face::Heavy, Color::WHITE, |s| {
                    let word = match s.m.status.state {
                        Link::Ready if s.h.stage == Stage::Aim => "Ready, hit when you like",
                        Link::Ready => "Ready",
                        _ => return brief(&s.m.status),
                    };
                    let b =
                        s.m.status.battery.map_or(String::new(), |b| {
                            if s.t.tall { format!("  \u{b7}  {b}%") } else { format!("   Battery {b}%") }
                        });
                    format!("{word}{b}")
                });
                p.commands_mut().entity(e).insert(When(|s| !s.r.bare()));
            });
        for (size, on) in [
            (SMALL, (|s| s.m.refused.as_ref().is_some_and(|r| r.1 < 6.0) && !s.r.bare()) as fn(&See) -> bool),
            (far * 0.72, |s| s.m.refused.as_ref().is_some_and(|r| r.1 < 6.0) && s.r.bare()),
        ] {
            let e = live(p, t, size, Face::Semi, hue(0xFFD98A), |s| s.m.refused.as_ref().map_or(String::new(), |r| r.0.clone()));
            p.commands_mut().entity(e).insert(When(on));
        }
    });
}

/// What the corner of the button for going on takes of the lower edge.
const CORNER: f32 = 72.0;

/// Says how to go on when there is nothing else to press.
fn skip(p: &mut Kids, t: &Theme, edge: f32, low: f32) {
    let above = low + if t.small { 172.0 } else { 194.0 };
    // With the numbers at the left there is the tip, and beside it room for one button above the other.
    let one = !t.tall && t.line > RIGHT;
    let over = if one { above } else { low + if t.small { 268.0 } else { 378.0 } };
    p.spawn((
        Lift(px(low), px(if t.tall { low } else { above }), px(if t.tall { low } else { over })),
        pinned(Node { right: px(edge), bottom: px(low), align_items: AlignItems::End, ..row(10.0) }),
        When(|s| matches!(s.h.stage, Stage::Flyover | Stage::Flight | Stage::Rest | Stage::Replay)),
    ))
    .with_children(|p| {
        let replay = |p: &mut Kids, on: fn(&See) -> bool| {
            p.spawn((Node { ..row(0.0) }, When(on))).with_children(|p| {
                let e = knob(p, t, Icon::Replay, if t.tall { 60.0 } else { 56.0 }, Tap::Act(Act::Replay));
                p.commands_mut().entity(e).insert(Firm);
            });
        };
        // Over the other button there is no room above the numbers of first person.
        if t.tall {
            replay(p, |s| s.h.stage == Stage::Rest && s.h.last.is_some());
        } else if !one {
            replay(p, |s| s.h.stage == Stage::Rest && s.h.last.is_some() && s.r.bare());
        }
        p.spawn((Node { ..row(0.0) }, When(|s| s.h.stage == Stage::Rest && again(s) && !s.r.bare()))).with_children(|p| {
            button(p, t, Style::Light, None, "Mulligan", Tap::Act(Act::Mulligan));
        });
        p.spawn((row(0.0), When(|s| !s.r.bare()))).with_children(|p| drops(p, t, Stage::Rest));
        p.spawn(Node { align_items: AlignItems::End, ..col(8.0) }).with_children(|p| {
            if one {
                replay(p, |s| s.h.stage == Stage::Rest && s.h.last.is_some());
            } else if !t.tall {
                replay(p, |s| s.h.stage == Stage::Rest && s.h.last.is_some() && !s.r.bare());
            }
            let e = button(p, t, Style::Main, Some(Icon::Right), "", Tap::Act(Act::Next));
            p.commands_mut().entity(e).insert(Firm);
        });
    });
    p.spawn((pinned(Node { left: px(edge), top: px(low), ..row(0.0) }), When(|s| s.h.stage == Stage::Replay))).with_children(
        |p| {
            chip(p, t, Some(Icon::Replay), "Replay", hue(CORAL), Color::WHITE);
        },
    );
}

type Live<'w, 's, C, X> = Query<'w, 's, (&'static C, &'static mut X)>;

fn follow(
    hud: Res<Hud>,
    t: Res<Theme>,
    me: Res<Profile>,
    round: Option<Res<Round>>,
    m: Res<Monitor>,
    book: Res<Book>,
    g: Res<Gallery>,
    mut nodes: ParamSet<(
        Live<When, Node>,
        Live<Tall, Node>,
        Query<(&Spot, &mut Drift, &mut Node, &mut Visibility, &ComputedNode)>,
        Live<Lift, Node>,
        Live<Beside, Node>,
        Query<&mut Node, With<Span>>,
    )>,
    firm: Query<(&ComputedNode, &UiGlobalTransform), With<Firm>>,
    mut words: Query<(&Words, &mut Text)>,
    mut turns: ParamSet<(Live<Turn, UiTransform>, Live<Dot, UiTransform>, Live<Flip, UiTransform>, Live<Place, UiTransform>)>,
    mut tints: Query<(&Tint, Option<&mut TextColor>, Option<&mut BackgroundColor>)>,
    mut icons: ParamSet<(Live<Glyph, ImageNode>, Query<&mut ImageNode, With<Portrait>>)>,
    (time, word): (Res<Time>, Res<Word>),
) {
    let Some(r) = round else { return };
    let s = See { h: &hud, t: &t, me: &me, r: &r, m: &m, word: word.0 };
    for (f, mut n) in &mut nodes.p0() {
        let d = if (f.0)(&s) { Display::Flex } else { Display::None };
        if n.display != d {
            n.display = d;
        }
    }
    for (f, mut n) in &mut nodes.p1() {
        let v = percent((f.0)(&s).clamp(0.0, 1.0) * 100.0);
        if n.height != v {
            n.height = v;
        }
    }
    for (f, mut n) in &mut nodes.p3() {
        let v = match s.real() && hud.stage == Stage::Rest && told(&s) {
            true if s.r.bare() => f.2,
            true => f.1,
            _ => f.0,
        };
        if n.bottom != v {
            n.bottom = v;
        }
    }
    for (b, mut n) in &mut nodes.p4() {
        let (v, low) = b.at(&s);
        let (v, low) = (px(v), px(low));
        if n.margin.left != v || n.bottom != low {
            (n.margin.left, n.bottom) = (v, low);
        }
    }
    for mut n in &mut nodes.p5() {
        let v = px(span(&s));
        if n.height != v {
            n.height = v;
        }
    }
    for (f, mut tr) in &mut turns.p3() {
        tr.set_if_neq((f.0)(&s));
    }
    for (f, mut tr) in &mut turns.p2() {
        // Upright the club is on the left.
        let left = if t.tall { me.settings.meter != MeterSide::Right } else { me.settings.left_handed };
        let to = if left {
            UiTransform { translation: Val2::px(f.0, 0.0), ..UiTransform::from_scale(Vec2::new(-1.0, 1.0)) }
        } else {
            default()
        };
        tr.set_if_neq(to);
    }
    let rim = Vec2::new(t.rim.left, t.rim.top);
    let mut blocks: Vec<Rect> = firm
        .iter()
        .filter(|f| !f.0.is_empty())
        .map(|(n, g)| {
            let k = n.inverse_scale_factor;
            Rect::from_center_size(g.translation * k - rim, n.size * k).inflate(8.0)
        })
        .collect();
    let seen = [hud.golfer, hud.caddie, hud.pole.filter(|_| s.aiming())];
    blocks.extend(seen.into_iter().flatten().map(|r| Rect { min: r.min / t.unit - rim, max: r.max / t.unit - rim }.inflate(8.0)));
    let room = Rect::from_corners(Vec2::ZERO, t.size);
    let mut tags = nodes.p2();
    let mut tags: Vec<_> = tags.iter_mut().collect();
    tags.sort_by_key(|x| x.1.order);
    for (f, mut drift, mut n, mut vis, own) in tags {
        let at = (f.0)(&s)
            .map(|p| p / t.unit - rim)
            .filter(|p| p.x > -60.0 && p.x < t.size.x + 60.0 && p.y > -20.0 && p.y < t.size.y + 40.0);
        let Some(p) = at else {
            drift.way = None;
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let size = own.size * own.inverse_scale_factor;
        let side = (size.x * 0.5 + 8.0).clamp(70.0, t.size.x * 0.5);
        let p = p.clamp(Vec2::new(side, 150.0), (t.size - Vec2::new(side, 40.0)).max(Vec2::new(side, 150.0)));
        // The tag stands on its point.
        let tag = Rect::from_corners(p - Vec2::new(size.x * 0.5, size.y), p + Vec2::X * size.x * 0.5);
        let to = drift.aim(tag, &blocks, room);
        // The flag keeps its tag until the swing, but not where the caddie leaves no room for it.
        let far = to.is_none_or(|o| {
            o.length()
                > if drift.order >= NAMES {
                    60.0
                } else if drift.lost {
                    90.0
                } else {
                    130.0
                }
        });
        drift.lost = far && (drift.order > 1 || hud.stage == Stage::Swing || hud.caddie.is_some())
            || drift.lost && hud.stage == Stage::Swing
            // An upright picture may have no place at all for it, or one that is too far away.
            || t.tall && to.is_none_or(|o| o.length() > 200.0);
        let to = to.unwrap_or(drift.off);
        let show = if drift.lost { Visibility::Hidden } else { Visibility::Inherited };
        let fresh = vis.set_if_neq(show);
        if drift.lost {
            drift.way = None;
            continue;
        }
        // Gently, but out of the way at once.
        let now = Rect { min: tag.min + drift.off, max: tag.max + drift.off };
        let rate = if blocks.iter().any(|b| !now.intersect(*b).is_empty()) { 24.0 } else { 7.0 };
        drift.off = if fresh { to } else { drift.off.lerp(to, 1.0 - (-time.delta_secs() * rate).exp()) };
        blocks.push(Rect { min: tag.min + to, max: tag.max + to }.inflate(4.0));
        let mut p = p + drift.off;
        if t.tall {
            // Also while it is still on its way.
            let half = (size.x * 0.5).min(t.size.x * 0.5);
            p.x = p.x.clamp(half, t.size.x - half);
        }
        (n.left, n.top) = (px(p.x.round()), px(p.y.round()));
    }
    for (f, mut w) in &mut words {
        let v = (f.0)(&s);
        if w.0 != v {
            w.0 = v;
        }
    }
    for (f, mut tr) in &mut turns.p0() {
        let v = Rot2::radians((f.0)(&s));
        if tr.rotation != v {
            tr.rotation = v;
        }
    }
    for (f, mut tr) in &mut turns.p1() {
        let at = (f.1)(&s).clamp_length_max(1.0) * f.0;
        tr.translation = Val2::px(at.x, -at.y);
    }
    for (f, text, back) in &mut tints {
        let c = (f.0)(&s);
        // Text has a background too, which must stay clear.
        if let Some(mut x) = text {
            x.set_if_neq(TextColor(c));
        } else if let Some(mut x) = back {
            x.set_if_neq(BackgroundColor(c));
        }
    }
    for (f, mut i) in &mut icons.p0() {
        let want = t.icons.get(&(f.0)(&s)).cloned().unwrap_or_default();
        if i.image != want {
            i.image = want;
        }
    }
    if let Some((who, _)) = &hud.speech {
        let id = book.golfers.iter().find(|g| g.name == *who).map(|g| me.settings.worn(g));
        let friend = || book.golfers.iter().flat_map(|g| &g.friends).find(|f| f.name == *who).map(|f| f.model.as_str());
        let id = id.or_else(friend).unwrap_or("bruno_v3");
        if let Some(face) = g.faces.get(id) {
            for mut i in &mut icons.p1() {
                if i.image != *face {
                    i.image = face.clone();
                }
            }
        }
    }
}

/// What the last ball of a game was worth, in large letters. Nothing where the lie of the ball says it.
fn worth(r: &Round, me: &Profile) -> Option<(String, u32)> {
    let c = r.contest.as_ref()?;
    let (ball, u) = (c.sheets[r.turn].balls.last()?, me.settings.units);
    let bad = 0xFFB4AD;
    Some(match (c.sport, ball.points, ball.metres) {
        (Sport::Boats, 0, _) => ("Missed".into(), bad),
        (Sport::Boats, ..) => ("Sunk!".into(), SUN),
        (Sport::Drive, _, Some(d)) => (format!("{:.0} {}", u.distance(d), u.short()), WHITE),
        (Sport::Drive, ..) => ("Off the fairway".into(), bad),
        (Sport::Pin, _, Some(d)) if d > 0.0 => (format!("{} away", u.putt(d)), WHITE),
        (Sport::Pin, ..) => return None,
        (_, 0, _) => ("No points".into(), bad),
        (_, 1, _) => ("1 point!".into(), WHITE),
        (s, n, _) => (format!("{n} points!"), if n >= if s.is_drill() { 80 } else { POINTS[0] } { SUN } else { WHITE }),
    })
}

fn pop(
    mut p: ResMut<Pop>,
    mut moments: MessageReader<Moment>,
    mut root: Query<(&Children, &mut UiTransform), With<PopText>>,
    mut words: Query<(&mut Text, &mut TextColor)>,
    time: Res<Time>,
    t: Res<Theme>,
    (monitor, round, me): (Res<Monitor>, Option<Res<Round>>, Res<Profile>),
    (mut word, wow): (ResMut<Word>, Option<Res<crate::wow::Wow>>),
) {
    let (bare, real) = round.as_ref().map_or((false, false), |r| (r.bare(), r.real()));
    for m in moments.read() {
        let worth = round.as_ref().filter(|_| matches!(m, Moment::Rest { .. })).and_then(|r| worth(r, &me));
        let (s, ink) = match m {
            _ if let Some(w) = worth => w,
            // The numbers say it, and what was said about the ball before is over.
            Moment::Strike { .. } if bare => (String::new(), WHITE),
            Moment::Rest { outcome: Outcome::InPlay, .. } if bare => continue,
            Moment::Strike { contact, club, .. } if *club != Club::Putter => match contact {
                Contact::Perfect => ("Perfect!".into(), SUN),
                Contact::Great => ("Great strike".into(), WHITE),
                Contact::Good => ("Good strike".into(), WHITE),
                _ if monitor.kind != SensorKind::Off && real => continue,
                c => (c.label().to_string(), 0xFFB4AD),
            },
            Moment::Rest { outcome: Outcome::Water, .. } => ("In the water".into(), 0x9ADBFF),
            Moment::Rest { outcome: Outcome::OutOfBounds, .. } => ("Out of bounds".into(), 0xFFB4AD),
            Moment::Freed => ("Free drop".into(), WHITE),
            Moment::Rest { outcome: Outcome::Holed, .. } => ("In the hole!".into(), SUN),
            // The banner says it.
            Moment::Cheer(s) if *s > Size::Short => (String::new(), WHITE),
            Moment::Rest { feeling: Feeling::Thrilled, outcome: Outcome::InPlay, .. } => ("What a shot!".into(), SUN),
            _ => continue,
        };
        *p = Pop { text: s, ink, age: 0.0 };
    }
    p.age += time.delta_secs();
    // A comic word says it better.
    let comic = wow.is_some_and(|w| w.speaks());
    if comic {
        p.text.clear();
    }
    let Ok((kids, mut tr)) = root.single_mut() else { return };
    let on = p.age < 1.5 && !p.text.is_empty();
    word.0 = on || comic;
    for k in kids {
        if let Ok((mut w, mut c)) = words.get_mut(*k) {
            let want = if on { p.text.as_str() } else { "" };
            if w.0 != want {
                w.0 = want.into();
            }
            let a = ((1.5 - p.age) / 0.25).clamp(0.0, 1.0);
            c.0 = fade(p.ink, a);
        }
    }
    if on {
        let k = if t.calm { 1.0 } else { (p.age / 0.22).min(1.0) };
        // Overshoots a little, then settles.
        let s = 1.0 + 1.9 * (k - 1.0).powi(3) + 0.9 * (k - 1.0).powi(2);
        tr.scale = Vec2::splat(s.max(0.05));
    }
}

/// Whether words this wide go to the right of the face: to the nearer side with room for them, or else to the wider one.
fn beside(face: Rect, wide: f32, free: (f32, f32)) -> bool {
    let (left, right) = (face.min.x - free.0, free.1 - face.max.x);
    match (left >= wide, right >= wide) {
        (true, true) => face.center().x * 2.0 <= free.0 + free.1,
        (false, false) => right >= left,
        (_, r) => r,
    }
}

/// What is said and the word after a strike keep off the golfer's face and off the card.
fn aside(
    (hud, t, p, time): (Res<Hud>, Res<Theme>, Res<Pop>, Res<Time>),
    banner: Option<Res<crate::party::Party>>,
    mut rows: Query<(&mut Aside, &mut UiTransform, &Children, Has<PopText>)>,
    mut nodes: Query<(&mut Node, &ComputedNode)>,
    panels: Query<(&ComputedNode, &UiGlobalTransform), (Or<(With<Firm>, With<Solid>)>, Without<Talk>)>,
    mut seen: Local<Option<Rect>>,
) {
    let rim = Vec2::new(t.rim.left, t.rim.top);
    let middle = t.size.x * 0.5;
    let all = Rect::from_corners(Vec2::ZERO, t.size);
    // Far away nobody minds.
    let face = hud
        .face
        .map(|r| Rect { min: r.min / t.unit - rim, max: r.max / t.unit - rim })
        .filter(|r| r.height() > t.size.y * 0.05 && !r.intersect(all).is_empty())
        .map(|r| r.inflate(24.0));
    let jump = |a: Rect, b: Rect| a.center().distance(b.center()) > t.size.x * 0.06;
    let cut = match (*seen, face) {
        (Some(a), Some(b)) => jump(a, b),
        (a, b) => a.is_some() != b.is_some(),
    };
    *seen = face;
    let panels: Vec<_> = panels
        .iter()
        .filter(|f| !f.0.is_empty())
        .map(|(n, g)| {
            let k = n.inverse_scale_factor;
            Rect::from_center_size(g.translation * k - rim, n.size * k).inflate(8.0)
        })
        .filter(|r| r.width() < t.size.x * 0.6)
        .collect();
    // The word goes under what is said.
    let mut under = 0.0f32;
    let mut rows: Vec<_> = rows.iter_mut().collect();
    rows.sort_by_key(|r| r.3);
    for (mut a, mut tr, kids, word) in rows {
        let Some((mut n, own)) = kids.first().and_then(|k| nodes.get_mut(*k).ok()) else { continue };
        let card = hud.lesson.as_ref().filter(|l| l.shown).map(|l| l.text.as_str());
        let words = if word { p.text.as_str() } else { card.or(hud.speech.as_ref().map(|s| s.1.as_str())).unwrap_or_default() };
        if a.said != words || a.stage != Some(hud.stage) {
            *a = Aside { said: words.into(), stage: Some(hud.stage), fresh: 6, ..default() };
        }
        a.fresh = if cut { 3 } else { a.fresh.saturating_sub(1) };
        if a.fresh > 0 {
            a.side = None;
        }
        let size = own.size * own.inverse_scale_factor;
        if t.tall && word {
            // There is sky enough above every head.
            continue;
        }
        let (usual, top, wide, high) = if word {
            let usual = t.size.y * WORD_TOP;
            (usual, usual.max(under), size.x + 16.0, size.y)
        } else {
            // The next line may be as wide as it gets.
            let low = if t.tall { UNDER } else { low(&t) };
            under = if own.is_empty() { under } else { low + size.y + 6.0 };
            if t.tall {
                // In the sky over everybody's head.
                if n.max_width != px(talk_width(&t)) {
                    n.max_width = px(talk_width(&t));
                }
                // One at a time: the word is short. Beside the card of a hole the banner has the place.
                let feast = hud.stage == Stage::HoleOver && banner.as_ref().is_some_and(|b| b.big());
                let scale = Vec2::splat(if feast || p.age < 1.5 && !p.text.is_empty() { 0.0 } else { 1.0 });
                if tr.scale != scale {
                    tr.scale = scale;
                }
                // The card of a hole lifts the golfer, and the name of the hole is gone.
                let up = Val2::px(0.0, if hud.stage == Stage::HoleOver { 14.0 - UNDER } else { 0.0 });
                if tr.translation != up {
                    tr.translation = up;
                }
                continue;
            }
            (low, low, talk_width(&t), size.y.max(76.0))
        };
        let zone = Rect::new(middle - wide * 0.5, top, middle + wide * 0.5, top + high);
        // The card of a hole is on the right, even over the golfer.
        let over = hud.stage == Stage::HoleOver;
        let at = if over { middle } else { face.map_or(0.0, |f| f.center().x) };
        let mut free = (t.edge, t.size.x - t.edge);
        for r in panels.iter().filter(|r| r.max.y > zone.min.y && r.min.y < zone.max.y) {
            if r.center().x < at { free.0 = free.0.max(r.max.x) } else { free.1 = free.1.min(r.min.x) }
        }
        if a.side.is_none()
            && let Some(f) = face.filter(|f| !f.intersect(zone).is_empty() || zone.max.x > free.1)
        {
            a.side = Some(beside(f, wide, free));
        }
        let (mut to, mut most, mut share) = (Vec2::new(0.0, top - usual), talk_width(&t), 1.0);
        if let (Some(right), Some(f)) = (a.side, face) {
            let room = if right { (f.max.x, free.1) } else { (free.0, f.min.x) };
            let have = (room.1 - room.0).max(LEAST);
            most = most.min(have);
            share = if word { (have / wide).min(1.0) } else { 1.0 };
            let half = if word { wide * share } else { size.x.min(most) } * 0.5;
            // No further than it has to.
            to.x = if right { (room.0 + half).max(middle) } else { (room.1 - half).min(middle) } - middle;
            // In a narrow window there may be no room beside the face: a card stays on the screen all the same.
            if card.is_some() && !word {
                let most = (middle - half).max(0.0);
                to.x = to.x.clamp(-most, most);
            }
        }
        if over && !word {
            most = most.min((free.1 - free.0).max(LEAST));
            let half = size.x.min(most) * 0.5;
            to.x = to.x.min(free.1 - half - middle).max(free.0 + half - middle);
        }
        if !word && n.max_width != px(most) {
            n.max_width = px(most);
        }
        if word && p.age < 1.5 {
            tr.scale *= share;
        }
        a.off = if a.fresh > 0 { to } else { a.off.lerp(to, 1.0 - (-time.delta_secs() * 9.0).exp()) };
        let v = Val2::px(a.off.x.round(), a.off.y.round());
        if tr.translation != v {
            tr.translation = v;
        }
    }
}

/// The card at the end of a hole.
fn over(
    mut commands: Commands,
    hud: Res<Hud>,
    (t, book, me, crew, desk): (Res<Theme>, Res<Book>, Res<Profile>, Res<Roster>, Res<Desk>),
    (monitor, g): (Res<Monitor>, Res<Gallery>),
    round: Option<Res<Round>>,
    old: Query<Entity, With<OverRoot>>,
    mut taps: MessageReader<Tapped>,
) {
    taps.clear();
    let show = hud.stage == Stage::HoleOver && !hud.paused && hud.over.is_some();
    if !show || t.is_changed() || g.is_changed() {
        old.iter().for_each(|e| commands.entity(e).despawn());
        if !show {
            return;
        }
    } else if !old.is_empty() {
        return;
    }
    let c = Ctx {
        t: &t,
        book: &book,
        me: &me,
        crew: &crew,
        desk: &desk,
        hud: &hud,
        round: round.as_deref(),
        monitor: &monitor,
        g: &g,
        news: &crate::update::News::None,
        open: None,
        shop: &default(),
    };
    commands.spawn((OverRoot, Top, GlobalZIndex(4), t.area())).with_children(|p| super::course::hole_over(p, &c));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_slope_is_the_other_way_round_for_left_handed_players() {
        assert_eq!(at_the_feet((0.0, 4.0), false), "Ball above feet");
        assert_eq!(at_the_feet((0.0, 4.0), true), "Ball below feet");
        assert_eq!(at_the_feet((3.0, -4.0), true), "Uphill 3\u{b0}  \u{b7}  Ball above feet");
        assert_eq!(at_the_feet((-3.0, 1.0), true), "Downhill 3\u{b0}");
    }

    #[test]
    fn tags_go_the_shortest_way_and_stay_there() {
        let room = Rect::new(0.0, 0.0, 1200.0, 700.0);
        let tag = |x: f32, y: f32| Rect::new(x, y, x + 180.0, y + 32.0);
        let bar = Rect::new(400.0, 100.0, 440.0, 340.0);
        let moved = |x: f32, y: f32| Drift::default().aim(tag(x, y), &[bar], room).unwrap();
        assert_eq!(moved(100.0, 150.0), Vec2::ZERO);
        assert_eq!(moved(230.0, 150.0), Vec2::new(-10.5, 0.0));
        assert_eq!(moved(430.0, 200.0), Vec2::new(10.5, 0.0));
        assert_eq!(moved(330.0, 80.0), Vec2::new(0.0, -12.5));
        // Past the next thing too, and never out of the picture.
        let two = [bar, Rect::new(150.0, 100.0, 230.0, 340.0)];
        assert_eq!(Drift::default().aim(tag(225.0, 300.0), &two, room), Some(Vec2::new(0.0, 40.5)));
        assert_eq!(Drift::default().aim(tag(225.0, 200.0), &two, room), Some(Vec2::new(0.0, -132.5)));
        assert_eq!(Drift::default().aim(tag(40.0, 200.0), &[Rect::new(100.0, 0.0, 190.0, 340.0)], room).unwrap().x, 150.5);
        // Somebody waves: the tag keeps to its side.
        let mut d = Drift::default();
        let sides: Vec<f32> = (0..40)
            .map(|i| (i as f32 * 0.7).sin() * 40.0)
            .map(|w| d.aim(tag(300.0, 200.0), &[Rect::new(340.0 - w, 90.0, 442.0 + w, 600.0)], room).unwrap().x)
            .collect();
        assert!(sides.iter().all(|x| x.signum() == sides[0].signum() && *x != 0.0), "{sides:?}");
    }
}

#[cfg(test)]
mod letters {
    use super::*;

    #[test]
    fn the_largest_letters_are_all_that_is_said_with_them() {
        let said = [
            "Perfect!",
            "Great strike",
            "Good strike",
            "In the water",
            "Out of bounds",
            "Free drop",
            "In the hole!",
            "What a shot!",
            "50 points!",
            "No points",
            "Missed",
            "Sunk!",
            "230 yd",
            "Off the fairway",
            "12 ft away",
            "3.7 m away",
        ];
        let said = said.into_iter().chain([Contact::Poor, Contact::Fair].map(Contact::label));
        let missing: String = said.flat_map(|s| s.chars()).filter(|c| !LARGE.contains(*c)).collect();
        assert_eq!(missing, "");
    }
}
