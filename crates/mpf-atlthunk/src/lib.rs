//! Port of the portable logic in Wine's `dlls/atlthunk/atlthunk.c`.
//!
//! Ported:
//! - Thunk machine-code layout written into `struct thunk_code` for x86-64,
//!   i386 and AArch64 (`alloc_thunk_pool`): [`encode_x86_64`], [`encode_i386`],
//!   [`encode_aarch64`]
//! - `THUNK_POOL_SIZE` per architecture: [`pool_capacity`]
//! - Slot bookkeeping of `AtlThunk_AllocateData`, `AtlThunk_FreeData` and the
//!   `DllMain` release test: [`PoolCounters`]
//! - A safe single-pool model tying slots to their data and code offsets, with
//!   handles scoped to the pool that issued them: [`ThunkPool`], [`ThunkHandle`]
//! - The `current_pool` lifecycle of `AtlThunk_AllocateData` and
//!   `AtlThunk_FreeData` (lazy pool creation, retirement when full, page release
//!   on the last free) and the `DllMain` detach release of an idle current pool,
//!   as a per-instance model: [`ThunkAllocator`]
//! - `AtlThunk_DataToCode` as the byte offset of the slot's thunk in the code
//!   array (Wine returns the address): [`thunk_code_offset`]
//! - `AtlThunk_InitData` target and argument assignment: [`ThunkData::init_data`]
//! - The generated thunk's first-argument replacement (`alloc_thunk_pool`,
//!   exposed by `AtlThunk_DataToCode`): [`ThunkData::forward_first_argument`]
//! - The `#else` unsupported-architecture branch, where allocation fails and no
//!   page is created: [`ThunkAllocator::unsupported_architecture`]
//! - The reserved-argument check of `DllMain` at detach:
//!   [`ThunkAllocator::process_detach`]
//!
//! Skipped:
//! - `VirtualAlloc`, `VirtualProtect`, `VirtualFree`: OS memory management.
//! - `CRITICAL_SECTION` statics and `Enter/LeaveCriticalSection`: locking.
//! - `InterlockedIncrement` itself: the atomic primitive is the OS's job; the
//!   increment and comparison it guards are ported in [`PoolCounters::free`].
//! - The process-wide `current_pool` static: the allocator model is an instance,
//!   so the caller owns the process-wide state.
//! - `DllMain` attach handling (`DisableThreadLibraryCalls`): the caller owns
//!   process attach.
//! - Executing the generated thunk code: the model does not run machine code.
//! - Pass-through of the message arguments (`msg`, `wparam`, `lparam`) by the
//!   generated thunk: only the first-argument replacement is modeled.
//! - The `AtlThunkData_t` binary layout and the address-valued return of
//!   `AtlThunk_DataToCode`: the model is not byte-compatible with Wine.
//! - `VirtualAlloc` failure, which makes `AtlThunk_AllocateData` return NULL: the
//!   model has no allocation failure to inject.
//! - `TRACE` / `FIXME` logging.

mod allocator;
mod data;
mod encode;
mod error;
mod pool;

pub use allocator::ThunkAllocator;
pub use data::ThunkData;
pub use encode::{encode_aarch64, encode_i386, encode_x86_64};
pub use error::AtlThunkError;
pub use pool::{pool_capacity, thunk_code_offset, PoolCounters, ThunkHandle, ThunkPool};

/// Returns the deterministic forwarded argument printed by the headless
/// `target/oracle/wine/probes/atlthunk.c` probe.
///
/// Mirrors the first-argument replacement performed by the thunk code from
/// `alloc_thunk_pool`, reached through `AtlThunk_DataToCode`.
pub fn oracle_expected_output() -> String {
    let mut data = ThunkData::default();
    data.init_data(0, 0x1234_5678);
    format!(
        "forwarded_first_arg=0x{:08X}",
        data.forward_first_argument(0)
    )
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod allocator_checks;
