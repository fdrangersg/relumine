use crate::combat;
use crate::data::{GameData, Kind};
use crate::entity::{Controller, Entity};
use crate::hash::StateHasher;
use crate::types::{DebugBox, EntitySnapshot, Event, Facing, PlayerInput, State};
use crate::{Rng, SimError};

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
    /// Builds a world from JSON data bytes and a random seed. The player
    /// (input slot 0) gets id 1; the room's other spawns follow in the order
    /// they are listed.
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

        let (x, y) = world.data.room.player_spawn;
        let player_kind = world.data.player_kind;
        world.spawn(player_kind, Controller::Player(0), x, y, Facing::Right);
        for index in 0..world.data.room.spawns.len() {
            let spawn = &world.data.room.spawns[index];
            let (kind, x, y, facing) = (spawn.kind, spawn.x, spawn.y, spawn.facing);
            world.spawn(kind, Controller::None, x, y, facing);
        }
        Ok(world)
    }

    /// Replaces the data without resetting the world, for live tuning.
    ///
    /// Positions, hp (capped to the new maximum) and states are kept. Each
    /// entity's animation restarts, and an attack in progress is dropped,
    /// because frame data may have changed under it. Spawns are not
    /// re-applied. On error the previous data stays in effect; removing a
    /// kind that a live entity uses is an error.
    pub fn reload_data(&mut self, data: &[u8]) -> Result<(), SimError> {
        let new_data = GameData::parse(data)?;

        let mut kinds = Vec::with_capacity(self.entities.len());
        for entity in &self.entities {
            let name = &self.data.kinds[entity.kind].name;
            match new_data.kinds.iter().position(|kind| kind.name == *name) {
                Some(index) => kinds.push(index),
                None => {
                    return Err(SimError::InvalidData(format!(
                        "kind `{name}` is used by a live entity and cannot be removed by a reload"
                    )));
                }
            }
        }

        self.data = new_data;
        for (entity, kind_index) in self.entities.iter_mut().zip(kinds) {
            let kind = &self.data.kinds[kind_index];
            entity.kind = kind_index;
            entity.hp = entity.hp.min(kind.max_hp);
            let state = match entity.state {
                State::Attack => State::Idle,
                other => other,
            };
            entity.enter(state, state_animation(kind, state));
        }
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
            entity.update(inputs, &self.data, self.tick, &mut self.events);
        }
        combat::resolve_hits(&mut self.entities, &self.data, self.tick, &mut self.events);
    }

    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    /// Snapshots of all entities, in id order.
    pub fn snapshots(&self) -> impl ExactSizeIterator<Item = EntitySnapshot> + '_ {
        self.entities.iter().map(|entity| {
            let kind = &self.data.kinds[entity.kind];
            EntitySnapshot {
                id: entity.id,
                x: entity.x.raw(),
                y: entity.y.raw(),
                z: entity.z.raw(),
                hp: entity.hp,
                max_hp: kind.max_hp,
                kind: kind.id,
                anim: self.data.anims[entity.anim].id,
                frame: entity.frame,
                hitstop: entity.hitstop,
                state: entity.state as u8,
                facing: entity.facing as i8,
                reserved: 0,
            }
        })
    }

    /// Events produced since the last [`World::clear_events`], oldest first.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    /// Every hurtbox and active hitbox in world space, for debug drawing.
    pub fn debug_boxes(&self) -> Vec<DebugBox> {
        combat::debug_boxes(&self.entities, &self.data)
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
            entity.hash_into(&mut hasher);
        }
        hasher.finish()
    }

    fn spawn(
        &mut self,
        kind: usize,
        controller: Controller,
        x: crate::Fx,
        y: crate::Fx,
        facing: Facing,
    ) {
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        self.entities.push(Entity::spawn(
            id, kind, controller, x, y, facing, &self.data,
        ));
    }
}

/// The animation a kind uses for a state. `Attack` has no fixed animation
/// and maps to idle.
fn state_animation(kind: &Kind, state: State) -> usize {
    match state {
        State::Idle | State::Attack => kind.anims.idle,
        State::Walk => kind.anims.walk,
        State::Jump => kind.anims.jump,
        State::Hurt => kind.anims.hurt,
        State::Launched => kind.anims.launched,
        State::Down => kind.anims.down,
        State::GetUp => kind.anims.getup,
    }
}
