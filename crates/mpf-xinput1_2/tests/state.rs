use mpf_xinput1_2::{
    get_state, next_packet_number, publish_report, Gamepad, StateCache, XInputState,
    ERROR_BAD_ARGUMENTS, ERROR_DEVICE_NOT_CONNECTED, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_GUIDE,
};

fn pad(buttons: u16) -> Gamepad {
    Gamepad {
        buttons,
        left_trigger: 10,
        right_trigger: 20,
        thumb_lx: -1,
        thumb_ly: 2,
        thumb_rx: -3,
        thumb_ry: 4,
    }
}

#[test]
fn packet_number_advances_and_skips_zero_on_wrap() {
    assert_eq!(next_packet_number(0), 1, "first report should be packet 1");
    assert_eq!(next_packet_number(1), 2);
    assert_eq!(next_packet_number(u32::MAX - 1), u32::MAX);
    assert_eq!(
        next_packet_number(u32::MAX),
        1,
        "packet 0 means disconnected, so wrapping skips it"
    );
}

#[test]
fn set_some_stores_state_with_next_packet_number() {
    let mut cache = StateCache::default();
    assert_eq!(cache.get(0), XInputState::default());

    cache.set(0, Some(pad(XINPUT_GAMEPAD_A)));
    let first = cache.get(0);
    assert_eq!(first.packet_number, 1);
    assert_eq!(first.gamepad, pad(XINPUT_GAMEPAD_A));

    cache.set(0, Some(pad(0)));
    assert_eq!(cache.get(0).packet_number, 2);
    assert_eq!(cache.get(0).gamepad, pad(0));
    assert_eq!(
        cache.get(1),
        XInputState::default(),
        "other slots should be untouched"
    );
}

#[test]
fn set_none_marks_slot_disconnected() {
    let mut cache = StateCache::default();
    cache.set(2, Some(pad(XINPUT_GAMEPAD_A)));
    cache.set(2, None);
    assert_eq!(
        cache.get(2),
        XInputState::default(),
        "clearing a slot zeroes packet number and gamepad state"
    );
}

#[test]
fn out_of_range_index_is_ignored_when_setting_state() {
    let mut cache = StateCache::default();
    cache.set(4, Some(pad(XINPUT_GAMEPAD_A)));
    cache.set(u32::MAX, None);
    assert_eq!(cache.get(4), XInputState::default());
    assert_eq!(cache.get(u32::MAX), XInputState::default());
    for index in 0..4 {
        assert_eq!(cache.get(index), XInputState::default());
    }
}

#[test]
fn reports_are_published_only_while_enabled() {
    let mut cache = StateCache::default();
    publish_report(&mut cache, 1, false, pad(XINPUT_GAMEPAD_A));
    assert_eq!(
        cache.get(1),
        XInputState::default(),
        "a disabled controller should not publish reports"
    );

    publish_report(&mut cache, 1, true, pad(XINPUT_GAMEPAD_A));
    assert_eq!(cache.get(1).packet_number, 1);
    assert_eq!(cache.get(1).gamepad, pad(XINPUT_GAMEPAD_A));
}

#[test]
fn get_state_rejects_null_state_and_bad_index_without_refreshing() {
    let mut cache = StateCache::default();
    cache.set(0, Some(pad(0)));

    let mut refreshed = false;
    let result = get_state(&mut cache, 0, false, &mut |_| refreshed = true);
    assert_eq!(result, Err(ERROR_BAD_ARGUMENTS), "null output pointer");
    assert!(!refreshed);

    let result = get_state(&mut cache, 4, true, &mut |_| refreshed = true);
    assert_eq!(
        result,
        Err(ERROR_BAD_ARGUMENTS),
        "index 4 should fail even when a cached controller exists"
    );
    assert!(!refreshed, "argument errors should not refresh");
}

#[test]
fn get_state_returns_cached_state_without_refreshing() {
    let mut cache = StateCache::default();
    cache.set(3, Some(pad(XINPUT_GAMEPAD_A)));

    let mut refreshed = false;
    let state = get_state(&mut cache, 3, true, &mut |_| refreshed = true)
        .expect("cached controller should be returned");
    assert!(!refreshed, "a connected cache entry needs no refresh");
    assert_eq!(state.packet_number, 1);
    assert_eq!(state.gamepad, pad(XINPUT_GAMEPAD_A));
}

#[test]
fn get_state_masks_guide_on_the_returned_copy_only() {
    let mut cache = StateCache::default();
    cache.set(0, Some(pad(XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_GUIDE)));

    let state = get_state(&mut cache, 0, true, &mut |_| {}).expect("connected controller");
    assert_eq!(
        state.gamepad.buttons, XINPUT_GAMEPAD_A,
        "XInputGetState clears the guide button from its output"
    );
    assert_eq!(
        cache.get(0).gamepad.buttons,
        XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_GUIDE,
        "the cached state keeps the guide button"
    );
}

#[test]
fn get_state_refreshes_disconnected_slot_once() {
    let mut cache = StateCache::default();
    let mut refreshes = 0;
    let state = get_state(&mut cache, 1, true, &mut |c| {
        refreshes += 1;
        c.set(1, Some(pad(XINPUT_GAMEPAD_A)));
    })
    .expect("refresh connects the controller");
    assert_eq!(refreshes, 1);
    assert_eq!(state.packet_number, 1);
}

#[test]
fn get_state_reports_disconnected_when_refresh_finds_nothing() {
    let mut cache = StateCache::default();
    let mut refreshes = 0;
    let result = get_state(&mut cache, 2, true, &mut |_| refreshes += 1);
    assert_eq!(result, Err(ERROR_DEVICE_NOT_CONNECTED));
    assert_eq!(refreshes, 1);
}
