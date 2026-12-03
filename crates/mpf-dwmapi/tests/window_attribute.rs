use mpf_dwmapi::{
    get_window_attribute, Rect, WindowInfo, DWMWA_EXTENDED_FRAME_BOUNDS, E_HANDLE, E_INVALIDARG,
    E_NOTIMPL, E_NOT_SUFFICIENT_BUFFER, S_OK,
};
use std::mem::size_of;

const RECT_SIZE: u32 = size_of::<Rect>() as u32;

fn window(is_child: bool) -> Option<WindowInfo> {
    Some(WindowInfo {
        is_child,
        rect: Rect {
            left: 11,
            top: 22,
            right: 333,
            bottom: 444,
        },
    })
}

#[test]
fn extended_frame_bounds_returns_physical_window_rect() {
    let mut output = Rect::default();

    let result = get_window_attribute(
        true,
        window(false),
        DWMWA_EXTENDED_FRAME_BOUNDS,
        Some(&mut output),
        RECT_SIZE,
    );

    assert_eq!(result, S_OK);
    assert_eq!(
        output,
        Rect {
            left: 11,
            top: 22,
            right: 333,
            bottom: 444,
        }
    );
}

#[test]
fn extended_frame_bounds_matches_wine_validation_order() {
    let sentinel = Rect {
        left: -1,
        top: -2,
        right: -3,
        bottom: -4,
    };

    // Wine returns E_HANDLE before examining the attribute or output when DWM is off.
    let mut output = sentinel;
    assert_eq!(
        get_window_attribute(
            false,
            None,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            Some(&mut output),
            0,
        ),
        E_HANDLE
    );
    assert_eq!(output, sentinel);

    // IsWindow is checked before the attribute-specific pointer and size checks.
    assert_eq!(
        get_window_attribute(true, None, DWMWA_EXTENDED_FRAME_BOUNDS, None, 0),
        E_HANDLE
    );

    // In the supported attribute case, null output precedes the size check.
    assert_eq!(
        get_window_attribute(true, window(false), DWMWA_EXTENDED_FRAME_BOUNDS, None, 0,),
        E_INVALIDARG
    );

    // Size is checked before child-window style, matching dwmapi_main.c.
    let mut output = sentinel;
    assert_eq!(
        get_window_attribute(
            true,
            window(true),
            DWMWA_EXTENDED_FRAME_BOUNDS,
            Some(&mut output),
            RECT_SIZE - 1,
        ),
        E_NOT_SUFFICIENT_BUFFER
    );
    assert_eq!(output, sentinel);

    assert_eq!(
        get_window_attribute(
            true,
            window(true),
            DWMWA_EXTENDED_FRAME_BOUNDS,
            Some(&mut output),
            RECT_SIZE,
        ),
        E_HANDLE
    );
    assert_eq!(output, sentinel);
}

#[test]
fn unsupported_attribute_returns_not_implemented_without_writing_output() {
    let sentinel = Rect {
        left: 1,
        top: 2,
        right: 3,
        bottom: 4,
    };
    let mut output = sentinel;

    assert_eq!(
        get_window_attribute(true, window(false), 0, Some(&mut output), RECT_SIZE),
        E_NOTIMPL
    );
    assert_eq!(output, sentinel);
}
