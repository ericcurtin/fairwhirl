// SPDX-License-Identifier: Apache-2.0
//! What the camera does for a move: a look at somebody else in the middle of it, and the moment that is worth seeing slowly.

use super::score::{self, Score};
use crate::{
    app::Stage,
    play::{Feeling, Game, Live, Motion},
};
use bevy::math::DVec2;
use fairwhirl_content::golfers::SwingStyle;
use fairwhirl_core::{Club, Ground, Surface};

/// Seconds into a move at which the camera cuts to the people who are not used to this, and how long it stays there. The
/// move waits meanwhile, so nothing of it is lost. Without such people, or with something in the way, there is no cut.
pub fn away(style: SwingStyle, f: Feeling, n: u32) -> Option<(f32, f32)> {
    match (style, f) {
        // One eye has just opened.
        (SwingStyle::SlapShot, Feeling::Thrilled) if n % 3 == 2 => Some((4.16, 1.0)),
        _ => None,
    }
}

/// Seconds into the move itself, when the camera was away from it.
pub fn waits((at, long): (f32, f32), t: f32) -> f32 {
    if t < at { t } else { at.max(t - long) }
}

/// Seconds after the strike at which somebody has found their feet again and says what they think of the shot, and the
/// part of that the camera sees.
const SAYS: f32 = 2.1;
const SEEN: (f32, f32) = (0.18, 2.10);
/// The ball is seen again for at least so long before it lands.
const BACK: f32 = 1.2;

/// What somebody does while the ball flies, and how far into it they are. Every third long shot only, and never while
/// the player turns the ball in the air: that needs the ball in the picture.
pub fn flight(style: SwingStyle, g: &Game, turn: usize, hole: usize) -> Option<(&'static Score, f32)> {
    let l = g.live.as_ref().filter(|_| g.stage == Stage::Flight && matches!(g.motion, Motion::Through(..)))?;
    let u = l.sim.time as f32 - SAYS;
    let n = g.play(turn).strokes as usize + hole;
    let end = g.map.surface(l.end.x, l.end.z);
    let good = matches!(end, Surface::Tee | Surface::Fairway | Surface::FirstCut | Surface::Fringe | Surface::Green);
    let s = score::says(style, good).filter(|s| n % 3 == 1 && leaves_time(l) && (0.0..s.long).contains(&u))?;
    Some((s, u))
}

fn leaves_time(l: &Live) -> bool {
    let up = l.land_time as f32 - SAYS - SEEN.1 > BACK;
    up && !l.brief && l.club != Club::Putter && l.measured.is_none() && l.twist == DVec2::ZERO
}

/// Whether the camera looks back at them, so many seconds into it.
pub fn back(u: f32) -> bool {
    (SEEN.0..SEEN.1).contains(&u)
}

/// The best moment of a joy, seconds into it.
fn best(style: SwingStyle, f: Feeling, n: u32) -> Option<f32> {
    match (style, f) {
        // Down on the knees, off the horse and after a run. Then the leap with the guitar, and the drop on one knee.
        (SwingStyle::SlapShot, Feeling::Record) => Some(3.30),
        (SwingStyle::SlapShot, Feeling::Thrilled) => Some([1.80, 0.32, 2.82][n as usize % 3]),
        (SwingStyle::Elegant, Feeling::Record) => Some(1.42),
        (SwingStyle::Elegant, Feeling::Thrilled) => Some([0.45, 0.90, 2.46][n as usize % 3]),
        (SwingStyle::Smooth, Feeling::Record) => Some(1.42),
        (SwingStyle::Smooth, Feeling::Thrilled) => Some([1.0, 3.30][n as usize % 2]),
        _ => None,
    }
}

/// How fast time runs `t` seconds into a joy that is seen slowly: about half a second for a fifth of one.
pub fn pace(style: SwingStyle, f: Feeling, n: u32, t: f32) -> f32 {
    let Some(at) = best(style, f, n) else { return 1.0 };
    let k = 1.0 - ((t - at) / 0.13).abs().min(1.0);
    1.0 - 0.72 * (k * 2.5).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_moment_lasts_half_a_second() {
        for (style, f, n) in [(SwingStyle::SlapShot, Feeling::Record, 0), (SwingStyle::Smooth, Feeling::Thrilled, 1)] {
            let (mut t, mut slow) = (0.0, 0.0);
            while t < 5.0 {
                let k = pace(style, f, n, t);
                slow += if k < 1.0 { 1.0 / 240.0 } else { 0.0 };
                t += k / 240.0;
            }
            assert!((0.4..0.75).contains(&slow), "{slow:.2} s");
        }
        assert_eq!(pace(SwingStyle::Smooth, Feeling::Cross, 0, 1.0), 1.0);
    }

    #[test]
    fn nobody_misses_the_ball_for_a_look_back() {
        let course = &fairwhirl_content::courses()[0];
        let map = fairwhirl_content::HoleMap::new(&course.holes[0], fairwhirl_content::hole_seed(course, 0), 0);
        let tee = map.facts().tee;
        let to = map.first_look(0) - DVec2::new(tee.x, tee.z);
        let fly = |club: Club, power: f64| {
            let sim = fairwhirl_core::Sim::new(tee, club.usual(power), to.x.atan2(-to.y), Default::default(), None);
            let mut l = Live::new(sim, &map);
            l.club = club;
            l
        };
        let mut long = fly(Club::Driver, 1.0);
        assert!(leaves_time(&long), "a drive is up for {:.1} s", long.land_time);
        assert!(long.land_time as f32 - SAYS - SEEN.1 > BACK);
        assert!(!leaves_time(&fly(Club::Sand, 0.3)));
        long.twist = DVec2::X * 0.01;
        assert!(!leaves_time(&long), "the player turns the ball");
        for good in [true, false] {
            assert!(score::says(SwingStyle::SlapShot, good).expect("a move").long > SEEN.1);
        }
    }

    #[test]
    fn a_move_goes_on_where_the_camera_left_it() {
        let cut = away(SwingStyle::SlapShot, Feeling::Thrilled, 2).unwrap();
        assert_eq!(waits(cut, 1.0), 1.0);
        assert_eq!(waits(cut, cut.0 + 0.5), cut.0);
        assert!((waits(cut, cut.0 + cut.1 + 0.5) - cut.0 - 0.5).abs() < 1e-5);
    }
}
