//! Attack, hit and hit-reaction rules.
//!
//! Expected ticks and positions below are worked out by hand from the
//! fixture's frame data (see `common::BASIC`), not copied from output.

mod common;

use common::{DUMMY, HERO, dummy, edited, events_of, hold, player, units, wait_until, world};
use sim::buttons::{ATTACK, DOWN, JUMP, LEFT, RIGHT};
use sim::{DebugBox, DebugBoxKind, Event, EventKind, Facing, State, World};

const HERO_JAB1: u16 = 10;
const HERO_JAB2: u16 = 11;
const DUMMY_IDLE: u16 = 20;
const DUMMY_HURT: u16 = 21;
const DUMMY_LAUNCHED: u16 = 22;
const DUMMY_DOWN: u16 = 23;
const DUMMY_GETUP: u16 = 24;

fn hits(world: &World) -> Vec<Event> {
    events_of(world, EventKind::Hit)
}

/// Taps attack on the next tick.
fn tap_attack(world: &mut World) {
    hold(world, ATTACK, 1);
}

/// Jab on tick 1, attack pressed again during the hitstop so that it is
/// buffered into the cancel window: the launcher connects on tick 13.
fn jab_then_launcher(world: &mut World) {
    tap_attack(world);
    wait_until(world, 4);
    tap_attack(world);
    wait_until(world, 13);
}

#[test]
fn attack_plays_frame_by_frame() {
    // Out of the dummy's reach, so nothing interrupts the animation.
    let mut world = world(1);
    hold(&mut world, LEFT, 10);
    assert_eq!(player(&world).x, units(60));
    let start = world.tick();

    tap_attack(&mut world);
    let mut frames = vec![(player(&world).anim, player(&world).frame)];
    for _ in 0..14 {
        hold(&mut world, 0, 1);
        frames.push((player(&world).anim, player(&world).frame));
    }

    // 3 startup, 2 active, 6 cancellable, 4 recovery: 15 ticks in all.
    let expected: Vec<(u16, u16)> = [(0, 3), (1, 2), (2, 6), (3, 4)]
        .iter()
        .flat_map(|&(frame, ticks)| std::iter::repeat_n((HERO_JAB1, frame), ticks))
        .collect();
    assert_eq!(frames, expected);
    assert_eq!(player(&world).state, State::Attack as u8);
    assert_eq!(world.tick(), start + 15);

    // On the following tick the hero is idle again and has not moved.
    hold(&mut world, 0, 1);
    assert_eq!(player(&world).state, State::Idle as u8);
    assert_eq!(player(&world).x, units(60));
    assert!(hits(&world).is_empty());
}

#[test]
fn cannot_walk_while_attacking() {
    let mut world = world(1);
    hold(&mut world, ATTACK | RIGHT | DOWN, 3);

    let p = player(&world);
    assert_eq!(p.state, State::Attack as u8);
    assert_eq!((p.x, p.y), (units(100), units(100)));
}

#[test]
fn attack_can_be_aimed_with_the_same_input() {
    let mut world = world(1);
    hold(&mut world, ATTACK | LEFT, 1);

    let p = player(&world);
    assert_eq!(p.state, State::Attack as u8);
    assert_eq!(p.facing, Facing::Left as i8);

    // Facing is locked for the rest of the attack.
    hold(&mut world, RIGHT, 5);
    assert_eq!(player(&world).facing, Facing::Left as i8);

    // Facing away from the dummy, the attack finds nothing.
    wait_until(&mut world, 20);
    assert!(hits(&world).is_empty());
}

#[test]
fn jab_hits_on_its_first_active_tick() {
    let mut world = world(1);
    tap_attack(&mut world);
    wait_until(&mut world, 3);
    assert!(hits(&world).is_empty());
    assert_eq!(dummy(&world).hp, 50);

    // 3 startup ticks (1-3), so the first active tick is tick 4.
    wait_until(&mut world, 4);
    assert_eq!(
        hits(&world),
        [Event {
            tick: 4,
            kind: EventKind::Hit as u32,
            entity: DUMMY,
            other: HERO,
            value: 10,
            param: 3,
            // Hitbox spans x 110..170, z 40..70; hurtbox x 140..180, z 0..90.
            x: units(155),
            y: units(100),
            z: units(55),
        }]
    );

    let d = dummy(&world);
    assert_eq!((d.hp, d.max_hp), (40, 50));
    assert_eq!(d.state, State::Hurt as u8);
    assert_eq!((d.anim, d.frame), (DUMMY_HURT, 0));
    assert_eq!(d.hitstop, 3);
    assert_eq!(player(&world).hitstop, 3);
    assert_eq!(player(&world).hp, 100);
}

#[test]
fn hitstop_freezes_both_sides() {
    let mut world = world(1);
    tap_attack(&mut world);
    wait_until(&mut world, 4);
    let hero_at_hit = player(&world);
    let dummy_at_hit = dummy(&world);

    // Frozen for the 3 ticks after the hit: nothing but the counter moves.
    for remaining in [2, 1, 0] {
        hold(&mut world, 0, 1);
        let (hero, dummy) = (player(&world), dummy(&world));
        assert_eq!((hero.hitstop, dummy.hitstop), (remaining, remaining));
        assert_eq!(
            (hero.anim, hero.frame, hero.x),
            (hero_at_hit.anim, hero_at_hit.frame, hero_at_hit.x)
        );
        assert_eq!((dummy.x, dummy.state), (dummy_at_hit.x, dummy_at_hit.state));
    }

    // Tick 8: both move again. The dummy slides back 2, then 1, then stops.
    hold(&mut world, 0, 1);
    assert_eq!(dummy(&world).x, units(162));
    hold(&mut world, 0, 1);
    assert_eq!(dummy(&world).x, units(163));
    assert_eq!(player(&world).frame, 2);
    hold(&mut world, 0, 5);
    assert_eq!(dummy(&world).x, units(163));
}

#[test]
fn one_swing_hits_each_target_once() {
    let mut world = world(1);
    tap_attack(&mut world);
    // The hitbox is still out on tick 8, after the hitstop, and overlaps.
    wait_until(&mut world, 30);
    assert_eq!(hits(&world).len(), 1);
    assert_eq!(dummy(&world).hp, 40);
}

#[test]
fn hitstun_ends_after_its_duration() {
    let mut world = world(1);
    tap_attack(&mut world);

    // Hit on tick 4, frozen through tick 7, then 12 ticks of hitstun counted
    // from tick 8: still hurt on tick 18, free on tick 19.
    wait_until(&mut world, 18);
    assert_eq!(dummy(&world).state, State::Hurt as u8);
    wait_until(&mut world, 19);
    let d = dummy(&world);
    assert_eq!(d.state, State::Idle as u8);
    assert_eq!((d.anim, d.frame), (DUMMY_IDLE, 0));

    // The hero's 15-tick attack plus 3 ticks of hitstop ends on the same tick.
    assert_eq!(player(&world).state, State::Idle as u8);
}

#[test]
fn attacker_recovers_sooner_on_a_miss() {
    let mut world = world(1);
    hold(&mut world, ATTACK | LEFT, 1);
    wait_until(&mut world, 15);
    assert_eq!(player(&world).state, State::Attack as u8);
    wait_until(&mut world, 16);
    assert_eq!(player(&world).state, State::Idle as u8);
}

#[test]
fn depth_decides_whether_a_hit_connects() {
    // Walking toward the camera moves 2 per tick; the jab reaches 20 in depth.
    let mut at_edge = world(1);
    hold(&mut at_edge, DOWN, 10);
    assert_eq!(player(&at_edge).y, units(80));
    tap_attack(&mut at_edge);
    wait_until(&mut at_edge, 20);
    assert_eq!(hits(&at_edge).len(), 1);

    let mut too_far = world(1);
    hold(&mut too_far, DOWN, 11);
    assert_eq!(player(&too_far).y, units(78));
    tap_attack(&mut too_far);
    wait_until(&mut too_far, 30);
    assert!(hits(&too_far).is_empty());
}

#[test]
fn boxes_must_overlap_to_hit() {
    // From x = 64 the hitbox spans 74..134, short of the hurtbox at 140..180.
    let mut world = world(1);
    hold(&mut world, LEFT, 10);
    hold(&mut world, RIGHT, 1);
    assert_eq!(player(&world).x, units(64));
    tap_attack(&mut world);
    wait_until(&mut world, 40);
    assert!(hits(&world).is_empty());

    // One more step (x = 68, hitbox to 138) still misses; touching edges at
    // x = 70 (hitbox to exactly 140) do not count as overlap either.
    hold(&mut world, RIGHT, 1);
    tap_attack(&mut world);
    wait_until(&mut world, 80);
    assert!(hits(&world).is_empty());

    // The hero cannot stand on x = 70 with 4-per-tick steps, so check the
    // nearest overlapping position instead: x = 72, hitbox to 142.
    hold(&mut world, RIGHT, 1);
    assert_eq!(player(&world).x, units(72));
    tap_attack(&mut world);
    wait_until(&mut world, 120);
    assert_eq!(hits(&world).len(), 1);
}

#[test]
fn same_team_is_never_hit() {
    let friendly = edited("\"team\": 2", "\"team\": 1");
    let mut world = World::new(&friendly, 1).unwrap();
    tap_attack(&mut world);
    wait_until(&mut world, 30);
    assert!(hits(&world).is_empty());
    assert_eq!(dummy(&world).hp, 50);
}

#[test]
fn buffered_press_cancels_into_the_next_attack() {
    let mut world = world(1);
    tap_attack(&mut world);
    // Pressed on tick 5, during hitstop. The cancel window opens on tick 9.
    wait_until(&mut world, 4);
    tap_attack(&mut world);
    wait_until(&mut world, 8);
    assert_eq!((player(&world).anim, player(&world).frame), (HERO_JAB1, 1));
    wait_until(&mut world, 9);
    assert_eq!((player(&world).anim, player(&world).frame), (HERO_JAB2, 0));
    assert_eq!(player(&world).state, State::Attack as u8);
}

#[test]
fn press_outside_the_window_does_not_cancel() {
    // The last cancellable tick is 14 and the buffer holds a press for 6
    // ticks, so a press on tick 1 (the opening press) is long gone, and a
    // press after the window (tick 15) comes too late for this attack...
    let mut world = world(1);
    tap_attack(&mut world);
    wait_until(&mut world, 14);
    tap_attack(&mut world);
    assert_eq!(world.tick(), 15);
    wait_until(&mut world, 18);
    assert_eq!(player(&world).anim, HERO_JAB1);

    // ...but it is still buffered when the attack ends on tick 19, so it
    // starts a fresh first attack rather than the second one.
    wait_until(&mut world, 19);
    assert_eq!((player(&world).anim, player(&world).frame), (HERO_JAB1, 0));
}

#[test]
fn held_button_does_not_repeat() {
    let mut world = world(1);
    hold(&mut world, ATTACK, 60);
    assert_eq!(hits(&world).len(), 1);
    assert_eq!(player(&world).state, State::Idle as u8);
}

#[test]
fn launcher_throws_the_victim_into_the_air() {
    let mut world = world(1);
    jab_then_launcher(&mut world);

    // Second attack starts on tick 9; 4 startup ticks; it advances the hero
    // 1 on tick 13, when it connects.
    let launcher_hits = hits(&world);
    assert_eq!(launcher_hits.len(), 2);
    assert_eq!(
        launcher_hits[1],
        Event {
            tick: 13,
            kind: EventKind::Hit as u32,
            entity: DUMMY,
            other: HERO,
            value: 15,
            param: 4,
            // Hitbox spans x 111..171, z 20..80; hurtbox x 143..183, z 0..90.
            x: units(157),
            y: units(100),
            z: units(50),
        }
    );
    assert_eq!(player(&world).x, units(101));

    let d = dummy(&world);
    assert_eq!(d.hp, 25);
    assert_eq!(d.state, State::Launched as u8);
    assert_eq!((d.anim, d.z), (DUMMY_LAUNCHED, 0));

    // Frozen for 4 ticks, then it rises 10 on tick 18 and drifts 1 per tick.
    wait_until(&mut world, 17);
    assert_eq!((dummy(&world).x, dummy(&world).z), (units(163), 0));
    wait_until(&mut world, 18);
    assert_eq!((dummy(&world).x, dummy(&world).z), (units(164), units(10)));

    // Same arc as a jump: apex 55, on the ground on the 21st tick (tick 38).
    wait_until(&mut world, 27);
    assert_eq!(dummy(&world).z, units(55));
    wait_until(&mut world, 37);
    assert_eq!(dummy(&world).state, State::Launched as u8);
    assert!(dummy(&world).z > 0);
}

#[test]
fn launched_victim_lands_lies_down_and_gets_up() {
    let mut world = world(1);
    jab_then_launcher(&mut world);
    world.clear_events();

    wait_until(&mut world, 38);
    let d = dummy(&world);
    assert_eq!((d.x, d.z), (units(184), 0));
    assert_eq!(d.state, State::Down as u8);
    assert_eq!((d.anim, d.frame), (DUMMY_DOWN, 0));
    let landed = events_of(&world, EventKind::Landed);
    assert_eq!(landed.len(), 1);
    assert_eq!((landed[0].tick, landed[0].entity), (38, DUMMY));

    // Down for 20 ticks (38-57), getting up for 10 (58-67), idle on 68.
    wait_until(&mut world, 57);
    assert_eq!(dummy(&world).state, State::Down as u8);
    wait_until(&mut world, 58);
    assert_eq!(dummy(&world).state, State::GetUp as u8);
    assert_eq!(dummy(&world).anim, DUMMY_GETUP);
    wait_until(&mut world, 67);
    assert_eq!(dummy(&world).state, State::GetUp as u8);
    wait_until(&mut world, 68);
    assert_eq!(dummy(&world).state, State::Idle as u8);
    assert_eq!(dummy(&world).x, units(184));
}

#[test]
fn victim_is_invulnerable_while_down_and_getting_up() {
    let mut world = world(1);
    jab_then_launcher(&mut world);
    world.clear_events();

    // The dummy lies at x = 184 from tick 38, well inside the jab's reach
    // from x = 102 (hitbox 112..172 against hurtbox 164..204).
    assert_eq!(player(&world).x, units(101));
    wait_until(&mut world, 39);
    tap_attack(&mut world); // active on ticks 43-44: lying down
    wait_until(&mut world, 59);
    tap_attack(&mut world); // active on ticks 63-64: getting up
    wait_until(&mut world, 67);
    assert!(hits(&world).is_empty());

    // Standing again on tick 68, it can be hit as before.
    wait_until(&mut world, 75);
    tap_attack(&mut world);
    wait_until(&mut world, 79);
    assert_eq!(hits(&world).len(), 1);
    assert_eq!(hits(&world)[0].tick, 79);
}

#[test]
fn airborne_victim_can_be_juggled() {
    let mut world = world(1);
    jab_then_launcher(&mut world);
    world.clear_events();

    // The hero recovers on tick 29. A jab pressed then is active on tick 32,
    // when the dummy is at x = 178 and height 45 on its way down.
    wait_until(&mut world, 28);
    assert_eq!(player(&world).state, State::Attack as u8);
    tap_attack(&mut world);
    assert_eq!(player(&world).anim, HERO_JAB1);
    wait_until(&mut world, 31);
    assert_eq!((dummy(&world).x, dummy(&world).z), (units(177), units(49)));
    wait_until(&mut world, 32);

    let juggle = hits(&world);
    assert_eq!(juggle.len(), 1);
    assert_eq!((juggle[0].tick, juggle[0].value), (32, 10));
    let d = dummy(&world);
    assert_eq!(d.hp, 15);
    assert_eq!(d.state, State::Launched as u8);
    assert_eq!((d.x, d.z), (units(178), units(45)));

    // Popped up at 5 per tick after 3 ticks of hitstop, it lands on tick 52
    // instead of tick 38.
    wait_until(&mut world, 36);
    assert_eq!((dummy(&world).x, dummy(&world).z), (units(180), units(50)));
    wait_until(&mut world, 51);
    assert_eq!(dummy(&world).state, State::Launched as u8);
    wait_until(&mut world, 52);
    assert_eq!(dummy(&world).state, State::Down as u8);
    let landed = events_of(&world, EventKind::Landed);
    assert_eq!(landed.len(), 1);
    assert_eq!(landed[0].tick, 52);
}

#[test]
fn hp_stops_at_zero() {
    let mut world = world(1);
    // Each jab takes 19 ticks including hitstop and pushes the dummy back 3,
    // which keeps it in reach for all six.
    for _ in 0..6 {
        tap_attack(&mut world);
        hold(&mut world, 0, 18);
    }
    assert_eq!(hits(&world).len(), 6);
    assert_eq!(dummy(&world).hp, 0);
    assert_eq!(dummy(&world).x, units(178));
}

#[test]
fn hp_regenerates_after_a_quiet_period() {
    let mut world = world(1);
    tap_attack(&mut world);

    // Hit on tick 4, frozen through tick 7; the 300-tick delay is counted
    // in ticks the dummy actually lives through, so it ends on tick 307.
    wait_until(&mut world, 306);
    assert_eq!(dummy(&world).hp, 40);
    wait_until(&mut world, 307);
    assert_eq!(dummy(&world).hp, 50);
}

#[test]
fn attack_pressed_in_the_air_is_buffered_until_landing() {
    // A jump started on tick 1 lands on tick 21; the hero can act again on
    // tick 22, and the buffer keeps a press for 6 ticks.
    let mut in_time = world(1);
    hold(&mut in_time, JUMP, 1);
    wait_until(&mut in_time, 15);
    tap_attack(&mut in_time);
    assert_eq!(in_time.tick(), 16);
    wait_until(&mut in_time, 21);
    assert_eq!(player(&in_time).state, State::Idle as u8);
    wait_until(&mut in_time, 22);
    assert_eq!(player(&in_time).state, State::Attack as u8);

    let mut too_early = world(1);
    hold(&mut too_early, JUMP, 1);
    wait_until(&mut too_early, 14);
    tap_attack(&mut too_early);
    assert_eq!(too_early.tick(), 15);
    wait_until(&mut too_early, 22);
    assert_eq!(player(&too_early).state, State::Idle as u8);
}

#[test]
fn debug_boxes_report_world_space_extents() {
    let mut world = world(1);
    assert_eq!(
        world.debug_boxes(),
        [
            hurt_box(HERO, 80, 120, 0, 90),
            hurt_box(DUMMY, 140, 180, 0, 90),
        ]
    );

    tap_attack(&mut world);
    wait_until(&mut world, 4);
    assert_eq!(
        world.debug_boxes(),
        [
            hurt_box(HERO, 80, 120, 0, 90),
            DebugBox {
                entity: HERO,
                kind: DebugBoxKind::Hit as u32,
                x_min: units(110),
                x_max: units(170),
                z_min: units(40),
                z_max: units(70),
                y: units(100),
                depth: units(20),
            },
            hurt_box(DUMMY, 140, 180, 0, 90),
        ]
    );
}

#[test]
fn boxes_mirror_with_facing_and_follow_height() {
    let mut world = world(1);
    hold(&mut world, ATTACK | LEFT, 1);
    wait_until(&mut world, 4);
    let hit = world
        .debug_boxes()
        .into_iter()
        .find(|b| b.kind == DebugBoxKind::Hit as u32)
        .unwrap();
    // Forward offsets 10..70 become 30..90 when facing left from x = 100.
    assert_eq!((hit.x_min, hit.x_max), (units(30), units(90)));

    wait_until(&mut world, 20);
    hold(&mut world, JUMP, 1);
    let hurt = world.debug_boxes()[0];
    assert_eq!((hurt.z_min, hurt.z_max), (units(10), units(100)));
}

#[test]
fn invulnerable_animation_has_no_hurtbox() {
    let mut world = world(1);
    jab_then_launcher(&mut world);
    wait_until(&mut world, 40);
    assert_eq!(dummy(&world).state, State::Down as u8);
    assert!(world.debug_boxes().iter().all(|b| b.entity != DUMMY));
}

#[test]
fn reload_drops_an_attack_in_progress() {
    let mut world = world(1);
    tap_attack(&mut world);
    wait_until(&mut world, 2);
    assert_eq!(player(&world).state, State::Attack as u8);

    world.reload_data(common::BASIC).unwrap();
    assert_eq!(player(&world).state, State::Idle as u8);
    wait_until(&mut world, 20);
    assert!(hits(&world).is_empty());
}

#[test]
fn reload_refuses_to_remove_a_kind_in_use() {
    let mut world = world(1);
    let renamed = String::from_utf8(common::BASIC.to_vec())
        .unwrap()
        .replace("\"dummy\"", "\"target\"");
    let error = world.reload_data(renamed.as_bytes()).unwrap_err();
    assert!(error.to_string().contains("kind `dummy` is used"));

    // The old data is still in effect.
    tap_attack(&mut world);
    wait_until(&mut world, 4);
    assert_eq!(hits(&world).len(), 1);
}

#[test]
fn reload_caps_hp_to_the_new_maximum() {
    let mut world = world(1);
    world
        .reload_data(&edited("\"max_hp\": 50", "\"max_hp\": 30"))
        .unwrap();
    assert_eq!((dummy(&world).hp, dummy(&world).max_hp), (30, 30));
}

fn hurt_box(entity: u32, x_min: i32, x_max: i32, z_min: i32, z_max: i32) -> DebugBox {
    DebugBox {
        entity,
        kind: DebugBoxKind::Hurt as u32,
        x_min: units(x_min),
        x_max: units(x_max),
        z_min: units(z_min),
        z_max: units(z_max),
        y: units(100),
        depth: 0,
    }
}
