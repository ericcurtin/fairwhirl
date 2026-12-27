// SPDX-License-Identifier: Apache-2.0
//! Outlines from grids of numbers: the line where they go from less to more than nothing.

use glam::DVec2;
use std::collections::HashMap;

/// Closed rings round all that is less than 0. `at` gives the number of a point of the grid. Rings
/// round it go to the left, those of gaps in it to the right.
pub fn rings(cols: usize, rows: usize, at: impl Fn(usize, usize) -> f64) -> Vec<Vec<DVec2>> {
    // One more point on each side, so that every ring closes.
    let v = |i: i64, j: i64| {
        let inside = i >= 0 && j >= 0 && i < cols as i64 && j < rows as i64;
        if inside { at(i as usize, j as usize) } else { 1e-3 }
    };
    // Between two points of the grid: the lower one and whether the other is above it.
    type Side = (i64, i64, bool);
    let mut next: HashMap<Side, Side> = HashMap::new();
    for j in -1..rows as i64 {
        for i in -1..cols as i64 {
            let c = [v(i, j), v(i + 1, j), v(i + 1, j + 1), v(i, j + 1)];
            let low = c.map(|v| v < 0.0);
            if low == [low[0]; 4] {
                continue;
            }
            let sides: [Side; 4] = [(i, j, false), (i + 1, j, true), (i, j + 1, false), (i, j, true)];
            // Going round the cell to the left: where it leaves the inside and where it comes back.
            let out: Vec<usize> = (0..4).filter(|k| low[*k] && !low[(k + 1) % 4]).collect();
            let back =
                |from: usize, step: usize| (0..4).map(|n| (from + n * step + step) % 4).find(|k| !low[*k] && low[(k + 1) % 4]);
            let joined = c.iter().sum::<f64>() < 0.0;
            for k in &out {
                // Where two corners meet, the middle tells which belong together.
                let to = if out.len() == 2 && !joined { back(*k, 3) } else { back(*k, 1) };
                if let Some(t) = to {
                    next.insert(sides[*k], sides[t]);
                }
            }
        }
    }
    let point = |s: &Side| {
        let (a, b) = (v(s.0, s.1), if s.2 { v(s.0, s.1 + 1) } else { v(s.0 + 1, s.1) });
        let t = (a / (a - b)).clamp(0.0, 1.0);
        DVec2::new(s.0 as f64, s.1 as f64) + if s.2 { DVec2::Y } else { DVec2::X } * t
    };
    let mut out = vec![];
    let mut starts: Vec<Side> = next.keys().copied().collect();
    starts.sort();
    for s in starts {
        let (mut at, mut ring) = (s, vec![]);
        while let Some(n) = next.remove(&at) {
            ring.push(point(&at));
            at = n;
        }
        if ring.len() > 2 {
            out.push(ring);
        }
    }
    out
}

pub fn area(r: &[DVec2]) -> f64 {
    (0..r.len()).map(|i| (r[i] - r[0]).perp_dot(r[(i + 1) % r.len()] - r[0])).sum::<f64>() * 0.5
}

/// Leaves out points that lie on the way within `off`.
pub fn fewer(ring: &[DVec2], off: f64) -> Vec<DVec2> {
    fn part(p: &[DVec2], off: f64, out: &mut Vec<DVec2>) {
        let (a, b) = (p[0], p[p.len() - 1]);
        let d = |q: DVec2| {
            let t = ((q - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0);
            q.distance(a.lerp(b, t))
        };
        let far = (1..p.len() - 1).max_by(|i, j| d(p[*i]).total_cmp(&d(p[*j]))).filter(|i| d(p[*i]) > off);
        if let Some(i) = far {
            part(&p[..=i], off, out);
            part(&p[i..], off, out);
        } else {
            out.push(a);
        }
    }
    if ring.len() < 5 {
        return ring.to_vec();
    }
    let half = ring.len() / 2;
    let mut out = vec![];
    part(&ring[..=half], off, &mut out);
    let rest: Vec<DVec2> = ring[half..].iter().chain(&ring[..1]).copied().collect();
    part(&rest, off, &mut out);
    out
}

/// Puts gaps to the ring round them: one list for each area.
pub fn areas(rings: Vec<Vec<DVec2>>) -> Vec<Vec<Vec<DVec2>>> {
    let (solid, gaps): (Vec<_>, Vec<_>) = rings.into_iter().partition(|r| area(r) > 0.0);
    let mut out: Vec<Vec<Vec<DVec2>>> = solid.into_iter().map(|r| vec![r]).collect();
    out.sort_by(|a, b| area(&a[0]).total_cmp(&area(&b[0])));
    for g in gaps {
        if let Some(o) = out.iter_mut().find(|o| fairwhirl_content::shape::outline(&o[0], g[0]) < 0.0) {
            o.push(g);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_with_a_gap_and_a_neighbour() {
        let mid = DVec2::new(20.0, 20.0);
        let f = |i: usize, j: usize| {
            let p = DVec2::new(i as f64, j as f64);
            ((p.distance(mid) - 10.0).abs() - 4.0).min(p.distance(DVec2::new(44.0, 20.0)) - 5.0)
        };
        let all = areas(rings(60, 41, f));
        assert_eq!(all.iter().map(Vec::len).collect::<Vec<_>>(), [1, 2]);
        let sizes: Vec<f64> = all.iter().map(|a| a.iter().map(|r| area(r)).sum::<f64>()).collect();
        assert!((sizes[0] - 78.5).abs() < 1.5 && (sizes[1] - 502.6).abs() < 4.0, "{sizes:?}");
        let few = fewer(&all[1][0], 0.05);
        let lost = area(&all[1][0]) - area(&few);
        assert!(few.len() * 5 < all[1][0].len() * 3 && lost.abs() < 6.0, "{} of {}, {lost}", few.len(), all[1][0].len());
        assert!(few.iter().all(|p| (p.distance(mid) - 14.0).abs() < 0.05));
    }
}
