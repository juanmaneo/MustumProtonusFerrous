use mpf_xinput1_2::{
    enable_controllers, gamepad_capabilities, set_state, Capabilities, Controller, Controllers,
    HapticRole, Vibration, ERROR_BAD_ARGUMENTS, ERROR_DEVICE_NOT_CONNECTED,
};

fn ffb_caps() -> Capabilities {
    gamepad_capabilities(&[], &[HapticRole::Rumble])
}

fn plain_caps() -> Capabilities {
    gamepad_capabilities(&[], &[])
}

fn vibration(left: u16, right: u16) -> Vibration {
    Vibration {
        left_motor_speed: left,
        right_motor_speed: right,
    }
}

#[test]
fn new_controller_is_enabled_with_zero_vibration() {
    let controller = Controller::new(ffb_caps());
    assert!(controller.is_enabled());
    assert_eq!(controller.vibration(), Vibration::default());
    assert_eq!(controller.capabilities(), ffb_caps());
}

#[test]
fn set_vibration_without_ffb_stores_nothing_and_sends_nothing() {
    let mut controller = Controller::new(plain_caps());
    assert_eq!(controller.set_vibration(vibration(100, 200)), None);
    assert_eq!(
        controller.vibration(),
        Vibration::default(),
        "HID_set_state returns before storing when FFB is unsupported"
    );
}

#[test]
fn changed_vibration_sends_both_motor_values() {
    let mut controller = Controller::new(ffb_caps());
    assert_eq!(
        controller.set_vibration(vibration(100, 200)),
        Some(vibration(100, 200)),
        "the report carries both motor speeds"
    );
    assert_eq!(controller.vibration(), vibration(100, 200));
}

#[test]
fn unchanged_vibration_sends_nothing() {
    let mut controller = Controller::new(ffb_caps());
    controller.set_vibration(vibration(100, 200));
    assert_eq!(controller.set_vibration(vibration(100, 200)), None);
    assert_eq!(
        controller.set_vibration(Vibration::default()),
        Some(Vibration::default())
    );
}

#[test]
fn changing_one_motor_sends_the_full_pair() {
    let mut controller = Controller::new(ffb_caps());
    controller.set_vibration(vibration(100, 200));
    assert_eq!(
        controller.set_vibration(vibration(100, 300)),
        Some(vibration(100, 300)),
        "a right-motor-only change still reports the left motor value"
    );
    assert_eq!(
        controller.set_vibration(vibration(150, 300)),
        Some(vibration(150, 300)),
        "a left-motor-only change still reports the right motor value"
    );
}

#[test]
fn vibration_is_stored_but_not_sent_while_disabled() {
    let mut controller = Controller::new(ffb_caps());
    assert_eq!(controller.disable(), None, "zero vibration is unchanged");
    assert!(!controller.is_enabled());

    assert_eq!(controller.set_vibration(vibration(1, 2)), None);
    assert_eq!(controller.vibration(), vibration(1, 2));
}

#[test]
fn disable_sends_zero_report_and_clears_stored_vibration() {
    let mut controller = Controller::new(ffb_caps());
    controller.set_vibration(vibration(100, 200));

    assert_eq!(
        controller.disable(),
        Some(Vibration::default()),
        "disabling a rumble controller stops its motors"
    );
    assert!(!controller.is_enabled());
    assert_eq!(controller.vibration(), Vibration::default());
    assert_eq!(controller.disable(), None, "a second disable does nothing");
}

#[test]
fn disable_without_ffb_only_clears_enabled() {
    let mut controller = Controller::new(plain_caps());
    assert_eq!(controller.disable(), None);
    assert!(!controller.is_enabled());
}

#[test]
fn enable_never_resends_stored_vibration() {
    let mut controller = Controller::new(ffb_caps());
    controller.disable();
    controller.set_vibration(vibration(100, 200));

    let mut controllers: Controllers = Default::default();
    controllers[0] = Some(controller);
    assert_eq!(
        enable_controllers(&mut controllers, true),
        Vec::new(),
        "Wine enables the controller with enabled still false during HID_set_state, so no report is sent"
    );
    let enabled = controllers[0].as_mut().expect("controller stays installed");
    assert!(enabled.is_enabled());
    assert_eq!(
        enabled.set_vibration(vibration(100, 200)),
        None,
        "the stored value was already accepted, so it is not sent on enable"
    );
}

#[test]
fn enable_controllers_disables_only_controllers_with_changed_rumble() {
    let mut rumbling = Controller::new(ffb_caps());
    rumbling.set_vibration(vibration(100, 200));
    let mut controllers: Controllers = Default::default();
    controllers[0] = Some(rumbling);
    controllers[1] = None;
    controllers[2] = Some(Controller::new(plain_caps()));
    controllers[3] = Some(Controller::new(ffb_caps()));

    assert_eq!(
        enable_controllers(&mut controllers, false),
        vec![(0, Vibration::default())],
        "only the rumbling FFB controller has a changed report to send"
    );
    assert!(controllers[2].as_ref().is_some_and(|c| !c.is_enabled()));
    assert_eq!(
        enable_controllers(&mut controllers, false),
        Vec::new(),
        "already disabled controllers are skipped"
    );
}

#[test]
fn set_state_rejects_index_four_without_refreshing() {
    let mut controllers: Controllers = Default::default();
    let mut refreshed = false;
    let result = set_state(&mut controllers, 4, vibration(1, 2), &mut |_| {
        refreshed = true
    });
    assert_eq!(result, Err(ERROR_BAD_ARGUMENTS));
    assert!(!refreshed);
}

#[test]
fn set_state_refreshes_empty_slot_and_reports_changed_vibration() {
    let mut controllers: Controllers = Default::default();
    let result = set_state(&mut controllers, 1, vibration(5, 6), &mut |c| {
        c[1] = Some(Controller::new(ffb_caps()));
    });
    assert_eq!(result, Ok(Some(vibration(5, 6))));
}

#[test]
fn set_state_reports_disconnected_when_refresh_finds_nothing() {
    let mut controllers: Controllers = Default::default();
    let result = set_state(&mut controllers, 0, vibration(5, 6), &mut |_| {});
    assert_eq!(result, Err(ERROR_DEVICE_NOT_CONNECTED));
}

#[test]
fn set_state_on_connected_slot_does_not_refresh() {
    let mut controllers: Controllers = Default::default();
    controllers[2] = Some(Controller::new(ffb_caps()));

    let mut refreshed = false;
    let result = set_state(&mut controllers, 2, vibration(0, 0), &mut |_| {
        refreshed = true
    });
    assert_eq!(result, Ok(None), "zero is unchanged from the initial state");
    assert!(!refreshed);
}
