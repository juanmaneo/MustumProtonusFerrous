//! Window-class and capture-window creation logic from avicap32_main.c.

/// Opaque host window handle; zero represents creation failure.
pub type Hwnd = usize;

pub const CLASS_NAME: &str = "wine_avicap_class";
pub const WM_CAP_START: u32 = 0x400;
pub const WM_CAP_END: u32 = WM_CAP_START + 100 + 81;
pub const IDC_ARROW: u16 = 32512;
pub const COLOR_BTNFACE: u32 = 15;
pub const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;
pub const ERROR_CLASS_DOES_NOT_EXIST: u32 = 1411;

/// Class registration settings. All other WNDCLASSEX fields are zero except its
/// size, instance, and wndproc, which is `avicap_wndproc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowClass {
    pub name: &'static str,
    pub cursor: u16,
    pub background_brush: u32,
}

pub const AVICAP_WINDOW_CLASS: WindowClass = WindowClass {
    name: CLASS_NAME,
    cursor: IDC_ARROW,
    background_brush: COLOR_BTNFACE + 1,
};

/// Whether Wine emits a FIXME before forwarding the message to DefWindowProcW.
/// Messages outside this range are forwarded too, without the FIXME.
pub fn is_unhandled_capture_message(message: u32) -> bool {
    (WM_CAP_START..=WM_CAP_END).contains(&message)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WndProcOutcome {
    pub result: isize,
    pub unhandled_capture: bool,
}

/// Wine's `avicap32_wndproc`: every message is forwarded to `DefWindowProcW`, and
/// messages in the capture range are reported as unhandled.
pub fn avicap_wndproc(
    host: &impl WindowHost,
    hwnd: Hwnd,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> WndProcOutcome {
    WndProcOutcome {
        result: host.def_window_proc(hwnd, message, wparam, lparam),
        unhandled_capture: is_unhandled_capture_message(message),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassError {
    RegisterFailed(u32),
    UnregisterFailed(u32),
}

pub fn check_class_registration(result: Result<(), u32>) -> Result<(), ClassError> {
    match result {
        Ok(()) | Err(ERROR_CLASS_ALREADY_EXISTS) => Ok(()),
        Err(code) => Err(ClassError::RegisterFailed(code)),
    }
}

pub fn check_class_unregistration(result: Result<(), u32>) -> Result<(), ClassError> {
    match result {
        Ok(()) | Err(ERROR_CLASS_DOES_NOT_EXIST) => Ok(()),
        Err(code) => Err(ClassError::UnregisterFailed(code)),
    }
}

/// Host boundary for user32 operations. Class errors carry GetLastError codes.
///
/// Registration loads the shared arrow cursor, uses zero class style and the
/// `avicap_wndproc` described by `WindowClass`. `def_window_proc` is the host's
/// `DefWindowProcW`, which `avicap_wndproc` calls for every message. Creation uses a NULL
/// menu and creation parameter. The host must terminate owned UTF-16 names when
/// bridging them to a C API; `None` means a NULL pointer, not an empty string.
pub trait WindowHost {
    fn register_class(&self, class: &WindowClass, instance: usize) -> Result<(), u32>;
    fn unregister_class(&self, class_name: &str, instance: usize) -> Result<(), u32>;
    fn create_window(&self, request: &CaptureWindowRequest) -> Hwnd;
    fn def_window_proc(&self, hwnd: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureWindowArgs {
    pub style: u32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub parent: Hwnd,
    /// Accepted but unused: Wine passes NULL for hMenu instead of this ID.
    pub id: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureWindowRequest {
    pub class_name: &'static str,
    /// UTF-16 content without a terminator, or NULL.
    pub window_name: Option<Vec<u16>>,
    pub style: u32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub parent: Hwnd,
    pub instance: usize,
}

/// `capCreateCaptureWindowW`, with the DLL instance supplied explicitly.
/// A zero return from the host is preserved; geometry and style are not validated.
pub fn cap_create_capture_window_w(
    host: &impl WindowHost,
    instance: usize,
    window_name: Option<&[u16]>,
    args: CaptureWindowArgs,
) -> Hwnd {
    let window_name =
        window_name.map(|name| name.iter().copied().take_while(|&unit| unit != 0).collect());
    host.create_window(&CaptureWindowRequest {
        class_name: CLASS_NAME,
        window_name,
        style: args.style,
        x: args.x,
        y: args.y,
        width: args.width,
        height: args.height,
        parent: args.parent,
        instance,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowError {
    /// Model limitation: non-ASCII RtlCreateUnicodeStringFromAsciiz is unsupported.
    NonAsciiName,
}

fn ansi_to_wide(name: &[u8]) -> Result<Vec<u16>, WindowError> {
    name.iter()
        .copied()
        .take_while(|&byte| byte != 0)
        .map(|byte| {
            if byte.is_ascii() {
                Ok(u16::from(byte))
            } else {
                Err(WindowError::NonAsciiName)
            }
        })
        .collect()
}

/// ASCII subset of `capCreateCaptureWindowA`'s Rtl conversion and W delegation.
pub fn cap_create_capture_window_a(
    host: &impl WindowHost,
    instance: usize,
    window_name: Option<&[u8]>,
    args: CaptureWindowArgs,
) -> Result<Hwnd, WindowError> {
    let name = window_name.map(ansi_to_wide).transpose()?;
    Ok(cap_create_capture_window_w(
        host,
        instance,
        name.as_deref(),
        args,
    ))
}
