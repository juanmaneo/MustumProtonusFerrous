use mpf_user32::{
    create_window_ex_w, destroy_window, get_desktop_window, get_window_rect, register_class_w, Rect,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
    Rect {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn get_window_rect_returns_headless_desktop_bounds() {
    assert_eq!(
        get_window_rect(get_desktop_window()),
        Some(rect(0, 0, 1920, 1080))
    );
}

#[test]
fn get_window_rect_returns_live_window_screen_bounds() {
    let class = wide("GetWindowRectLiveWindowTestClass");
    assert_ne!(register_class_w(&class), 0);

    let hwnd = create_window_ex_w(
        "GetWindowRectLiveWindowTestClass",
        &wide("geometry"),
        0,
        -17,
        29,
        300,
        140,
    );
    assert_ne!(hwnd, 0);
    assert_eq!(get_window_rect(hwnd), Some(rect(-17, 29, 283, 169)));

    assert!(destroy_window(hwnd));
    assert_eq!(get_window_rect(hwnd), None);
}

#[test]
fn get_window_rect_returns_none_for_invalid_handles() {
    assert_eq!(get_window_rect(0), None);
    assert_eq!(get_window_rect(u64::MAX), None);
}
