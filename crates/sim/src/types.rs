//! Plain-data types shared with the presentation layer.
//!
//! Every `#[repr(C)]` struct here is part of the FFI contract with the
//! client: changing a layout or the meaning of a field requires bumping the
//! ABI version in `sim-ffi` and updating the C# mirror.

/// Button bits for [`PlayerInput::buttons`].
pub mod buttons {
    pub const LEFT: u32 = 1 << 0;
    pub const RIGHT: u32 = 1 << 1;
    /// Walk away from the camera (+Y).
    pub const UP: u32 = 1 << 2;
    /// Walk toward the camera (-Y).
    pub const DOWN: u32 = 1 << 3;
    pub const JUMP: u32 = 1 << 4;
    pub const ATTACK: u32 = 1 << 5;
}

/// Buttons held by one player during one tick.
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

impl Facing {
    /// -1 or +1, for mirroring forward offsets.
    pub(crate) fn sign(self) -> i32 {
        self as i32
    }
}

/// What an entity is doing. Which animation plays is reported separately in
/// [`EntitySnapshot::anim`]; this is the coarse state behind it.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle = 0,
    Walk = 1,
    /// Airborne under its own control.
    Jump = 2,
    Attack = 3,
    /// Grounded hitstun.
    Hurt = 4,
    /// Airborne after being hit; ends in `Down` on landing.
    Launched = 5,
    /// Lying on the ground.
    Down = 6,
    GetUp = 7,
}

/// Everything the presentation layer needs to draw one entity.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntitySnapshot {
    pub id: u32,
    /// Position as raw Q16.16 (see [`crate::Fx::raw`]).
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub hp: i32,
    pub max_hp: i32,
    /// The `id` of the entity's kind in the data.
    pub kind: u16,
    /// The `id` of the current animation in the data.
    pub anim: u16,
    /// Index of the current frame within the animation.
    pub frame: u16,
    /// Remaining hitstop ticks; the entity is frozen while this is non-zero.
    pub hitstop: u16,
    /// A [`State`] value.
    pub state: u8,
    /// A [`Facing`] value.
    pub facing: i8,
    /// Always zero; keeps the layout free of implicit padding.
    pub reserved: u16,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// `entity` left the ground by jumping.
    Jumped = 1,
    /// `entity` touched the ground after a jump or a launch.
    Landed = 2,
    /// `entity` was hit by `other`. `value` is the damage dealt, `param` the
    /// hitstop in ticks, and `x`/`y`/`z` the contact point.
    Hit = 3,
}

/// One-shot occurrence for the presentation layer (effects, sounds).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    /// Tick on which the event happened.
    pub tick: u32,
    /// An [`EventKind`] value.
    pub kind: u32,
    /// Id of the entity the event is about.
    pub entity: u32,
    /// Id of a second entity involved, or 0.
    pub other: u32,
    /// Meaning depends on `kind`.
    pub value: i32,
    /// Meaning depends on `kind`.
    pub param: i32,
    /// Where it happened, as raw Q16.16.
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebugBoxKind {
    Hurt = 1,
    Hit = 2,
}

/// A collision box in world space, for debug drawing only.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DebugBox {
    /// Id of the entity the box belongs to.
    pub entity: u32,
    /// A [`DebugBoxKind`] value.
    pub kind: u32,
    /// Extents as raw Q16.16.
    pub x_min: i32,
    pub x_max: i32,
    pub z_min: i32,
    pub z_max: i32,
    /// Depth position of the owning entity.
    pub y: i32,
    /// For hit boxes, how far in depth the attack reaches; 0 for hurt boxes.
    pub depth: i32,
}
