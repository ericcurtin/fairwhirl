// SPDX-License-Identifier: Apache-2.0
//! A Wayland desktop tells when a picture was on the screen, if it is asked before the picture comes.

use super::Ns;
use std::{error::Error, ffi::c_void, mem::ManuallyDrop};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
    backend::{Backend, ObjectId},
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry::WlRegistry, wl_surface::WlSurface},
};
use wayland_protocols::wp::presentation_time::client::{
    wp_presentation::{self, WpPresentation},
    wp_presentation_feedback::{Event, WpPresentationFeedback},
};

/// The connection belongs to the window and may be closed before this goes, so this never lets go
/// of anything by itself. There is one of it as long as the game runs.
pub struct Desktop(ManuallyDrop<Parts>);

struct Parts {
    connection: Connection,
    surface: WlSurface,
    times: WpPresentation,
    queue: EventQueue<Ear>,
    ear: Ear,
}

#[derive(Default)]
struct Ear {
    /// The clock of the desktop, not always the one that the game reads.
    clock: Option<u32>,
    /// Length of a beat as the desktop says, time of a picture, and when it was asked for.
    heard: Vec<(Ns, Ns, Ns)>,
}

impl Desktop {
    /// # Safety
    /// Both are those of a window that is there.
    pub unsafe fn new(display: *mut c_void, surface: *mut c_void) -> Result<Self, Box<dyn Error>> {
        // SAFETY: as told.
        let (connection, id) = unsafe {
            let backend = Backend::from_foreign_display(display.cast());
            (Connection::from_backend(backend), ObjectId::from_ptr(WlSurface::interface(), surface.cast())?)
        };
        let surface = WlSurface::from_id(&connection, id)?;
        let (globals, mut queue) = registry_queue_init::<Ear>(&connection)?;
        let times = globals.bind(&queue.handle(), 1..=1, ())?;
        let mut ear = Ear::default();
        queue.roundtrip(&mut ear)?;
        Ok(Self(ManuallyDrop::new(Parts { connection, surface, times, queue, ear })))
    }

    /// What came since the last call, and the question for the next picture. The window reads from
    /// the desktop, so nothing waits here. Only while the window is there.
    pub fn ask(&mut self) -> Vec<(Ns, Ns, Ns)> {
        let p = &mut *self.0;
        // An error is the end of the window too, and it tells.
        _ = p.queue.dispatch_pending(&mut p.ear);
        if let Some(now) = super::now() {
            p.times.feedback(&p.surface, &p.queue.handle(), now);
            _ = p.connection.flush();
        }
        std::mem::take(&mut p.ear.heard)
    }
}

impl Dispatch<WpPresentation, ()> for Ear {
    fn event(s: &mut Self, _: &WpPresentation, e: wp_presentation::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wp_presentation::Event::ClockId { clk_id } = e {
            s.clock = Some(clk_id);
        }
    }
}

impl Dispatch<WpPresentationFeedback, Ns> for Ear {
    fn event(s: &mut Self, _: &WpPresentationFeedback, e: Event, asked: &Ns, _: &Connection, _: &QueueHandle<Self>) {
        let Event::Presented { tv_sec_hi, tv_sec_lo, tv_nsec, refresh, .. } = e else { return };
        let at = ((tv_sec_hi as Ns) << 32 | tv_sec_lo as Ns) * 1_000_000_000 + tv_nsec as Ns;
        if let (Some(now), Some(there)) = (super::now(), s.clock.and_then(|c| super::read(c as i32))) {
            s.heard.push((refresh as Ns, at + now - there, *asked));
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Ear {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
