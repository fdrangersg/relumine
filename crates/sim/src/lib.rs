//! Deterministic combat simulation core.
//!
//! All gameplay state and rules live here. The same initial data, seed and
//! input sequence must produce the same state on every tick, so this crate:
//!
//! - advances only when the caller invokes [`World::step`] (never reads a clock),
//! - draws randomness only from the seeded [`Rng`],
//! - processes entities in stable id order,
//! - uses the fixed-point [`Fx`] type for positions and velocities (no floats),
//! - performs no IO: data tables are passed in as bytes.
//!
//! Coordinates: X is horizontal, Y is depth (larger Y is further from the
//! camera, i.e. higher on screen), Z is height above the ground.

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

mod combat;
mod data;
mod entity;
mod error;
mod fixed;
mod hash;
mod rng;
mod types;
mod world;

pub use error::SimError;
pub use fixed::Fx;
pub use rng::Rng;
pub use types::{
    DebugBox, DebugBoxKind, EntitySnapshot, Event, EventKind, Facing, PlayerInput, State, buttons,
};
pub use world::World;

/// Fixed simulation rate. One call to [`World::step`] advances one tick.
pub const TICKS_PER_SECOND: i32 = 60;

/// Version of the JSON data format accepted by [`World::new`].
pub const DATA_FORMAT_VERSION: u32 = 2;
