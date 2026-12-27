// SPDX-License-Identifier: Apache-2.0
//! What the camera does for a move: a look at somebody else in the middle of it, and the moment that is worth seeing slowly.

use crate::play::Feeling;
use fairwhirl_content::golfers::SwingStyle;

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

/// The best moment of a joy, seconds into it.
fn best(style: SwingStyle, f: Feeling, n: u32) -> Option<f32> {
    match (style, f) {
        // Down on the knees, off the horse and after a run. Then the leap with the guitar, and the drop on one knee.
        (SwingStyle::SlapShot, Feeling::Record) => Some(3.30),
        (SwingStyle::SlapShot, Feeling::Thrilled) => Some([1.80, 0.32, 2.82][n as usize % 3]),
        (SwingStyle::Elegant, Feeling::Record) => Some(1.42),
        (SwingStyle::Elegant, Feeling::Thrilled) => Some([0.45, 0.90, 2.46][n as usize % 3]),
        (SwingStyle::Smooth, Feeling::Record) => Some(1.42),
        (SwingStyle::Smooth, Feeling::Thrilled) => Some(1.0),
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
    fn a_move_goes_on_where_the_camera_left_it() {
        let cut = away(SwingStyle::SlapShot, Feeling::Thrilled, 2).unwrap();
        assert_eq!(waits(cut, 1.0), 1.0);
        assert_eq!(waits(cut, cut.0 + 0.5), cut.0);
        assert!((waits(cut, cut.0 + cut.1 + 0.5) - cut.0 - 0.5).abs() < 1e-5);
    }
}
