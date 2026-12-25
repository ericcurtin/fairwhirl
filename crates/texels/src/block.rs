// SPDX-License-Identifier: Apache-2.0
//! One ASTC block of 4 by 4 dots. Of the many layouts only two are used: a line between two
//! colours with 8 steps, and the same with alpha.

pub type Dots = [[u8; 4]; 16];

/// 4 by 4 weights of 3 bits, one plane.
const MODE: u128 = 0x53;
const RGB: u128 = 8;
const RGBA: u128 = 12;
/// Where the two colours start.
const ENDS: usize = 17;

/// Steps of a weight, of 64.
const STEP: [i32; 8] = [0, 9, 18, 27, 37, 46, 55, 64];

/// With alpha there is room for 192 values a channel: 6 bits and a digit from 0 to 2.
fn wide(low: usize, digit: usize) -> u8 {
    let bit = |n: usize| low >> n & 1;
    let a = if bit(0) == 1 { 0x1ff } else { 0 };
    let b = (low >> 1 & 31) << 4 | bit(5);
    let t = (digit * 5 + b) ^ a;
    (a & 0x80 | t >> 2) as u8
}

/// The digit and low bits nearest to each value.
fn nearest() -> &'static [(u8, u8); 256] {
    static TABLE: std::sync::OnceLock<[(u8, u8); 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|v| {
            let all = (0..3).flat_map(|d| (0..64).map(move |l| (d, l)));
            let best = all.min_by_key(|(d, l)| wide(*l, *d).abs_diff(v as u8)).unwrap_or_default();
            (best.0 as u8, best.1 as u8)
        })
    })
}

/// Five digits from 0 to 2 in 8 bits.
fn digits(t: usize) -> [usize; 5] {
    let b = |hi: usize, lo: usize| t >> lo & ((1 << (hi - lo + 1)) - 1);
    let (c, t4, t3);
    if b(4, 2) == 7 {
        c = b(7, 5) << 2 | b(1, 0);
        (t4, t3) = (2, 2);
    } else {
        c = b(4, 0);
        (t4, t3) = if b(6, 5) == 3 { (2, b(7, 7)) } else { (b(7, 7), b(6, 5)) };
    }
    let (t2, t1, t0);
    if c & 3 == 3 {
        t2 = 2;
        t1 = c >> 4 & 1;
        t0 = (c >> 3 & 1) << 1 | (c >> 2 & 1 & !(c >> 3));
    } else if c >> 2 & 3 == 3 {
        (t2, t1, t0) = (2, 2, c & 3);
    } else {
        t2 = c >> 4 & 1;
        t1 = c >> 2 & 3;
        t0 = (c >> 1 & 1) << 1 | (c & 1 & !(c >> 1));
    }
    [t0, t1, t2, t3, t4]
}

fn code(want: [usize; 5]) -> usize {
    static TABLE: std::sync::OnceLock<[u8; 243]> = std::sync::OnceLock::new();
    let key = |d: [usize; 5]| d.iter().rev().fold(0, |n, d| n * 3 + d);
    let table = TABLE.get_or_init(|| {
        let mut all = [0; 243];
        (0..256).rev().for_each(|t| all[key(digits(t))] = t as u8);
        all
    });
    table[key(want)] as usize
}

/// Bits of the code that follow each of the five values.
const PART: [(usize, usize); 5] = [(0, 2), (2, 2), (4, 1), (5, 2), (7, 1)];

type Ends = [[f32; 4]; 2];

fn dot(a: [f32; 4], b: [f32; 4]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// The line through the dots along which they differ most.
fn line(dots: &[[f32; 4]; 16]) -> Ends {
    let mid: [f32; 4] = std::array::from_fn(|c| dots.iter().map(|d| d[c]).sum::<f32>() / 16.0);
    let rel = dots.map(|d| std::array::from_fn::<f32, 4, _>(|c| d[c] - mid[c]));
    let mut way = rel.iter().copied().max_by(|a, b| dot(*a, *a).total_cmp(&dot(*b, *b))).unwrap_or_default();
    for _ in 0..6 {
        let mut next = [0.0; 4];
        for r in &rel {
            let k = dot(*r, way);
            (0..4).for_each(|c| next[c] += r[c] * k);
        }
        let len = dot(next, next).sqrt();
        if len < 1e-6 {
            return [mid, mid];
        }
        way = next.map(|n| n / len);
    }
    let along = rel.map(|r| dot(r, way));
    let (lo, hi) = along.iter().fold((f32::MAX, f32::MIN), |(l, h), a| (l.min(*a), h.max(*a)));
    [lo, hi].map(|k| std::array::from_fn(|c| (mid[c] + way[c] * k).clamp(0.0, 255.0)))
}

/// The ends that fit best when each dot keeps its place on the line.
fn refit(dots: &[[f32; 4]; 16], at: &[usize; 16], old: Ends) -> Ends {
    let (mut aa, mut ab, mut bb) = (0.0, 0.0, 0.0);
    let (mut a, mut b) = ([0.0; 4], [0.0; 4]);
    for (d, w) in dots.iter().zip(at) {
        let t = STEP[*w] as f32 / 64.0;
        (aa, ab, bb) = (aa + (1.0 - t) * (1.0 - t), ab + t * (1.0 - t), bb + t * t);
        for c in 0..4 {
            a[c] += d[c] * (1.0 - t);
            b[c] += d[c] * t;
        }
    }
    let det = aa * bb - ab * ab;
    if det.abs() < 1e-4 {
        return old;
    }
    let solve = |p: [f32; 4], q: [f32; 4], pp: f32, qq: f32| -> [f32; 4] {
        std::array::from_fn(|c| ((p[c] * qq - q[c] * pp) / det).clamp(0.0, 255.0))
    };
    [solve(a, b, ab, bb), solve(b, a, ab, aa)]
}

struct Try {
    /// Low bits and digits of the two ends, or plain bytes without alpha.
    raw: [[(u8, u8); 4]; 2],
    at: [usize; 16],
    miss: f32,
}

fn attempt(dots: &[[f32; 4]; 16], ends: Ends, alpha: bool) -> Try {
    let near = nearest();
    let mut raw = ends.map(|e| {
        e.map(|v| {
            let v = (v + 0.5) as u8;
            if alpha { near[v as usize] } else { (0, v) }
        })
    });
    let value = |(d, l): (u8, u8)| if alpha { wide(l as usize, d as usize) } else { l } as i32;
    let sum = |e: [(u8, u8); 4]| e[..3].iter().map(|v| value(*v)).sum::<i32>();
    // The brighter end comes second, otherwise readers take it for another layout.
    if sum(raw[1]) < sum(raw[0]) {
        raw.swap(0, 1);
    }
    let [a, b] = raw.map(|e| e.map(value));
    let steps = STEP.map(|w| std::array::from_fn::<f32, 4, _>(|c| mix(a[c], b[c], w) as f32));
    let n = if alpha { 4 } else { 3 };
    let (mut at, mut miss) = ([0; 16], 0.0);
    for (i, d) in dots.iter().enumerate() {
        let far = |s: &[f32; 4]| (0..n).map(|c| (s[c] - d[c]) * (s[c] - d[c])).sum::<f32>();
        let best = steps.iter().map(far).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or_default();
        (at[i], miss) = (best.0, miss + best.1);
    }
    Try { raw, at, miss }
}

fn mix(a: i32, b: i32, w: i32) -> i32 {
    (a * 257 * (64 - w) + b * 257 * w + 32) >> 14
}

pub fn pack(dots: &Dots) -> [u8; 16] {
    let alpha = dots.iter().any(|d| d[3] != 255);
    let dots = dots.map(|d| d.map(|v| v as f32));
    let ends = line(&dots);
    let mut best = attempt(&dots, ends, alpha);
    let mut last = ends;
    for _ in 0..2 {
        // The ends may have changed places, so the line is worked out from the dots again.
        last = refit(&dots, &best.at, last);
        let next = attempt(&dots, last, alpha);
        if next.miss < best.miss {
            best = next;
        }
    }
    let mut out = MODE | if alpha { RGBA } else { RGB } << 13;
    let values: Vec<(u8, u8)> = (0..if alpha { 4 } else { 3 }).flat_map(|c| [best.raw[0][c], best.raw[1][c]]).collect();
    let mut at = ENDS;
    let mut put = |v: usize, bits: usize| {
        out |= (v as u128) << at;
        at += bits;
    };
    if alpha {
        for five in values.chunks(5) {
            let t = code(std::array::from_fn(|i| five.get(i).map_or(0, |v| v.0 as usize)));
            for (v, (from, bits)) in five.iter().zip(PART) {
                put(v.1 as usize, 6);
                put(t >> from & ((1 << bits) - 1), bits);
            }
        }
    } else {
        values.iter().for_each(|v| put(v.1 as usize, 8));
    }
    // Weights are written from the other end, backwards.
    for (i, w) in best.at.iter().enumerate() {
        (0..3).for_each(|b| out |= ((w >> b & 1) as u128) << (127 - i * 3 - b));
    }
    out.to_le_bytes()
}

/// Reads what [`pack`] has written.
pub fn unpack(block: &[u8; 16]) -> Dots {
    let all = u128::from_le_bytes(*block);
    let get = |at: usize, bits: usize| (all >> at) as usize & ((1 << bits) - 1);
    let alpha = get(13, 4) as u128 == RGBA;
    let mut v = [0, 0, 0, 0, 0, 0, 255, 255];
    if alpha {
        let mut at = ENDS;
        for five in v.chunks_mut(5) {
            let (mut t, mut low) = (0, [0; 5]);
            for (i, (from, bits)) in PART.iter().enumerate().take(five.len()) {
                low[i] = get(at, 6);
                t |= get(at + 6, *bits) << from;
                at += 6 + bits;
            }
            let d = digits(t);
            five.iter_mut().enumerate().for_each(|(i, v)| *v = wide(low[i], d[i]) as i32);
        }
    } else {
        (0..6).for_each(|i| v[i] = get(ENDS + i * 8, 8) as i32);
    }
    std::array::from_fn(|i| {
        let w = (0..3).map(|b| get(127 - i * 3 - b, 1) << b).sum::<usize>();
        std::array::from_fn(|c| mix(v[c * 2], v[c * 2 + 1], STEP[w]) as u8)
    })
}
