//! Checks derived directly from Wine 11.22 `dlls/dsquery/main.c`, `dsquery.spec`,
//! `dsquery.idl`, and `include/cmnquery.idl`.

use super::*;

fn sentinel() -> Option<Interface> {
    Some(Interface::IClassFactory)
}

#[test]
fn dll_get_class_object_follows_iid_check_then_class_lookup_order() {
    let mut out = sentinel();
    assert_eq!(
        dll_get_class_object(&CLSID_COMMON_QUERY, &IID_ICLASSFACTORY, &mut out),
        S_OK
    );
    assert_eq!(out, Some(Interface::IClassFactory));

    let unsupported_iid = Guid {
        data1: 9,
        data2: 8,
        data3: 7,
        data4: [6; 8],
    };
    out = sentinel();
    assert_eq!(
        dll_get_class_object(&CLSID_COMMON_QUERY, &unsupported_iid, &mut out),
        E_NOINTERFACE
    );
    assert_eq!(out, None);

    // main.c rejects an unsupported IID before it tests the class ID.
    out = sentinel();
    assert_eq!(
        dll_get_class_object(&unsupported_iid, &unsupported_iid, &mut out),
        E_NOINTERFACE
    );
    assert_eq!(out, None);

    out = sentinel();
    assert_eq!(
        dll_get_class_object(&unsupported_iid, &IID_IUNKNOWN, &mut out),
        CLASS_E_CLASSNOTAVAILABLE
    );
    assert_eq!(out, None);
}

#[test]
fn class_factory_supports_only_iunknown_and_iclassfactory() {
    let mut factory = ClassFactory::default();
    let mut out = None;
    assert_eq!(factory.query_interface(&IID_IUNKNOWN, &mut out), S_OK);
    assert_eq!(out, Some(Interface::IClassFactory));
    assert_eq!(factory.release(), 1);

    out = sentinel();
    assert_eq!(factory.query_interface(&IID_ICLASSFACTORY, &mut out), S_OK);
    assert_eq!(out, Some(Interface::IClassFactory));
    assert_eq!(factory.release(), 1);

    assert_eq!(factory.add_ref(), 2);
    assert_eq!(factory.release(), 1);

    let mut out = sentinel();
    assert_eq!(
        factory.query_interface(&IID_ICOMMON_QUERY, &mut out),
        E_NOINTERFACE
    );
    assert_eq!(out, None);
    assert_eq!(factory.release(), 0);
}

#[test]
fn create_instance_rejects_aggregation_without_touching_output() {
    let factory = ClassFactory::new();
    let mut out = sentinel();
    assert_eq!(
        factory.create_instance(true, &IID_ICOMMON_QUERY, &mut out),
        CLASS_E_NOAGGREGATION
    );
    assert_eq!(out, sentinel());
}

#[test]
fn create_instance_clears_output_when_the_requested_interface_is_unsupported() {
    let unsupported_iid = Guid {
        data1: 0xdead_beef,
        data2: 0xfeed,
        data3: 0xbeef,
        data4: [0; 8],
    };
    let mut out = sentinel();

    assert_eq!(
        ClassFactory::new().create_instance(false, &unsupported_iid, &mut out),
        E_NOINTERFACE
    );
    assert_eq!(out, None);
}

#[test]
fn common_query_creation_and_query_interface_preserve_com_identity() {
    let mut out = sentinel();
    assert_eq!(
        ClassFactory::new().create_instance(false, &IID_ICOMMON_QUERY, &mut out),
        S_OK
    );
    assert_eq!(out, Some(Interface::ICommonQuery));

    let mut query = CommonQuery::default();
    let mut out = sentinel();
    assert_eq!(query.query_interface(&IID_IUNKNOWN, &mut out), S_OK);
    assert_eq!(out, Some(Interface::ICommonQuery));
    assert_eq!(query.release(), 0);

    let mut query = CommonQuery::new();
    let mut out = None;
    assert_eq!(query.query_interface(&IID_ICOMMON_QUERY, &mut out), S_OK);
    assert_eq!(out, Some(Interface::ICommonQuery));
    assert_eq!(query.add_ref(), 2);
    assert_eq!(query.release(), 1);
    assert_eq!(query.release(), 0);
}

#[test]
fn unimplemented_common_query_methods_return_notimpl_without_writing_output() {
    let query = CommonQuery::new();
    let mut data_object = Some(String::from("untouched"));
    assert_eq!(query.open_query_window(&mut data_object), E_NOTIMPL);
    assert_eq!(data_object.as_deref(), Some("untouched"));
    assert_eq!(ClassFactory::lock_server(false), S_OK);
}

#[test]
fn wine_runtime_unload_default_is_s_false() {
    assert_eq!(dll_can_unload_now(), S_FALSE);
}

#[test]
fn named_stub_records_match_wine_stub_helper_arguments() {
    for (actual, expected) in [
        (open_saved_ds_query(), "OpenSavedDsQuery"),
        (open_saved_ds_query_w(), "OpenSavedDsQueryW"),
        (open_query_window_export(), "OpenQueryWindow"),
        (dll_install(), "DllInstall"),
    ] {
        assert_eq!(
            actual,
            StubException {
                code: 0x8000_0100,
                flags: 1,
                number_parameters: 2,
                module: "dsquery.dll",
                function: expected,
            }
        );
    }
}

#[test]
fn failed_common_query_interface_request_clears_the_out_pointer() {
    let mut query = CommonQuery::new();
    let mut out = sentinel();
    let unsupported_iid = Guid {
        data1: 0xdead_beef,
        data2: 0xfeed,
        data3: 0xbeef,
        data4: [0; 8],
    };
    assert_eq!(
        query.query_interface(&unsupported_iid, &mut out),
        E_NOINTERFACE
    );
    assert_eq!(out, None);
}

#[test]
fn spec_exports_and_explicit_ordinals_are_preserved() {
    assert_eq!(EXPORTS.len(), 18);
    assert_eq!(
        export_by_name("DllGetClassObject").unwrap().kind,
        ExportKind::Ported
    );
    assert_eq!(
        export_by_name("DllCanUnloadNow").unwrap().kind,
        ExportKind::RuntimeWrapper
    );
    assert_eq!(export_by_name("DllInstall").unwrap().kind, ExportKind::Stub);
    assert_eq!(
        export_by_name("DllRegisterServer").unwrap().kind,
        ExportKind::RuntimeWrapper
    );
    assert_eq!(export_by_name("not-an-export"), None);

    for entry in EXPORTS.iter().filter(|entry| entry.name.is_some()) {
        let name = entry.name.expect("filtered to named exports");
        assert_eq!(export_by_name(name), Some(*entry));
    }
    assert_eq!(export_by_name("openquerywindow"), None);

    let named_ordinals: Vec<_> = EXPORTS
        .iter()
        .filter_map(|entry| entry.ordinal.map(|ordinal| (ordinal, entry.name)))
        .collect();
    assert_eq!(
        named_ordinals,
        [
            (256, Some("OpenSavedDsQuery")),
            (257, Some("OpenSavedDsQueryW")),
            (258, Some("OpenQueryWindow")),
            (512, None),
            (513, None),
            (514, None),
            (515, None),
            (516, None),
            (517, None),
            (518, None),
            (519, None),
            (520, None),
            (521, None),
        ]
    );
}

#[test]
fn imported_idl_identifiers_are_pinned() {
    assert_eq!(
        CLSID_COMMON_QUERY,
        Guid {
            data1: 0x83bc_5ec0,
            data2: 0x6f2a,
            data3: 0x11d0,
            data4: [0xa1, 0xc4, 0x00, 0xaa, 0x00, 0xc1, 0x6e, 0x65],
        }
    );
    assert_eq!(
        IID_ICOMMON_QUERY,
        Guid {
            data1: 0xab50_dec0,
            data2: 0x6f1d,
            data3: 0x11d0,
            data4: [0xa1, 0xc4, 0x00, 0xaa, 0x00, 0xc1, 0x6e, 0x65],
        }
    );
}
