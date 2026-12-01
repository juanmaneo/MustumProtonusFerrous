//! Expected values come from `dlls/windows.storage.applicationdata/applicationdata.c`,
//! `main.c`, `windows.storage.applicationdata.spec`, `libs/winecrt0/dll_canunload.c` and
//! `tests/data.c` in the Wine tree.

use super::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn reference_contract() {
    assert_eq!(MODULE, "windows.storage.applicationdata.dll");
    assert_eq!(IMPORTS, "combase");
    assert_eq!(
        (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
        (4, 1, 3)
    );
}

#[test]
fn hresult_values_match_winerror_h() {
    assert_eq!(S_OK, 0);
    assert_eq!(S_FALSE, 1);
    assert_eq!(E_NOTIMPL, 0x8000_4001);
    assert_eq!(E_NOINTERFACE, 0x8000_4002);
    assert_eq!(E_OUTOFMEMORY, 0x8007_000E);
    assert_eq!(E_INVALIDARG, 0x8007_0057);
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE, 0x8004_0111);
    assert_eq!(REGDB_E_CLASSNOTREG, 0x8004_0154);
    // HRESULT_FROM_WIN32: 0x80070000 | code. tests/data.c expects 0x80073d54 on Windows.
    assert_eq!(
        HRESULT_APPMODEL_ERROR_NO_PACKAGE,
        0x8007_0000 | APPMODEL_ERROR_NO_PACKAGE
    );
    assert_eq!(HRESULT_APPMODEL_ERROR_NO_PACKAGE, 0x8007_3d54);
}

#[test]
fn locality_values_match_idl() {
    use ApplicationDataLocality::*;
    let values = [Local, Roaming, Temporary, LocalCache, SharedLocal].map(|l| l as i32);
    assert_eq!(values, [0, 1, 2, 3, 4]);
}

/// `tests/data.c`: `RoGetActivationFactory(L"Windows.Storage.ApplicationData")` gives `S_OK`.
#[test]
fn activation_factory_for_application_data() {
    assert_eq!(
        dll_get_activation_factory(&wide("Windows.Storage.ApplicationData")),
        Ok(ApplicationDataStatics)
    );
}

#[test]
fn activation_factory_rejects_other_names() {
    for name in [
        "",
        "Windows.Storage.ApplicationDat",
        "Windows.Storage.ApplicationDataX",
        "windows.storage.applicationdata",
        "Windows.Storage.ApplicationDataContainer",
    ] {
        assert_eq!(
            dll_get_activation_factory(&wide(name)),
            Err(CLASS_E_CLASSNOTAVAILABLE),
            "{name:?}"
        );
    }
}

#[test]
fn activation_factory_name_ends_at_nul() {
    let mut name = wide(RUNTIME_CLASS_APPLICATION_DATA);
    name.push(0);
    name.extend(wide("ignored"));
    assert_eq!(
        dll_get_activation_factory(&name),
        Ok(ApplicationDataStatics)
    );
    assert_eq!(
        dll_get_activation_factory(&[0, b'W' as u16]),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
}

#[test]
fn class_object_and_unload_defaults() {
    assert_eq!(
        dll_get_class_object(IID_IUNKNOWN, IID_IUNKNOWN),
        CLASS_E_CLASSNOTAVAILABLE
    );
    assert_eq!(
        dll_get_class_object(0, IID_IACTIVATIONFACTORY),
        CLASS_E_CLASSNOTAVAILABLE
    );
    assert_eq!(dll_can_unload_now(), S_FALSE);
}

/// `tests/data.c`: `check_interface` on the factory for `IUnknown`, `IInspectable` and
/// `IAgileObject`, then `QueryInterface(IID_IApplicationDataStatics)` gives `S_OK`.
#[test]
fn factory_query_interface() {
    let factory = ApplicationDataStatics;
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IACTIVATIONFACTORY,
    ] {
        assert_eq!(
            factory.query_interface(iid),
            Ok(FactoryInterface::ActivationFactory)
        );
    }
    assert_eq!(
        factory.query_interface(IID_IAPPLICATIONDATASTATICS),
        Ok(FactoryInterface::ApplicationDataStatics)
    );
    for iid in [IID_IAPPLICATIONDATA, 0, u128::MAX] {
        assert_eq!(factory.query_interface(iid), Err(E_NOINTERFACE));
    }
}

#[test]
fn factory_stubs_are_not_implemented() {
    let factory = ApplicationDataStatics;
    assert_eq!(factory.get_iids(), E_NOTIMPL);
    assert_eq!(factory.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(factory.get_trust_level(), E_NOTIMPL);
    assert_eq!(factory.activate_instance(), E_NOTIMPL);
}

/// `tests/data.c`: `get_Current(NULL)` gives `E_INVALIDARG`. With a pointer, Windows gives
/// `0x80073d54` and no object (`todo_wine`); Wine gives `S_OK` and a new object.
#[test]
fn get_current() {
    let statics = ApplicationDataStatics;
    assert_eq!(statics.get_current(None), E_INVALIDARG);

    let mut application_data = None;
    assert_eq!(statics.get_current(Some(&mut application_data)), S_OK);

    assert_eq!(application_data, Some(ApplicationData));
}

#[test]
fn application_data_query_interface() {
    let data = ApplicationData;
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILEOBJECT,
        IID_IAPPLICATIONDATA,
    ] {
        assert_eq!(data.query_interface(iid), S_OK);
    }
    for iid in [IID_IACTIVATIONFACTORY, IID_IAPPLICATIONDATASTATICS, 0] {
        assert_eq!(data.query_interface(iid), E_NOINTERFACE);
    }
}

#[test]
fn application_data_stubs_are_not_implemented() {
    let data = ApplicationData;
    let results = [
        data.get_iids(),
        data.get_runtime_class_name(),
        data.get_trust_level(),
        data.get_version(),
        data.set_version_async(0),
        data.set_version_async(u32::MAX),
        data.clear_all_async(),
        data.clear_async(ApplicationDataLocality::Local),
        data.clear_async(ApplicationDataLocality::SharedLocal),
        data.get_local_settings(),
        data.get_roaming_settings(),
        data.get_local_folder(),
        data.get_roaming_folder(),
        data.get_temporary_folder(),
        data.add_data_changed(),
        data.remove_data_changed(0),
        data.remove_data_changed(i64::MIN),
        data.signal_data_changed(),
        data.get_roaming_storage_quota(),
    ];
    assert!(results.iter().all(|&hr| hr == E_NOTIMPL));
}

#[test]
fn derived_impls() {
    assert_eq!(
        format!("{:?}", FactoryInterface::ApplicationDataStatics),
        "ApplicationDataStatics"
    );
    assert_eq!(format!("{:?}", ApplicationDataLocality::Roaming), "Roaming");
    assert_eq!(format!("{:?}", ApplicationData), "ApplicationData");
    assert_eq!(
        format!("{:?}", ApplicationDataStatics),
        "ApplicationDataStatics"
    );
    let locality = ApplicationDataLocality::Temporary;
    let copy = locality;
    assert_eq!(copy, locality);
}
