//! Public-API conformance tests for `mpf-sfc_os`.
//!
//! Every expected value was captured from the verbatim Wine C bodies of `dlls/sfc_os/sfc_os.c`
//! and `__wine_spec_unimplemented_stub` (`dlls/ntdll/exception.c`) by the oracle harness
//! (`target/oracle_sfc_os/harness.c`, built with ASan and UBSan). The spec table is checked
//! against `dlls/sfc_os/sfc_os.spec`.

use mpf_sfc_os::{
    begin_file_map_enumeration, close_file_map_enumeration, export_kind, get_next_file_map_content,
    sfc_close, sfc_connect_to_server, sfc_file_exception, sfc_get_next_protected_file,
    sfc_init_prot, sfc_initiate_scan, sfc_install_protected_files, sfc_is_file_protected,
    sfc_is_key_protected, sfc_terminate_watcher_thread, sfp_delete_catalog, sfp_install_catalog,
    sfp_verify_file, sr_set_restore_point_a, sr_set_restore_point_w, wine_spec_unimplemented_stub,
    ExportKind, Outcome, StateMgrStatus, StubException, ERROR_CALL_NOT_IMPLEMENTED,
    ERROR_FILE_NOT_FOUND, ERROR_INVALID_HANDLE, ERROR_NO_MORE_FILES, ERROR_SUCCESS,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, EXPORTS,
};

const STUB_MODULE: &str = "sfc_os.dll";

fn failed_with(code: u32) -> Outcome<bool> {
    Outcome {
        ret: false,
        last_error: Some(code),
    }
}

fn stub_record(function: &'static str) -> StubException {
    StubException {
        code: 0x8000_0100,
        flags: 0x1,
        number_parameters: 2,
        module: STUB_MODULE,
        function,
    }
}

#[test]
fn error_constants_match_winerror_h() {
    assert_eq!(ERROR_SUCCESS, 0);
    assert_eq!(ERROR_FILE_NOT_FOUND, 2);
    assert_eq!(ERROR_INVALID_HANDLE, 6);
    assert_eq!(ERROR_NO_MORE_FILES, 18);
    assert_eq!(ERROR_CALL_NOT_IMPLEMENTED, 120);
}

#[test]
fn stub_exception_constants_match_wine_headers() {
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
    assert_eq!(EXCEPTION_NONCONTINUABLE, 0x1);
}

#[test]
fn sfc_get_next_protected_file_lists_nothing() {
    // oracle rows 01, 02: ret=0 last_error=18 with NULL and non-NULL handle and data.
    assert_eq!(sfc_get_next_protected_file(), failed_with(18));
}

#[test]
fn sfc_is_file_protected_reports_every_file_as_unprotected() {
    // oracle rows 03, 04, 05: ret=0 last_error=2 for a NULL handle, a NULL name and a repeat.
    assert_eq!(sfc_is_file_protected(), failed_with(2));
}

#[test]
fn sfc_is_key_protected_fails_with_invalid_handle_for_null_key() {
    // oracle rows 06, 08: a NULL hKey gives ret=0 last_error=6.
    assert_eq!(sfc_is_key_protected(false), failed_with(6));
}

#[test]
fn sfc_is_key_protected_reports_non_null_key_as_unprotected() {
    // oracle row 07: a non-NULL hKey with any subkey and samDesired gives ret=0 last_error=2.
    assert_eq!(sfc_is_key_protected(true), failed_with(2));
}

#[test]
fn sfc_connect_to_server_returns_zero() {
    // oracle rows 09, 10: ret=0 for any `unknown` value. Wine never calls SetLastError here.
    assert_eq!(sfc_connect_to_server(), 0);
}

#[test]
fn sfp_verify_file_is_not_implemented() {
    // oracle rows 11, 12: ret=0 last_error=120 whatever the filename and buffer.
    assert_eq!(sfp_verify_file(), failed_with(120));
}

#[test]
fn sr_set_restore_point_a_writes_success_and_returns_false() {
    // oracle rows 13, 14: nStatus becomes 0 and SetLastError is not called.
    let mut status = StateMgrStatus {
        n_status: 0xdead_beef,
    };
    assert_eq!(
        sr_set_restore_point_a(&mut status),
        Outcome::without_error(false)
    );
    assert_eq!(status.n_status, ERROR_SUCCESS);
}

#[test]
fn sr_set_restore_point_w_writes_success_and_returns_false() {
    // oracle rows 15, 16: nStatus becomes 0 and SetLastError is not called.
    let mut status = StateMgrStatus {
        n_status: 0xdead_beef,
    };
    assert_eq!(
        sr_set_restore_point_w(&mut status),
        Outcome::without_error(false)
    );
    assert_eq!(status.n_status, ERROR_SUCCESS);
}

#[test]
fn sr_set_restore_point_overwrites_a_previous_status_each_call() {
    // Not in the oracle: the C body always writes nStatus, so each call overwrites the value
    // left by the previous one, whichever entry point made it.
    let mut status = StateMgrStatus { n_status: 9 };
    sr_set_restore_point_a(&mut status);
    assert_eq!(status.n_status, ERROR_SUCCESS);
    status.n_status = 5;
    sr_set_restore_point_w(&mut status);
    assert_eq!(status.n_status, ERROR_SUCCESS);
}

#[test]
fn stub_exports_raise_the_unimplemented_stub_record() {
    // oracle rows 17 to 27: each stub raises EXCEPTION_WINE_STUB, noncontinuable, with
    // module "sfc_os.dll" and the export name as the two parameters.
    let rows = [
        (begin_file_map_enumeration(), "BeginFileMapEnumeration"),
        (close_file_map_enumeration(), "CloseFileMapEnumeration"),
        (get_next_file_map_content(), "GetNextFileMapContent"),
        (sfc_close(), "SfcClose"),
        (sfc_file_exception(), "SfcFileException"),
        (sfc_init_prot(), "SfcInitProt"),
        (sfc_initiate_scan(), "SfcInitiateScan"),
        (sfc_install_protected_files(), "SfcInstallProtectedFiles"),
        (sfc_terminate_watcher_thread(), "SfcTerminateWatcherThread"),
        (sfp_delete_catalog(), "SfpDeleteCatalog"),
        (sfp_install_catalog(), "SfpInstallCatalog"),
    ];
    for (got, function) in rows {
        assert_eq!(got, stub_record(function), "stub {function}");
    }
}

#[test]
fn wine_spec_unimplemented_stub_builds_the_record_it_is_given() {
    // Not in the oracle: the oracle only calls it with sfc_os.dll names. This checks that the
    // module and function arguments are passed through unchanged.
    assert_eq!(
        wine_spec_unimplemented_stub("ntdll.dll", "RtlFoo"),
        StubException {
            code: EXCEPTION_WINE_STUB,
            flags: EXCEPTION_NONCONTINUABLE,
            number_parameters: 2,
            module: "ntdll.dll",
            function: "RtlFoo",
        }
    );
}

#[test]
fn spec_table_lists_all_18_exports_in_spec_order() {
    // Checked against dlls/sfc_os/sfc_os.spec: 11 `@ stub` and 7 `@ stdcall` entries.
    let names: Vec<&str> = EXPORTS.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        [
            "BeginFileMapEnumeration",
            "CloseFileMapEnumeration",
            "GetNextFileMapContent",
            "SRSetRestorePointA",
            "SRSetRestorePointW",
            "SfcClose",
            "SfcConnectToServer",
            "SfcFileException",
            "SfcGetNextProtectedFile",
            "SfcInitProt",
            "SfcInitiateScan",
            "SfcInstallProtectedFiles",
            "SfcIsFileProtected",
            "SfcIsKeyProtected",
            "SfcTerminateWatcherThread",
            "SfpDeleteCatalog",
            "SfpInstallCatalog",
            "SfpVerifyFile",
        ]
    );
    let stubs = EXPORTS
        .iter()
        .filter(|(_, kind)| *kind == ExportKind::Stub)
        .count();
    assert_eq!(stubs, 11);
}

#[test]
fn every_spec_export_resolves_to_its_kind() {
    for (name, kind) in EXPORTS {
        assert_eq!(export_kind(name), Some(kind), "export {name}");
    }
}

#[test]
fn export_lookup_is_case_sensitive_and_rejects_unknown_names() {
    assert_eq!(export_kind("SfcIsFileProtected"), Some(ExportKind::Stdcall));
    assert_eq!(export_kind("SfcClose"), Some(ExportKind::Stub));
    assert_eq!(export_kind("sfcclose"), None);
    assert_eq!(export_kind("SfcIsFileProtectedA"), None);
    assert_eq!(export_kind(""), None);
}
