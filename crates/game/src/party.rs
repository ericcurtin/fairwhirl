// SPDX-License-Identifier: Apache-2.0
//! The celebration when a personal best falls: at once, and never in the way
//! of the next shot.

use crate::{
    app::{CREW, Play, Profile, Stage},
    camera::Eye,
    fx::Bits,
    play::Game,
    roster::Roster,
    ui::kit::*,
};
use bevy::{
    input::{
        gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest},
        touch::{TouchInput, TouchPhase},
    },
    prelude::*,
};
use fairwhirl_core::{
    bests::{Feat, Kind, Scene, Size, What},
    units::Units,
};
use std::time::Duration;

/// One mark that fell, in words.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub title: String,
    pub new: String,
    /// "was 255 yd" or "beat Eric's 74".
    pub old: String,
    pub size: Size,
}

/// Starts a celebration, or joins the one that is running.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Cheer {
    /// Named when several people play.
    pub who: Option<(String, u8)>,
    pub lines: Vec<Line>,
    /// For what only the end of the hole has settled: it goes on beside the card.
    pub late: bool,
}

impl Cheer {
    pub fn size(&self) -> Size {
        self.lines.iter().map(|l| l.size).max().unwrap_or(Size::Short)
    }
}

/// Seconds of celebration.
pub fn length(s: Size) -> f32 {
    match s {
        Size::Short => 2.2,
        Size::Big => 3.8,
        Size::Biggest => 5.0,
    }
}

/// Turns marks into something to celebrate. First marks and matched ones are not:
/// there must be an earlier mark to beat, one's own or a friend's.
pub fn judge(feats: &[Feat], me: &Profile, crew: &Roster, at: &Scene, group: bool, u: Units) -> Option<Cheer> {
    let mut lines: Vec<Line> = feats
        .iter()
        .filter_map(|f| {
            let better = |a: f64, b: f64| if f.what.lower_is_better() { a < b } else { a > b };
            let shared = !matches!(f.what, What::Carry(_) | What::Pars | What::Birdies);
            // The best of everybody else, in the same book and under the same rule.
            let rival = crew
                .others
                .iter()
                .filter(|p| shared && !p.guest && p.gone.is_none())
                .filter_map(|p| Some((p, p.progress.bests.book(at.sensor).mark(&at.course, at.rule, f.what, f.hole - 1)?)))
                .reduce(|a, b| if better(b.1, a.1) { b } else { a });
            let taken = rival.filter(|(_, v)| better(f.new, *v) && f.old.is_none_or(|o| !better(o, *v)));
            let (title, new, old) = f.words(u);
            let (title, old) = match (taken, f.kind) {
                (Some((p, v)), _) if f.kind != Kind::Matched => {
                    let title = match f.what {
                        What::Course => "New course record".into(),
                        What::HoleScore => format!("Best of all on hole {}", f.hole),
                        What::Drive => "Longest drive of all".into(),
                        _ => title,
                    };
                    (title, format!("beat {}\u{2019}s {}", p.called(), f.what.value(v, u, false)))
                }
                (_, Kind::Beat) => (title, format!("was {}", old?)),
                _ => return None,
            };
            Some(Line { title, new, old, size: f.what.size() })
        })
        .collect();
    lines.sort_by_key(|l| std::cmp::Reverse(l.size));
    (!lines.is_empty()).then(|| Cheer { who: group.then(|| (me.called().to_string(), me.colour)), lines, late: false })
}

#[derive(Resource, Default)]
pub struct Party {
    pub show: Option<Cheer>,
    pub age: f32,
    long: f32,
    next: f32,
    made: bool,
    wait: bool,
}

impl Party {
    pub fn end(&mut self) {
        self.show = None;
    }

    /// A banner is up, and not just a line.
    pub fn big(&self) -> bool {
        self.show.as_ref().is_some_and(|c| c.size() > Size::Short)
    }
}

#[derive(Component)]
struct Banner;

pub struct PartyPlugin;

impl Plugin for PartyPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Cheer>().init_resource::<Party>().add_systems(PostUpdate, (begin, run, banner).chain());
    }
}

fn begin(
    mut news: MessageReader<Cheer>,
    mut party: ResMut<Party>,
    mut sounds: MessageWriter<Play>,
    pads: Query<Entity, With<Gamepad>>,
    me: Res<Profile>,
    mut rumble: MessageWriter<GamepadRumbleRequest>,
) {
    for c in news.read() {
        let size = c.size();
        match &mut party.show {
            // Ball speed at impact, then the drive itself: one celebration.
            Some(s) if s.who == c.who => {
                s.lines.retain(|l| !c.lines.iter().any(|n| n.title == l.title));
                s.lines.extend(c.lines.iter().cloned());
                s.lines.sort_by_key(|l| std::cmp::Reverse(l.size));
                s.late |= c.late;
            }
            s => *s = Some(c.clone()),
        }
        (party.age, party.next, party.long, party.made) = (0.0, 0.0, length(size), false);
        sounds.write(Play("record"));
        match size {
            Size::Short => {}
            Size::Big => _ = sounds.write_batch([Play("sting_birdie"), Play("cheer")]),
            Size::Biggest => _ = sounds.write_batch([Play("sting_win"), Play("cheer"), Play("applause_big")]),
        }
        if me.settings.rumble {
            let ms = [160, 480, 900][size as usize];
            for gamepad in &pads {
                rumble.write(GamepadRumbleRequest::Add {
                    gamepad,
                    duration: Duration::from_millis(ms),
                    intensity: GamepadRumbleIntensity { weak_motor: 0.8, strong_motor: 0.5 },
                });
            }
        }
    }
}

/// Confetti and fireworks, until the time is up, somebody presses something, or the next shot is on.
fn run(
    mut party: ResMut<Party>,
    mut bits: ResMut<Bits>,
    mut game: Option<ResMut<Game>>,
    eye: Query<&Transform, With<Eye>>,
    me: Res<Profile>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<&Gamepad>,
    mut touches: MessageReader<TouchInput>,
) {
    let touched = touches.read().any(|t| t.phase == TouchPhase::Started);
    let Some((size, late)) = party.show.as_ref().map(|c| (c.size(), c.late)) else { return };
    party.age += time.delta_secs();
    let pressed = touched
        || keys.get_just_pressed().next().is_some()
        || mouse.get_just_pressed().next().is_some()
        || pads.iter().any(|p| p.get_just_pressed().next().is_some());
    let on = game.as_ref().is_some_and(|g| match g.stage {
        Stage::Rest | Stage::Replay => true,
        Stage::Flight => size == Size::Short,
        Stage::HoleOver => late,
        _ => false,
    });
    if party.age > party.long || !on || (pressed && party.age > 0.25) {
        party.end();
        // A press also ends the wait for the next shot.
        if pressed
            && let Some(g) = &mut game
            && g.stage == Stage::Rest
        {
            g.clock = 99.0;
        }
        return;
    }
    if me.settings.calm || size == Size::Short {
        return;
    }
    let Ok(eye) = eye.single() else { return };
    let (f, r, u) = (eye.forward().as_vec3(), eye.right().as_vec3(), Vec3::Y);
    while party.next <= party.age.min(party.long - 1.4) {
        party.next += 0.045;
        for side in [-1.0f32, 1.0] {
            bits.confetti(6, eye.translation + f * 4.2 + r * side * 2.9 - u * 1.5, u * 6.4 - r * side * 1.7);
        }
        if size == Size::Biggest && (party.next / 0.045) as i32 % 9 == 0 {
            let level = f.with_y(0.0).normalize_or(Vec3::NEG_Z);
            bits.firework(eye.translation + level * 48.0, r);
        }
    }
}

/// Big enough to read from across the room.
fn banner(
    mut commands: Commands,
    mut party: ResMut<Party>,
    t: Option<Res<Theme>>,
    mut old: Query<(Entity, &mut UiTransform), With<Banner>>,
    word: Option<Res<crate::ui::hud::Word>>,
    round: Option<Res<crate::app::Round>>,
) {
    let Some(t) = t else { return };
    if t.is_changed() {
        party.made = false;
    }
    if party.show.is_none() || !party.made {
        old.iter().for_each(|(e, _)| commands.entity(e).despawn());
    }
    // A line about the ball waits until the word for the strike is gone: both have the same place.
    if !party.made && party.age < 2.0 && word.is_some_and(|w| w.0) && party.show.as_ref().is_some_and(|c| c.size() == Size::Short)
    {
        party.wait = true;
        return;
    }
    if std::mem::take(&mut party.wait) {
        party.age = 0.0;
    }
    let age = party.age;
    if let Some(c) = party.show.clone() {
        if !party.made {
            party.made = true;
            build(&mut commands, &t, &c, round.is_some_and(|r| r.bare()));
            return;
        }
        for (_, mut tr) in &mut old {
            let k = if t.calm { 1.0 } else { (age / 0.26).min(1.0) };
            // Overshoots a little, then settles.
            let s = 1.0 + 1.9 * (k - 1.0).powi(3) + 0.9 * (k - 1.0).powi(2);
            tr.scale = Vec2::splat(s.max(0.05));
        }
    }
}

/// A line about the ball stands in the middle, but `aside` where the ball itself flies there.
pub fn build(commands: &mut Commands, t: &Theme, c: &Cheer, aside: bool) {
    let short = c.size() == Size::Short;
    let tall = t.size.x < t.size.y;
    // Beside the card the golfer's face is right below it.
    let above = c.late && t.tall;
    let small = if above { 0.5 } else { 0.72 };
    let k = if t.small || t.tall { small / t.text.max(1.0) } else { 1.0 };
    // Upright a long line breaks.
    let line = |gap: f32| {
        let wrap = if t.tall { FlexWrap::Wrap } else { FlexWrap::NoWrap };
        Node { flex_wrap: wrap, justify_content: JustifyContent::Center, ..row(gap) }
    };
    let place = pinned(Node {
        left: px(t.rim.left),
        right: px(t.rim.right),
        // Beside the golfer on wide screens, above on tall ones.
        bottom: if short || tall { auto() } else { px(t.rim.bottom + t.size.y * 0.06) },
        top: px(t.rim.top
            + if above {
                14.0
            } else if short {
                t.size.y * 0.27
            } else if tall {
                t.size.y * 0.12
            } else {
                t.size.y * 0.06
            }),
        padding: UiRect::horizontal(percent(3)),
        justify_content: if (short || tall) && !aside { JustifyContent::Center } else { JustifyContent::Start },
        ..row(0.0)
    });
    commands
        .spawn((
            Banner,
            GlobalZIndex(8),
            place,
            UiTransform { scale: Vec2::splat(if t.calm { 1.0 } else { 0.05 }), ..default() },
            bevy::picking::Pickable::IGNORE,
        ))
        .with_children(|p| {
            let node = Node {
                padding: UiRect::axes(px(if short { 22.0 } else { 40.0 * k }), px(if short { 10.0 } else { 18.0 * k })),
                border_radius: round(if short { 24.0 } else { 34.0 }),
                border: UiRect::all(px(if short { 2.0 } else { 5.0 })),
                align_items: AlignItems::Center,
                max_width: percent(if short || tall { 100 } else { 56 }),
                ..col(if short { 0.0 } else { 4.0 })
            };
            let ink = if short { (0x2A3E66, INK) } else { (0xFF7467, 0xD93226) };
            p.spawn((
                node,
                slope(ink.0, ink.1),
                BorderColor::all(hue(SUN)),
                BoxShadow::new(fade(0x05101F, 0.45), px(0), px(12), px(0), px(40)),
            ))
            .with_children(|p| {
                if let Some((name, colour)) = &c.who {
                    p.spawn(row(10.0)).with_children(|p| {
                        p.spawn((
                            Node {
                                width: px(20),
                                height: px(20),
                                border_radius: round(10.0),
                                border: UiRect::all(px(3)),
                                ..default()
                            },
                            BackgroundColor(hue(CREW[*colour as usize % CREW.len()])),
                            BorderColor::all(Color::WHITE),
                        ));
                        text(p, t, name.clone(), HEAD * k, Face::Heavy, Color::WHITE);
                    });
                }
                let first = &c.lines[0];
                if short {
                    for l in &c.lines {
                        p.spawn(line(14.0)).with_children(|p| {
                            text(p, t, l.title.clone(), LEAD, Face::Bold, Color::WHITE);
                            text(p, t, l.new.clone(), HEAD + 4.0, Face::Slant, hue(SUN));
                            text(p, t, l.old.clone(), LEAD, Face::Semi, fade(WHITE, 0.85));
                        });
                    }
                    return;
                }
                text(p, t, first.title.clone(), (TITLE + 4.0) * k, Face::Slant, Color::WHITE);
                p.spawn(Node {
                    align_items: AlignItems::Baseline,
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::Center,
                    ..row(20.0)
                })
                .with_children(|p| {
                    text(p, t, first.new.clone(), 104.0 * k, Face::Slant, hue(SUN));
                    text(p, t, first.old.clone(), (HEAD + 4.0) * k, Face::Bold, Color::WHITE);
                });
                // Upright two people stand right below it.
                let k = if t.tall { k.max(0.85 / t.text.max(1.0)) } else { k.max(0.85) };
                for l in c.lines.iter().skip(1).take(6) {
                    p.spawn((
                        Node { padding: UiRect::axes(px(18), px(6)), border_radius: round(18.0), ..line(14.0) },
                        BackgroundColor(fade(INK, 0.28)),
                    ))
                    .with_children(|p| {
                        text(p, t, l.title.clone(), LEAD * k, Face::Bold, Color::WHITE);
                        text(p, t, l.new.clone(), HEAD * k, Face::Slant, hue(SUN));
                        text(p, t, l.old.clone(), LEAD * k, Face::Semi, Color::WHITE);
                    });
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use fairwhirl_core::bests::Bests;

    fn at() -> Scene {
        Scene { course: "c".into(), hole: 6, rule: default(), sensor: false, counts: true, help: None }
    }
    fn person(name: &str, hole: &[u32]) -> Profile {
        let mut p = Profile { id: name.len() as u64, name: name.into(), ..default() };
        for s in hole {
            p.progress.bests.hole(&at(), *s, 4, 1);
        }
        p
    }

    #[test]
    fn first_and_matched_marks_are_not_celebrated() {
        let (me, crew) = (person("Eric", &[]), Roster::default());
        let mut b = Bests::default();
        for (score, party) in [(5, false), (5, false), (4, true), (4, false), (6, false)] {
            let c = judge(&b.hole(&at(), score, 4, 1), &me, &crew, &at(), false, Units::Yards);
            assert_eq!(c.is_some(), party, "{score}");
            if let Some(c) = c {
                assert_eq!(
                    (c.lines[0].title.as_str(), c.lines[0].new.as_str(), c.lines[0].old.as_str()),
                    ("New best on hole 7", "4", "was 5")
                );
            }
        }
    }

    #[test]
    fn taking_a_mark_from_a_friend_names_them() {
        let me = person("Sam", &[]);
        let mut crew = Roster::default();
        crew.others.push(person("Eric", &[4]));
        crew.others.push(Profile { guest: true, ..person("Guest", &[2]) });
        let mut b = Bests::default();
        // Not yet: Eric's 4 stands.
        assert!(judge(&b.hole(&at(), 5, 4, 1), &me, &crew, &at(), true, Units::Yards).is_none());
        let c = judge(&b.hole(&at(), 3, 4, 2), &me, &crew, &at(), true, Units::Yards).unwrap();
        assert_eq!((c.lines[0].old.as_str(), c.who.unwrap().0.as_str()), ("beat Eric\u{2019}s 4", "Sam"));
        // Now it is Sam's own mark that falls.
        let c = judge(&b.hole(&at(), 2, 4, 3), &me, &crew, &at(), true, Units::Yards).unwrap();
        assert_eq!(c.lines[0].old, "was 3");
    }

    #[test]
    fn several_at_once_make_one_celebration() {
        let feat = |what, new: f64, old: f64| Feat { what, kind: Kind::Beat, hole: 7, new, old: Some(old) };
        let list = [
            feat(What::Carry(fairwhirl_core::Club::Driver), 230.0, 220.0),
            feat(What::Course, 71.0, 74.0),
            feat(What::HoleScore, 3.0, 4.0),
        ];
        let c = judge(&list, &person("Eric", &[]), &Roster::default(), &at(), false, Units::Yards).unwrap();
        assert_eq!((c.lines.len(), c.lines[0].title.as_str(), c.size()), (3, "Course record", Size::Biggest));
        assert!(length(Size::Short) >= 2.0 && length(Size::Biggest) <= 5.0);
    }
}
