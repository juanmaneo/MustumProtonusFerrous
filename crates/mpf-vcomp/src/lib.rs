//! Port of the deterministic logic in Wine's `dlls/vcomp/main.c`.
//!
//! Ported:
//! - [`atomic`]: the value stored by each `_vcomp_atomic_*` entry point, including the x86
//!   shift-count masking and the division traps.
//! - [`reduction`]: the value stored by each `_vcomp_reduction_{i1,i2,i4,i8,r4,r8}` loop.
//! - [`schedule`]: `_vcomp_for_static_simple_init{,_i8}`, `_vcomp_for_static_init{,_i8}`,
//!   `_vcomp_for_dynamic_init` and `_vcomp_for_dynamic_next`.
//! - [`vect`]: the `nargs` check and serial-fallback test of `C2VectParallel`, and the static and
//!   dynamic range split of `c2vectparallel_wrapper`.
//! - [`workshare`]: `_vcomp_single_begin`, `_vcomp_sections_init` and `_vcomp_sections_next`.
//! - [`runtime`]: the processor count, team-size defaults, nesting flag, `omp_get_wtime` and
//!   `omp_get_wtick`.
//! - [`thread`]: the per-thread state, the team barrier, `omp_get_num_threads`, and the team and
//!   flags that `_vcomp_fork` computes.
//! - [`lock`]: `omp_set_lock`, `omp_unset_lock`, `omp_test_lock`, and the nest-lock forms.
//!
//! Skipped (not ported, with the reason):
//! - Worker threads, the idle-thread pool, `CreateThread` and the condition variables. The fork
//!   computes the team and its flags, and the caller runs the members.
//! - The `vcomp_section` critical section and `_vcomp_barrier` blocking. The barrier arrival is
//!   ported, and a waiter re-checks `Team::released` with the caller's own wait.
//! - Thread-local storage (`vcomp_init_thread_data`) and the `_vcomp_enter_critsect` pointer CAS.
//!   The caller holds the state each thread owns.
//! - `_vcomp_fork`'s variadic argument list and the `_vcomp_fork_call_wrapper` assembly. Those
//!   move the caller's arguments to the body and depend on the C calling convention.
//! - `c2vectparallel_wrapper`'s thread launch. Only its range split is ported in [`vect`].
//! - `DllMain`, `fork.c` and the stub exports. The alias crates record the stub-only entries.
//!
//! Divergences from C:
//! - Thread numbers and team sizes are `u32`, and team sizes are `NonZeroU32`, so a team of zero
//!   cannot be constructed. Signed arithmetic that can overflow in C is done with wrapping
//!   operations, which is what the compiled code computes. The oracle excludes those inputs.
//! - Where the C leaves an output untouched on an early return, the port returns `None` or an
//!   explicit `Option`.
//! - [`schedule`] and [`vect`] divide by a team size or a step. A zero there is a caller error
//!   and panics, as the C division traps. The team sizes from [`runtime`] and [`thread`] are
//!   `NonZeroU32`, so the crate's own callers never pass zero.

pub mod atomic;
pub mod lock;
pub mod reduction;
pub mod runtime;
pub mod schedule;
pub mod thread;
pub mod vect;
pub mod workshare;

/// `VCOMP_DYNAMIC_FLAGS_STATIC`.
pub const DYNAMIC_FLAGS_STATIC: u32 = 0x01;
/// `VCOMP_DYNAMIC_FLAGS_CHUNKED`.
pub const DYNAMIC_FLAGS_CHUNKED: u32 = 0x02;
/// `VCOMP_DYNAMIC_FLAGS_GUIDED`.
pub const DYNAMIC_FLAGS_GUIDED: u32 = 0x03;
/// `VCOMP_DYNAMIC_FLAGS_INCREMENT`.
pub const DYNAMIC_FLAGS_INCREMENT: u32 = 0x40;

/// `(int)(a - b) > 0`: the wrap-aware ordering of the generation counters.
pub fn is_after(a: u32, b: u32) -> bool {
    (a.wrapping_sub(b) as i32) > 0
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
