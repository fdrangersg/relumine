//! Replay tests: a fixed seed plus a scripted input sequence must always end
//! in the same state hash.
//!
//! When a gameplay rule change moves a baseline, confirm the change is
//! intended, then update the constant. An unexplained change means
//! determinism or existing behaviour broke.

mod common;

use common::{hold, world};
use sim::World;
use sim::buttons::{ATTACK, DOWN, JUMP, LEFT, RIGHT, UP};

const SEED: u64 = 0x5EED;

/// (buttons, ticks) segments covering a full combo with a launch and a
/// juggle, whiffed and aimed attacks, an attack buffered in the air, walking
/// in every direction, wall clamping, and standing and steered jumps.
const SCRIPT: &[(u32, u32)] = &[
    (0, 5),
    // Jab, then the launcher buffered during hitstop.
    (ATTACK, 1),
    (0, 3),
    (ATTACK, 1),
    (0, 23),
    // Juggle the launched dummy on its way down.
    (ATTACK, 1),
    (0, 30),
    // Attack while it lies on the ground, then walk past it.
    (ATTACK, 2),
    (RIGHT, 40),
    (RIGHT | UP, 30),
    (JUMP, 1),
    (0, 17),
    // Pressed in the air shortly before landing: comes out on landing.
    (ATTACK | LEFT, 1),
    (0, 4),
    (LEFT, 30),
    (LEFT | JUMP, 12),
    (LEFT, 300),
    (DOWN, 80),
    (RIGHT | DOWN | JUMP, 45),
    (ATTACK, 1),
    (0, 8),
    (ATTACK, 1),
    (UP, 7),
    (0, 3),
];

const BASELINE_TICKS: u32 = 646;
const BASELINE_HASH: u64 = 0x7B22_A46E_ABE4_DCA1;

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

/// The script is only a useful baseline if it actually exercises combat.
#[test]
fn script_covers_hits_launch_and_landing() {
    let world = run(SEED, SCRIPT);
    let count = |kind: sim::EventKind| common::events_of(&world, kind).len();
    assert_eq!(count(sim::EventKind::Hit), 3);
    assert!(count(sim::EventKind::Jumped) >= 3);
    // The hero's landings plus at least one landing of the launched dummy.
    let dummy_landings = common::events_of(&world, sim::EventKind::Landed)
        .iter()
        .filter(|event| event.entity == common::DUMMY)
        .count();
    assert!(dummy_landings >= 1);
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
    altered[0] = (0, 4);
    altered.push((0, 1));
    assert_ne!(run(SEED, &altered).state_hash(), baseline);

    assert_ne!(run(SEED + 1, SCRIPT).state_hash(), baseline);
}
