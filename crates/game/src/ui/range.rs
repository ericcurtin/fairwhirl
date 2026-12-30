// SPDX-License-Identifier: Apache-2.0
//! The balls of the range on the pause page: every one with its numbers, to be taken out, and as a file for a spreadsheet.

use super::{
    Ctx, Style, Tap,
    course::{pick, soft_scroller},
    draw::Icon,
    kit::*,
    numbers::{bare, label, name, say, sided, unit},
};
use crate::app::{Act, LastShot, Round, Struck};
use bevy::prelude::*;
use fairwhirl_core::{
    Club, Measured, Value,
    units::{FOOT, MPH, Units},
};
use std::{
    io::{Error, ErrorKind, Result, Write},
    path::{Path, PathBuf},
};

/// So many rows are drawn. The table has them all.
const MOST: usize = 100;
/// The first ones have room on every screen.
const SHOWN: [Value; 7] =
    [Value::Carry, Value::Offline, Value::BallSpeed, Value::Launch, Value::Spin, Value::ClubSpeed, Value::Apex];

/// The balls of this hole with their places, the newest first, those taken out as well.
pub fn listed(r: &Round, of: Option<Club>) -> impl Iterator<Item = (usize, &Struck)> + Clone {
    r.shots.iter().enumerate().rev().filter(move |(_, s)| s.hole == r.hole && !s.off && of.is_none_or(|c| s.shot.club == c))
}

/// This club, if there are balls with it.
pub fn chosen(r: &Round, of: Option<Club>) -> Option<Club> {
    of.filter(|c| listed(r, Some(*c)).next().is_some())
}

/// The next club there are balls with. Before the first and after the last are all of them.
pub fn step(r: &Round, of: Option<Club>, by: i32) -> Option<Club> {
    let clubs = Club::ALL.iter().copied().filter(|c| listed(r, Some(*c)).next().is_some());
    let all: Vec<Option<Club>> = std::iter::once(None).chain(clubs.map(Some)).collect();
    let now = all.iter().position(|c| *c == chosen(r, of)).unwrap_or(0);
    all[(now as i32 + by).rem_euclid(all.len() as i32) as usize]
}

/// A swing on the screen has fewer numbers.
fn all(s: &LastShot) -> Measured {
    let mut m = s.all;
    for (v, x) in [
        (Value::Carry, s.carry),
        (Value::Total, s.total),
        (Value::Offline, s.offline),
        (Value::BallSpeed, s.ball_speed),
        (Value::Launch, s.launch),
        (Value::Spin, s.spin),
    ] {
        if m.get(v).is_none() {
            m.set(v, x);
        }
    }
    m
}

pub fn balls(p: &mut Kids, c: &Ctx, r: &Round) {
    let t = c.t;
    let u = c.me.settings.units;
    let of = chosen(r, c.desk.of);
    let count = |n: usize| if n == 1 { "1 ball".into() } else { format!("{n} balls") };
    let (value, note) = match of {
        None => ("All clubs".into(), count(listed(r, None).filter(|b| !b.1.out).count())),
        Some(club) => {
            let all = r.pattern(club);
            let far = |x: f64| u.distance(x);
            let note = match all.balls {
                0 => count(0),
                1 => format!("1 ball  \u{b7}  carry {:.0} {}", far(all.carry), u.short()),
                n => format!(
                    "{}  \u{b7}  carry {:.0} \u{b1} {:.0} {}  \u{b7}  offline {} \u{b1} {:.0}",
                    count(n),
                    far(all.carry),
                    far(all.carry_off),
                    u.short(),
                    sided(far(all.offline), 0),
                    far(all.offline_off),
                ),
            };
            (club.name().to_string(), note)
        }
    };
    pick(p, t, &value, &note, Tap::Of(-1), Tap::Of(1));

    let k = t.text;
    let gap = if t.tall { 6.0 } else { 10.0 };
    let (nr, club, cell, end) = (30.0 * k, if t.tall { 38.0 } else { 104.0 } * k, 78.0 * k, 88.0 * k);
    let room = t.size.x - 2.0 * t.edge - if t.small || t.tall { 28.0 } else { 52.0 } - 2.0 * gap - nr - club - end - 2.0 * gap;
    let n = ((room / (cell + gap)) as usize).clamp(1, SHOWN.len());
    let line = |p: &mut Kids, back: Color, words: Vec<String>, ink: Color, face: Face, last: &dyn Fn(&mut Kids)| {
        let node = Node { padding: UiRect::axes(px(gap), px(3)), border_radius: round(12.0), flex_shrink: 0.0, ..row(gap) };
        p.spawn((node, BackgroundColor(back))).with_children(|p| {
            for (i, s) in words.into_iter().enumerate() {
                let w = [nr, club].get(i).copied().unwrap_or(cell);
                let to = if i == 1 { JustifyContent::Start } else { JustifyContent::End };
                p.spawn(Node { width: px(w), flex_shrink: 0.0, justify_content: to, ..row(0.0) }).with_children(|p| {
                    text(p, t, s, SMALL, face, ink);
                });
            }
            p.spawn(Node { width: px(end), flex_shrink: 0.0, justify_content: JustifyContent::End, flex_grow: 1.0, ..row(0.0) })
                .with_children(last);
        });
    };
    let head = ["".into(), "Club".into()].into_iter().chain(SHOWN[..n].iter().map(|v| label(*v, u, true))).collect();
    line(p, Color::NONE, head, hue(MUTED), Face::Bold, &|_| {});
    soft_scroller(p, t, "balls", 4.0, |p| {
        for (i, s) in listed(r, of).take(MOST) {
            let m = all(&s.shot);
            let club = if t.tall { s.shot.club.code() } else { s.shot.club.name() };
            let words = [(i + 1).to_string(), club.into()];
            let words = words.into_iter().chain(SHOWN[..n].iter().map(|v| say(&m, *v, |v, x| bare(v, x, u)))).collect();
            let (back, ink, what) = if s.out { (Color::NONE, MUTED, "Back in") } else { (hue(WHITE), INK, "Delete") };
            line(p, back, words, hue(ink), Face::Regular, &|p| {
                let node = Node {
                    width: percent(100),
                    min_height: px(t.touch(38.0)),
                    justify_content: JustifyContent::Center,
                    border_radius: round(12.0),
                    ..row(0.0)
                };
                pad(p, Style::Off, node, Tap::Act(Act::Out(i)), |p| {
                    text(p, t, what, SMALL, Face::Bold, hue(INK));
                });
            });
        }
    });
    if !c.desk.saved.is_empty() {
        text(p, t, c.desk.saved.clone(), SMALL, Face::Regular, hue(INK));
    }
    p.spawn(Node { justify_content: JustifyContent::Center, flex_shrink: 0.0, ..row(10.0) }).with_children(|p| {
        button(p, t, Style::Light, Some(Icon::Grid), "Save as a table", Tap::Table);
    });
}

/// A value as a plain number in the unit of the head.
fn number(v: Value, x: f64, u: Units) -> String {
    let yd = u == Units::Yards;
    let (x, digits) = match v {
        Value::Carry | Value::Total | Value::Offline | Value::OwnCarry => (u.distance(x), 1),
        Value::Apex => (if yd { x / FOOT } else { x }, 1),
        Value::BallSpeed | Value::ClubSpeed | Value::ImpactSpeed | Value::AfterSpeed => (if yd { x / MPH } else { x }, 1),
        Value::LowPoint => (if yd { x / FOOT * 12.0 } else { x * 100.0 }, 1),
        Value::Spin | Value::BackSpin | Value::SideSpin | Value::Closure => (x, 0),
        Value::Smash | Value::Backswing | Value::Downswing | Value::FollowThrough => (x, 2),
        Value::Marked => (x, 0),
        _ => (x, 1),
    };
    let s = format!("{x:.digits$}");
    if s.trim_start_matches('-').trim_matches(['0', '.']).is_empty() { s.trim_start_matches('-').into() } else { s }
}

/// The unit in plain letters, for programs that guess at the alphabet of a file.
fn plain(v: Value, u: Units) -> &'static str {
    use Value::*;
    match v {
        Closure => "deg/s",
        Launch | Direction | Axis | Landing | Attack | Path | Face | FaceToPath | Loft | Lie | SpinLoft | Plane | PlaneSide => {
            "deg"
        }
        _ => unit(v, u),
    }
}

/// Commas between, one line for each ball in the order they were hit. What is missing stays empty, a guess is named
/// in the last column, and right is positive.
pub fn table<'a>(newest_first: impl Iterator<Item = &'a Struck>, u: Units) -> String {
    let mut balls: Vec<_> = newest_first.filter(|s| !s.out).collect();
    balls.reverse();
    let head = Value::ALL.iter().map(|v| match plain(*v, u) {
        "" => format!("\"{}\"", name(*v).0),
        unit => format!("\"{} ({unit})\"", name(*v).0),
    });
    let mut out = format!("Ball,Club,{},Estimated\r\n", head.collect::<Vec<_>>().join(","));
    for (i, s) in balls.into_iter().enumerate() {
        let m = all(&s.shot);
        let cells = Value::ALL.iter().map(|v| m.get(*v).map_or(String::new(), |(x, _)| number(*v, x, u)));
        let cells = cells.collect::<Vec<_>>().join(",");
        let guessed = Value::ALL.iter().filter(|v| m.get(**v).is_some_and(|g| g.1)).map(|v| name(*v).0);
        let guessed = guessed.collect::<Vec<_>>().join("; ");
        out += &format!("{},{},{cells},\"{guessed}\"\r\n", i + 1, s.shot.club.name());
    }
    out
}

/// Into a new file with the next free number. None is ever written over.
pub fn store(to: &Path, table: &str) -> Result<PathBuf> {
    std::fs::create_dir_all(to)?;
    for n in 1..10_000 {
        let path = to.join(format!("Fairwhirl range {n}.csv"));
        match std::fs::File::create_new(&path) {
            Ok(mut f) => {
                return match f.write_all(table.as_bytes()).and_then(|_| f.sync_all()) {
                    Ok(()) => Ok(path),
                    // Half a table is none.
                    Err(e) => {
                        std::fs::remove_file(&path).ok();
                        Err(e)
                    }
                };
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(Error::from(ErrorKind::AlreadyExists))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ball(club: Club, carry: f64) -> Struck {
        let mut all = Measured::default();
        all.set(Value::Carry, carry);
        all.set(Value::ClubSpeed, 100.0 * MPH);
        all.guess(Value::Spin, 2600.4);
        let shot = LastShot {
            club,
            carry,
            total: carry,
            offline: -9.144,
            ball_speed: 150.0 * MPH,
            launch: 12.34,
            spin: 2600.4,
            club_speed: None,
            measured: None,
            all,
        };
        Struck { shot, hole: 0, path: vec![], out: false, at: None, gone: None, aimed: None, off: false }
    }

    #[test]
    fn a_table_says_what_is_known() {
        let mut balls = [ball(Club::Iron7, 91.44), ball(Club::Driver, 182.88), ball(Club::Driver, 200.0)];
        balls[0].out = true;
        // The newest stands first on the page, the oldest first in the file.
        balls.reverse();
        let text = table(balls.iter(), Units::Yards);
        assert!(text.is_ascii(), "{text}");
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 3, "the one taken out is not in it");
        assert!(lines[0].starts_with("Ball,Club,\""), "{}", lines[0]);
        let heads: Vec<_> = lines[0].split("\",\"").collect();
        assert_eq!(heads.len(), Value::ALL.len());
        // No comma stands inside a cell of a ball.
        let first: Vec<_> = lines[1].split(',').collect();
        assert_eq!(first.len(), Value::ALL.len() + 3);
        let of = |v: Value| first[2 + Value::ALL.iter().position(|x| *x == v).unwrap()];
        assert_eq!((first[0], first[1]), ("1", "Driver"));
        assert_eq!((of(Value::Carry), of(Value::Offline), of(Value::BallSpeed)), ("200.0", "-10.0", "150.0"));
        assert_eq!((of(Value::Spin), of(Value::Attack), *first.last().unwrap()), ("2600", "", "\"Spin\""));
    }

    #[test]
    fn no_table_is_written_over() {
        let dir = std::env::temp_dir().join(format!("fairwhirl-table-{}", std::process::id()));
        let (a, b) = (store(&dir, "a").unwrap(), store(&dir, "b").unwrap());
        assert_ne!(a, b);
        assert_eq!((std::fs::read_to_string(&a).unwrap(), std::fs::read_to_string(&b).unwrap()), ("a".into(), "b".into()));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
