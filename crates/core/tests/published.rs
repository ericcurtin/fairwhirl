// SPDX-License-Identifier: Apache-2.0
//! Ball flight against published launch monitor data, from driver to wedge, at
//! tour and at amateur speeds. All of it is from TrackMan:
//!
//! - Tour averages (ball speed, launch, spin, carry, height, land angle per club):
//!   <https://www.trackman.com/blog/golf/introducing-updated-tour-averages> and
//!   the 2014 tables at <https://blog.trackmangolf.com/trackman-average-tour-stats/>.
//! - The average male amateur's drive, as hit and as it could be, normalised to
//!   sea level, 75 F and 75% humidity:
//!   <https://blog.trackmangolf.com/performance-of-the-average-male-amateur/>.
//! - Optimizer values for a 94 mph driver, an 80 mph 6 iron and a 72 mph pitching
//!   wedge: the pages on ball speed, launch angle, spin rate, carry, height, land
//!   angle and total at <https://blog.trackmangolf.com/>.

use fairwhirl_core::{
    Air, Launch, Sim, Surface,
    flight::Turf,
    ground::Flat,
    units::{MPH, YARD},
};
use glam::{DVec2, DVec3};

struct Row(&'static str, [f64; 3], f64, Option<f64>, Option<f64>, Option<f64>);

/// Ball speed mph, launch degrees, spin rpm; carry, height, land angle, total. Yards.
const TABLE: &[Row] = &[
    Row("tour driver", [167.0, 10.9, 2686.0], 275.0, Some(32.0), Some(38.0), Some(287.0)),
    Row("tour 3 wood", [158.0, 9.2, 3655.0], 243.0, Some(30.0), Some(43.0), None),
    Row("tour 5 wood", [152.0, 9.4, 4350.0], 230.0, Some(31.0), Some(47.0), None),
    Row("tour 4 iron", [137.0, 11.0, 4836.0], 203.0, Some(28.0), Some(48.0), None),
    Row("tour 5 iron", [132.0, 12.1, 5361.0], 194.0, Some(31.0), Some(49.0), None),
    Row("tour 6 iron", [127.0, 14.1, 6231.0], 183.0, Some(30.0), Some(50.0), None),
    Row("tour 7 iron", [120.0, 16.3, 7097.0], 172.0, Some(32.0), Some(50.0), None),
    Row("tour 8 iron", [115.0, 18.1, 7998.0], 160.0, Some(31.0), Some(50.0), None),
    Row("tour 9 iron", [109.0, 20.4, 8647.0], 148.0, Some(30.0), Some(51.0), None),
    Row("tour wedge", [102.0, 24.2, 9304.0], 136.0, Some(29.0), Some(52.0), None),
    Row("women's tour driver", [140.0, 13.2, 2611.0], 218.0, Some(25.0), Some(37.0), Some(237.0)),
    Row("women's tour 5 iron", [111.0, 14.8, 5081.0], 161.0, Some(23.0), Some(45.0), None),
    Row("women's tour 7 iron", [104.0, 19.0, 6699.0], 141.0, Some(25.0), Some(47.0), None),
    Row("women's tour wedge", [86.0, 25.6, 8403.0], 107.0, Some(23.0), Some(48.0), None),
    Row("amateur driver", [132.6, 12.6, 3275.0], 204.0, None, Some(34.8), Some(226.0)),
    Row("amateur driver, fitted", [140.1, 14.7, 2300.0], 228.0, None, Some(34.1), Some(255.0)),
    Row("94 mph driver", [137.0, 13.6, 2772.0], 222.0, Some(27.3), Some(36.6), Some(244.0)),
    Row("80 mph 6 iron", [110.0, 16.9, 5956.0], 153.0, Some(25.3), Some(43.5), None),
    Row("72 mph wedge", [86.0, 26.7, 8408.0], 107.0, Some(23.0), Some(47.1), None),
];

fn warm() -> Air {
    Air::new(0.0, 24.0, 0.75, DVec2::ZERO)
}

fn hit(l: Launch, air: Air) -> Sim {
    let mut s = Sim::new(DVec3::ZERO, l, 0.0, air, None);
    s.finish(&Flat(Surface::Fairway));
    s
}

#[test]
fn flight_matches_published_data() {
    let mut bad = Vec::new();
    for Row(name, [mph, angle, spin], carry, height, land, _) in TABLE {
        let s = hit(Launch { speed: mph * MPH, angle: *angle, direction: 0.0, spin: *spin, axis: 0.0 }, warm());
        let (c, h, a) = (s.carry() / YARD, s.apex / YARD, s.descent);
        let line = format!("{name}: carry {c:.0} ({carry}), height {h:.0} ({height:?}), land {a:.1} ({land:?})");
        // Carry within 4%, height within 3 yd, land angle within 6 degrees.
        let near = |v: f64, x: &Option<f64>, by: f64| x.is_none_or(|x| (v - x).abs() <= by);
        if (c / carry - 1.0).abs() > 0.04 || !near(h, height, 3.0) || !near(a, land, 6.0) {
            bad.push(line);
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The tour totals come from tournament fairways, which are soft. The others assume normal turf.
#[test]
fn drives_run_as_published() {
    for Row(name, [mph, angle, spin], _, _, _, total) in TABLE {
        let Some(total) = total else { continue };
        let firm = if name.contains("tour") { 0.05 } else { 0.5 };
        let t = on(launch(*mph, *angle, *spin), Surface::Fairway, Turf { firm, ..Default::default() }).total() / YARD;
        assert!((t / total - 1.0).abs() < 0.03, "{name}: total {t:.0}, published {total}");
    }
}

fn launch(mph: f64, angle: f64, spin: f64) -> Launch {
    Launch { speed: mph * MPH, angle, direction: 0.0, spin, axis: 0.0 }
}

fn on(l: Launch, s: Surface, turf: Turf) -> Sim {
    let mut sim = Sim::new(DVec3::ZERO, l, 0.0, warm(), None);
    sim.turf = turf;
    sim.finish(&Flat(s));
    sim
}

/// Yards from where it landed to where it stopped, backwards when negative.
fn run(l: Launch, s: Surface, firm: f64) -> f64 {
    let x = on(l, s, Turf { firm, ..Default::default() });
    (x.total() - x.carry()) / YARD
}

#[test]
fn run_out_fits_club_spin_and_ground() {
    let green = |l| run(l, Surface::Green, 0.5);
    // A tour wedge stops where it lands, a 7 iron takes a few steps, a long iron runs.
    let (long, seven, wedge) =
        (green(launch(137.0, 11.0, 4836.0)), green(launch(120.0, 16.3, 7097.0)), green(launch(102.0, 24.2, 9304.0)));
    assert!((6.0..13.0).contains(&long) && (1.0..5.0).contains(&seven) && (-2.0..1.0).contains(&wedge), "{long} {seven} {wedge}");
    // A lob wedge with a lot of spin draws back, more on soft greens. Without spin it runs.
    let lob = |spin| launch(75.0, 32.0, spin);
    assert!(green(lob(10_500.0)) < -0.5 && run(lob(10_500.0), Surface::Green, 0.1) < green(lob(10_500.0)));
    assert!(green(lob(3_500.0)) > 4.0);
    // An amateur's 7 iron comes in lower and runs further than a tour player's.
    assert!(green(launch(104.0, 16.0, 5600.0)) > seven + 1.0);
    for Row(name, [mph, angle, spin], ..) in TABLE {
        let l = launch(*mph, *angle, *spin);
        let (soft, usual, hard) = (run(l, Surface::Fairway, 0.0), run(l, Surface::Fairway, 0.5), run(l, Surface::Fairway, 1.0));
        assert!(soft < usual && usual < hard && hard < 50.0, "{name}: {soft:.1} {usual:.1} {hard:.1}");
        assert!(run(l, Surface::Rough, 0.5) < usual, "{name}: the rough holds it");
    }
}

/// 10 degrees of spin axis move a 200 yard shot about 15 yards, 0.75% of the carry
/// for each degree: <https://blog.trackmangolf.com/spin-axis/>.
#[test]
fn curve_follows_the_spin_axis() {
    for (mph, angle, spin) in [(167.0, 10.9, 2686.0), (132.6, 12.6, 3275.0), (120.0, 16.3, 7097.0), (86.0, 26.7, 8408.0)] {
        for axis in [5.0, 10.0, 15.0] {
            let s = |axis| hit(Launch { axis, ..launch(mph, angle, spin) }, warm());
            let (right, left) = (s(axis), s(-axis));
            let landed = right.landed.unwrap();
            let share = landed.x / right.carry() / axis * 100.0;
            assert!((0.6..0.95).contains(&share), "{mph} mph, axis {axis}: {share:.2}% a degree");
            assert!((left.landed.unwrap().x + landed.x).abs() < 1e-6, "both ways alike");
        }
    }
}

#[test]
fn mishits_look_like_mishits() {
    let on = |l| on(l, Surface::Fairway, Turf::default());
    let yd = |s: &Sim| (s.carry() / YARD, s.apex / YARD, s.total() / YARD, s.ball.pos.x / YARD);
    let good = yd(&on(launch(115.0, 17.0, 6500.0)));
    // Topped: hops along the ground and never climbs.
    let top = yd(&on(launch(60.0, -4.0, 1500.0)));
    assert!(top.1 < 1.0 && (15.0..110.0).contains(&top.2), "top {top:?}");
    // Thin: low and running, nearly as fast.
    let thin = yd(&on(launch(108.0, 7.0, 3500.0)));
    assert!(
        thin.1 < 0.45 * good.1 && thin.0 < good.0 && thin.2 - thin.0 > 2.0 * (good.2 - good.0),
        "thin {thin:?}, good {good:?}"
    );
    // Fat: slow, short.
    let fat = yd(&on(launch(70.0, 20.0, 3500.0)));
    assert!((50.0..100.0).contains(&fat.0), "fat {fat:?}");
    // Shank: hard right at once.
    let shank = yd(&on(Launch { direction: 42.0, axis: 25.0, ..launch(75.0, 12.0, 3000.0) }));
    assert!(shank.3 > 45.0, "shank {shank:?}");
    // A snap hook dives, a big slice balloons right and falls short.
    let straight = yd(&on(launch(140.0, 13.0, 2800.0)));
    let hook = yd(&on(Launch { axis: -38.0, ..launch(140.0, 8.0, 3400.0) }));
    let slice = yd(&on(Launch { direction: 2.0, axis: 32.0, ..launch(140.0, 14.0, 4200.0) }));
    assert!(hook.3 < -35.0 && hook.1 < straight.1, "hook {hook:?}");
    assert!(slice.3 > 45.0 && slice.0 < straight.0 - 8.0, "slice {slice:?}, straight {straight:?}");
    // Too little spin and the drive falls out of the air. None at all still behaves.
    let low = yd(&on(launch(140.0, 11.0, 1100.0)));
    let none = yd(&on(launch(140.0, 11.0, 0.0)));
    assert!(low.0 < straight.0 - 12.0 && none.0 < low.0 && none.0 > 90.0, "low {low:?} none {none:?}");
}

#[test]
fn air_and_wind_matter_as_they_should() {
    let l = launch(167.0, 10.9, 2686.0);
    let carry = |air| hit(l, air).carry();
    let base = carry(warm());
    // A mile up, balls fly some 6% further.
    let mile = carry(Air::new(1609.0, 24.0, 0.75, DVec2::ZERO)) / base;
    assert!((1.035..1.085).contains(&mile), "a mile up: {mile:.3}");
    let (cold, hot) = (carry(Air::new(0.0, 4.0, 0.5, DVec2::ZERO)), carry(Air::new(0.0, 35.0, 0.5, DVec2::ZERO)));
    assert!(cold < base && hot > base && (4.0..16.0).contains(&((hot - cold) / YARD)), "{cold} {hot}");
    // Damp air is lighter, by very little.
    let (dry, damp) = (Air::new(0.0, 30.0, 0.0, DVec2::ZERO), Air::new(0.0, 30.0, 1.0, DVec2::ZERO));
    assert!(damp.density < dry.density && damp.density > dry.density * 0.975);
    assert!((Air::new(0.0, 15.0, 0.0, DVec2::ZERO).density - 1.225).abs() < 0.001, "the standard day");
    // Into the wind costs more than downwind gives.
    let blow = |v| carry(Air { wind: DVec2::new(0.0, v), ..warm() });
    let (into, down) = (base - blow(4.5), blow(-4.5) - base);
    assert!(into > down && down > 5.0 * YARD && into < 35.0 * YARD, "into {into:.1} m, down {down:.1} m");
}

#[test]
fn green_speed_is_what_it_says() {
    // The stimpmeter lets a ball go at 1.83 m/s.
    for stimp in [8.0, 10.5, 13.0] {
        let l = Launch { speed: 1.83, ..Default::default() };
        let mut s = Sim::new(DVec3::ZERO, l, 0.0, warm(), None);
        s.turf.stimp = stimp;
        s.finish(&Flat(Surface::Green));
        assert!((s.total() / 0.3048 - stimp).abs() < 0.6, "{stimp}: rolled {:.1} ft", s.total() / 0.3048);
    }
}

#[test]
fn the_same_shot_twice_is_the_same_shot() {
    let l = Launch { direction: 3.1, axis: -7.7, ..launch(131.3, 13.7, 3321.0) };
    let air = Air::new(300.0, 17.0, 0.6, DVec2::new(2.0, -3.0));
    let (a, b) = (hit(l, air), hit(l, air));
    assert_eq!((a.ball.pos, a.carry(), a.apex, a.time), (b.ball.pos, b.carry(), b.apex, b.time));
}
