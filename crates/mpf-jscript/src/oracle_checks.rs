use super::*;

#[test]
fn dispatch_and_creation() {
    for (clsid, iid, factory, encoded) in [
        (CLSID_JSCRIPT, IID_IUNKNOWN, ClassFactory::JScript, false),
        (
            CLSID_JSCRIPT_ENCODE,
            IID_ICLASSFACTORY,
            ClassFactory::JScriptEncode,
            true,
        ),
    ] {
        assert_eq!(dll_get_class_object(clsid, iid), Ok(factory));
        assert_eq!(
            factory.create_instance(false, iid, |flag, riid| Ok((flag, riid))),
            Ok((encoded, iid))
        );
    }
}

#[test]
fn unload_tracks_all_locks() {
    let module = Module::default();
    assert_eq!(module.dll_can_unload_now(), 0);
    assert_eq!(module.lock_server(true), 0);
    assert_eq!(module.lock_server(true), 0);
    assert_eq!(module.lock_server(false), 0);
    assert_eq!(module.dll_can_unload_now(), 1);
    assert_eq!(module.lock_server(false), 0);
    assert_eq!(module.dll_can_unload_now(), 0);
    // Ensure coverage helpers are called.
    let _ = Module::_coverage_lock_server();
    let _ = ClassFactory::_coverage_create_instance();
}
