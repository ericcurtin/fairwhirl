// SPDX-License-Identifier: Apache-2.0
//! All numbers of one real shot: what the launch monitor sent, what follows from it, and how the ball flew.

use crate::Launch;
use alloc::{
    collections::BTreeMap,
    format,
    string::{String, ToString},
    vec::Vec,
};
use serde::{Deserialize, Serialize};

macro_rules! values {
    ($($(#[$about:meta])* $name:ident),+ $(,)?) => {
        /// One number of a shot. Its place in the list is how the book of shots knows it: new ones go to the end. In m/s, degrees, metres, seconds and rpm; to the right and upwards is positive.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Value { $($(#[$about])* $name),+ }

        impl Value {
            pub const ALL: &[Value] = &[$(Value::$name),+];
            /// The name in saved games.
            pub fn key(self) -> &'static str {
                match self { $(Value::$name => stringify!($name)),+ }
            }
        }
    };
}

values! {
    Carry,
    Total,
    Offline,
    BallSpeed,
    Launch,
    Direction,
    Spin,
    /// Positive curves right.
    Axis,
    BackSpin,
    SideSpin,
    Apex,
    /// Below level where the ball came down.
    Landing,
    /// The carry the monitor worked out itself.
    OwnCarry,
    /// 1 for a ball with marks that show its spin, 0 for a plain one.
    Marked,
    ClubSpeed,
    Smash,
    Attack,
    Path,
    Face,
    FaceToPath,
    Loft,
    Lie,
    SpinLoft,
    /// Speed of the head at the ball, where a monitor tells it apart from the club speed.
    ImpactSpeed,
    /// Speed of the head after the ball.
    AfterSpeed,
    /// How fast the face turns, degrees a second.
    Closure,
    /// Where on the face the ball was hit. Open Connect names neither unit nor side, the others send millimetres
    /// from the middle, to the toe and upwards.
    ImpactAcross,
    ImpactHigh,
    /// Lowest point of the swing, beyond the ball.
    LowPoint,
    /// Tilt of the swing plane from the ground, and where it points.
    Plane,
    PlaneSide,
    Backswing,
    Downswing,
    /// Backswing over downswing.
    Tempo,
    FollowThrough,
}

const COUNT: usize = Value::ALL.len();

impl Value {
    pub fn of(key: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|v| v.key() == key)
    }
    /// Falls on two sides of zero.
    pub fn sided(self) -> bool {
        use Value::*;
        matches!(
            self,
            Offline
                | Direction
                | Axis
                | SideSpin
                | Attack
                | Path
                | Face
                | FaceToPath
                | Lie
                | ImpactAcross
                | ImpactHigh
                | LowPoint
                | PlaneSide
        )
    }
}

impl Serialize for Value {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.key())
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let key = String::deserialize(d)?;
        Self::of(&key).ok_or_else(|| serde::de::Error::custom(format!("no value {key}")))
    }
}

/// What is known about a shot. What is not known is missing, never zero.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Kept", into = "Kept")]
pub struct Measured {
    /// Zero where `there` has no bit.
    values: [f32; COUNT],
    there: u64,
    /// One bit for each value that was worked out from a guess and not measured.
    guessed: u64,
}

/// As it is saved: by name, a guess with `~` before it.
type Kept = BTreeMap<String, f32>;

impl Default for Measured {
    fn default() -> Self {
        Self { values: [0.0; COUNT], there: 0, guessed: 0 }
    }
}

impl From<Kept> for Measured {
    fn from(k: Kept) -> Self {
        let mut m = Self::default();
        for (key, v) in k {
            let name = key.trim_start_matches('~');
            // Written by a newer version.
            let Some(value) = Value::of(name) else { continue };
            m.put(value, Some(v as f64), name.len() < key.len());
        }
        m
    }
}

impl From<Measured> for Kept {
    fn from(m: Measured) -> Self {
        let all = Value::ALL.iter().filter_map(|v| Some((*v, m.seen(*v)?)));
        all.map(|(v, x)| (format!("{}{}", if m.is_guess(v) { "~" } else { "" }, v.key()), x)).collect()
    }
}

impl Measured {
    pub fn is_empty(&self) -> bool {
        self.there == 0
    }
    fn seen(&self, v: Value) -> Option<f32> {
        (self.there >> v as u32 & 1 == 1).then_some(self.values[v as usize])
    }
    fn is_guess(&self, v: Value) -> bool {
        self.guessed >> v as u32 & 1 == 1
    }
    fn put(&mut self, v: Value, x: Option<f64>, guess: bool) {
        let x = x.map(|x| x as f32).filter(|x| x.is_finite());
        let bit = 1 << v as u32;
        self.values[v as usize] = x.unwrap_or(0.0);
        self.there = if x.is_some() { self.there | bit } else { self.there & !bit };
        self.guessed = if guess && x.is_some() { self.guessed | bit } else { self.guessed & !bit };
    }
    pub fn set(&mut self, v: Value, x: impl Into<Option<f64>>) {
        self.put(v, x.into(), false);
    }
    /// A number nobody measured.
    pub fn guess(&mut self, v: Value, x: impl Into<Option<f64>>) {
        self.put(v, x.into(), true);
    }

    /// The value, and whether it rests on a guess.
    pub fn get(&self, v: Value) -> Option<(f64, bool)> {
        let there = |v: Value| self.seen(v).map(|x| (x as f64, self.is_guess(v)));
        let both = |a, b, f: &dyn Fn(f64, f64) -> f64| {
            let ((a, i), (b, j)) = (there(a)?, there(b)?);
            Some((f(a, b), i || j))
        };
        there(v).or_else(|| match v {
            Value::Smash => both(Value::BallSpeed, Value::ClubSpeed, &|b, c| b / c.max(1.0)),
            Value::FaceToPath => both(Value::Face, Value::Path, &|f, p| f - p),
            Value::BackSpin => {
                both(Value::Spin, Value::Axis, &|spin, axis| Launch { spin, axis, ..Launch::default() }.backspin())
            }
            Value::SideSpin => {
                both(Value::Spin, Value::Axis, &|spin, axis| Launch { spin, axis, ..Launch::default() }.sidespin())
            }
            Value::Tempo => both(Value::Backswing, Value::Downswing, &|b, d| b / d.max(0.01)),
            _ => None,
        })
    }

    /// Only when it was measured.
    pub fn sure(&self, v: Value) -> Option<f64> {
        self.get(v).filter(|x| !x.1).map(|x| x.0)
    }

    /// Without what stands beside it in the save anyway, and no finer than any monitor measures.
    pub fn slim(mut self) -> Self {
        self.set(Value::Carry, None);
        self.set(Value::Offline, None);
        self.rounded()
    }
    fn rounded(mut self) -> Self {
        for v in &mut self.values {
            *v = libm::roundf(*v * 100.0) / 100.0;
        }
        self
    }
}

/// For the book of shots, where a name for each number would take most of the room: which are there, which of them are
/// guesses, and then the numbers.
pub mod tight {
    use super::*;

    pub fn serialize<S: serde::Serializer>(m: &Measured, s: S) -> Result<S::Ok, S::Error> {
        let m = m.rounded();
        let values: Vec<f32> = Value::ALL.iter().filter_map(|v| m.seen(*v)).collect();
        (m.there, m.guessed, values).serialize(s)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Measured, D::Error> {
        let (there, guessed, values) = <(u64, u64, Vec<f32>)>::deserialize(d)?;
        if there.count_ones() as usize != values.len() {
            return Err(serde::de::Error::custom("numbers are missing"));
        }
        let mut m = Measured::default();
        // Those of a newer version have places this one does not know.
        for (i, x) in (0..64).filter(|i| there >> i & 1 == 1).zip(values) {
            if let Some(v) = Value::ALL.get(i) {
                m.put(*v, Some(x as f64), guessed >> i & 1 == 1);
            }
        }
        Ok(m)
    }
}

/// The numbers a player wants to see after a real shot, the most important first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Vec<String>", into = "Vec<String>")]
pub struct Shown(Vec<Value>);

impl Default for Shown {
    fn default() -> Self {
        use Value::*;
        Self([Carry, Total, Offline, BallSpeed, Launch, Spin, ClubSpeed, Attack, FaceToPath, Tempo].into())
    }
}

impl From<Vec<String>> for Shown {
    fn from(keys: Vec<String>) -> Self {
        let mut all = Vec::new();
        for v in keys.iter().filter_map(|k| Value::of(k)) {
            if !all.contains(&v) && all.len() < Self::MOST {
                all.push(v);
            }
        }
        if all.is_empty() { Self::default() } else { Self(all) }
    }
}

impl From<Shown> for Vec<String> {
    fn from(s: Shown) -> Self {
        s.0.iter().map(|v| v.key().to_string()).collect()
    }
}

impl core::ops::Deref for Shown {
    type Target = [Value];
    fn deref(&self) -> &[Value] {
        &self.0
    }
}

impl Shown {
    /// As many as an upright phone has room for.
    pub const MOST: usize = 12;

    /// Adds it at the end or takes it away. One always stays, and more than fit are not taken.
    pub fn turn(&mut self, v: Value) {
        match self.0.iter().position(|x| *x == v) {
            Some(i) if self.0.len() > 1 => _ = self.0.remove(i),
            None if self.0.len() < Self::MOST => self.0.push(v),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Value::*;

    #[test]
    fn missing_is_missing_and_a_guess_stays_one() {
        let mut m = Measured::default();
        assert!(m.is_empty() && Value::ALL.iter().all(|v| m.get(*v).is_none()));
        m.set(BallSpeed, 60.0);
        m.guess(ClubSpeed, 40.0);
        assert_eq!(m.get(Smash), Some((1.5, true)));
        assert_eq!((m.sure(Smash), m.sure(BallSpeed)), (None, Some(60.0)));
        m.set(ClubSpeed, 40.0);
        assert_eq!(m.sure(Smash), Some(1.5));
        m.set(ClubSpeed, None);
        assert_eq!(m.get(Smash), None);
        m.set(Attack, f64::NAN);
        assert_eq!(m.get(Attack), None);
    }

    #[test]
    fn what_follows_from_the_others() {
        let mut m = Measured::default();
        for (v, x) in [(Face, 1.5), (Path, -2.0), (Backswing, 0.75), (Downswing, 0.25), (Spin, 3000.0), (Axis, 30.0)] {
            m.set(v, x);
        }
        assert_eq!((m.sure(FaceToPath), m.sure(Tempo)), (Some(3.5), Some(3.0)));
        assert!((m.sure(BackSpin).unwrap() - 2598.0).abs() < 1.0 && (m.sure(SideSpin).unwrap() - 1500.0).abs() < 1.0);
        // What the monitor says itself counts first.
        m.set(SideSpin, 1400.0);
        assert_eq!(m.sure(SideSpin), Some(1400.0));
    }

    #[test]
    fn the_player_chooses() {
        let mut s = Shown::default();
        s.turn(Carry);
        s.turn(Lie);
        assert_eq!((s[0], *s.last().unwrap(), s.len()), (Total, Lie, 10));
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Shown>(&text).unwrap(), s);
        assert_eq!(serde_json::from_str::<Shown>(r#"["Humour","Lie","Lie"]"#).unwrap()[..], [Lie]);
        assert_eq!(serde_json::from_str::<Shown>("[]").unwrap(), Shown::default());
        Value::ALL.iter().for_each(|v| {
            while !s.contains(v) && s.len() < Shown::MOST {
                s.turn(*v)
            }
        });
        s.turn(PlaneSide);
        assert_eq!(s.len(), Shown::MOST);
        Value::ALL.iter().filter(|v| s.contains(v)).copied().collect::<Vec<_>>().into_iter().for_each(|v| s.turn(v));
        assert_eq!(s.len(), 1);
    }

    /// Books of shots that are already written count on it.
    #[test]
    fn every_number_keeps_its_place() {
        let all: Vec<_> = Value::ALL.iter().map(|v| v.key()).collect();
        let known = "Carry Total Offline BallSpeed Launch Direction Spin Axis BackSpin SideSpin Apex Landing OwnCarry Marked \
            ClubSpeed Smash Attack Path Face FaceToPath Loft Lie SpinLoft ImpactSpeed AfterSpeed Closure ImpactAcross \
            ImpactHigh LowPoint Plane PlaneSide Backswing Downswing Tempo FollowThrough";
        assert!(all.join(" ").starts_with(known) && all.len() <= 64);
    }

    #[test]
    fn saved_and_read_again() {
        let mut m = Measured::default();
        m.set(Attack, -3.5);
        m.guess(Spin, 2800.123);
        m.set(Carry, 200.0);
        let text = serde_json::to_string(&m.slim()).unwrap();
        assert_eq!(text, r#"{"Attack":-3.5,"~Spin":2800.12}"#);
        assert_eq!(serde_json::from_str::<Measured>(&text).unwrap(), m.slim());
        // A value of a later version does not cost the save.
        let later: Measured = serde_json::from_str(r#"{"Attack":-3.5,"Humour":7.0}"#).unwrap();
        assert_eq!((later.sure(Attack), later.get(Spin)), (Some(-3.5), None));
    }
}
