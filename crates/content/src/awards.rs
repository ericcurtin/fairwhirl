// SPDX-License-Identifier: Apache-2.0
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};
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
    fill(&a.text, &n)
}

/// Puts a number into a text written for many: "Take 1 swing", "Take 20 swings".
pub fn fill(text: &str, n: &str) -> String {
    let Some((before, after)) = text.split_once("{}").filter(|_| n == "1") else { return text.replace("{}", n) };
    let mut done = false;
    let words: Vec<String> = after
        .split(' ')
        .map(|w| {
            let stem = w.trim_end_matches(',');
            if done || !stem.ends_with('s') {
                return w.into();
            }
            done = true;
            let one = stem.strip_suffix("ches").map_or_else(|| stem[..stem.len() - 1].to_string(), |s| format!("{s}ch"));
            one + &w[stem.len()..]
        })
        .collect();
    format!("{before}1{}", words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::fill;

    #[test]
    fn one_of_a_thing() {
        assert_eq!(fill("Take {} swings", "1"), "Take 1 swing");
        assert_eq!(fill("Win {} matches", "1"), "Win 1 match");
        assert_eq!(fill("Make {} holes in one", "1"), "Make 1 hole in one");
        assert_eq!(fill("Finish a round {} under par", "1"), "Finish a round 1 under par");
        assert_eq!(fill("Take {} swings", "100"), "Take 100 swings");
    }
}
