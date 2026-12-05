use crate::data::GameData;
use crate::hash::StateHasher;
use crate::{Fx, Rng, SimError};

/// Button bits for [`PlayerInput::buttons`].
pub mod buttons {
    pub const LEFT: u32 = 1 << 0;
    pub const RIGHT: u32 = 1 << 1;
    /// Walk away from the camera (+Y).
    pub const UP: u32 = 1 << 2;
    /// Walk toward the camera (-Y).
    pub const DOWN: u32 = 1 << 3;
    pub const JUMP: u32 = 1 << 4;
}

/// Buttons held by one player during one tick.
///
/// `#[repr(C)]`: this layout is part of the FFI contract with the client.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerInput {
    pub buttons: u32,
}

#[repr(i8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    Left = -1,
    Right = 1,
}

/// Coarse action state. Until animation data exists, the client picks the
/// sprite animation from this and `action_tick`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Idle = 0,
    Walk = 1,
    Jump = 2,
}

/// Everything the presentation layer needs to draw one entity.
///
/// `#[repr(C)]`: this layout is part of the FFI contract with the client.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntitySnapshot {
    pub id: u32,
    /// Position as raw Q16.16 (see [`Fx::raw`]).
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// A [`Facing`] value.
    pub facing: i8,
    /// An [`Action`] value.
    pub action: u8,
    /// Ticks spent in the current action, saturating at `u16::MAX`.
    pub action_tick: u16,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Jumped = 1,
    Landed = 2,
}

/// One-shot occurrence for the presentation layer (effects, sounds).
///
/// `#[repr(C)]`: this layout is part of the FFI contract with the client.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    /// Tick on which the event happened.
    pub tick: u32,
    /// An [`EventKind`] value.
    pub kind: u32,
    /// Id of the entity the event is about.
    pub entity: u32,
}

struct Entity {
    id: u32,
    /// Index into the `inputs` slice passed to [`World::step`].
    slot: u8,
    x: Fx,
    y: Fx,
    z: Fx,
    vz: Fx,
    facing: Facing,
    action: Action,
    action_tick: u32,
    prev_buttons: u32,
}

pub struct World {
    data: GameData,
    tick: u32,
    rng: Rng,
    next_entity_id: u32,
    /// Kept sorted by id; ids are handed out in increasing order.
    entities: Vec<Entity>,
    events: Vec<Event>,
}

impl World {
    /// Builds a world from JSON data bytes and a random seed, with one player
    /// (input slot 0) at the spawn point.
    pub fn new(data: &[u8], seed: u64) -> Result<World, SimError> {
        let data = GameData::parse(data)?;
        let mut world = World {
            data,
            tick: 0,
            rng: Rng::new(seed),
            next_entity_id: 1,
            entities: Vec::new(),
            events: Vec::new(),
        };
        world.spawn_player(0);
        Ok(world)
    }

    /// Replaces the tuning data without touching entity state, for live
    /// tuning. On error the previous data stays in effect.
    pub fn reload_data(&mut self, data: &[u8]) -> Result<(), SimError> {
        self.data = GameData::parse(data)?;
        Ok(())
    }

    /// Number of ticks simulated so far.
    pub fn tick(&self) -> u32 {
        self.tick
    }

    /// Advances one tick. `inputs[slot]` is the input of the player in that
    /// slot; a missing entry means no buttons held.
    pub fn step(&mut self, inputs: &[PlayerInput]) {
        self.tick += 1;
        for entity in &mut self.entities {
            let input = inputs
                .get(entity.slot as usize)
                .copied()
                .unwrap_or_default();
            step_player(entity, input, &self.data, self.tick, &mut self.events);
        }
    }

    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    /// Snapshots of all entities, in id order.
    pub fn snapshots(&self) -> impl Iterator<Item = EntitySnapshot> + '_ {
        self.entities.iter().map(|entity| EntitySnapshot {
            id: entity.id,
            x: entity.x.raw(),
            y: entity.y.raw(),
            z: entity.z.raw(),
            facing: entity.facing as i8,
            action: entity.action as u8,
            action_tick: entity.action_tick.min(u16::MAX as u32) as u16,
        })
    }

    /// Events produced since the last [`World::clear_events`], oldest first.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    /// Hash of the full gameplay state, for replay tests and (later)
    /// desync detection. Pending events are output, not state, and are
    /// excluded.
    pub fn state_hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        hasher.u32(self.tick);
        hasher.u64(self.rng.state());
        hasher.u32(self.next_entity_id);
        hasher.u32(self.entities.len() as u32);
        for entity in &self.entities {
            hasher.u32(entity.id);
            hasher.u8(entity.slot);
            hasher.i32(entity.x.raw());
            hasher.i32(entity.y.raw());
            hasher.i32(entity.z.raw());
            hasher.i32(entity.vz.raw());
            hasher.u8(entity.facing as i8 as u8);
            hasher.u8(entity.action as u8);
            hasher.u32(entity.action_tick);
            hasher.u32(entity.prev_buttons);
        }
        hasher.finish()
    }

    fn spawn_player(&mut self, slot: u8) {
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        self.entities.push(Entity {
            id,
            slot,
            x: self.data.player.spawn_x,
            y: self.data.player.spawn_y,
            z: Fx::ZERO,
            vz: Fx::ZERO,
            facing: Facing::Right,
            action: Action::Idle,
            action_tick: 0,
            prev_buttons: 0,
        });
    }
}

fn step_player(
    entity: &mut Entity,
    input: PlayerInput,
    data: &GameData,
    tick: u32,
    events: &mut Vec<Event>,
) {
    let held = input.buttons;
    let pressed = held & !entity.prev_buttons;
    entity.prev_buttons = held;

    let tuning = &data.player;
    let dir_x = axis(held, buttons::RIGHT, buttons::LEFT);
    let dir_y = axis(held, buttons::UP, buttons::DOWN);

    entity.x = (entity.x + tuning.walk_speed_x * dir_x).clamp(Fx::ZERO, data.room.width);
    entity.y = (entity.y + tuning.walk_speed_y * dir_y).clamp(Fx::ZERO, data.room.depth);
    if dir_x > 0 {
        entity.facing = Facing::Right;
    } else if dir_x < 0 {
        entity.facing = Facing::Left;
    }

    let mut airborne = entity.action == Action::Jump;
    if !airborne && pressed & buttons::JUMP != 0 {
        entity.vz = tuning.jump_speed;
        airborne = true;
        events.push(Event {
            tick,
            kind: EventKind::Jumped as u32,
            entity: entity.id,
        });
    }
    if airborne {
        entity.z += entity.vz;
        entity.vz -= tuning.gravity;
        if entity.z <= Fx::ZERO {
            entity.z = Fx::ZERO;
            entity.vz = Fx::ZERO;
            airborne = false;
            events.push(Event {
                tick,
                kind: EventKind::Landed as u32,
                entity: entity.id,
            });
        }
    }

    let action = if airborne {
        Action::Jump
    } else if dir_x != 0 || dir_y != 0 {
        Action::Walk
    } else {
        Action::Idle
    };
    if action == entity.action {
        entity.action_tick = entity.action_tick.saturating_add(1);
    } else {
        entity.action = action;
        entity.action_tick = 0;
    }
}

/// -1, 0 or +1 from a pair of opposing buttons; both held cancel out.
fn axis(held: u32, positive: u32, negative: u32) -> i32 {
    (held & positive != 0) as i32 - (held & negative != 0) as i32
}
