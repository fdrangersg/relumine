//! C ABI wrapper around `sim` for the Unity client.
//!
//! The interface is deliberately coarse: the client crosses the boundary a
//! few times per tick (step, read snapshot, drain events), never per entity.
//!
//! Conventions:
//!
//! - Every function returns a `RELUMINE_*` status code; `RELUMINE_OK` is 0.
//!   After a non-OK status, [`relumine_last_error`] returns a description
//!   (per thread).
//! - No Rust-owned value crosses the boundary. The world is an opaque handle
//!   created and destroyed here; all buffers are owned by the caller.
//! - No panic crosses the boundary. A panic inside a call is reported as
//!   `RELUMINE_ERR_PANIC`, and the world involved refuses further use because
//!   its state may be half-updated.
//! - A world must not be used from two threads at the same time.
//!
//! Any change to an exported signature, a status code, or the layout or
//! meaning of [`PlayerInput`], [`EntitySnapshot`] or [`Event`] must bump
//! [`ABI_VERSION`] and be mirrored in `client/Assets/Scripts/Native/`.

use std::any::Any;
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::{ptr, slice};

use sim::{EntitySnapshot, Event, PlayerInput, World};

/// Checked in [`relumine_world_create`] against the version the client was
/// built for.
pub const ABI_VERSION: u32 = 1;

pub const RELUMINE_OK: i32 = 0;
/// A required pointer argument was null.
pub const RELUMINE_ERR_NULL_POINTER: i32 = 1;
/// The client's ABI version differs from this library's.
pub const RELUMINE_ERR_ABI_MISMATCH: i32 = 2;
/// The data bytes were rejected; the previous data (if any) stays in effect.
pub const RELUMINE_ERR_INVALID_DATA: i32 = 3;
/// The caller's buffer is too small; the required element count was written
/// to the out-count argument and nothing else was written or consumed.
pub const RELUMINE_ERR_BUFFER_TOO_SMALL: i32 = 4;
/// A panic was caught, or the world was poisoned by an earlier panic.
pub const RELUMINE_ERR_PANIC: i32 = 5;

/// Opaque to the client.
pub struct WorldHandle {
    world: World,
    poisoned: bool,
}

struct Failure {
    code: i32,
    message: String,
}

impl Failure {
    fn new(code: i32, message: impl Into<String>) -> Failure {
        Failure {
            code,
            message: message.into(),
        }
    }

    fn null(argument: &str) -> Failure {
        Failure::new(RELUMINE_ERR_NULL_POINTER, format!("{argument} is null"))
    }
}

thread_local! {
    static LAST_ERROR: RefCell<String> = const { RefCell::new(String::new()) };
}

fn set_last_error(message: String) {
    LAST_ERROR.with(|slot| *slot.borrow_mut() = message);
}

/// Runs `body`, turning errors and panics into status codes.
fn guard(body: impl FnOnce() -> Result<(), Failure>) -> i32 {
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(Ok(())) => RELUMINE_OK,
        Ok(Err(failure)) => {
            set_last_error(failure.message);
            failure.code
        }
        Err(payload) => {
            set_last_error(format!("panic: {}", panic_message(payload.as_ref())));
            RELUMINE_ERR_PANIC
        }
    }
}

fn panic_message(payload: &(dyn Any + Send)) -> &str {
    if let Some(message) = payload.downcast_ref::<&str>() {
        message
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message
    } else {
        "unknown panic payload"
    }
}

/// Runs `body` on the world behind `handle`, poisoning it if `body` panics.
///
/// # Safety
/// `handle` must be null or a live handle from [`relumine_world_create`].
unsafe fn with_world(
    handle: *mut WorldHandle,
    body: impl FnOnce(&mut World) -> Result<(), Failure>,
) -> i32 {
    // SAFETY: the caller guarantees `handle` is null or valid and unaliased.
    let Some(handle) = (unsafe { handle.as_mut() }) else {
        return guard(|| Err(Failure::null("world")));
    };
    if handle.poisoned {
        return guard(|| {
            Err(Failure::new(
                RELUMINE_ERR_PANIC,
                "world is unusable after an earlier panic; destroy and recreate it",
            ))
        });
    }
    let status = guard(|| body(&mut handle.world));
    if status == RELUMINE_ERR_PANIC {
        handle.poisoned = true;
    }
    status
}

/// # Safety
/// `data` must be valid for reads of `len` bytes unless `len` is 0.
unsafe fn bytes_from_raw<'a>(data: *const u8, len: usize) -> Result<&'a [u8], Failure> {
    if len == 0 {
        Ok(&[])
    } else if data.is_null() {
        Err(Failure::null("data"))
    } else {
        // SAFETY: non-null, and the caller guarantees `len` readable bytes.
        Ok(unsafe { slice::from_raw_parts(data, len) })
    }
}

/// Copies `items` into the caller's buffer following the buffer protocol
/// shared by snapshot and event reads: the required count is always written
/// to `out_count`; if `capacity` is too small nothing is copied.
///
/// # Safety
/// `out` must be valid for writes of `capacity` elements unless `capacity`
/// is 0, and `out_count` must be null or valid for a write.
unsafe fn copy_out<T: Copy>(
    items: impl ExactSizeIterator<Item = T>,
    out: *mut T,
    capacity: usize,
    out_count: *mut usize,
) -> Result<(), Failure> {
    if out_count.is_null() {
        return Err(Failure::null("out_count"));
    }
    let count = items.len();
    // SAFETY: `out_count` is non-null and the caller guarantees it is writable.
    unsafe { out_count.write(count) };
    if count > capacity {
        return Err(Failure::new(
            RELUMINE_ERR_BUFFER_TOO_SMALL,
            format!("buffer holds {capacity} elements, {count} required"),
        ));
    }
    if count > 0 && out.is_null() {
        return Err(Failure::null("out"));
    }
    for (index, item) in items.enumerate() {
        // SAFETY: `index < count <= capacity`, within the caller's buffer.
        unsafe { out.add(index).write(item) };
    }
    Ok(())
}

/// The ABI version of this library. Callable before creating a world, so
/// the client can report a mismatch clearly.
#[unsafe(no_mangle)]
pub extern "C" fn relumine_abi_version() -> u32 {
    ABI_VERSION
}

/// Copies the calling thread's last error message (UTF-8, no terminator)
/// into `buffer`, truncated to `capacity` bytes, and returns the full length
/// of the message in bytes.
///
/// # Safety
/// `buffer` must be valid for writes of `capacity` bytes unless `capacity`
/// is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn relumine_last_error(buffer: *mut u8, capacity: usize) -> usize {
    catch_unwind(|| {
        LAST_ERROR.with(|slot| {
            let message = slot.borrow();
            let copied = message.len().min(capacity);
            if copied > 0 && !buffer.is_null() {
                // SAFETY: `copied <= capacity` bytes are writable per the
                // caller's guarantee, and the source is a live `String`.
                unsafe { ptr::copy_nonoverlapping(message.as_ptr(), buffer, copied) };
            }
            message.len()
        })
    })
    .unwrap_or(0)
}

/// Creates a world from JSON data bytes and a random seed, and writes its
/// handle to `out_world` (null on failure). `abi_version` is the version the
/// client was built against.
///
/// # Safety
/// `data` must be valid for reads of `data_len` bytes unless `data_len` is
/// 0. `out_world` must be null or valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn relumine_world_create(
    data: *const u8,
    data_len: usize,
    seed: u64,
    abi_version: u32,
    out_world: *mut *mut WorldHandle,
) -> i32 {
    guard(|| {
        if out_world.is_null() {
            return Err(Failure::null("out_world"));
        }
        // SAFETY: non-null, and the caller guarantees it is writable.
        unsafe { out_world.write(ptr::null_mut()) };
        if abi_version != ABI_VERSION {
            return Err(Failure::new(
                RELUMINE_ERR_ABI_MISMATCH,
                format!("client ABI version {abi_version}, library ABI version {ABI_VERSION}"),
            ));
        }
        // SAFETY: forwarded from this function's contract.
        let bytes = unsafe { bytes_from_raw(data, data_len) }?;
        let world = World::new(bytes, seed)
            .map_err(|err| Failure::new(RELUMINE_ERR_INVALID_DATA, err.to_string()))?;
        let handle = Box::new(WorldHandle {
            world,
            poisoned: false,
        });
        // SAFETY: as above.
        unsafe { out_world.write(Box::into_raw(handle)) };
        Ok(())
    })
}

/// Destroys a world. Passing null is allowed and does nothing.
///
/// # Safety
/// `world` must be null or a handle from [`relumine_world_create`] that has
/// not been destroyed; it must not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn relumine_world_destroy(world: *mut WorldHandle) -> i32 {
    guard(|| {
        if !world.is_null() {
            // SAFETY: the caller guarantees this is a live handle that came
            // from `Box::into_raw` in `relumine_world_create`.
            drop(unsafe { Box::from_raw(world) });
        }
        Ok(())
    })
}

/// Advances one tick. `inputs[slot]` is the input of the player in that
/// slot; missing entries mean no buttons held.
///
/// # Safety
/// `world` must be null or a live handle. `inputs` must be valid for reads
/// of `input_count` elements unless `input_count` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn relumine_world_step(
    world: *mut WorldHandle,
    inputs: *const PlayerInput,
    input_count: usize,
) -> i32 {
    // SAFETY: forwarded from this function's contract.
    unsafe {
        with_world(world, |world| {
            let inputs = if input_count == 0 {
                &[]
            } else if inputs.is_null() {
                return Err(Failure::null("inputs"));
            } else {
                slice::from_raw_parts(inputs, input_count)
            };
            world.step(inputs);
            Ok(())
        })
    }
}

/// Writes one [`EntitySnapshot`] per entity, in id order, into `out` and
/// the entity count into `out_count`. Returns
/// `RELUMINE_ERR_BUFFER_TOO_SMALL` (with the required count in `out_count`)
/// if `capacity` is too small.
///
/// # Safety
/// `world` must be null or a live handle. `out` must be valid for writes of
/// `capacity` elements unless `capacity` is 0. `out_count` must be null or
/// valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn relumine_world_snapshot(
    world: *mut WorldHandle,
    out: *mut EntitySnapshot,
    capacity: usize,
    out_count: *mut usize,
) -> i32 {
    // SAFETY: forwarded from this function's contract.
    unsafe {
        with_world(world, |world| {
            let snapshots: Vec<EntitySnapshot> = world.snapshots().collect();
            copy_out(snapshots.into_iter(), out, capacity, out_count)
        })
    }
}

/// Moves all pending events, oldest first, into `out` and their count into
/// `out_count`. Returns `RELUMINE_ERR_BUFFER_TOO_SMALL` (with the required
/// count in `out_count`) if `capacity` is too small, in which case the
/// events stay pending.
///
/// # Safety
/// `world` must be null or a live handle. `out` must be valid for writes of
/// `capacity` elements unless `capacity` is 0. `out_count` must be null or
/// valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn relumine_world_drain_events(
    world: *mut WorldHandle,
    out: *mut Event,
    capacity: usize,
    out_count: *mut usize,
) -> i32 {
    // SAFETY: forwarded from this function's contract.
    unsafe {
        with_world(world, |world| {
            copy_out(world.events().iter().copied(), out, capacity, out_count)?;
            world.clear_events();
            Ok(())
        })
    }
}

/// Replaces the world's tuning data without resetting its state, so data
/// can be retuned without restarting the editor. On
/// `RELUMINE_ERR_INVALID_DATA` the previous data stays in effect.
///
/// # Safety
/// `world` must be null or a live handle. `data` must be valid for reads of
/// `data_len` bytes unless `data_len` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn relumine_world_reload_data(
    world: *mut WorldHandle,
    data: *const u8,
    data_len: usize,
) -> i32 {
    // SAFETY: forwarded from this function's contract.
    unsafe {
        with_world(world, |world| {
            let bytes = bytes_from_raw(data, data_len)?;
            world
                .reload_data(bytes)
                .map_err(|err| Failure::new(RELUMINE_ERR_INVALID_DATA, err.to_string()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::buttons::{JUMP, RIGHT};
    use sim::{EventKind, Fx};
    use std::mem::{align_of, size_of};

    const DATA: &[u8] = include_bytes!("../../../data/game.json");

    fn create(data: &[u8]) -> *mut WorldHandle {
        let mut world = ptr::null_mut();
        let status =
            unsafe { relumine_world_create(data.as_ptr(), data.len(), 7, ABI_VERSION, &mut world) };
        assert_eq!(status, RELUMINE_OK, "{}", last_error());
        assert!(!world.is_null());
        world
    }

    fn step(world: *mut WorldHandle, buttons: u32) {
        let inputs = [PlayerInput { buttons }];
        let status = unsafe { relumine_world_step(world, inputs.as_ptr(), inputs.len()) };
        assert_eq!(status, RELUMINE_OK, "{}", last_error());
    }

    fn last_error() -> String {
        let mut buffer = [0u8; 512];
        let len = unsafe { relumine_last_error(buffer.as_mut_ptr(), buffer.len()) };
        String::from_utf8_lossy(&buffer[..len.min(buffer.len())]).into_owned()
    }

    const EMPTY_SNAPSHOT: EntitySnapshot = EntitySnapshot {
        id: 0,
        x: 0,
        y: 0,
        z: 0,
        facing: 0,
        action: 0,
        action_tick: 0,
    };

    const EMPTY_EVENT: Event = Event {
        tick: 0,
        kind: 0,
        entity: 0,
    };

    /// These layouts are mirrored by hand in C#. If this test fails, the ABI
    /// changed: bump `ABI_VERSION` and update the client bindings.
    #[test]
    fn abi_struct_layouts() {
        assert_eq!(
            (size_of::<PlayerInput>(), align_of::<PlayerInput>()),
            (4, 4)
        );
        assert_eq!(
            (size_of::<EntitySnapshot>(), align_of::<EntitySnapshot>()),
            (20, 4)
        );
        assert_eq!((size_of::<Event>(), align_of::<Event>()), (12, 4));
        assert_eq!(relumine_abi_version(), 1);
    }

    #[test]
    fn full_round_trip() {
        let world = create(DATA);

        for _ in 0..10 {
            step(world, RIGHT);
        }
        step(world, RIGHT | JUMP);

        let mut snapshots = [EMPTY_SNAPSHOT; 4];
        let mut count = usize::MAX;
        let status = unsafe {
            relumine_world_snapshot(world, snapshots.as_mut_ptr(), snapshots.len(), &mut count)
        };
        assert_eq!(status, RELUMINE_OK, "{}", last_error());
        assert_eq!(count, 1);
        let player = snapshots[0];
        assert_eq!(player.id, 1);
        assert!(player.x > Fx::from_int(200).raw());
        assert!(player.z > 0);
        assert_eq!(player.facing, 1);

        let mut events = [EMPTY_EVENT; 8];
        let status = unsafe {
            relumine_world_drain_events(world, events.as_mut_ptr(), events.len(), &mut count)
        };
        assert_eq!(status, RELUMINE_OK, "{}", last_error());
        assert_eq!(count, 1);
        assert_eq!(
            events[0],
            Event {
                tick: 11,
                kind: EventKind::Jumped as u32,
                entity: 1
            }
        );

        // Drained events are gone.
        let status = unsafe {
            relumine_world_drain_events(world, events.as_mut_ptr(), events.len(), &mut count)
        };
        assert_eq!((status, count), (RELUMINE_OK, 0));

        assert_eq!(unsafe { relumine_world_destroy(world) }, RELUMINE_OK);
    }

    #[test]
    fn create_rejects_abi_mismatch() {
        let mut world = ptr::dangling_mut();
        let status = unsafe {
            relumine_world_create(DATA.as_ptr(), DATA.len(), 0, ABI_VERSION + 1, &mut world)
        };
        assert_eq!(status, RELUMINE_ERR_ABI_MISMATCH);
        assert!(world.is_null());
        assert!(last_error().contains("ABI version"));
    }

    #[test]
    fn create_rejects_invalid_data() {
        let data = b"{}";
        let mut world = ptr::dangling_mut();
        let status =
            unsafe { relumine_world_create(data.as_ptr(), data.len(), 0, ABI_VERSION, &mut world) };
        assert_eq!(status, RELUMINE_ERR_INVALID_DATA);
        assert!(world.is_null());
        assert!(last_error().contains("format_version"));

        let status = unsafe { relumine_world_create(ptr::null(), 0, 0, ABI_VERSION, &mut world) };
        assert_eq!(status, RELUMINE_ERR_INVALID_DATA);
    }

    #[test]
    fn null_arguments_are_reported() {
        let status = unsafe {
            relumine_world_create(DATA.as_ptr(), DATA.len(), 0, ABI_VERSION, ptr::null_mut())
        };
        assert_eq!(status, RELUMINE_ERR_NULL_POINTER);
        assert!(last_error().contains("out_world"));

        let mut out = ptr::null_mut();
        let status = unsafe { relumine_world_create(ptr::null(), 16, 0, ABI_VERSION, &mut out) };
        assert_eq!(status, RELUMINE_ERR_NULL_POINTER);

        let status = unsafe { relumine_world_step(ptr::null_mut(), ptr::null(), 0) };
        assert_eq!(status, RELUMINE_ERR_NULL_POINTER);
        assert!(last_error().contains("world"));

        let world = create(DATA);
        let status = unsafe { relumine_world_step(world, ptr::null(), 1) };
        assert_eq!(status, RELUMINE_ERR_NULL_POINTER);
        let status = unsafe { relumine_world_snapshot(world, ptr::null_mut(), 0, ptr::null_mut()) };
        assert_eq!(status, RELUMINE_ERR_NULL_POINTER);
        let mut count = 0;
        let status = unsafe { relumine_world_snapshot(world, ptr::null_mut(), 4, &mut count) };
        assert_eq!(status, RELUMINE_ERR_NULL_POINTER);

        // A null handle is fine to destroy, and missing inputs are neutral.
        assert_eq!(
            unsafe { relumine_world_step(world, ptr::null(), 0) },
            RELUMINE_OK
        );
        assert_eq!(
            unsafe { relumine_world_destroy(ptr::null_mut()) },
            RELUMINE_OK
        );
        assert_eq!(unsafe { relumine_world_destroy(world) }, RELUMINE_OK);
    }

    #[test]
    fn small_buffers_report_required_count_and_keep_events() {
        let world = create(DATA);
        step(world, JUMP);

        let mut count = 0;
        let status = unsafe { relumine_world_snapshot(world, ptr::null_mut(), 0, &mut count) };
        assert_eq!((status, count), (RELUMINE_ERR_BUFFER_TOO_SMALL, 1));

        count = 0;
        let status = unsafe { relumine_world_drain_events(world, ptr::null_mut(), 0, &mut count) };
        assert_eq!((status, count), (RELUMINE_ERR_BUFFER_TOO_SMALL, 1));

        let mut events = [EMPTY_EVENT; 1];
        let status = unsafe {
            relumine_world_drain_events(world, events.as_mut_ptr(), events.len(), &mut count)
        };
        assert_eq!((status, count), (RELUMINE_OK, 1));
        assert_eq!(events[0].kind, EventKind::Jumped as u32);

        assert_eq!(unsafe { relumine_world_destroy(world) }, RELUMINE_OK);
    }

    #[test]
    fn reload_data_applies_or_reports() {
        let world = create(DATA);

        let bad = b"[]";
        let status = unsafe { relumine_world_reload_data(world, bad.as_ptr(), bad.len()) };
        assert_eq!(status, RELUMINE_ERR_INVALID_DATA);
        assert!(!last_error().is_empty());

        let status = unsafe { relumine_world_reload_data(world, DATA.as_ptr(), DATA.len()) };
        assert_eq!(status, RELUMINE_OK, "{}", last_error());
        step(world, RIGHT);

        assert_eq!(unsafe { relumine_world_destroy(world) }, RELUMINE_OK);
    }

    #[test]
    fn last_error_truncates_but_reports_full_length() {
        set_last_error("abcdef".to_owned());
        let mut buffer = [0u8; 3];
        let len = unsafe { relumine_last_error(buffer.as_mut_ptr(), buffer.len()) };
        assert_eq!(len, 6);
        assert_eq!(&buffer, b"abc");
        assert_eq!(unsafe { relumine_last_error(ptr::null_mut(), 0) }, 6);
    }

    #[test]
    fn panics_are_caught_and_poison_the_world() {
        let world = create(DATA);

        let status = unsafe { with_world(world, |_| panic!("boom")) };
        assert_eq!(status, RELUMINE_ERR_PANIC);
        assert!(last_error().contains("boom"));

        let status = unsafe { relumine_world_step(world, ptr::null(), 0) };
        assert_eq!(status, RELUMINE_ERR_PANIC);
        assert!(last_error().contains("earlier panic"));

        assert_eq!(unsafe { relumine_world_destroy(world) }, RELUMINE_OK);
    }
}
