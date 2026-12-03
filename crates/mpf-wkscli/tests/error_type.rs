//! Public-API tests for `WkscliError`.

use mpf_wkscli::*;

#[test]
fn codes_match_win32_statuses() {
    assert_eq!(
        WkscliError::InvalidParameter.code(),
        ERROR_INVALID_PARAMETER
    );
    assert_eq!(WkscliError::NotSupported.code(), ERROR_NOT_SUPPORTED);
}

#[test]
fn display_names_the_status() {
    assert_eq!(
        WkscliError::InvalidParameter.to_string(),
        "invalid parameter (87)"
    );
    assert_eq!(WkscliError::NotSupported.to_string(), "not supported (50)");
}

#[test]
fn error_is_a_std_error() {
    let boxed: Box<dyn std::error::Error> = Box::new(WkscliError::NotSupported);
    assert_eq!(boxed.to_string(), "not supported (50)");
}
