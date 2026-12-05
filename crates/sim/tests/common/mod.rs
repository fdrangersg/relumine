#![allow(dead_code)]

use sim::{EntitySnapshot, Event, EventKind, Fx, PlayerInput, World};

/// Fixed data for tests, deliberately separate from `data/game.json` so that
/// retuning the game does not move test expectations.
///
/// Per tick: the hero walks 4 on X and 2 on Y, jumps at 10 with gravity 1.
/// The hero (id 1) starts at (100, 100); a dummy (id 2) stands at (160, 100),
/// inside the reach of the hero's first attack.
///
/// `hero_jab1`: 3 startup ticks, 2 active, 6 cancellable, 4 recovery; deals
/// `jab` (10 damage, 3 hitstop, 12 hitstun, knockback 2 per tick, pops an
/// airborne victim up at 5 per tick). It cancels into `hero_jab2`: 4 startup,
/// 2 active (advancing 1 per tick), 10 recovery; deals `launcher` (15 damage,
/// 4 hitstop, knockback 1 per tick, launch 10 per tick).
pub const BASIC: &[u8] = include_bytes!("../fixtures/basic.json");

pub const HERO: u32 = 1;
pub const DUMMY: u32 = 2;

pub fn world(seed: u64) -> World {
    World::new(BASIC, seed).expect("fixture data is valid")
}

/// The fixture with one textual substitution applied.
pub fn edited(from: &str, to: &str) -> Vec<u8> {
    let text = std::str::from_utf8(BASIC).unwrap();
    assert!(text.contains(from), "fixture no longer contains {from:?}");
    text.replacen(from, to, 1).into_bytes()
}

/// Holds `buttons` for `ticks` ticks.
pub fn hold(world: &mut World, buttons: u32, ticks: u32) {
    for _ in 0..ticks {
        world.step(&[PlayerInput { buttons }]);
    }
}

/// Steps with no buttons held until `world.tick()` equals `tick`.
pub fn wait_until(world: &mut World, tick: u32) {
    assert!(world.tick() <= tick, "already past tick {tick}");
    while world.tick() < tick {
        world.step(&[]);
    }
}

pub fn entity(world: &World, id: u32) -> EntitySnapshot {
    world
        .snapshots()
        .find(|snapshot| snapshot.id == id)
        .unwrap_or_else(|| panic!("no entity with id {id}"))
}

pub fn player(world: &World) -> EntitySnapshot {
    entity(world, HERO)
}

pub fn dummy(world: &World) -> EntitySnapshot {
    entity(world, DUMMY)
}

pub fn events_of(world: &World, kind: EventKind) -> Vec<Event> {
    world
        .events()
        .iter()
        .copied()
        .filter(|event| event.kind == kind as u32)
        .collect()
}

pub fn units(value: i32) -> i32 {
    Fx::from_int(value).raw()
}
