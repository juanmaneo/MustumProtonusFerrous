//! Source-derived checks based on Wine 11.22's `dlls/dinput/tests/dinput.c`,
//! `dlls/dinput/dinput.c`, `dlls/dinput8/dinput8.spec`, and `dinput8.idl`.

use super::edge_checks::{direct_input8_create_with_scenario, DirectCreateScenario};
use super::*;

const RETURNED_INTERFACE: &str = "interface";

#[test]
fn wine_create_test_null_and_unsupported_iids() {
    // `test_DirectInput8Create`: NULL ppv returns E_POINTER; an unsupported IID clears output.
    let scenario = DirectCreateScenario::successful();
    let mut out = Some("sentinel");
    let hr = direct_input8_create_with_scenario(
        true,
        DIRECTINPUT_VERSION,
        &IID_IDIRECT_INPUT8_A,
        None::<&mut Option<&'static str>>,
        false,
        &scenario,
    );
    assert_eq!(hr, E_POINTER);

    let unsupported_iid = Guid {
        data1: 0,
        data2: 0,
        data3: 0,
        data4: [0; 8],
    };
    let hr = direct_input8_create_with_scenario(
        true,
        DIRECTINPUT_VERSION,
        &unsupported_iid,
        Some(&mut out),
        false,
        &scenario,
    );
    assert_eq!(hr, DIERR_NOINTERFACE);
    assert_eq!(out, None);
}

#[test]
fn wine_create_test_accepts_both_directinput8_interfaces_and_iunknown() {
    // `dinput.c`: the entry point admits IDirectInput8A, IDirectInput8W and IUnknown.
    for iid in [IID_IDIRECT_INPUT8_A, IID_IDIRECT_INPUT8_W, IID_IUNKNOWN] {
        let mut out = None;
        let scenario = DirectCreateScenario::successful();
        let hr = direct_input8_create_with_scenario(
            true,
            DIRECTINPUT_VERSION,
            &iid,
            Some(&mut out),
            false,
            &scenario,
        );
        assert_eq!(hr, S_OK);
        assert_eq!(out, Some(RETURNED_INTERFACE));
    }
}

#[test]
fn wine_initialize_version_and_instance_checks() {
    // Exact branches in `dinput8_Initialize`; these cases align with the 0x800 version sweep in
    // `test_DirectInput8Create`.
    let cases = [
        (false, 0x0800, DIERR_INVALIDPARAM),
        (true, 0, DIERR_NOTINITIALIZED),
        (true, 0x07ff, DIERR_BETADIRECTINPUTVERSION),
        (true, 0x0800, S_OK),
        (true, 0x0801, DIERR_OLDDIRECTINPUTVERSION),
    ];
    for (has_instance, version, expected) in cases {
        assert_eq!(
            direct_input8_initialize_result(has_instance, version),
            expected,
            "hinstance={has_instance} version={version:#x}"
        );
    }
}

#[test]
fn wine_class_factory_supports_only_the_directinput8_coclass() {
    // `DllGetClassObject` compares against CLSID_DirectInput8. The factory QI accepts IUnknown
    // and IClassFactory only.
    for iid in [IID_IUNKNOWN, IID_ICLASS_FACTORY] {
        let mut out = None;
        assert_eq!(
            dll_get_class_object(&CLSID_DIRECT_INPUT8, &iid, Some(&mut out)),
            S_OK
        );
        assert!(std::ptr::eq(out.unwrap(), &DIRECT_INPUT8_CLASS_FACTORY));
    }

    let mut out = Some(&DIRECT_INPUT8_CLASS_FACTORY);
    let unsupported_iid = Guid {
        data1: 0,
        data2: 0,
        data3: 0,
        data4: [0; 8],
    };
    assert_eq!(
        dll_get_class_object(&CLSID_DIRECT_INPUT8, &unsupported_iid, Some(&mut out)),
        E_NOINTERFACE
    );
    assert!(out.is_none());

    out = Some(&DIRECT_INPUT8_CLASS_FACTORY);
    assert_eq!(
        dll_get_class_object(
            &CLSID_DIRECT_INPUT_DEVICE,
            &IID_ICLASS_FACTORY,
            Some(&mut out)
        ),
        CLASS_E_CLASSNOTAVAILABLE
    );
    assert!(std::ptr::eq(out.unwrap(), &DIRECT_INPUT8_CLASS_FACTORY));
}

#[test]
fn spec_export_table_and_idl_metadata_match_wine_sources() {
    assert_eq!(EXPORTS.len(), 5);
    assert_eq!(
        EXPORTS.map(|entry| (entry.name, entry.kind, entry.argument_count)),
        [
            ("DirectInput8Create", ExportKind::Stdcall, 5),
            ("DllCanUnloadNow", ExportKind::StdcallPrivate, 0),
            ("DllGetClassObject", ExportKind::StdcallPrivate, 3),
            ("DllRegisterServer", ExportKind::StdcallPrivate, 0),
            ("DllUnregisterServer", ExportKind::StdcallPrivate, 0),
        ]
    );
    assert!(export("directinput8create").is_none());
    assert_eq!(COCLASSES.len(), 2);
    assert_eq!(COCLASSES[0].clsid, CLSID_DIRECT_INPUT8);
    assert_eq!(COCLASSES[0].helpstring, "DirectInput8 Object");
    assert_eq!(COCLASSES[0].threading_model, ThreadingModel::Both);
    assert_eq!(COCLASSES[0].interface, "IDirectInput8");
    assert_eq!(COCLASSES[1].clsid, CLSID_DIRECT_INPUT_DEVICE);
    assert_eq!(COCLASSES[1].interface, "IDirectInputDevice8");
}
