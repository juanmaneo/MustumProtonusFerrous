use super::async_op::{AsyncOperation, EventHandlers, Status, TokenSource};
use super::force_feedback::{
    effects_paused, load_result, master_gain, master_gain_data, motor_enabled, ConditionKind,
    Effect, EffectState, Envelope, LoadResult, Parameters, PeriodicKind, Specific, Timed, Vector3,
};
use super::gamepad::{
    vibration_changed, Gamepad, GamepadReading, GamepadVibration, ProviderVibration, A, B,
    DPAD_DOWN, DPAD_LEFT, DPAD_RIGHT, DPAD_UP, LEFT_SHOULDER, LEFT_THUMBSTICK, MENU,
    RIGHT_SHOULDER, RIGHT_THUMBSTICK, VIEW, X, Y,
};
use super::provider::{
    controller_type, device_format, product_vendor_id, raw_reading, same_device_path, update_state,
    ControllerState, ControllerType, DeviceFormat, JoystickState,
};
use super::vector::Vector;
use super::{
    activation_factory, class_object, CLASS_E_CLASSNOTAVAILABLE, E_BOUNDS, E_FAIL,
    E_ILLEGAL_DELEGATE_ASSIGNMENT, E_ILLEGAL_METHOD_CALL, E_ILLEGAL_STATE_CHANGE, E_INVALIDARG,
    E_UNEXPECTED, S_FALSE, S_OK,
};

const DEVICE_FULL: u32 = 0x8004_0201; // dinput.h DIERR_DEVICEFULL

#[test]
fn activation_names() {
    // main.c DllGetActivationFactory / DllGetClassObject
    for name in [
        "Windows.Gaming.Input.RawGameController",
        "Windows.Gaming.Input.Gamepad",
        "Windows.Gaming.Input.RacingWheel",
        "Windows.Gaming.Input.Custom.GameControllerFactoryManager",
        "Windows.Gaming.Input.ForceFeedback.ConstantForceEffect",
        "Windows.Gaming.Input.ForceFeedback.RampForceEffect",
        "Windows.Gaming.Input.ForceFeedback.PeriodicForceEffect",
        "Windows.Gaming.Input.ForceFeedback.ConditionForceEffect",
    ] {
        assert_eq!(activation_factory(name), S_OK);
    }
    assert_eq!(
        activation_factory("Windows.Gaming.Input.ArcadeStick"),
        CLASS_E_CLASSNOTAVAILABLE
    );
    assert_eq!(class_object(), CLASS_E_CLASSNOTAVAILABLE);
}

#[test]
fn provider_paths_and_types() {
    // provider.c provider_create: only \\?\HID# paths, &IG_ skipped, &XI_ is xusb
    assert_eq!(
        device_format(r"\\?\hid#vid_045e&pid_028e&xi_00#7&1#{guid}"),
        Some(DeviceFormat::Xusb)
    );
    assert_eq!(
        device_format(r"\\?\HID#VID_045E&PID_028E&IG_00#7&1#{guid}"),
        None
    );
    assert_eq!(
        device_format(r"\\?\HID#VID_046D&PID_C262#8&2#{guid}"),
        Some(DeviceFormat::Hid)
    );
    assert_eq!(device_format(r"\\?\HID#short"), Some(DeviceFormat::Hid));
    assert_eq!(device_format(r"\\?\HID#"), Some(DeviceFormat::Hid));
    assert_eq!(device_format(r"\\?\USB#VID_045E"), None);
    assert_eq!(device_format("x"), None);
    // provider.c get_Type: &XI_ -> Gamepad, DI8DEVTYPE_DRIVING (0x16) or one FF axis -> RacingWheel
    let xi = r"\\?\HID#VID_045E&PID_028E&XI_00#7&1#{guid}";
    assert_eq!(controller_type(xi, 0x16, Some(1)), ControllerType::Gamepad);
    let hid = r"\\?\HID#VID_046D&PID_C262#8&2#{guid}";
    assert_eq!(
        controller_type(hid, 0x0116, None),
        ControllerType::RacingWheel
    );
    assert_eq!(
        controller_type(hid, 0x14, Some(1)),
        ControllerType::RacingWheel
    );
    assert_eq!(
        controller_type(hid, 0x14, Some(2)),
        ControllerType::Joystick
    );
    assert_eq!(controller_type(hid, 0x14, None), ControllerType::Joystick);
    assert_eq!(
        controller_type("nohash", 0x14, None),
        ControllerType::Joystick
    );
    // provider.c HIWORD = product, LOWORD = vendor
    assert_eq!(product_vendor_id(0x028E_045E), (0x028E, 0x045E));
    assert!(same_device_path(hid, &hid.to_lowercase()));
    assert!(!same_device_path(hid, xi));
}

#[test]
fn provider_state_conversion() {
    // provider.c wine_provider_get_State
    let mut state = ControllerState::default();
    let mut sample = JoystickState::default();
    sample.axes[0] = 65535;
    sample.axes[31] = 13107;
    sample.buttons[0] = 0x80;
    sample.buttons[127] = 1;
    sample.pov = [u32::MAX, 0, 4500, 31500];
    update_state(&mut state, Some(&sample), 42);
    assert_eq!(state.timestamp, 42);
    assert_eq!(state.axes[0], 1.0);
    assert_eq!(state.axes[31], 13107.0 / 65535.0);
    assert!(state.buttons[0] && state.buttons[127] && !state.buttons[1]);
    assert_eq!(state.switches, [0, 1, 2, 8]);
    // failed GetDeviceState keeps the previous state and still returns S_OK
    update_state(&mut state, None, 99);
    assert_eq!(state.timestamp, 42);
    // controller.c controller_GetCurrentReading copies prefixes
    let mut axes = [0.0; 2];
    let mut buttons = [false; 1];
    let mut switches = [9; 4];
    assert_eq!(
        raw_reading(&state, &mut axes, &mut buttons, &mut switches),
        Ok(42)
    );
    assert_eq!((axes[0], buttons[0], switches), (1.0, true, [0, 1, 2, 8]));
    assert_eq!(
        raw_reading(&state, &mut [0.0; 33], &mut [], &mut []),
        Err(E_INVALIDARG)
    );
    assert_eq!(
        raw_reading(&state, &mut [], &mut [false; 129], &mut []),
        Err(E_INVALIDARG)
    );
    assert_eq!(
        raw_reading(&state, &mut [], &mut [], &mut [0; 5]),
        Err(E_INVALIDARG)
    );
}

#[test]
fn gamepad_reading_latch_and_mapping() {
    // gamepad.c gamepad_GetCurrentReading
    let initial = ControllerState::default();
    let mut pad = Gamepad::new(initial.clone());
    let mut same = initial.clone();
    same.timestamp = 7; // timestamp is excluded from the memcmp
    assert_eq!(pad.current_reading(&same), GamepadReading::default());
    let mut state = initial.clone();
    state.timestamp = 8;
    state.axes[..6].copy_from_slice(&[0.0, 1.0, 0.25, 0.75, 0.5, 1.0]);
    state.buttons[..10].fill(true);
    state.switches[0] = 2; // UpRight
    let reading = pad.current_reading(&state);
    assert_eq!(
        reading.buttons,
        A | B
            | X
            | Y
            | LEFT_SHOULDER
            | RIGHT_SHOULDER
            | VIEW
            | MENU
            | LEFT_THUMBSTICK
            | RIGHT_THUMBSTICK
            | DPAD_UP
            | DPAD_RIGHT
    );
    assert_eq!(reading.timestamp, 8);
    assert_eq!(reading.left_thumbstick_x, 1.0);
    assert_eq!(reading.left_thumbstick_y, -1.0);
    assert_eq!(reading.left_trigger, 0.5);
    assert_eq!(reading.right_thumbstick_x, 0.5);
    assert_eq!(reading.right_thumbstick_y, -0.5);
    assert_eq!(reading.right_trigger, 1.0);
    // once changed, the initial state no longer yields a zeroed reading
    let latched = pad.current_reading(&initial);
    assert_eq!(latched.left_thumbstick_x, -1.0);
    assert_eq!(latched.buttons, 0);
    let mut by_switch = |pos| {
        let mut s = initial.clone();
        s.switches[0] = pos;
        pad.current_reading(&s).buttons
    };
    assert_eq!(by_switch(1), DPAD_UP);
    assert_eq!(by_switch(3), DPAD_RIGHT);
    assert_eq!(by_switch(4), DPAD_DOWN | DPAD_RIGHT);
    assert_eq!(by_switch(5), DPAD_DOWN);
    assert_eq!(by_switch(6), DPAD_DOWN | DPAD_LEFT);
    assert_eq!(by_switch(7), DPAD_LEFT);
    assert_eq!(by_switch(8), DPAD_UP | DPAD_LEFT);
    // a button-only change also trips the latch
    let mut fresh = Gamepad::new(initial.clone());
    let mut pressed = initial.clone();
    pressed.buttons[0] = true;
    assert_eq!(fresh.current_reading(&pressed).buttons, A);
    let mut fresh = Gamepad::new(initial.clone());
    let mut moved = initial.clone();
    moved.switches[1] = 1;
    assert_eq!(fresh.current_reading(&moved).buttons, 0);
}

#[test]
fn gamepad_vibration() {
    // gamepad.c get_Vibration / put_Vibration scale by 65535
    let provider = ProviderVibration {
        rumble: 65535,
        buzz: 0,
        left: 13107,
        right: 1,
    };
    let value = GamepadVibration::from(provider);
    assert_eq!(value.left_motor, 1.0);
    assert_eq!(value.right_motor, 0.0);
    assert_eq!(value.left_trigger, 13107.0 / 65535.0);
    assert_eq!(value.right_trigger, 1.0 / 65535.0);
    let back = ProviderVibration::from(GamepadVibration {
        left_motor: 1.0,
        right_motor: 0.5,
        left_trigger: -1.0,
        right_trigger: 2.0,
    });
    assert_eq!(
        back,
        ProviderVibration {
            rumble: 65535,
            buzz: 32767,
            left: 0,
            right: 65535
        }
    );
    // provider.c put_Vibration early-outs when unchanged
    assert!(!vibration_changed(provider, provider));
    assert!(vibration_changed(provider, back));
}

fn dir(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3 { x, y, z }
}

#[test]
fn effect_defaults_and_constant() {
    // force_feedback.c force_feedback_effect_create
    let mut effect = Effect::default();
    assert_eq!(
        (effect.gain, effect.axis_count, effect.axes),
        (10000, u32::MAX, [0, 4, 8])
    );
    assert_eq!(effect.gain(), 1.0);
    // constant_effect.c SetParameters + effect_impl_put_Parameters
    effect.set_parameters(Parameters::Constant {
        direction: dir(-0.5, 0.25, 1.0),
        timed: Timed::simple(10_000_000),
    });
    assert_eq!(
        effect.specific,
        Some(Specific::Constant { magnitude: -5000 })
    );
    assert_eq!(
        (effect.duration, effect.start_delay, effect.repeat_count),
        (1_000_000, 0, 1)
    );
    assert_eq!(effect.directions, [-5000, 2500, 10000]);
    assert_eq!(effect.envelope, None);
    // positive X keeps the sign; negative duration/delay clamp to 0; > INFINITE clamps
    effect.set_parameters(Parameters::Constant {
        direction: dir(0.5, 0.0, 0.0),
        timed: Timed {
            duration: -5,
            start_delay: i64::MAX,
            repeat_count: 3,
            gain: 0.5,
            envelope: None,
        },
    });
    assert_eq!(
        effect.specific,
        Some(Specific::Constant { magnitude: 2500 })
    );
    assert_eq!(
        (effect.duration, effect.start_delay, effect.repeat_count),
        (0, u32::MAX, 3)
    );
    assert_eq!(effect.directions, [-5000, 0, 0]);
}

#[test]
fn effect_ramp_with_envelope() {
    // ramp_effect.c SetParametersWithEnvelope: duration = attack + sustain + release
    let timed = Timed::with_envelope(
        Envelope {
            attack_duration: 1_000,
            release_duration: 3_000,
            attack_gain: 0.25,
            release_gain: 0.75,
        },
        2_000,
        0.5,
        400,
        2,
    );
    assert_eq!(
        (
            timed.duration,
            timed.start_delay,
            timed.repeat_count,
            timed.gain
        ),
        (6_000, 400, 2, 0.5)
    );
    let mut effect = Effect::default();
    effect.set_parameters(Parameters::Ramp {
        start: dir(-1.0, 0.0, 0.0),
        end: dir(0.5, 0.0, 0.0),
        timed,
    });
    assert_eq!(
        effect.specific,
        Some(Specific::Ramp {
            start: -5000,
            end: 2500
        })
    );
    assert_eq!(
        (effect.duration, effect.start_delay, effect.repeat_count),
        (600, 40, 2)
    );
    let env = effect.envelope.expect("envelope");
    assert_eq!((env.attack_time, env.attack_level), (100, 2500));
    assert_eq!((env.fade_time, env.fade_level), (300, 7500));
    assert_eq!(effect.directions, [-10000, 0, 0]);
    // dwFadeTime wraps when release exceeds the duration (unsigned arithmetic)
    let mut wrapped = Effect::default();
    let big = Timed::with_envelope(
        Envelope {
            attack_duration: 0,
            release_duration: 100,
            attack_gain: 0.0,
            release_gain: 0.0,
        },
        -50,
        1.0,
        0,
        1,
    );
    wrapped.set_parameters(Parameters::Ramp {
        start: dir(1.0, 0.0, 0.0),
        end: dir(0.0, 0.0, 0.0),
        timed: big,
    });
    assert_eq!(
        wrapped.envelope.map(|e| e.fade_time),
        Some(5u32.wrapping_sub(10))
    );
}

#[test]
fn effect_periodic_and_condition() {
    // periodic_effect.c: type = 10 + kind
    assert_eq!(PeriodicKind::SquareWave.type_id(), 10);
    assert_eq!(PeriodicKind::SawtoothWaveDown.type_id(), 14);
    assert_eq!(ConditionKind::Spring.type_id(), 20);
    assert_eq!(ConditionKind::Friction.type_id(), 23);
    let periodic = Parameters::Periodic {
        kind: PeriodicKind::SineWave,
        direction: dir(0.5, -0.5, 0.0),
        timed: Timed::simple(20_000_000),
        frequency: 4.0,
        phase: 0.5,
        bias: -0.25,
    };
    assert_eq!(periodic.type_id(), 11);
    let mut effect = Effect::default();
    effect.set_parameters(periodic);
    assert_eq!(
        effect.specific,
        Some(Specific::Periodic {
            magnitude: 10000,
            period: 250_000,
            phase: 18000,
            offset: -2500
        })
    );
    assert_eq!((effect.duration, effect.repeat_count), (2_000_000, 1));
    // periodic never flips sign: direction is only negated
    assert_eq!(effect.directions, [-5000, 5000, 0]);
    // condition_effect.c: all fields pass through, no envelope; put_Parameters uses atan/(pi/2)
    let condition = Parameters::Condition {
        kind: ConditionKind::Damper,
        direction: dir(1.0, 0.5, 0.0),
        positive_coeff: 1.0,
        negative_coeff: -1.0,
        max_positive_magnitude: 0.5,
        max_negative_magnitude: 0.25,
        deadzone: 0.1,
        bias: 0.2,
    };
    assert_eq!(condition.type_id(), 21);
    assert_eq!(
        Parameters::Constant {
            direction: dir(0.0, 0.0, 0.0),
            timed: Timed::simple(0)
        }
        .type_id(),
        1
    );
    let mut effect = Effect {
        repeat_count: 7,
        ..Effect::default()
    };
    effect.set_parameters(condition);
    assert_eq!(
        effect.specific,
        Some(Specific::Condition {
            positive_coefficient: 5000,
            negative_coefficient: -5000,
            positive_saturation: 5000,
            negative_saturation: 2500,
            dead_band: 1000,
            offset: 2000,
        })
    );
    assert_eq!(
        (effect.duration, effect.start_delay, effect.repeat_count),
        (u32::MAX, 0, 1)
    );
    // condition sign is -1, so direction keeps its original orientation
    assert_eq!(effect.directions, [10000, 5000, 0]);
}

#[test]
fn effect_direction_slots_follow_axes() {
    // effect_impl_put_Parameters only fills directions for DIJOFS_X/Y/Z in sequence
    let params = Parameters::Constant {
        direction: dir(1.0, 1.0, 1.0),
        timed: Timed::simple(0),
    };
    let mut effect = Effect {
        axes: [4, 8, 0],
        ..Effect::default()
    };
    effect.set_parameters(params);
    assert_eq!(effect.directions, [-10000, -10000, 0]);
    let mut effect = Effect {
        axes: [0, 8, 4],
        ..Effect::default()
    };
    effect.set_parameters(params);
    assert_eq!(effect.directions, [-10000, -10000, 0]);
    let mut effect = Effect {
        axes: [0, 4, 0],
        ..Effect::default()
    };
    effect.set_parameters(params);
    assert_eq!(effect.directions, [-10000, -10000, 0]);
}

#[test]
fn effect_gain_state_and_control() {
    // force_feedback.c effect_put_Gain returns S_FALSE until loaded
    let mut effect = Effect::default();
    assert_eq!(effect.set_gain(0.33335), S_FALSE);
    assert_eq!(effect.gain, 3334);
    assert_eq!(effect.gain(), 0.3334);
    // effect_get_State / Start / Stop / TryUnloadEffect without a device effect
    assert_eq!(effect.state(Ok(1)), EffectState::Stopped);
    assert_eq!(effect.start_or_stop(), E_UNEXPECTED);
    assert_eq!(effect.unload(), E_FAIL);
    effect.loaded = true;
    assert_eq!(effect.set_gain(1.0), S_OK);
    assert_eq!(effect.state(Err(E_FAIL)), EffectState::Faulted);
    assert_eq!(effect.state(Ok(1)), EffectState::Running); // DIEGES_PLAYING
    assert_eq!(effect.state(Ok(2)), EffectState::Stopped); // DIEGES_EMULATED
    assert_eq!(EffectState::Paused as u32, 2);
    assert_eq!(effect.start_or_stop(), S_OK);
    assert_eq!(effect.unload(), S_OK);
    assert!(!effect.loaded);
}

#[test]
fn effect_axis_remap() {
    // force_feedback.c motor_load_effect_async
    let mut effect = Effect {
        directions: [1, 2, 3],
        ..Effect::default()
    };
    effect.remap_axes(None);
    assert_eq!(effect.axis_count, 0);
    assert_eq!(effect.axes, [0, 4, 8]);
    let mut effect = Effect {
        directions: [1, 2, 3],
        ..Effect::default()
    };
    effect.remap_axes(Some(0x4 | 0x1)); // X | Z
    assert_eq!(
        (effect.axis_count, effect.axes, effect.directions),
        (2, [0, 8, 8], [1, 3, 3])
    );
    // a second load with cAxes already set leaves everything alone
    effect.remap_axes(Some(0x2));
    assert_eq!(
        (effect.axis_count, effect.axes, effect.directions),
        (2, [0, 8, 8], [1, 3, 3])
    );
    let mut effect = Effect {
        directions: [1, 2, 3],
        ..Effect::default()
    };
    effect.remap_axes(Some(0));
    assert_eq!((effect.axis_count, effect.directions), (0, [1, 2, 3]));
    // load result mapping and motor property helpers
    assert_eq!(load_result(S_OK), LoadResult::Succeeded);
    assert_eq!(load_result(DEVICE_FULL), LoadResult::EffectStorageFull);
    assert_eq!(load_result(E_FAIL), LoadResult::EffectNotSupported);
    assert_eq!(master_gain(None), 1.0);
    assert_eq!(master_gain(Some(2500)), 0.25);
    assert_eq!(master_gain_data(0.99999), 9999);
    assert!(effects_paused(Some(0x4)) && !effects_paused(Some(0x1)) && !effects_paused(None));
    assert!(motor_enabled(Some(0x1)) && !motor_enabled(Some(0x20)) && !motor_enabled(None));
}

#[test]
fn vector_semantics() {
    // tests/input.c: GetAt(size) and GetMany(size) are E_BOUNDS, IndexOf of unknown is (0, FALSE)
    let empty: Vector<u32> = Vector::default();
    assert_eq!(empty.get_at(0), Err(E_BOUNDS));
    assert_eq!(empty.get_many(0, 1), Err(E_BOUNDS));
    assert_eq!(empty.index_of(&0xdead_beef), (0, false));
    let mut v = Vector::new(vec![1, 2, 3]);
    assert_eq!(v.size(), 3);
    assert_eq!(v.get_at(2), Ok(&3));
    assert_eq!(v.index_of(&2), (1, true));
    assert_eq!(v.set_at(3, 9), Err(E_BOUNDS));
    assert_eq!(v.set_at(0, 9), Ok(()));
    assert_eq!(v.insert_at(4, 0), Err(E_BOUNDS));
    assert_eq!(v.insert_at(1, 7), Ok(()));
    assert_eq!(v.remove_at(4), Err(E_BOUNDS));
    assert_eq!(v.remove_at(0), Ok(9));
    v.append(4);
    assert_eq!(v.get_many(1, 10), Ok(&[2, 3, 4][..]));
    assert_eq!(v.get_many(1, 1), Ok(&[2][..]));
    assert_eq!(v.get_many(0, usize::MAX), Ok(&[7, 2, 3, 4][..]));
    let view = v.view();
    v.remove_at_end();
    assert_eq!(view.size(), 4);
    assert_eq!(v.size(), 3);
    let mut it = v.first();
    assert!(it.has_current());
    assert_eq!(it.current(), Ok(&7));
    assert_eq!(it.get_many(1), Ok(&[7][..]));
    assert!(it.move_next() && it.move_next());
    assert!(!it.move_next());
    assert!(!it.move_next());
    assert_eq!(it.current(), Err(E_BOUNDS));
    assert_eq!(it.get_many(1), Err(E_BOUNDS));
    v.replace_all(&[5]);
    assert_eq!(v.get_at(0), Ok(&5));
    v.clear();
    v.remove_at_end();
    assert_eq!(v.size(), 0);
}

#[test]
fn async_status_rules() {
    // async.c put_Completed / get_Result / Cancel / Close
    let mut op: AsyncOperation<bool> = AsyncOperation::new();
    assert_eq!(op.id(), (S_OK, 1));
    assert_eq!(op.status(), (S_OK, Status::Started));
    assert_eq!(op.error_code(), (S_OK, S_OK));
    assert_eq!(op.results(), Err(E_ILLEGAL_METHOD_CALL));
    assert_eq!(op.close(), E_ILLEGAL_STATE_CHANGE);
    assert_eq!(op.completed(), (S_OK, false));
    assert_eq!(op.put_completed(true), Ok(false));
    assert_eq!(op.completed(), (S_OK, true));
    assert_eq!(op.put_completed(true), Err(E_ILLEGAL_DELEGATE_ASSIGNMENT));
    assert!(op.complete(E_FAIL, false));
    assert_eq!(op.status(), (S_OK, Status::Error));
    assert_eq!(op.error_code(), (S_OK, E_FAIL));
    assert_eq!(op.results(), Ok((E_FAIL, false)));
    assert_eq!(op.completed(), (S_OK, false));
    assert_eq!(op.cancel(), S_OK);
    assert_eq!(op.status().1, Status::Error);
    assert_eq!(op.close(), S_OK);
    assert_eq!(op.close(), S_OK);
    assert_eq!(op.id(), (E_ILLEGAL_METHOD_CALL, 1));
    assert_eq!(op.status(), (E_ILLEGAL_METHOD_CALL, Status::Closed));
    assert_eq!(
        op.error_code(),
        (E_ILLEGAL_METHOD_CALL, E_ILLEGAL_METHOD_CALL)
    );
    assert_eq!(op.put_completed(true), Err(E_ILLEGAL_METHOD_CALL));
    assert_eq!(op.completed(), (E_ILLEGAL_METHOD_CALL, false));
    assert_eq!(op.cancel(), E_ILLEGAL_METHOD_CALL);
    assert_eq!(op.results(), Err(E_ILLEGAL_METHOD_CALL));
    assert!(!op.complete(S_OK, true));
    assert_eq!(op.status().1, Status::Closed);
    // handler set after completion is invoked immediately and cleared
    let mut late: AsyncOperation<u32> = AsyncOperation::default();
    assert!(!late.complete(S_OK, 2));
    assert_eq!(late.status(), (S_OK, Status::Completed));
    assert_eq!(late.results(), Ok((S_OK, 2)));
    assert_eq!(late.put_completed(true), Ok(true));
    assert_eq!(late.completed(), (S_OK, false));
    assert_eq!(late.put_completed(true), Err(E_ILLEGAL_DELEGATE_ASSIGNMENT));
    // a null handler counts as assigned
    let mut null: AsyncOperation<u32> = AsyncOperation::new();
    assert_eq!(null.put_completed(false), Ok(false));
    assert_eq!(null.put_completed(true), Err(E_ILLEGAL_DELEGATE_ASSIGNMENT));
    assert_eq!(null.cancel(), S_OK);
    assert_eq!(null.status().1, Status::Canceled);
    assert!(!null.complete(S_OK, 1));
    assert_eq!(null.status().1, Status::Completed);
}

#[test]
fn event_handler_tokens() {
    // event_handlers.c shared next_token; tests/input.c null handler -> E_INVALIDARG
    let mut tokens = TokenSource::new();
    let mut added: EventHandlers<&str> = EventHandlers::new();
    let mut removed: EventHandlers<&str> = EventHandlers::default();
    assert_eq!(added.append(&mut tokens, Some("a")), Ok(1));
    assert_eq!(removed.append(&mut tokens, Some("r")), Ok(2));
    assert_eq!(added.append(&mut tokens, Some("b")), Ok(3));
    assert_eq!(added.append(&mut tokens, None), Err(E_INVALIDARG));
    assert_eq!(added.snapshot(), vec!["a", "b"]);
    assert_eq!(added.remove(1), S_OK);
    assert_eq!(added.remove(0xdead_beef), S_OK);
    assert_eq!(added.snapshot(), vec!["b"]);
    assert_eq!(
        added.append(&mut TokenSource::default(), Some("default")),
        Ok(1)
    );
}
