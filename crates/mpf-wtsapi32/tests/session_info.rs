use mpf_wtsapi32::{constant_session_info_w, ConstantSessionInfo};

const WTS_CONNECT_STATE: i32 = 8;
const WTS_CLIENT_PROTOCOL_TYPE: i32 = 16;
const WTS_USER_NAME: i32 = 5;
const WTS_SESSION_INFO: i32 = 24;

#[test]
fn connect_state_is_wts_active_in_four_bytes() {
    assert_eq!(
        constant_session_info_w(WTS_CONNECT_STATE),
        Some(ConstantSessionInfo { value: 0, size: 4 }),
        "WTSConnectState must return WTSActive as a 4-byte WTS_CONNECTSTATE_CLASS"
    );
}

#[test]
fn client_protocol_type_is_zero_in_two_bytes() {
    assert_eq!(
        constant_session_info_w(WTS_CLIENT_PROTOCOL_TYPE),
        Some(ConstantSessionInfo { value: 0, size: 2 }),
        "WTSClientProtocolType must return a 2-byte USHORT of 0"
    );
}

#[test]
fn classes_that_read_os_state_have_no_constant() {
    assert_eq!(
        constant_session_info_w(WTS_USER_NAME),
        None,
        "WTSUserName reads the OS user name"
    );
    assert_eq!(
        constant_session_info_w(WTS_SESSION_INFO),
        None,
        "WTSSessionInfo reads the session and the clock"
    );
}
