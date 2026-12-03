#[path = "common/stubs.rs"]
mod stubs;

use mpf_netutils::{export_kind, wine_spec_unimplemented_stub, ExportKind, StubException, EXPORTS};
use stubs::STUB_ROWS;

#[test]
fn export_table_has_the_22_spec_lines_in_order() {
    let names: Vec<&str> = EXPORTS.iter().map(|&(name, _)| name).collect();
    assert_eq!(
        names,
        [
            "NetApiBufferAllocate",
            "NetApiBufferFree",
            "NetApiBufferReallocate",
            "NetApiBufferSize",
            "NetRemoteComputerSupports",
            "NetapipBufferAllocate",
            "NetpIsComputerNameValid",
            "NetpIsDomainNameValid",
            "NetpIsGroupNameValid",
            "NetpIsRemote",
            "NetpIsRemoteNameValid",
            "NetpIsShareNameValid",
            "NetpIsUncComputerNameValid",
            "NetpIsUserNameValid",
            "NetpwListCanonicalize",
            "NetpwListTraverse",
            "NetpwNameCanonicalize",
            "NetpwNameCompare",
            "NetpwNameValidate",
            "NetpwPathCanonicalize",
            "NetpwPathCompare",
            "NetpwPathType",
        ],
        "the export table should follow netutils.spec"
    );
}

#[test]
fn export_kind_classifies_each_kind() {
    assert_eq!(export_kind("NetApiBufferSize"), Some(ExportKind::Stdcall));
    assert_eq!(
        export_kind("NetapipBufferAllocate"),
        Some(ExportKind::Alias("NetApiBufferAllocate")),
        "NetapipBufferAllocate should alias NetApiBufferAllocate"
    );
    assert_eq!(export_kind("NetpIsRemote"), Some(ExportKind::Stub));
}

#[test]
fn export_kind_is_case_sensitive_and_rejects_unknown_names() {
    assert_eq!(
        export_kind("netpisremote"),
        None,
        "lookups are case-sensitive"
    );
    assert_eq!(
        export_kind("NoSuchExport"),
        None,
        "unknown names are not exported"
    );
}

#[test]
fn stub_helpers_cover_exactly_the_stub_exports_in_spec_order() {
    let stub_names: Vec<&str> = EXPORTS
        .iter()
        .filter(|(_, kind)| *kind == ExportKind::Stub)
        .map(|&(name, _)| name)
        .collect();
    let helper_names: Vec<&str> = STUB_ROWS.iter().map(|&(name, _)| name).collect();
    assert_eq!(
        stub_names, helper_names,
        "each @ stub export should have a helper"
    );
}

#[test]
fn wine_spec_unimplemented_stub_keeps_the_names_it_is_given() {
    assert_eq!(
        wine_spec_unimplemented_stub("other.dll", "NoSuchName"),
        StubException {
            code: 0x8000_0100,
            flags: 0x1,
            number_parameters: 2,
            module: "other.dll",
            function: "NoSuchName",
        },
        "the stub record should carry the names it is given"
    );
}
