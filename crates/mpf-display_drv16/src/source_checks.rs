//! Tests derived directly from Wine 11.22 `dlls/display.drv16/display.c` and
//! `display.drv16.spec` (fetched from tag `wine-11.22`, commit `9f8c4ae`).

use super::*;

#[test]
fn inquire_sets_both_mickey_values_and_returns_packed_size() {
    // display.c defines CURSORINFO16 as two WORDs under pack(1), writes 1 to
    // each member, and returns sizeof(CURSORINFO16).
    let mut info = CursorInfo16 {
        x_mickeys: 0x1234,
        y_mickeys: 0xabcd,
    };

    assert_eq!(inquire16(&mut info), 4);
    let x_mickeys = info.x_mickeys;
    let y_mickeys = info.y_mickeys;
    assert_eq!((x_mickeys, y_mickeys), (1, 1));
}

#[test]
fn move_cursor_delegates_absolute_word_coordinates_to_set_cursor_pos() {
    // MoveCursor16 passes its two WORD arguments directly to SetCursorPos.
    let mut call = None;
    move_cursor16(|x, y| call = Some((x, y)), 0x1234, 0xabcd);
    assert_eq!(call, Some((0x1234, 0xabcd)));
}

#[test]
fn resource_id_three_selects_resource_one_and_other_ids_pass_through() {
    // This is the exact branch in GetDriverResourceID16; its name pointer is
    // not read by the C body.
    assert_eq!(get_driver_resource_id16(3), 1);
    for id in [0, 1, 2, 4, 0x7fff, 0xffff] {
        assert_eq!(get_driver_resource_id16(id), u32::from(id));
    }
}

#[test]
fn resource_name_pointer_does_not_affect_the_id_mapping_or_require_a_string() {
    use std::ffi::CString;

    let oem_bin = CString::new("OEMBIN").unwrap();
    let unrelated_name = CString::new("not a resource name used by Wine").unwrap();

    assert_eq!(get_driver_resource_id16_with_name(3, std::ptr::null()), 1);
    assert_eq!(get_driver_resource_id16_with_name(3, oem_bin.as_ptr()), 1);
    assert_eq!(
        get_driver_resource_id16_with_name(3, unrelated_name.as_ptr()),
        1
    );
    assert_eq!(
        get_driver_resource_id16_with_name(u16::MAX, oem_bin.as_ptr()),
        u32::from(u16::MAX)
    );
}

#[test]
fn spec_exports_keep_ordinals_names_and_stub_classification() {
    // Entries transcribed from display.drv16.spec. The first 31 entries include
    // the ATI exports; the three later relocated exports are 39-41.
    assert_eq!(EXPORTS.len(), 51);
    assert_eq!(
        EXPORTS[0],
        Export {
            ordinal: 1,
            name: "BitBlt",
            kind: ExportKind::Stub
        }
    );
    assert_eq!(
        EXPORTS[30],
        Export {
            ordinal: 31,
            name: "ReEnable",
            kind: ExportKind::Stub
        }
    );
    assert_eq!(
        EXPORTS[31],
        Export {
            ordinal: 39,
            name: "DIBBlt",
            kind: ExportKind::Stub
        }
    );
    assert_eq!(
        EXPORTS[37],
        Export {
            ordinal: 101,
            name: "Inquire",
            kind: ExportKind::Implemented
        }
    );
    assert_eq!(
        EXPORTS[41],
        Export {
            ordinal: 400,
            name: "PExtTextOut",
            kind: ExportKind::Stub
        }
    );
    assert_eq!(
        EXPORTS[45],
        Export {
            ordinal: 450,
            name: "GetDriverResourceID",
            kind: ExportKind::Implemented
        }
    );
    assert_eq!(
        EXPORTS[50],
        Export {
            ordinal: 601,
            name: "GetLPDevice",
            kind: ExportKind::Stub
        }
    );
    assert!(EXPORTS
        .windows(2)
        .all(|pair| pair[0].ordinal < pair[1].ordinal));
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|export| export.kind == ExportKind::Stub)
            .count(),
        45
    );
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|export| export.kind == ExportKind::Implemented)
            .count(),
        6
    );
}

#[test]
fn every_spec_stub_maps_to_its_wine_stub_exception_record() {
    // Wine's generated stub supplies the DLL name and export name as the two
    // exception parameters. The C implementation is non-returning; the port
    // surfaces its exception record.
    for export in EXPORTS
        .iter()
        .filter(|export| export.kind == ExportKind::Stub)
    {
        let exception = export_stub(export.name).expect("spec stub has an exception record");
        assert_eq!(exception.code, EXCEPTION_WINE_STUB);
        assert_eq!(exception.flags, EXCEPTION_NONCONTINUABLE);
        assert_eq!(exception.number_parameters, 2);
        assert_eq!(exception.module, "display.drv16");
        assert_eq!(exception.function, export.name);
    }
}

#[test]
fn implemented_exports_are_not_reported_as_stubs() {
    for export in EXPORTS
        .iter()
        .filter(|export| export.kind == ExportKind::Implemented)
    {
        assert_eq!(export_stub(export.name), None);
    }
}
