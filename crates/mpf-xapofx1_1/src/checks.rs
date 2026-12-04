use super::*;

#[test]
fn version_and_exports_match_spec() {
    assert_eq!(XAPOFX1_VER, 1);
    assert_eq!(XAUDIO2_VER, 2);
    assert_eq!(MODULE_NAME, "xapofx1_1.dll");
    assert_eq!(EXPORTS.len(), 1);
    let entry = find_by_name("CreateFX").unwrap();
    assert!(
        entry
            == &ExportEntry {
                name: "CreateFX",
                ordinal: 1,
                calling_convention: "cdecl",
                arg_types: &["ptr", "ptr"],
                arg_count: 2,
                forwarder: None,
            }
    );
    assert_eq!(find_by_ordinal(1), Some(entry));
    assert!(find_by_ordinal(2).is_none());
    assert!(find_by_name("Missing").is_none());
}

#[test]
fn resolve_fx_class_maps_all_builtin_and_external_clsids() {
    assert!(resolve_fx_class(&CLSID_FX_REVERB27) == CreateFxTarget::BuiltIn(FxClass::Reverb));
    assert!(resolve_fx_class(&CLSID_FX_REVERB) == CreateFxTarget::BuiltIn(FxClass::Reverb));
    assert!(resolve_fx_class(&CLSID_FX_EQ27) == CreateFxTarget::BuiltIn(FxClass::Eq));
    assert!(resolve_fx_class(&CLSID_FX_EQ) == CreateFxTarget::BuiltIn(FxClass::Eq));
    assert!(resolve_fx_class(&CLSID_FX_ECHO27) == CreateFxTarget::BuiltIn(FxClass::Echo));
    assert!(resolve_fx_class(&CLSID_FX_ECHO) == CreateFxTarget::BuiltIn(FxClass::Echo));
    assert!(
        resolve_fx_class(&CLSID_FX_MASTERING_LIMITER27)
            == CreateFxTarget::BuiltIn(FxClass::MasteringLimiter)
    );
    assert!(
        resolve_fx_class(&CLSID_FX_MASTERING_LIMITER)
            == CreateFxTarget::BuiltIn(FxClass::MasteringLimiter)
    );
    assert!(resolve_fx_class(&IID_IUNKNOWN) == CreateFxTarget::ExternalCoCreate);
}

#[test]
fn xapo_create_instance_checks_outer_and_fx_classes() {
    assert!(xapo_create_instance_class(&CLSID_FX_REVERB, true) == Err(CLASS_E_NOAGGREGATION));
    assert!(xapo_create_instance_class(&CLSID_FX_REVERB, false) == Ok(FxClass::Reverb));
    assert!(xapo_create_instance_class(&CLSID_FX_EQ, false) == Ok(FxClass::Eq));
    assert!(xapo_create_instance_class(&CLSID_FX_ECHO, false) == Ok(FxClass::Echo));
    assert!(
        xapo_create_instance_class(&CLSID_FX_MASTERING_LIMITER, false)
            == Ok(FxClass::MasteringLimiter)
    );
    assert!(xapo_create_instance_class(&CLSID_FX_REVERB27, false) == Err(E_INVALIDARG));
    assert_eq!(xapo_cf_lock_server(true), S_OK);
}

#[test]
fn xapo_query_interface_and_helpers() {
    assert!(xapo_query_interface(&IID_IUNKNOWN) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO27) == Ok(XapoInterface::Xapo));
    assert!(xapo_query_interface(&IID_IXAPO_PARAMETERS) == Ok(XapoInterface::Parameters));
    assert!(xapo_query_interface(&IID_IXAPO27_PARAMETERS) == Ok(XapoInterface::Parameters));
    assert!(xapo_query_interface(&CLSID_FX_REVERB) == Err(E_NOINTERFACE));

    assert_eq!(calc_input_frames(480), 0);
    assert_eq!(calc_output_frames(480), 0);
    assert_eq!(get_registration_properties_status(S_OK), 0);
    assert_eq!(get_registration_properties_status(S_FALSE), 0);
    assert_eq!(get_registration_properties_status(E_NOTIMPL), E_NOTIMPL);
}
