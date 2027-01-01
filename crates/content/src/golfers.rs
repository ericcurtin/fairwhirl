// SPDX-License-Identifier: Apache-2.0
use alloc::{collections::BTreeMap, string::String, vec::Vec};
use fairwhirl_core::{Club, swing::Skill};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum SwingStyle {
    /// Compact and even.
    Smooth,
    /// Long, high and balanced.
    Elegant,
    /// A run-up and a slap.
    SlapShot,
    /// Low and short, under the wind.
    Punch,
    /// Turns like a dial and stops where it should.
    Clockwork,
    /// Swings so hard that it carries her right round.
    Whirl,
    /// Spins the club like a baton, before and after.
    Flourish,
    /// One slow circle that never stops.
    Flow,
    /// Straight up, straight down.
    Axe,
    /// Low and tight, then up through the ball.
    Prowl,
    /// Winds right up and lets go.
    Spring,
    /// Steps into the ball and holds the finish.
    Drive,
    /// Hardly any backswing at all.
    Still,
    /// Slow and grand, with a pause at the top.
    Aria,
}

/// Lines a golfer says, by moment. One is picked by chance.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Lines {
    pub hello: Vec<String>,
    pub tee: Vec<String>,
    pub pure: Vec<String>,
    pub bad: Vec<String>,
    pub water: Vec<String>,
    pub birdie: Vec<String>,
    pub bogey: Vec<String>,
    /// After a really bad one.
    pub angry: Vec<String>,
    pub sand: Vec<String>,
    /// Before a putt that matters.
    pub putt: Vec<String>,
    pub record: Vec<String>,
}

/// After a hole of a match: when they won it, and when they lost it.
#[derive(Clone, Debug, Deserialize)]
pub struct Words {
    pub up: Vec<String>,
    pub down: Vec<String>,
}

impl Lines {
    pub fn count(&self) -> usize {
        [
            &self.hello,
            &self.tee,
            &self.pure,
            &self.bad,
            &self.water,
            &self.birdie,
            &self.bogey,
            &self.angry,
            &self.sand,
            &self.putt,
            &self.record,
        ]
        .iter()
        .map(|l| l.len())
        .sum()
    }
}

/// Somebody in a golfer's story, who speaks up between holes.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Friend {
    pub name: String,
    pub role: String,
    /// Name of the model.
    pub model: String,
    pub says: Vec<String>,
}

/// Something to wear. The first one is worn until another is chosen.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outfit {
    pub name: String,
    /// Name of the model.
    pub model: String,
    /// sRGB, for the picker.
    pub colour: (u8, u8, u8),
}

/// Messages from people who watch along.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Chat {
    pub good: Vec<String>,
    pub bad: Vec<String>,
    /// A rude one, and the answer.
    pub rude: Vec<(String, String)>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Golfer {
    pub id: String,
    pub name: String,
    pub title: String,
    pub home: String,
    pub bio: String,
    pub story: String,
    pub model: String,
    pub putter: String,
    pub style: SwingStyle,
    pub favourite: Club,
    /// Metres tall in the game.
    pub height: f64,
    /// Accent colour, sRGB.
    pub colour: (u8, u8, u8),
    /// At level 1 and at level 20.
    pub start: Skill,
    pub peak: Skill,
    pub lines: Lines,
    /// Model of whoever carries the bag. Named among the friends unless it is Bruno.
    #[serde(default = "bruno")]
    pub caddie: String,
    #[serde(default)]
    pub friends: Vec<Friend>,
    /// What they say to the others in a match, by the id of the other one.
    #[serde(default)]
    pub rivals: BTreeMap<String, Words>,
    #[serde(default)]
    pub outfits: Vec<Outfit>,
    #[serde(default)]
    pub chat: Chat,
    /// What the Tour office fines, and how much.
    #[serde(default)]
    pub fines: Vec<(String, u32)>,
}

fn bruno() -> String {
    "bruno_v3".into()
}

pub const MAX_LEVEL: u32 = 20;

impl Golfer {
    /// The model to show for a chosen outfit.
    pub fn worn(&self, outfit: usize) -> &str {
        self.outfits
            .get(outfit)
            .or(self.outfits.first())
            .map_or(self.model.trim_start_matches("people/").trim_end_matches(".glb"), |o| &o.model)
    }

    pub fn caddie_name(&self) -> &str {
        self.friends.iter().find(|f| f.model == self.caddie).map_or("Bruno Testa", |f| &f.name)
    }

    pub fn skill(&self, level: u32) -> Skill {
        let t = (level.clamp(1, MAX_LEVEL) - 1) as f64 / (MAX_LEVEL - 1) as f64;
        let m = |a: f64, b: f64| a + (b - a) * t;
        let (a, b) = (&self.start, &self.peak);
        Skill {
            strength: m(a.strength, b.strength),
            control: m(a.control, b.control),
            spin: m(a.spin, b.spin),
            recovery: m(a.recovery, b.recovery),
            putting: m(a.putting, b.putting),
        }
    }
}

pub const GOLFERS: [&str; 6] = [
    include_str!("../data/golfers.ron"),
    include_str!("../data/golfers_b.ron"),
    include_str!("../data/golfers_c.ron"),
    include_str!("../data/golfers_d.ron"),
    include_str!("../data/golfers_e.ron"),
    include_str!("../data/golfers_f.ron"),
];

/// Everybody. The text is checked by tests, so this cannot fail in a release.
pub fn golfers() -> Vec<Golfer> {
    GOLFERS.iter().flat_map(|t| ron::from_str::<Vec<Golfer>>(t).unwrap_or_default()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;

    #[test]
    fn everybody_has_something_to_say() {
        let all: Vec<Golfer> = GOLFERS.iter().flat_map(|t| ron::from_str::<Vec<Golfer>>(t).unwrap()).collect();
        for g in &all {
            let own = g.lines.count() + g.chat.rude.len();
            assert!(own >= if g.id == "juno" { 13 } else { 25 }, "{} has {own} lines", g.id);
            assert!(g.friends.iter().all(|f| !f.says.is_empty()));
            assert_eq!(g.worn(99), g.worn(0));
        }
        for id in ["crappy", "saige"] {
            let g = all.iter().find(|g| g.id == id).unwrap();
            // Saves know them by these names and count the outfits, so none may go.
            assert!(g.outfits.len() >= 3, "{id} has lost an outfit");
            assert!(g.outfits.iter().all(|o| o.model.starts_with(id)));
            assert_eq!(g.model, format!("people/{}.glb", g.worn(0)));
        }
    }
}
