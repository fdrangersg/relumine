//! Data tables: JSON in, validated fixed-point data out.
//!
//! JSON values are whole numbers so that no float ever enters the simulation:
//!
//! - distances, positions and box extents: world units (one unit is one
//!   pixel at the reference resolution),
//! - speeds: units per second,
//! - accelerations: units per second squared,
//! - durations: ticks (1/60 s).
//!
//! They are converted to per-tick fixed-point values here, once, at load.
//! Names are resolved to indices at the same time, so the simulation never
//! looks anything up by string.
//!
//! # Schema (format_version 2)
//!
//! - `rules.input_buffer`: how many ticks an attack press stays valid after
//!   the tick it was pressed on.
//! - `player_kind`: name of the kind the player controls.
//! - `room`: `width` and `depth` of the walkable area, the `player_spawn`
//!   point, and `spawns` of other entities.
//! - `kinds`: entity archetypes. Each has a `hurtbox`, movement tuning, and
//!   the animation used for each state. `ground_attack` names the animation
//!   started by pressing attack on the ground. `regen_delay`, when non-zero,
//!   restores full hp after that many ticks without being hit.
//! - `animations`: lists of frames. A frame lasts `ticks`, may carry a
//!   `hitbox` (active attack frame), may be a `cancel` frame (a buffered
//!   attack press switches to the animation's `cancel_into`), and may
//!   `advance` the entity forward. `attack` names the attack a hitbox deals;
//!   `invulnerable` removes the hurtbox for the whole animation.
//! - `attacks`: what a hit does. `hitstop` freezes both sides; `hitstun` is
//!   how long a grounded victim stays in `Hurt` after that; `knockback` is
//!   the horizontal speed given to the victim; `launch` (if non-zero) throws
//!   a grounded victim into the air; `air_launch` is the vertical speed given
//!   to a victim that is already airborne (defaults to `launch`); `depth` is
//!   how far apart in Y attacker and victim may be.
//!
//! Boxes are relative to the entity's ground point and its facing: `x` is the
//! forward offset of the near edge, `z` the height of the bottom edge, `w`
//! and `h` the size.

use serde::Deserialize;

use crate::types::Facing;
use crate::{DATA_FORMAT_VERSION, Fx, SimError, TICKS_PER_SECOND};

const MAX_FRAME_TICKS: i32 = 600;
const MAX_STATE_TICKS: i32 = 600;
const MAX_HITSTOP_TICKS: i32 = 120;
const MAX_INPUT_BUFFER_TICKS: i32 = 60;
const MAX_REGEN_DELAY_TICKS: i32 = 36_000;
const MAX_HP: i32 = 1_000_000_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawGameData {
    format_version: u32,
    rules: RawRules,
    player_kind: String,
    room: RawRoom,
    kinds: Vec<RawKind>,
    animations: Vec<RawAnimation>,
    attacks: Vec<RawAttack>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRules {
    input_buffer: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRoom {
    width: i32,
    depth: i32,
    player_spawn: RawPoint,
    #[serde(default)]
    spawns: Vec<RawSpawn>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPoint {
    x: i32,
    y: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSpawn {
    kind: String,
    x: i32,
    y: i32,
    #[serde(default)]
    facing: RawFacing,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawFacing {
    #[default]
    Right,
    Left,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawKind {
    name: String,
    id: u16,
    team: u8,
    max_hp: i32,
    #[serde(default)]
    regen_delay: i32,
    #[serde(default)]
    walk_speed_x: i32,
    #[serde(default)]
    walk_speed_y: i32,
    #[serde(default)]
    jump_speed: i32,
    gravity: i32,
    friction: i32,
    hurtbox: RawBox,
    animations: RawKindAnimations,
    #[serde(default)]
    ground_attack: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawKindAnimations {
    idle: String,
    walk: String,
    jump: String,
    hurt: String,
    launched: String,
    down: String,
    getup: String,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBox {
    x: i32,
    z: i32,
    w: i32,
    h: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAnimation {
    name: String,
    id: u16,
    #[serde(default, rename = "loop")]
    looping: bool,
    #[serde(default)]
    invulnerable: bool,
    #[serde(default)]
    attack: Option<String>,
    #[serde(default)]
    cancel_into: Option<String>,
    frames: Vec<RawFrame>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFrame {
    ticks: i32,
    #[serde(default)]
    hitbox: Option<RawBox>,
    #[serde(default)]
    cancel: bool,
    #[serde(default)]
    advance: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAttack {
    name: String,
    damage: i32,
    depth: i32,
    hitstop: i32,
    hitstun: i32,
    knockback: i32,
    #[serde(default)]
    launch: i32,
    #[serde(default)]
    air_launch: Option<i32>,
}

pub(crate) struct GameData {
    pub(crate) rules: Rules,
    pub(crate) room: Room,
    /// Index into `kinds`.
    pub(crate) player_kind: usize,
    pub(crate) kinds: Vec<Kind>,
    pub(crate) anims: Vec<Anim>,
    pub(crate) attacks: Vec<Attack>,
}

pub(crate) struct Rules {
    pub(crate) input_buffer: u16,
}

/// Walkable area: `0..=width` on X and `0..=depth` on Y.
pub(crate) struct Room {
    pub(crate) width: Fx,
    pub(crate) depth: Fx,
    pub(crate) player_spawn: (Fx, Fx),
    pub(crate) spawns: Vec<Spawn>,
}

pub(crate) struct Spawn {
    /// Index into `GameData::kinds`.
    pub(crate) kind: usize,
    pub(crate) x: Fx,
    pub(crate) y: Fx,
    pub(crate) facing: Facing,
}

/// Speeds are per tick, accelerations per tick squared.
pub(crate) struct Kind {
    pub(crate) name: String,
    pub(crate) id: u16,
    pub(crate) team: u8,
    pub(crate) max_hp: i32,
    /// Ticks without being hit before hp is restored; 0 disables.
    pub(crate) regen_delay: u32,
    pub(crate) walk_speed_x: Fx,
    pub(crate) walk_speed_y: Fx,
    /// Zero means the kind cannot jump.
    pub(crate) jump_speed: Fx,
    pub(crate) gravity: Fx,
    pub(crate) friction: Fx,
    pub(crate) hurtbox: BoxShape,
    pub(crate) anims: KindAnims,
    /// Index into `GameData::anims`.
    pub(crate) ground_attack: Option<usize>,
}

/// Indices into `GameData::anims`.
pub(crate) struct KindAnims {
    pub(crate) idle: usize,
    pub(crate) walk: usize,
    pub(crate) jump: usize,
    pub(crate) hurt: usize,
    pub(crate) launched: usize,
    pub(crate) down: usize,
    pub(crate) getup: usize,
}

/// A box relative to an entity's ground point, in facing-forward space.
#[derive(Clone, Copy)]
pub(crate) struct BoxShape {
    pub(crate) x: Fx,
    pub(crate) z: Fx,
    pub(crate) w: Fx,
    pub(crate) h: Fx,
}

pub(crate) struct Anim {
    pub(crate) id: u16,
    pub(crate) looping: bool,
    pub(crate) invulnerable: bool,
    /// Index into `GameData::attacks`.
    pub(crate) attack: Option<usize>,
    /// Index into `GameData::anims`.
    pub(crate) cancel_into: Option<usize>,
    pub(crate) frames: Vec<Frame>,
}

pub(crate) struct Frame {
    pub(crate) ticks: u16,
    pub(crate) hitbox: Option<BoxShape>,
    pub(crate) cancel: bool,
    /// Forward movement per tick while this frame shows.
    pub(crate) advance: Fx,
}

pub(crate) struct Attack {
    pub(crate) damage: i32,
    pub(crate) depth: Fx,
    pub(crate) hitstop: u16,
    pub(crate) hitstun: u16,
    pub(crate) knockback: Fx,
    pub(crate) launch: Fx,
    pub(crate) air_launch: Fx,
}

impl GameData {
    pub(crate) fn parse(bytes: &[u8]) -> Result<GameData, SimError> {
        let raw: RawGameData =
            serde_json::from_slice(bytes).map_err(|err| SimError::InvalidData(err.to_string()))?;

        if raw.format_version != DATA_FORMAT_VERSION {
            return invalid(format!(
                "format_version must be {DATA_FORMAT_VERSION}, got {}",
                raw.format_version
            ));
        }

        check(
            "rules.input_buffer",
            raw.rules.input_buffer,
            0,
            MAX_INPUT_BUFFER_TICKS,
        )?;

        let attack_names = unique_names("attacks", raw.attacks.iter().map(|a| a.name.as_str()))?;
        let anim_names =
            unique_names("animations", raw.animations.iter().map(|a| a.name.as_str()))?;
        let kind_names = unique_names("kinds", raw.kinds.iter().map(|k| k.name.as_str()))?;
        unique_ids("animations", raw.animations.iter().map(|a| a.id))?;
        unique_ids("kinds", raw.kinds.iter().map(|k| k.id))?;

        let attacks = raw
            .attacks
            .iter()
            .map(parse_attack)
            .collect::<Result<Vec<_>, _>>()?;
        let anims = raw
            .animations
            .iter()
            .map(|anim| parse_anim(anim, &anim_names, &attack_names))
            .collect::<Result<Vec<_>, _>>()?;
        for (raw_anim, anim) in raw.animations.iter().zip(&anims) {
            if let Some(next) = anim.cancel_into {
                require_finite(
                    &anims,
                    next,
                    &format!("animations[{}].cancel_into", raw_anim.name),
                )?;
            }
        }
        let kinds = raw
            .kinds
            .iter()
            .map(|kind| parse_kind(kind, &anim_names, &anims))
            .collect::<Result<Vec<_>, _>>()?;

        let room = parse_room(&raw.room, &kind_names)?;
        let player_kind = resolve("player_kind", &raw.player_kind, &kind_names, "kind")?;

        Ok(GameData {
            rules: Rules {
                input_buffer: raw.rules.input_buffer as u16,
            },
            room,
            player_kind,
            kinds,
            anims,
            attacks,
        })
    }
}

fn parse_room(raw: &RawRoom, kind_names: &[&str]) -> Result<Room, SimError> {
    check("room.width", raw.width, 1, Fx::MAX_INT)?;
    check("room.depth", raw.depth, 1, Fx::MAX_INT)?;
    check("room.player_spawn.x", raw.player_spawn.x, 0, raw.width)?;
    check("room.player_spawn.y", raw.player_spawn.y, 0, raw.depth)?;

    let mut spawns = Vec::with_capacity(raw.spawns.len());
    for (index, spawn) in raw.spawns.iter().enumerate() {
        let path = format!("room.spawns[{index}]");
        check(&format!("{path}.x"), spawn.x, 0, raw.width)?;
        check(&format!("{path}.y"), spawn.y, 0, raw.depth)?;
        spawns.push(Spawn {
            kind: resolve(&format!("{path}.kind"), &spawn.kind, kind_names, "kind")?,
            x: Fx::from_int(spawn.x),
            y: Fx::from_int(spawn.y),
            facing: match spawn.facing {
                RawFacing::Right => Facing::Right,
                RawFacing::Left => Facing::Left,
            },
        });
    }

    Ok(Room {
        width: Fx::from_int(raw.width),
        depth: Fx::from_int(raw.depth),
        player_spawn: (
            Fx::from_int(raw.player_spawn.x),
            Fx::from_int(raw.player_spawn.y),
        ),
        spawns,
    })
}

fn parse_attack(raw: &RawAttack) -> Result<Attack, SimError> {
    let path = format!("attacks[{}]", raw.name);
    let field = |name: &str| format!("{path}.{name}");
    check(&field("damage"), raw.damage, 0, MAX_HP)?;
    check(&field("depth"), raw.depth, 0, Fx::MAX_INT)?;
    check(&field("hitstop"), raw.hitstop, 0, MAX_HITSTOP_TICKS)?;
    check(&field("hitstun"), raw.hitstun, 1, MAX_STATE_TICKS)?;
    check(&field("knockback"), raw.knockback, 0, Fx::MAX_INT)?;
    check(&field("launch"), raw.launch, 0, Fx::MAX_INT)?;
    let air_launch = raw.air_launch.unwrap_or(raw.launch);
    check(&field("air_launch"), air_launch, 0, Fx::MAX_INT)?;

    Ok(Attack {
        damage: raw.damage,
        depth: Fx::from_int(raw.depth),
        hitstop: raw.hitstop as u16,
        hitstun: raw.hitstun as u16,
        knockback: per_tick(raw.knockback),
        launch: per_tick(raw.launch),
        air_launch: per_tick(air_launch),
    })
}

fn parse_anim(
    raw: &RawAnimation,
    anim_names: &[&str],
    attack_names: &[&str],
) -> Result<Anim, SimError> {
    let path = format!("animations[{}]", raw.name);

    let attack = match &raw.attack {
        Some(name) => Some(resolve(
            &format!("{path}.attack"),
            name,
            attack_names,
            "attack",
        )?),
        None => None,
    };
    let cancel_into = match &raw.cancel_into {
        Some(name) => Some(resolve(
            &format!("{path}.cancel_into"),
            name,
            anim_names,
            "animation",
        )?),
        None => None,
    };

    if raw.frames.is_empty() {
        return invalid(format!("{path}.frames must not be empty"));
    }
    if raw.frames.len() > u16::MAX as usize {
        return invalid(format!("{path}.frames has too many entries"));
    }

    let mut frames = Vec::with_capacity(raw.frames.len());
    for (index, frame) in raw.frames.iter().enumerate() {
        let frame_path = format!("{path}.frames[{index}]");
        check(
            &format!("{frame_path}.ticks"),
            frame.ticks,
            1,
            MAX_FRAME_TICKS,
        )?;
        check(
            &format!("{frame_path}.advance"),
            frame.advance,
            -Fx::MAX_INT,
            Fx::MAX_INT,
        )?;
        let hitbox = match &frame.hitbox {
            Some(shape) => {
                if attack.is_none() {
                    return invalid(format!(
                        "{frame_path}.hitbox needs the animation to name an `attack`"
                    ));
                }
                Some(parse_box(&format!("{frame_path}.hitbox"), shape)?)
            }
            None => None,
        };
        if frame.cancel && cancel_into.is_none() {
            return invalid(format!(
                "{frame_path}.cancel needs the animation to name a `cancel_into`"
            ));
        }
        frames.push(Frame {
            ticks: frame.ticks as u16,
            hitbox,
            cancel: frame.cancel,
            advance: per_tick(frame.advance),
        });
    }

    Ok(Anim {
        id: raw.id,
        looping: raw.looping,
        invulnerable: raw.invulnerable,
        attack,
        cancel_into,
        frames,
    })
}

fn parse_kind(raw: &RawKind, anim_names: &[&str], anims: &[Anim]) -> Result<Kind, SimError> {
    let path = format!("kinds[{}]", raw.name);
    let field = |name: &str| format!("{path}.{name}");
    check(&field("max_hp"), raw.max_hp, 1, MAX_HP)?;
    check(
        &field("regen_delay"),
        raw.regen_delay,
        0,
        MAX_REGEN_DELAY_TICKS,
    )?;
    check(&field("walk_speed_x"), raw.walk_speed_x, 0, Fx::MAX_INT)?;
    check(&field("walk_speed_y"), raw.walk_speed_y, 0, Fx::MAX_INT)?;
    check(&field("jump_speed"), raw.jump_speed, 0, Fx::MAX_INT)?;
    check(&field("gravity"), raw.gravity, 1, Fx::MAX_INT)?;
    check(&field("friction"), raw.friction, 0, Fx::MAX_INT)?;

    let anim = |state: &str, name: &str| {
        resolve(
            &format!("{path}.animations.{state}"),
            name,
            anim_names,
            "animation",
        )
    };
    let kind_anims = KindAnims {
        idle: anim("idle", &raw.animations.idle)?,
        walk: anim("walk", &raw.animations.walk)?,
        jump: anim("jump", &raw.animations.jump)?,
        hurt: anim("hurt", &raw.animations.hurt)?,
        launched: anim("launched", &raw.animations.launched)?,
        down: anim("down", &raw.animations.down)?,
        getup: anim("getup", &raw.animations.getup)?,
    };
    // These states end when their animation does, so it has to end.
    require_finite(anims, kind_anims.down, &field("animations.down"))?;
    require_finite(anims, kind_anims.getup, &field("animations.getup"))?;

    let ground_attack = match &raw.ground_attack {
        Some(name) => {
            let index = resolve(&field("ground_attack"), name, anim_names, "animation")?;
            require_finite(anims, index, &field("ground_attack"))?;
            Some(index)
        }
        None => None,
    };

    Ok(Kind {
        name: raw.name.clone(),
        id: raw.id,
        team: raw.team,
        max_hp: raw.max_hp,
        regen_delay: raw.regen_delay as u32,
        walk_speed_x: per_tick(raw.walk_speed_x),
        walk_speed_y: per_tick(raw.walk_speed_y),
        jump_speed: per_tick(raw.jump_speed),
        gravity: per_tick_squared(raw.gravity),
        friction: per_tick_squared(raw.friction),
        hurtbox: parse_box(&field("hurtbox"), &raw.hurtbox)?,
        anims: kind_anims,
        ground_attack,
    })
}

fn parse_box(path: &str, raw: &RawBox) -> Result<BoxShape, SimError> {
    check(&format!("{path}.x"), raw.x, -Fx::MAX_INT, Fx::MAX_INT)?;
    check(&format!("{path}.z"), raw.z, -Fx::MAX_INT, Fx::MAX_INT)?;
    check(&format!("{path}.w"), raw.w, 1, Fx::MAX_INT)?;
    check(&format!("{path}.h"), raw.h, 1, Fx::MAX_INT)?;
    Ok(BoxShape {
        x: Fx::from_int(raw.x),
        z: Fx::from_int(raw.z),
        w: Fx::from_int(raw.w),
        h: Fx::from_int(raw.h),
    })
}

fn per_tick(units_per_second: i32) -> Fx {
    Fx::from_ratio(units_per_second, TICKS_PER_SECOND)
}

fn per_tick_squared(units_per_second_squared: i32) -> Fx {
    Fx::from_ratio(
        units_per_second_squared,
        TICKS_PER_SECOND * TICKS_PER_SECOND,
    )
}

fn invalid<T>(message: String) -> Result<T, SimError> {
    Err(SimError::InvalidData(message))
}

fn check(field: &str, value: i32, min: i32, max: i32) -> Result<(), SimError> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        invalid(format!("{field} must be in {min}..={max}, got {value}"))
    }
}

/// Collects the names of a table in order, rejecting duplicates.
fn unique_names<'a>(
    table: &str,
    names: impl Iterator<Item = &'a str>,
) -> Result<Vec<&'a str>, SimError> {
    let mut seen: Vec<&str> = Vec::new();
    for name in names {
        if name.is_empty() {
            return invalid(format!("{table} contains an entry with an empty name"));
        }
        if seen.contains(&name) {
            return invalid(format!("{table} contains the name `{name}` more than once"));
        }
        seen.push(name);
    }
    Ok(seen)
}

fn unique_ids(table: &str, ids: impl Iterator<Item = u16>) -> Result<(), SimError> {
    let mut seen = Vec::new();
    for id in ids {
        if seen.contains(&id) {
            return invalid(format!("{table} contains the id {id} more than once"));
        }
        seen.push(id);
    }
    Ok(())
}

/// Index of `name` in `names`, or an error naming the referring field.
fn resolve(field: &str, name: &str, names: &[&str], what: &str) -> Result<usize, SimError> {
    match names.iter().position(|candidate| *candidate == name) {
        Some(index) => Ok(index),
        None => invalid(format!("{field} refers to unknown {what} `{name}`")),
    }
}

fn require_finite(anims: &[Anim], index: usize, field: &str) -> Result<(), SimError> {
    if anims[index].looping {
        invalid(format!("{field} must not refer to a looping animation"))
    } else {
        Ok(())
    }
}
