use mpf_xinput1_2::{
    gamepad_capabilities, get_capabilities, Axis, Capabilities, Controller, Controllers, Gamepad,
    HapticRole, Vibration, ERROR_BAD_ARGUMENTS, ERROR_DEVICE_NOT_CONNECTED,
    XINPUT_CAPS_FFB_SUPPORTED, XINPUT_DEVSUBTYPE_GAMEPAD, XINPUT_DEVTYPE_GAMEPAD,
    XINPUT_FLAG_GAMEPAD,
};

fn all_axes() -> [Axis; 6] {
    [
        Axis::LeftThumbX,
        Axis::LeftThumbY,
        Axis::RightThumbX,
        Axis::RightThumbY,
        Axis::LeftTrigger,
        Axis::RightTrigger,
    ]
}

#[test]
fn capabilities_without_axes_or_haptics_report_a_plain_gamepad() {
    let caps = gamepad_capabilities(&[], &[]);
    assert_eq!(caps.kind, XINPUT_DEVTYPE_GAMEPAD);
    assert_eq!(caps.subtype, XINPUT_DEVSUBTYPE_GAMEPAD);
    assert_eq!(caps.flags, 0);
    assert_eq!(
        caps.gamepad,
        Gamepad {
            buttons: 0xffff,
            ..Gamepad::default()
        },
        "every button is advertised, regardless of the button count"
    );
    assert_eq!(caps.vibration, Vibration::default());
}

#[test]
fn present_axes_use_wines_sizeof_plus_one_bit_masks() {
    let caps = gamepad_capabilities(&all_axes(), &[]);
    assert_eq!(
        caps.gamepad.left_trigger, 3,
        "(1 << (sizeof(BYTE) + 1)) - 1 is 3, not the full byte range"
    );
    assert_eq!(caps.gamepad.right_trigger, 3);
    assert_eq!(
        caps.gamepad.thumb_lx, 7,
        "(1 << (sizeof(SHORT) + 1)) - 1 is 7, not the full short range"
    );
    assert_eq!(caps.gamepad.thumb_ly, 7);
    assert_eq!(caps.gamepad.thumb_rx, 7);
    assert_eq!(caps.gamepad.thumb_ry, 7);
}

#[test]
fn missing_axes_keep_zero_capabilities() {
    let caps = gamepad_capabilities(&[Axis::RightTrigger], &[]);
    assert_eq!(caps.gamepad.right_trigger, 3);
    assert_eq!(caps.gamepad.left_trigger, 0);
    assert_eq!(caps.gamepad.thumb_lx, 0);
    assert_eq!(caps.gamepad.thumb_ry, 0);
}

#[test]
fn rumble_or_buzz_enables_force_feedback_with_full_motor_range() {
    for haptic in [HapticRole::Rumble, HapticRole::Buzz] {
        let caps = gamepad_capabilities(&[], &[haptic]);
        assert_eq!(caps.flags, XINPUT_CAPS_FFB_SUPPORTED, "{haptic:?}");
        assert_eq!(
            caps.vibration,
            Vibration {
                left_motor_speed: 255,
                right_motor_speed: 255,
            },
            "{haptic:?}"
        );
    }
}

#[test]
fn ignored_and_unsupported_haptics_do_not_enable_force_feedback() {
    let caps = gamepad_capabilities(&[], &[HapticRole::Ignored, HapticRole::Unsupported]);
    assert_eq!(caps.flags, 0);
    assert_eq!(caps.vibration, Vibration::default());
}

fn controller_with(caps: Capabilities) -> Controllers {
    let mut controllers: Controllers = Default::default();
    controllers[0] = Some(Controller::new(caps));
    controllers
}

#[test]
fn get_capabilities_rejects_index_four_without_refreshing() {
    let mut controllers: Controllers = controller_with(gamepad_capabilities(&[], &[]));
    let mut refreshed = false;
    let result = get_capabilities(&mut controllers, 4, 0, &mut |_| refreshed = true);
    assert_eq!(result, Err(ERROR_BAD_ARGUMENTS));
    assert!(!refreshed);
}

#[test]
fn get_capabilities_refreshes_empty_slot_and_returns_its_capabilities() {
    let mut controllers: Controllers = Default::default();
    let mut refreshes = 0;
    let caps = get_capabilities(&mut controllers, 2, 0, &mut |c| {
        refreshes += 1;
        c[2] = Some(Controller::new(gamepad_capabilities(
            &[],
            &[HapticRole::Rumble],
        )));
    })
    .expect("refresh connects the controller");
    assert_eq!(refreshes, 1);
    assert_eq!(caps.flags, XINPUT_CAPS_FFB_SUPPORTED);
}

#[test]
fn get_capabilities_reports_disconnected_when_refresh_finds_nothing() {
    let mut controllers: Controllers = Default::default();
    let result = get_capabilities(&mut controllers, 0, 0, &mut |_| {});
    assert_eq!(result, Err(ERROR_DEVICE_NOT_CONNECTED));
}

#[test]
fn get_capabilities_on_connected_slot_does_not_refresh() {
    let caps = gamepad_capabilities(&all_axes(), &[]);
    let mut controllers = controller_with(caps);
    let mut refreshed = false;
    let result = get_capabilities(&mut controllers, 0, 0, &mut |_| refreshed = true);
    assert_eq!(result, Ok(caps));
    assert!(!refreshed);
}

#[test]
fn gamepad_flag_requires_gamepad_subtype() {
    let mut other = gamepad_capabilities(&[], &[]);
    other.subtype = 0x02;
    let mut controllers = controller_with(other);

    assert_eq!(
        get_capabilities(&mut controllers, 0, XINPUT_FLAG_GAMEPAD, &mut |_| {}),
        Err(ERROR_DEVICE_NOT_CONNECTED),
        "XINPUT_FLAG_GAMEPAD rejects non-gamepad subtypes"
    );
    assert_eq!(
        get_capabilities(&mut controllers, 0, 0, &mut |_| {}),
        Ok(other),
        "without the flag, any connected device is reported"
    );
}
