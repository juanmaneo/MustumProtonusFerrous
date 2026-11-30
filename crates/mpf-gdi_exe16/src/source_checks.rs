//! Expected behavior derived from Wine 11.22 `gdi.c` and `gdi.exe16.spec`.

use super::*;

#[test]
fn mul_div16_source_vectors() {
    // gdi.c: round by adding/subtracting half the positive divisor.
    assert_eq!(mul_div16(5, 3, 2), 8);
    assert_eq!(mul_div16(-5, 3, 2), -8);
    assert_eq!(mul_div16(5, -3, 2), -8);
    assert_eq!(mul_div16(-5, -3, 2), 8);
    assert_eq!(mul_div16(5, 3, -2), -8);
    // The source uses -32768 for both a zero divisor and out-of-range result.
    assert_eq!(mul_div16(17, 23, 0), i16::MIN);
    assert_eq!(mul_div16(i16::MAX, i16::MAX, 1), i16::MIN);
}

#[test]
fn gdi_see_gdi_do_request_results_match_switch() {
    // GDI.452: LocalAlloc and LocalFree return zero; LocalCompact lies with 65000;
    // all other request values keep the initial ~0U result.
    assert_eq!(gdi_see_gdi_do(0x0001), 0);
    assert_eq!(gdi_see_gdi_do(0x0002), 0);
    assert_eq!(gdi_see_gdi_do(0x0003), 65_000);
    assert_eq!(gdi_see_gdi_do(0x0103), u32::MAX);
    assert_eq!(gdi_see_gdi_do(u16::MAX), u32::MAX);
}

#[test]
fn object_type_table_matches_is_gdi_object16() {
    let expected = [0, 1, 2, 7, 9, 4, 3, 5, 6, 10, 7, 0, 9, 12, 0];
    for (object_type, expected_result) in expected.into_iter().enumerate() {
        assert_eq!(is_gdi_object_type(object_type as u32), expected_result);
    }
    // Values outside the Win32 object-type table have no Win16 mapping.
    assert_eq!(is_gdi_object_type(expected.len() as u32), 0);
    assert_eq!(is_gdi_object_type(u32::MAX), 0);
}

#[test]
fn spec_export_inventory_matches_source_counts_and_boundaries() {
    assert_eq!(EXPORTS.len(), 409);
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|export| export.kind == ExportKind::Pascal)
            .count(),
        299
    );
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|export| export.kind == ExportKind::Stub)
            .count(),
        110
    );
    assert!(EXPORTS
        .windows(2)
        .all(|pair| pair[0].ordinal < pair[1].ordinal));
    assert_eq!(export_by_ordinal(1).unwrap().name, "SetBkColor");
    assert_eq!(export_by_ordinal(46).unwrap().kind, ExportKind::Stub);
    assert_eq!(export_kind("SetBkColor"), Some(ExportKind::Pascal));
    assert_eq!(export_kind("GetLayout"), Some(ExportKind::Stub));
    assert_eq!(export_kind("setbkcolor"), None); // Spec names are case-sensitive.
    assert_eq!(export_by_ordinal(59), None); // The spec comments out this ordinal.
    assert_eq!(export_by_ordinal(104).unwrap().name, "RectVisibleOld");
    assert_eq!(export_by_ordinal(465).unwrap().name, "RectVisible");
    assert_eq!(export_by_ordinal(1001).unwrap().kind, ExportKind::Stub);
    assert_eq!(export_by_ordinal(1002), None);
}

#[test]
fn every_spec_stub_uses_the_source_stub_exception_payload() {
    for export in EXPORTS
        .iter()
        .filter(|export| export.kind == ExportKind::Stub)
    {
        assert_eq!(
            stub_export(export.name),
            Some(StubException {
                code: EXCEPTION_WINE_STUB,
                flags: EXCEPTION_NONCONTINUABLE,
                number_parameters: 2,
                module: "gdi.exe16",
                function: export.name,
            })
        );
    }
    assert_eq!(stub_export("SetBkColor"), None);
    assert_eq!(stub_export("not-an-export"), None);
    assert_eq!(export_kind("bitmapBits"), None);
}
