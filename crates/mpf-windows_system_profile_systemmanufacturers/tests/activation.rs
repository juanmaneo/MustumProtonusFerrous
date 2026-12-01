use mpf_windows_system_profile_systemmanufacturers::{
    dll_get_activation_factory, FactoryInterface, Guid, CLASS_E_CLASSNOTAVAILABLE, E_NOINTERFACE,
    IID_IACTIVATION_FACTORY, IID_IAGILE_OBJECT, IID_IINSPECTABLE, IID_ISMBIOS_INFORMATION_STATICS,
    IID_IUNKNOWN, RUNTIME_CLASS_SMBIOS_INFORMATION,
};

#[test]
fn wine_activation_factory_class_lookup() {
    let factory = dll_get_activation_factory(RUNTIME_CLASS_SMBIOS_INFORMATION)
        .expect("Wine exposes the SmbiosInformation activation factory");

    // DllGetActivationFactory compares the raw HSTRING buffer with wcscmp: it is case-sensitive
    // and comparison stops at the first embedded NUL.
    assert!(
        dll_get_activation_factory(&format!("{RUNTIME_CLASS_SMBIOS_INFORMATION}\0tail")).is_ok()
    );
    for name in [
        "",
        "Windows.System.Profile.SystemManufacturers.SmbiosInformationInfo",
        "windows.system.profile.systemmanufacturers.smbiosinformation",
        "\0Windows.System.Profile.SystemManufacturers.SmbiosInformation",
    ] {
        assert_eq!(
            dll_get_activation_factory(name),
            Err(CLASS_E_CLASSNOTAVAILABLE),
            "unexpected activation for {name:?}"
        );
    }

    for iid in [
        IID_IUNKNOWN,
        IID_IINSPECTABLE,
        IID_IAGILE_OBJECT,
        IID_IACTIVATION_FACTORY,
    ] {
        assert_eq!(
            factory.query_interface(&iid),
            Ok(FactoryInterface::ActivationFactory)
        );
    }
    assert_eq!(
        factory.query_interface(&IID_ISMBIOS_INFORMATION_STATICS),
        Ok(FactoryInterface::SmbiosInformationStatics)
    );
    assert_eq!(
        factory.query_interface(&Guid::new(1, 2, 3, [4; 8])),
        Err(E_NOINTERFACE)
    );
}

#[test]
fn statics_interface_id_matches_wine_idl() {
    assert_eq!(
        IID_ISMBIOS_INFORMATION_STATICS,
        Guid::new(
            0x080cca7c,
            0x637c,
            0x48c4,
            [0xb7, 0x28, 0xf9, 0x27, 0x38, 0x12, 0xdb, 0x8e],
        )
    );
}
