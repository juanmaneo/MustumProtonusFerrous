//! Edge-case checks for export lookup and the portable stub model.

use super::*;

#[test]
fn stub_exception_fields_and_names_match_the_wine_contract() {
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
    assert_eq!(EXCEPTION_NONCONTINUABLE, 0x01);
    assert_eq!(
        wine_spec_unimplemented_stub("module.dll", "Export"),
        StubException {
            code: EXCEPTION_WINE_STUB,
            flags: EXCEPTION_NONCONTINUABLE,
            number_parameters: 2,
            module: "module.dll",
            function: "Export",
        }
    );
}

#[test]
fn unknown_names_and_ordinals_do_not_dispatch() {
    assert_eq!(
        dispatch_export("not_a_wdscore_export", Arch::Win64),
        Err(DispatchError::UnknownExport {
            name: "not_a_wdscore_export"
        })
    );
    assert_eq!(
        dispatch_export_by_ordinal(0, Arch::Win64),
        Err(DispatchError::UnknownOrdinal { ordinal: 0 })
    );
    assert_eq!(export_stub("not_a_wdscore_export"), None);
    assert_eq!(export_stub_by_ordinal(94), None);
}

#[test]
fn every_name_and_ordinal_dispatches_to_its_stub_record_on_each_architecture() {
    for export in EXPORTS {
        let expected = wine_spec_unimplemented_stub(MODULE_NAME, export.name);
        for arch in [Arch::Arm, Arch::I386, Arch::Win64] {
            assert_eq!(dispatch_export(export.name, arch), Ok(expected));
            assert_eq!(
                dispatch_export_by_ordinal(export.ordinal, arch),
                Ok(expected)
            );
        }
        assert_eq!(export_stub(export.name), Some(expected));
        assert_eq!(export_stub_by_ordinal(export.ordinal), Some(expected));
    }
}
