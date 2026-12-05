//! Hit detection and hit reactions.
//!
//! Boxes are compared in the X/Z plane, then the depth (Y) distance between
//! attacker and victim is checked against the attack's reach. All hits of a
//! tick are found before any is applied, so two entities that hit each other
//! on the same tick both take the hit regardless of processing order.

use crate::Fx;
use crate::data::{BoxShape, GameData};
use crate::entity::Entity;
use crate::types::{DebugBox, DebugBoxKind, Event, EventKind, Facing, State};

#[derive(Clone, Copy)]
pub(crate) struct WorldBox {
    pub(crate) x_min: Fx,
    pub(crate) x_max: Fx,
    pub(crate) z_min: Fx,
    pub(crate) z_max: Fx,
}

impl WorldBox {
    fn of(entity: &Entity, shape: &BoxShape) -> WorldBox {
        let (x_min, x_max) = match entity.facing {
            Facing::Right => (entity.x + shape.x, entity.x + shape.x + shape.w),
            Facing::Left => (entity.x - shape.x - shape.w, entity.x - shape.x),
        };
        WorldBox {
            x_min,
            x_max,
            z_min: entity.z + shape.z,
            z_max: entity.z + shape.z + shape.h,
        }
    }

    /// Boxes that only touch along an edge do not overlap.
    fn overlaps(&self, other: &WorldBox) -> bool {
        self.x_min < other.x_max
            && other.x_min < self.x_max
            && self.z_min < other.z_max
            && other.z_min < self.z_max
    }

    /// Centre of the overlapping region, as (x, z).
    fn contact(&self, other: &WorldBox) -> (Fx, Fx) {
        (
            self.x_min
                .max(other.x_min)
                .midpoint(self.x_max.min(other.x_max)),
            self.z_min
                .max(other.z_min)
                .midpoint(self.z_max.min(other.z_max)),
        )
    }
}

/// The entity's hurtbox, unless its current animation is invulnerable.
fn hurtbox(entity: &Entity, data: &GameData) -> Option<WorldBox> {
    if data.anims[entity.anim].invulnerable {
        None
    } else {
        Some(WorldBox::of(entity, &data.kinds[entity.kind].hurtbox))
    }
}

/// The entity's active hitbox and the index of the attack it deals.
fn hitbox(entity: &Entity, data: &GameData) -> Option<(WorldBox, usize)> {
    if entity.state != State::Attack {
        return None;
    }
    let anim = &data.anims[entity.anim];
    let attack = anim.attack?;
    let shape = anim.frames[entity.frame as usize].hitbox.as_ref()?;
    Some((WorldBox::of(entity, shape), attack))
}

struct Hit {
    attacker: usize,
    victim: usize,
    attack: usize,
    x: Fx,
    z: Fx,
}

pub(crate) fn resolve_hits(
    entities: &mut [Entity],
    data: &GameData,
    tick: u32,
    events: &mut Vec<Event>,
) {
    let mut hits = Vec::new();
    for (attacker_index, attacker) in entities.iter().enumerate() {
        let Some((hit_box, attack_index)) = hitbox(attacker, data) else {
            continue;
        };
        let reach = data.attacks[attack_index].depth;
        let team = data.kinds[attacker.kind].team;
        for (victim_index, victim) in entities.iter().enumerate() {
            if victim_index == attacker_index
                || data.kinds[victim.kind].team == team
                || attacker.hit_ids.contains(&victim.id)
                || (attacker.y - victim.y).abs() > reach
            {
                continue;
            }
            let Some(hurt_box) = hurtbox(victim, data) else {
                continue;
            };
            if hit_box.overlaps(&hurt_box) {
                let (x, z) = hit_box.contact(&hurt_box);
                hits.push(Hit {
                    attacker: attacker_index,
                    victim: victim_index,
                    attack: attack_index,
                    x,
                    z,
                });
            }
        }
    }

    for hit in hits {
        apply_hit(entities, &hit, data, tick, events);
    }
}

fn apply_hit(
    entities: &mut [Entity],
    hit: &Hit,
    data: &GameData,
    tick: u32,
    events: &mut Vec<Event>,
) {
    let attack = &data.attacks[hit.attack];

    let victim_id = entities[hit.victim].id;
    let attacker = &mut entities[hit.attacker];
    let attacker_id = attacker.id;
    let direction = attacker.facing.sign();
    attacker.hit_ids.push(victim_id);
    attacker.hitstop = attacker.hitstop.max(attack.hitstop);

    let victim = &mut entities[hit.victim];
    let kind = &data.kinds[victim.kind];
    victim.hp = (victim.hp - attack.damage).max(0);
    victim.since_hit = 0;
    victim.hitstop = victim.hitstop.max(attack.hitstop);
    victim.attack_buffer = 0;
    victim.vx = attack.knockback * direction;

    let airborne = victim.is_airborne();
    let launch = if airborne {
        attack.air_launch
    } else {
        attack.launch
    };
    if airborne || launch > Fx::ZERO {
        victim.vz = launch;
        victim.enter(State::Launched, kind.anims.launched);
    } else {
        victim.vz = Fx::ZERO;
        victim.state_timer = attack.hitstun;
        victim.enter(State::Hurt, kind.anims.hurt);
    }

    events.push(Event {
        tick,
        kind: EventKind::Hit as u32,
        entity: victim_id,
        other: attacker_id,
        value: attack.damage,
        param: attack.hitstop as i32,
        x: hit.x.raw(),
        y: victim.y.raw(),
        z: hit.z.raw(),
    });
}

/// Every hurtbox and active hitbox, entities in id order, hurtbox first.
pub(crate) fn debug_boxes(entities: &[Entity], data: &GameData) -> Vec<DebugBox> {
    let mut boxes = Vec::new();
    for entity in entities {
        if let Some(hurt_box) = hurtbox(entity, data) {
            boxes.push(debug_box(entity, DebugBoxKind::Hurt, &hurt_box, Fx::ZERO));
        }
        if let Some((hit_box, attack)) = hitbox(entity, data) {
            let reach = data.attacks[attack].depth;
            boxes.push(debug_box(entity, DebugBoxKind::Hit, &hit_box, reach));
        }
    }
    boxes
}

fn debug_box(entity: &Entity, kind: DebugBoxKind, bounds: &WorldBox, depth: Fx) -> DebugBox {
    DebugBox {
        entity: entity.id,
        kind: kind as u32,
        x_min: bounds.x_min.raw(),
        x_max: bounds.x_max.raw(),
        z_min: bounds.z_min.raw(),
        z_max: bounds.z_max.raw(),
        y: entity.y.raw(),
        depth: depth.raw(),
    }
}
