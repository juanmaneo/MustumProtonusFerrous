use super::*;

#[test]
fn unmapped_codes_keep_the_version_140_fallbacks() {
    assert_eq!(syserror_map(0), "success");
    assert_eq!(syserror_map(-1), "unknown error");
    assert_eq!(syserror_map(131), "unknown error");
    assert_eq!(winerror_map(i32::MAX), 0);
    assert_eq!(winerror_map_str(-1), "success");
}
