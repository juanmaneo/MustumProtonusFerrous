use mpf_winex11_drv::{
    desktop_mwm_hints, window_mwm_hints, MwmHints, WindowMwmState, MWM_DECOR_BORDER,
    MWM_DECOR_MAXIMIZE, MWM_DECOR_MENU, MWM_DECOR_MINIMIZE, MWM_DECOR_TITLE, MWM_FUNC_CLOSE,
    MWM_FUNC_MAXIMIZE, MWM_FUNC_MINIMIZE, MWM_FUNC_MOVE, MWM_FUNC_RESIZE, MWM_HINTS_DECORATIONS,
    MWM_HINTS_FUNCTIONS, WS_BORDER, WS_CAPTION, WS_DISABLED, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
    WS_MAXIMIZE, WS_MAXIMIZEBOX, WS_MINIMIZE, WS_MINIMIZEBOX, WS_SYSMENU,
};

const ALL_BOXES: u32 = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;

fn window(style: u32) -> WindowMwmState {
    WindowMwmState {
        style,
        ex_style: 0,
        visible_equals_window: false,
        resizable: false,
        fullscreen: false,
    }
}

fn hints(functions: u32, decorations: u32) -> MwmHints {
    MwmHints {
        flags: MWM_HINTS_FUNCTIONS | MWM_HINTS_DECORATIONS,
        functions,
        decorations,
        input_mode: 0,
        status: 0,
    }
}

#[test]
fn captioned_window_gets_full_frame_and_functions() {
    assert_eq!(
        window_mwm_hints(window(ALL_BOXES)),
        hints(
            MWM_FUNC_MOVE | MWM_FUNC_CLOSE | MWM_FUNC_MINIMIZE | MWM_FUNC_MAXIMIZE,
            MWM_DECOR_TITLE
                | MWM_DECOR_BORDER
                | MWM_DECOR_MENU
                | MWM_DECOR_MINIMIZE
                | MWM_DECOR_MAXIMIZE,
        )
    );
}

#[test]
fn caption_without_boxes_omits_menu_and_box_decorations() {
    assert_eq!(
        window_mwm_hints(window(WS_CAPTION)),
        hints(
            MWM_FUNC_MOVE | MWM_FUNC_CLOSE,
            MWM_DECOR_TITLE | MWM_DECOR_BORDER,
        )
    );
}

#[test]
fn partial_caption_is_not_decorated() {
    assert_eq!(window_mwm_hints(window(WS_BORDER)).decorations, 0);
}

#[test]
fn tool_and_layered_windows_have_no_decorations() {
    for ex_style in [WS_EX_TOOLWINDOW, WS_EX_LAYERED] {
        let state = WindowMwmState {
            ex_style,
            ..window(ALL_BOXES)
        };
        assert_eq!(window_mwm_hints(state).decorations, 0);
    }
}

#[test]
fn window_matching_its_visible_rect_has_no_decorations() {
    let state = WindowMwmState {
        visible_equals_window: true,
        ..window(ALL_BOXES)
    };
    let hints = window_mwm_hints(state);
    assert_eq!(hints.decorations, 0);
    assert_ne!(hints.functions & MWM_FUNC_CLOSE, 0);
}

#[test]
fn disabled_window_loses_close_and_box_functions() {
    assert_eq!(
        window_mwm_hints(window(ALL_BOXES | WS_DISABLED)).functions,
        MWM_FUNC_MOVE
    );
}

#[test]
fn programmatically_minimized_window_allows_restore_and_maximize() {
    assert_eq!(
        window_mwm_hints(window(WS_CAPTION | WS_MINIMIZE)).functions,
        MWM_FUNC_MOVE | MWM_FUNC_CLOSE | MWM_FUNC_MINIMIZE | MWM_FUNC_MAXIMIZE
    );
}

#[test]
fn programmatically_maximized_window_allows_maximize() {
    assert_eq!(
        window_mwm_hints(window(WS_CAPTION | WS_MAXIMIZE)).functions,
        MWM_FUNC_MOVE | MWM_FUNC_CLOSE | MWM_FUNC_MAXIMIZE
    );
}

#[test]
fn resizable_or_fullscreen_window_gets_resize_function() {
    let resizable = WindowMwmState {
        resizable: true,
        ..window(WS_CAPTION)
    };
    let fullscreen = WindowMwmState {
        fullscreen: true,
        ..window(WS_CAPTION)
    };
    for state in [resizable, fullscreen] {
        assert_ne!(window_mwm_hints(state).functions & MWM_FUNC_RESIZE, 0);
    }
    assert_eq!(
        window_mwm_hints(window(WS_CAPTION)).functions & MWM_FUNC_RESIZE,
        0
    );
}

#[test]
fn desktop_window_keeps_frame_when_windowed() {
    assert_eq!(
        desktop_mwm_hints(false),
        hints(
            MWM_FUNC_MOVE | MWM_FUNC_MINIMIZE | MWM_FUNC_CLOSE,
            MWM_DECOR_TITLE | MWM_DECOR_BORDER | MWM_DECOR_MENU | MWM_DECOR_MINIMIZE,
        )
    );
}

#[test]
fn fullscreen_desktop_drops_decorations_and_allows_resize() {
    assert_eq!(
        desktop_mwm_hints(true),
        hints(
            MWM_FUNC_MOVE | MWM_FUNC_MINIMIZE | MWM_FUNC_CLOSE | MWM_FUNC_RESIZE,
            0,
        )
    );
}
