use super::*;

fn successful_server(_: bool) -> i32 {
    0
}

#[test]
fn unimplemented_classes_and_unsupported_interfaces() {
    for clsid in [
        0,
        0x3050f3da_98b5_11cf_bb82_00aa00bdce0b,
        0x76e67a63_06e9_11d2_a840_006008059382,
    ] {
        assert_eq!(
            dll_get_class_object(clsid, IID_ICLASSFACTORY),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
    }
    assert_eq!(
        dll_get_class_object(CLSID_HTML_DOCUMENT, IID_IINTERNET_PROTOCOL_INFO),
        Err(E_NOINTERFACE)
    );
    assert_eq!(
        dll_get_class_object(CLSID_RES_PROTOCOL, 0),
        Err(E_NOINTERFACE)
    );
}

#[test]
fn resource_failure_skips_the_server() {
    let status = std::cell::Cell::new(E_NOINTERFACE);
    let resources = |_: bool| status.get();

    assert_eq!(successful_server(true), 0);
    assert_eq!(
        update_registration(true, resources, successful_server),
        E_NOINTERFACE
    );
    status.set(0);
    assert_eq!(update_registration(false, resources, successful_server), 0);
}
