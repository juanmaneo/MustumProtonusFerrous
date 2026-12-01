use mpf_activeds::object_open::{open_object_with_fallback, ADS_SECURE_AUTHENTICATION};
use mpf_activeds::{HResult, E_ADS_BAD_PATHNAME};

#[test]
fn successful_secure_open_does_not_retry() {
    let mut attempts = Vec::new();

    let result = open_object_with_fallback(|flags| {
        attempts.push(flags);
        Ok("opened")
    });

    assert_eq!(result, Ok("opened"));
    assert_eq!(attempts, [ADS_SECURE_AUTHENTICATION]);
}

#[test]
fn ordinary_secure_failure_retries_without_authentication() {
    let mut attempts = Vec::new();

    let result = open_object_with_fallback(|flags| {
        attempts.push(flags);
        match flags {
            ADS_SECURE_AUTHENTICATION => Err(0x8007_0005),
            0 => Ok("opened on retry"),
            _ => unreachable!("unexpected authentication flags"),
        }
    });

    assert_eq!(result, Ok("opened on retry"));
    assert_eq!(attempts, [ADS_SECURE_AUTHENTICATION, 0]);
}

#[test]
fn bad_pathname_does_not_retry() {
    let mut attempts = Vec::new();

    let result: Result<(), HResult> = open_object_with_fallback(|flags| {
        attempts.push(flags);
        Err(E_ADS_BAD_PATHNAME)
    });

    assert_eq!(result, Err(E_ADS_BAD_PATHNAME));
    assert_eq!(attempts, [ADS_SECURE_AUTHENTICATION]);
}

#[test]
fn returns_the_retry_error_if_both_attempts_fail() {
    let mut attempts = Vec::new();

    let result: Result<(), HResult> = open_object_with_fallback(|flags| {
        attempts.push(flags);
        Err(if flags == ADS_SECURE_AUTHENTICATION {
            0x8007_0005
        } else {
            0x8007_0006
        })
    });

    assert_eq!(result, Err(0x8007_0006));
    assert_eq!(attempts, [ADS_SECURE_AUTHENTICATION, 0]);
}
