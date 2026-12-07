//! vcomp110 subset for MPF: the export table of Wine's `dlls/vcomp110/vcomp110.spec`, with the
//! local alias-resolution model, built from the `dlls/vcomp` sources.
//!
//! `dlls/vcomp110/Makefile.in` sets `PARENTSRC = ../vcomp`, so its C bodies are `fork.c` and
//! `main.c` from `dlls/vcomp`. `mpf-vcomp` ports the deterministic parts of those files, and this
//! crate re-exports that port.
//!
//! The Wine spec has no DLL-to-DLL forwarders. Its trailing alias names point to other
//! exports in this same DLL; [`DllExports::resolve`] follows those edges to the
//! implementation export.
//!
//! The `Implemented` kind in [`EXPORTS`] means a non-stub declaration, not a complete port. The
//! ported parts are reachable through the re-exported modules below:
//! - `_vcomp_atomic_<op>_<type>`: [`atomic`].
//! - `_vcomp_reduction_{i1,i2,i4,i8,r4,r8}`: [`reduction`]. `_vcomp_reduction_u{1,2,4,8}` alias
//!   the `i` forms in this spec.
//! - `C2VectParallel`: [`vect`], the range split. The thread launch is not ported.
//! - `_vcomp_for_static_simple_init`, `_vcomp_for_static_init`, `_vcomp_for_dynamic_init` and
//!   `_vcomp_for_dynamic_next`: [`schedule`].
//! - `_vcomp_single_begin`, `_vcomp_sections_init` and `_vcomp_sections_next`: [`workshare`].
//! - `omp_get_*` and `omp_set_num_threads`: [`runtime`] and [`thread`].
//! - `omp_set_lock`, `omp_unset_lock`, `omp_test_lock` and the nest-lock forms: [`lock`]. The
//!   `omp_destroy_nest_lock` and `omp_init_nest_lock` aliases resolve to `omp_destroy_lock` and
//!   `omp_init_lock`.
//!
//! Not ported by name in `mpf-vcomp`: the thread launch and worker pool behind `_vcomp_fork`,
//! the blocking part of `_vcomp_barrier`, `_vcomp_master_end`, `_vcomp_flush`, the critical
//! section exports, `_vcomp_get_thread_num`, `_vcomp_set_num_threads`, and the
//! `_vcomp_for_static_end` and `_vcomp_single_end` exits. The 8 `@ stub` exports
//! (`_vcomp_copyprivate_*`, `_vcomp_for_dynamic_*_i8`, `_vcomp_master_barrier` and
//! `_vcomp_ordered_*`) have only their table entries here.

pub use mpf_vcomp::{atomic, lock, reduction, runtime, schedule, thread, vect, workshare};

pub const MODULE: &str = "vcomp110.dll";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// A non-stub `cdecl` or `varargs` export declared by the Wine spec.
    Implemented,
    /// A Wine `@ stub` export.
    Stub,
    /// An export alias targeting another name in this DLL.
    Alias(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub name: &'static str,
    pub kind: ExportKind,
}

/// The exports belonging to one DLL and the logic for looking them up and resolving aliases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DllExports {
    pub module: &'static str,
    pub exports: &'static [Export],
}

impl DllExports {
    /// Finds an export by its exact, case-sensitive name, as `GetProcAddress` does.
    pub fn find(&self, name: &str) -> Option<&'static Export> {
        self.exports.iter().find(|export| export.name == name)
    }

    /// Follows same-DLL aliases and returns the terminal implemented or stub export.
    /// Returns `None` for an unknown name, missing alias target, or alias cycle.
    pub fn resolve(&self, name: &str) -> Option<&'static Export> {
        let mut export = self.find(name)?;
        for _ in 0..=self.exports.len() {
            match export.kind {
                ExportKind::Alias(target) => export = self.find(target)?,
                ExportKind::Implemented | ExportKind::Stub => return Some(export),
            }
        }
        None
    }
}

macro_rules! implemented {
    ($name:literal) => {
        Export {
            name: $name,
            kind: ExportKind::Implemented,
        }
    };
}

macro_rules! stub {
    ($name:literal) => {
        Export {
            name: $name,
            kind: ExportKind::Stub,
        }
    };
}

macro_rules! alias {
    ($name:literal, $target:literal) => {
        Export {
            name: $name,
            kind: ExportKind::Alias($target),
        }
    };
}

/// All entries from `vcomp110.spec`, in Wine spec order.
pub const EXPORTS: &[Export] = &[
    implemented!("C2VectParallel"),
    implemented!("_vcomp_atomic_add_i1"),
    implemented!("_vcomp_atomic_add_i2"),
    implemented!("_vcomp_atomic_add_i4"),
    implemented!("_vcomp_atomic_add_i8"),
    implemented!("_vcomp_atomic_add_r4"),
    implemented!("_vcomp_atomic_add_r8"),
    implemented!("_vcomp_atomic_and_i1"),
    implemented!("_vcomp_atomic_and_i2"),
    implemented!("_vcomp_atomic_and_i4"),
    implemented!("_vcomp_atomic_and_i8"),
    implemented!("_vcomp_atomic_div_i1"),
    implemented!("_vcomp_atomic_div_i2"),
    implemented!("_vcomp_atomic_div_i4"),
    implemented!("_vcomp_atomic_div_i8"),
    implemented!("_vcomp_atomic_div_r4"),
    implemented!("_vcomp_atomic_div_r8"),
    implemented!("_vcomp_atomic_div_ui1"),
    implemented!("_vcomp_atomic_div_ui2"),
    implemented!("_vcomp_atomic_div_ui4"),
    implemented!("_vcomp_atomic_div_ui8"),
    implemented!("_vcomp_atomic_mul_i1"),
    implemented!("_vcomp_atomic_mul_i2"),
    implemented!("_vcomp_atomic_mul_i4"),
    implemented!("_vcomp_atomic_mul_i8"),
    implemented!("_vcomp_atomic_mul_r4"),
    implemented!("_vcomp_atomic_mul_r8"),
    implemented!("_vcomp_atomic_or_i1"),
    implemented!("_vcomp_atomic_or_i2"),
    implemented!("_vcomp_atomic_or_i4"),
    implemented!("_vcomp_atomic_or_i8"),
    implemented!("_vcomp_atomic_shl_i1"),
    implemented!("_vcomp_atomic_shl_i2"),
    implemented!("_vcomp_atomic_shl_i4"),
    implemented!("_vcomp_atomic_shl_i8"),
    implemented!("_vcomp_atomic_shr_i1"),
    implemented!("_vcomp_atomic_shr_i2"),
    implemented!("_vcomp_atomic_shr_i4"),
    implemented!("_vcomp_atomic_shr_i8"),
    implemented!("_vcomp_atomic_shr_ui1"),
    implemented!("_vcomp_atomic_shr_ui2"),
    implemented!("_vcomp_atomic_shr_ui4"),
    implemented!("_vcomp_atomic_shr_ui8"),
    implemented!("_vcomp_atomic_sub_i1"),
    implemented!("_vcomp_atomic_sub_i2"),
    implemented!("_vcomp_atomic_sub_i4"),
    implemented!("_vcomp_atomic_sub_i8"),
    implemented!("_vcomp_atomic_sub_r4"),
    implemented!("_vcomp_atomic_sub_r8"),
    implemented!("_vcomp_atomic_xor_i1"),
    implemented!("_vcomp_atomic_xor_i2"),
    implemented!("_vcomp_atomic_xor_i4"),
    implemented!("_vcomp_atomic_xor_i8"),
    implemented!("_vcomp_barrier"),
    stub!("_vcomp_copyprivate_broadcast"),
    stub!("_vcomp_copyprivate_receive"),
    implemented!("_vcomp_enter_critsect"),
    implemented!("_vcomp_flush"),
    implemented!("_vcomp_for_dynamic_init"),
    stub!("_vcomp_for_dynamic_init_i8"),
    implemented!("_vcomp_for_dynamic_next"),
    stub!("_vcomp_for_dynamic_next_i8"),
    implemented!("_vcomp_for_static_end"),
    implemented!("_vcomp_for_static_init"),
    implemented!("_vcomp_for_static_init_i8"),
    implemented!("_vcomp_for_static_simple_init"),
    implemented!("_vcomp_for_static_simple_init_i8"),
    implemented!("_vcomp_fork"),
    implemented!("_vcomp_get_thread_num"),
    implemented!("_vcomp_leave_critsect"),
    stub!("_vcomp_master_barrier"),
    implemented!("_vcomp_master_begin"),
    implemented!("_vcomp_master_end"),
    stub!("_vcomp_ordered_begin"),
    stub!("_vcomp_ordered_end"),
    stub!("_vcomp_ordered_loop_end"),
    implemented!("_vcomp_reduction_i1"),
    implemented!("_vcomp_reduction_i2"),
    implemented!("_vcomp_reduction_i4"),
    implemented!("_vcomp_reduction_i8"),
    implemented!("_vcomp_reduction_r4"),
    implemented!("_vcomp_reduction_r8"),
    alias!("_vcomp_reduction_u1", "_vcomp_reduction_i1"),
    alias!("_vcomp_reduction_u2", "_vcomp_reduction_i2"),
    alias!("_vcomp_reduction_u4", "_vcomp_reduction_i4"),
    alias!("_vcomp_reduction_u8", "_vcomp_reduction_i8"),
    implemented!("_vcomp_sections_init"),
    implemented!("_vcomp_sections_next"),
    implemented!("_vcomp_set_num_threads"),
    implemented!("_vcomp_single_begin"),
    implemented!("_vcomp_single_end"),
    implemented!("omp_destroy_lock"),
    alias!("omp_destroy_nest_lock", "omp_destroy_lock"),
    implemented!("omp_get_dynamic"),
    implemented!("omp_get_max_threads"),
    implemented!("omp_get_nested"),
    implemented!("omp_get_num_procs"),
    implemented!("omp_get_num_threads"),
    implemented!("omp_get_thread_num"),
    implemented!("omp_get_wtick"),
    implemented!("omp_get_wtime"),
    implemented!("omp_in_parallel"),
    implemented!("omp_init_lock"),
    alias!("omp_init_nest_lock", "omp_init_lock"),
    implemented!("omp_set_dynamic"),
    implemented!("omp_set_lock"),
    implemented!("omp_set_nest_lock"),
    implemented!("omp_set_nested"),
    implemented!("omp_set_num_threads"),
    implemented!("omp_test_lock"),
    implemented!("omp_test_nest_lock"),
    implemented!("omp_unset_lock"),
    implemented!("omp_unset_nest_lock"),
];

/// The per-DLL export table for `vcomp110.dll`.
pub const VCOMP110: DllExports = DllExports {
    module: MODULE,
    exports: EXPORTS,
};

/// Number of declarations in `vcomp110.spec`.
pub const EXPORT_DECLARATIONS: usize = EXPORTS.len();
pub const STUB_DECLARATIONS: usize = 8;
/// `fork.c` and `main.c` from `dlls/vcomp` are listed in `Makefile.in`.
pub const BUILD_INPUTS: usize = 2;

/// Looks up an export in `vcomp110.dll` by its exact, case-sensitive name.
pub fn find_export(name: &str) -> Option<&'static Export> {
    VCOMP110.find(name)
}

/// Resolves an export name through any same-DLL aliases to its terminal export.
pub fn resolve_export(name: &str) -> Option<&'static Export> {
    VCOMP110.resolve(name)
}
