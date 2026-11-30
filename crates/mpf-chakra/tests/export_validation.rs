use mpf_chakra::{dll_get_class_object, CLASS_E_CLASSNOTAVAILABLE};

#[test]
fn class_object_unavailable_preserves_output_slot() {
    let mut output = Some(Box::new("existing object"));

    let result = dll_get_class_object(Some(&mut output));

    assert_eq!(
        result, CLASS_E_CLASSNOTAVAILABLE,
        "an unsupported class object request should report CLASS_E_CLASSNOTAVAILABLE"
    );
    assert_eq!(
        output.as_deref(),
        Some(&"existing object"),
        "the unavailable class object request should not modify the caller's output slot"
    );
}

#[test]
fn class_object_unavailable_handles_null_output_slot() {
    assert_eq!(
        dll_get_class_object::<u8>(None),
        CLASS_E_CLASSNOTAVAILABLE,
        "a null output slot should still report CLASS_E_CLASSNOTAVAILABLE"
    );
}
