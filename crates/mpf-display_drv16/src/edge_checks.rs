//! Boundary and lookup checks for the portable display.drv16 model.

use super::*;

#[test]
fn export_stub_lookup_is_exact_and_only_matches_stubbed_names() {
    for name in [
        "Inquire",
        "SetCursor",
        "MoveCursor",
        "CheckCursor",
        "GetDriverResourceID",
        "UserRepaintDisable",
    ] {
        assert_eq!(export_stub(name), None);
    }
    for name in ["bitblt", "BITBLT", "BitBlt ", "WEP", ""] {
        assert_eq!(export_stub(name), None);
    }
    assert_eq!(export_stub("BitBlt").unwrap().function, "BitBlt");
}

#[test]
fn resource_id_passthrough_includes_word_boundary_values() {
    assert_eq!(get_driver_resource_id16(u16::MAX), u32::from(u16::MAX));
    assert_eq!(get_driver_resource_id16(3), 1);
}

#[test]
fn trace_and_fixme_only_exports_are_safe_no_ops() {
    display_set_cursor16(usize::MAX);
    check_cursor16();
    user_repaint_disable16(i16::MIN);
}

#[test]
fn generic_stub_record_preserves_supplied_names() {
    let exception = wine_spec_unimplemented_stub("module", "entry");
    assert_eq!(exception.module, "module");
    assert_eq!(exception.function, "entry");
    assert_eq!(exception.code, EXCEPTION_WINE_STUB);
    assert_eq!(exception.flags, EXCEPTION_NONCONTINUABLE);
    assert_eq!(exception.number_parameters, 2);
}
