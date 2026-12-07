//! vcomp120 subset for MPF: the export table of Wine's `dlls/vcomp120/vcomp120.spec`, built from
//! the `dlls/vcomp` sources.
//!
//! `dlls/vcomp120/Makefile.in` sets `PARENTSRC = ../vcomp`, so its C bodies are `fork.c` and
//! `main.c` from `dlls/vcomp`. The spec declares 113 exports: `C2VectParallel` and the 112 that
//! `vcomp100.spec` declares, of which 8 are `@ stub`. This crate re-exports the `mpf-vcomp` port
//! of those bodies and does not reimplement them.
//!
//! Ported in `mpf-vcomp`, reachable through this crate:
//! - `_vcomp_atomic_<op>_<type>`: [`atomic`], for example `_vcomp_atomic_add_i4` is
//!   `atomic::add_i4`.
//! - `_vcomp_reduction_{i1,i2,i4,i8,r4,r8}`: [`reduction`]. `_vcomp_reduction_u{1,2,4,8}` is a
//!   same-DLL alias of the `i` form in this spec, so it resolves to the same combine.
//! - `C2VectParallel`: [`vect`], the `nargs` check, the serial-fallback test and the range split.
//!   The thread launch of `c2vectparallel_wrapper` is not ported.
//! - `_vcomp_for_static_simple_init`, `_vcomp_for_static_init`, `_vcomp_for_dynamic_init` and
//!   `_vcomp_for_dynamic_next`: [`schedule`].
//! - `_vcomp_single_begin`, `_vcomp_sections_init` and `_vcomp_sections_next`: [`workshare`].
//! - `omp_get_*` and `omp_set_num_threads`, with the processor count and wall clock: [`runtime`]
//!   and [`thread`].
//! - `omp_set_lock`, `omp_unset_lock`, `omp_test_lock` and the nest-lock forms: [`lock`].
//!   `omp_destroy_nest_lock` and `omp_init_nest_lock` alias `omp_destroy_lock` and
//!   `omp_init_lock` in this spec.
//!
//! Not ported by name in `mpf-vcomp`: the thread launch and worker pool behind `_vcomp_fork`,
//! the blocking part of `_vcomp_barrier`, `_vcomp_master_end`, `_vcomp_flush`, the critical
//! section exports, `_vcomp_get_thread_num`, `_vcomp_set_num_threads`, and the
//! `_vcomp_for_static_end` and `_vcomp_single_end` exits. `_vcomp_master_begin` is
//! [`thread::ThreadState::master_begin`], and `_vcomp_barrier`'s arrival step is
//! [`thread::Team::arrive`]. The reasons are in the `mpf-vcomp` crate documentation.
//!
//! Stub-only (`@ stub`, no port and no target in the spec):
//! - `_vcomp_copyprivate_broadcast`, `_vcomp_copyprivate_receive`, `_vcomp_for_dynamic_init_i8`,
//!   `_vcomp_for_dynamic_next_i8`, `_vcomp_master_barrier`, `_vcomp_ordered_begin`,
//!   `_vcomp_ordered_end` and `_vcomp_ordered_loop_end`.

pub use mpf_vcomp::{atomic, lock, reduction, runtime, schedule, thread, vect, workshare};

/// Wine module name of this DLL.
pub const MODULE: &str = "vcomp120.dll";
/// Number of declarations in `vcomp120.spec`, including `C2VectParallel`.
pub const EXPORT_DECLARATIONS: usize = 113;
/// Number of `@ stub` declarations in `vcomp120.spec`.
pub const STUB_DECLARATIONS: usize = 8;
/// `fork.c` and `main.c` from `dlls/vcomp`, as listed by `Makefile.in`.
pub const BUILD_INPUTS: usize = 2;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "vcomp120.dll");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (113, 8, 2)
        );
    }
}
