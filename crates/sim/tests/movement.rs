mod common;

use common::{hold, player, units, world};
use sim::buttons::{DOWN, JUMP, LEFT, RIGHT, UP};
use sim::{Action, EventKind, Facing, PlayerInput, World};

#[test]
fn spawns_idle_at_spawn_point() {
    let world = world(1);
    assert_eq!(world.tick(), 0);
    assert_eq!(world.entity_count(), 1);

    let p = player(&world);
    assert_eq!((p.x, p.y, p.z), (units(100), units(100), 0));
    assert_eq!(p.facing, Facing::Right as i8);
    assert_eq!(p.action, Action::Idle as u8);
    assert_eq!(p.action_tick, 0);
}

#[test]
fn walks_at_data_driven_speed() {
    let mut world = world(1);
    hold(&mut world, RIGHT | UP, 10);

    let p = player(&world);
    assert_eq!((p.x, p.y), (units(140), units(120)));
    assert_eq!(p.action, Action::Walk as u8);
    assert_eq!(p.action_tick, 9);

    hold(&mut world, LEFT | DOWN, 5);
    let p = player(&world);
    assert_eq!((p.x, p.y), (units(120), units(110)));
    assert_eq!(p.facing, Facing::Left as i8);
}

#[test]
fn opposing_directions_cancel() {
    let mut world = world(1);
    hold(&mut world, LEFT | RIGHT | UP | DOWN, 10);

    let p = player(&world);
    assert_eq!((p.x, p.y), (units(100), units(100)));
    assert_eq!(p.action, Action::Idle as u8);
    assert_eq!(p.facing, Facing::Right as i8);
}

#[test]
fn missing_input_means_no_buttons() {
    let mut world = world(1);
    world.step(&[]);
    assert_eq!(player(&world).x, units(100));
}

#[test]
fn stays_inside_room() {
    let mut world = world(1);
    hold(&mut world, LEFT | DOWN, 200);
    let p = player(&world);
    assert_eq!((p.x, p.y), (0, 0));

    hold(&mut world, RIGHT | UP, 600);
    let p = player(&world);
    assert_eq!((p.x, p.y), (units(1000), units(200)));
}

#[test]
fn jump_follows_gravity_and_lands() {
    let mut world = world(1);
    world.clear_events();

    // With jump speed 10 and gravity 1 per tick, height after n airborne
    // ticks is 10n - n(n-1)/2: apex 55 at ticks 10 and 11, ground at 21.
    let mut heights = Vec::new();
    for _ in 0..21 {
        world.step(&[PlayerInput { buttons: JUMP }]);
        heights.push(player(&world).z);
    }
    assert_eq!(heights[0], units(10));
    assert_eq!(heights[9], units(55));
    assert_eq!(heights[10], units(55));
    assert_eq!(heights[19], units(10));
    assert_eq!(heights[20], 0);
    assert_eq!(heights.iter().copied().max(), Some(units(55)));

    let p = player(&world);
    assert_eq!(p.action, Action::Idle as u8);

    let events: Vec<_> = world.events().iter().map(|e| (e.tick, e.kind)).collect();
    assert_eq!(
        events,
        [
            (1, EventKind::Jumped as u32),
            (21, EventKind::Landed as u32)
        ]
    );
    assert!(world.events().iter().all(|e| e.entity == p.id));
}

#[test]
fn holding_jump_does_not_rejump() {
    let mut world = world(1);
    hold(&mut world, JUMP, 60);

    let jumps = count(&world, EventKind::Jumped);
    assert_eq!(jumps, 1);
    assert_eq!(player(&world).z, 0);

    // Releasing and pressing again starts a new jump.
    hold(&mut world, 0, 1);
    hold(&mut world, JUMP, 1);
    assert_eq!(count(&world, EventKind::Jumped), 2);
    assert_eq!(player(&world).action, Action::Jump as u8);
}

#[test]
fn can_steer_in_the_air() {
    let mut world = world(1);
    hold(&mut world, JUMP | RIGHT, 5);

    let p = player(&world);
    assert_eq!(p.x, units(120));
    assert!(p.z > 0);
    assert_eq!(p.action, Action::Jump as u8);
}

#[test]
fn events_accumulate_until_cleared() {
    let mut world = world(1);
    hold(&mut world, JUMP, 30);
    assert_eq!(world.events().len(), 2);

    world.clear_events();
    assert!(world.events().is_empty());
}

#[test]
fn reload_changes_tuning_but_keeps_state() {
    let mut world = world(1);
    hold(&mut world, RIGHT, 10);
    let before = player(&world);

    let faster = String::from_utf8(common::BASIC.to_vec())
        .unwrap()
        .replace("\"walk_speed_x\": 240", "\"walk_speed_x\": 480");
    world.reload_data(faster.as_bytes()).unwrap();
    assert_eq!(player(&world), before);
    assert_eq!(world.tick(), 10);

    hold(&mut world, RIGHT, 10);
    assert_eq!(player(&world).x, before.x + units(80));
}

#[test]
fn failed_reload_keeps_previous_data() {
    let mut world = world(1);
    assert!(world.reload_data(b"{ not json").is_err());

    hold(&mut world, RIGHT, 10);
    assert_eq!(player(&world).x, units(140));
}

fn count(world: &World, kind: EventKind) -> usize {
    world
        .events()
        .iter()
        .filter(|e| e.kind == kind as u32)
        .count()
}
