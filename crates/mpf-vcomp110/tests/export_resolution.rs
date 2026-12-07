use mpf_vcomp110::{
    find_export, resolve_export, DllExports, Export, ExportKind, BUILD_INPUTS, EXPORTS,
    EXPORT_DECLARATIONS, MODULE, STUB_DECLARATIONS, VCOMP110,
};

static BROKEN_TABLE: [Export; 1] = [Export {
    name: "broken_alias",
    kind: ExportKind::Alias("missing_target"),
}];

static CYCLIC_TABLE: [Export; 2] = [
    Export {
        name: "ping",
        kind: ExportKind::Alias("pong"),
    },
    Export {
        name: "pong",
        kind: ExportKind::Alias("ping"),
    },
];

#[test]
fn exposes_the_reference_dll_export_set() {
    const REFERENCE_EXPORTS: &str = "C2VectParallel
_vcomp_atomic_add_i1 _vcomp_atomic_add_i2 _vcomp_atomic_add_i4 _vcomp_atomic_add_i8
_vcomp_atomic_add_r4 _vcomp_atomic_add_r8 _vcomp_atomic_and_i1 _vcomp_atomic_and_i2
_vcomp_atomic_and_i4 _vcomp_atomic_and_i8 _vcomp_atomic_div_i1 _vcomp_atomic_div_i2
_vcomp_atomic_div_i4 _vcomp_atomic_div_i8 _vcomp_atomic_div_r4 _vcomp_atomic_div_r8
_vcomp_atomic_div_ui1 _vcomp_atomic_div_ui2 _vcomp_atomic_div_ui4 _vcomp_atomic_div_ui8
_vcomp_atomic_mul_i1 _vcomp_atomic_mul_i2 _vcomp_atomic_mul_i4 _vcomp_atomic_mul_i8
_vcomp_atomic_mul_r4 _vcomp_atomic_mul_r8 _vcomp_atomic_or_i1 _vcomp_atomic_or_i2
_vcomp_atomic_or_i4 _vcomp_atomic_or_i8 _vcomp_atomic_shl_i1 _vcomp_atomic_shl_i2
_vcomp_atomic_shl_i4 _vcomp_atomic_shl_i8 _vcomp_atomic_shr_i1 _vcomp_atomic_shr_i2
_vcomp_atomic_shr_i4 _vcomp_atomic_shr_i8 _vcomp_atomic_shr_ui1 _vcomp_atomic_shr_ui2
_vcomp_atomic_shr_ui4 _vcomp_atomic_shr_ui8 _vcomp_atomic_sub_i1 _vcomp_atomic_sub_i2
_vcomp_atomic_sub_i4 _vcomp_atomic_sub_i8 _vcomp_atomic_sub_r4 _vcomp_atomic_sub_r8
_vcomp_atomic_xor_i1 _vcomp_atomic_xor_i2 _vcomp_atomic_xor_i4 _vcomp_atomic_xor_i8
_vcomp_barrier _vcomp_copyprivate_broadcast _vcomp_copyprivate_receive
_vcomp_enter_critsect _vcomp_flush _vcomp_for_dynamic_init _vcomp_for_dynamic_init_i8
_vcomp_for_dynamic_next _vcomp_for_dynamic_next_i8 _vcomp_for_static_end
_vcomp_for_static_init _vcomp_for_static_init_i8 _vcomp_for_static_simple_init
_vcomp_for_static_simple_init_i8 _vcomp_fork _vcomp_get_thread_num _vcomp_leave_critsect
_vcomp_master_barrier _vcomp_master_begin _vcomp_master_end _vcomp_ordered_begin
_vcomp_ordered_end _vcomp_ordered_loop_end _vcomp_reduction_i1 _vcomp_reduction_i2
_vcomp_reduction_i4 _vcomp_reduction_i8 _vcomp_reduction_r4 _vcomp_reduction_r8
_vcomp_reduction_u1 _vcomp_reduction_u2 _vcomp_reduction_u4 _vcomp_reduction_u8
_vcomp_sections_init _vcomp_sections_next _vcomp_set_num_threads _vcomp_single_begin
_vcomp_single_end omp_destroy_lock omp_destroy_nest_lock omp_get_dynamic
omp_get_max_threads omp_get_nested omp_get_num_procs omp_get_num_threads
omp_get_thread_num omp_get_wtick omp_get_wtime omp_in_parallel omp_init_lock
omp_init_nest_lock omp_set_dynamic omp_set_lock omp_set_nest_lock omp_set_nested
omp_set_num_threads omp_test_lock omp_test_nest_lock omp_unset_lock omp_unset_nest_lock";
    let expected: Vec<_> = REFERENCE_EXPORTS.split_whitespace().collect();
    let actual: Vec<_> = EXPORTS.iter().map(|export| export.name).collect();
    assert_eq!(actual, expected);

    assert_eq!(MODULE, "vcomp110.dll");
    assert_eq!(VCOMP110.module, "vcomp110.dll");
    assert_eq!(VCOMP110.exports, EXPORTS);
    assert_eq!(
        (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
        (113, 8, 2)
    );
    assert_eq!(EXPORTS.len(), 113);
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|e| e.kind == ExportKind::Stub)
            .count(),
        8
    );
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|e| matches!(e.kind, ExportKind::Alias(_)))
            .count(),
        6
    );
}

#[test]
fn resolves_wine_spec_aliases_to_their_local_implementations() {
    let aliases = [
        ("_vcomp_reduction_u1", "_vcomp_reduction_i1"),
        ("_vcomp_reduction_u2", "_vcomp_reduction_i2"),
        ("_vcomp_reduction_u4", "_vcomp_reduction_i4"),
        ("_vcomp_reduction_u8", "_vcomp_reduction_i8"),
        ("omp_destroy_nest_lock", "omp_destroy_lock"),
        ("omp_init_nest_lock", "omp_init_lock"),
    ];

    for (alias, target) in aliases {
        assert_eq!(find_export(alias).unwrap().kind, ExportKind::Alias(target));
        let target_export = find_export(target).unwrap();
        assert_eq!(target_export.kind, ExportKind::Implemented);
        assert_eq!(resolve_export(alias), Some(target_export));
        assert_eq!(VCOMP110.resolve(alias), Some(target_export));
    }
}

#[test]
fn finds_and_resolves_regular_and_stub_exports_without_changing_them() {
    for name in [
        "C2VectParallel",
        "_vcomp_get_thread_num",
        "omp_get_num_threads",
    ] {
        let export = find_export(name).unwrap();
        assert_eq!(export.kind, ExportKind::Implemented);
        assert_eq!(resolve_export(name), Some(export));
    }

    for name in [
        "_vcomp_copyprivate_broadcast",
        "_vcomp_copyprivate_receive",
        "_vcomp_for_dynamic_init_i8",
        "_vcomp_for_dynamic_next_i8",
        "_vcomp_master_barrier",
        "_vcomp_ordered_begin",
        "_vcomp_ordered_end",
        "_vcomp_ordered_loop_end",
    ] {
        let export = find_export(name).unwrap();
        assert_eq!(export.kind, ExportKind::Stub);
        assert_eq!(resolve_export(name), Some(export));
    }
}

#[test]
fn export_resolution_is_exact_and_missing_alias_targets_do_not_resolve() {
    assert!(find_export("OMP_GET_NUM_THREADS").is_none());
    assert!(find_export("not_an_export").is_none());
    assert!(resolve_export("not_an_export").is_none());

    let dll = DllExports {
        module: "test.dll",
        exports: &BROKEN_TABLE,
    };
    assert!(dll.resolve("broken_alias").is_none());
}

#[test]
fn alias_cycle_does_not_resolve() {
    let dll = DllExports {
        module: "test.dll",
        exports: &CYCLIC_TABLE,
    };
    assert!(dll.find("ping").is_some());
    assert!(dll.resolve("ping").is_none());
    assert!(dll.resolve("pong").is_none());
}
