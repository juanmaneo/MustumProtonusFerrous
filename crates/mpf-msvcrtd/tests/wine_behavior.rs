use mpf_msvcrtd::{
    crt_assert_busy, crt_break_alloc, crt_check_memory, crt_dbg_flag, crt_dbg_report,
    crt_dump_memory_leaks, crt_set_break_alloc, crt_set_dbg_flag, crt_set_dump_client,
    crt_set_report_hook, crt_set_report_mode, resolve_export_target, ExportTarget, EXPORTS,
    INITIAL_CRT_ASSERT_BUSY, INITIAL_CRT_BREAK_ALLOC, INITIAL_CRT_DBG_FLAG, SPEC_STUB_DECLARATIONS,
};

#[test]
fn debug_globals_and_setters_follow_wine_source() {
    assert_eq!(crt_assert_busy(), INITIAL_CRT_ASSERT_BUSY);
    assert_eq!(crt_break_alloc(), INITIAL_CRT_BREAK_ALLOC);
    assert_eq!(crt_dbg_flag(), INITIAL_CRT_DBG_FLAG);

    assert_eq!(crt_set_break_alloc(0x1234), INITIAL_CRT_BREAK_ALLOC);
    assert_eq!(crt_break_alloc(), 0x1234);
    assert_eq!(crt_set_break_alloc(-1), 0x1234);

    assert_eq!(crt_set_dbg_flag(0x21), INITIAL_CRT_DBG_FLAG);
    assert_eq!(crt_dbg_flag(), 0x21);
    assert_eq!(crt_set_dbg_flag(0), 0x21);
}

#[test]
fn debug_noops_match_wine_source_returns() {
    assert_eq!(crt_set_dump_client(Some(0x1234)), None);
    assert_eq!(crt_set_report_hook(Some(0x5678)), None);
    assert_eq!(crt_set_report_mode(1, 2), 0);
    assert_eq!(crt_dbg_report(), 0);
    assert_eq!(crt_dump_memory_leaks(), 0);
    assert!(crt_check_memory());
}

#[test]
fn resolver_classifies_debug_exports_and_spec_stubs() {
    for name in [
        "_CrtCheckMemory",
        "_CrtDbgReport",
        "_CrtDumpMemoryLeaks",
        "_CrtSetBreakAlloc",
        "_CrtSetDbgFlag",
        "_CrtSetDumpClient",
        "_CrtSetReportHook",
        "_CrtSetReportMode",
        "__p__crtAssertBusy",
        "__p__crtBreakAlloc",
        "__p__crtDbgFlag",
    ] {
        assert_eq!(
            resolve_export_target(name),
            Some(ExportTarget::Local),
            "{name}"
        );
    }

    for name in [
        "_CrtDbgBreak",
        "_CrtDoForAllClientObjects",
        "_CrtIsMemoryBlock",
        "_CrtIsValidHeapPointer",
        "_CrtIsValidPointer",
        "_CrtMemCheckpoint",
        "_CrtSetAllocHook",
    ] {
        assert_eq!(
            resolve_export_target(name),
            Some(ExportTarget::Stub),
            "{name}"
        );
    }
}

#[test]
fn resolver_maps_spec_aliases_and_forwarders_without_guessing() {
    assert_eq!(
        resolve_export_target("_malloc_dbg"),
        Some(ExportTarget::Alias("malloc"))
    );
    assert_eq!(
        resolve_export_target("__p__iob"),
        Some(ExportTarget::Alias("__iob_func"))
    );
    assert_eq!(
        resolve_export_target("_stat"),
        Some(ExportTarget::Alias("_stat32"))
    );
    assert_eq!(
        resolve_export_target("__threadid"),
        Some(ExportTarget::Forward {
            module: "kernel32",
            symbol: "GetCurrentThreadId",
        })
    );
    assert_eq!(
        resolve_export_target("_getdrives"),
        Some(ExportTarget::Forward {
            module: "kernel32",
            symbol: "GetLogicalDrives",
        })
    );

    assert_eq!(resolve_export_target("malloc"), None);
    assert_eq!(resolve_export_target("not_an_msvcrtd_export"), None);
    assert_eq!(resolve_export_target("_crtbreakalloc"), None);
}

#[test]
fn public_export_table_has_unique_names_and_round_trips() {
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|entry| entry.target == ExportTarget::Stub)
            .count(),
        SPEC_STUB_DECLARATIONS
    );

    for (index, entry) in EXPORTS.iter().enumerate() {
        assert!(!EXPORTS[index + 1..]
            .iter()
            .any(|other| other.name == entry.name));
        assert_eq!(resolve_export_target(entry.name), Some(entry.target));
    }
}
