// SPDX-License-Identifier: Apache-2.0
//! The comic words: what a good shot sounds like in a picture book, and below it in small what it was.

use super::{Wow, ink};
use crate::{
    app::{Hud, Stage},
    ui::kit::*,
};
use bevy::prelude::*;
use fairwhirl_core::{
    Rng,
    swing::Contact,
    wow::{Bird, Feat, Row, Step, Verdict, another},
};

/// What is said about a strike, by its step.
const STRIKE: [&[&str]; 2] = [
    &["TOCK!", "PLONK!", "THWIP!", "BIFF!", "BOP!", "DINK!"],
    &["KABONK!", "FWOOSH!", "KRAKOOM!", "WHOMPA!", "BADABOOM!", "SKEDADDLE!", "KAPOWIE!", "WHIZZBANG!"],
];
/// Close to the flag, or far down the fairway, by step.
const PLACED: [&[&str]; 4] = [
    &["TIDY!", "OOH-LA-LA!", "SMOOTH!", "NEAT-O!"],
    &["BOOSH!", "YOWZA!", "HOT STUFF!", "ZINGER!"],
    &["BONKERS!", "HOLY HALIBUT!", "SHAZOOM!", "GREAT GOOSE!"],
    &["IMPOSSIBLE!", "CALL THE PRESS!", "OH MY PUTTER!", "WHAAAAT?!"],
];
const HOLED: [&[&str]; 4] = [
    &["PLOP!", "GLUG!", "CLONK!", "RATTLE!"],
    &["GULP!", "GLUG GLUG!", "KERPLUNK!", "SLURP!"],
    &["KER-PLONK!", "GOBBLED!", "DOWN IT GOES!", "WHIRLPOOL!"],
    &["IMPOSSIBLE!", "SWALLOWED WHOLE!", "MAGIC!", "WHAAAAT?!"],
];
const BIRDS: [&[&str]; 4] = [
    &["TWEET TWEET!", "CHIRP!", "FLAP FLAP!"],
    &["SCREEEECH!", "TALONS OUT!"],
    &["COLOSSAL BIRD!", "WINGSPAN!"],
    &["PIGS DO FLY!", "OINK OINK OINK!"],
];

/// Inks for each step: they get hotter.
const INKS: [&[u32]; 4] = [
    &[0xF7B000, 0x2FBF8F, 0x3FA9F5],
    &[0xF59B00, 0xFF8A3D, 0x1FA8E8],
    &[0xFF7A3D, 0xFF5FA2, 0xA777FF],
    &[0xFF4D6D, 0xF5A300, 0x1DBF73],
];

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: &'static str,
    pub small: &'static str,
    step: Step,
    ink: u32,
    shape: usize,
    /// Radians.
    lean: f32,
    age: f32,
    life: f32,
}

/// What was said last, by kind and step.
#[derive(Default)]
pub struct Last {
    said: [[Option<usize>; 4]; 4],
    ink: Option<usize>,
    shape: Option<usize>,
}

impl Last {
    fn word(&mut self, kind: usize, of: &[&'static str], step: Step, small: &'static str, life: f32, rng: &mut Rng) -> Word {
        let last = &mut self.said[kind][step as usize];
        let n = another(of.len(), *last, rng);
        *last = Some(n);
        let inks = INKS[step as usize];
        let ink = another(inks.len(), self.ink, rng);
        let shape = another(ink::SHAPES, self.shape, rng);
        (self.ink, self.shape) = (Some(ink), Some(shape));
        let lean = rng.range(0.05, 0.13) as f32 * if rng.below(2) == 0 { 1.0 } else { -1.0 };
        Word { text: of[n], small, step, ink: inks[ink], shape, lean, age: 0.0, life }
    }

    pub fn strike(&mut self, step: Step, contact: Contact, rng: &mut Rng) -> Word {
        let small = if contact == Contact::Perfect { "Perfect strike" } else { "Great strike" };
        let n = (step as usize).min(1);
        self.word(0, STRIKE[n], step, small, [0.95, 1.2][n], rng)
    }

    pub fn result(&mut self, v: &Verdict, lit: bool, rng: &mut Rng) -> Word {
        let n = v.step as usize;
        let life = [1.5, 1.9, 2.5, 3.4][n];
        if let Some(b) = v.bird {
            let small = ["Birdie", "Eagle", "Albatross", "Hole in one"][b as usize];
            let life = if b == Bird::HoleInOne { 4.5 } else { life };
            return Word {
                step: v.step.max(Step::Pure),
                ..self.word(3, BIRDS[b as usize], Step::ALL[b as usize], small, life, rng)
            };
        }
        if lit {
            const { assert!(Row::FIRE == 3) };
            return Word {
                text: "ON FIRE!",
                small: "Three good ones in a row",
                ink: 0xFF7A3D,
                shape: 0,
                life: life.max(1.9),
                ..self.word(1, PLACED[n], v.step, "", life, rng)
            };
        }
        let small = match v.feat {
            Feat::Putt => "In the hole",
            Feat::HoledOut => "Holed from off the green",
            Feat::Lagged => "Well judged",
            Feat::Near => "Close to the flag",
            Feat::Long => "Long and straight",
            Feat::Struck => "What a shot",
        };
        let holed = matches!(v.feat, Feat::Putt | Feat::HoledOut);
        self.word(1 + holed as usize, if holed { HOLED[n] } else { PLACED[n] }, v.step, small, life, rng)
    }
}

#[derive(Resource)]
pub struct Shapes([[Handle<Image>; 2]; ink::SHAPES]);

pub fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(Shapes(std::array::from_fn(|n| {
        let s = ink::shape(n);
        [images.add(s.rim), images.add(s.fill)]
    })));
}

#[derive(Component)]
pub struct Root(Room);
/// The part that leaps and trembles.
#[derive(Component)]
pub struct Leaps;

/// Puts the word on the screen, lets it leap, and takes it away.
pub fn write(
    mut commands: Commands,
    mut w: ResMut<Wow>,
    (t, hud, time, shapes): (Res<Theme>, Res<Hud>, Res<Time>, Option<Res<Shapes>>),
    mut root: Query<(Entity, &mut Root, &mut Node)>,
    mut leaps: Query<&mut UiTransform, With<Leaps>>,
    mut shown: Local<Option<(&'static str, &'static str)>>,
) {
    let busy = hud.hide || hud.paused || matches!(hud.stage, Stage::Aim | Stage::Swing | Stage::Flyover | Stage::Loading);
    let taken = taken(&t, &hud);
    let w = &mut *w;
    if let Some(k) = &mut w.word {
        k.age += time.delta_secs();
        // The card of the hole comes to where it stands.
        if hud.stage == Stage::HoleOver {
            k.life = k.life.min(k.age + 0.14);
        }
        if k.age >= k.life || busy && k.age > 0.1 {
            w.word = None;
        }
    }
    let want = w.word.as_ref().map(|k| (k.text, k.small));
    if *shown != want {
        for (e, ..) in &root {
            commands.entity(e).despawn();
        }
        *shown = want;
        if let (Some(k), Some(s)) = (&w.word, shapes) {
            put(&mut commands, &t, k, &s, &taken);
        }
        return;
    }
    let (Some(k), Ok(mut tr), Ok((_, mut r, mut node))) = (&mut w.word, leaps.single_mut(), root.single_mut()) else { return };
    // The camera has turned to the golfer: the word makes way for the face, or goes.
    if !r.0.free(&taken, r.0.x, r.0.top, r.0.fit) {
        match r.0.place(&t, &taken) {
            Some((x, top, fit)) => {
                (r.0.x, r.0.top, r.0.fit) = (x, top, fit);
                (node.left, node.top) = (px(t.rim.left + x - r.0.w * 0.5), px(t.rim.top + top));
            }
            None => k.life = k.life.min(k.age + 0.14),
        }
    }
    (tr.scale, tr.rotation) = pose(k, t.calm);
    tr.scale *= r.0.fit;
}

/// Springs out, trembles while it is there, and is gone at once.
fn pose(k: &Word, calm: bool) -> (Vec2, Rot2) {
    if calm {
        return (Vec2::ONE, Rot2::radians(k.lean));
    }
    let n = k.step as usize as f32;
    let x = (k.age / 0.2).min(1.0) - 1.0;
    let spring = 1.0 + 3.2 * x.powi(3) + 2.2 * x.powi(2);
    let leave = ((k.life - k.age) / 0.14).clamp(0.0, 1.0);
    let beat = 1.0 + (0.012 + 0.014 * n) * (k.age * (13.0 + 2.0 * n)).sin();
    let shiver = (0.012 + 0.012 * n) * (k.age * 31.0).sin() * (1.0 - k.age / k.life);
    (Vec2::splat((spring * beat * leave).max(0.02)), Rot2::radians(k.lean + shiver - 0.5 * x * x))
}

/// What must be seen: the golfer's face with the hair, the caddie's, and the flag with all that flies out of the hole.
fn taken(t: &Theme, hud: &Hud) -> Vec<Rect> {
    let rim = Vec2::new(t.rim.left, t.rim.top);
    let own = |r: Rect| Rect { min: r.min / t.unit - rim, max: r.max / t.unit - rim };
    let face = hud.face.map(own).map(|r| {
        let more = r.size() * Vec2::new(0.35, 0.2);
        Rect { min: r.min - more, max: r.max + more }
    });
    let friend = hud.caddie.map(own).map(|r| Rect { max: r.max.with_y(r.min.y + r.height() * 0.2), ..r });
    let hole = hud.pole.map(own).filter(|r| r.max.x > 0.0 && r.min.x < t.size.x).map(|r| {
        let (x, half) = (r.center().x, (r.width() * 0.5).max(t.size.x * 0.035));
        // Upright there is no beside, but room above the flag.
        Rect::new(x - half, if t.tall { r.min.y } else { r.min.y.min(0.0) }, x + half, r.max.y)
    });
    // The ball climbs in the middle of the picture.
    let (mid, half) = (t.size.x * 0.5, t.size.x * 0.06);
    let ball = Rect::new(mid - half, if t.tall { t.size.y * 0.32 } else { 0.0 }, mid + half, t.size.y);
    let middle = match hud.stage {
        Stage::Rest => hole,
        Stage::Flight => Some(ball),
        _ => None,
    };
    face.into_iter().chain(friend).chain(middle).collect()
}

/// How wide the letters are against their height.
fn letters(s: &str) -> f32 {
    let one = |c| match c {
        'W' | 'M' => 0.88,
        'I' | '!' | '-' | ' ' => 0.34,
        'T' | 'L' | 'F' | 'E' | 'J' => 0.58,
        _ => 0.68,
    };
    s.chars().map(one).sum()
}

/// Long ones stand in two lines.
fn lines(s: &str) -> Vec<&str> {
    let middle = |i: &usize| (2 * i).abs_diff(s.len());
    match s.match_indices(' ').map(|(i, _)| i).min_by_key(middle).filter(|_| s.len() > 9) {
        Some(i) => vec![&s[..i], &s[i + 1..]],
        None => vec![s],
    }
}

/// What a word takes of the screen.
struct Room {
    w: f32,
    h: f32,
    top: f32,
    x: f32,
    /// How much smaller it is than it likes to be.
    fit: f32,
}

impl Room {
    fn free(&self, taken: &[Rect], x: f32, top: f32, fit: f32) -> bool {
        let half = Vec2::new(self.w * 0.46, self.h * 0.42) * fit;
        let own = Rect::from_center_half_size(Vec2::new(x, top + self.h * 0.5), half);
        taken.iter().all(|r| own.intersect(*r).is_empty())
    }

    /// Beside all that, as large as it can be there. An upright screen has no beside, but it has room below.
    fn place(&self, t: &Theme, taken: &[Rect]) -> Option<(f32, f32, f32)> {
        [1.0, 0.92, 0.84, 0.77, 0.7, 0.64, 0.57, 0.5].into_iter().find_map(|fit| {
            let half = (self.w * 0.5 * fit).min(t.size.x * 0.5);
            // It shrinks towards its middle.
            let spare = self.h * (1.0 - fit) * 0.5;
            let tops = if t.tall { vec![138.0 - spare, t.size.y * 0.81 - self.h + spare] } else { vec![t.size.y * 0.12] };
            let across = [0.5, 0.42, 0.58, 0.33, 0.67, 0.24, 0.76, 0.0, 1.0].map(|k| (t.size.x * k).clamp(half, t.size.x - half));
            tops.iter().find_map(|top| across.into_iter().find(|x| self.free(taken, *x, *top, fit)).map(|x| (x, *top, fit)))
        })
    }
}

fn put(commands: &mut Commands, t: &Theme, k: &Word, shapes: &Shapes, taken: &[Rect]) {
    let n = k.step as usize;
    // As large as it gets beside everything else, with its points.
    let most = if t.tall { t.size.x } else { t.size.x * 0.58 };
    let share = [0.62, 0.78, 0.92, 1.0][n];
    let lines = lines(k.text);
    let wide = lines.iter().map(|l| letters(l)).fold(0.0, f32::max);
    // The points of the star need room as well, and the more the flatter it is.
    let long = (wide * if lines.len() > 1 { 2.1 } else { 1.75 } + 2.0).max(4.4);
    let tall = (2.1 + 1.25 * lines.len() as f32).max(long * 0.36);
    let size = (HUGE * [0.72, 0.92, 1.1, 1.25][n] / t.text.max(1.0)).min(most * share / long);
    let (w, h) = (long * size, size * tall);
    let top = if t.tall { 138.0 } else { t.size.y * 0.12 };
    let mut room = Room { w, h, top, x: t.size.x * 0.5, fit: 1.0 };
    (room.x, room.top, room.fit) = room.place(t, taken).unwrap_or((room.x, top, 0.6));
    let (x, top, fit) = (room.x, room.top, room.fit);
    let all = Node { left: px(t.rim.left + x - w * 0.5), top: px(t.rim.top + top), width: px(w), height: px(h), ..default() };
    let middle = Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..col(0.0) };
    let (scale, rotation) = pose(k, t.calm);
    let scale = scale * fit;
    let none = bevy::picking::Pickable::IGNORE;
    commands.spawn((Root(room), pinned(all), GlobalZIndex(8), none, DespawnOnExit(crate::app::Screen::Play))).with_children(
        |p| {
            let full = || pinned(Node { width: percent(100), height: percent(100), ..middle.clone() });
            p.spawn((Leaps, full(), UiTransform { scale, rotation, ..default() }, none)).with_children(|p| {
                for (i, ink) in [WHITE, k.ink].into_iter().enumerate() {
                    let image = ImageNode {
                        image: shapes.0[k.shape][i].clone(),
                        color: hue(ink),
                        image_mode: NodeImageMode::Stretch,
                        ..default()
                    };
                    p.spawn((pinned(Node { width: percent(100), height: percent(100), ..default() }), image, none));
                }
                p.spawn((middle.clone(), none)).with_children(|p| {
                    for line in &lines {
                        let e = over(p, t, *line, size, Face::Slant, hue(WHITE));
                        p.commands_mut().entity(e).insert((
                            TextLayout::no_wrap(),
                            none,
                            Node { margin: UiRect::vertical(px(-0.09 * size)), ..default() },
                        ));
                    }
                    let e =
                        over(p, t, k.small, (size * 0.5).min(w * 0.56 / (0.56 * k.small.len() as f32)), Face::Heavy, hue(INK));
                    p.commands_mut().entity(e).insert((TextLayout::no_wrap(), none));
                });
            });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_fit_a_line() {
        for w in STRIKE.iter().chain(&PLACED).chain(&HOLED).chain(&BIRDS).flat_map(|w| w.iter()).chain([&"ON FIRE!"]) {
            assert!(w.len() <= 16, "{w}");
        }
    }

    #[test]
    fn no_word_twice_running() {
        let (mut last, mut rng) = (Last::default(), Rng::new(4));
        let v = Verdict { step: Step::Pure, feat: Feat::Near, bird: None };
        let mut before = last.result(&v, false, &mut rng);
        for _ in 0..40 {
            let now = last.result(&v, false, &mut rng);
            assert!(now.text != before.text && now.ink != before.ink && now.shape != before.shape);
            before = now;
        }
    }
}
