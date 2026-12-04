# Wine atlthunk port status

Reference: Wine 11.22, `dlls/atlthunk` (`atlthunk.c`, `atlthunk.spec`, `tests/atlthunk.c`).
The Wine DLL is a real implementation with no stubs beyond the `#else` unsupported-architecture
branch. This Rust crate is a **partial, headless model**: it reproduces the thunk layout,
pool bookkeeping and the `current_pool` lifecycle, but it does not allocate executable memory,
run generated machine code, or replace the Windows DLL.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `alloc_thunk_pool` (x86-64, i386, AArch64 branches) | Writes `struct thunk_code` per slot: RIP-relative load of the argument, then jump to the procedure | `encode_x86_64` (13 bytes), `encode_i386` (15 bytes), `encode_aarch64` (16 bytes) |
| `THUNK_POOL_SIZE` | `4096 / sizeof(struct thunk_code)` slots per page | `pool_capacity` (returns 0 for a zero-sized encoding) |
| `struct thunk_pool` `first_free` / `free_count` | Counters for allocation and release | `PoolCounters` |
| `AtlThunk_AllocateData` | Opens the current pool when absent, claims the next slot, clears `current_pool` when full | `ThunkAllocator::allocate`, `ThunkPool::allocate` |
| `AtlThunk_InitData` | Stores procedure and argument in the slot | `ThunkAllocator::init_data`, `ThunkData::init_data` |
| `AtlThunk_DataToCode` | Maps the slot to its thunk code | `ThunkAllocator::data_to_code`, which returns the byte offset of the thunk in the code array rather than an address |
| Generated call-through | Replaces the first argument, then jumps to `proc` with remaining arguments unchanged | `ThunkData::dispatch` models this through a caller-supplied safe callback; it does not execute machine code |
| `AtlThunk_FreeData` | Increments `free_count`; releases the page when it equals the slot count | `ThunkAllocator::free` (returns `true` when the page is released), `PoolCounters::free` |
| `DllMain`, `DLL_PROCESS_DETACH` | Releases the current pool when `free_count == first_free` and `reserved` is null | `ThunkAllocator::process_detach` |
| `#else` branch | Allocation returns NULL; the other functions do nothing | `ThunkAllocator::unsupported_architecture` (every allocation returns `UnsupportedArchitecture`) |
| `static struct thunk_pool *current_pool` | Process-wide pool pointer | Per-instance `ThunkAllocator`; the caller owns process-wide state |
| `tests/atlthunk.c`, `test_thunk_proc` | 513 thunks across two pools, calls through the thunk, then frees | `tests/atlthunk_conformance.rs` |

Skipped Wine behavior (not ported):

- `VirtualAlloc`, `VirtualProtect` (including the `PAGE_EXECUTE_READ` transition) and `VirtualFree`.
- `VirtualAlloc` failure, which makes `AtlThunk_AllocateData` return NULL. The model has no failure injection.
- `thunk_alloc_cs` and `Enter/LeaveCriticalSection`. The model uses `&mut self` instead.
- `InterlockedIncrement` as a primitive. Its increment and comparison are ported in `PoolCounters::free`.
- Executing the generated thunk code. `ThunkData::dispatch` safely models the call-through
  arguments using a callback, but does not execute the bytes or resolve the stored procedure
  address.
- `DllMain` attach handling (`DisableThreadLibraryCalls`). The caller owns process attach.
- The `AtlThunkData_t` binary layout. The Rust struct is not byte-compatible with Wine's.
- Address-valued `AtlThunk_DataToCode` return. The model returns an offset.
- `TRACE` and `FIXME` logging.

## Portable-model boundaries and safety adaptations

- **Handles are scoped to their allocator.** Wine's global pool accepts any `AtlThunkData_t`
  pointer. A `ThunkHandle` is valid only for the `ThunkAllocator` that issued it, and its
  fields are private, so it can be created only by `allocate`.
- **Released handles are rejected.** `data_to_code`, `data`, `init_data` and `free` return
  `InvalidHandle` for a released slot. Wine does not check this, so a use after free there
  is undefined behavior in C.
- **Double free is rejected.** Wine's `InterlockedIncrement` runs on every call, so a repeated
  free can release a page early or release it prematurely. The model returns `InvalidHandle`
  on the second free and changes no counter.
- **Slots are not reused.** Wine also does not reuse slots: `first_free` only increases.
- **Retired pools are released only by their last free.** A pool is retired when its last slot
  is claimed. Its page is released by `free` when the release count reaches the capacity.
  `free` returns `true` only for that release, and only retired pools can reach it. The
  current pool cannot reach full release without being retired.
- **Detach keeps retired pools.** Wine's `DllMain` releases only `current_pool` and leaks
  retired pools that still hold outstanding slots. The model matches that.
- **Allocation fails on invalid sizes.** `ThunkAllocator::new` rejects a code size that does
  not fit one 4096-byte page, and `ThunkPool::new` returns `None` for the same case.
- **Index bounds.** `ThunkHandle` is created only by `ThunkPool::allocate`, so its index is
  always below the slot count. The slot lookup in `active_slot` and `active_slot_mut` still
  uses `Vec::get`, which avoids a panic path in library code.

## Wine quirk

`DllMain` detach calls `VirtualFree(current_pool, ...)` without clearing `current_pool`, which
leaves a dangling pointer. The model sets `current = None` after a release. Whether Wine code
can reach `current_pool` after `DLL_PROCESS_DETACH` was not verified against a running Wine.

## Tests and sources

- `tests/atlthunk_conformance.rs`: `test_thunk_proc`, seeded from `dlls/atlthunk/tests/atlthunk.c`; it checks 513 configured thunks through the safe call-through model.
- `tests/atlthunk_api.rs`: public-API checks for unsupported architecture, reserved detach
  argument, and error messages.
- `src/allocator_checks.rs`, `src/edge_checks.rs`, `src/oracle_checks.rs` and the `#[cfg(test)]`
  modules in `src/data.rs` and `src/encode.rs`: in-crate unit tests. The `oracle_checks.rs`
  vectors are recorded output of the encoders, not Wine output.
- `oracle_expected_output()` in `src/lib.rs` matches the headless probe
  `target/oracle/wine/probes/atlthunk.c`, which prints `forwarded_first_arg=0x12345678`. It is
  used by `crates/mpf-conformance/src/oracle.rs`.

Evidence outside the repo (not checked in): Wine's `tests/atlthunk.c` was built with
`x86_64-w64-mingw32-gcc` and a shim `wine/test.h`, then run under `/usr/bin/wine`. The run
reported `shim passes=3078 failures=0` (513 cases × 6 checks). The probe above also matched
under Wine. Both logs are in `target/tmp/mpf-atlthunk/oracle/`.

## Status

Partial. The skipped list above is the complete set of unported behavior. Executing the
thunks and running the OS memory and locking paths would require `unsafe` and platform code
that this crate does not contain.
