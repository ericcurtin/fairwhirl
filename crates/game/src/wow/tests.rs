// SPDX-License-Identifier: Apache-2.0
//! The effects in a running round.

use super::*;
use crate::play::steps::tests::{app, numbers, real, stage, to_rest};
use fairwhirl_content::golfers::SwingStyle;
use fairwhirl_core::swing::Strike;

/// The first tee with the effects and nothing else that draws.
fn tee(sensor: bool, old: Option<f64>, wild: Wild) -> App {
    let mut a = app(sensor, old);
    a.add_plugins(AssetPlugin::default())
        .init_asset::<Mesh>()
        .init_asset::<Image>()
        .init_asset::<StandardMaterial>()
        .init_resource::<director::Director>()
        .insert_resource(Quality::new(Tier::High))
        .add_message::<Play>()
        .add_message::<GamepadRumbleRequest>()
        .init_resource::<Wow>()
        .add_systems(Startup, setup)
        .add_systems(Update, hear)
        .add_systems(PostUpdate, draw);
    a.world_mut().spawn((Eye, Transform::from_xyz(0.0, 2.0, 0.0), Projection::default()));
    a.world_mut().resource_mut::<Profile>().settings.wild = wild;
    a.world_mut().run_schedule(Startup);
    a.update();
    a
}

fn swing(a: &mut App, line: f64, tempo: f64) {
    a.world_mut().resource_mut::<Game>().commit(Strike { power: 0.9, line, tempo, ..default() }, None, SwingStyle::Smooth);
}

/// The sounds of the effects since the last call.
fn heard(a: &mut App) -> Vec<&'static str> {
    a.world_mut().resource_mut::<Messages<Play>>().drain().map(|p| p.0).filter(|p| p.starts_with("wow_")).collect()
}

fn wow(a: &App) -> &Wow {
    a.world().resource::<Wow>()
}

fn seen(a: &mut App) -> bool {
    let mut q = a.world_mut().query_filtered::<&Visibility, With<Sparkle>>();
    *q.single(a.world()).unwrap() == Visibility::Visible
}

/// What there was in a whole shot: how many frames with something to see, words, and sounds.
fn watch(a: &mut App) -> (u32, u32, Vec<&'static str>) {
    let (mut frames, mut words, mut sounds) = (0, 0, vec![]);
    for n in 0..4000 {
        a.update();
        frames += seen(a) as u32;
        words += wow(a).word.is_some() as u32;
        sounds.extend(heard(a));
        if n > 30 && matches!(stage(a), Stage::Aim | Stage::HoleOver) {
            break;
        }
    }
    (frames, words, sounds)
}

/// The sky, and all pigs in it.
fn biggest(a: &mut App) {
    let g = a.world().resource::<Game>();
    let ball = g.ball(0);
    let place = Place { ball, pin: ball, ahead: Vec3::Z, across: Vec3::X, view: Vec3::NEG_Z, tint: Vec3::ONE, seed: 5 };
    let v = Verdict { step: Step::Unbelievable, feat: Feat::HoledOut, bird: Some(Bird::HoleInOne) };
    let mut w = a.world_mut().resource_mut::<Wow>();
    w.shows.push(Show::new(show::result(&v, 0, &place)));
    w.gust = 5.0;
}

#[test]
fn a_perfect_drive_has_them_and_a_poor_one_has_none() {
    let mut a = tee(false, None, Wild::Full);
    swing(&mut a, 0.0, 0.0);
    let (frames, words, sounds) = watch(&mut a);
    assert!(frames > 120 && words > 40 && sounds.contains(&"wow_boom"), "{frames} {words} {sounds:?}");
    let mut a = tee(false, None, Wild::Full);
    swing(&mut a, 12.0, 0.9);
    let contact = (0..600).find_map(|_| {
        a.update();
        assert!(!seen(&mut a));
        a.world().resource::<Game>().live.as_ref().map(|l| l.contact)
    });
    assert!(contact.unwrap() < Contact::Good, "{contact:?}");
    assert_eq!(watch(&mut a), (0, 0, vec![]));
}

#[test]
fn off_means_off_and_some_says_nothing() {
    let mut a = tee(false, None, Wild::Off);
    swing(&mut a, 0.0, 0.0);
    assert_eq!(watch(&mut a), (0, 0, vec![]));
    let mut a = tee(false, None, Wild::Some);
    swing(&mut a, 0.0, 0.0);
    let (frames, words, _) = watch(&mut a);
    assert!(frames > 10 && frames < 200 && words == 0, "{frames} {words}");
}

/// The ball, the card and everything that is won.
#[test]
fn the_ball_knows_nothing_of_them() {
    let all = Wild::ALL.map(|wild| {
        let mut a = tee(false, None, wild);
        for _ in 0..2 {
            swing(&mut a, 3.2, 0.4);
            watch(&mut a);
        }
        let (g, me) = (a.world().resource::<Game>(), a.world().resource::<Profile>());
        format!("{:?} {:?} {:?}", g.plays[0].shots, g.plays[0].ball, me.progress)
    });
    assert!(all[0] == all[1] && all[1] == all[2]);
}

#[test]
fn a_real_shot_in_the_biggest_one_flies_at_once() {
    let frames = [false, true].map(|big| {
        let mut a = tee(true, None, Wild::Full);
        swing(&mut a, 0.0, 0.0);
        to_rest(&mut a);
        if big {
            biggest(&mut a);
        }
        (0..30).for_each(|_| a.update());
        assert!(!big || wow(&a).running() > 0 && seen(&mut a));
        real(&mut a, fairwhirl_sensors::Measurements { ball_speed: Some(41.0), ..default() });
        let mut frames = 0;
        while stage(&a) != Stage::Flight {
            a.update();
            frames += 1;
            assert!(frames < 40, "{:?}", stage(&a));
        }
        (0..20).for_each(|_| a.update());
        let old = |p: &Piece| matches!(p.act, Act::Heaven | Act::Parade(..));
        assert!(!wow(&a).shows.iter().flat_map(|s| &s.pieces).any(old), "the pigs are still there");
        frames
    });
    assert_eq!(frames[0], frames[1], "nobody waits for a pig");
}

#[test]
fn a_record_is_one_celebration() {
    let mut a = tee(true, Some(120.0), Wild::Full);
    real(&mut a, numbers(147.6, 12.0, 2600.0, 105.0));
    let (_, now) = to_rest(&mut a);
    assert_eq!(now.len(), 1);
    assert!(a.world().resource::<Game>().cheer.is_some_and(|s| s > Size::Short));
    heard(&mut a);
    for _ in 0..90 {
        a.update();
        assert!(wow(&a).word.is_none(), "two banners");
        assert_eq!(heard(&mut a), Vec::<&str>::new(), "two fanfares");
    }
}

#[test]
fn less_motion_shakes_nothing() {
    for calm in [false, true] {
        let mut a = tee(false, None, Wild::Full);
        a.world_mut().resource_mut::<Profile>().settings.calm = calm;
        swing(&mut a, 0.0, 0.0);
        let mut shook = false;
        for _ in 0..1500 {
            a.update();
            shook |= a.world().resource::<director::Director>().shakes();
            assert!(!calm || wow(&a).gust() == 0.0);
        }
        assert_eq!(shook, !calm);
    }
}
