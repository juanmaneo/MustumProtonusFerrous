//! Fixed-result exports from Wine's `dlls/ctl3d32/ctl3d32.c`.

/// `Ctl3dColorChange`: always returns TRUE.
pub fn ctl3d_color_change() -> bool {
    true
}

/// `Ctl3dCtlColor`: always returns a null brush.
pub fn ctl3d_ctl_color(_hdc: usize, _hwnd: usize) -> usize {
    0
}

/// `Ctl3dCtlColorEx`: always returns a null brush.
pub fn ctl3d_ctl_color_ex(_msg: u32, _wparam: usize, _lparam: isize) -> usize {
    0
}

/// `Ctl3dDlgFramePaint`: forwards its arguments to `DefWindowProcA` and
/// converts that function's pointer-sized result to the export's 32-bit `LONG`.
///
/// The callback supplies the platform-specific `DefWindowProcA` behavior while
/// keeping this model safe Rust and independent of Win32 bindings.
pub fn ctl3d_dlg_frame_paint(
    hwnd: usize,
    msg: u32,
    wparam: usize,
    lparam: isize,
    def_window_proc_a: impl FnOnce(usize, u32, usize, isize) -> isize,
) -> i32 {
    def_window_proc_a(hwnd, msg, wparam, lparam) as i32
}

/// `Ctl3dEnabled`: always returns FALSE.
pub fn ctl3d_enabled() -> bool {
    false
}

/// `Ctl3dRegister`: always returns TRUE and does not alter the auto-subclass flag.
pub fn ctl3d_register(_hinst: usize) -> bool {
    true
}

/// `Ctl3dSubclassCtl`: always returns FALSE.
pub fn ctl3d_subclass_ctl(_hwnd: usize) -> bool {
    false
}

/// `Ctl3dSubclassCtlEx`: always returns FALSE.
pub fn ctl3d_subclass_ctl_ex(_hwnd: usize, _ty: i32) -> bool {
    false
}

/// `Ctl3dSubclassDlg`: always returns FALSE.
pub fn ctl3d_subclass_dlg(_hwnd: usize, _types: u16) -> bool {
    false
}

/// `Ctl3dSubclassDlgEx`: always returns FALSE.
pub fn ctl3d_subclass_dlg_ex(_hwnd: usize, _types: u32) -> bool {
    false
}

/// `Ctl3dUnsubclassCtl`: always returns FALSE.
pub fn ctl3d_unsubclass_ctl(_hwnd: usize) -> bool {
    false
}

/// `Ctl3dWinIniChange`: does nothing.
pub fn ctl3d_win_ini_change() {}
