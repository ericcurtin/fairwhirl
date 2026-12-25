// SPDX-License-Identifier: Apache-2.0
//! Draws a plan of each hole as a PPM picture, for checking the layout.

use crate::Result;
use fairwhirl_content::{Course, HoleMap, course, courses, hole_seed, review};
use fairwhirl_core::{Ground, Surface};
use std::{fs, path::Path};

/// Checks one course from its file, without building the game again, and draws it.
pub fn course(file: &str, out: &str) -> Result {
    let c = course::load(&fs::read_to_string(file)?)?;
    let r = review::review(&c);
    println!("{}\n{}, the bot needs {:.1} strokes", r.notes.join("\n"), c.name, r.average);
    let mut all: Vec<Course> = courses().into_iter().filter(|o| o.id != c.id).collect();
    // Other courses beside it, also those that are not in the game yet.
    for f in fs::read_dir(Path::new(file).parent().unwrap_or(Path::new(".")))?.flatten() {
        let text = fs::read_to_string(f.path())?;
        if let Ok(o) = course::load(&text)
            && o.id != c.id
            && !all.iter().any(|a| a.id == o.id)
        {
            all.push(o);
        }
    }
    all.push(c.clone());
    let near = review::twins(&all, review::TWINS + 0.15);
    for (a, i, b, j, d) in near.iter().filter(|t| t.0 == c.id || t.2 == c.id) {
        println!("{} {a} {i} and {b} {j}: {d:.2}", if *d < review::TWINS { "TOO MUCH ALIKE" } else { "close" });
    }
    draw(&[c], out, None)?;
    if r.faults.is_empty() { Ok(()) } else { Err(format!("\n{}", r.faults.join("\n")).into()) }
}

pub fn run(out: &str, only: Option<usize>) -> Result {
    draw(&courses(), out, only)
}

fn draw(list: &[Course], out: &str, only: Option<usize>) -> Result {
    fs::create_dir_all(out)?;
    for c in list {
        for (i, h) in c.holes.iter().enumerate().filter(|(i, _)| only.is_none_or(|n| n == i + 1)) {
            let m = HoleMap::new(h, hole_seed(c, i), 0);
            let mut px = Vec::with_capacity(m.cols * m.rows * 3);
            for r in 0..m.rows {
                for q in 0..m.cols {
                    let (x, z) = (m.origin.x + q as f64, m.origin.y + r as f64);
                    let base = match m.surface(x, z) {
                        Surface::Tee => [120.0, 210.0, 110.0],
                        Surface::Fairway => [95.0, 185.0, 70.0],
                        Surface::FirstCut => [80.0, 165.0, 60.0],
                        Surface::Rough => [70.0, 140.0, 50.0],
                        Surface::DeepRough => [80.0, 125.0, 60.0],
                        Surface::Sand => [240.0, 225.0, 180.0],
                        Surface::Beach => [235.0, 215.0, 160.0],
                        Surface::Waste => [205.0, 170.0, 120.0],
                        Surface::Green => [130.0, 230.0, 110.0],
                        Surface::Fringe => [105.0, 200.0, 85.0],
                        Surface::Water => [50.0, 130.0, 200.0],
                        Surface::Path => [200.0, 190.0, 170.0],
                        Surface::Rock => [165.0, 155.0, 140.0],
                    };
                    let n = m.normal(x, z);
                    let light = 0.55 + 0.6 * (n.x * -0.5 + n.y * 0.7 + n.z * -0.5).max(0.0);
                    let edge = if m.out_of_bounds(x, z) { 0.75 } else { 1.0 };
                    px.extend(base.map(|v: f64| (v * light * edge).min(255.0) as u8));
                }
            }
            let mut dot = |x: f64, z: f64, rad: f64, rgb: [u8; 3]| {
                let (cx, cz) = (x - m.origin.x, z - m.origin.y);
                for r in (cz - rad) as i64..=(cz + rad) as i64 {
                    for q in (cx - rad) as i64..=(cx + rad) as i64 {
                        let inside = (r as f64 - cz).hypot(q as f64 - cx) <= rad;
                        if inside && r >= 0 && q >= 0 && (r as usize) < m.rows && (q as usize) < m.cols {
                            let k = (r as usize * m.cols + q as usize) * 3;
                            px[k..k + 3].copy_from_slice(&rgb);
                        }
                    }
                }
            };
            for p in &m.plants {
                let b = p.kind.build();
                let rgb = if p.kind.is_tree() { [30, 85, 40] } else { [150, 80, 140] };
                dot(p.pos.x, p.pos.z, (b.crown * p.scale * 0.7).max(0.7), rgb);
            }
            for p in &m.people {
                dot(p.pos.x, p.pos.z, 0.8, [230, 60, 60]);
            }
            for (_, p, _, _) in &m.sites {
                dot(p.x, p.z, 4.0, [90, 60, 200]);
            }
            dot(m.pin.x, m.pin.y, 2.0, [255, 0, 0]);
            let mut file = format!("P6 {} {} 255\n", m.cols, m.rows).into_bytes();
            file.extend(&px);
            fs::write(Path::new(out).join(format!("{}-{:02}.ppm", c.id, i + 1)), file)?;
            println!("{:2} {:18} {:4.0} m  {} plants, {} people", i + 1, h.name, m.length(), m.plants.len(), m.people.len());
        }
    }
    Ok(())
}
