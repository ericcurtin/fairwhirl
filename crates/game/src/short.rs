// SPDX-License-Identifier: Apache-2.0
//! The texts of the shaders for the lowest quality. `cargo xtask shaders` uses this file, too.

/// Short functions for a file of the engine. Each takes the place of one there, which is only
/// called something else meanwhile.
struct Short {
    file: &'static str,
    names: &'static [[&'static str; 2]],
    text: &'static str,
}

const ENGINE: [Short; 5] = [
    Short {
        file: "bevy_pbr/render/pbr_functions.wesl",
        names: &[["fn apply_pbr_lighting(", "fn full_pbr_lighting("], ["fn apply_fog(", "fn full_fog("]],
        text: include_str!("shaders/low/pbr.wesl"),
    },
    Short {
        file: "bevy_pbr/render/shadows.wesl",
        names: &[["fn fetch_directional_shadow(", "fn full_directional_shadow("]],
        text: include_str!("shaders/low/shadow.wesl"),
    },
    Short {
        file: "bevy_pbr/render/pbr_fragment.wesl",
        names: &[["fn pbr_input_from_standard_material(", "fn full_input_from_standard_material("]],
        text: include_str!("shaders/low/input.wesl"),
    },
    Short {
        file: "bevy_ui_render/ui.wesl",
        names: &[["fn draw_uinode_background(", "fn full_uinode_background("]],
        text: include_str!("shaders/low/ui.wesl"),
    },
    Short {
        file: "bevy_core_pipeline/tonemapping.wesl",
        names: &[["fn tone_mapping(", "fn full_tone_mapping("]],
        text: include_str!("shaders/low/tone.wesl"),
    },
];

/// Shaders of our own that are others altogether: the file, usually, on the lowest quality.
const OWN: [[&str; 3]; 3] = [
    ["shaders/ground.wesl", include_str!("shaders/ground.wesl"), GROUND],
    ["shaders/ground_vertex.wesl", include_str!("shaders/ground_vertex.wesl"), GROUND],
    ["shaders/water.wesl", include_str!("shaders/water.wesl"), include_str!("shaders/low/water.wesl")],
];

const GROUND: &str = concat!(include_str!("shaders/low/ground.wesl"), include_str!("shaders/low/light.wesl"));

impl Short {
    /// The file for this quality, if it is another one than `now`.
    fn wanted(&self, now: &str, low: bool) -> Option<String> {
        match (low, now.strip_suffix(self.text)) {
            (true, None) => Some(self.names.iter().fold(now.to_string(), |t, [a, b]| t.replacen(a, b, 1)) + self.text),
            (false, Some(rest)) => Some(self.names.iter().fold(rest.to_string(), |t, [a, b]| t.replacen(b, a, 1))),
            _ => None,
        }
    }
}

/// The shader at this path for this quality, if it is another one than `now`.
pub fn wanted(path: &str, now: &str, low: bool) -> Option<String> {
    if let Some(s) = ENGINE.iter().find(|s| path.ends_with(s.file)) {
        return s.wanted(now, low);
    }
    let [_, usual, short] = OWN.iter().find(|o| path.starts_with("embedded://fairwhirl/") && path.ends_with(o[0]))?;
    let text = if low { short } else { usual };
    (*text != now).then(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaders_are_swapped_and_back() {
        for s in &ENGINE {
            let full: String = s.names.iter().map(|[a, _]| format!("{a}\n    in: X,\n) {{}}\n")).collect();
            let low = wanted(s.file, &full, true).unwrap();
            assert!(s.names.iter().all(|[a, b]| low.matches(a).count() == 1 && low.contains(b)) && low.ends_with(s.text));
            assert_eq!(wanted(s.file, &low, true), None);
            assert_eq!(wanted(s.file, &low, false).unwrap(), full);
            assert_eq!(wanted(s.file, &full, false), None);
        }
        for [file, usual, short] in OWN {
            let path = format!("embedded://fairwhirl/{file}");
            assert_eq!(wanted(&path, usual, true).as_deref(), Some(short));
            assert_eq!(wanted(&path, short, false).as_deref(), Some(usual));
            assert_eq!(wanted(&path, usual, false), None);
        }
    }
}
