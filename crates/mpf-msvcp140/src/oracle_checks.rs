use super::*;

#[test]
fn maps_win32_and_winsock_error_codes() {
    assert_eq!(winerror_map(2), 2);
    assert_eq!(winerror_map(5), 13);
    assert_eq!(winerror_map(10035), 140);
    assert_eq!(winerror_map_str(10061), "connection refused");
    assert_eq!(syserror_map(105), "operation Canceled");
    for &(winerr, errno) in WINERRORS {
        assert_eq!(winerror_map(winerr), errno);
        assert_ne!(winerror_map_str(winerr), "unknown error");
    }
}
