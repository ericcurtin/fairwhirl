// SPDX-License-Identifier: Apache-2.0
use fairwhirl_core::progress::Achievement;

pub fn achievements() -> Vec<Achievement> {
    ron::from_str(include_str!("../data/achievements.ron")).unwrap_or_default()
}

/// The text of a tier with its number filled in. Distances follow the chosen units.
pub fn describe(a: &Achievement, tier: usize, units: fairwhirl_core::units::Units) -> String {
    use fairwhirl_core::progress::Metric::*;
    let v = a.tiers.get(tier.min(a.tiers.len().saturating_sub(1))).copied().unwrap_or(0.0);
    let n = match a.metric {
        LongestDrive | LongestHoleOut => format!("{:.0} {}", units.distance(v), units.short()),
        TotalDistance => format!("{:.0} km", v / 1000.0),
        LongestPutt => units.putt(v),
        ClosestPin => units.putt(v / 100.0),
        _ => format!("{v}"),
    };
    a.text.replace("{}", &n)
}
