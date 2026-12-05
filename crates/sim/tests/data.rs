mod common;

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
fn rejects_unknown_format_version() {
    assert_invalid(
        &edit("\"format_version\": 1", "\"format_version\": 2"),
        "format_version",
    );
}

#[test]
fn rejects_unknown_fields() {
    assert_invalid(
        &edit("\"gravity\": 3600", "\"gravity\": 3600, \"gravty\": 1"),
        "gravty",
    );
}

#[test]
fn rejects_missing_fields() {
    assert_invalid(&edit("\"jump_speed\": 600,", ""), "jump_speed");
}

#[test]
fn rejects_fractional_numbers() {
    assert_invalid(
        &edit("\"walk_speed_x\": 240", "\"walk_speed_x\": 240.5"),
        "",
    );
}

#[test]
fn rejects_out_of_range_values() {
    assert_invalid(&edit("\"width\": 1000", "\"width\": 0"), "room.width");
    assert_invalid(&edit("\"width\": 1000", "\"width\": 40000"), "room.width");
    assert_invalid(
        &edit("\"gravity\": 3600", "\"gravity\": 0"),
        "player.gravity",
    );
    assert_invalid(
        &edit("\"jump_speed\": 600", "\"jump_speed\": -1"),
        "player.jump_speed",
    );
    assert_invalid(
        &edit("\"walk_speed_y\": 120", "\"walk_speed_y\": -5"),
        "player.walk_speed_y",
    );
}

#[test]
fn rejects_spawn_outside_room() {
    assert_invalid(
        &edit("\"spawn_x\": 100", "\"spawn_x\": 1001"),
        "player.spawn_x",
    );
    assert_invalid(
        &edit("\"spawn_y\": 100", "\"spawn_y\": -1"),
        "player.spawn_y",
    );
}

/// The fixture with one textual substitution applied.
fn edit(from: &str, to: &str) -> Vec<u8> {
    let text = std::str::from_utf8(common::BASIC).unwrap();
    assert!(text.contains(from), "fixture no longer contains {from:?}");
    text.replacen(from, to, 1).into_bytes()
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
