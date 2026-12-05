#![allow(dead_code)]

use sim::{EntitySnapshot, Fx, PlayerInput, World};

/// Fixed tuning for tests, deliberately separate from `data/game.json` so
/// that retuning the game does not move test expectations. Per tick: walk
/// 4 on X and 2 on Y, jump speed 10, gravity 1.
pub const BASIC: &[u8] = include_bytes!("../fixtures/basic.json");

pub fn world(seed: u64) -> World {
    World::new(BASIC, seed).expect("fixture data is valid")
}

/// Holds `buttons` for `ticks` ticks.
pub fn hold(world: &mut World, buttons: u32, ticks: u32) {
    for _ in 0..ticks {
        world.step(&[PlayerInput { buttons }]);
    }
}

pub fn player(world: &World) -> EntitySnapshot {
    world.snapshots().next().expect("world has a player")
}

pub fn units(value: i32) -> i32 {
    Fx::from_int(value).raw()
}
