//! Data tables: JSON in, validated fixed-point tuning out.
//!
//! JSON values are whole numbers so that no float ever enters the simulation:
//!
//! - distances and positions: world units (one unit is one pixel at the
//!   reference resolution),
//! - speeds: units per second,
//! - accelerations: units per second squared.
//!
//! They are converted to per-tick fixed-point values here, once, at load.

use serde::Deserialize;

use crate::{DATA_FORMAT_VERSION, Fx, SimError, TICKS_PER_SECOND};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawGameData {
    format_version: u32,
    room: RawRoom,
    player: RawPlayer,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRoom {
    width: i32,
    depth: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPlayer {
    spawn_x: i32,
    spawn_y: i32,
    walk_speed_x: i32,
    walk_speed_y: i32,
    jump_speed: i32,
    gravity: i32,
}

pub(crate) struct GameData {
    pub(crate) room: Room,
    pub(crate) player: PlayerTuning,
}

/// Walkable area: `0..=width` on X and `0..=depth` on Y.
pub(crate) struct Room {
    pub(crate) width: Fx,
    pub(crate) depth: Fx,
}

/// Speeds are per tick, gravity is per tick squared.
pub(crate) struct PlayerTuning {
    pub(crate) spawn_x: Fx,
    pub(crate) spawn_y: Fx,
    pub(crate) walk_speed_x: Fx,
    pub(crate) walk_speed_y: Fx,
    pub(crate) jump_speed: Fx,
    pub(crate) gravity: Fx,
}

impl GameData {
    pub(crate) fn parse(bytes: &[u8]) -> Result<GameData, SimError> {
        let raw: RawGameData =
            serde_json::from_slice(bytes).map_err(|err| SimError::InvalidData(err.to_string()))?;

        if raw.format_version != DATA_FORMAT_VERSION {
            return Err(SimError::InvalidData(format!(
                "format_version must be {DATA_FORMAT_VERSION}, got {}",
                raw.format_version
            )));
        }

        let RawRoom { width, depth } = raw.room;
        check("room.width", width, 1, Fx::MAX_INT)?;
        check("room.depth", depth, 1, Fx::MAX_INT)?;

        let player = raw.player;
        check("player.spawn_x", player.spawn_x, 0, width)?;
        check("player.spawn_y", player.spawn_y, 0, depth)?;
        check("player.walk_speed_x", player.walk_speed_x, 0, Fx::MAX_INT)?;
        check("player.walk_speed_y", player.walk_speed_y, 0, Fx::MAX_INT)?;
        check("player.jump_speed", player.jump_speed, 1, Fx::MAX_INT)?;
        check("player.gravity", player.gravity, 1, Fx::MAX_INT)?;

        Ok(GameData {
            room: Room {
                width: Fx::from_int(width),
                depth: Fx::from_int(depth),
            },
            player: PlayerTuning {
                spawn_x: Fx::from_int(player.spawn_x),
                spawn_y: Fx::from_int(player.spawn_y),
                walk_speed_x: per_tick(player.walk_speed_x),
                walk_speed_y: per_tick(player.walk_speed_y),
                jump_speed: per_tick(player.jump_speed),
                gravity: Fx::from_ratio(player.gravity, TICKS_PER_SECOND * TICKS_PER_SECOND),
            },
        })
    }
}

fn per_tick(units_per_second: i32) -> Fx {
    Fx::from_ratio(units_per_second, TICKS_PER_SECOND)
}

fn check(field: &str, value: i32, min: i32, max: i32) -> Result<(), SimError> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(SimError::InvalidData(format!(
            "{field} must be in {min}..={max}, got {value}"
        )))
    }
}
