// SPDX-License-Identifier: Apache-2.0
//! Launch monitors for Fairwhirl. Each one runs on its own thread; the game
//! polls a [`Sensor`] once a frame and never blocks.
//!
//! ```no_run
//! use fairwhirl_core::Club;
//! use fairwhirl_sensors::{Event, Sensor, Setup, Source, State};
//!
//! let source = Source::R10; // or Source::OPEN_CONNECT, Source::Simulated(..)
//! assert!(source.supported());
//! let mut sensor = Sensor::start(source, Setup { armed: false, ..Default::default() });
//!
//! // When it is the player's turn:
//! sensor.update(|s| (s.armed, s.club) = (true, Club::Iron7));
//!
//! // Every frame:
//! while let Some(event) = sensor.poll() {
//!     match event {
//!         Event::Shot(shot) => {
//!             let reading = shot.reading();
//!             println!("{:?}, spin {:?}", reading.launch, reading.spin);
//!             sensor.update(|s| s.armed = false);
//!         }
//!         Event::Rejected(why) => println!("{why}"),
//!         Event::Status(s) => println!("{} {:?} {:?}", s.message, s.battery, s.hint),
//!     }
//! }
//! let ready = sensor.status().state == State::Ready;
//! ```

#[cfg(any(feature = "flightscope", feature = "square", feature = "exputt"))]
mod drivers;
mod link;
#[cfg(feature = "open-connect")]
mod open_connect;
#[cfg(all(feature = "r10", any(windows, target_os = "macos", target_os = "linux")))]
mod r10;
mod shot;
mod sim;

use std::net::IpAddr;

pub use link::{Driver, Event, Hand, Hint, Link, Sensor, Setup, State, Status};
pub use shot::{Measurements, Origin, Reading, Reject, Shot};
pub use sim::{Simulation, simulate};

/// The usual port of Open Connect.
pub const DEFAULT_PORT: u16 = 921;

/// What to listen to.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// Garmin Approach R10 over Bluetooth. Pair it with the computer first.
    R10,
    /// Any connector program that speaks GSPro Open Connect v1. `lan` also
    /// accepts other computers on the network, without a password.
    OpenConnect { port: u16, lan: bool },
    /// FlightScope Mevo+, Mevo Gen2 or Xi, joined to its own Wi-Fi network.
    FlightScope { outdoors: bool },
    /// Square Golf Omni over Bluetooth. Do not pair it.
    SquareOmni,
    /// ExPutt RG putting mat. No address: look for it on the network.
    ExPutt { address: Option<IpAddr> },
    /// Made-up shots for tests and demos.
    Simulated(Simulation),
}

impl Source {
    /// Open Connect on this computer only, on the usual port.
    pub const OPEN_CONNECT: Source = Source::OpenConnect { port: DEFAULT_PORT, lan: false };

    pub fn name(&self) -> &'static str {
        match self {
            Source::R10 => "Garmin Approach R10",
            Source::OpenConnect { .. } => "Open Connect",
            Source::FlightScope { .. } => "FlightScope Mevo+ / Xi",
            Source::SquareOmni => "Square Golf Omni",
            Source::ExPutt { .. } => "ExPutt RG",
            Source::Simulated(_) => "Simulated monitor",
        }
    }

    /// Whether this build can use it on this platform.
    pub fn supported(&self) -> bool {
        let desktop = cfg!(any(windows, target_os = "macos", target_os = "linux"));
        match self {
            Source::R10 => desktop && cfg!(feature = "r10"),
            Source::SquareOmni => desktop && cfg!(feature = "square"),
            Source::FlightScope { .. } => cfg!(feature = "flightscope"),
            Source::ExPutt { .. } => cfg!(feature = "exputt"),
            Source::OpenConnect { .. } => cfg!(feature = "open-connect"),
            Source::Simulated(_) => true,
        }
    }
}

impl Driver for Source {
    fn run(self, link: &Link) {
        match self {
            #[cfg(all(feature = "r10", any(windows, target_os = "macos", target_os = "linux")))]
            Source::R10 => r10::run(link),
            #[cfg(feature = "open-connect")]
            Source::OpenConnect { port, lan } => open_connect::run(link, port, lan),
            #[cfg(feature = "flightscope")]
            Source::FlightScope { outdoors } => drivers::flightscope(link, outdoors),
            #[cfg(all(feature = "square", any(windows, target_os = "macos", target_os = "linux")))]
            Source::SquareOmni => drivers::square(link),
            #[cfg(feature = "exputt")]
            Source::ExPutt { address } => drivers::exputt(link, address),
            Source::Simulated(sim) => sim::run(link, sim),
            #[allow(unreachable_patterns)]
            other => link.state(State::Error, format!("This device cannot connect to the {} directly yet.", other.name())),
        }
    }
}
