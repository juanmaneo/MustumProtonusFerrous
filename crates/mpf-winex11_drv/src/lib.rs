//! Build-contract subset of Wine `dlls/winex11.drv`, plus the X11-free Motif WM hint
//! computation from `window.c` (`get_mwm_decorations`, `set_mwm_hints`). X serial
//! tracking and the window manager round-trip are not reimplemented.

pub const MODULE: &str = "winex11.drv";
pub const EXPORT_DECLARATIONS: usize = 0;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 23;

pub const WS_BORDER: u32 = 0x0080_0000;
pub const WS_DLGFRAME: u32 = 0x0040_0000;
pub const WS_CAPTION: u32 = WS_BORDER | WS_DLGFRAME;
pub const WS_SYSMENU: u32 = 0x0008_0000;
pub const WS_MINIMIZEBOX: u32 = 0x0002_0000;
pub const WS_MAXIMIZEBOX: u32 = 0x0001_0000;
pub const WS_MAXIMIZE: u32 = 0x0100_0000;
pub const WS_DISABLED: u32 = 0x0800_0000;
pub const WS_MINIMIZE: u32 = 0x2000_0000;
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_LAYERED: u32 = 0x0008_0000;

pub const MWM_HINTS_FUNCTIONS: u32 = 1;
pub const MWM_HINTS_DECORATIONS: u32 = 2;

pub const MWM_FUNC_RESIZE: u32 = 0x02;
pub const MWM_FUNC_MOVE: u32 = 0x04;
pub const MWM_FUNC_MINIMIZE: u32 = 0x08;
pub const MWM_FUNC_MAXIMIZE: u32 = 0x10;
pub const MWM_FUNC_CLOSE: u32 = 0x20;

pub const MWM_DECOR_BORDER: u32 = 0x02;
pub const MWM_DECOR_TITLE: u32 = 0x08;
pub const MWM_DECOR_MENU: u32 = 0x10;
pub const MWM_DECOR_MINIMIZE: u32 = 0x20;
pub const MWM_DECOR_MAXIMIZE: u32 = 0x40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MwmHints {
    pub flags: u32,
    pub functions: u32,
    pub decorations: u32,
    pub input_mode: i32,
    pub status: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowMwmState {
    pub style: u32,
    pub ex_style: u32,
    pub visible_equals_window: bool,
    pub resizable: bool,
    pub fullscreen: bool,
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

fn style_decorations(style: u32, ex_style: u32) -> u32 {
    if ex_style & (WS_EX_TOOLWINDOW | WS_EX_LAYERED) != 0 || style & WS_CAPTION != WS_CAPTION {
        return 0;
    }
    let mut decorations = MWM_DECOR_TITLE | MWM_DECOR_BORDER;
    if style & WS_SYSMENU != 0 {
        decorations |= MWM_DECOR_MENU;
    }
    if style & WS_MINIMIZEBOX != 0 {
        decorations |= MWM_DECOR_MINIMIZE;
    }
    if style & WS_MAXIMIZEBOX != 0 {
        decorations |= MWM_DECOR_MAXIMIZE;
    }
    decorations
}

/// Mirrors `set_mwm_hints` for a non-desktop window.
pub fn window_mwm_hints(state: WindowMwmState) -> MwmHints {
    let decorations = if state.visible_equals_window {
        0
    } else {
        style_decorations(state.style, state.ex_style)
    };
    let mut functions = MWM_FUNC_MOVE;
    if state.resizable || state.fullscreen {
        functions |= MWM_FUNC_RESIZE;
    }
    if state.style & WS_DISABLED == 0 {
        functions |= MWM_FUNC_CLOSE;
        if state.style & WS_MINIMIZEBOX != 0 {
            functions |= MWM_FUNC_MINIMIZE;
        }
        if state.style & WS_MAXIMIZEBOX != 0 {
            functions |= MWM_FUNC_MAXIMIZE;
        }
        if state.style & WS_MINIMIZE != 0 {
            functions |= MWM_FUNC_MINIMIZE | MWM_FUNC_MAXIMIZE;
        }
        if state.style & WS_MAXIMIZE != 0 {
            functions |= MWM_FUNC_MAXIMIZE;
        }
    }
    hints(functions, decorations)
}

/// Mirrors `set_mwm_hints` for the desktop window.
pub fn desktop_mwm_hints(fullscreen: bool) -> MwmHints {
    let functions = MWM_FUNC_MOVE | MWM_FUNC_MINIMIZE | MWM_FUNC_CLOSE;
    if fullscreen {
        hints(functions | MWM_FUNC_RESIZE, 0)
    } else {
        hints(
            functions,
            MWM_DECOR_TITLE | MWM_DECOR_BORDER | MWM_DECOR_MENU | MWM_DECOR_MINIMIZE,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "winex11.drv");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (0, 0, 23)
        );
    }
}
