//! vcomp90 subset for MPF: the forwarder table of Wine's `dlls/vcomp90/vcomp90.spec`.
//!
//! `dlls/vcomp90/Makefile.in` sets only `MODULE`. It has no `PARENTSRC` and no C sources. The
//! spec forwards 104 exports to `vcomp.<name>` in `vcomp.dll`, whose bodies are in `dlls/vcomp`.
//! `mpf-vcomp` ports those bodies, and this crate re-exports that port.
//!
//! Forwarded to `vcomp` and ported by `mpf-vcomp`, under the Rust names of the same family:
//! - `_vcomp_atomic_<op>_<type>`: [`atomic`], for example `_vcomp_atomic_add_i4` is
//!   `atomic::add_i4`.
//! - `_vcomp_reduction_{i1,i2,i4,i8,r4,r8}` and `_vcomp_reduction_u{1,2,4,8}`: [`reduction`].
//!   The `u` forms forward to `vcomp._vcomp_reduction_u*` and are not same-DLL aliases in this
//!   spec, so they resolve in `vcomp` and not here.
//! - `_vcomp_for_static_simple_init`, `_vcomp_for_static_init`, `_vcomp_for_dynamic_init` and
//!   `_vcomp_for_dynamic_next` (the `_i8` forms are stubs, see below): [`schedule`].
//! - `_vcomp_single_begin`, `_vcomp_sections_init` and `_vcomp_sections_next`: [`workshare`].
//! - `omp_get_*`, `omp_set_num_threads` and `omp_get_wtime`/`omp_get_wtick`: [`runtime`] and
//!   [`thread`].
//! - `omp_*_lock` and `omp_*_nest_lock`: [`lock`].
//!
//! - `_vcomp_master_begin` is [`thread::ThreadState::master_begin`]. `_vcomp_barrier` is ported only
//!   as the arrival step, [`thread::Team::arrive`].
//!
//! Forwarded, not ported by name in `mpf-vcomp`: the thread launch and worker pool behind
//! `_vcomp_fork`, the blocking part of `_vcomp_barrier`, `_vcomp_master_end`, `_vcomp_flush`,
//! the critical section exports, `_vcomp_get_thread_num`, `_vcomp_set_num_threads`, and the
//! `_vcomp_for_static_end` and `_vcomp_single_end` exits. The reasons are in the `mpf-vcomp`
//! crate documentation.
//!
//! Stub-only (`@ stub`, no forwarder, so the spec has no target and the 8 names are not
//! ported):
//! - `_vcomp_copyprivate_broadcast`, `_vcomp_copyprivate_receive`, `_vcomp_for_dynamic_init_i8`,
//!   `_vcomp_for_dynamic_next_i8`, `_vcomp_master_barrier`, `_vcomp_ordered_begin`,
//!   `_vcomp_ordered_end` and `_vcomp_ordered_loop_end`.

pub use mpf_vcomp::{atomic, lock, reduction, runtime, schedule, thread, workshare};

/// Wine module name of this DLL.
pub const MODULE: &str = "vcomp90.dll";
/// Number of declarations in `vcomp90.spec`: 104 forwarders and 8 stubs.
pub const EXPORT_DECLARATIONS: usize = 112;
/// Number of `@ stub` declarations in `vcomp90.spec`.
pub const STUB_DECLARATIONS: usize = 8;
/// `vcomp90` has no C sources of its own, so its build contract lists none.
pub const BUILD_INPUTS: usize = 0;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "vcomp90.dll");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (112, 8, 0)
        );
    }
}
