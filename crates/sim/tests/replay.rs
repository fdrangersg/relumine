//! Replay tests: a fixed seed plus a scripted input sequence must always end
//! in the same state hash.
//!
//! When a gameplay rule change moves a baseline, confirm the change is
//! intended, then update the constant. An unexplained change means
//! determinism or existing behaviour broke.

mod common;

use common::{hold, world};
use sim::World;
use sim::buttons::{DOWN, JUMP, LEFT, RIGHT, UP};

const SEED: u64 = 0x5EED;

/// (buttons, ticks) segments covering walking in every direction, wall
/// clamping, a standing jump, a steered jump and a held jump button.
const SCRIPT: &[(u32, u32)] = &[
    (0, 5),
    (RIGHT, 40),
    (RIGHT | UP, 30),
    (JUMP, 1),
    (0, 25),
    (LEFT | JUMP, 12),
    (LEFT, 300),
    (DOWN, 80),
    (RIGHT | DOWN | JUMP, 45),
    (UP, 7),
    (0, 3),
];

const BASELINE_TICKS: u32 = 548;
const BASELINE_HASH: u64 = 0xB964_47D1_AFCC_77E3;

fn run(seed: u64, script: &[(u32, u32)]) -> World {
    let mut world = world(seed);
    for &(buttons, ticks) in script {
        hold(&mut world, buttons, ticks);
    }
    world
}

#[test]
fn scripted_run_matches_baseline() {
    let world = run(SEED, SCRIPT);
    assert_eq!(world.tick(), BASELINE_TICKS);
    assert_eq!(
        world.state_hash(),
        BASELINE_HASH,
        "state hash changed: got {:#018X}",
        world.state_hash()
    );
}

#[test]
fn identical_runs_agree_on_every_tick() {
    let mut a = world(SEED);
    let mut b = world(SEED);
    for &(buttons, ticks) in SCRIPT {
        for _ in 0..ticks {
            hold(&mut a, buttons, 1);
            hold(&mut b, buttons, 1);
            assert_eq!(
                a.state_hash(),
                b.state_hash(),
                "diverged at tick {}",
                a.tick()
            );
        }
    }
}

#[test]
fn hash_depends_on_inputs_and_seed() {
    let baseline = run(SEED, SCRIPT).state_hash();

    let mut altered = SCRIPT.to_vec();
    altered[1] = (RIGHT, 39);
    altered.push((0, 1));
    assert_ne!(run(SEED, &altered).state_hash(), baseline);

    assert_ne!(run(SEED + 1, SCRIPT).state_hash(), baseline);
}
