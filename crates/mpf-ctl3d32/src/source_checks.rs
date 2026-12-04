//! Conformance checks derived directly from Wine 11.22's ctl3d32 C bodies.
//!
//! These checks complement `oracle_checks`: they exercise source behavior that
//! is not represented in the checked-in oracle vectors.

use super::*;

#[test]
fn fixed_exports_match_the_c_return_values() {
    assert!(ctl3d_color_change());
    assert_eq!(ctl3d_ctl_color(usize::MAX, 0), 0);
    assert_eq!(ctl3d_ctl_color_ex(u32::MAX, usize::MAX, isize::MIN), 0);
    assert!(!ctl3d_enabled());
    assert!(ctl3d_register(usize::MAX));
    assert!(!ctl3d_subclass_ctl(usize::MAX));
    assert!(!ctl3d_subclass_ctl_ex(usize::MAX, i32::MIN));
    assert!(!ctl3d_subclass_dlg(usize::MAX, u16::MAX));
    assert!(!ctl3d_subclass_dlg_ex(usize::MAX, u32::MAX));
    assert!(!ctl3d_unsubclass_ctl(usize::MAX));
    ctl3d_win_ini_change();
}

#[test]
fn dialog_frame_paint_forwards_all_arguments_and_returns_default_proc_result() {
    let args = (0x1234, 0x0014, 0x5678, -0x1234);
    let mut calls = 0;

    let result = ctl3d_dlg_frame_paint(
        args.0,
        args.1,
        args.2,
        args.3,
        |hwnd, msg, wparam, lparam| {
            calls += 1;
            assert_eq!((hwnd, msg, wparam, lparam), args);
            isize::MAX
        },
    );

    assert_eq!(calls, 1);
    assert_eq!(result, isize::MAX as i32);
}

#[test]
fn window_procedures_always_return_zero() {
    let args = (usize::MAX, u32::MAX, usize::MAX, isize::MIN);

    assert_eq!(btn_wnd_proc3d(args.0, args.1, args.2, args.3), 0);
    assert_eq!(edit_wnd_proc3d(args.0, args.1, args.2, args.3), 0);
    assert_eq!(list_wnd_proc3d(args.0, args.1, args.2, args.3), 0);
    assert_eq!(combo_wnd_proc3d(args.0, args.1, args.2, args.3), 0);
    assert_eq!(static_wnd_proc3d(args.0, args.1, args.2, args.3), 0);
    assert_eq!(ctl3d_dlg_proc(args.0, args.1, args.2, args.3), 0);
}
