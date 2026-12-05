//! Entity state and the per-tick state machine.
//!
//! Timing conventions, all in ticks:
//!
//! - Entering an animation on tick T shows its frame 0 on tick T. A frame
//!   with `ticks: n` shows for n ticks, so an animation shows for exactly the
//!   sum of its frame ticks before the state that follows it begins.
//! - A state that ends on tick T is replaced on tick T, and the new state
//!   acts on that same tick (an entity leaving hitstun can move at once).
//! - Hitstop freezes an entity completely for the given number of ticks
//!   after the tick of the hit. Button presses made while frozen are kept.

use crate::data::{GameData, Kind};
use crate::types::{Event, EventKind, Facing, PlayerInput, State, buttons};
use crate::{Fx, hash::StateHasher};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Controller {
    /// Stands still and only reacts to being hit.
    None,
    /// Driven by the input in this slot of the `inputs` passed to `step`.
    Player(u8),
}

pub(crate) struct Entity {
    pub(crate) id: u32,
    /// Index into `GameData::kinds`.
    pub(crate) kind: usize,
    pub(crate) controller: Controller,
    pub(crate) x: Fx,
    pub(crate) y: Fx,
    pub(crate) z: Fx,
    pub(crate) vx: Fx,
    pub(crate) vz: Fx,
    pub(crate) facing: Facing,
    pub(crate) state: State,
    /// Index into `GameData::anims`.
    pub(crate) anim: usize,
    pub(crate) frame: u16,
    /// Ticks the current frame has already been shown.
    pub(crate) frame_tick: u16,
    /// Remaining ticks of `Hurt`.
    pub(crate) state_timer: u16,
    pub(crate) hitstop: u16,
    pub(crate) hp: i32,
    pub(crate) since_hit: u32,
    pub(crate) prev_buttons: u32,
    /// Non-zero while a recent attack press is still waiting to be used.
    pub(crate) attack_buffer: u16,
    /// Ids already hit by the current attack animation, so that one swing
    /// hits each target once.
    pub(crate) hit_ids: Vec<u32>,
}

impl Entity {
    pub(crate) fn spawn(
        id: u32,
        kind_index: usize,
        controller: Controller,
        x: Fx,
        y: Fx,
        facing: Facing,
        data: &GameData,
    ) -> Entity {
        let kind = &data.kinds[kind_index];
        Entity {
            id,
            kind: kind_index,
            controller,
            x,
            y,
            z: Fx::ZERO,
            vx: Fx::ZERO,
            vz: Fx::ZERO,
            facing,
            state: State::Idle,
            anim: kind.anims.idle,
            frame: 0,
            frame_tick: 0,
            state_timer: 0,
            hitstop: 0,
            hp: kind.max_hp,
            since_hit: 0,
            prev_buttons: 0,
            attack_buffer: 0,
            hit_ids: Vec::new(),
        }
    }

    pub(crate) fn is_airborne(&self) -> bool {
        self.z > Fx::ZERO || matches!(self.state, State::Jump | State::Launched)
    }

    /// Switches state and starts its animation from the first frame.
    pub(crate) fn enter(&mut self, state: State, anim: usize) {
        self.state = state;
        self.anim = anim;
        self.frame = 0;
        self.frame_tick = 0;
        self.hit_ids.clear();
    }

    /// Advances one tick of this entity alone; hits are resolved afterwards
    /// for all entities together.
    pub(crate) fn update(
        &mut self,
        inputs: &[PlayerInput],
        data: &GameData,
        tick: u32,
        events: &mut Vec<Event>,
    ) {
        let kind = &data.kinds[self.kind];

        // Presses are recorded even while frozen so that they are not lost.
        let held = match self.controller {
            Controller::Player(slot) => inputs.get(slot as usize).map_or(0, |input| input.buttons),
            Controller::None => 0,
        };
        let pressed = held & !self.prev_buttons;
        self.prev_buttons = held;
        if pressed & buttons::ATTACK != 0 {
            self.attack_buffer = data.rules.input_buffer + 1;
        }

        if self.hitstop > 0 {
            self.hitstop -= 1;
            return;
        }

        self.since_hit = self.since_hit.saturating_add(1);
        if kind.regen_delay > 0 && self.since_hit >= kind.regen_delay {
            self.hp = kind.max_hp;
        }

        let finished = self.advance_animation(data);
        self.leave_finished_state(finished, kind, data);

        match self.state {
            State::Idle | State::Walk => {
                self.ground_control(held, pressed, kind, data, tick, events)
            }
            State::Jump => {
                self.steer(held, kind, data);
                if self.fall(kind) {
                    self.enter(State::Idle, kind.anims.idle);
                    events.push(self.event(EventKind::Landed, tick));
                }
            }
            State::Attack => {
                let advance = data.anims[self.anim].frames[self.frame as usize].advance;
                self.x = (self.x + advance * self.facing.sign()).clamp(Fx::ZERO, data.room.width);
            }
            State::Hurt => {
                self.x = (self.x + self.vx).clamp(Fx::ZERO, data.room.width);
                self.vx = toward_zero(self.vx, kind.friction);
            }
            State::Launched => {
                self.x = (self.x + self.vx).clamp(Fx::ZERO, data.room.width);
                if self.fall(kind) {
                    self.vx = Fx::ZERO;
                    self.enter(State::Down, kind.anims.down);
                    events.push(self.event(EventKind::Landed, tick));
                }
            }
            State::Down | State::GetUp => {}
        }

        self.attack_buffer = self.attack_buffer.saturating_sub(1);
    }

    /// Moves the animation forward one tick. Returns true once a
    /// non-looping animation has been shown in full; it then holds its last
    /// frame.
    fn advance_animation(&mut self, data: &GameData) -> bool {
        let anim = &data.anims[self.anim];
        let ticks = anim.frames[self.frame as usize].ticks;
        if self.frame_tick + 1 < ticks {
            self.frame_tick += 1;
            false
        } else if (self.frame as usize) + 1 < anim.frames.len() {
            self.frame += 1;
            self.frame_tick = 0;
            false
        } else if anim.looping {
            self.frame = 0;
            self.frame_tick = 0;
            false
        } else {
            true
        }
    }

    /// Handles states that end on their own: by animation, timer or cancel.
    fn leave_finished_state(&mut self, finished: bool, kind: &Kind, data: &GameData) {
        match self.state {
            State::Attack => {
                let anim = &data.anims[self.anim];
                let cancel = anim.frames[self.frame as usize].cancel && self.attack_buffer > 0;
                match anim.cancel_into {
                    Some(next) if cancel => {
                        self.attack_buffer = 0;
                        self.enter(State::Attack, next);
                    }
                    _ if finished => self.enter(State::Idle, kind.anims.idle),
                    _ => {}
                }
            }
            State::Hurt => {
                self.state_timer = self.state_timer.saturating_sub(1);
                if self.state_timer == 0 {
                    self.vx = Fx::ZERO;
                    self.enter(State::Idle, kind.anims.idle);
                }
            }
            State::Down if finished => self.enter(State::GetUp, kind.anims.getup),
            State::GetUp if finished => self.enter(State::Idle, kind.anims.idle),
            _ => {}
        }
    }

    fn ground_control(
        &mut self,
        held: u32,
        pressed: u32,
        kind: &Kind,
        data: &GameData,
        tick: u32,
        events: &mut Vec<Event>,
    ) {
        if let Some(attack) = kind.ground_attack
            && self.attack_buffer > 0
        {
            // Turn first, so an attack can be aimed with the same input.
            self.turn(held);
            self.attack_buffer = 0;
            self.enter(State::Attack, attack);
            return;
        }

        let moving = self.steer(held, kind, data);

        if pressed & buttons::JUMP != 0 && kind.jump_speed > Fx::ZERO {
            self.vz = kind.jump_speed;
            self.enter(State::Jump, kind.anims.jump);
            events.push(self.event(EventKind::Jumped, tick));
            self.fall(kind);
            return;
        }

        let (state, anim) = if moving {
            (State::Walk, kind.anims.walk)
        } else {
            (State::Idle, kind.anims.idle)
        };
        if state != self.state {
            self.enter(state, anim);
        }
    }

    fn turn(&mut self, held: u32) -> i32 {
        let dir_x = axis(held, buttons::RIGHT, buttons::LEFT);
        if dir_x > 0 {
            self.facing = Facing::Right;
        } else if dir_x < 0 {
            self.facing = Facing::Left;
        }
        dir_x
    }

    /// Applies directional movement. Returns whether a direction is held.
    fn steer(&mut self, held: u32, kind: &Kind, data: &GameData) -> bool {
        let dir_x = self.turn(held);
        let dir_y = axis(held, buttons::UP, buttons::DOWN);
        self.x = (self.x + kind.walk_speed_x * dir_x).clamp(Fx::ZERO, data.room.width);
        self.y = (self.y + kind.walk_speed_y * dir_y).clamp(Fx::ZERO, data.room.depth);
        dir_x != 0 || dir_y != 0
    }

    /// Applies one tick of vertical motion. Returns true on touching the
    /// ground, with height and vertical speed reset.
    fn fall(&mut self, kind: &Kind) -> bool {
        self.z += self.vz;
        self.vz -= kind.gravity;
        if self.z <= Fx::ZERO {
            self.z = Fx::ZERO;
            self.vz = Fx::ZERO;
            true
        } else {
            false
        }
    }

    fn event(&self, kind: EventKind, tick: u32) -> Event {
        Event {
            tick,
            kind: kind as u32,
            entity: self.id,
            other: 0,
            value: 0,
            param: 0,
            x: self.x.raw(),
            y: self.y.raw(),
            z: self.z.raw(),
        }
    }

    pub(crate) fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.u32(self.id);
        hasher.u32(self.kind as u32);
        match self.controller {
            Controller::None => hasher.u32(0),
            Controller::Player(slot) => hasher.u32(1 + slot as u32),
        }
        hasher.i32(self.x.raw());
        hasher.i32(self.y.raw());
        hasher.i32(self.z.raw());
        hasher.i32(self.vx.raw());
        hasher.i32(self.vz.raw());
        hasher.u8(self.facing as i8 as u8);
        hasher.u8(self.state as u8);
        hasher.u32(self.anim as u32);
        hasher.u32(self.frame as u32);
        hasher.u32(self.frame_tick as u32);
        hasher.u32(self.state_timer as u32);
        hasher.u32(self.hitstop as u32);
        hasher.i32(self.hp);
        hasher.u32(self.since_hit);
        hasher.u32(self.prev_buttons);
        hasher.u32(self.attack_buffer as u32);
        hasher.u32(self.hit_ids.len() as u32);
        for id in &self.hit_ids {
            hasher.u32(*id);
        }
    }
}

/// -1, 0 or +1 from a pair of opposing buttons; both held cancel out.
fn axis(held: u32, positive: u32, negative: u32) -> i32 {
    (held & positive != 0) as i32 - (held & negative != 0) as i32
}

/// Moves `value` toward zero by `step` without overshooting.
fn toward_zero(value: Fx, step: Fx) -> Fx {
    if value > Fx::ZERO {
        (value - step).max(Fx::ZERO)
    } else {
        (value + step).min(Fx::ZERO)
    }
}
