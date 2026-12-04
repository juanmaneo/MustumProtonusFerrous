//! Window procedures from Wine's `dlls/ctl3d32/ctl3d32.c`.

/// `BtnWndProc3d`: returns 0 without handling the message.
pub fn btn_wnd_proc3d(_hwnd: usize, _msg: u32, _wparam: usize, _lparam: isize) -> isize {
    0
}

/// `EditWndProc3d`: returns 0 without handling the message.
pub fn edit_wnd_proc3d(_hwnd: usize, _msg: u32, _wparam: usize, _lparam: isize) -> isize {
    0
}

/// `ListWndProc3d`: returns 0 without handling the message.
pub fn list_wnd_proc3d(_hwnd: usize, _msg: u32, _wparam: usize, _lparam: isize) -> isize {
    0
}

/// `ComboWndProc3d`: returns 0 without handling the message.
pub fn combo_wnd_proc3d(_hwnd: usize, _msg: u32, _wparam: usize, _lparam: isize) -> isize {
    0
}

/// `StaticWndProc3d`: returns 0 without handling the message.
pub fn static_wnd_proc3d(_hwnd: usize, _msg: u32, _wparam: usize, _lparam: isize) -> isize {
    0
}

/// `Ctl3dDlgProc`: returns 0 without handling the message.
pub fn ctl3d_dlg_proc(_hwnd: usize, _msg: u32, _wparam: usize, _lparam: isize) -> isize {
    0
}
