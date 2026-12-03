use mpf_xpsprint::{
    resolve_export, resolve_ordinal, wine_spec_unimplemented_stub, SpecExport, StubException,
    StubFunction, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, EXPORTS, EXTRA_DLL_FLAGS,
    FILE_DESCRIPTION, MODULE, PRODUCT_VERSION,
};

fn stub_record(function: StubFunction) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: 2,
        module: "xpsprint.dll",
        function,
    }
}

#[test]
fn build_settings_match_makefile_in() {
    assert_eq!(MODULE, "xpsprint.dll");
    assert_eq!(FILE_DESCRIPTION, "Wine XPS Print dll");
    assert_eq!(PRODUCT_VERSION, [7, 0, 6002, 18363]);
    assert_eq!(EXTRA_DLL_FLAGS, ["-Wb,--prefer-native"]);
}

#[test]
fn stub_constants_match_winternl_and_winnt() {
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
    assert_eq!(EXCEPTION_NONCONTINUABLE, 0x01);
}

#[test]
fn export_table_matches_spec_with_winebuild_ordinals() {
    // `3 stub @` and `5 stub @` keep their explicit ordinals with no name. The three `@ stub`
    // lines take the lowest free ordinal from the base (3), per `assign_ordinals` in
    // tools/winebuild/parser.c: DllMain=4, StartXpsPrintJob1=6, StartXpsPrintJob=7.
    assert_eq!(
        EXPORTS,
        [
            SpecExport {
                ordinal: 3,
                name: None
            },
            SpecExport {
                ordinal: 5,
                name: None
            },
            SpecExport {
                ordinal: 4,
                name: Some("DllMain")
            },
            SpecExport {
                ordinal: 6,
                name: Some("StartXpsPrintJob1")
            },
            SpecExport {
                ordinal: 7,
                name: Some("StartXpsPrintJob")
            },
        ]
    );
}

#[test]
fn named_exports_resolve_to_stub_exception_with_their_name() {
    for name in ["DllMain", "StartXpsPrintJob1", "StartXpsPrintJob"] {
        assert_eq!(
            resolve_export(name),
            Some(stub_record(StubFunction::Name(name))),
            "named stub export should raise with its name"
        );
    }
}

#[test]
fn nameless_exports_are_reachable_only_by_ordinal() {
    assert_eq!(
        resolve_ordinal(3),
        Some(stub_record(StubFunction::Ordinal(3)))
    );
    assert_eq!(
        resolve_ordinal(5),
        Some(stub_record(StubFunction::Ordinal(5)))
    );
    assert_eq!(resolve_export(""), None);
}

#[test]
fn named_exports_are_also_reachable_by_ordinal() {
    assert_eq!(
        resolve_ordinal(4),
        Some(stub_record(StubFunction::Name("DllMain")))
    );
    assert_eq!(
        resolve_ordinal(6),
        Some(stub_record(StubFunction::Name("StartXpsPrintJob1")))
    );
    assert_eq!(
        resolve_ordinal(7),
        Some(stub_record(StubFunction::Name("StartXpsPrintJob")))
    );
}

#[test]
fn unexported_names_and_ordinals_do_not_resolve() {
    for name in ["dllmain", "DllMain ", "StartXpsPrintJob2", "NotAnExport"] {
        assert_eq!(resolve_export(name), None, "{name:?} should not resolve");
    }
    for ordinal in [0, 1, 2, 8, u16::MAX] {
        assert_eq!(
            resolve_ordinal(ordinal),
            None,
            "ordinal {ordinal} should not resolve"
        );
    }
}

#[test]
fn wine_spec_unimplemented_stub_records_its_arguments() {
    assert_eq!(
        wine_spec_unimplemented_stub("other.dll", StubFunction::Ordinal(9)),
        StubException {
            code: EXCEPTION_WINE_STUB,
            flags: EXCEPTION_NONCONTINUABLE,
            number_parameters: 2,
            module: "other.dll",
            function: StubFunction::Ordinal(9),
        }
    );
}
