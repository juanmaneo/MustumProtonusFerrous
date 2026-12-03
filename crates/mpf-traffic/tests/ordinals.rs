use mpf_traffic::{export_by_ordinal, ExportKind};

#[test]
fn wine_export_ordinals_resolve_in_spec_order() {
    assert_eq!(
        export_by_ordinal(1),
        Some(("TcAddClassMap", ExportKind::Stub)),
        "ordinal 1 should resolve to TcAddClassMap"
    );
    assert_eq!(
        export_by_ordinal(7),
        Some(("TcDeregisterClient", ExportKind::Stdcall)),
        "ordinal 7 should resolve to TcDeregisterClient"
    );
    assert_eq!(
        export_by_ordinal(18),
        Some(("TcRegisterClient", ExportKind::Stdcall)),
        "ordinal 18 should resolve to TcRegisterClient"
    );
    assert_eq!(
        export_by_ordinal(21),
        Some(("TcSetInterface", ExportKind::Stub)),
        "ordinal 21 should resolve to TcSetInterface"
    );
}

#[test]
fn invalid_ordinals_are_not_exported() {
    assert_eq!(
        export_by_ordinal(0),
        None,
        "ordinal zero should not resolve"
    );
    assert_eq!(
        export_by_ordinal(22),
        None,
        "ordinal past the last export should not resolve"
    );
    assert_eq!(
        export_by_ordinal(u16::MAX),
        None,
        "the maximum ordinal should not resolve"
    );
}
