// SPDX-License-Identifier: Apache-2.0
//! Players' names: any language, tidy, and never two alike.

use alloc::{
    format,
    string::{String, ToString},
};
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

/// Longest name, in characters as a reader counts them.
pub const LONGEST: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bad {
    Empty,
    Taken,
}

impl Bad {
    pub fn text(self) -> &'static str {
        match self {
            Bad::Empty => "Type a name first.",
            Bad::Taken => "Somebody here has that name already.",
        }
    }
}

/// Letters that carry no picture of their own and could hide or reorder text.
fn unseen(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{feff}' | '\u{fff9}'..='\u{ffff}')
        || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}')
}

/// Cuts to length and drops what cannot be seen. Keeps a space at the end, for typing.
pub fn typed(s: &str) -> String {
    let s: String = s.nfc().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !unseen(*c)).collect();
    let mut out = String::new();
    for g in s.trim_start().graphemes(true) {
        // Letters piled high with marks would run out of their line.
        out.extend(g.chars().take(8));
    }
    while out.contains("  ") {
        out = out.replace("  ", " ");
    }
    out.graphemes(true).take(LONGEST).collect()
}

/// Takes the last character away, as a reader sees it.
pub fn erase(s: &mut String) {
    if let Some((i, _)) = s.grapheme_indices(true).next_back() {
        s.truncate(i);
    }
}

/// The name as it is kept.
pub fn clean(s: &str) -> String {
    typed(s).trim().to_string()
}

fn key(s: &str) -> String {
    clean(s).nfkc().flat_map(char::to_lowercase).nfkc().collect()
}

/// Alike whatever the case, or however the letters were typed.
pub fn same(a: &str, b: &str) -> bool {
    key(a) == key(b)
}

pub fn check<'a>(s: &str, mut others: impl Iterator<Item = &'a str>) -> Result<String, Bad> {
    let s = clean(s);
    if !s.chars().any(|c| !c.is_whitespace() && c != '\u{200d}' && c != '\u{200c}') {
        return Err(Bad::Empty);
    }
    if others.any(|o| same(&s, o)) { Err(Bad::Taken) } else { Ok(s) }
}

/// The same name, with a number if it is taken.
pub fn free<'a>(s: &str, others: impl Iterator<Item = &'a str> + Clone) -> String {
    let base = Some(clean(s)).filter(|s| !s.is_empty()).unwrap_or("Player".into());
    if check(&base, others.clone()).is_ok() {
        return base;
    }
    (2..)
        .map(|n| {
            let end = format!(" {n}");
            let short: String = base.graphemes(true).take(LONGEST - end.len()).collect();
            format!("{}{end}", short.trim_end())
        })
        .find(|s| check(s, others.clone()).is_ok())
        .unwrap_or(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no() -> core::iter::Empty<&'static str> {
        core::iter::empty()
    }

    #[test]
    fn odd_names() {
        assert_eq!(check("  Sam  ", no()), Ok("Sam".into()));
        for s in ["", "   ", "\n\t", "\u{200b}\u{202e}", "\u{200d}"] {
            assert_eq!(check(s, no()), Err(Bad::Empty), "{s:?}");
        }
        assert_eq!(clean("a\u{0}b\nc   d"), "ab c d");
        for s in [
            "\u{5c0f}\u{6797}",
            "\u{0410}\u{043d}\u{043d}\u{0430}",
            "Zo\u{eb}",
            "\u{645}\u{631}\u{64a}\u{645}",
            "\u{1f3cc}\u{1f3fd}\u{200d}\u{2640}\u{fe0f}",
        ] {
            assert_eq!(check(s, no()), Ok(s.into()));
        }
        // One flag or one accented letter counts once.
        assert_eq!(clean(&"\u{1f1ee}\u{1f1ea}".repeat(30)).graphemes(true).count(), LONGEST);
        assert_eq!(clean(&"x".repeat(500)).len(), LONGEST);
        assert!(clean(&format!("a{}", "\u{301}".repeat(900))).chars().count() < 12);
    }

    #[test]
    fn no_two_alike() {
        let have = ["Eric", "Zo\u{eb}", "STRASSE"];
        for s in ["eric", " ERIC ", "Zoe\u{308}", "ZO\u{cb}", "\u{ff25}ric"] {
            assert_eq!(check(s, have.into_iter()), Err(Bad::Taken), "{s}");
        }
        assert!(check("Erica", have.into_iter()).is_ok());
        assert_eq!(free("eric", have.into_iter()), "eric 2");
        assert_eq!(free("eric", ["Eric", "ERIC 2"].into_iter()), "eric 3");
        assert_eq!(free("", have.into_iter()), "Player");
        let long = "x".repeat(20);
        assert_eq!(free(&long, [long.as_str()].into_iter()).len(), 20);
    }

    #[test]
    fn erasing_takes_whole_characters() {
        let mut s = "Jo\u{1f1ee}\u{1f1ea}".to_string();
        erase(&mut s);
        assert_eq!(s, "Jo");
        for _ in 0..5 {
            erase(&mut s);
        }
        assert_eq!(s, "");
    }
}
