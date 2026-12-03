//! `.def` output for the x86_64 target, checked against `winebuild --def -m64` run on
//! `dlls/psapi/psapi.spec`. `psapi-x64.def` is that output with its two generated header lines
//! removed. On x86_64 `winebuild` writes no `@N` byte count, because stdcall decoration is an
//! i386 concept.

use mpf_psapi::*;

const WINEBUILD_X64_DEF: &str = include_str!("psapi-x64.def");

#[test]
fn x64_def_body_matches_winebuild_output() {
    assert_eq!(def_body_x64(), WINEBUILD_X64_DEF);
}

#[test]
fn x64_def_line_drops_the_stdcall_byte_count() {
    let export = export("EmptyWorkingSet").unwrap();
    assert_eq!(
        export.def_line_x64(),
        "  EmptyWorkingSet=K32EmptyWorkingSet @1",
        "x86_64 .def lines must not carry @N"
    );
}

#[test]
fn x64_def_line_omits_link_name_when_it_equals_export_name() {
    let probe = Export {
        name: "Same",
        ordinal: 1,
        args: &[ArgKind::Long],
        link_name: "Same",
    };
    assert_eq!(
        probe.def_line_x64(),
        "  Same @1",
        "winebuild writes no =link part when the names match"
    );
}

#[test]
fn x64_def_body_has_the_same_export_count_as_i386() {
    assert_eq!(def_body_x64().lines().count(), def_body().lines().count());
}
