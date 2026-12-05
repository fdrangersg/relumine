mod common;

use common::edited;
use sim::{SimError, World};

/// The shipped data table must always load.
#[test]
fn game_data_loads() {
    let bytes = include_bytes!("../../../data/game.json");
    World::new(bytes, 0).expect("data/game.json is valid");
}

#[test]
fn rejects_malformed_json() {
    assert_invalid(b"{ not json", "");
    assert_invalid(b"", "");
}

#[test]
fn rejects_other_format_versions() {
    assert_invalid(
        &edited("\"format_version\": 2", "\"format_version\": 1"),
        "format_version",
    );
}

#[test]
fn rejects_unknown_fields() {
    assert_invalid(
        &edited(
            "\"input_buffer\": 6",
            "\"input_buffer\": 6, \"input_bufer\": 1",
        ),
        "input_bufer",
    );
    assert_invalid(
        &edited("\"damage\": 10", "\"damage\": 10, \"dammage\": 1"),
        "dammage",
    );
}

#[test]
fn rejects_missing_fields() {
    assert_invalid(&edited("\"hitstun\": 12, ", ""), "hitstun");
}

#[test]
fn rejects_fractional_numbers() {
    assert_invalid(
        &edited("\"walk_speed_x\": 240", "\"walk_speed_x\": 240.5"),
        "",
    );
}

#[test]
fn rejects_out_of_range_values() {
    assert_invalid(&edited("\"width\": 1000", "\"width\": 0"), "room.width");
    assert_invalid(&edited("\"width\": 1000", "\"width\": 40000"), "room.width");
    assert_invalid(
        &edited("\"gravity\": 3600", "\"gravity\": 0"),
        "kinds[hero].gravity",
    );
    assert_invalid(
        &edited("\"jump_speed\": 600", "\"jump_speed\": -1"),
        "kinds[hero].jump_speed",
    );
    assert_invalid(
        &edited("\"max_hp\": 50", "\"max_hp\": 0"),
        "kinds[dummy].max_hp",
    );
    assert_invalid(
        &edited("\"input_buffer\": 6", "\"input_buffer\": 61"),
        "rules.input_buffer",
    );
    assert_invalid(
        &edited("\"hitstop\": 3", "\"hitstop\": 121"),
        "attacks[jab].hitstop",
    );
    assert_invalid(
        &edited("\"hitstun\": 12", "\"hitstun\": 0"),
        "attacks[jab].hitstun",
    );
    assert_invalid(
        &edited("{ \"ticks\": 3 }", "{ \"ticks\": 0 }"),
        "animations[hero_jab1].frames[0].ticks",
    );
    assert_invalid(
        &edited("\"w\": 60, \"h\": 30", "\"w\": 0, \"h\": 30"),
        "animations[hero_jab1].frames[1].hitbox.w",
    );
}

#[test]
fn rejects_spawns_outside_room() {
    assert_invalid(
        &edited(
            "\"player_spawn\": { \"x\": 100",
            "\"player_spawn\": { \"x\": 1001",
        ),
        "room.player_spawn.x",
    );
    assert_invalid(
        &edited("\"x\": 160, \"y\": 100", "\"x\": 160, \"y\": -1"),
        "room.spawns[0].y",
    );
}

#[test]
fn rejects_unknown_references() {
    assert_invalid(
        &edited("\"player_kind\": \"hero\"", "\"player_kind\": \"heroo\""),
        "player_kind refers to unknown kind `heroo`",
    );
    assert_invalid(
        &edited("\"kind\": \"dummy\"", "\"kind\": \"dumy\""),
        "room.spawns[0].kind refers to unknown kind `dumy`",
    );
    assert_invalid(
        &edited("\"hurt\": \"hero_hurt\"", "\"hurt\": \"hero_ouch\""),
        "kinds[hero].animations.hurt refers to unknown animation `hero_ouch`",
    );
    assert_invalid(
        &edited(
            "\"ground_attack\": \"hero_jab1\"",
            "\"ground_attack\": \"hero_jab9\"",
        ),
        "kinds[hero].ground_attack refers to unknown animation `hero_jab9`",
    );
    assert_invalid(
        &edited("\"attack\": \"jab\"", "\"attack\": \"jabb\""),
        "animations[hero_jab1].attack refers to unknown attack `jabb`",
    );
    assert_invalid(
        &edited(
            "\"cancel_into\": \"hero_jab2\"",
            "\"cancel_into\": \"hero_jab3\"",
        ),
        "animations[hero_jab1].cancel_into refers to unknown animation `hero_jab3`",
    );
}

#[test]
fn rejects_duplicate_names_and_ids() {
    assert_invalid(
        &edited("\"name\": \"dummy_hurt\"", "\"name\": \"dummy_idle\""),
        "animations contains the name `dummy_idle` more than once",
    );
    assert_invalid(
        &edited(
            "\"name\": \"dummy_hurt\", \"id\": 21",
            "\"name\": \"dummy_hurt\", \"id\": 20",
        ),
        "animations contains the id 20 more than once",
    );
    assert_invalid(
        &edited("\"name\": \"launcher\"", "\"name\": \"jab\""),
        "attacks contains the name `jab` more than once",
    );
    assert_invalid(
        &edited(
            "\"name\": \"dummy\",\n      \"id\": 2",
            "\"name\": \"dummy\",\n      \"id\": 1",
        ),
        "kinds contains the id 1 more than once",
    );
}

#[test]
fn rejects_inconsistent_frame_data() {
    // A hitbox with no attack to deal.
    assert_invalid(
        &edited("\"attack\": \"jab\",", ""),
        "animations[hero_jab1].frames[1].hitbox needs the animation to name an `attack`",
    );
    // A cancel frame with nothing to cancel into.
    assert_invalid(
        &edited("\"cancel_into\": \"hero_jab2\",", ""),
        "animations[hero_jab1].frames[2].cancel needs the animation to name a `cancel_into`",
    );
    assert_invalid(
        &edited(
            "\"name\": \"hero_jump\", \"id\": 3, \"frames\": [{ \"ticks\": 4 }, { \"ticks\": 4 }]",
            "\"name\": \"hero_jump\", \"id\": 3, \"frames\": []",
        ),
        "animations[hero_jump].frames must not be empty",
    );
}

#[test]
fn rejects_looping_animations_where_the_state_must_end() {
    assert_invalid(
        &edited(
            "\"name\": \"hero_down\", \"id\": 6,",
            "\"name\": \"hero_down\", \"id\": 6, \"loop\": true,",
        ),
        "kinds[hero].animations.down must not refer to a looping animation",
    );
    assert_invalid(
        &edited(
            "\"name\": \"dummy_getup\", \"id\": 24,",
            "\"name\": \"dummy_getup\", \"id\": 24, \"loop\": true,",
        ),
        "kinds[dummy].animations.getup must not refer to a looping animation",
    );
    assert_invalid(
        &edited(
            "\"name\": \"hero_jab1\",\n      \"id\": 10,",
            "\"name\": \"hero_jab1\",\n      \"id\": 10,\n      \"loop\": true,",
        ),
        "kinds[hero].ground_attack must not refer to a looping animation",
    );
    assert_invalid(
        &edited(
            "\"name\": \"hero_jab2\",\n      \"id\": 11,",
            "\"name\": \"hero_jab2\",\n      \"id\": 11,\n      \"loop\": true,",
        ),
        "animations[hero_jab1].cancel_into must not refer to a looping animation",
    );
}

fn assert_invalid(bytes: &[u8], expected_in_message: &str) {
    match World::new(bytes, 0) {
        Err(SimError::InvalidData(message)) => assert!(
            message.contains(expected_in_message),
            "message {message:?} does not mention {expected_in_message:?}"
        ),
        Ok(_) => panic!("data was accepted but should have been rejected"),
    }
}
