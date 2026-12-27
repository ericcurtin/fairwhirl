// SPDX-License-Identifier: Apache-2.0
//! Course folders: what a creator draws and writes. This crate reads and checks them, guesses what
//! is left out and packs them for players. See docs/courses.md.

pub mod check;
pub mod contour;
pub mod files;
pub mod guess;
pub mod heights;
pub mod pack;
pub mod svg;

use files::{About, FORMAT, Game, Heights, Holes, What};
use glam::DVec2;
use heights::Land;
use serde::{Serialize, de::DeserializeOwned};
use std::{fs, path::Path};
use svg::{Drawing, Shape};

/// Everything in a course folder that has to do with play.
#[derive(Clone, Debug, Default)]
pub struct Folder {
    pub about: About,
    pub drawing: Drawing,
    pub heights: Heights,
    pub land: Land,
    pub holes: Holes,
    pub game: Game,
    pub plants: Vec<Plant>,
    pub buildings: Vec<Building>,
}

/// A line of `plants.csv`.
#[derive(Clone, Debug, PartialEq)]
pub struct Plant {
    pub kind: String,
    pub at: DVec2,
    /// Metres high. 0 takes the usual height.
    pub height: f64,
    pub turn: f64,
    /// Too low and thin for a ball to notice.
    pub low: bool,
}

/// A line of `buildings.csv`.
#[derive(Clone, Debug, PartialEq)]
pub struct Building {
    pub model: String,
    pub at: DVec2,
    /// Heading of its front, degrees.
    pub turn: f64,
    pub size: f64,
}

impl Drawing {
    /// The shape of this kind at a place, or none.
    pub fn at(&self, what: What, p: DVec2) -> Option<&Shape> {
        self.shapes.iter().find(|s| s.what == what && s.distance(p) < 0.0)
    }
}

fn text(dir: &Path, file: &str) -> Result<String, String> {
    fs::read_to_string(dir.join(file)).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("{file} is missing"),
        _ => format!("{file}: {e}"),
    })
}

fn table<T: DeserializeOwned>(dir: &Path, file: &str) -> Result<T, String> {
    toml::from_str(&text(dir, file)?).map_err(|e| format!("{file}: {}", e.to_string().trim_end()))
}

fn table_or<T: DeserializeOwned + Default>(dir: &Path, file: &str) -> Result<T, String> {
    if dir.join(file).exists() { table(dir, file) } else { Ok(T::default()) }
}

/// Rows of a list with a first line of names. Every row has a word and then numbers.
fn list(dir: &Path, file: &str, names: &[&str]) -> Result<Vec<(String, Vec<f64>)>, String> {
    if !dir.join(file).exists() {
        return Ok(vec![]);
    }
    let all = text(dir, file)?;
    let mut lines = all.lines().enumerate().filter(|l| !l.1.trim().is_empty() && !l.1.starts_with('#'));
    let head: Vec<&str> = lines.next().map(|l| l.1.split(',').map(str::trim).collect()).unwrap_or_default();
    if head != names {
        return Err(format!("{file}: the first line must be {}", names.join(",")));
    }
    lines
        .map(|(i, l)| {
            let mut parts = l.split(',').map(str::trim);
            let word = parts.next().unwrap_or("").to_string();
            let nums: Vec<f64> = parts
                .map(|v| v.parse().map_err(|_| format!("{file}, line {}: {v} is not a number", i + 1)))
                .collect::<Result<_, _>>()?;
            if nums.len() + 1 == names.len() {
                Ok((word, nums))
            } else {
                Err(format!("{file}, line {}: wants {} values", i + 1, names.len()))
            }
        })
        .collect()
}

const PLANTS: [&str; 6] = ["kind", "east", "north", "height", "turn", "low"];
const BUILDINGS: [&str; 5] = ["model", "east", "north", "turn", "size"];

impl Folder {
    /// Reads a folder. The first thing that cannot be read is told in plain words.
    pub fn read(dir: &Path) -> Result<Self, String> {
        let about: About = table(dir, "course.toml")?;
        if about.format > FORMAT {
            return Err("this course needs a newer version of the game".into());
        }
        let drawing = svg::read(&text(dir, "shapes.svg")?, about.size, &about.colours).map_err(|e| format!("shapes.svg: {e}"))?;
        let heights: Heights = table(dir, "heights/heights.toml")?;
        let land = Land::read(&dir.join("heights"), &heights, about.size)?;
        let plant =
            |(kind, v): (String, Vec<f64>)| Plant { kind, at: DVec2::new(v[0], v[1]), height: v[2], turn: v[3], low: v[4] > 0.0 };
        let building = |(model, v): (String, Vec<f64>)| Building { model, at: DVec2::new(v[0], v[1]), turn: v[2], size: v[3] };
        let mut holes: Holes = table_or(dir, "holes.toml")?;
        if holes.beside <= 0.0 {
            holes.beside = files::beside();
        }
        Ok(Self {
            about,
            drawing,
            heights,
            land,
            holes,
            game: table_or(dir, "game.toml")?,
            plants: list(dir, "plants.csv", &PLANTS)?.into_iter().map(plant).collect(),
            buildings: list(dir, "buildings.csv", &BUILDINGS)?.into_iter().map(building).collect(),
        })
    }

    /// Writes `holes.toml`, with what was guessed.
    pub fn write_holes(&self, dir: &Path) -> Result<(), String> {
        put(dir, "holes.toml", &self.holes)
    }

    /// Writes the whole folder, heights too.
    pub fn write(&mut self, dir: &Path) -> Result<(), String> {
        let to = dir.join("heights");
        self.heights.inner = self.land.inner.write(&to, "inner.raw")?;
        self.heights.outer = self.land.outer.as_ref().map(|g| g.write(&to, "outer.raw")).transpose()?;
        self.heights.fine = self
            .land
            .fine
            .iter()
            .enumerate()
            .map(|(i, g)| g.write(&to, &format!("fine/{i:03}.raw")))
            .collect::<Result<_, _>>()?;
        put(dir, "heights/heights.toml", &self.heights)?;
        put(dir, "course.toml", &self.about)?;
        put(dir, "game.toml", &self.game)?;
        self.write_holes(dir)?;
        save(dir, "shapes.svg", svg::write(&self.drawing.shapes, self.about.size))?;
        let row = |w: &str, p: DVec2, a: f64, b: f64| format!("{w},{:.2},{:.2},{:.3},{:.3}", p.x, p.y, a, b);
        let plants: String =
            self.plants.iter().map(|p| format!("{},{}\n", row(&p.kind, p.at, p.height, p.turn), p.low as u8)).collect();
        save(dir, "plants.csv", format!("{}\n{plants}", PLANTS.join(",")))?;
        let buildings: String = self.buildings.iter().map(|b| row(&b.model, b.at, b.turn, b.size) + "\n").collect();
        save(dir, "buildings.csv", format!("{}\n{buildings}", BUILDINGS.join(",")))
    }
}

fn save(dir: &Path, file: &str, text: String) -> Result<(), String> {
    fs::create_dir_all(dir).and_then(|()| fs::write(dir.join(file), text)).map_err(|e| format!("{file}: {e}"))
}

fn put<T: Serialize>(dir: &Path, file: &str, data: &T) -> Result<(), String> {
    let body = toml::to_string(data).map_err(|e| format!("{file}: {e}"))?;
    save(dir, file, format!("# SPDX-License-Identifier: Apache-2.0\n{body}"))
}
