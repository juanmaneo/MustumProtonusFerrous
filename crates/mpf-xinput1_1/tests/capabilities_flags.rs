use mpf_xinput1_1::{
    check_capabilities_args, ERROR_BAD_ARGUMENTS, ERROR_DEVICE_NOT_CONNECTED, ERROR_SUCCESS,
    XINPUT_FLAG_GAMEPAD, XUSER_MAX_COUNT,
};

#[test]
fn only_gamepad_flag_enforces_gamepad_subtype() {
    let non_gamepad_subtype = 0x02;
    let unrelated_flag = 0x8000_0000;

    assert_eq!(
        check_capabilities_args(0, unrelated_flag, true, non_gamepad_subtype),
        ERROR_SUCCESS,
        "unknown flag bits must not trigger subtype filtering"
    );
    assert_eq!(
        check_capabilities_args(
            0,
            XINPUT_FLAG_GAMEPAD | unrelated_flag,
            true,
            non_gamepad_subtype,
        ),
        ERROR_DEVICE_NOT_CONNECTED,
        "XINPUT_FLAG_GAMEPAD must still enforce the gamepad subtype"
    );
}

#[test]
fn invalid_index_is_rejected_before_connection_checks() {
    assert_eq!(
        check_capabilities_args(XUSER_MAX_COUNT + 1, XINPUT_FLAG_GAMEPAD, false, 0x02,),
        ERROR_BAD_ARGUMENTS
    );
}
