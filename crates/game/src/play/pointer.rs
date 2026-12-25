// SPDX-License-Identifier: Apache-2.0
//! The mouse on Windows, read a thousand times a second with real times.
//! Frames are too far apart to judge a flick.

use bevy::prelude::*;
use std::time::Instant;

#[cfg(any(all(windows, feature = "desktop"), test))]
/// Where the pointer was on the desktop, in pixels, with the button down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: Instant,
    pub pos: Vec2,
    /// The button has just gone down here.
    pub first: bool,
}

#[derive(Resource, Default)]
pub struct Fast {
    #[cfg(all(windows, feature = "desktop"))]
    spots: Option<std::sync::Mutex<std::sync::mpsc::Receiver<Spot>>>,
    from: Option<Vec2>,
}

#[cfg(any(all(windows, feature = "desktop"), test))]
/// Seconds before now, and how far from where the drag began.
pub fn moves(from: &mut Option<Vec2>, spots: impl Iterator<Item = Spot>, now: Instant) -> Vec<(f64, Vec2)> {
    let mut out = Vec::new();
    for s in spots {
        if s.first {
            *from = Some(s.pos);
            out.clear();
        }
        if let Some(f) = *from {
            out.push((now.saturating_duration_since(s.at).as_secs_f64(), s.pos - f));
        }
    }
    out
}

impl Fast {
    /// Everything since the last call. `None` where the thread does not run.
    pub fn take(&mut self, now: Instant) -> Option<Vec<(f64, Vec2)>> {
        #[cfg(all(windows, feature = "desktop"))]
        {
            let spots = self.spots.as_ref()?.lock().ok()?;
            return Some(moves(&mut self.from, spots.try_iter(), now));
        }
        #[cfg(not(all(windows, feature = "desktop")))]
        {
            _ = (now, &mut self.from);
            None
        }
    }
}

pub fn start(mut commands: Commands) {
    #[cfg(all(windows, feature = "desktop"))]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let thread = std::thread::Builder::new().name("pointer".into()).spawn(move || watch(tx));
        let spots = thread.ok().map(|_| std::sync::Mutex::new(rx));
        commands.insert_resource(Fast { spots, from: None });
    }
    #[cfg(not(all(windows, feature = "desktop")))]
    commands.init_resource::<Fast>();
}

#[cfg(all(windows, feature = "desktop"))]
fn watch(tx: std::sync::mpsc::Sender<Spot>) {
    use std::time::Duration;
    use windows_sys::Win32::{
        Foundation::POINT,
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON},
            WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SM_SWAPBUTTON},
        },
    };
    let mut last: Option<Vec2> = None;
    loop {
        // SAFETY: plain queries; the only pointer is to a local that outlives the call.
        let (down, pos) = unsafe {
            let key = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
            let mut p = POINT { x: 0, y: 0 };
            let ok = GetCursorPos(&mut p) != 0;
            (ok && GetAsyncKeyState(key as i32) < 0, Vec2::new(p.x as f32, p.y as f32))
        };
        if down && last != Some(pos) && tx.send(Spot { at: Instant::now(), pos, first: last.is_none() }).is_err() {
            return;
        }
        last = down.then_some(pos);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn moves_start_at_the_press_and_keep_their_times() {
        let t0 = Instant::now();
        let spot = |ms, y, first| Spot { at: t0 + Duration::from_millis(ms), pos: Vec2::new(500.0, y), first };
        let mut from = None;
        // Moves without a press belong to nothing.
        assert!(moves(&mut from, [spot(0, 10.0, false)].into_iter(), t0).is_empty());
        let now = t0 + Duration::from_millis(20);
        let v = moves(&mut from, [spot(4, 100.0, true), spot(5, 130.0, false), spot(12, 90.0, false)].into_iter(), now);
        assert_eq!(v.iter().map(|m| m.1.y).collect::<Vec<_>>(), [0.0, 30.0, -10.0]);
        assert!((v[0].0 - 0.016).abs() < 1e-9 && (v[2].0 - 0.008).abs() < 1e-9);
    }
}
