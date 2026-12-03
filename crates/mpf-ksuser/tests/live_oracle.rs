//! Live-oracle checks for the ported ksuser stubs.
//!
//! The expected values in this file come from a live run of the real Wine oracle, not from C
//! reasoning. The run was, from the project root:
//!
//! ```text
//! WINEPREFIX=$PWD/target/oracle/prefix WINEDEBUG=-all WINEDLLPATH=$PWD/target/oracle/wine-build/dlls \
//!   timeout 60 $PWD/target/oracle/wine-build/wine $PWD/target/oracle/probes/stubprobe.exe \
//!   ksuser.dll KsCreateAllocator KsCreateClock KsCreatePin KsCreateTopologyNode
//! ```
//!
//! Its stdout rows, each ending in CRLF, were:
//!
//! ```text
//! KsCreateAllocator code=0x80000100 flags=0x1 n=2 module=[ksuser.dll] function=[KsCreateAllocator]
//! KsCreateClock code=0x80000100 flags=0x1 n=2 module=[ksuser.dll] function=[KsCreateClock]
//! KsCreatePin code=0x80000100 flags=0x1 n=2 module=[ksuser.dll] function=[KsCreatePin]
//! KsCreateTopologyNode code=0x80000100 flags=0x1 n=2 module=[ksuser.dll] function=[KsCreateTopologyNode]
//! ```
//!
//! A second run of the same probe with `kscreateclock KsCreateFilter KsCreateClock` printed
//! `kscreateclock missing` and `KsCreateFilter missing`, so names outside the spec have no record.
//! The stderr "unimplemented function ... aborting" lines were ignored.

use mpf_ksuser::{
    ks_create_allocator, ks_create_clock, ks_create_pin, ks_create_topology_node, stub_for_export,
    wine_spec_unimplemented_stub, StubException, EXPORTS,
};

/// The four live rows, in the order the probe was called. Each pairs the export name with the
/// record the probe printed for it.
const LIVE_ROWS: [(&str, StubException); 4] = [
    (
        "KsCreateAllocator",
        StubException {
            code: 0x8000_0100,
            flags: 0x1,
            number_parameters: 2,
            module: "ksuser.dll",
            function: "KsCreateAllocator",
        },
    ),
    (
        "KsCreateClock",
        StubException {
            code: 0x8000_0100,
            flags: 0x1,
            number_parameters: 2,
            module: "ksuser.dll",
            function: "KsCreateClock",
        },
    ),
    (
        "KsCreatePin",
        StubException {
            code: 0x8000_0100,
            flags: 0x1,
            number_parameters: 2,
            module: "ksuser.dll",
            function: "KsCreatePin",
        },
    ),
    (
        "KsCreateTopologyNode",
        StubException {
            code: 0x8000_0100,
            flags: 0x1,
            number_parameters: 2,
            module: "ksuser.dll",
            function: "KsCreateTopologyNode",
        },
    ),
];

#[test]
fn live_rows_match_stub_for_export() {
    for (name, expected) in LIVE_ROWS {
        assert_eq!(stub_for_export(name), Some(expected), "export {name}");
    }
}

#[test]
fn live_rows_match_wine_spec_unimplemented_stub() {
    for (name, expected) in LIVE_ROWS {
        assert_eq!(
            wine_spec_unimplemented_stub("ksuser.dll", name),
            expected,
            "export {name}"
        );
    }
}

#[test]
fn live_rows_match_export_table_order() {
    assert_eq!(EXPORTS.len(), LIVE_ROWS.len());
    for ((name, helper), (row_name, expected)) in EXPORTS.iter().zip(LIVE_ROWS) {
        assert_eq!(*name, row_name);
        assert_eq!(helper(), expected, "export {name}");
    }
}

#[test]
fn live_rows_match_direct_helpers() {
    let helpers: [fn() -> StubException; 4] = [
        ks_create_allocator,
        ks_create_clock,
        ks_create_pin,
        ks_create_topology_node,
    ];
    for (helper, (name, expected)) in helpers.into_iter().zip(LIVE_ROWS) {
        assert_eq!(helper(), expected, "export {name}");
    }
}

#[test]
fn live_missing_names_have_no_stub_record() {
    for name in ["kscreateclock", "KsCreateFilter"] {
        assert_eq!(stub_for_export(name), None, "name={name}");
    }
}
