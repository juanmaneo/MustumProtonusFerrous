use super::*;

fn successful_create(_: bool, _: u128) -> Result<(), i32> {
    Ok(())
}

fn failing_create(_: bool, _: u128) -> Result<(), i32> {
    Err(E_NOINTERFACE)
}

#[test]
fn rejects_unknown_classes_interfaces_and_aggregation() {
    assert_eq!(dll_get_class_object(0, 0), Err(CLASS_E_CLASSNOTAVAILABLE));
    assert_eq!(dll_get_class_object(CLSID_JSCRIPT, 0), Err(E_NOINTERFACE));
    assert_eq!(
        ClassFactory::JScript.create_instance(true, 0, successful_create),
        Err(CLASS_E_NOAGGREGATION)
    );
    assert_eq!(
        ClassFactory::JScript.create_instance(false, 0, successful_create),
        Ok(())
    );
    assert_eq!(
        ClassFactory::JScriptEncode.create_instance(false, 0, failing_create),
        Err(E_NOINTERFACE)
    );
}
