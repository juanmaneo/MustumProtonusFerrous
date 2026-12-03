use mpf_activeds::{ads_str, binary_data, last_error};

#[test]
fn ads_string_model_replaces_target_contents() {
    let mut target = String::from("old");

    ads_str::realloc_ads_str(&mut target, "new");

    assert_eq!(
        target, "new",
        "the target should contain the replacement value"
    );
}

#[test]
fn binary_data_model_encodes_bytes_as_uppercase_escaped_octets() {
    assert_eq!(
        binary_data::encode_binary_data(&[0x00, 0xAF, 0xFF]),
        "\\00\\AF\\FF",
        "each byte should be encoded as a backslash and two uppercase hex digits"
    );
}

#[test]
fn last_error_model_records_and_replaces_the_record() {
    let mut last_error = last_error::LastError::default();
    last_error.set(5, "access denied", "LDAP");

    assert_eq!(
        last_error.code(),
        5,
        "the latest error code should be recorded"
    );
    assert_eq!(
        last_error.message(),
        "access denied",
        "the latest message should be recorded"
    );
    assert_eq!(
        last_error.provider(),
        "LDAP",
        "the latest provider should be recorded"
    );

    last_error.set(7, "", "");

    assert_eq!(
        last_error.code(),
        7,
        "setting a new error should replace its code"
    );
    assert_eq!(
        last_error.message(),
        "",
        "setting a new error should replace its message"
    );
    assert_eq!(
        last_error.provider(),
        "",
        "setting a new error should replace its provider"
    );
}
