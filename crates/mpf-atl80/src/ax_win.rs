/// `CS_DBLCLKS` from `winuser.h`.
pub const CS_DBLCLKS: u32 = 0x0008;

/// `CS_GLOBALCLASS` from `winuser.h`.
pub const CS_GLOBALCLASS: u32 = 0x4000;

/// The portable part of a window class registration made by ATL80's `AtlAxWinInit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowClassSpec {
    pub name: &'static str,
    pub style: u32,
}

/// Returns the class names and styles that ATL80's `AtlAxWinInit` registers on success.
///
/// This describes the registration contract without calling platform APIs. Wine's ATL80 tests
/// verify both classes and their styles after initialization.
pub const fn atl_ax_win_class_specs() -> [WindowClassSpec; 2] {
    let style = CS_GLOBALCLASS | CS_DBLCLKS;
    [
        WindowClassSpec {
            name: "AtlAxWin80",
            style,
        },
        WindowClassSpec {
            name: "AtlAxWinLic80",
            style,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atl_ax_win_init_registers_the_atl80_classes_with_wine_observed_style() {
        // Derived from target/wine/dlls/atl80/tests/atl.c::test_ax_win.
        let classes = atl_ax_win_class_specs();
        assert_eq!(
            classes,
            [
                WindowClassSpec {
                    name: "AtlAxWin80",
                    style: CS_GLOBALCLASS | CS_DBLCLKS,
                },
                WindowClassSpec {
                    name: "AtlAxWinLic80",
                    style: CS_GLOBALCLASS | CS_DBLCLKS,
                },
            ]
        );
    }
}
