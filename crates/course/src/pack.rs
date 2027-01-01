// SPDX-License-Identifier: Apache-2.0
//! Makes the one file that players get out of a course folder.

use crate::{Folder, files::What, guess::line, heights::Grid, svg::Shape};
use fairwhirl_content::{
    Course, Kind as Plants,
    course::{Green, Hole, Place},
    pack::{CREDITS, FILES, FORM, Field, LEANS, MADE, Outline, Pack, Packed, SIDE, Source, format_of, guess},
};
use fairwhirl_pack::{Kind, WINDOW};
use glam::DVec2;
use std::{collections::BTreeMap, io::Write};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

/// Distances further than this do not count.
const FAR: f64 = 200.0;

/// The one place where bytes are packed. The length they had comes first.
pub fn squeeze(data: &[u8]) -> Vec<u8> {
    squeezed(data, Kind::Plain)
}

fn squeezed(data: &[u8], kind: Kind) -> Vec<u8> {
    let mut out = (data.len() as u32).to_le_bytes().to_vec();
    out.extend(fairwhirl_pack::pack(data, kind, WINDOW));
    out
}

/// A grid as tiles, each packed by itself. Every number comes out as it went in.
pub fn tiles(g: &Grid) -> Vec<u8> {
    let all: Vec<(usize, usize)> =
        (0..g.rows).step_by(SIDE).flat_map(|j| (0..g.cols).step_by(SIDE).map(move |i| (i, j))).collect();
    let one = |&(ti, tj): &(usize, usize)| {
        let (w, n) = ((g.cols - ti).min(SIDE), (g.rows - tj).min(SIDE));
        let v: Vec<u16> = (0..w * n).map(|k| g.cells[(tj + k / w) * g.cols + ti + k % w]).collect();
        let fold = |k: usize| {
            let d = v[k].wrapping_sub(guess(&v, w, k)) as i16;
            ((d << 1) ^ (d >> 15)) as u16
        };
        let z: Vec<u16> = (0..w * n).map(fold).collect();
        let halves: Vec<u8> = z.iter().map(|v| *v as u8).chain(z.iter().map(|v| (v >> 8) as u8)).collect();
        squeeze(&halves)
    };
    let jobs = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let packed: Vec<Vec<u8>> = std::thread::scope(|s| {
        let part = |c| s.spawn(move || Vec::from_iter(<[_]>::iter(c).map(one)));
        let parts: Vec<_> = all.chunks(all.len().div_ceil(jobs)).map(part).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap_or_default()).collect()
    });
    let ends = packed.iter().scan(0u32, |sum, p| {
        *sum += p.len() as u32;
        Some(*sum)
    });
    let mut out: Vec<u8> = [g.cols as u32, g.rows as u32].iter().flat_map(|v| v.to_le_bytes()).collect();
    out.extend([g.corner.x, g.corner.y, g.step.x, g.low, g.unit].iter().flat_map(|v| v.to_le_bytes()));
    out.extend(ends.flat_map(u32::to_le_bytes));
    packed.iter().for_each(|p| out.extend(p));
    out
}

fn field(w: What) -> Option<Field> {
    Some(match w {
        What::Fairway => Field::Fairway,
        What::Green => Field::Green,
        What::Bunker => Field::Bunker,
        What::Tee => Field::Tee,
        What::Path => Field::Path,
        What::Water => Field::Water,
        What::Beach => Field::Beach,
        What::Bounds => Field::Bounds,
        What::Rock => Field::Rock,
        What::Surf => Field::Surf,
        What::Waste => Field::Waste,
        _ => return None,
    })
}

/// Metres to the nearest of some shapes, less than 0 inside, at most `FAR`.
struct Near<'a>(Vec<(&'a Shape, DVec2, DVec2)>);

impl<'a> Near<'a> {
    fn new(all: impl Iterator<Item = &'a Shape>) -> Self {
        Self(all.map(|s| (s, s.bounds().0, s.bounds().1)).collect())
    }
    fn distance(&self, p: DVec2) -> f64 {
        let mut best = FAR;
        for (s, low, high) in &self.0 {
            if p.distance(p.clamp(*low, *high)) < best {
                best = best.min(s.distance(p));
            }
        }
        best.max(-FAR)
    }
}

/// A coarse grid of distances with room for `FAR` on both sides.
fn distances(corner: DVec2, step: f64, cols: usize, rows: usize, at: impl Fn(DVec2) -> f64 + Sync) -> Grid {
    Grid::new(corner, step, cols, rows, at)
}

/// How far each place is from the shore of the outer land, told from the heights alone.
fn shore(g: &Grid) -> Grid {
    let n = g.cols * g.rows;
    let wet: Vec<bool> = (0..n).map(|k| g.low + g.unit * g.cells[k] as f64 <= 0.0).collect();
    let spread = |to: bool| {
        let mut d: Vec<f64> = wet.iter().map(|w| if *w == to { 0.0 } else { 1e9 }).collect();
        let (c, near) = (g.cols as i64, [(-1i64, 0i64, 1.0), (0, -1, 1.0), (-1, -1, 1.414), (1, -1, 1.414)]);
        for back in [false, true] {
            for s in 0..n as i64 {
                let k = if back { n as i64 - 1 - s } else { s };
                for (x, y, way) in near {
                    let (x, y) = if back { (-x, -y) } else { (x, y) };
                    let (i, j) = (k % c + x, k / c + y);
                    if i >= 0 && j >= 0 && i < c && j < g.rows as i64 {
                        d[k as usize] = d[k as usize].min(d[(j * c + i) as usize] + way);
                    }
                }
            }
        }
        d
    };
    let (sea, land) = (spread(true), spread(false));
    let m = |k: usize| ((sea[k] - land[k]) * g.step.x).clamp(-FAR, FAR);
    distances(g.corner, g.step.x, g.cols, g.rows, |p| {
        let q = ((p - g.corner) / g.step).round();
        m(q.y as usize * g.cols + q.x as usize)
    })
}

/// The course as the game reads it, every hole in its own frame.
pub fn course(f: &Folder) -> Result<Course, String> {
    let a = &f.about;
    let mut holes = vec![];
    for h in &f.holes.holes {
        let no = |what: &str| format!("hole {}: no {what} in holes.toml, run `cargo xtask course make`", h.number);
        let tee = DVec2::from(*h.tees.first().ok_or_else(|| no("tee"))?);
        let green = DVec2::from(h.green.ok_or_else(|| no("green"))?);
        let way = line(tee, h);
        let first = way.at(way.length().min(60.0)) - tee;
        let heading = h.heading.unwrap_or(first.x.atan2(first.y).to_degrees());
        let (s, c) = (libm::sin(heading.to_radians()), libm::cos(heading.to_radians()));
        // (right, ahead)
        let turn = |d: DVec2| (d.x * c - d.y * s, d.x * s + d.y * c);
        let own = |p: [f64; 2]| turn(DVec2::from(p) - tee);
        let scene = f.game.holes.iter().find(|s| s.number == h.number).cloned().unwrap_or_default();
        let on = f.drawing.at(What::Green, green).ok_or_else(|| format!("hole {}: its green is not in the drawing", h.number))?;
        // Half width and half depth of what lies round its middle.
        let reach = |way: DVec2| {
            let far = |k: f64| (1..60).map(|i| i as f64).find(|d| on.distance(green + way * *d * k) > 0.0).unwrap_or(60.0);
            (far(1.0) + far(-1.0)) * 0.5
        };
        holes.push(Hole {
            name: if scene.name.is_empty() { format!("Hole {}", h.number) } else { scene.name },
            par: h.par.ok_or_else(|| no("par"))?,
            index: h.index.ok_or_else(|| no("index"))?,
            tip: scene.tip,
            fairway: h.fairway.iter().flatten().map(|m| (own([m[0], m[1]]), m[2])).map(|(p, w)| (p.0, p.1, w)).collect(),
            rise: vec![],
            green: Green {
                at: own(green.to_array()),
                size: (reach(DVec2::new(c, -s)), reach(DVec2::new(s, c))),
                turn: 0.0,
                lift: 0.0,
                tilt: (0.0, 0.0),
                swells: vec![],
                pins: h.pins.iter().map(|p| turn(DVec2::from(*p) - green)).collect(),
            },
            bunkers: vec![],
            ponds: vec![],
            sea: vec![],
            beaches: vec![],
            hills: vec![],
            mesas: vec![],
            cones: vec![],
            woods: vec![],
            rows: vec![],
            sites: vec![],
            path: vec![],
            crowd: scene.crowd.iter().map(|(x, y, n)| (own([*x, *y]), *n)).map(|(p, n)| (p.0, p.1, n)).collect(),
            sky: scene.sky,
            targets: vec![],
            tee: None,
            ledge: None,
            sun: scene.sun.map(|s| (s - heading + 540.0).rem_euclid(360.0) - 180.0),
            wind: (scene.wind[0], (scene.wind[1] - heading + 540.0).rem_euclid(360.0) - 180.0),
            place: Some(Place {
                at: (tee.x, tee.y),
                heading,
                tees: h.tees.iter().map(|t| own(*t)).collect(),
                via: h.via.iter().flatten().map(|v| own(*v)).collect(),
                beside: f.holes.beside,
            }),
            country: Default::default(),
            scenery: vec![],
        });
    }
    Ok(Course {
        id: a.id.clone(),
        name: a.name.clone(),
        place: a.place.clone(),
        blurb: a.blurb.clone(),
        difficulty: a.difficulty,
        altitude: a.altitude,
        celsius: a.celsius,
        setting: a.setting,
        shape: f.game.shape,
        look: f.game.look.clone(),
        scenery: f.game.scenery.clone(),
        holes,
        version: a.version,
        pack: None,
    })
}

fn outlines(all: &[Outline]) -> Vec<u8> {
    let mut out = (all.len() as u32).to_le_bytes().to_vec();
    for o in all {
        out.push(o.field as u8);
        out.extend((o.level as f32).to_le_bytes());
        out.extend((o.rings.len() as u16).to_le_bytes());
        for r in &o.rings {
            out.extend((r.len() as u32).to_le_bytes());
            for p in r {
                out.extend([p.x, p.y].iter().flat_map(|v| ((v * 100.0).round() as i32).to_le_bytes()));
            }
        }
    }
    out
}

/// Name, place, turn in degrees, scale, and whether a ball meets it.
type Row<'a> = (&'a str, DVec2, f64, f64, bool);

fn things<'a>(all: impl Iterator<Item = Row<'a>>) -> Vec<u8> {
    let all: Vec<Row> = all.collect();
    let mut names: BTreeMap<&str, u16> = all.iter().map(|t| (t.0, 0)).collect();
    names.values_mut().enumerate().for_each(|(i, v)| *v = i as u16);
    let mut out = (names.len() as u16).to_le_bytes().to_vec();
    for n in names.keys() {
        out.push(n.len() as u8);
        out.extend(n.as_bytes());
    }
    out.extend((all.len() as u32).to_le_bytes());
    for (name, at, turn, scale, solid) in all {
        out.extend(names[name].to_le_bytes());
        out.extend([at.x, at.y].iter().flat_map(|v| ((v * 100.0).round() as i32).to_le_bytes()));
        out.extend(((turn.rem_euclid(360.0) / 360.0 * 65536.0) as u16).to_le_bytes());
        out.extend(((scale * 1000.0).round() as u16).to_le_bytes());
        out.push(solid as u8);
    }
    out
}

/// The same file with something more in its folder `art/`.
pub fn with(file: Vec<u8>, name: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let mut zip = ZipWriter::new_append(std::io::Cursor::new(file)).map_err(|e| e.to_string())?;
    zip.start_file(name, plain()).and_then(|()| Ok(zip.write_all(&squeeze(data))?)).map_err(|e| e.to_string())?;
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

/// What a course brings along for one kind of device.
pub struct Luggage {
    /// Models and pictures by their names in the bundle.
    pub files: BTreeMap<String, Vec<u8>>,
    pub phone: bool,
    /// The files that it takes from the game.
    pub leans: Vec<String>,
    /// Those of its own that computers do not have.
    pub made: Vec<String>,
}

/// The same file with all that the game does not have: what players fetch.
pub fn whole(file: Vec<u8>, l: &Luggage) -> Result<Vec<u8>, String> {
    let mut zip = ZipWriter::new_append(std::io::Cursor::new(file)).map_err(|e| e.to_string())?;
    let form = if l.phone { "phone\n" } else { "computer\n" };
    let texts = [(FORM, form.to_string()), (LEANS, l.leans.join("\n")), (MADE, l.made.join("\n"))]
        .map(|(n, t)| (n.to_string(), t.into_bytes()));
    // Each by itself on a thread of its own: packing takes long, and the game fetches them one by one.
    let names: Vec<_> = l.files.iter().collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        let mut out = vec![];
        while let Some((n, b)) = names.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            out.push((format!("{FILES}{n}"), squeezed(b, Kind::of(b))));
        }
        out
    };
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut packed: Vec<_> = std::thread::scope(|s| {
        let all: Vec<_> = (0..cores).map(|_| s.spawn(work)).collect();
        all.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    });
    if packed.len() != names.len() {
        return Err("a thread stopped".into());
    }
    packed.sort();
    for (name, data) in texts.into_iter().chain(packed) {
        zip.start_file(name, plain()).and_then(|()| Ok(zip.write_all(&data)?)).map_err(|e| e.to_string())?;
    }
    let bytes = zip.finish().map_err(|e| e.to_string())?.into_inner();
    let (_, all) = Packed::look(Source::Bytes(bytes.as_slice().into()))?;
    let same = |(n, b): (&String, &Vec<u8>)| all.bring(n).is_some_and(|r| r.as_ref() == Ok(b));
    if l.files.iter().all(same) { Ok(bytes) } else { Err("what was packed does not come out again".into()) }
}

/// Always the same bytes for the same folder.
fn plain() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Stored).last_modified_time(zip::DateTime::default())
}

fn credits(all: &[crate::files::Source]) -> String {
    let line = |s: &crate::files::Source| {
        [&s.what, &s.author, &s.licence, &s.date, &s.address].map(|t| t.replace(['\t', '\n'], " ")).join("\t") + "\n"
    };
    all.iter().map(line).collect()
}

/// The packed file. It is opened once to see that it can be.
pub fn pack(f: &Folder) -> Result<Vec<u8>, String> {
    let of = |all: &'static [What]| Near::new(f.drawing.shapes.iter().filter(move |s| all.contains(&s.what)));
    let (water, mown) = (of(&[What::Water]), of(&[What::Fairway, What::Green, What::Tee, What::Bunker]));
    let inner = &f.land.inner;
    let size = inner.size();
    let (cols, rows) = ((size.x / 4.0).round() as usize + 1, (size.y / 4.0).round() as usize + 1);
    let near = |at: &(dyn Fn(DVec2) -> f64 + Sync)| distances(inner.corner, 4.0, cols, rows, at);
    let mut entries: Vec<(String, Vec<u8>, bool)> = vec![
        ("format.txt".into(), format!("{}\n", format_of(f.holes.holes.len())).into_bytes(), false),
        ("course.ron".into(), ron::to_string(&course(f)?).map_err(|e| e.to_string())?.into_bytes(), true),
        (CREDITS.into(), credits(&f.about.sources).into_bytes(), false),
        ("inner.tiles".into(), tiles(inner), false),
        ("near-height.tiles".into(), tiles(&near(&|p| f.land.height(p)).coarser(0.02)), false),
        ("near-shore.tiles".into(), tiles(&near(&|p| water.distance(p)).coarser(0.1)), false),
        ("near-mown.tiles".into(), tiles(&near(&|p| mown.distance(p)).coarser(0.1)), false),
    ];
    for (i, g) in f.land.fine.iter().enumerate() {
        entries.push((format!("fine/{i:03}.tiles"), tiles(g), false));
    }
    if let Some(o) = &f.land.outer {
        entries.push(("far-height.tiles".into(), tiles(o), false));
        entries.push(("far-shore.tiles".into(), tiles(&shore(o).coarser(0.5)), false));
    }
    let mut shapes = vec![];
    for s in &f.drawing.shapes {
        let Some(field) = field(s.what) else { continue };
        let inside = |w: &&crate::files::Water| s.distance(DVec2::from(w.at)) < 0.0;
        let level = if field == Field::Water { f.holes.waters.iter().find(inside).map_or(0.0, |w| w.level) } else { 0.0 };
        shapes.push(Outline { field, level, rings: s.rings.clone() });
    }
    entries.push(("outlines.bin".into(), outlines(&shapes), true));
    let high = |k: &str| Plants::named(k).map_or(1.0, |k| k.0.build().height);
    let plants = f.plants.iter().map(|p| {
        let scale = if p.height > 0.0 { p.height / high(&p.kind) } else { 1.0 };
        (p.kind.as_str(), p.at, p.turn, scale, !p.low)
    });
    entries.push(("plants.bin".into(), things(plants), true));
    entries.push((
        "buildings.bin".into(),
        things(f.buildings.iter().map(|b| (b.model.as_str(), b.at, b.turn, b.size, true))),
        true,
    ));
    let mut zip = ZipWriter::new(std::io::Cursor::new(vec![]));
    for (name, data, fold) in entries {
        let data = if fold { squeeze(&data) } else { data };
        zip.start_file(name, plain()).and_then(|()| Ok(zip.write_all(&data)?)).map_err(|e| e.to_string())?;
    }
    let bytes = zip.finish().map_err(|e| e.to_string())?.into_inner();
    Pack::open(&bytes)?;
    Ok(bytes)
}
