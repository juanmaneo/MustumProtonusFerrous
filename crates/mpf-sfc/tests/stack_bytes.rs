//! Stdcall argument bytes of the `dlls/sfc/sfc.spec` entries, through the public API.
//!
//! The expected counts are read from the signatures in `target/wine/dlls/sfc/sfc.spec`. On
//! i386 every argument type (`long`, `ptr`, `str`, `wstr`) takes one 4-byte stack slot.

use mpf_sfc::{export_by_name, export_by_ordinal, EXPORTS};

#[test]
fn nameless_entries_take_their_declared_argument_bytes() {
    // `@()` takes nothing, `@(long)` on line 3 takes one slot.
    for export in EXPORTS.iter().filter(|e| e.name.is_none()) {
        let expected = if export.line == 3 { 4 } else { 0 };
        assert_eq!(
            export.stack_bytes(),
            expected,
            "line {} ({:?}) should take {expected} stack bytes",
            export.line,
            export.link_name
        );
    }
}

#[test]
fn named_entries_take_four_bytes_per_argument() {
    let cases = [
        ("SRSetRestorePoint", 8),
        ("SRSetRestorePointA", 8),
        ("SRSetRestorePointW", 8),
        ("SfcGetNextProtectedFile", 8),
        ("SfcIsFileProtected", 8),
        ("SfcIsKeyProtected", 12),
        ("SfpVerifyFile", 12),
    ];
    for (name, expected) in cases {
        let export =
            export_by_name(name).unwrap_or_else(|| panic!("{name} should be exported by name"));
        assert_eq!(
            export.stack_bytes(),
            expected,
            "{name} should take {expected} stack bytes"
        );
    }
}

#[test]
fn stack_bytes_are_looked_up_by_ordinal_too() {
    let export = export_by_ordinal(15).expect("ordinal 15 should exist");
    assert_eq!(export.name, Some("SfcIsKeyProtected"));
    assert_eq!(export.stack_bytes(), 12);
}

#[test]
fn every_entry_has_a_multiple_of_four_stack_bytes() {
    // Not from the spec text: i386 stack slots are 4 bytes, so a count is always a multiple.
    for export in EXPORTS {
        assert_eq!(export.stack_bytes() % 4, 0, "line {}", export.line);
    }
}
