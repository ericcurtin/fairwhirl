// SPDX-License-Identifier: Apache-2.0
//! The interface: theme, pointer, keyboard and controller navigation, screens.

pub mod bag;
mod course;
mod cup;
pub mod draw;
#[cfg(test)]
pub mod fits;
pub mod focus;
mod friends;
pub mod gallery;
mod games;
#[cfg(test)]
mod graph;
pub mod hints;
pub mod hud;
pub mod ink;
pub mod kit;
#[cfg(test)]
mod manual;
mod maps;
mod menus;
pub use course::first_name;
pub use menus::kind_name;
pub mod numbers;
mod players;
mod progress;
mod range;
mod rules;
mod shelf;
pub mod stage;

use crate::display::PHONE;
use crate::world::mips::blocks;
use crate::{
    app::{
        Act, Book, CREW, Colours, Field, Hud, LIGHTS, MeterSide, Mode, Monitor, Plan, Play, Profile, Round, Scheme, Screen, Seat,
        SensorKind, SensorView, Short, Stage, Toast, ToastKind, Updates,
    },
    camera::Front,
    director::{across, upright},
    insets::Insets,
    pad::{self, Pads},
    play::{
        Game,
        input::Busy,
        kept::{Kept, Resume, Unfinished},
        rival,
    },
    quality::Tier,
    roster::Roster,
    shop::{Shop, Wish},
    store::{Folder, Line, Pen},
    turn::{Hold, Turn},
    update::News,
};
use bevy::{
    camera::RenderTarget,
    image::CompressedImageFormatSupport,
    input::{
        keyboard::{Key, KeyboardInput},
        mouse::MouseWheel,
        touch::{TouchInput, TouchPhase},
    },
    prelude::{State, *},
    ui::*,
    window::{PrimaryWindow, RawHandleWrapper},
};
use draw::Icon;
use fairwhirl_content::course::{Hole, RANGE_AT};
use fairwhirl_core::{
    Value,
    bests::Size,
    games::{Grade, Sport},
    group::{Count, Friends, MOST, STAKES, Team},
    help::{Curve, Power},
    house::{Again, Blow, CLOCKS, Circle, Flag, House, Soil, Turns},
    names,
    range::{EVERY, FAR, Goal, STEP},
    round::{GIMMES, Limit, ONES, PuttRule, Putting, TWOS, Tees},
    swing::Assist,
    units::Units,
};
use focus::Focus;
use gallery::Gallery;
use kit::*;

/// What a press does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tap {
    Go(Screen),
    Back,
    Quit,
    Act(Act),
    /// Look at a golfer, then take them.
    Golfer(usize),
    Outfit(u8),
    Take,
    /// In or out of the next round.
    Seat(u64),
    /// Into the next team, and the name and colour of a team.
    Move(u64),
    Team(u8),
    /// Another golfer for this seat.
    Swap(usize),
    AddGuest,
    /// A new player, or a change to one we know.
    NewPlayer,
    Edit(u64),
    Letter(char),
    Erase,
    /// The field with the name.
    Type,
    /// Another page of the keyboard on screen, or putting it away.
    Letters(u8),
    ShowKeys,
    Colour(u8),
    Favourite(usize),
    SaveName,
    BeGuest,
    /// Look at somebody's numbers.
    Look(u64),
    /// The other one to compare with.
    Versus(u64),
    PlayAs(u64),
    Delete(u64),
    ReallyDelete(u64),
    Restore(u64),
    Export(u64),
    Import(usize),
    /// The putting rule whose marks are shown.
    Board(i32),
    Tab(u8),
    Award(usize),
    Hole(usize),
    /// This course of the shelf is played next.
    Pick(usize),
    Fetch(usize),
    Halt(usize),
    /// Delete it, after a second press.
    Drop(usize),
    ReallyDrop(usize),
    Length(i32),
    Mode(i32),
    /// Nobody, or the golfer to play a match against.
    Against(i32),
    Rule(i32),
    Fringe,
    /// Another distance for gimmes.
    Gimme(i32),
    Tees(i32),
    /// This player of a group hits real balls, or swings on the screen.
    Thumb(u64),
    Start,
    /// From the range to the first hole of a round.
    Tee,
    /// To the range.
    Range,
    /// To the green beside it, to chip and putt, and which place to practise is chosen.
    Green,
    Place(usize),
    /// One of the games there, how hard it is, and off it goes.
    Sport(usize),
    Grade(usize),
    Contest,
    /// The round that was not over, or no more of it.
    CarryOn,
    /// The next day of the cup, and another cup, all of it or only the last day.
    Cup,
    NewCup(bool),
    LeaveIt,
    Lesson,
    Again,
    /// Clear the numbers of each club, or keep them.
    Clubs(bool),
    Set(Opt, i32),
    Sensor(SensorKind),
    /// This number after a real shot, or no longer. None: the usual ones.
    Number(Option<Value>),
    /// Another number for each club.
    Trend(i32),
    /// Another picture of the clubs, and the clubs that are held against each other.
    Picture(i32),
    First(i32),
    Second(i32),
    /// Another set of clubs, and one of them in or out.
    Bag(i32),
    Carried(fairwhirl_core::Club),
    /// To the range, for some balls with each club.
    Fit,
    /// Another club on the list of the range, or all.
    Of(i32),
    /// The list as a file for a spreadsheet.
    Table,
    Fire,
    Port(u16),
    Spin,
    /// The controls on the pause page, or the card again.
    Help,
    /// The booklet, in the browser.
    Manual,
    /// Look for a newer version, get it, or start it.
    Update,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opt {
    Units,
    Hand,
    Camera,
    Tips,
    Stays,
    Line,
    Light,
    FieldWind,
    FieldTo,
    FieldGoal,
    FieldEvery,
    FieldShort,
    FieldLong,
    Assist,
    Quality,
    Window,
    Vsync,
    Hold,
    Handheld,
    Music,
    Effects,
    Ambience,
    Text,
    Calm,
    Wild,
    Colours,
    Rumble,
    Reach,
    Meter,
    Scheme,
    Short,
    Distance,
    Altitude,
    AirWind,
    AirWarm,
    AirHigh,
    AirDamp,
    Firm,
    Stimp,
    Lies,
    StandardDay,
    Lan,
    Updates,
    Wifi,
    Goal(u8),
    Turns,
    Clock,
    Limit,
    Flag,
    Blow,
    Fairway,
    Green,
    Again,
    Circle,
    Bare,
    One,
    Two,
    Chip,
    Aims,
    HelpCurve,
    HelpPower,
    HelpPutts,
    HelpLies,
    /// What several people play for.
    Count,
    Sides,
    Small,
    Stake,
    /// All rules as they come out of the box.
    Usual,
}

#[derive(Message, Clone, Copy, Debug)]
pub struct Tapped(pub Tap);

/// Choices on the menus that are not saved.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Desk {
    /// The course of the next round, by its place in the book.
    pub course: usize,
    /// The course that may be deleted.
    pub doubt: Option<usize>,
    /// The golfer of the rival, by the place in the book. With two players any one means a match between them.
    pub against: Option<usize>,
    pub golfer: usize,
    pub tab: u8,
    pub award: usize,
    pub hole: usize,
    /// Index into [`LENGTHS`], and after them into [`KINDS`].
    pub length: usize,
    /// The holes picked one by one, in the order of the course.
    pub picked: Vec<usize>,
    /// The game on the range.
    pub sport: Sport,
    pub grade: Grade,
    /// Where to practise: the range, the green beside it, and after them the drills.
    pub place: usize,
    /// The page of the games or drills, while players are chosen for one.
    pub game: Option<Screen>,
    /// The new player a short and easy first round was chosen for.
    pub eased: Option<u64>,
    pub mode: Mode,
    /// Who plays the next round, in order.
    pub line: Vec<Seat>,
    /// Those who were moved into a team.
    pub teams: Vec<(u64, u8)>,
    /// The team that gets a name.
    pub team: Option<u8>,
    /// The name being typed, its colour, and whose it is: none for somebody new.
    pub typed: String,
    pub colour: u8,
    pub edit: Option<u64>,
    pub wrong: Option<&'static str>,
    /// The keyboard on screen, and which page of it. Phones have their own, except for a controller.
    pub keys: bool,
    /// The one of the phone was put away and is wanted back.
    pub again: bool,
    pub letters: u8,
    /// Whose numbers are open, and who they are held against.
    pub look: Option<u64>,
    pub versus: Option<u64>,
    pub sure: Option<u64>,
    pub rule: u8,
    /// The number that is shown for each club.
    pub trend: Value,
    /// What is shown of the clubs.
    pub picture: bag::Picture,
    pub first: Option<fairwhirl_core::Club>,
    /// The other club, or the same one as it was before.
    pub second: Option<(fairwhirl_core::Club, bool)>,
    /// Read from the book of real shots while somebody looks at it.
    pub times: Option<bag::Times>,
    /// Whose balls the list of the range shows. None: of all clubs.
    pub of: Option<fairwhirl_core::Club>,
    /// Where the last table went.
    pub saved: String,
    /// Exported players found on this device.
    pub files: Vec<std::path::PathBuf>,
    pub from: Screen,
}

impl Desk {
    /// Nobody first, then those who can be played against: with two players only each other.
    pub fn rivals(&self, me: &Profile, book: &Book) -> Vec<Option<usize>> {
        if self.line.len() == 2 {
            return vec![None, Some(0)];
        }
        let own = self.line.first().map_or(me.golfer.as_str(), |s| s.golfer.as_str());
        let others = (0..book.golfers.len()).filter(|i| book.golfers[*i].id != own).map(Some);
        std::iter::once(None).chain(others).collect()
    }

    /// What the course page says about it: who, and how strong or how it stood so far.
    pub fn against(&self, me: &Profile, book: &Book) -> (String, String) {
        let Some(i) = self.against.filter(|_| self.rivals(me, book).contains(&self.against)) else {
            let note = if self.line.len() == 2 { "Or a match, hole by hole." } else { "Or a match against another golfer." };
            return ("Against nobody".into(), note.into());
        };
        if self.line.len() == 2 {
            return ("Against each other".into(), "Whoever wins more holes.".into());
        }
        let g = &book.golfers[i];
        let (_, word) = rival::fit(me, &g.id, rival::real(me));
        let so_far = me.duels.get(&g.id).filter(|d| d.won + d.lost > 0);
        let so_far = so_far.map_or(String::new(), |d| format!(" You won {}, lost {}.", d.won, d.lost));
        (format!("Against {}", g.name.split(' ').next().unwrap_or(&g.name)), format!("{word}.{so_far}"))
    }

    /// The player picks the holes one by one.
    pub fn picks(&self) -> bool {
        !self.mode.free() && self.length == LENGTHS.len() + KINDS.len() - 1
    }

    /// Some of the holes, not one after the other.
    pub fn some(&self) -> bool {
        !self.mode.free() && self.length >= LENGTHS.len()
    }

    /// The holes of the next round, in order.
    pub fn list(&self, holes: &[Hole]) -> Vec<usize> {
        let all = holes.len();
        let of = |par| (0..all).filter(|i| holes[*i].par == par).collect::<Vec<_>>();
        let list = match self.length.checked_sub(LENGTHS.len()) {
            _ if self.mode.free() => vec![],
            None => (0..stretched(self.length, all)).map(|i| (self.hole + i) % all).collect(),
            Some(0) => of(3),
            Some(1) => of(5),
            _ => self.picked.iter().copied().filter(|i| *i < all).collect(),
        };
        if list.is_empty() { vec![self.hole] } else { list }
    }

    /// Another course: holes that were picked belong to the one before, and not every kind is on each.
    pub fn moved(&mut self, holes: &[Hole]) {
        self.hole = 0;
        self.picked.clear();
        if !offered(self.length, holes) {
            self.length = 0;
        }
    }

    /// How that is called, and which ones they are.
    pub fn stretch(&self, holes: &[Hole]) -> (String, String) {
        let list = self.list(holes);
        let name = match self.length.checked_sub(LENGTHS.len()) {
            _ if self.mode.free() => "1 hole".into(),
            None if self.length == 0 => format!("{} holes", holes.len()),
            None => LENGTHS[self.length].1.into(),
            Some(i) => KINDS[i].into(),
        };
        let said = |l: &[usize]| l.iter().map(|i| (i + 1).to_string()).collect::<Vec<_>>().join(", ");
        let note = match &list[..] {
            _ if self.picks() && self.picked.is_empty() => "Press the holes you want.".into(),
            [one] => format!("Hole {}", one + 1),
            [a, .., b] if !self.some() => format!("Hole {} to {}", a + 1, b + 1),
            [some @ .., last] if list.len() < 6 => format!("Holes {} and {}", said(some), last + 1),
            _ => format!("{} holes", list.len()),
        };
        (name, note)
    }

    /// The drill that is chosen as the place to practise.
    pub fn drill(&self) -> Option<Sport> {
        Sport::DRILLS.get(self.place.checked_sub(games::PLACES.len())?).copied()
    }
    /// Drops seats of people who are gone, and never leaves the line-up empty.
    fn tidy(&mut self, me: &Profile, crew: &Roster, last: &[u64]) {
        let there = |id: u64| crew.find(me, id).filter(|p| p.gone.is_none() && (p.guest || !p.name.is_empty()));
        if self.line.is_empty() && last.contains(&me.id) {
            self.line = last.iter().filter_map(|id| there(*id)).map(|p| Seat { who: p.id, golfer: p.golfer.clone() }).collect();
        }
        self.line.retain(|s| there(s.who).is_some());
        self.line.truncate(MOST);
        if self.line.is_empty() {
            self.line.push(Seat { who: me.id, golfer: me.golfer.clone() });
        }
    }
}

/// How many holes in a row. The first is the whole course, however many it has: see [`stretched`].
pub const LENGTHS: [(usize, &str); 4] = [(18, "18 holes"), (9, "9 holes"), (3, "3 holes"), (1, "1 hole")];

/// How many holes this length has on a course with so many.
pub fn stretched(length: usize, all: usize) -> usize {
    if length == 0 { all } else { LENGTHS[length].0 }
}

/// What can be chosen after them: those of par 3, those of par 5, and any.
pub const KINDS: [&str; 3] = ["Short holes", "Long holes", "Your own choice"];

/// Not every course has holes of all kinds, or more than nine. Where all are of one kind, that is just the whole course.
fn offered(length: usize, holes: &[Hole]) -> bool {
    if (1..LENGTHS.len()).contains(&length) {
        return LENGTHS[length].0 < holes.len();
    }
    let par = [3, 5].get(length.wrapping_sub(LENGTHS.len()));
    par.is_none_or(|par| holes.iter().any(|h| h.par == *par) && holes.iter().any(|h| h.par != *par))
}

/// One step of the wind on the range, m/s: two miles an hour.
const GUST: f32 = 0.894;

/// Where the wind of the range blows to, seen from the tee.
fn wind_words(to: u8) -> &'static str {
    [
        "from behind",
        "from behind, to the right",
        "to the right",
        "against you, to the right",
        "against you",
        "against you, to the left",
        "to the left",
        "from behind, to the left",
    ][to as usize % 8]
}

/// Where the line of a real ball runs away, in words.
fn line_words(line: f32) -> String {
    match (line * 100.0).round() as i32 {
        0 => "In the middle".into(),
        v => format!("{} % {}", v.abs(), if v > 0 { "right" } else { "left" }),
    }
}

/// The putting rule that is on the page, and whether it is the one for real balls: of whose turn it is in a round, else
/// of whoever is in play.
fn ruled(round: Option<&Round>, me: &Profile, desk: &Desk, on: &Screen) -> (PuttRule, bool) {
    // The page of the monitor is about real balls, whoever else plays.
    let real = *on == Screen::Sensor || me.settings.hits_real(desk.line.len());
    round.filter(|_| *on == Screen::Play).map_or((me.settings.rule_with(real), real), |r| (r.rule(), r.real()))
}

/// A first round is short and from the front, until the player picks something else.
fn ease(desk: &mut Desk, me: &mut Profile) {
    if me.novice() {
        if desk.eased != Some(me.id) {
            (desk.length, desk.hole, desk.eased) = (2, 0, Some(me.id));
            me.settings.rule.tees = Tees::Front;
        }
    } else if desk.eased.is_some_and(|e| e != me.id) {
        (desk.length, desk.eased) = (0, None);
    }
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            course: 0,
            doubt: None,
            against: None,
            golfer: 0,
            tab: 0,
            award: 0,
            hole: 0,
            length: 0,
            picked: vec![],
            sport: default(),
            grade: default(),
            place: 0,
            game: None,
            eased: None,
            mode: Mode::Stroke,
            line: vec![],
            teams: vec![],
            team: None,
            typed: String::new(),
            colour: 0,
            edit: None,
            wrong: None,
            keys: false,
            again: false,
            letters: 0,
            look: None,
            versus: None,
            sure: None,
            rule: 0,
            trend: Value::Carry,
            picture: default(),
            first: None,
            second: None,
            times: None,
            of: None,
            saved: String::new(),
            files: vec![],
            from: Screen::Home,
        }
    }
}

/// What screens are drawn from.
pub struct Ctx<'a> {
    pub t: &'a Theme,
    pub book: &'a Book,
    pub me: &'a Profile,
    pub crew: &'a Roster,
    pub desk: &'a Desk,
    pub hud: &'a Hud,
    pub round: Option<&'a Round>,
    pub monitor: &'a Monitor,
    pub g: &'a Gallery,
    pub news: &'a News,
    /// The round to carry on with.
    pub open: Option<&'a Kept>,
    pub shop: &'a Shop,
}

impl Ctx<'_> {
    /// Whether there is more than one course to look at.
    pub fn others(&self) -> bool {
        self.shop.open || self.book.courses.len() > 1
    }
}

#[derive(Component)]
pub struct Page;

/// Notices that nobody has seen yet.
#[derive(Resource, Default)]
pub struct Waiting(pub Vec<Toast>);

/// In the place of a player who is asked about: the round to carry on with.
pub const ROUND: u64 = u64::MAX;
pub const CUP: u64 = u64::MAX - 1;

#[derive(Resource, Default)]
struct Finger {
    id: Option<u64>,
    at: Option<Vec2>,
    from: Vec2,
    held: Option<Entity>,
    /// What it does. The page may be built again before the finger lifts.
    tap: Option<Tap>,
    dragged: bool,
    list: Option<Entity>,
}

/// How far each list was scrolled.
#[derive(Resource, Default)]
pub struct Places(std::collections::HashMap<&'static str, f32>);

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Tapped>()
            .add_message::<Play>()
            .init_resource::<Desk>()
            .init_resource::<Focus>()
            .init_resource::<Finger>()
            .init_resource::<Places>()
            .init_resource::<Waiting>()
            .init_resource::<Busy>()
            .init_resource::<Gallery>()
            .init_resource::<maps::Maps>()
            .insert_resource(ClearColor(hue(INK)))
            .add_plugins((stage::StagePlugin, hud::HudPlugin))
            // Before all others: the loading picture needs the letters, and files come in the order they are asked for.
            .add_systems(PreStartup, (theme, last_course))
            .init_resource::<Pads>()
            .add_systems(
                PreUpdate,
                (pad::read, fit, point, crate::display::switch, typing, focus::back, focus::nav)
                    .chain()
                    .after(bevy::input::InputSystems),
            )
            .add_systems(
                Update,
                (
                    dropped,
                    unplugged,
                    serve,
                    gallery::stock,
                    bag::look_back,
                    pages,
                    maps::sharpen,
                    enter,
                    feel,
                    toasts,
                    hints::show,
                    players::blink,
                    pad::arrow,
                    soften,
                )
                    .chain(),
            );
        focus::follow(app);
    }
}

/// The next round is where the last one was, if that course is still here.
fn last_course(mut desk: ResMut<Desk>, line: Option<Res<Line>>, book: Option<Res<Book>>) {
    desk.course = line.zip(book).and_then(|(l, b)| b.courses.iter().position(|c| c.id == l.1)).unwrap_or(0);
}

/// The ground of the loading picture, as strong as asked for.
pub fn cover(a: f32) -> impl Bundle {
    (pinned(Node { width: percent(100), height: percent(100), ..default() }), BackgroundColor(fade(crate::splash::BLUE, a)))
}

fn theme(
    mut commands: Commands,
    server: Res<AssetServer>,
    (mut images, mut shades): (ResMut<Assets<Image>>, ResMut<Assets<Shade>>),
    can: Option<Res<CompressedImageFormatSupport>>,
) {
    let font = |n: &str| server.load(format!("fonts/Aileron-{n}.otf"));
    let fades =
        [UVec2::new(256, 1), UVec2::new(1, 256)].map(|s| images.add(draw::fading(s, Color::WHITE, Color::WHITE.with_alpha(0.0))));
    // The window stays empty until they are done.
    let made = draw::pictures("drawn/first.bin", &draw::first(), &fairwhirl_content::courses()[0], blocks(can.as_deref()));
    let mut marks = made.into_iter().map(|i| images.add(i));
    let [emblem, ball, dial, needle] = std::array::from_fn(|_| marks.next().unwrap_or_default());
    commands.insert_resource(Theme {
        fonts: ["Regular", "SemiBold", "Bold", "Heavy", "BlackItalic"].map(font),
        icons: draw::ICONS.into_iter().zip(marks).collect(),
        emblem,
        dial,
        needle,
        ball,
        shades: kit::shades(&fades, &mut shades),
        fades,
        deep: images.add(draw::fading(UVec2::new(1, 256), hue(0x1B3A6B), hue(INK))),
        size: Vec2::new(1280.0, 800.0),
        unit: 1.0,
        small: false,
        tall: false,
        line: 0.0,
        turns: false,
        rim: default(),
        edge: 24.0,
        text: 1.0,
        foot: 0.0,
        calm: false,
        safe: false,
        known: false,
    });
}

/// Keeps the interface the same size to the eye on every screen.
fn fit(
    mut t: ResMut<Theme>,
    mut scale: ResMut<UiScale>,
    eye: Query<(&Camera, Option<&RenderTarget>), With<Front>>,
    window: Query<(&Window, Has<RawHandleWrapper>), With<PrimaryWindow>>,
    profile: Res<Profile>,
    insets: Res<Insets>,
    (pads, finger, screen, turn): (Res<Pads>, Res<Finger>, Res<State<Screen>>, Option<Res<Turn>>),
) {
    let Some((c, target)) = eye.single().ok() else { return };
    // A window that the system has not opened yet does not know its size.
    if window.iter().any(|(_, open)| !open) {
        return;
    }
    // The camera hears of a new size only at the end of this picture.
    let own = window.single().ok().filter(|_| !matches!(target, Some(RenderTarget::Image(_))));
    let own = own.map(|(w, _)| (w.size(), w.scale_factor())).filter(|(s, _)| s.min_element() >= 1.0);
    let Some((full, dense)) = own.or_else(|| c.logical_target_size().zip(c.target_scaling_factor())) else { return };
    let rim = insets.scaled(1.0 / dense);
    let size = rim.inside(full);
    // On 720 lines everything has to be large, on a small screen in the hands as well as on a far one.
    let wide = full.x / full.y.max(1.0);
    let tall = upright(wide);
    let small = !tall && (size.y < 560.0 || full.y * dense < 721.0);
    let unit = if tall {
        size.x / across(wide)
    } else if small {
        (size.x / 1000.0).min(size.y / 470.0).max(0.55)
    } else {
        (size.x / 1280.0).min(size.y / 780.0).max(0.62)
    };
    let s = &profile.settings;
    // Room for the buttons of a controller. Nothing moves away from under a finger.
    let foot = match pads.used && *screen.get() != Screen::Loading {
        now if (now != (t.foot > 0.0)) && finger.held.is_some() => t.foot,
        true => hints::FOOT,
        false => 0.0,
    };
    let mut rim = rim.scaled(1.0 / unit);
    rim.bottom += foot;
    let size = size / unit - Vec2::Y * foot;
    let new = (
        size,
        unit,
        rim,
        (small, tall),
        foot,
        s.text.clamp(0.8, 1.6),
        s.calm,
        (s.colours == Colours::Safe, if tall { 0.0 } else { s.line }),
    );
    if !t.known || (t.size, t.unit, t.rim, (t.small, t.tall), t.foot, t.text, t.calm, (t.safe, t.line)) != new {
        t.known = true;
        (t.size, t.unit, t.rim, (t.small, t.tall), t.foot, t.text, t.calm, (t.safe, t.line)) = new;
        t.edge = if tall { 14.0 } else { 24.0 };
        scale.0 = unit;
    }
    if turn.is_some_and(|u| u.phone != t.turns) {
        t.turns = !t.turns;
    }
}

type Spots<'w, 's, C> = Query<
    'w,
    's,
    (
        Entity,
        &'static C,
        &'static ComputedNode,
        &'static UiGlobalTransform,
        &'static ComputedStackIndex,
        &'static InheritedVisibility,
        Option<&'static CalculatedClip>,
    ),
>;

fn hit(at: Vec2, n: &ComputedNode, g: &UiGlobalTransform, seen: &InheritedVisibility, clip: Option<&CalculatedClip>) -> bool {
    seen.get() && n.contains_point(*g, at) && clip.is_none_or(|c| c.contains_point(at))
}

/// Mouse and touch.
fn point(
    window: Query<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut touched: MessageReader<TouchInput>,
    mut wheel: MessageReader<MouseWheel>,
    presses: Spots<Press>,
    solids: Spots<Solid>,
    mut lists: Query<(Entity, &Scroll, &ComputedNode, &UiGlobalTransform, &InheritedVisibility, &mut ScrollPosition)>,
    mut f: ResMut<Finger>,
    mut focus: ResMut<Focus>,
    mut busy: ResMut<Busy>,
    mut out: MessageWriter<Tapped>,
    mut acts: MessageWriter<Act>,
    mut places: ResMut<Places>,
    (t, pads): (Res<Theme>, Res<Pads>),
) {
    let Ok(w) = window.single() else { return };
    let (mut pressed, mut released) = (false, false);
    let mut at = f.at;
    for e in touched.read() {
        let p = e.position * w.scale_factor();
        match e.phase {
            TouchPhase::Started if f.id.is_none() => {
                f.id = Some(e.id);
                (at, pressed) = (Some(p), true);
            }
            TouchPhase::Moved if f.id == Some(e.id) => at = Some(p),
            TouchPhase::Ended | TouchPhase::Canceled if f.id == Some(e.id) => {
                (at, released) = (Some(p), true);
                f.id = None;
            }
            _ => {}
        }
    }
    let touching = f.id.is_some() || released;
    if !touching {
        at = w.physical_cursor_position();
        pressed = mouse.just_pressed(MouseButton::Left);
        released = mouse.just_released(MouseButton::Left);
    }
    if at != f.at && at.is_some() && !touching && !pads.used {
        focus.on = false;
    }
    let moved = at.zip(f.at).map_or(Vec2::ZERO, |(a, b)| a - b);
    f.at = at;
    let Some(p) = at else {
        busy.0 = false;
        return;
    };
    let best = presses
        .iter()
        .filter(|(_, _, n, g, _, seen, clip)| hit(p, n, g, seen, *clip))
        .max_by_key(|x| x.4.0)
        .map(|x| (x.0, x.1.tap, x.2, x.3));
    let top = solids.iter().filter(|(_, _, n, g, _, seen, clip)| hit(p, n, g, seen, *clip)).map(|x| x.4.0).max();
    let list = lists.iter().find(|(_, _, n, g, seen, _)| hit(p, n, g, seen, None)).map(|l| l.0);
    busy.0 = best.is_some() || top.is_some() || f.held.is_some();
    if pressed {
        focus.on = false;
        f.from = p;
        f.dragged = false;
        f.held = best.as_ref().map(|b| b.0);
        f.tap = best.as_ref().map(|b| b.1);
        f.list = list;
    }
    if f.from.distance(p) > 12.0 * w.scale_factor() && (touching || mouse.pressed(MouseButton::Left)) {
        f.dragged = true;
    }
    // The ball pad follows the finger.
    if let Some(h) = f.held
        && let Ok((_, press, n, g, ..)) = presses.get(h)
        && press.tap == Tap::Spin
        && (touching || mouse.pressed(MouseButton::Left))
        && let Some(q) = n.normalize_point(*g, p)
    {
        let q = (q * 2.35).clamp_length_max(1.0);
        let snap = |v: f32| if v.abs() < 0.12 { 0.0 } else { (v * 20.0).round() as f64 / 20.0 };
        acts.write(Act::Shape(snap(q.x), snap(-q.y)));
        f.dragged = false;
    }
    let mut roll = 0.0;
    for e in wheel.read() {
        roll -= e.y * if e.unit == bevy::input::mouse::MouseScrollUnit::Line { 60.0 } else { 1.0 };
    }
    let target = if f.dragged && f.list.is_some() {
        roll = -moved.y / (w.scale_factor() * t.unit);
        f.list
    } else {
        list
    };
    if roll != 0.0
        && let Some((_, name, n, _, _, mut s)) = target.and_then(|l| lists.get_mut(l).ok())
    {
        let most = ((n.content_size.y - n.size.y) * n.inverse_scale_factor).max(0.0);
        s.y = (s.y + roll).clamp(0.0, most);
        places.0.insert(name.0, s.y);
    }
    if released {
        if let Some(b) = &best
            && f.tap == Some(b.1)
            && !(f.dragged && f.list.is_some())
            && b.1 != Tap::Spin
        {
            out.write(Tapped(b.1));
        }
        (f.held, f.tap, f.list, f.dragged) = (None, None, None, false);
    }
}

/// Typing a name: any keyboard, and whatever a system input method puts together.
fn typing(
    screen: Res<State<Screen>>,
    mut keys: MessageReader<KeyboardInput>,
    mut words: MessageReader<Ime>,
    mut window: Query<&mut Window, With<PrimaryWindow>>,
    held: Res<ButtonInput<KeyCode>>,
    mut desk: ResMut<Desk>,
    mut focus: ResMut<Focus>,
    pads: Res<Pads>,
    #[cfg(target_os = "android")] mut open: Local<bool>,
) {
    let on = *screen.get() == Screen::Name;
    let mut own = on;
    if PHONE {
        own &= !pads.used;
        if own && desk.keys {
            desk.keys = false;
        }
        #[cfg(target_os = "android")]
        {
            // Asked for with the page and with every tap into the field, for the player may have put it away.
            let ask = own && (!*open || desk.again);
            if ask || *open && !own {
                crate::insets::android::keyboard(own);
            }
            *open = own;
            if desk.again {
                desk.again = false;
            }
            own = false;
        }
        // Only a change opens it.
        if desk.again {
            (desk.again, own) = (false, false);
        }
    }
    if let Ok(mut w) = window.single_mut()
        && w.ime_enabled != own
    {
        w.ime_enabled = own;
    }
    if !on {
        keys.clear();
        words.clear();
        return;
    }
    let mut new = desk.typed.clone();
    for w in words.read() {
        if let Ime::Commit { value, .. } = w {
            new.push_str(value);
        }
    }
    let command = held.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::SuperLeft, KeyCode::SuperRight]);
    for k in keys.read().filter(|k| k.state.is_pressed()) {
        match (&k.logical_key, &k.text) {
            (Key::Backspace, _) => names::erase(&mut new),
            (Key::Enter | Key::Tab | Key::Escape, _) => {}
            (_, Some(t)) if !command => new.push_str(t),
            _ => {}
        }
    }
    let new = names::typed(&new);
    if new != desk.typed {
        (desk.typed, desk.wrong) = (new, None);
        // Enter now keeps the name instead of pressing what was chosen before.
        focus.on = false;
    }
}

/// Adds the player in a file, with the book of their shots if it lies beside it. What to say about it.
fn bring(crew: &mut Roster, me: &Profile, file: &std::path::Path, folder: &Folder, pen: Option<&Pen>) -> (String, String) {
    match crew.import(me, file) {
        Ok((name, id)) => {
            if let (Some(pen), Some(dir)) = (pen, &folder.0) {
                pen.copy(crate::roster::book_beside(file), crate::roster::book(dir, id));
            }
            (name, "Everything came along.".into())
        }
        Err(e) => ("Not added".into(), e.into()),
    }
}

/// A player's file dropped on the window.
fn dropped(
    mut drops: MessageReader<FileDragAndDrop>,
    me: Res<Profile>,
    mut crew: ResMut<Roster>,
    (folder, pen): (Res<Folder>, Option<Res<Pen>>),
    mut toasts: MessageWriter<Toast>,
) {
    for d in drops.read() {
        if let FileDragAndDrop::DroppedFile { path_buf, .. } = d {
            let (title, text) = bring(&mut crew, &me, path_buf, &folder, pen.as_deref());
            toasts.write(Toast { kind: ToastKind::Note, title, text });
        }
    }
}

/// A controller that goes away in the middle of a round stops the round. The line at the bottom
/// says why.
fn unplugged(
    mut pads: ResMut<Pads>,
    all: Query<(), With<Gamepad>>,
    (screen, hud): (Res<State<Screen>>, Res<Hud>),
    mut acts: MessageWriter<Act>,
) {
    // The hole may still be loading, so it is said until it happens.
    if pads.lost && *screen.get() == Screen::Play && !hud.paused {
        acts.write(Act::Pause);
    } else if pads.lost {
        pads.lost = false;
    } else if pads.gone && !all.is_empty() {
        pads.gone = false;
    }
}

/// Buttons answer to the pointer and show the selection.
fn feel(
    mut presses: Query<(
        Entity,
        &Press,
        &mut UiTransform,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
        Option<&CalculatedClip>,
    )>,
    f: Res<Finger>,
    mut focus: ResMut<Focus>,
    t: Res<Theme>,
    time: Res<Time<Real>>,
) {
    focus.push -= time.delta_secs();
    let k = 1.0 - (-time.delta_secs() * 22.0).exp();
    for (e, press, mut tr, n, g, seen, clip) in &mut presses {
        let over = f.at.is_some_and(|p| hit(p, n, g, seen, clip));
        let chosen = focus.on && focus.button == Some(e);
        let want = match (f.held == Some(e) && over || chosen && focus.push > 0.0, over || chosen) {
            _ if t.calm || press.tap == Tap::Spin => 1.0,
            (true, _) => 0.96,
            (_, true) => press.grow,
            _ => 1.0,
        };
        let s = tr.scale.x + (want - tr.scale.x) * k;
        if (s - tr.scale.x).abs() > 1e-4 {
            tr.scale = Vec2::splat(s);
        }
    }
}

/// Seconds a slide has been going after a frame of `dt`. It follows real time, and on a
/// machine that cannot show it smoothly it is over at once.
fn glide(now: f32, dt: f32, whole: f32) -> f32 {
    if dt > 0.05 { (now + dt).max(whole) } else { now + dt }
}

fn enter(
    mut commands: Commands,
    mut list: Query<(Entity, &Enter, &mut UiTransform)>,
    t: Res<Theme>,
    time: Res<Time<Real>>,
    mut clock: Local<std::collections::HashMap<Entity, f32>>,
) {
    clock.retain(|e, _| list.contains(*e));
    for (e, from, mut tr) in &mut list {
        let fresh = !clock.contains_key(&e);
        let c = clock.entry(e).or_insert(-from.1);
        // Nothing moves before its first frame.
        *c = if fresh { *c } else { glide(*c, time.delta_secs(), 0.34) };
        let k = if t.calm { 1.0 } else { (*c / 0.34).clamp(0.0, 1.0) };
        let left = (1.0 - k).powi(3);
        tr.translation = Val2::px(from.0.x * left, from.0.y * left);
        if k >= 1.0 {
            commands.entity(e).try_remove::<Enter>();
        }
    }
}

/// Builds the current screen again whenever something it shows has changed.
fn pages(
    mut commands: Commands,
    screen: Res<State<Screen>>,
    (t, book, me, crew, desk): (Res<Theme>, Res<Book>, Res<Profile>, Res<Roster>, Res<Desk>),
    (hud, monitor, g): (Res<Hud>, Res<Monitor>, Res<Gallery>),
    (round, versions, left, shop): (Option<Res<Round>>, Res<News>, Res<Unfinished>, Res<Shop>),
    old: Query<Entity, With<Page>>,
    places: Res<Places>,
    mut last: Local<(Option<Screen>, [bool; 4], u8, Option<(i32, i32, fairwhirl_core::Surface)>)>,
) {
    let s = *screen.get();
    let paused = s == Screen::Play && hud.paused;
    let news = last.0 != Some(s) || last.1 != [paused, hud.help, hud.balls, hud.clubs];
    let live = matches!(s, Screen::Sensor) && monitor.is_changed();
    // The ball can be moved from here, on the tee or anywhere.
    let aside = (paused && (hud.teeing.is_some() || hud.puts))
        .then(|| ((hud.teeing.unwrap_or(0.0) * 10.0) as i32, (hud.to_pin * 10.0) as i32, hud.lie));
    let round_new = paused && (round.as_ref().is_some_and(|r| r.is_changed()) || last.3 != aside);
    if !(news
        || t.is_changed()
        || me.is_changed()
        || crew.is_changed()
        || desk.is_changed()
        || g.is_changed()
        || live
        || (matches!(s, Screen::Title | Screen::Settings) && versions.is_changed())
        || (matches!(s, Screen::Home | Screen::Cup) && left.is_changed())
        || (s == Screen::Shelf && shop.is_changed())
        || round_new)
    {
        return;
    }
    if s == Screen::Play && !paused && !news {
        return;
    }
    let _t = crate::pace::took("page");
    let other = last.2 != desk.tab;
    *last = (Some(s), [paused, hud.help, hud.balls, hud.clubs], desk.tab, aside);
    for e in &old {
        commands.entity(e).despawn();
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
        news: &versions,
        open: left.open().map(|k| &**k),
        shop: &shop,
    };
    let build: fn(&mut Kids, &Ctx) = match s {
        Screen::Loading => menus::loading,
        Screen::Title => menus::title,
        Screen::Home => menus::home,
        Screen::Golfers => menus::golfers,
        Screen::Who => players::who,
        Screen::Name => players::name,
        Screen::Players => players::players,
        Screen::Courses => course::courses,
        Screen::Shelf => shelf::shelf,
        Screen::Rules => rules::rules,
        Screen::Friends => friends::friends,
        Screen::Games => games::games,
        Screen::Drills => games::drills,
        Screen::Cup => cup::cup,
        Screen::Results => course::results,
        Screen::Progress => progress::progress,
        Screen::Settings => menus::settings,
        Screen::Sensor => menus::sensor,
        Screen::Play if paused => course::pause,
        Screen::Play => return,
    };
    let page = commands.spawn((Page, Top, GlobalZIndex(10), t.area())).with_children(|p| build(p, &c)).id();
    let kept: std::collections::HashMap<&'static str, f32> = if news || other { default() } else { places.0.clone() };
    commands.queue(move |w: &mut World| {
        // Lists stay where they were; panels only slide in on a new screen.
        let mut todo = vec![page];
        while let Some(e) = todo.pop() {
            if let Some(c) = w.get::<Children>(e) {
                todo.extend(c.iter());
            }
            if let Some(y) = w.get::<Scroll>(e).and_then(|s| kept.get(s.0)).copied() {
                w.entity_mut(e).insert(ScrollPosition(Vec2::new(0.0, y)));
            }
            if !news {
                w.entity_mut(e).remove::<Enter>();
            }
        }
    });
}

fn step<T: Copy + PartialEq>(all: &[T], now: T, by: i32) -> T {
    let i = all.iter().position(|x| *x == now).unwrap_or(0) as i32;
    all[(i + by).rem_euclid(all.len() as i32) as usize]
}

/// The next distance of a list. It ends at both ends.
fn nudge(all: &[f64], now: f64, by: i32) -> f64 {
    let near = |i: &usize| (all[*i] - now).abs();
    let i = (0..all.len()).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(0) as i32;
    all[(i + by).clamp(0, all.len() as i32 - 1) as usize]
}

/// Does what was pressed.
fn serve(
    mut commands: Commands,
    mut taps: MessageReader<Tapped>,
    screen: Res<State<Screen>>,
    mut next: ResMut<NextState<Screen>>,
    mut desk: ResMut<Desk>,
    (mut me, mut crew, mut line, folder, pen): (ResMut<Profile>, ResMut<Roster>, ResMut<Line>, Res<Folder>, Option<Res<Pen>>),
    book: Res<Book>,
    round: Option<Res<Round>>,
    mut toasts: MessageWriter<Toast>,
    mut acts: MessageWriter<Act>,
    mut sounds: MessageWriter<Play>,
    mut exit: MessageWriter<AppExit>,
    mut fire: MessageWriter<crate::sensor::Fire>,
    (mut focus, pads, news, mut left, shop): (ResMut<Focus>, Res<Pads>, Res<News>, ResMut<Unfinished>, Res<Shop>),
    (time, mut came): (Res<Time<Real>>, Local<f32>),
) {
    if screen.is_changed() {
        *came = time.elapsed_secs();
        if matches!(desk.sure, Some(ROUND | CUP)) {
            desk.sure = None;
        }
    }
    for Tapped(tap) in taps.read().copied() {
        // It stands where the last card had its button: a second press there must not skip the results.
        if matches!(tap, Tap::Again | Tap::Go(Screen::Cup))
            && *screen.get() == Screen::Results
            && time.elapsed_secs() - *came < 1.0
        {
            continue;
        }
        // A course that is picked leads to its page like any other way there.
        let tap = match tap {
            Tap::Pick(i) => {
                let at = shop.items.get(i).and_then(|x| book.courses.iter().position(|c| c.id == x.id));
                let Some(at) = at else { continue };
                desk.course = at;
                desk.moved(&book.courses[at].holes);
                line.1 = book.courses[at].id.clone();
                Tap::Go(Screen::Courses)
            }
            tap => tap,
        };
        let mut go = |s: Screen| next.set(s);
        let home = |id: &str| book.golfers.iter().position(|g| g.id == id).unwrap_or(0);
        let mut sound = "ui_select";
        match tap {
            Tap::Go(s) => {
                // Nobody plays without a name, or as a guest.
                let s = if matches!(s, Screen::Home | Screen::Courses) && me.name.is_empty() {
                    (desk.edit, desk.team, desk.typed, desk.wrong) = (Some(me.id), None, String::new(), None);
                    (desk.colour, desk.golfer) = (me.colour, home(&me.golfer));
                    Screen::Name
                } else {
                    s
                };
                if s == Screen::Golfers {
                    desk.golfer = home(&me.golfer);
                }
                // Players are chosen for a game only on the way from its page.
                let stays = !matches!(s, Screen::Home | Screen::Courses) && *screen.get() != Screen::Home;
                desk.game = if matches!(s, Screen::Games | Screen::Drills) { Some(s) } else { desk.game.filter(|_| stays) };
                if matches!(s, Screen::Who | Screen::Courses | Screen::Games | Screen::Drills) {
                    desk.tidy(&me, &crew, &line.0);
                    ease(&mut desk, &mut me);
                }
                if s == Screen::Shelf {
                    desk.doubt = None;
                }
                if s == Screen::Players {
                    (desk.look, desk.versus, desk.sure, desk.tab) = (None, None, None, 0);
                    desk.files = crate::roster::exports(&crate::roster::folders(folder.0.as_deref()));
                }
                if matches!(s, Screen::Progress | Screen::Settings) {
                    desk.tab = 0;
                }
                desk.from = *screen.get();
                go(s);
            }
            Tap::Back => {
                sound = "ui_back";
                focus.back = true;
                match *screen.get() {
                    Screen::Home => go(Screen::Title),
                    Screen::Title | Screen::Loading | Screen::Play => {}
                    Screen::Courses => go(Screen::Who),
                    Screen::Who if desk.game.is_some() => go(desk.game.unwrap_or_default()),
                    Screen::Settings if matches!(desk.from, Screen::Games | Screen::Drills) => go(desk.from),
                    Screen::Shelf if desk.doubt.is_some() => desk.doubt = None,
                    Screen::Shelf if matches!(desk.from, Screen::Title | Screen::Home) => go(desk.from),
                    Screen::Shelf | Screen::Rules | Screen::Friends => go(Screen::Courses),
                    Screen::Name if desk.team.is_some() => go(Screen::Friends),
                    Screen::Name if me.name.is_empty() => go(Screen::Title),
                    Screen::Name => go(desk.from),
                    Screen::Players if desk.sure.is_some() => desk.sure = None,
                    Screen::Players if desk.look.is_some() => {
                        focus.tap = desk.look.map(Tap::Look);
                        (desk.look, desk.versus, desk.sure) = (None, None, None);
                    }
                    _ => go(Screen::Home),
                }
            }
            Tap::Quit => _ = exit.write(AppExit::Success),
            Tap::Act(a) => {
                // The table does not have what is changed now.
                if !desk.saved.is_empty() {
                    desk.saved.clear();
                }
                acts.write(a);
            }
            Tap::Golfer(i) => {
                sound = "ui_move";
                desk.golfer = i.min(book.golfers.len() - 1);
            }
            Tap::Outfit(i) => {
                sound = "ui_move";
                me.settings.outfits.insert(book.golfers[desk.golfer].id.clone(), i);
            }
            Tap::Take => {
                me.golfer = book.golfers[desk.golfer].id.clone();
                let (id, golfer) = (me.id, me.golfer.clone());
                if let Some(s) = desk.line.iter_mut().find(|s| s.who == id) {
                    s.golfer = golfer;
                }
                sound = "ui_go";
                go(Screen::Home);
            }
            Tap::Seat(id) => {
                sound = "ui_move";
                if let Some(i) = desk.line.iter().position(|s| s.who == id) {
                    if desk.line.len() > 1 {
                        desk.line.remove(i);
                    }
                } else if let Some(p) = crew.find(&me, id) {
                    let seat = Seat { who: id, golfer: p.golfer.clone() };
                    if desk.line.len() < MOST {
                        desk.line.push(seat);
                    }
                }
            }
            Tap::Move(who) => {
                sound = if desk.send(who, &me.settings.friends) { "ui_move" } else { "ui_back" };
            }
            Tap::Team(i) => {
                let team = me.settings.friends.team(i as usize);
                (desk.team, desk.typed, desk.colour, desk.wrong) = (Some(i), team.name, team.colour, None);
                desk.from = *screen.get();
                go(Screen::Name);
            }
            Tap::Swap(i) => {
                sound = "ui_move";
                if let Some(s) = desk.line.get_mut(i) {
                    s.golfer = book.golfers[(home(&s.golfer) + 1) % book.golfers.len()].id.clone();
                }
            }
            Tap::AddGuest => {
                if desk.line.len() < MOST {
                    // One who is not playing may as well be this one.
                    let idle = crew
                        .others
                        .iter()
                        .find(|p| p.guest && p.name.starts_with("Guest") && !desk.line.iter().any(|s| s.who == p.id))
                        .map(|p| p.id);
                    let golfer = book.golfers[desk.line.len() % book.golfers.len()].id.clone();
                    let who = idle.unwrap_or_else(|| crew.guest(&me, &golfer));
                    desk.line.push(Seat { who, golfer });
                }
            }
            Tap::NewPlayer => {
                let n = crew.list(&me).len();
                (desk.edit, desk.team, desk.typed, desk.wrong) = (None, None, String::new(), None);
                (desk.colour, desk.golfer) = ((n % CREW.len()) as u8, n % book.golfers.len());
                desk.from = *screen.get();
                go(Screen::Name);
            }
            Tap::Edit(id) => {
                if let Some(p) = crew.find(&me, id) {
                    (desk.edit, desk.team, desk.typed, desk.wrong) = (Some(id), None, p.name.clone(), None);
                    (desk.colour, desk.golfer) = (p.colour, home(&p.golfer));
                    desk.from = *screen.get();
                    go(Screen::Name);
                }
            }
            Tap::Letter(c) => {
                sound = "ui_move";
                let new = names::typed(&format!("{}{c}", desk.typed));
                (desk.typed, desk.wrong) = (new, None);
                // Capitals for the first letter of a word only.
                if desk.letters < 2 {
                    desk.letters = (c != ' ') as u8;
                }
            }
            Tap::Erase => {
                sound = "ui_move";
                names::erase(&mut desk.typed);
                desk.wrong = None;
                if desk.typed.is_empty() && desk.letters == 1 {
                    desk.letters = 0;
                }
            }
            Tap::Letters(i) => desk.letters = i,
            Tap::Type => (desk.again, desk.keys) = (!pads.used, pads.used),
            Tap::ShowKeys => {
                desk.keys = !desk.keys;
                desk.letters = !desk.typed.is_empty() as u8;
                focus.tap = (!desk.keys).then_some(Tap::Favourite(desk.golfer));
            }
            Tap::Colour(i) => {
                sound = "ui_move";
                desk.colour = i;
            }
            Tap::Favourite(i) => {
                sound = "ui_move";
                desk.golfer = i.min(book.golfers.len() - 1);
            }
            Tap::SaveName if desk.team.is_some() => {
                let (i, set) = (desk.team.unwrap_or(0) as usize, &mut me.settings.friends);
                let others: Vec<_> = (0..set.sides as usize).filter(|n| *n != i).map(|n| set.team(n).name).collect();
                match names::check(&desk.typed, others.iter().map(String::as_str)) {
                    Err(e) => (sound, desk.wrong) = ("ui_back", Some(e.text())),
                    Ok(name) => {
                        sound = "ui_go";
                        set.name(i, Team { name, colour: desk.colour });
                        go(Screen::Friends);
                    }
                }
            }
            Tap::SaveName => {
                let own = desk.edit.unwrap_or(0);
                match names::check(&desk.typed, crew.names(&me, own)) {
                    Err(e) => {
                        sound = "ui_back";
                        desk.wrong = Some(e.text());
                    }
                    Ok(name) => {
                        sound = "ui_go";
                        let golfer = book.golfers[desk.golfer].id.clone();
                        let first = me.name.is_empty();
                        if desk.edit.is_none() {
                            let mut p = Profile { name, colour: desk.colour, golfer: golfer.clone(), taught: true, ..default() };
                            p.settings.own(&me.settings);
                            p.settings.left_handed = false;
                            p.settings.putting_real = Some(Putting::None);
                            p.settings.rule.tees = Tees::Front;
                            let who = crew.add(&me, p);
                            if desk.from == Screen::Who && desk.line.len() < MOST {
                                desk.line.push(Seat { who, golfer });
                            }
                        } else if let Some(p) = crew.edit(&mut me, own) {
                            (p.name, p.colour, p.golfer) = (name, desk.colour, golfer.clone());
                            if let Some(s) = desk.line.iter_mut().find(|s| s.who == own) {
                                s.golfer = golfer;
                            }
                        }
                        let back = if first || desk.from == Screen::Name { Screen::Home } else { desk.from };
                        go(back);
                    }
                }
            }
            Tap::BeGuest => {
                // The seat of the one without a name, for this sitting only.
                sound = "ui_go";
                let golfer = book.golfers[desk.golfer].id.clone();
                let name = names::check(&desk.typed, crew.names(&me, 0));
                let first = me.name.is_empty();
                if let (Err(e), false) = (&name, first) {
                    (sound, desk.wrong) = ("ui_back", Some(e.text()));
                } else {
                    let who = crew.guest(&me, &golfer);
                    if let (Ok(name), Some(p)) = (name, crew.edit(&mut me, who)) {
                        (p.name, p.colour) = (name, desk.colour);
                    }
                    if first {
                        crew.turn_to(&mut me, who);
                        desk.line.clear();
                    } else if desk.line.len() < MOST {
                        desk.line.push(Seat { who, golfer });
                    }
                    go(if first { Screen::Home } else { desk.from });
                }
            }
            Tap::Look(id) => {
                sound = "ui_move";
                (desk.look, desk.versus, desk.sure) = (Some(id), None, None);
                focus.tap = None;
            }
            Tap::Versus(id) => {
                sound = "ui_move";
                desk.versus = (desk.versus != Some(id)).then_some(id);
            }
            Tap::PlayAs(id) => {
                sound = "ui_go";
                if crew.turn_to(&mut me, id) {
                    desk.line.clear();
                }
                go(Screen::Home);
            }
            Tap::Delete(id) => desk.sure = if desk.sure == Some(id) { None } else { Some(id) },
            Tap::ReallyDelete(id) => {
                sound = "ui_back";
                crew.delete(&mut me, id, crate::app::today());
                desk.line.retain(|s| s.who != id);
                (desk.look, desk.versus, desk.sure) = (None, None, None);
                focus.tap = None;
            }
            Tap::Restore(id) => crew.restore(&mut me, id),
            Tap::Export(id) => {
                if let Some(p) = crew.find(&me, id) {
                    let dirs = crate::roster::folders(folder.0.as_deref());
                    let done = dirs.iter().find_map(|d| crate::roster::export(d, p).ok());
                    if let (Some(to), Some(pen), Some(dir)) = (&done, &pen, &folder.0) {
                        pen.copy(crate::roster::book(dir, id), crate::roster::book_beside(to));
                    }
                    let text = done.map_or("No folder could be written to.".into(), |f| format!("Saved as {}", f.display()));
                    toasts.write(Toast { kind: ToastKind::Note, title: p.called().into(), text });
                }
            }
            Tap::Board(by) => {
                let all = me
                    .progress
                    .bests
                    .screen
                    .pars
                    .len()
                    .max(me.progress.bests.sensor.pars.len())
                    .max(crew.others.iter().map(|p| p.progress.bests.screen.pars.len()).max().unwrap_or(0))
                    .max(1);
                desk.rule = (desk.rule as i32 + by).rem_euclid(all as i32) as u8;
            }
            Tap::Import(i) => {
                if let Some(f) = desk.files.get(i) {
                    let (title, text) = bring(&mut crew, &me, f, &folder, pen.as_deref());
                    toasts.write(Toast { kind: ToastKind::Note, title, text });
                }
            }
            Tap::Tab(i) => {
                sound = "ui_move";
                desk.tab = i;
            }
            Tap::Award(i) => {
                sound = "ui_move";
                desk.award = i;
            }
            Tap::Hole(i) => {
                sound = "ui_move";
                desk.hole = i;
                if desk.picks() {
                    match desk.picked.binary_search(&i) {
                        Ok(at) => _ = desk.picked.remove(at),
                        Err(at) => desk.picked.insert(at, i),
                    }
                }
            }
            Tap::Pick(_) => {}
            Tap::Fetch(i) | Tap::Halt(i) | Tap::ReallyDrop(i) => {
                if let Some(x) = shop.items.get(i) {
                    let id = x.id.clone();
                    crate::shop::wish(match tap {
                        Tap::Fetch(_) => Wish::Get(id),
                        Tap::Halt(_) => Wish::Stop(id),
                        _ => Wish::Delete(id),
                    });
                }
                desk.doubt = None;
            }
            Tap::Drop(i) => desk.doubt = if desk.doubt == Some(i) { None } else { Some(i) },
            Tap::Against(by) => {
                sound = "ui_toggle";
                let all = desk.rivals(&me, &book);
                let i = all.iter().position(|a| *a == desk.against).unwrap_or(0) as i32;
                desk.against = all[(i + by).rem_euclid(all.len() as i32) as usize];
            }
            Tap::Length(by) => {
                let holes = &book.courses[desk.course].holes;
                let n = (LENGTHS.len() + KINDS.len()) as i32;
                loop {
                    desk.length = (desk.length as i32 + by.signum()).rem_euclid(n) as usize;
                    if offered(desk.length, holes) {
                        break;
                    }
                }
                desk.hole = if desk.length == 0 { 0 } else { desk.hole };
            }
            Tap::Mode(by) => desk.mode = step(&[Mode::Stroke, Mode::Practice], desk.mode, by),
            Tap::Rule(by) => {
                let (mut rule, real) = ruled(round.as_deref(), &me, &desk, screen.get());
                let all: Vec<Putting> = Putting::CHOICES.into_iter().filter(|p| real || *p != Putting::Real).collect();
                let i = all.iter().position(|p| p.like(rule.putting)).unwrap_or(0) as i32;
                rule.putting = all[(i + by).rem_euclid(all.len() as i32) as usize];
                if *screen.get() == Screen::Play {
                    acts.write(Act::Rule(rule));
                } else {
                    me.settings.choose(rule, real);
                }
            }
            Tap::Thumb(who) => {
                if let Some(p) = crew.edit(&mut me, who) {
                    p.settings.thumb = !p.settings.thumb;
                }
            }
            Tap::Gimme(by) => {
                let (mut rule, real) = ruled(None, &me, &desk, screen.get());
                if let Putting::Gimme(d) = rule.putting {
                    rule.putting = Putting::Gimme(nudge(&GIMMES, d, by));
                    me.settings.choose(rule, real);
                }
            }
            Tap::Tees(by) => me.settings.rule.tees = step(&Tees::ALL, me.settings.rule.tees, by),
            Tap::Fringe => {
                let (mut rule, real) = ruled(round.as_deref(), &me, &desk, screen.get());
                rule.fringe = !rule.fringe;
                if *screen.get() == Screen::Play {
                    acts.write(Act::Rule(rule));
                } else {
                    me.settings.choose(rule, real);
                }
            }
            Tap::Start | Tap::Tee => {
                sound = "ui_go";
                // From the range as it was last chosen for a round.
                desk.mode = if tap == Tap::Tee { Mode::Stroke } else { desk.mode };
                let practice = desk.mode.free();
                let holes = desk.list(&book.courses[desk.course].holes);
                desk.tidy(&me, &crew, &line.0);
                let mut players = desk.line.clone();
                line.0 = players.iter().map(|s| s.who).collect();
                if practice {
                    players.truncate(1);
                }
                let two = players.len();
                let against = desk.against.filter(|_| desk.mode == Mode::Stroke && two < 3);
                let against = against.filter(|_| desk.rivals(&me, &book).contains(&desk.against));
                let friends = if desk.group() { me.settings.friends.clone() } else { default() };
                let teams = if desk.group() { desk.sorted(&friends) } else { vec![] };
                commands.insert_resource(Plan {
                    course: desk.course,
                    first: holes[0],
                    holes: holes.len(),
                    list: if desk.some() { holes } else { vec![] },
                    house: me.settings.house,
                    friends,
                    teams,
                    mode: desk.mode,
                    players,
                    seed: me.rounds.wrapping_mul(7919) ^ crate::app::today() as u64,
                    duel: against.is_some(),
                    rival: against.filter(|_| two < 2).map(|i| {
                        let g = &book.golfers[i].id;
                        (g.clone(), rival::fit(&me, g, rival::real(&me)).0)
                    }),
                    ..default()
                });
                go(Screen::Play);
            }
            Tap::Range | Tap::Fit | Tap::Green => {
                sound = "ui_go";
                commands.insert_resource(Plan {
                    course: RANGE_AT,
                    holes: 1,
                    mode: Mode::Range,
                    players: vec![Seat { who: me.id, golfer: me.golfer.clone() }],
                    seed: me.rounds.wrapping_mul(7919) ^ crate::app::today() as u64,
                    // The last of its greens has the most room round it.
                    field: match tap {
                        Tap::Green => Field { flag: 6, goal: Goal::Flag, ..me.settings.field },
                        _ => me.settings.field,
                    },
                    chip: tap == Tap::Green,
                    fit: tap == Tap::Fit,
                    ..default()
                });
                go(Screen::Play);
            }
            Tap::Sport(i) => {
                sound = "ui_move";
                desk.sport = Sport::GAMES[i.min(3)];
            }
            Tap::Place(i) => {
                sound = "ui_move";
                desk.place = i;
            }
            Tap::Grade(i) => {
                sound = "ui_move";
                desk.grade = Grade::ALL[i.min(2)];
            }
            Tap::Contest => {
                sound = "ui_go";
                desk.tidy(&me, &crew, &line.0);
                line.0 = desk.line.iter().map(|s| s.who).collect();
                let sport = if *screen.get() == Screen::Drills { desk.drill() } else { None }.unwrap_or(desk.sport);
                let flag = if sport == Sport::Pin { desk.grade.flag().0 } else { 6 };
                commands.insert_resource(Plan {
                    course: RANGE_AT,
                    holes: 1,
                    mode: Mode::Range,
                    players: desk.line.clone(),
                    seed: fresh(&time),
                    house: House { bare: me.settings.house.bare, ..default() },
                    // Nobody wins by a gust.
                    field: Field { wind: 0.0, flag, goal: Goal::Flag, ..me.settings.field },
                    contest: Some((sport, desk.grade)),
                    ..default()
                });
                go(Screen::Play);
            }
            Tap::CarryOn => {
                sound = "ui_go";
                if let Some(k) = left.open().cloned()
                    && let Some(plan) = k.plan(&book)
                {
                    commands.insert_resource(plan);
                    commands.insert_resource(Resume(k));
                    go(Screen::Play);
                }
            }
            Tap::Cup => {
                sound = "ui_go";
                if let Some(plan) = crate::play::cup::plan(&me, &book) {
                    commands.insert_resource(plan);
                    go(Screen::Play);
                }
            }
            Tap::NewCup(late) => {
                // Asked once more, for the one that is played now does not come back.
                if desk.sure != Some(CUP) && me.cup.as_ref().is_some_and(cup::going) {
                    (desk.sure, sound) = (Some(CUP), "ui_back");
                } else if let Some(new) = crate::play::cup::new(&me, &book, fresh(&time), late) {
                    (me.cup, desk.sure, focus.tap) = (Some(new), None, Some(Tap::Cup));
                }
            }
            Tap::LeaveIt => {
                sound = "ui_back";
                // Asked once more, for it does not come back.
                if desk.sure == Some(ROUND) {
                    (desk.sure, left.0, focus.tap) = (None, None, Some(Tap::Go(Screen::Who)));
                } else {
                    desk.sure = Some(ROUND);
                }
            }
            Tap::Lesson => {
                sound = "ui_go";
                commands.insert_resource(Plan {
                    course: desk.course,
                    first: 0,
                    holes: 1,
                    mode: Mode::Lesson,
                    players: vec![Seat { who: me.id, golfer: me.golfer.clone() }],
                    seed: 3,
                    ..default()
                });
                go(Screen::Play);
            }
            Tap::Again => {
                sound = "ui_go";
                if let Some(r) = &round {
                    // Games are not counted, and the rings lie somewhere else each time.
                    let seed = if r.contest.is_some() { fresh(&time) } else { me.rounds.wrapping_mul(7919) ^ 0x51 };
                    commands.insert_resource(Plan { seed, ..rival::again(r, &me) });
                    go(Screen::Play);
                }
            }
            Tap::Set(o, by) => {
                sound = "ui_toggle";
                let many = desk.line.len();
                set(&mut me, o, by, many);
            }
            Tap::Sensor(k) => {
                me.settings.sensor = k;
            }
            Tap::Number(v) => match v {
                Some(v) => me.settings.numbers.turn(v),
                None => me.settings.numbers = default(),
            },
            Tap::Trend(by) => {
                let all = progress::trends(&me.progress);
                desk.trend = step(&all, desk.trend, by);
            }
            Tap::Picture(by) => desk.picture = step(&bag::Picture::ALL, desk.picture, by),
            Tap::First(by) => bag::step_first(&me, &mut desk, by),
            Tap::Second(by) => bag::step_second(&me, &mut desk, by),
            Tap::Bag(by) => {
                let sets = &mut me.settings.sets;
                sets.now = (sets.now as i32 + by).rem_euclid(fairwhirl_core::bag::SETS as i32) as usize;
            }
            Tap::Carried(club) => me.settings.sets.turn(club),
            Tap::Of(by) => {
                if let Some(r) = &round {
                    (desk.of, desk.saved) = (range::step(r, desk.of, by), String::new());
                }
            }
            Tap::Table => {
                if let Some(r) = &round {
                    let dirs = crate::roster::folders(folder.0.as_deref());
                    let table = range::table(range::listed(r, range::chosen(r, desk.of)).map(|b| b.1), me.settings.units);
                    let done = dirs.iter().find_map(|d| range::store(d, &table).ok());
                    desk.saved = done.map_or("No folder could be written to.".into(), |f| format!("Saved as {}", f.display()));
                }
            }
            Tap::Fire => _ = fire.write(default()),
            Tap::Port(p) => me.settings.port = p,
            Tap::Clubs(clear) => {
                if clear {
                    me.progress.clear_clubs();
                } else {
                    me.progress.trust_clubs();
                }
            }
            Tap::Spin => {}
            Tap::Help => _ = acts.write(Act::Help),
            Tap::Update => {
                if crate::update::press(&news) {
                    exit.write(AppExit::Success);
                }
            }
            Tap::Manual => {
                if !crate::platform::here().browse(&crate::manual()) {
                    let text = "github.com/ericcurtin/fairwhirl, docs, manual".into();
                    toasts.write(Toast { kind: ToastKind::Note, title: "The manual".into(), text });
                }
            }
        }
        if matches!(tap, Tap::Go(_) | Tap::NewPlayer | Tap::Edit(_)) {
            desk.keys |= pads.used;
        }
        sounds.write(Play(sound));
    }
}

/// Another number for each game, today and tomorrow.
fn fresh(time: &Time<Real>) -> u64 {
    time.elapsed().as_nanos() as u64 ^ (crate::app::today() as u64).wrapping_mul(0x9E37_79B9)
}

fn set(me: &mut Profile, o: Opt, by: i32, many: usize) {
    let s = &mut me.settings;
    let share = |v: f32| ((v * 10.0).round() + by as f32).clamp(0.0, 10.0) / 10.0;
    match o {
        Opt::Units => s.units = step(&[Units::Yards, Units::Metres], s.units, by),
        Opt::Hand => s.left_handed = !s.left_handed,
        Opt::Short => {
            let real = s.sensor != SensorKind::Off || s.short == Short::Always;
            let all = [Short::Off, Short::Screen, Short::Always];
            s.short = step(&all[..2 + real as usize], s.short, by);
        }
        Opt::Tips => s.tips = !s.tips,
        Opt::Light => s.field.light = (s.field.light as i32 + by).rem_euclid(LIGHTS.len() as i32) as usize,
        Opt::FieldWind => s.field.wind = ((s.field.wind / GUST).round() + by as f32).clamp(0.0, 9.0) * GUST,
        Opt::FieldTo => s.field.to = (s.field.to as i32 + by).rem_euclid(8) as u8,
        Opt::FieldGoal => s.field.goal = step(&Goal::ALL, s.field.goal, by),
        Opt::FieldEvery => s.field.every = step(&EVERY, s.field.every, by),
        // Neither goes past the other.
        Opt::FieldShort | Opt::FieldLong => {
            let f = &mut s.field;
            let (short, long) = f.reach();
            let by = by * STEP as i32;
            (f.short, f.long) = match o {
                Opt::FieldShort => ((short as i32 + by).clamp(FAR.0 as i32, long as i32) as u16, long),
                _ => (short, (long as i32 + by).clamp(short as i32, FAR.1 as i32) as u16),
            };
        }
        Opt::Line => s.line = ((s.line * 50.0).round() + by as f32).clamp(-10.0, 10.0) / 50.0,
        Opt::Stays => s.stays = !s.stays,
        Opt::Camera => s.camera = step(&[SensorView::Eyes, SensorView::Behind], s.camera, by),
        Opt::Assist => s.assist = step(&Assist::ALL, s.assist, by),
        Opt::Quality => {
            let all = [None, Some(Tier::Lowest), Some(Tier::Low), Some(Tier::Medium), Some(Tier::High), Some(Tier::Ultra)];
            s.quality = step(&all, s.quality, by);
        }
        Opt::Window => s.windowed = !s.windowed,
        Opt::Vsync => s.vsync = !s.vsync,
        Opt::Hold => s.hold = step(&Hold::ALL, s.hold, by),
        Opt::Handheld => s.handheld = !s.handheld,
        Opt::Music => s.music = share(s.music),
        Opt::Effects => s.effects = share(s.effects),
        Opt::Ambience => s.ambience = share(s.ambience),
        Opt::Text => s.text = ((s.text * 10.0).round() + by as f32).clamp(8.0, 16.0) / 10.0,
        Opt::Calm => s.calm = !s.calm,
        Opt::Wild => s.wild = step(&crate::wow::Wild::ALL, s.wild, by),
        Opt::Colours => s.colours = step(&[Colours::Usual, Colours::Safe], s.colours, by),
        Opt::Rumble => s.rumble = !s.rumble,
        Opt::Reach => s.reach = ((s.reach * 50.0).round() + by as f32).clamp(8.0, 30.0) / 50.0,
        Opt::Scheme => s.with = step(&Scheme::ALL, s.with, by),
        Opt::Meter => s.meter = step(&[MeterSide::Hand, MeterSide::Left, MeterSide::Right], s.meter, by),
        Opt::Distance => {
            let v = s.tee_distance.map_or(if by > 0 { 1.7 } else { 0.0 }, |d| d + by as f64 * 0.1);
            s.tee_distance = (v > 1.55).then(|| (v.min(2.6) * 10.0).round() / 10.0);
        }
        Opt::AirWind => {
            // As on the course, then calm, then 1 m/s at a time.
            let v = s.conditions.wind.map_or(-1, |v| v.round() as i32) + by;
            s.conditions.wind = (v >= 0).then(|| v.min(14) as f64);
        }
        Opt::AirWarm => s.conditions.celsius = (s.conditions.celsius + by as f64 * 2.0).clamp(-6.0, 44.0),
        Opt::AirHigh => s.conditions.altitude = (s.conditions.altitude + by as f64 * 100.0).clamp(0.0, 3000.0),
        Opt::AirDamp => s.conditions.humidity = ((s.conditions.humidity * 10.0).round() + by as f64).clamp(0.0, 10.0) / 10.0,
        Opt::Firm => s.conditions.firm = ((s.conditions.firm * 4.0).round() + by as f64).clamp(0.0, 4.0) / 4.0,
        Opt::Stimp => s.conditions.stimp = (s.conditions.stimp + by as f64 * 0.5).clamp(7.0, 14.0),
        Opt::Lies => {
            let i = fairwhirl_core::ground::Lies::ALL.iter().position(|l| *l == s.conditions.lies).unwrap_or(0) as i32;
            s.conditions.lies = fairwhirl_core::ground::Lies::ALL[(i + by).rem_euclid(3) as usize];
        }
        Opt::StandardDay => s.conditions = default(),
        Opt::Altitude => s.altitude = (s.altitude + by as f64 * 100.0).clamp(0.0, 3000.0),
        Opt::Lan => s.lan = !s.lan,
        Opt::Wifi => s.wifi_only = !s.wifi_only,
        Opt::Updates => s.updates = step(&Updates::ALL, s.updates, by),
        Opt::Turns => s.house.turns = step(&Turns::ALL, s.house.turns, by),
        Opt::Clock => s.house.clock = step(&CLOCKS, s.house.clock, by),
        Opt::Limit => s.house.limit = step(&Limit::ALL, s.house.limit, by),
        Opt::Flag => s.house.flag = step(&Flag::ALL, s.house.flag, by),
        Opt::Blow => s.house.blow = step(&Blow::ALL, s.house.blow, by),
        Opt::Fairway => s.house.fairway = step(&Soil::ALL, s.house.fairway, by),
        Opt::Green => s.house.green = step(&Soil::ALL, s.house.green, by),
        Opt::Again => s.house.again = step(&Again::ALL, s.house.again, by),
        Opt::Circle => s.house.circle = step(&Circle::ALL, s.house.circle, by),
        Opt::Bare => s.house.bare = !s.house.bare,
        Opt::Count => s.friends.count = step(&Count::ALL, s.friends.count, by),
        Opt::Small => s.friends.small = !s.friends.small,
        Opt::Stake => s.friends.stake = step(&STAKES, s.friends.stake, by),
        Opt::Sides => {
            // None, or two and more.
            let all: Vec<u8> = std::iter::once(0).chain(2..=Friends::most(many)).collect();
            s.friends.sides = step(&all, s.friends.sides(many), by);
        }
        Opt::One => s.rule.one = Some(nudge(&ONES, s.rule.one(), by)),
        Opt::Two => s.rule.two = Some(nudge(&TWOS, s.rule.two(), by)),
        Opt::Chip => s.rule.chip = !s.rule.chip,
        Opt::Aims => s.aims = !s.aims,
        Opt::HelpCurve => s.help.curve = step(&Curve::ALL, s.help.curve, by),
        Opt::HelpPower => s.help.power = step(&Power::ALL, s.help.power, by),
        Opt::HelpPutts => s.help.putts = !s.help.putts,
        Opt::HelpLies => {
            use fairwhirl_core::ground::Lies;
            s.help.lies = step(&[None, Some(Lies::Realistic), Some(Lies::Light), Some(Lies::Off)], s.help.lies, by);
        }
        Opt::Usual => s.house = House::default(),
        Opt::Goal(i) => {
            let g = &mut me.progress.goals;
            let v = |now: u32, unit: u32, lo: u32, hi: u32| (now as i32 + by * unit as i32).clamp(lo as i32, hi as i32) as u32;
            match i {
                0 => g.swings = v(g.swings, 5, 10, 200),
                1 => g.good = v(g.good, 2, 4, 100),
                _ => g.minutes = v(g.minutes, 5, 5, 120),
            }
        }
    }
}

/// Seconds since it came, whether it is the card of a hole, and how long it stays.
#[derive(Component)]
struct Note(f32, bool, f32);
#[derive(Component)]
struct Notes;

/// Bronze, silver and gold won with one shot are one notice, for the best of them.
fn add_toast(queue: &mut Vec<Toast>, n: Toast) {
    // Of two levels only the higher one, for the same player.
    let who = |t: &Toast| t.title.trim_end_matches(|c: char| c.is_ascii_digit()).to_string();
    let same = |q: &Toast| match n.kind {
        ToastKind::Award => q.title == n.title,
        ToastKind::Level => who(q) == who(&n),
        _ => false,
    };
    match queue.iter_mut().find(|q| q.kind == n.kind && same(q)) {
        Some(q) => *q = n,
        None => queue.push(n),
    }
}

/// What was earned in a round waits for the end of the hole and comes as one card.
fn waits(n: &Toast) -> bool {
    n.kind != ToastKind::Note
}

/// All of it in one: the best first, and how many more there are.
fn together(mut all: Vec<Toast>, most: usize) -> Vec<Toast> {
    all.sort_by_key(|n| match n.kind {
        ToastKind::Level => 0,
        ToastKind::Challenge => 1,
        ToastKind::Award => 2,
        _ => 3,
    });
    if let (1, true, Some(first)) = (most, all.len() > 1, all.first().cloned()) {
        let text = format!("And {} more on the results page.", all.len() - 1);
        return vec![Toast { text, ..first }];
    }
    if all.len() > most {
        let more = all.split_off(most - 1);
        let title = format!("And {} more", more.len());
        all.push(Toast { kind: ToastKind::Award, title, text: "The results page has them all.".into() });
    }
    all
}

/// Upright: where a notice stands clear of the boxes at the top, unless they reach too far down.
fn below(
    t: &Theme,
    firm: &Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), (With<hud::Firm>, Without<Note>)>,
) -> Option<f32> {
    let boxes = firm.iter().filter(|f| f.2.get() && !f.0.is_empty());
    let mut boxes: Vec<_> = boxes
        .map(|(n, g, _)| {
            let (y, half) = (g.translation.y * n.inverse_scale_factor, n.size.y * 0.5 * n.inverse_scale_factor);
            (y - half, y + half)
        })
        .collect();
    boxes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let high = 80.0 * t.text.max(1.0);
    let y = boxes.iter().fold(t.rim.top + 146.0, |y, b| if b.0 < y + high && b.1 + 8.0 > y { b.1 + 8.0 } else { y });
    (y + high < t.rim.top + t.size.y * 0.5).then_some(y)
}

/// Short notices that slide in at the side.
fn toasts(
    mut commands: Commands,
    mut news: MessageReader<Toast>,
    t: Res<Theme>,
    screen: Res<State<Screen>>,
    mut stack: Query<(Entity, &mut Node, &mut Visibility), With<Notes>>,
    dream: Query<(), With<crate::people::act::Dream>>,
    mut notes: Query<(Entity, &mut Note, &mut UiTransform)>,
    time: Res<Time<Real>>,
    mut sounds: MessageWriter<Play>,
    mut waiting: ResMut<Waiting>,
    (game, hud, banner): (Option<Res<Game>>, Res<Hud>, Option<Res<crate::party::Party>>),
    word: Option<Res<hud::Word>>,
    firm: Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), (With<hud::Firm>, Without<Note>)>,
) {
    let queue = &mut waiting.0;
    news.read().for_each(|n| add_toast(queue, n.clone()));
    let play = *screen.get() == Screen::Play;
    let over = play && game.as_ref().is_some_and(|g| g.stage == Stage::HoleOver);
    // The card of a hole goes with it, and nothing stands over the picture between two holes.
    let between = *screen.get() == Screen::Loading || play && game.as_ref().is_none_or(|g| g.stage == Stage::Loading);
    if !over {
        notes.iter().filter(|n| n.1.1).for_each(|(e, ..)| commands.entity(e).despawn());
    }
    // Whoever goes on to another page has seen enough of the round, and wants to see the page.
    // The results name everything already, and on a small screen a notice would hide the golfer's feet.
    let named = *screen.get() == Screen::Results;
    if named || !matches!(*screen.get(), Screen::Play | Screen::Results | Screen::Home) {
        queue.retain(|n| matches!(n.kind, ToastKind::Note));
    }
    if named && (t.small || t.tall) && screen.is_changed() {
        notes.iter_mut().for_each(|(_, mut n, _)| n.0 = n.0.max(n.2));
    }
    let Ok((root, mut place, mut seen)) = stack.single_mut() else {
        commands.spawn((Notes, GlobalZIndex(30), pinned(col(10.0))));
        return;
    };
    // A golfer's thoughts stand in the same corner: notices wait for the end of them, and for the end of a pause.
    // At a short putt the golfer stands there, too: nobody plays with a notice for a head.
    let at_ball = *screen.get() == Screen::Play && matches!(hud.stage, Stage::Aim | Stage::Swing);
    // Upright below all that stands there, if there is room.
    let tall = t.tall && play && !over;
    let sky = if tall { below(&t, &firm) } else { Some(t.rim.top + 150.0) };
    let from = sky.unwrap_or(0.0);
    let spot = Rect::new(t.left(), from, t.left() + 480.0, from + if t.tall { 80.0 } else { 100.0 });
    let on = |r: Rect| !Rect { min: r.min / t.unit, max: r.max / t.unit }.intersect(spot).is_empty();
    let head = at_ball && hud.face.is_some_and(on);
    // The pause page has the picture to itself.
    let page = play && hud.paused;
    // The banner beside the card of the last hole takes their corner.
    let feast = over && banner.is_some_and(|b| b.big());
    // Upright what is said after a hole has the same place, and so has the word for a strike.
    let said = t.tall && (over && hud.speech.is_some() || play && word.is_some_and(|w| w.0));
    let free = dream.is_empty() && !head && !between && !page && !feast && !said && sky.is_some();
    let want = if free { Visibility::Inherited } else { Visibility::Hidden };
    seen.set_if_neq(want);
    if want == Visibility::Hidden {
        return;
    }
    // Under the score in play, clear of the golfer's face after a hole, between title and level in the menus.
    // There is no room beside the level on a small screen.
    let low = over || t.small && !play && matches!(*screen.get(), Screen::Results | Screen::Home);
    let (left, right, top, bottom) = match (low, play) {
        // Upright the card of the hole is at the bottom, and the hole itself is not named above it.
        _ if t.tall => (px(t.left()), px(t.right()), px(if tall { from } else { t.rim.top + 14.0 }), auto()),
        (true, _) => (px(t.left()), auto(), auto(), px(t.rim.bottom + t.edge)),
        (_, true) => (px(t.left()), auto(), px(t.rim.top + 156.0), auto()),
        _ => (px(t.rim.left), px(t.rim.right), px(t.rim.top + 18.0), auto()),
    };
    if (place.top, place.left, place.right, place.bottom) != (top, left, right, bottom) {
        (place.left, place.right, place.top, place.bottom) = (left, right, top, bottom);
        let side = if (play || low) && !t.tall { AlignItems::Start } else { AlignItems::Center };
        if place.align_items != side {
            notes.iter().for_each(|(e, ..)| commands.entity(e).despawn());
            place.align_items = side;
        }
    }
    for (e, mut n, mut tr) in &mut notes {
        n.0 = if n.0 < 0.30 { glide(n.0, time.delta_secs(), 0.30) } else { n.0 + time.delta_secs() };
        let k = if t.calm { 1.0 } else { (n.0 / 0.30).min(1.0) };
        // A card with many lines takes longer to read.
        let out = ((n.0 - n.2) / 0.30).clamp(0.0, 1.0);
        tr.translation = {
            let gone = (1.0 - k).powi(3) + out * out;
            if (play || low) && !t.tall { Val2::px(-420.0 * gone, 0.0) } else { Val2::px(0.0, -130.0 * gone) }
        };
        if out >= 1.0 {
            commands.entity(e).despawn();
        }
    }
    // A record has the screen to itself.
    let party = game.as_ref().is_some_and(|g| g.stage == Stage::Rest && g.cheer.is_some_and(|s| s > Size::Short));
    // Lower left is also where people write to a golfer who films herself.
    let most = if play && !t.small && !t.tall { 2 } else { 1 };
    if party || notes.iter().count() >= most {
        return;
    }
    // In play the card comes when the hole is over, after the first joy, and only one for each hole.
    let ready = !play || over && game.as_ref().is_some_and(|g| g.clock > 0.7) && !notes.iter().any(|n| n.1.1);
    let list = if ready && queue.iter().any(waits) {
        let all: Vec<_> = queue.extract_if(.., |n| waits(n)).collect();
        together(
            all,
            match (t.tall, t.small) {
                // One line, over the golfer's head.
                (true, _) => 1,
                (_, true) => 3,
                _ => 5,
            },
        )
    } else if let Some(i) = queue.iter().position(|n| !waits(n)) {
        vec![queue.remove(i)]
    } else {
        return;
    };
    let look = |k| match k {
        ToastKind::Award => (Icon::Trophy, SUN, "achievement"),
        ToastKind::Level => (Icon::Bolt, CORAL, "level_up"),
        ToastKind::Ring => (Icon::Target, TEAL, "ring_closed"),
        ToastKind::Record => (Icon::Star, SUN, "record"),
        ToastKind::Challenge => (Icon::Check, TEAL, "achievement"),
        ToastKind::Note => (Icon::Bell, SKY, "ui_toggle"),
    };
    sounds.write(Play(look(list[0].kind).2));
    let (card, many) = (play && waits(&list[0]), list.len());
    let disc = if many > 1 { 36.0 } else { 46.0 };
    commands.entity(root).with_children(|p| {
        p.spawn((
            Note(0.0, card, 3.6 + 0.7 * many as f32),
            hud::Firm,
            Node {
                padding: UiRect { left: px(12), right: px(20), top: px(10), bottom: px(10) },
                border_radius: round(18.0),
                max_width: px(380),
                ..col(8.0)
            },
            paper(),
            UiTransform::default(),
        ))
        .with_children(|p| {
            for n in list {
                let (i, ink, _) = look(n.kind);
                p.spawn(row(12.0)).with_children(|p| {
                    p.spawn((
                        Node {
                            width: px(disc),
                            height: px(disc),
                            justify_content: JustifyContent::Center,
                            border_radius: round(23.0),
                            flex_shrink: 0.0,
                            ..row(0.0)
                        },
                        BackgroundColor(hue(ink)),
                    ))
                    .with_children(|p| {
                        icon(p, &t, i, disc * 0.56, if ink == SUN { hue(INK) } else { Color::WHITE });
                    });
                    p.spawn(Node { flex_shrink: 1.0, ..col(if many > 1 { 0.0 } else { 2.0 }) }).with_children(|p| {
                        text(p, &t, n.title, BODY, Face::Heavy, hue(INK));
                        if !n.text.is_empty() {
                            text(p, &t, n.text, SMALL, Face::Semi, hue(MUTED));
                        }
                    });
                });
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_medal_is_one_notice() {
        let n = |title: &str, text: &str| Toast { kind: ToastKind::Award, title: title.into(), text: text.into() };
        let mut q = vec![];
        [n("Big Stick", "Bronze"), n("Clang!", "Bronze"), n("Big Stick", "Silver"), n("Big Stick", "Gold")]
            .into_iter()
            .for_each(|t| add_toast(&mut q, t));
        assert_eq!(
            q.iter().map(|t| (t.title.as_str(), t.text.as_str())).collect::<Vec<_>>(),
            [("Big Stick", "Gold"), ("Clang!", "Bronze")]
        );
    }

    #[test]
    fn a_hole_has_one_card() {
        let n = |kind, title: &str| Toast { kind, title: title.into(), text: "Bronze".into() };
        use ToastKind::*;
        let mut q = vec![];
        [
            n(Award, "Clang!"),
            n(Level, "Sam: Level 2"),
            n(Ring, "Swings"),
            n(Level, "Sam: Level 3"),
            n(Award, "Pure"),
            n(Award, "Steady"),
        ]
        .into_iter()
        .for_each(|t| add_toast(&mut q, t));
        assert!(q.iter().all(waits) && !waits(&n(Note, "Save")));
        let card: Vec<_> = together(q.clone(), 3).into_iter().map(|t| t.title).collect();
        assert_eq!(card, ["Sam: Level 3", "Clang!", "And 3 more"]);
        let one = together(q.clone(), 1);
        assert_eq!((one.len(), one[0].title.as_str()), (1, "Sam: Level 3"));
        assert_eq!(together(q, 5).len(), 5);
    }

    /// Only until the first hole is done, and what is picked then stays.
    #[test]
    fn a_first_round_is_short_and_easy() {
        let (mut desk, mut me) = (Desk::default(), Profile { id: 3, ..default() });
        ease(&mut desk, &mut me);
        assert_eq!((LENGTHS[desk.length].0, me.settings.rule.tees), (3, Tees::Front));
        (desk.length, me.settings.rule.tees) = (1, Tees::Middle);
        ease(&mut desk, &mut me);
        assert_eq!((LENGTHS[desk.length].0, me.settings.rule.tees), (9, Tees::Middle));
        // Somebody who has played keeps what they have.
        let mut old = Profile { id: 4, ..default() };
        old.progress.counts.insert(fairwhirl_core::progress::Metric::Holes, 1.0);
        ease(&mut desk, &mut old);
        assert_eq!((LENGTHS[desk.length].0, old.settings.rule.tees), (18, Tees::Back));
    }

    #[test]
    fn only_kinds_of_holes_that_are_there() {
        let mixed = fairwhirl_content::courses().remove(0).holes;
        let short: Vec<Hole> = mixed.iter().filter(|h| h.par == 3).cycle().take(18).cloned().collect();
        let all = |holes: &[Hole]| (0..LENGTHS.len() + KINDS.len()).filter(|i| offered(*i, holes)).collect::<Vec<_>>();
        assert_eq!(all(&mixed), [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(all(&short), [0, 1, 2, 3, 6], "a course of par 3 holes only");
        for (length, then) in [(4, 0), (5, 0), (1, 1), (6, 6)] {
            let mut desk = Desk { length, hole: 2, picked: vec![1], ..default() };
            desk.moved(&short);
            assert_eq!((desk.length, desk.hole, desk.picked.len()), (then, 0, 0));
        }
    }

    /// Nine holes are the whole round there, offered once, and nobody goes round twice.
    #[test]
    fn a_course_of_nine_is_whole() {
        let all = fairwhirl_content::courses().remove(0).holes;
        let nine = &all[..9];
        let offers: Vec<_> = (0..LENGTHS.len() + KINDS.len()).filter(|i| offered(*i, nine)).collect();
        assert_eq!(offers, [0, 2, 3, 4, 5, 6]);
        let mut desk = Desk::default();
        desk.moved(nine);
        assert_eq!(desk.stretch(nine), ("9 holes".into(), "Hole 1 to 9".into()));
        assert_eq!(desk.list(nine), (0..9).collect::<Vec<_>>());
        desk.hole = 4;
        assert_eq!(desk.list(nine), [4, 5, 6, 7, 8, 0, 1, 2, 3]);
        desk.moved(&all);
        assert_eq!(desk.stretch(&all), ("18 holes".into(), "Hole 1 to 18".into()));
        desk.length = 1;
        assert_eq!(desk.stretch(&all).0, "9 holes");
        desk.moved(nine);
        assert_eq!((desk.length, desk.list(nine).len()), (0, 9));
    }

    #[test]
    fn slides_follow_the_clock() {
        let run = |dt: f32| {
            let (mut c, mut real) = (0.0, 0.0);
            while c < 0.34 {
                c = glide(c, dt, 0.34);
                real += dt;
            }
            real
        };
        assert!((run(1.0 / 60.0) - 0.34).abs() < 0.02);
        // Slow frames: one step, not seconds of creeping.
        assert_eq!(run(0.4), 0.4);
        assert_eq!(run(0.06), 0.06);
    }
}
