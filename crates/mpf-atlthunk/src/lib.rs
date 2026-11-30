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
//! - `AtlThunk_DataToCode` index-to-code offset: [`thunk_code_offset`]
//! - `AtlThunk_InitData` target and argument assignment: [`ThunkData::init_data`]
//! - The generated thunk's first-argument replacement (`alloc_thunk_pool`,
//!   exposed by `AtlThunk_DataToCode`): [`ThunkData::forward_first_argument`]
//!
//! Skipped:
//! - `VirtualAlloc`, `VirtualProtect`, `VirtualFree`: OS memory management.
//! - `CRITICAL_SECTION` statics and `Enter/LeaveCriticalSection`: locking.
//! - `InterlockedIncrement` itself: the atomic primitive is the OS's job; the
//!   increment and comparison it guards are ported in [`PoolCounters::free`].
//! - The `current_pool` global and `DllMain` attach/detach: process state.
//! - `TRACE` / `FIXME` and the unsupported-architecture stubs.

mod data;
mod encode;
mod pool;

pub use data::ThunkData;
pub use encode::{encode_aarch64, encode_i386, encode_x86_64};
pub use pool::{pool_capacity, thunk_code_offset, PoolCounters, ThunkHandle, ThunkPool};

/// Returns the deterministic forwarded argument printed by the headless
/// `oracle/wine/probes/atlthunk.c` probe.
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
