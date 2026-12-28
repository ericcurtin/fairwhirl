// SPDX-License-Identifier: Apache-2.0
//! Real putts against published measurements. A putt leaves the face with next to no spin, slides, and rolls when it
//! has lost about 2/7 of its speed.
//!
//! - Hurrion, MacKay, Sweeney, Collinson, "Speed changes everything", World Scientific Congress of Golf 2016: ten putts
//!   of 12 ft by a professional on a flat green, 11 on the stimpmeter. On average 6.16 mph, 26 rpm forward, 4.22 mph
//!   after 16 inches, pure rolling after 19 (15 to 23) inches.
//!   <https://www.quinticballroll.com/research-papers/Quintic-Speed-Changes-Everything.pdf>
//! - Hurrion, "Investigation into ten different putters", Quintic 2019: a robot at 6 mph, spin from 47 rpm back to 42
//!   forward, pure rolling after 20 to 36 inches. Same site.
//! - A. R. Penner, "The physics of putting", Canadian Journal of Physics 80 (2002): pure rolling after about a fifth of
//!   the way, after Cochran and Stobbs, and Daish.

use fairwhirl_core::{
    Air, Launch, Sim, Surface,
    ground::Flat,
    units::{FOOT, MPH},
};
use glam::DVec3;

const INCH: f64 = FOOT / 12.0;

fn putt(mph: f64, spin: f64, angle: f64, stimp: f64) -> Sim {
    let l = Launch { speed: mph * MPH, angle, spin, ..Default::default() };
    let mut s = Sim::measured(DVec3::ZERO, l, 0.0, Air::default(), None);
    s.turf.stimp = stimp;
    s
}

/// How far it came towards the hole: with a lot of backspin a slow ball comes back.
fn feet(mut s: Sim) -> f64 {
    s.finish(&Flat(Surface::Green));
    -s.ball.pos.z / FOOT
}

#[test]
fn a_professional_needs_this_speed_for_twelve_feet() {
    let mut s = putt(6.16, -26.0, 2.14, 11.0);
    let long = feet(s.clone());
    let (mut after_16, mut rolls) = (0.0, 0.0);
    while rolls == 0.0 {
        s.step(&Flat(Surface::Green), &mut |_| {});
        let (far, v) = (s.total() / INCH, s.ball.vel.length());
        if far < 16.0 {
            after_16 = v / MPH;
        }
        // The last bit of sliding goes at once.
        if (v - s.ball.spin.length() * 0.02135).abs() < 0.01 {
            rolls = far;
        }
    }
    println!("{long:.1} ft, {after_16:.2} mph after 16 inches, rolls after {rolls:.0} inches");
    // Hit for a hole at 12 ft, so to there or a little past it.
    assert!((12.0..15.0).contains(&long), "{long:.1} ft");
    assert!((after_16 - 4.22).abs() < 0.5, "{after_16:.2} mph");
    assert!((15.0..23.0).contains(&rolls), "{rolls:.0} inches");
    assert!((0.08..0.20).contains(&(rolls / 12.0 / long)), "a fifth of the way at most");
}

/// Whatever spin a monitor reports, none included: a little more of it changes the length only a little.
#[test]
fn no_spin_makes_a_putt_jump() {
    for mph in [2.0, 4.0, 6.2, 10.0] {
        let all: Vec<f64> = (-150..=300).map(|i| feet(putt(mph, i as f64 * 10.0, 2.0, 10.5))).collect();
        let most = all.windows(2).map(|w| (w[0] - w[1]).abs()).fold(0.0, f64::max);
        println!(
            "{mph} mph: {:.1} ft with 1500 rpm forward, {:.1} with none, {:.1} with 3000 back, step {most:.2}",
            all[0], all[150], all[450]
        );
        assert!(all.windows(2).all(|w| w[1] <= w[0] + 0.05), "more backspin never rolls further");
        // A jump would be a step that is unlike the one before it.
        let odd = all.windows(3).map(|w| ((w[2] - w[1]) - (w[1] - w[0])).abs()).fold(0.0, f64::max);
        println!("{mph} mph: steps differ by {odd:.3} ft at most");
        assert!(odd < 0.01 * all[0], "{mph} mph: a jump of {odd:.2} ft");
    }
}

/// Nor does the angle, as far as putters send a ball up: 0.5 to 3.6 degrees in the measurements above. A fast ball that
/// starts steeper hops first, like any other shot, and loses more.
#[test]
fn no_angle_makes_a_putt_jump() {
    for mph in [4.0, 6.2, 10.0, 14.0] {
        let all: Vec<f64> = (0..=36).map(|i| feet(putt(mph, 0.0, i as f64 * 0.1, 10.5))).collect();
        let most = all.windows(2).map(|w| (w[0] - w[1]).abs()).fold(0.0, f64::max);
        assert!(most < all[0] * 0.01, "{mph} mph: a jump of {most:.2} ft");
    }
}
