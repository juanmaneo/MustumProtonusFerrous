use mpf_user32::{
    create_window_ex_w, destroy_window, get_desktop_window, is_window, register_class_w,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[test]
fn is_window_reports_live_and_invalid_handles() {
    assert!(is_window(get_desktop_window()));
    assert!(!is_window(0));
    assert!(!is_window(u64::MAX));

    let class = wide("IsWindowTestClass");
    assert_ne!(register_class_w(&class), 0);
    let hwnd = create_window_ex_w("IsWindowTestClass", &wide("title"), 0, 1, 2, 30, 40);
    assert_ne!(hwnd, 0);
    assert!(is_window(hwnd));

    assert!(destroy_window(hwnd));
    assert!(!is_window(hwnd));
}
