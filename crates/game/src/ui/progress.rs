// SPDX-License-Identifier: Apache-2.0
//! Rings, medals, records and clubs.

use super::{
    Ctx, Tap,
    draw::{Icon, metric_icon},
    kit::*,
    menus::{challenge, face, margins, ring_list, section, shade, sheet, tabs, top},
    numbers,
    players::{cell_width, hole_line},
};
use crate::app::{Past, today};
use bevy::prelude::*;
use fairwhirl_core::{
    Club, Value,
    bests::{Marks, Run, What, rule_key, rule_name},
    progress::{Achievement, ClubShot, Metric, Progress, WEEK_DAYS, week_of, weekday},
    round::par_text,
    units::Units,
};

/// Metal of a tier: single-tier awards are gold.
pub fn metal(a: &Achievement, tier: u32) -> usize {
    match (tier, a.tiers.len()) {
        (0, _) => 0,
        (_, 1) => 3,
        (t, _) => t.min(4) as usize,
    }
}

pub fn progress(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    shade(p, t, Side::Top, 0.5, 60.0);
    p.spawn(Node { width: percent(100), height: percent(100), padding: margins(t), ..col(14.0) }).with_children(|p| {
        top(p, t, "Progress", |p| tabs(p, t, c.desk.tab, &["Activity", "Medals", "Records", "Clubs"]));
        match c.desk.tab {
            0 => activity(p, c),
            1 => medals(p, c),
            2 => records(p, c),
            _ => clubs(p, c),
        }
    });
}

fn card(n: Node) -> impl Bundle {
    (Node { padding: UiRect::all(px(18)), border_radius: round(20.0), flex_shrink: 0.0, ..n }, BackgroundColor(hue(WHITE)))
}

/// Two cards beside each other, or below.
fn sides(t: &Theme) -> Node {
    let n = if t.tall { col(12.0) } else { Node { align_items: AlignItems::Stretch, ..row(12.0) } };
    Node { flex_shrink: 0.0, ..n }
}

fn activity(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let pr = &c.me.progress;
    let (day, g) = (today(), &pr.goals);
    let half = if t.tall { auto() } else { px(0) };
    sheet(p, t, "activity", 1080.0, |p| {
        p.spawn(sides(t)).with_children(|p| {
            let log = pr.day(day);
            p.spawn(card(Node { ..row(22.0) })).with_children(|p| {
                let s = if t.small { 150.0 } else { 196.0 };
                image(p, c.g.ring(log.rings(g), true), s, s);
                p.spawn(col(12.0))
                    .with_children(|p| ring_list(p, t, [log.swings, log.good, log.minutes()], [g.swings, g.good, g.minutes]));
            });
            p.spawn(card(Node { flex_grow: 1.0, flex_basis: half, justify_content: JustifyContent::SpaceBetween, ..col(10.0) }))
                .with_children(|p| {
                    let (level, have, need) = pr.level_bar();
                    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(8.0) }).with_children(|p| {
                        text(p, t, format!("Level {level}"), HEAD, Face::Slant, hue(INK));
                        text(p, t, format!("{have} / {need} XP"), SMALL + 1.0, Face::Semi, hue(MUTED));
                    });
                    p.spawn(row(0.0)).with_children(|p| {
                        bar(p, have as f32 / need.max(1) as f32, 0.0, CORAL, fade(INK, 0.10), 12.0);
                    });
                    p.spawn(row(12.0)).with_children(|p| {
                        icon(p, t, Icon::Flame, 38.0, hue(if pr.streak > 0 { CORAL } else { 0xC2CAD8 }));
                        p.spawn(Node { flex_grow: 1.0, ..col(0.0) }).with_children(|p| {
                            text(p, t, format!("{} week streak", pr.streak), LEAD, Face::Heavy, hue(INK));
                            let days = pr.week_days(week_of(day));
                            let left = WEEK_DAYS.saturating_sub(days);
                            text(
                                p,
                                t,
                                if left == 0 {
                                    "This week is safe.".into()
                                } else {
                                    format!("Close your rings on {left} more day{} this week.", if left == 1 { "" } else { "s" })
                                },
                                SMALL,
                                Face::Regular,
                                hue(MUTED),
                            );
                        });
                        chip(p, t, Some(Icon::Snow), &format!("{}", pr.freezes), fade(SKY, 0.18), hue(INK));
                    });
                    text(
                        p,
                        t,
                        "A freeze saves your streak in a week you miss. You earn one every four weeks.",
                        SMALL,
                        Face::Regular,
                        hue(MUTED),
                    );
                });
        });
        // Two weeks of days.
        p.spawn(card(col(12.0))).with_children(|p| {
            text(p, t, "Last two weeks", LEAD, Face::Slant, hue(INK));
            // Upright a line for each week.
            let lines = Node { flex_wrap: if t.tall { FlexWrap::Wrap } else { FlexWrap::NoWrap }, row_gap: px(8), ..row(4.0) };
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..lines }).with_children(|p| {
                for d in (0..14).rev() {
                    let date = day - d;
                    let n = Node { width: if t.tall { percent(13) } else { auto() }, ..col(4.0) };
                    p.spawn(Node { align_items: AlignItems::Center, ..n }).with_children(|p| {
                        let s = if t.small || t.tall { 42.0 } else { 58.0 };
                        image(p, c.g.ring(pr.day(date).rings(g), false), s, s);
                        text(
                            p,
                            t,
                            ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][weekday(date)],
                            SMALL,
                            if d == 0 { Face::Heavy } else { Face::Semi },
                            hue(if d == 0 { CORAL } else { MUTED }),
                        );
                    });
                }
            });
        });
        p.spawn(sides(t)).with_children(|p| {
            p.spawn(card(Node { flex_grow: 1.0, flex_basis: half, ..col(12.0) })).with_children(|p| {
                text(p, t, "Weekly challenges", LEAD, Face::Slant, hue(INK));
                for (ch, have, done) in pr.challenge_progress(day) {
                    challenge(p, t, &format!("{}  +{} XP", ch.text(), ch.xp), have, ch.goal, done);
                }
            });
            p.spawn(card(Node { flex_grow: 1.0, flex_basis: half, ..col(9.0) })).with_children(|p| {
                let r = pr.recap(week_of(day));
                text(p, t, "This week so far", LEAD, Face::Slant, hue(INK));
                let line = |p: &mut Kids, a: &str, b: String| {
                    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(8.0) }).with_children(|p| {
                        text(p, t, a, BODY - 1.0, Face::Regular, hue(INK_SOFT));
                        text(p, t, b, BODY, Face::Heavy, hue(INK));
                    });
                };
                line(p, "Active days", r.active_days.to_string());
                line(p, "Swings", r.swings.to_string());
                line(p, "Good strikes", r.good.to_string());
                line(p, "Holes under par", format!("{} of {}", r.under_par, r.holes));
                line(
                    p,
                    "XP",
                    format!("{} ({}{} on last week)", r.xp, if r.change < 0 { "\u{2212}" } else { "+" }, r.change.abs()),
                );
            });
        });
    });
}

fn medals(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let pr = &c.me.progress;
    let list = &c.book.awards;
    let u = c.me.settings.units;
    // Upright the chosen one is below the list, beside its words.
    let sides = if t.tall { col(10.0) } else { row(14.0) };
    p.spawn(Node {
        flex_grow: 1.0,
        min_height: px(0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Stretch,
        ..sides
    })
    .with_children(|p| {
        p.spawn(Node { flex_grow: 1.0, max_width: px(800), min_height: px(0), ..col(0.0) }).with_children(|p| {
            sheet(p, t, "medals", 800.0, |p| {
                let won = list.iter().filter(|a| pr.tier(&a.id) > 0).count();
                section(p, t, &format!("{won} of {} won", list.len()));
                p.spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    row_gap: px(10),
                    justify_content: JustifyContent::Center,
                    flex_shrink: 0.0,
                    ..row(10.0)
                })
                .with_children(|p| {
                    let mut order: Vec<usize> = (0..list.len()).collect();
                    order.sort_by_key(|i| pr.tier(&list[*i].id) == 0);
                    for i in order {
                        let a = &list[i];
                        let tier = pr.tier(&a.id);
                        let on = i == c.desk.award;
                        p.spawn((
                            Node {
                                width: match (t.tall, t.small) {
                                    (true, _) => percent(31),
                                    (_, true) => px(112),
                                    _ => px(134),
                                },
                                height: px(if t.small || t.tall { 126.0 } else { 150.0 }),
                                align_items: AlignItems::Center,
                                padding: UiRect::all(px(8)),
                                border_radius: round(18.0),
                                border: UiRect::all(px(3)),
                                ..col(6.0)
                            },
                            BackgroundColor(hue(WHITE)),
                            BorderColor::all(if on { hue(CORAL) } else { Color::NONE }),
                            Press { tap: Tap::Award(i), grow: 1.03 },
                            UiTransform::default(),
                        ))
                        .with_children(|p| {
                            let s = if t.small || t.tall { 62.0 } else { 82.0 };
                            image(p, c.g.medals.get(&(metric_icon(a.metric), metal(a, tier))).cloned().unwrap_or_default(), s, s);
                            let e = text(
                                p,
                                t,
                                a.name.clone(),
                                SMALL / t.text.max(1.0),
                                Face::Bold,
                                hue(if tier > 0 { INK } else { MUTED }),
                            );
                            p.commands_mut().entity(e).insert(TextLayout::justify(Justify::Center));
                        });
                    }
                });
            });
        });
        // The chosen one.
        let a = &list[c.desk.award.min(list.len() - 1)];
        let tier = pr.tier(&a.id);
        let place = if t.tall {
            Node { flex_shrink: 0.0, min_height: px(148), padding: UiRect::all(px(14)), border_radius: round(26.0), ..row(14.0) }
        } else {
            Node {
                width: px(if t.small { 262.0 } else { 330.0 }),
                padding: UiRect::all(px(if t.small { 14.0 } else { 24.0 })),
                border_radius: round(26.0),
                align_items: AlignItems::Center,
                ..col(if t.small { 8.0 } else { 14.0 })
            }
        };
        let words = |p: &mut Kids| {
            let mid = |p: &mut Kids, s: String, z: f32, f: Face, ink: u32| {
                let e = text(p, t, s, z, f, hue(ink));
                p.commands_mut().entity(e).insert(TextLayout::justify(Justify::Center));
            };
            mid(p, a.name.clone(), HEAD, Face::Slant, INK);
            let have = pr.value(a.metric);
            let next = a.tiers.get(tier as usize).copied();
            let goal = next.or(a.tiers.last().copied()).unwrap_or(1.0);
            mid(p, fairwhirl_content::awards::fill(&a.text, &amount(a.metric, goal, u)), BODY, Face::Regular, INK_SOFT);
            if a.tiers.len() > 1 {
                mid(p, format!("Tier {tier} of {}", a.tiers.len()), SMALL + 1.0, Face::Bold, CORAL);
            }
            if a.metric.needs_putting() {
                mid(p, "Needs putting. Optional extra.".into(), SMALL, Face::Semi, MUTED);
            }
            if next.is_some() && !a.metric.lower_is_better() {
                p.spawn(Node { width: percent(100), flex_shrink: 0.0, ..row(10.0) }).with_children(|p| {
                    bar(p, (have / goal.max(1e-6)) as f32, 0.0, TEAL, fade(INK, 0.10), 11.0);
                });
                mid(p, format!("{} of {}", amount(a.metric, have, u), amount(a.metric, goal, u)), SMALL + 1.0, Face::Semi, MUTED);
            } else if next.is_none() {
                mid(p, "Complete".into(), BODY, Face::Heavy, 0x0B7C72);
            }
        };
        p.spawn((place, paper(), Solid)).with_children(|p| {
            let s = match (t.tall, t.small) {
                (true, _) => 104.0,
                (_, true) => 110.0,
                _ => 190.0,
            };
            image(p, c.g.medals.get(&(metric_icon(a.metric), metal(a, tier))).cloned().unwrap_or_default(), s, s);
            if t.tall {
                let n = Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), align_items: AlignItems::Center, ..col(4.0) };
                p.spawn(n).with_children(words);
            } else {
                words(p);
            }
        });
    });
}

/// A count or a distance, in the player's units.
pub(super) fn amount(m: Metric, v: f64, u: Units) -> String {
    match m {
        Metric::LongestDrive | Metric::LongestHoleOut => format!("{:.0} {}", u.distance(v), u.short()),
        Metric::LongestPutt => u.putt(v),
        Metric::ClosestPin => u.putt(v / 100.0),
        Metric::TotalDistance => {
            if u == Units::Yards {
                format!("{:.0} miles", v / 1609.344)
            } else {
                format!("{:.0} km", v / 1000.0)
            }
        }
        _ => format!("{v:.0}"),
    }
}

type Tile = (Icon, String, String);

/// The best rounds and nines on every course.
fn rounds_played(c: &Ctx, m: &Marks, rule: &String) -> Vec<Tile> {
    let none = || "\u{2013}".to_string();
    let mut cells = Vec::new();
    // With one course nobody has to be told which.
    let many = c.book.known().filter(|k| m.courses.contains_key(&k.id)).count() > 1;
    for course in c.book.known() {
        let Some(x) = m.courses.get(&course.id) else { continue };
        let par: u32 = course.holes.iter().map(|h| h.par).sum();
        let s = |v: Option<&u32>| v.map_or(none(), |v| v.to_string());
        let whole = x.round.get(rule).map_or(none(), |v| format!("{v} ({})", par_text(*v as i32 - par as i32)));
        let name = |s: &str, what| {
            let of = if many { format!("{}, {}", course.name, s.to_lowercase()) } else { s.to_string() };
            x.helped(what, 0, rule).map_or(of.clone(), |h| format!("{of}, {}", h.label()))
        };
        cells.push((Icon::Trophy, name("Course record", What::Course), whole));
        cells.push((Icon::Trophy, name("Front nine", What::Front), s(x.front.get(rule))));
        cells.push((Icon::Trophy, name("Back nine", What::Back), s(x.back.get(rule))));
    }
    cells
}

fn tiles(p: &mut Kids, t: &Theme, cells: Vec<Tile>) {
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(12), flex_shrink: 0.0, ..row(12.0) }).with_children(|p| {
        for (i, name, v) in cells {
            // Upright two in a line, without the picture.
            if t.tall {
                let n = Node { flex_grow: 1.0, flex_basis: percent(40), padding: UiRect::axes(px(14), px(11)), ..col(1.0) };
                p.spawn((Node { border_radius: round(18.0), flex_shrink: 0.0, ..n }, BackgroundColor(hue(WHITE)))).with_children(
                    |p| {
                        text(p, t, v, 25.0, Face::Slant, hue(INK));
                        text(p, t, name, SMALL, Face::Semi, hue(MUTED));
                    },
                );
                continue;
            }
            p.spawn(card(Node { flex_grow: 1.0, flex_basis: px(280), min_width: px(280), ..row(16.0) })).with_children(|p| {
                p.spawn((
                    Node {
                        width: px(54),
                        height: px(54),
                        justify_content: JustifyContent::Center,
                        border_radius: round(17.0),
                        ..row(0.0)
                    },
                    slope(0xFFD75E, 0xFFB51F),
                ))
                .with_children(|p| {
                    icon(p, t, i, 31.0, hue(INK));
                });
                p.spawn(col(0.0)).with_children(|p| {
                    text(p, t, v, 27.0, Face::Slant, hue(INK));
                    text(p, t, name, SMALL + 1.0, Face::Semi, hue(MUTED));
                });
            });
        }
    });
}

/// The marks on every hole.
fn holes_played(p: &mut Kids, c: &Ctx, m: &Marks, rule: &String) {
    let (t, u) = (c.t, c.me.settings.units);
    let none = || "\u{2013}".to_string();
    for course in c.book.known() {
        let Some(x) = m.courses.get(&course.id) else { continue };
        section(p, t, &format!("{}, hole by hole", course.name));
        let drives = x.holes.values().any(|h| h.drive.is_some());
        for (i, h) in course.holes.iter().enumerate() {
            let Some(b) = x.holes.get(&(i as u32)) else { continue };
            let all = [
                (b.score.get(rule).map(|v| *v as f64), What::HoleScore, "best score"),
                (b.drive, What::HoleDrive, "longest drive"),
                (b.pin, What::HolePin, "closest"),
            ];
            hole_line(p, t, i, h.par, |p| {
                for (v, what, name) in all.into_iter().filter(|x| drives || x.1 != What::HoleDrive) {
                    let help = x.helped(what, i as u32, rule).filter(|_| what == What::HoleScore);
                    let name = help.map_or(name.to_string(), |h| format!("best, {}", h.label()));
                    let side = if t.tall { AlignItems::Center } else { AlignItems::End };
                    p.spawn(Node { width: cell_width(t, 130.0 * t.text), align_items: side, ..col(0.0) }).with_children(|p| {
                        text(p, t, v.map_or(none(), |v| what.value(v, u, false)), LEAD, Face::Slant, hue(INK));
                        text(p, t, name, SMALL, Face::Semi, hue(MUTED));
                    });
                }
            });
        }
    }
}

fn records(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let pr = &c.me.progress;
    let u = c.me.settings.units;
    // The book of the way they play now, unless only the other one has anything.
    let empty = |m: &Marks| *m == Marks::default();
    let real = c.me.settings.sensor != crate::app::SensorKind::Off;
    let sensor = if empty(pr.bests.book(real)) { !real } else { real };
    let m = pr.bests.book(sensor);
    let rule = rule_key(c.me.settings.rule_with(sensor));
    // The putting rule of now, or one there is something for.
    let within = |m: &Marks| {
        let all = || m.courses.values().flat_map(|c| c.holes.values()).flat_map(|h| h.score.keys());
        if all().any(|k| *k == rule) { rule.clone() } else { all().next().unwrap_or(&rule).clone() }
    };
    let (rule, old) = (within(m), pr.bests.before.as_ref().filter(|_| !sensor).map(|b| (b, within(b))));
    sheet(p, t, "records", 1000.0, |p| {
        let what = if sensor { "With a launch monitor" } else { "On screen" };
        section(p, t, &format!("{what}  \u{b7}  {}", rule_name(&rule)));
        let none = || "\u{2013}".to_string();
        let far = |v: Option<f64>| v.map_or(none(), |v| format!("{:.0} {}", u.distance(v), u.short()));
        let count = |r: Option<&Run>| r.filter(|r| r.best > 0).map_or(none(), |r| r.best.to_string());
        let mut cells = vec![
            (Icon::Ruler, "Longest drive".to_string(), far(m.drive)),
            (Icon::Bolt, "Fastest ball".into(), m.ball_speed.map_or(none(), |v| u.speed(v))),
            (Icon::Flag, "Closest to the pin".into(), m.pin.map_or(none(), |v| What::Pin.value(v, u, false))),
            (Icon::Target, "Longest hole-out".into(), far(m.hole_out)),
            (Icon::Check, "Pars or better in a row".into(), count(m.pars.get(&rule))),
            (Icon::Star, "Birdies in a round".into(), count(m.birdies.get(&rule))),
        ];
        cells.extend(rounds_played(c, m, &rule));
        tiles(p, t, cells);
        holes_played(p, c, m, &rule);
        if !m.carry.is_empty() || m.any_carry.is_some() {
            section(p, t, "Longest carry with each club");
            p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(8), flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
                if let Some(v) = m.any_carry {
                    chip(p, t, None, &format!("Any club  {}", far(Some(v))), hue(WHITE), hue(INK));
                }
                for (club, v) in &m.carry {
                    chip(p, t, None, &format!("{}  {}", club.name(), far(Some(*v))), hue(WHITE), hue(INK));
                }
            });
        }
        if let Some((b, rule)) = old {
            section(p, t, &format!("Before spin in the air  \u{b7}  {}", rule_name(&rule)));
            let near = b.pin.map_or(none(), |v| What::Pin.value(v, u, false));
            let mut cells = vec![
                (Icon::Flag, "Closest to the pin".to_string(), near),
                (Icon::Check, "Pars or better in a row".into(), count(b.pars.get(&rule))),
                (Icon::Star, "Birdies in a round".into(), count(b.birdies.get(&rule))),
            ];
            cells.extend(rounds_played(c, b, &rule));
            tiles(p, t, cells);
            holes_played(p, c, b, &rule);
        }
        section(p, t, "Rounds");
        if c.me.history.is_empty() {
            text(p, t, "Finish a round and it appears here.", BODY, Face::Regular, hue(MUTED));
        }
        let day = today();
        for Past { day: d, course, golfer, card: holes, help, .. } in c.me.history.iter().take(20) {
            p.spawn((
                Node { padding: UiRect::axes(px(12), px(8)), border_radius: round(14.0), flex_shrink: 0.0, ..row(14.0) },
                BackgroundColor(hue(WHITE)),
            ))
            .with_children(|p| {
                face(p, c, golfer, 42.0);
                p.spawn(Node { flex_grow: 1.0, ..col(0.0) }).with_children(|p| {
                    let name = c.book.called(course);
                    text(
                        p,
                        t,
                        format!("{name}, {} hole{}", holes.holes.len(), if holes.holes.len() == 1 { "" } else { "s" }),
                        BODY,
                        Face::Bold,
                        hue(INK),
                    );
                    let when = match day - d {
                        0 => "Today".to_string(),
                        1 => "Yesterday".into(),
                        n => format!("{n} days ago"),
                    };
                    let help = help.map_or(String::new(), |h| format!("  \u{b7}  {}", h.label()));
                    text(p, t, format!("{when}  \u{b7}  {}{help}", holes.putting_label()), SMALL, Face::Semi, hue(MUTED));
                });
                text(p, t, holes.total().to_string(), LEAD, Face::Bold, hue(INK));
                p.spawn(Node { width: px(52), justify_content: JustifyContent::End, ..row(0.0) }).with_children(|p| {
                    text(p, t, par_text(holes.to_par()), LEAD, Face::Slant, hue(if holes.to_par() < 0 { CORAL } else { INK }));
                });
            });
        }
    });
}

/// The numbers there is something of, for the lines of the clubs.
pub fn trends(pr: &Progress) -> Vec<Value> {
    let all = || pr.trends.values().flatten().chain(&pr.loose);
    let there = |v: &Value| *v == Value::Carry || *v != Value::Marked && all().any(|s| s.all.get(*v).is_some());
    Value::ALL.iter().copied().filter(there).collect()
}

fn clubs(p: &mut Kids, c: &Ctx) {
    let t = c.t;
    let pr = &c.me.progress;
    let u = c.me.settings.units;
    sheet(p, t, "clubs", 1000.0, |p| {
        if pr.trends.values().all(|v| v.is_empty()) && pr.loose.is_empty() {
            text(p, t, "Hit some shots and every club gets its own line here.", BODY, Face::Regular, hue(MUTED));
        }
        let offered = trends(pr);
        let value = if offered.contains(&c.desk.trend) { c.desk.trend } else { Value::Carry };
        if offered.len() > 1 {
            let note = "Of your real shots, the last ones at the right.";
            stepper(p, t, "Show", note, numbers::name(value).0, Tap::Trend(-1), Tap::Trend(1));
        }
        let of = |v: &[ClubShot]| -> Vec<(f64, bool, bool)> {
            v.iter().filter_map(|s| s.get(value).map(|(x, guess)| (x, guess, s.good))).collect()
        };
        let every = pr.trends.values().flatten().chain(&pr.loose).filter_map(|s| s.get(value));
        let most = every.map(|x| x.0.abs()).fold(if value == Value::Carry { 50.0 } else { 0.01 }, f64::max);
        let sure = Club::ALL.into_iter().filter(|c| *c != Club::Putter).filter_map(|c| Some((c.name(), pr.trends.get(&c)?)));
        // Measured shots whose club nobody confirmed.
        for (name, v) in sure.chain([("Any club", &pr.loose)]).filter(|x| !x.1.is_empty()) {
            let seen = of(v);
            // Upright the numbers go below.
            let lines = Node { flex_wrap: if t.tall { FlexWrap::Wrap } else { FlexWrap::NoWrap }, row_gap: px(6), ..row(16.0) };
            p.spawn(card(Node { padding: UiRect::axes(px(16), px(10)), ..lines })).with_children(|p| {
                p.spawn(Node { width: px(150.0 * t.text), ..col(0.0) }).with_children(|p| {
                    text(p, t, name, BODY, Face::Heavy, hue(INK));
                    let n = seen.len();
                    let of = if n < v.len() { format!("{n} of {}", v.len()) } else { n.to_string() };
                    text(p, t, format!("{of} shot{}", if v.len() == 1 { "" } else { "s" }), SMALL, Face::Semi, hue(MUTED));
                });
                // Last shots as bars, oldest first. To the left or down below the middle.
                p.spawn(Node {
                    flex_grow: 1.0,
                    flex_basis: if t.tall { percent(45) } else { auto() },
                    height: px(46),
                    align_items: AlignItems::End,
                    ..row(3.0)
                })
                .with_children(|p| {
                    for (x, _, good) in &seen[seen.len().saturating_sub(24)..] {
                        let h = ((x.abs() / most) as f32).clamp(0.05, 1.0) * 100.0;
                        let ink = if *good { hue(TEAL) } else { hue(0xC2CAD8) };
                        if value.sided() {
                            let place = Node { flex_grow: 1.0, max_width: px(14), height: percent(100), ..default() };
                            let (top, bottom) = if *x < 0.0 { (percent(50), auto()) } else { (auto(), percent(50)) };
                            let bar = Node { top, bottom, width: percent(100), height: percent(h * 0.5), ..default() };
                            p.spawn(place).with_children(|p| _ = p.spawn((pinned(bar), BackgroundColor(ink))));
                            continue;
                        }
                        p.spawn((
                            Node {
                                flex_grow: 1.0,
                                max_width: px(14),
                                height: percent(h),
                                border_radius: BorderRadius::top(px(4)),
                                ..default()
                            },
                            BackgroundColor(ink),
                        ));
                    }
                });
                let cell = |p: &mut Kids, a: String, b: &str| {
                    let n = if t.tall {
                        Node { width: percent(28), align_items: AlignItems::Center, ..col(0.0) }
                    } else {
                        Node { width: px(92.0 * t.text), align_items: AlignItems::End, ..col(0.0) }
                    };
                    p.spawn(n).with_children(|p| {
                        text(p, t, a, LEAD, Face::Slant, hue(INK));
                        text(p, t, b, SMALL, Face::Semi, hue(MUTED));
                    });
                };
                let mean = |f: &dyn Fn(f64) -> f64| seen.iter().map(|x| f(x.0)).sum::<f64>() / seen.len() as f64;
                let good = v.iter().filter(|s| s.good).count() as f32 / v.len() as f32;
                if value == Value::Carry {
                    let off = v.iter().map(|s| s.offline.abs()).sum::<f32>() / v.len() as f32;
                    cell(p, numbers::whole(value, mean(&|x| x), u), "carry");
                    cell(p, format!("{:.0} {}", u.distance(off as f64), u.short()), "off line");
                    cell(p, format!("{:.0}%", good * 100.0), "good");
                } else if seen.is_empty() {
                    cell(p, numbers::MISSING.into(), "not measured");
                } else {
                    let about = if seen.iter().any(|x| x.1) { numbers::ABOUT } else { "" };
                    let middle = mean(&|x| x);
                    let most = seen.iter().map(|x| x.0).fold(f64::MIN, f64::max);
                    let least = seen.iter().map(|x| x.0).fold(f64::MAX, f64::min);
                    let short = |x: f64| numbers::bare(value, x, u);
                    cell(p, format!("{about}{}", short(middle)), "usual");
                    cell(p, short(least), "from");
                    cell(p, short(most), "to");
                }
            });
        }
    });
}
