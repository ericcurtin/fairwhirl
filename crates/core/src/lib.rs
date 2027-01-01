// SPDX-License-Identifier: Apache-2.0
//! Rules, clubs, ball physics and progress. Knows nothing about rendering.
//! Needs no operating system: dates, seeds and files come in from outside.

#![no_std]

extern crate alloc;
#[cfg(test)]
extern crate std;

pub mod bag;
pub mod bests;
pub mod club;
pub mod cup;
pub mod flight;
pub mod games;
pub mod ground;
pub mod group;
pub mod help;
pub mod house;
pub mod launch;
pub mod likely;
pub mod measured;
pub mod names;
pub mod progress;
pub mod range;
pub mod rng;
pub mod round;
pub mod save;
pub mod shots;
pub mod swing;
pub mod tips;
pub mod units;
pub mod wow;

pub use club::Club;
pub use flight::{Air, Ball, BallEvent, Phase, STEP, Sim};
pub use ground::{Ground, Surface};
pub use launch::Launch;
pub use measured::{Measured, Shown, Value};
pub use rng::Rng;
