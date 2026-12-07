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

#[test]
fn export_table_matches_the_32_bit_spec() {
    let ordinals: Vec<u16> = EXPORTS.iter().map(|entry| entry.ordinal).collect();
    assert_eq!(ordinals, (1..=13).chain(16..=27).collect::<Vec<_>>());
    assert!(EXPORTS
        .windows(2)
        .all(|pair| pair[0].ordinal < pair[1].ordinal));

    let names: Vec<&str> = EXPORTS.iter().map(|entry| entry.name).collect();
    assert_eq!(
        names,
        [
            "Ctl3dGetVer",
            "Ctl3dSubclassDlg",
            "Ctl3dSubclassCtl",
            "Ctl3dCtlColor",
            "Ctl3dEnabled",
            "Ctl3dColorChange",
            "BtnWndProc3d",
            "EditWndProc3d",
            "ListWndProc3d",
            "ComboWndProc3d",
            "StaticWndProc3d",
            "Ctl3dRegister",
            "Ctl3dUnregister",
            "Ctl3dAutoSubclass",
            "Ctl3dDlgProc",
            "Ctl3dCtlColorEx",
            "Ctl3dSetStyle",
            "Ctl3dDlgFramePaint",
            "Ctl3dSubclassDlgEx",
            "Ctl3dWinIniChange",
            "Ctl3dIsAutoSubclass",
            "Ctl3dUnAutoSubclass",
            "Ctl3dSubclassCtlEx",
            "Ctl3dUnsubclassCtl",
            "Ctl3dAutoSubclassEx",
        ]
    );

    let argument_counts: Vec<u8> = EXPORTS.iter().map(|entry| entry.argument_count).collect();
    assert_eq!(
        argument_counts,
        [0, 2, 1, 2, 0, 0, 4, 4, 4, 4, 4, 1, 1, 1, 4, 3, 0, 4, 2, 0, 0, 0, 2, 1, 2]
    );
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|entry| entry.kind == ExportKind::Stdcall)
            .count(),
        24
    );
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|entry| entry.kind == ExportKind::Stub)
            .count(),
        1
    );
    assert_eq!(
        export("Ctl3dGetVer").map(|entry| entry.kind),
        Some(ExportKind::Stdcall)
    );
    assert_eq!(
        export("Ctl3dSetStyle").map(|entry| entry.kind),
        Some(ExportKind::Stub)
    );
    assert_eq!(export("ctl3dgetver"), None);
    assert_eq!(export("Ctl3dGetVer16"), None);
}

#[test]
fn set_style_describes_the_generated_wine_stub_exception() {
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
    assert_eq!(EXCEPTION_NONCONTINUABLE, 0x01);
    assert_eq!(
        ctl3d_set_style(),
        StubException {
            code: EXCEPTION_WINE_STUB,
            flags: EXCEPTION_NONCONTINUABLE,
            number_parameters: 2,
            module: "ctl3d32.dll",
            function: "Ctl3dSetStyle",
        }
    );
}
