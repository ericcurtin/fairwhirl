// SPDX-License-Identifier: Apache-2.0
//! How golfers of an own build stand at the ball. Everybody else stands as [`Stance::suit`] finds it.

use super::{moves::Stance, rig::Pose};
use bevy::prelude::*;
use fairwhirl_content::golfers::SwingStyle;
use fairwhirl_core::Club;

/// How wide the arms hang, what [`Stance::suit`] adds (lead arm, hang, lean, knees, level of the lead arm), then elbows, chest,
/// feet, hips, ball, what a slope changes, and how wide the arms are in the swing.
type Own = [f32; 17];

/// Woods, irons, wedges, putter.
#[rustfmt::skip]
const FLOW: [Own; 4] = [
    [0.894, -0.016, -0.958, -0.170, -0.378, 0.938, -0.440, 0.089, 0.051, -0.016, -2.351, 0.006, 0.020, 0.037, 1.479, 0.049, 0.000],
    [0.997, -0.003, -1.721, -1.209, 3.913, -0.971, 0.785, -0.952, -1.276, 0.028, -9.049, -0.006, -0.023, 0.000, -1.083, 0.100, 0.000],
    [0.688, 0.005, -1.015, -2.118, -0.702, 2.752, -0.150, -0.818, -4.138, 0.031, -6.869, -0.011, -0.003, 0.000, 0.060, -0.013, 0.068],
    [0.349, 0.025, 0.882, 0.938, 0.764, -1.561, -0.500, 0.008, -0.366, 0.013, -0.362, 0.017, 0.004, 0.000, 0.445, -0.100, 0.000],
];
#[rustfmt::skip]
const WHIRL: [Own; 4] = [
    [0.899, -0.003, -5.478, -3.290, -4.931, -4.170, 0.547, -0.291, 3.838, -0.002, -11.814, -0.011, -0.019, 0.000, 2.213, 0.100, 0.000],
    [0.841, 0.021, 0.196, 3.464, -10.899, 2.884, 0.232, 0.751, -1.833, 0.022, -0.875, -0.006, -0.005, 0.002, 5.194, 0.100, 0.000],
    [0.677, -0.003, -1.077, -0.615, -1.419, 7.022, -0.011, 0.309, -5.246, 0.061, -1.195, -0.007, -0.006, 0.000, -6.161, 0.100, 0.000],
    [0.670, 0.012, 0.321, 0.047, -0.190, 5.149, 0.164, -0.160, 3.927, -0.005, -0.512, 0.002, 0.004, 0.000, -1.031, 0.032, 0.076],
];
#[rustfmt::skip]
const FLOURISH: [Own; 4] = [
    [0.585, -0.008, -1.278, -1.832, -1.532, 1.023, -0.618, 0.028, 1.455, -0.001, 1.707, 0.003, 0.020, 0.496, 0.003, 0.100, 0.078],
    [0.571, 0.007, -1.044, -0.754, -3.175, 9.017, 0.256, -0.422, -6.061, 0.031, -7.625, 0.020, 0.007, 0.349, -3.114, -0.029, 0.048],
    [0.234, -0.010, -0.437, 2.482, -0.948, 14.201, 0.316, 0.013, 2.845, 0.013, -5.172, 0.004, 0.008, 0.000, 0.023, 0.029, 0.000],
    [0.109, 0.010, 0.220, -0.943, 0.551, 3.533, 0.100, 0.089, -1.502, 0.004, 0.970, 0.009, 0.003, 0.000, 0.680, -0.029, 0.093],
];

pub fn own(style: SwingStyle, club: Club) -> Option<Own> {
    let all = match style {
        SwingStyle::Flow => &FLOW,
        SwingStyle::Whirl => &WHIRL,
        SwingStyle::Flourish => &FLOURISH,
        _ => return None,
    };
    Some(
        all[match club {
            Club::Putter => 3,
            c if c.is_wedge() => 2,
            c if c.is_wood() => 0,
            _ => 1,
        }],
    )
}

pub fn address(st: &Stance, p: &mut Pose) {
    let Some(k) = own(st.style, st.club) else { return };
    // In the face of a bunker they only see to it that they stand.
    let calm = 1.0 - (st.steep().abs() / 0.08).min(1.0);
    let k = k.map(|k| k * calm);
    let level = 1.0 - ((st.ball.y.abs() - 0.03) / 0.08).clamp(0.0, 1.0);
    p.broad = k[0];
    p.hands[0].elbow.x += k[6] * (level + (1.0 - level) * k[13]);
    p.hands[1].elbow.x += k[7];
    p.chest.x += k[8] + k[14] * ((st.ball.y - 0.12) / 0.1).clamp(0.0, 1.0);
    p.feet[0].at.x += k[9];
    p.feet[1].at.x -= k[9];
    p.feet[0].yaw += k[10];
    p.hips.z += k[11];
    p.hips.y += (-st.ball.y).clamp(0.0, 0.1) * k[15];
    // A ball above the feet needs room for the arms.
    p.hips.z -= 0.2 * (st.ball.y - 0.05).clamp(0.0, 0.1) * calm;
    st.at_ball(p, st.ball.x + st.ahead() + k[12]);
}

/// In the swing the shoulders close round the club and the elbows go where they like.
pub fn moving(st: &Stance, p: &mut Pose) {
    if let Some(k) = own(st.style, st.club) {
        p.broad = k[16];
        for h in &mut p.hands {
            h.elbow = Vec3::ZERO;
        }
    }
}
