use super::*;

#[test]
fn selects_document_and_protocol_interfaces() {
    for (clsid, class) in [
        (CLSID_HTML_DOCUMENT, Class::HtmlDocument),
        (CLSID_MHTML_DOCUMENT, Class::MhtmlDocument),
        (CLSID_HTML_LOAD_OPTIONS, Class::HtmlLoadOptions),
    ] {
        assert_eq!(
            dll_get_class_object(clsid, IID_IUNKNOWN),
            Ok((class, Interface::ClassFactory))
        );
    }
    for (clsid, class) in [
        (CLSID_ABOUT_PROTOCOL, Class::AboutProtocol),
        (CLSID_JS_PROTOCOL, Class::JsProtocol),
        (CLSID_RES_PROTOCOL, Class::ResProtocol),
    ] {
        assert_eq!(
            dll_get_class_object(clsid, IID_ICLASSFACTORY),
            Ok((class, Interface::ClassFactory))
        );
        for iid in [IID_IUNKNOWN, IID_IINTERNET_PROTOCOL_INFO] {
            assert_eq!(
                dll_get_class_object(clsid, iid),
                Ok((class, Interface::InternetProtocolInfo))
            );
        }
    }
}

#[test]
fn exported_return_values() {
    assert_eq!(rni_get_compatible_version(), 0x20000);
    assert_eq!(run_html_application(), 0);
    assert_eq!(show_html_dialog(), 0x8000_4001u32 as i32);
    // Ensure coverage helpers are called.
    let _ = _coverage_dll_get_class_object();
    let _ = _coverage_update_registration();
}

#[test]
fn resources_precede_server_registration_in_both_directions() {
    let resources_called = std::cell::Cell::new(false);
    for install in [true, false] {
        resources_called.set(false);
        let status = update_registration(
            install,
            |set| {
                assert_eq!(set, install);
                resources_called.set(true);
                1
            },
            |set| {
                assert!(resources_called.get());
                assert_eq!(set, install);
                E_NOINTERFACE
            },
        );
        assert_eq!(status, E_NOINTERFACE);
    }
}
