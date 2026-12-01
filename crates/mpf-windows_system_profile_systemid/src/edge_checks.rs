//! Expectations come from `dlls/windows.system.profile.systemid/main.c` and
//! `dlls/windows.system.profile.systemid/tests/systemid.c` (`test_SystemIdentification_Statics`).

use super::*;

const IID_IBUFFER: Guid = Guid::new(
    0x905a0fe0,
    0xbc53,
    0x11df,
    [0x8c, 0x49, 0x00, 0x1e, 0x4f, 0xc6, 0x86, 0xda],
);

fn publisher_info() -> SystemIdentificationInfo {
    let mut info = None;
    assert_eq!(
        SystemIdStatics.get_system_id_for_publisher(Some(&mut info)),
        S_OK
    );
    info.expect("GetSystemIdForPublisher did not write a result")
}

#[test]
fn hresult_values() {
    assert_eq!(S_OK, 0);
    assert_eq!(S_FALSE, 1);
    assert_eq!(E_NOTIMPL, 0x8000_4001);
    assert_eq!(E_NOINTERFACE, 0x8000_4002);
    assert_eq!(E_INVALIDARG, 0x8007_0057);
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE, 0x8004_0111);
}

#[test]
fn activation_factory_lookup() {
    // tests/systemid.c: RoGetActivationFactory(L"Windows.System.Profile.SystemIdentification")
    // succeeds.
    assert_eq!(
        dll_get_activation_factory("Windows.System.Profile.SystemIdentification"),
        Ok(SystemIdStatics)
    );
    // main.c: wcscmp on the raw buffer stops at the first NUL.
    assert_eq!(
        dll_get_activation_factory("Windows.System.Profile.SystemIdentification\0tail"),
        Ok(SystemIdStatics)
    );
    // wcscmp is case-sensitive; anything else is CLASS_E_CLASSNOTAVAILABLE.
    for name in [
        "",
        "windows.system.profile.systemidentification",
        "Windows.System.Profile.SystemIdentificatio",
        "Windows.System.Profile.SystemIdentificationInfo",
        "\0Windows.System.Profile.SystemIdentification",
        RUNTIME_CLASS_BUFFER,
    ] {
        assert_eq!(
            dll_get_activation_factory(name),
            Err(CLASS_E_CLASSNOTAVAILABLE),
            "{name:?}"
        );
    }
}

#[test]
fn dll_entry_point_stubs() {
    assert_eq!(
        dll_get_class_object(&IID_IUNKNOWN, &IID_IACTIVATION_FACTORY),
        CLASS_E_CLASSNOTAVAILABLE
    );
    assert_eq!(dll_can_unload_now(), S_FALSE);
}

#[test]
fn factory_query_interface() {
    let factory = SystemIdStatics;
    // tests/systemid.c: check_interface(factory, IUnknown/IInspectable, TRUE), IAgileObject
    // FALSE, and QueryInterface(ISystemIdentificationStatics) == S_OK.
    for iid in [IID_IUNKNOWN, IID_IINSPECTABLE, IID_IACTIVATION_FACTORY] {
        assert_eq!(
            factory.query_interface(&iid),
            Ok(StaticsInterface::ActivationFactory)
        );
    }
    assert_eq!(
        factory.query_interface(&IID_ISYSTEM_IDENTIFICATION_STATICS),
        Ok(StaticsInterface::SystemIdentificationStatics)
    );
    for iid in [
        IID_IAGILE_OBJECT,
        IID_ISYSTEM_IDENTIFICATION_INFO,
        IID_IBUFFER,
    ] {
        assert_eq!(factory.query_interface(&iid), Err(E_NOINTERFACE));
    }
}

#[test]
fn factory_stubs() {
    let factory = SystemIdStatics;
    assert_eq!(factory.get_iids(), E_NOTIMPL);
    assert_eq!(factory.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(factory.get_trust_level(), E_NOTIMPL);
    assert_eq!(factory.activate_instance(), E_NOTIMPL);

    let mut info = None;
    assert_eq!(factory.get_system_id_for_user(Some(&mut info)), E_NOTIMPL);
    assert_eq!(info, None);
    assert_eq!(factory.get_system_id_for_user(None), E_NOTIMPL);
}

#[test]
fn get_system_id_for_publisher_arguments() {
    // tests/systemid.c: GetSystemIdForPublisher(NULL) == E_INVALIDARG.
    assert_eq!(
        SystemIdStatics.get_system_id_for_publisher(None),
        E_INVALIDARG
    );
    // The NULL check comes before get_system_id.
    let calls = Cell::new(0);
    let counted = |capacity| {
        calls.set(calls.get() + 1);
        Buffer::create(capacity)
    };
    assert_eq!(
        SystemIdStatics.get_system_id_for_publisher_with(None, counted),
        E_INVALIDARG
    );
    assert_eq!(calls.get(), 0);
    let mut info = None;
    assert_eq!(
        SystemIdStatics.get_system_id_for_publisher_with(Some(&mut info), counted),
        S_OK
    );
    assert_eq!(calls.get(), 1);
    assert!(info.is_some());
}

#[test]
fn get_system_id_for_publisher_failure_propagates() {
    let previous = publisher_info();
    let mut info = Some(previous.clone());
    let mut requested = None;
    assert_eq!(
        SystemIdStatics.get_system_id_for_publisher_with(Some(&mut info), |capacity| {
            requested = Some(capacity);
            Err(CLASS_E_CLASSNOTAVAILABLE)
        }),
        CLASS_E_CLASSNOTAVAILABLE
    );
    // main.c: get_system_id asks IBufferFactory_Create for capacity 0.
    assert_eq!(requested, Some(SYSTEM_ID_CAPACITY));
    assert_eq!(SYSTEM_ID_CAPACITY, 0);
    assert_eq!(info, Some(previous));
}

#[test]
fn system_identification_info_properties() {
    let info = publisher_info();

    // tests/systemid.c: check_interface(system_id_info, IAgileObject, FALSE).
    assert_eq!(info.query_interface(&IID_IAGILE_OBJECT), E_NOINTERFACE);
    assert_eq!(
        info.query_interface(&IID_ISYSTEM_IDENTIFICATION_STATICS),
        E_NOINTERFACE
    );
    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_ISYSTEM_IDENTIFICATION_INFO,
    ] {
        assert_eq!(info.query_interface(&iid), S_OK);
    }
    assert_eq!(info.get_iids(), E_NOTIMPL);
    assert_eq!(info.get_runtime_class_name(), E_NOTIMPL);
    assert_eq!(info.get_trust_level(), E_NOTIMPL);

    // tests/systemid.c: get_Source(NULL) == E_INVALIDARG; get_Source succeeds. Windows reports
    // SystemIdentificationSource_Uefi (todo_wine); main.c sets SystemIdentificationSource_None.
    assert_eq!(info.source(None), E_INVALIDARG);
    let mut source = SystemIdentificationSource::Uefi;
    assert_eq!(info.source(Some(&mut source)), S_OK);
    assert_eq!(source, SystemIdentificationSource::None);

    // tests/systemid.c: get_Id(NULL) == E_INVALIDARG; two get_Id calls succeed.
    assert_eq!(info.id(None), E_INVALIDARG);
    let mut first = None;
    let mut second = None;
    assert_eq!(info.id(Some(&mut first)), S_OK);
    assert_eq!(info.id(Some(&mut second)), S_OK);
    let first = first.expect("get_Id did not write a buffer");
    let second = second.expect("get_Id did not write a buffer");
    // main.c: both calls hand out impl->system_id.
    assert!(Rc::ptr_eq(&first, &second));

    // tests/systemid.c: capacity != 0 is todo_wine; main.c creates an empty ID.
    assert_eq!(first.capacity(), 0);
    assert_eq!(first.length(), 0);
    assert!(first.bytes().is_empty());
}

#[test]
fn buffer_state() {
    // dlls/wintypes/buffer.c: Create sets capacity and a zero length; put_Length rejects
    // values above the capacity.
    let buffer = Buffer::create(4).expect("Create failed");
    assert_eq!(buffer.capacity(), 4);
    assert_eq!(buffer.length(), 0);
    assert_eq!(buffer.bytes().len(), 4);
    assert_eq!(buffer.set_length(4), S_OK);
    assert_eq!(buffer.length(), 4);
    assert_eq!(buffer.set_length(5), E_INVALIDARG);
    assert_eq!(buffer.length(), 4);
    assert_eq!(buffer.set_length(0), S_OK);
    assert_eq!(buffer.length(), 0);

    let empty = Buffer::create(0).expect("Create failed");
    assert_eq!(empty.set_length(1), E_INVALIDARG);
    assert_eq!(empty.set_length(0), S_OK);
}

#[test]
fn source_enum_values() {
    // include/windows.system.profile.idl: None = 0, Tpm = 1, Uefi = 2, Registry = 3.
    for (source, raw) in [
        (SystemIdentificationSource::None, 0),
        (SystemIdentificationSource::Tpm, 1),
        (SystemIdentificationSource::Uefi, 2),
        (SystemIdentificationSource::Registry, 3),
    ] {
        assert_eq!(source.raw(), raw);
        assert_eq!(SystemIdentificationSource::from_raw(raw), Some(source));
    }
    assert_eq!(SystemIdentificationSource::from_raw(4), None);
    assert_eq!(SystemIdentificationSource::from_raw(0xdeadbeef), None);
}

#[test]
fn guid_values() {
    assert_eq!(
        IID_IUNKNOWN,
        Guid {
            data1: 0,
            data2: 0,
            data3: 0,
            data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
        }
    );
    let factory_iid = [0xc0, 0, 0, 0, 0, 0, 0, 0x46];
    assert_eq!(
        Guid::new(0x35, 0, 0, std::hint::black_box(factory_iid)),
        IID_IACTIVATION_FACTORY
    );
    assert_ne!(IID_IUNKNOWN, IID_IACTIVATION_FACTORY);
    assert_eq!(
        StaticsInterface::ActivationFactory,
        StaticsInterface::ActivationFactory
    );
}
