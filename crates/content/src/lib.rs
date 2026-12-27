// SPDX-License-Identifier: Apache-2.0
//! Courses, golfers and achievements as data, and the code that turns them into land.
//! Without the feature `std` it needs no operating system.

#![no_std]

extern crate alloc;
#[cfg(any(feature = "std", test))]
extern crate std;

pub mod awards;
pub mod baked;
pub mod bot;
pub mod course;
pub mod golfers;
pub mod pack;
#[cfg(feature = "std")]
pub mod review;
pub mod shape;
pub mod solids;
pub mod terrain;

pub use course::{Course, Hole, Kind, courses};
pub use golfers::{Golfer, golfers};
pub use terrain::HoleMap;

/// The terrain seed of a hole. Changing it changes the land.
pub fn hole_seed(course: &Course, hole: usize) -> u64 {
    course.id.bytes().fold(0xF1A7u64, |h, b| h.wrapping_mul(131).wrapping_add(b as u64)).wrapping_add(hole as u64 * 9973)
}
