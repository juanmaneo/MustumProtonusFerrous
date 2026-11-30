//! Portable field projection for `ChooseColor16`'s temporary `CHOOSECOLORA`.

use crate::choose_color_flags;

/// Input fields read by Wine's `ChooseColor16` wrapper. Pointers are already resolved by the
/// caller; `hwnd_owner` remains a Win16 token until the supplied handle mapper is applied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChooseColor16 {
    pub hwnd_owner: u16,
    pub rgb_result: u32,
    pub custom_colors: Option<usize>,
    pub flags: u32,
    pub custom_data: isize,
}

/// Values explicitly assigned to `CHOOSECOLORA` by Wine before `ChooseColorA` is called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChooseColor32Fields {
    pub hwnd_owner: u32,
    pub rgb_result: u32,
    pub custom_colors: Option<usize>,
    pub flags: u32,
    pub custom_data: isize,
    pub instance: Option<usize>,
    pub hook: Option<usize>,
    pub template_name: Option<usize>,
}

impl ChooseColor16 {
    /// Translates the fields set by Wine. Custom templates/hooks are intentionally cleared and
    /// their enabling flags removed before the underlying call, matching `colordlg.c`.
    pub fn to_32_fields(self, map_hwnd: impl FnOnce(u16) -> u32) -> ChooseColor32Fields {
        ChooseColor32Fields {
            hwnd_owner: map_hwnd(self.hwnd_owner),
            rgb_result: self.rgb_result,
            custom_colors: self.custom_colors,
            flags: choose_color_flags(self.flags),
            custom_data: self.custom_data,
            instance: None,
            hook: None,
            template_name: None,
        }
    }
}
