// SPDX-License-Identifier: Apache-2.0
//! Which steps of the engine and the game made a picture late, by name. Only in programs built
//! with `--features steps`, and only told with `--pace`.

use bevy::log::{
    tracing::{
        Subscriber,
        field::{Field, Visit},
        span::{Attributes, Id},
    },
    tracing_subscriber::{Layer, layer::Context, registry::LookupSpan},
};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, VecDeque},
    sync::Mutex,
    time::Instant,
};

/// Shorter ones, in milliseconds, are not kept.
const LEAST: f32 = 0.3;

struct Step {
    end: Instant,
    thread: &'static str,
    name: String,
    ms: f32,
    /// Of these the processor worked for it.
    work: f32,
}

static DONE: Mutex<VecDeque<Step>> = Mutex::new(VecDeque::new());

thread_local! {
    /// When the open steps began, by the clock and by this thread's work, and how much of both the
    /// steps within them took.
    static OPEN: RefCell<Vec<(Instant, f64, [f32; 2])>> = const { RefCell::new(Vec::new()) };
    static WORKED: Cell<f64> = const { Cell::new(0.0) };
}

/// Milliseconds of work of the game and the drawing thread, one number for each picture.
static PICTURES: Mutex<[Vec<f32>; 2]> = Mutex::new([Vec::new(), Vec::new()]);

/// Milliseconds the processor has worked for this thread. Other programs do not disturb it.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn worked() -> f64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: the kernel writes one time into it.
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    t.tv_sec as f64 * 1000.0 + t.tv_nsec as f64 / 1e6
}
#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn worked() -> f64 {
    0.0
}

/// Once in a picture on the game thread, and once on the drawing thread.
pub fn picture(drawing: bool) {
    let now = worked();
    let ms = now - WORKED.replace(now);
    if let Ok(mut p) = PICTURES.lock() {
        p[drawing as usize].push(ms as f32);
    }
}

fn thread() -> &'static str {
    let t = std::thread::current();
    match t.name().unwrap_or("") {
        n if n.contains("ender") => "drawing",
        n if n.contains("Pool") || n.contains("Task") => "helper",
        _ => "game",
    }
}

struct Title(String);

impl Visit for Title {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "name" {
            self.0 = format!("{value:?}");
        }
    }
}

/// `a::b::c<d::e::F>` as `b::c<F>`.
fn short(path: &str) -> String {
    let mut out = String::new();
    let mut deep = 0;
    for part in path.trim_matches('"').split_inclusive(['<', '>', ',', '(', ')', ' ']) {
        let words: Vec<&str> = part.split("::").collect();
        let keep = if deep == 0 { 2 } else { 1 };
        out += &words[words.len().saturating_sub(keep)..].join("::");
        deep += part.ends_with('<') as i32 - part.ends_with('>') as i32;
    }
    out.chars().take(90).collect()
}

pub struct Steps;

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Steps {
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let mut name = Title(String::new());
        attrs.record(&mut name);
        let (kind, name) = (attrs.metadata().name(), short(&name.0));
        let title = match kind {
            "system" => name,
            "system_commands" => format!("orders of {name}"),
            _ => format!("{kind} {name}"),
        };
        if let Some(s) = ctx.span(id) {
            s.extensions_mut().insert(Title(title));
        }
    }

    fn on_enter(&self, _: &Id, _: Context<'_, S>) {
        OPEN.with_borrow_mut(|o| o.push((Instant::now(), worked(), [0.0; 2])));
    }

    fn on_exit(&self, id: &Id, ctx: Context<'_, S>) {
        let end = Instant::now();
        let own = OPEN.with_borrow_mut(|o| {
            let (start, before, within) = o.pop()?;
            let all = [(end - start).as_secs_f32() * 1000.0, (worked() - before) as f32];
            if let Some(outer) = o.last_mut() {
                outer.2 = [outer.2[0] + all[0], outer.2[1] + all[1]];
            }
            Some([all[0] - within[0], all[1] - within[1]])
        });
        let Some([ms, work]) = own.filter(|own| own[0] > LEAST) else { return };
        let name = ctx.span(id).and_then(|s| s.extensions().get::<Title>().map(|t| t.0.clone())).unwrap_or_default();
        if let Ok(mut d) = DONE.lock() {
            d.push_back(Step { end, thread: thread(), name, ms, work });
            if d.len() > 40_000 {
                d.pop_front();
            }
        }
    }
}

/// The longest steps that ended after `from`.
pub fn told(from: Instant, least: f32, most: usize) -> Option<String> {
    let done = DONE.lock().ok()?;
    let mut all: Vec<_> = done.iter().rev().take_while(|s| s.end > from).filter(|s| s.ms > least).collect();
    all.sort_by(|a, b| b.ms.total_cmp(&a.ms));
    let list: Vec<_> = all.iter().take(most).map(|s| format!("{} {} {:.1} ({:.1})", s.thread, s.name, s.ms, s.work)).collect();
    (!list.is_empty()).then(|| list.join("; "))
}

/// Steps that worked more than 4 ms and ended after `from`, also when the picture was in time.
pub fn large(from: Instant) -> Option<String> {
    let done = DONE.lock().ok()?;
    let all = done.iter().rev().take_while(|s| s.end > from).filter(|s| s.work > 4.0 && s.thread != "helper");
    let list: Vec<_> = all.map(|s| format!("{} {} {:.1}", s.thread, s.name, s.work)).collect();
    (!list.is_empty()).then(|| list.join("; "))
}

/// Every step since the last call, those with the most work in one picture first, and before them
/// the work of whole pictures.
pub fn heaviest(most: usize) -> Vec<String> {
    let done = DONE.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default();
    let mut out = vec![];
    if let Ok(mut p) = PICTURES.lock() {
        for (v, who) in p.iter_mut().zip(["game", "drawing"]) {
            v.sort_by(f32::total_cmp);
            let at = |k: f32| v.get(((v.len().max(1) - 1) as f32 * k) as usize).copied().unwrap_or(0.0);
            let last: Vec<_> = v.iter().rev().take(6).map(|t| format!("{t:.1}")).collect();
            out.push(format!("{who} thread works {:.1} ms in a usual picture, longest {}", at(0.5), last.join(" ")));
            v.clear();
        }
    }
    let mut by: BTreeMap<(&str, &str), [f32; 3]> = BTreeMap::new();
    for s in &done {
        let b = by.entry((s.thread, &s.name)).or_default();
        *b = [b[0].max(s.work), b[1].max(s.ms), b[2] + s.work];
    }
    let mut all: Vec<_> = by.into_iter().filter(|b| b.0.0 != "helper").collect();
    all.sort_by(|a, b| b.1[0].total_cmp(&a.1[0]));
    let line = |((t, n), [work, ms, sum]): ((&str, &str), [f32; 3])| {
        format!("{work:6.1} ms of work at most, {ms:6.1} by the clock, {sum:7.0} in all: {t} {n}")
    };
    out.extend(all.into_iter().take(most).map(line));
    if most == 0 { vec![] } else { out }
}

#[test]
fn names_are_short() {
    assert_eq!(short("bevy::a::b::prepare<bevy::c::Mesh>"), "b::prepare<Mesh>");
}
