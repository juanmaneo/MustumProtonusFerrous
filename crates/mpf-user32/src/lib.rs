//! user32 subset, mirroring `dlls/user32/` in reference Wine — headless:
//! windows are in-memory records (no X11/Wayland driver yet; that lands
//! with the graphics phase's native dxvk companion).

#![forbid(unsafe_code)]

mod class;
mod coordinates;
mod rect;

pub use class::{
    get_class_atom, get_class_info, register_class, unregister_class, ClassError, ClassId,
    ClassInfo,
};
pub use coordinates::{map_window_points, CoordinateError};
pub use rect::{
    equal_rect, inflate_rect, intersect_rect, is_rect_empty, offset_rect, pt_in_rect, set_rect,
    subtract_rect, union_rect, Point, Rect,
};

use mpf_ntdll::object::ObjectManager;
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

/// Window handle (a value from the object table; 0 = NULL).
pub type Hwnd = u64;

pub const IDOK: i32 = 1;
pub const MB_OK: u32 = 0;
pub const MB_ICONERROR: u32 = 0x10;
pub const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;

/// SM_* indices we answer (see winnt/user32 GetSystemMetrics).
pub const SM_CXSCREEN: i32 = 0;
pub const SM_CYSCREEN: i32 = 1;
pub const SM_CMOUSEBUTTONS: i32 = 43;

/// A window class atom (like ATOM, 0xC000+ on Windows).
pub type Atom = u16;

#[derive(Debug, Clone)]
struct Window {
    class: String,
    class_atom: Option<Atom>,
    title: Vec<u16>,
    style: u32,
    rect: Rect,
}

struct User32State {
    om: ObjectManager,
    atoms: HashMap<String, Atom>,
    classes: BTreeMap<Atom, ClassInfo>,
    windows: HashMap<Hwnd, Window>,
    desktop: Hwnd,
}

static STATE: Mutex<Option<User32State>> = Mutex::new(None);

fn with_state<R>(f: impl FnOnce(&mut User32State) -> R) -> R {
    let mut guard = STATE.lock().unwrap();
    let state = guard.get_or_insert_with(|| {
        let mut om = ObjectManager::new();
        let desktop = om.allocate_handle(2);
        User32State {
            om,
            atoms: HashMap::new(),
            classes: BTreeMap::new(),
            windows: HashMap::from([(
                desktop,
                Window {
                    class: "#Desktop".into(),
                    class_atom: None,
                    title: Vec::new(),
                    style: 0,
                    rect: Rect {
                        left: 0,
                        top: 0,
                        right: 1920,
                        bottom: 1080,
                    },
                },
            )]),
            desktop,
        }
    });
    f(state)
}

fn wide_to_units(s: &[u16]) -> Vec<u16> {
    let end = s.iter().position(|&unit| unit == 0).unwrap_or(s.len());
    s[..end].to_vec()
}

fn wide_to_string(s: &[u16]) -> String {
    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    s[..end]
        .iter()
        .filter_map(|&c| char::from_u32(u32::from(c)))
        .collect()
}

/// `RegisterClassW`: registers a UTF-16 name, returning 0 on failure.
///
/// Uses [`register_class`] and its headless limitations. An optional first NUL
/// terminates the input. Invalid UTF-16, invalid/overlong names, duplicate
/// registration, and atom exhaustion return 0 without changing state. This
/// compatibility entry point does not maintain a Win32 last-error slot; use
/// [`register_class`] when a typed failure is needed.
#[must_use]
pub fn register_class_w(name: &[u16]) -> Atom {
    let end = name
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(name.len());
    let Ok(decoded_name) = String::from_utf16(&name[..end]) else {
        return 0;
    };
    // The legacy ABI represents all registration failures with zero.
    register_class(&decoded_name).unwrap_or(0)
}

/// `CreateWindowExW`: creates a headless window by registered name.
///
/// Delegates to [`create_window`], returning 0 on lookup failure without a
/// last-error slot. A `#decimal` name must identify a registered integer class;
/// arbitrary `#...` names no longer bypass registration.
pub fn create_window_ex_w(
    class: &str,
    title: &[u16],
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Hwnd {
    // The legacy ABI represents class lookup failures with a NULL HWND.
    create_window(class, title, style, x, y, w, h).unwrap_or(0)
}

/// Creates an in-memory window using a registered class name or atom.
///
/// This is the primary creation API; [`create_window_ex_w`] is its name-only,
/// sentinel-returning compatibility wrapper. Class identity is retained until
/// [`destroy_window`], preventing unregister while any window is alive. Class
/// lookup and insertion are atomic with respect to unregister. The returned
/// handle does not imply a native GUI window, callbacks, or message dispatch.
/// Title decoding and top-level geometry retain the existing headless model.
///
/// # Errors
/// Returns [`ClassError::DoesNotExist`] for an invalid or unregistered class
/// name or atom, without allocating a handle or changing any windows/classes.
#[must_use = "window creation can fail"]
pub fn create_window<'a>(
    class: impl Into<ClassId<'a>>,
    title: &[u16],
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Result<Hwnd, ClassError> {
    let identity = class.into();
    let decoded_title = wide_to_units(title);
    with_state(|state| {
        let info = class::resolve_class(state, identity)?;
        let class_name = info.name.clone();
        let class_atom = info.atom;
        let hwnd = state.om.allocate_handle(3);
        state.windows.insert(
            hwnd,
            Window {
                class: class_name,
                class_atom: Some(class_atom),
                title: decoded_title,
                style,
                rect: Rect {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
            },
        );
        Ok(hwnd)
    })
}

/// GetDesktopWindow.
pub fn get_desktop_window() -> Hwnd {
    with_state(|st| st.desktop)
}

/// DefWindowProcW: headless default proc returns 0.
pub fn def_window_proc_w(_hwnd: Hwnd, _msg: u32, _wparam: usize, _lparam: isize) -> isize {
    0
}

/// MessageBoxW: headless — logs and returns IDOK.
pub fn message_box_w(owner: Hwnd, text: &[u16], caption: &[u16], msg_type: u32) -> i32 {
    let text = wide_to_string(text);
    let caption = wide_to_string(caption);
    eprintln!("[mpf-user32] MessageBox (owner={owner:#x}, type={msg_type:#x}) {caption}: {text}");
    IDOK
}

/// GetSystemMetrics for the indices we know; 0 otherwise.
pub fn get_system_metrics(index: i32) -> i32 {
    match index {
        SM_CXSCREEN => 1920,
        SM_CYSCREEN => 1080,
        SM_CMOUSEBUTTONS => 2,
        _ => 0,
    }
}

/// `GetWindowRect`: returns a window's bounds in screen coordinates.
///
/// This headless model returns the stored geometry directly: the desktop has
/// fixed bounds of 1920×1080, and live windows use their creation coordinates
/// and dimensions. Non-client frames, monitor configuration, parent hierarchies,
/// and DPI scaling are not modeled. Returns `None` for NULL, invalid, or
/// destroyed handles; unlike Win32, this Rust API does not set last error.
#[must_use]
pub fn get_window_rect(hwnd: Hwnd) -> Option<Rect> {
    with_state(|st| st.windows.get(&hwnd).map(|window| window.rect))
}

/// GetClientRect.
pub fn get_client_rect(hwnd: Hwnd) -> Option<Rect> {
    with_state(|st| {
        st.windows.get(&hwnd).map(|w| Rect {
            left: 0,
            top: 0,
            right: w.rect.right - w.rect.left,
            bottom: w.rect.bottom - w.rect.top,
        })
    })
}

/// IsWindow: returns whether `hwnd` refers to a live window.
pub fn is_window(hwnd: Hwnd) -> bool {
    with_state(|st| st.windows.contains_key(&hwnd))
}

/// Queries a window's class, title and style.
pub fn window_info(hwnd: Hwnd) -> Option<(String, String, u32)> {
    with_state(|st| {
        st.windows
            .get(&hwnd)
            .map(|w| (w.class.clone(), wide_to_string(&w.title), w.style))
    })
}

/// `GetWindowTextW`: copies a window title into a UTF-16 buffer.
///
/// The slice length supplies `nMaxCount`: a nonempty buffer is always
/// NUL-terminated, and at most `buffer.len() - 1` UTF-16 code units are copied.
/// An empty slice returns zero without being changed. Invalid or destroyed
/// handles also return zero; with a nonempty buffer its first unit is cleared.
/// The desktop window has empty text. This Rust API returns the copied length as
/// `usize` and does not provide Win32's last-error slot.
#[must_use]
pub fn get_window_text_w(hwnd: Hwnd, buffer: &mut [u16]) -> usize {
    if buffer.is_empty() {
        return 0;
    }

    buffer[0] = 0;
    with_state(|state| {
        let Some(window) = state.windows.get(&hwnd) else {
            return 0;
        };
        let copied_units = window.title.len().min(buffer.len() - 1);
        buffer[..copied_units].copy_from_slice(&window.title[..copied_units]);
        buffer[copied_units] = 0;
        copied_units
    })
}

/// `SetWindowTextW`: replaces a live window's UTF-16 title.
///
/// Input ends at its first NUL, if any. Returns `false` for invalid or destroyed
/// handles and leaves all window state unchanged. Wine 11.22 accepts a desktop
/// window setter but keeps the desktop title empty, which this model mirrors.
/// The headless model stores the title directly rather than dispatching
/// `WM_SETTEXT` to a window procedure, and it does not provide Win32's
/// last-error slot.
#[must_use]
pub fn set_window_text_w(hwnd: Hwnd, text: &[u16]) -> bool {
    let replacement = wide_to_units(text);
    with_state(|state| {
        if hwnd == state.desktop {
            return state.windows.contains_key(&hwnd);
        }
        let Some(window) = state.windows.get_mut(&hwnd) else {
            return false;
        };
        window.title = replacement;
        true
    })
}

/// DestroyWindow.
pub fn destroy_window(hwnd: Hwnd) -> bool {
    with_state(|st| {
        if hwnd == st.desktop {
            return false;
        }
        match st.windows.remove(&hwnd) {
            Some(_) => {
                st.om.close_handle(hwnd);
                true
            }
            None => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    #[test]
    fn class_atoms_are_unique_and_duplicates_fail() {
        let a1 = register_class_w(&w("MyClass"));
        let a2 = register_class_w(&w("MyClass"));
        let b = register_class_w(&w("Other"));
        assert_eq!(a2, 0, "duplicate registration should fail with 0");
        assert_ne!(a1, b);
        assert!(a1 >= 0xC000);
        assert_eq!(register_class_w(&w("")), 0);
    }

    #[test]
    fn window_lifecycle() {
        assert_ne!(register_class_w(&w("TestClass")), 0);
        let hwnd = create_window_ex_w(
            "TestClass",
            &w("hello"),
            WS_OVERLAPPEDWINDOW,
            10,
            20,
            300,
            200,
        );
        assert_ne!(hwnd, 0);
        let rect = get_client_rect(hwnd).unwrap();
        assert_eq!(
            rect,
            Rect {
                left: 0,
                top: 0,
                right: 300,
                bottom: 200
            }
        );
        assert!(destroy_window(hwnd));
        assert_eq!(get_client_rect(hwnd), None);
        assert!(!destroy_window(hwnd));
    }

    #[test]
    fn client_rect_uses_client_coordinates_for_positioned_window() {
        assert_ne!(register_class_w(&w("ClientRectClass")), 0);
        let hwnd = create_window_ex_w("ClientRectClass", &w(""), 0, -12, 37, 45, 29);

        assert_eq!(
            get_client_rect(hwnd),
            Some(Rect {
                left: 0,
                top: 0,
                right: 45,
                bottom: 29,
            })
        );
        assert!(destroy_window(hwnd));
    }

    #[test]
    fn window_info_reports_class_title_style() {
        assert_ne!(register_class_w(&w("InfoClass")), 0);
        let hwnd = create_window_ex_w("InfoClass", &w("title"), WS_OVERLAPPEDWINDOW, 0, 0, 1, 1);
        let (class, title, style) = window_info(hwnd).unwrap();
        assert_eq!(class, "InfoClass");
        assert_eq!(title, "title");
        assert_eq!(style, WS_OVERLAPPEDWINDOW);
        assert_eq!(window_info(9999), None);
        assert!(destroy_window(hwnd));
    }

    #[test]
    fn window_creation_failures() {
        assert_eq!(create_window_ex_w("", &w("x"), 0, 0, 0, 1, 1), 0);
        assert_eq!(create_window_ex_w("NoSuchClass", &w("x"), 0, 0, 0, 1, 1), 0);
    }

    #[test]
    fn desktop_window_and_metrics_and_proc() {
        let desktop = get_desktop_window();
        assert_ne!(desktop, 0);
        assert!(!destroy_window(desktop));
        assert_eq!(get_system_metrics(SM_CXSCREEN), 1920);
        assert_eq!(get_system_metrics(SM_CYSCREEN), 1080);
        assert_eq!(get_system_metrics(SM_CMOUSEBUTTONS), 2);
        assert_eq!(get_system_metrics(9999), 0);
        assert_eq!(def_window_proc_w(desktop, 0x10, 0, 0), 0);
        assert_eq!(message_box_w(desktop, &w("hi"), &w("cap"), MB_OK), IDOK);
        assert_eq!(message_box_w(0, &w("x"), &w("y"), MB_ICONERROR), IDOK);
    }
}
