//! Public-API limits derived from Wine 11.22's vdmdbg.c and vdmdbg.spec.
//! These are source-derived expectations, not results from executing Wine or DOS.

use mpf_vdmdbg::{
    export_kind, vdm_break_thread, vdm_detect_wow, vdm_enum_process_wow, vdm_enum_task_wow,
    vdm_enum_task_wow_ex, vdm_get_module_selector, vdm_get_pointer, vdm_get_selector_module,
    vdm_get_thread_context, vdm_get_thread_selector_entry, vdm_global_first, vdm_global_next,
    vdm_kill_wow, vdm_module_first, vdm_module_next, vdm_process_exception, vdm_set_thread_context,
    vdm_start_task_in_wow, vdm_terminate_task_wow, ExportKind, StubException, EXPORTS,
};

const WINE_EXPORTS: [(&str, ExportKind); 19] = [
    ("VDMBreakThread", ExportKind::Stub),
    ("VDMDetectWOW", ExportKind::Stub),
    ("VDMEnumProcessWOW", ExportKind::Stdcall),
    ("VDMEnumTaskWOW", ExportKind::Stdcall),
    ("VDMEnumTaskWOWEx", ExportKind::Stub),
    ("VDMGetModuleSelector", ExportKind::Stub),
    ("VDMGetPointer", ExportKind::Stub),
    ("VDMGetSelectorModule", ExportKind::Stub),
    ("VDMGetThreadContext", ExportKind::Stub),
    ("VDMGetThreadSelectorEntry", ExportKind::Stub),
    ("VDMGlobalFirst", ExportKind::Stub),
    ("VDMGlobalNext", ExportKind::Stub),
    ("VDMKillWOW", ExportKind::Stub),
    ("VDMModuleFirst", ExportKind::Stub),
    ("VDMModuleNext", ExportKind::Stub),
    ("VDMProcessException", ExportKind::Stub),
    ("VDMSetThreadContext", ExportKind::Stub),
    ("VDMStartTaskInWOW", ExportKind::Stub),
    ("VDMTerminateTaskWOW", ExportKind::Stub),
];

type StubExport = (&'static str, fn() -> StubException);

const STUB_EXPORTS: [StubExport; 17] = [
    ("VDMBreakThread", vdm_break_thread),
    ("VDMDetectWOW", vdm_detect_wow),
    ("VDMEnumTaskWOWEx", vdm_enum_task_wow_ex),
    ("VDMGetModuleSelector", vdm_get_module_selector),
    ("VDMGetPointer", vdm_get_pointer),
    ("VDMGetSelectorModule", vdm_get_selector_module),
    ("VDMGetThreadContext", vdm_get_thread_context),
    ("VDMGetThreadSelectorEntry", vdm_get_thread_selector_entry),
    ("VDMGlobalFirst", vdm_global_first),
    ("VDMGlobalNext", vdm_global_next),
    ("VDMKillWOW", vdm_kill_wow),
    ("VDMModuleFirst", vdm_module_first),
    ("VDMModuleNext", vdm_module_next),
    ("VDMProcessException", vdm_process_exception),
    ("VDMSetThreadContext", vdm_set_thread_context),
    ("VDMStartTaskInWOW", vdm_start_task_in_wow),
    ("VDMTerminateTaskWOW", vdm_terminate_task_wow),
];

#[test]
fn process_enumeration_returns_zero_as_in_wine() {
    assert_eq!(
        vdm_enum_process_wow(),
        0,
        "Wine's process enumerator returns zero, not a fabricated WOW process count"
    );
}

#[test]
fn task_enumeration_returns_zero_as_in_wine() {
    assert_eq!(
        vdm_enum_task_wow(),
        0,
        "Wine's task enumerator returns zero, not a fabricated DOS task count"
    );
}

#[test]
fn export_surface_preserves_the_wine_spec_order_and_stub_classification() {
    assert_eq!(
        EXPORTS, WINE_EXPORTS,
        "the public table must match all 19 Wine 11.22 spec entries, including their export kinds"
    );
}

#[test]
fn export_lookup_preserves_the_wine_spec_classification() {
    for (name, expected_kind) in WINE_EXPORTS {
        assert_eq!(
            export_kind(name),
            Some(expected_kind),
            "{name} must retain its Wine 11.22 export kind"
        );
    }
}

#[test]
fn export_lookup_requires_an_exact_export_name() {
    for invalid_name in [
        "",
        "vdmgetpointer",
        "VDMGetPointerA",
        "VDMGetPointerW",
        "VDMGetPointer\0",
        " VDMGetPointer",
        "VDMGetPointer ",
    ] {
        assert_eq!(
            export_kind(invalid_name),
            None,
            "{invalid_name:?} is not an exact vdmdbg.spec export name"
        );
    }
}

#[test]
fn unsupported_exports_return_stub_records_not_selector_or_vdm_results() {
    for (name, invoke_stub) in STUB_EXPORTS {
        assert_eq!(
            invoke_stub(),
            StubException {
                code: 0x8000_0100,
                flags: 0x1,
                number_parameters: 2,
                module: "vdmdbg.dll",
                function: name,
            },
            "{name} must describe its noncontinuable Wine stub exception, not report VDM success"
        );
    }
}
