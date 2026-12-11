use mpf_user32::{
    create_window_ex_w, destroy_window, get_desktop_window, get_window_text_w, register_class_w,
    set_window_text_w,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[test]
fn window_text_round_trips_utf16_for_live_windows() {
    let class_name = wide("GetSetWindowTextRoundTripClass");
    assert_ne!(register_class_w(&class_name), 0);
    let hwnd = create_window_ex_w(
        "GetSetWindowTextRoundTripClass",
        &wide("A🦀B"),
        0,
        0,
        0,
        20,
        20,
    );
    assert_ne!(hwnd, 0);

    let initial_text = wide("A🦀B");
    let mut buffer = vec![0x7777; 16];
    assert_eq!(get_window_text_w(hwnd, &mut buffer), initial_text.len() - 1);
    assert_eq!(&buffer[..initial_text.len()], &initial_text);

    let new_text = wide("updated 🌱");
    assert!(set_window_text_w(hwnd, &new_text));
    buffer.fill(0x7777);
    assert_eq!(get_window_text_w(hwnd, &mut buffer), new_text.len() - 1);
    assert_eq!(&buffer[..new_text.len()], &new_text);

    let text_with_embedded_nul = [u16::from(b'a'), 0, u16::from(b'b'), 0];
    assert!(set_window_text_w(hwnd, &text_with_embedded_nul));
    buffer.fill(0x7777);
    assert_eq!(get_window_text_w(hwnd, &mut buffer), 1);
    assert_eq!(&buffer[..2], &text_with_embedded_nul[..2]);

    assert!(destroy_window(hwnd));
}

#[test]
fn get_window_text_w_obeys_capacity_and_nul_semantics() {
    let class_name = wide("GetWindowTextCapacityClass");
    assert_ne!(register_class_w(&class_name), 0);
    let hwnd = create_window_ex_w(
        "GetWindowTextCapacityClass",
        &wide("A🦀BC"),
        0,
        0,
        0,
        20,
        20,
    );
    assert_ne!(hwnd, 0);

    let mut empty_slice_guard = [0x7777];
    assert_eq!(get_window_text_w(hwnd, &mut empty_slice_guard[..0]), 0);
    assert_eq!(empty_slice_guard, [0x7777]);

    let mut one_unit = [0x7777];
    assert_eq!(get_window_text_w(hwnd, &mut one_unit), 0);
    assert_eq!(one_unit, [0]);

    let title = wide("A🦀BC");
    let mut short_buffer = [0x7777; 3];
    assert_eq!(get_window_text_w(hwnd, &mut short_buffer), 2);
    assert_eq!(short_buffer, [title[0], title[1], 0]);

    assert!(destroy_window(hwnd));
}

#[test]
fn invalid_and_destroyed_handles_return_failure_and_clear_output() {
    let class_name = wide("GetSetWindowTextDestroyedClass");
    assert_ne!(register_class_w(&class_name), 0);
    let hwnd = create_window_ex_w(
        "GetSetWindowTextDestroyedClass",
        &wide("before"),
        0,
        0,
        0,
        20,
        20,
    );
    assert_ne!(hwnd, 0);

    let mut buffer = [0x7777; 8];
    assert_eq!(get_window_text_w(0, &mut buffer), 0);
    assert_eq!(buffer[0], 0);
    assert!(!set_window_text_w(0, &wide("invalid")));

    buffer.fill(0x7777);
    assert_eq!(get_window_text_w(u64::MAX, &mut buffer), 0);
    assert_eq!(buffer[0], 0);
    assert!(!set_window_text_w(u64::MAX, &wide("invalid")));

    buffer.fill(0x7777);
    assert_eq!(get_window_text_w(hwnd, &mut buffer), 6);
    assert_eq!(&buffer[..7], &wide("before"));

    assert!(destroy_window(hwnd));
    buffer.fill(0x7777);
    assert_eq!(get_window_text_w(hwnd, &mut buffer), 0);
    assert_eq!(buffer[0], 0);
    assert!(!set_window_text_w(hwnd, &wide("after")));
}

#[test]
fn desktop_get_is_empty_and_set_succeeds_without_changing_its_text() {
    let desktop = get_desktop_window();
    let mut buffer = [0x7777; 8];

    assert_eq!(get_window_text_w(desktop, &mut buffer), 0);
    assert_eq!(buffer[0], 0);
    assert!(set_window_text_w(desktop, &wide("desktop title")));

    buffer.fill(0x7777);
    assert_eq!(get_window_text_w(desktop, &mut buffer), 0);
    assert_eq!(buffer[0], 0);
}
