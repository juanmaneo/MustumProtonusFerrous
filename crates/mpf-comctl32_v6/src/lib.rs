//! Port of the deterministic button style helpers in Wine's `dlls/comctl32_v6/button.c`.
//!
//! `comctl32_v6/Makefile.in` sets `PARENTSRC = ../comctl32`, so its `dpa.c`, `dsa.c` and `string.c`
//! are the `mpf-comctl32` implementations. They are re-exported below under the Rust names of that
//! port, not reimplemented. The v6 export names map one to one: `DPA_*` to `dpa_*`, `DSA_*` to
//! `dsa_*`, and `Str_GetPtrA`, `Str_SetPtrA`, `Str_GetPtrW` and `Str_SetPtrW` to
//! `str_get_ptr_a`, `str_set_ptr_a`, `str_get_ptr_w` and `str_set_ptr_w`. `DPA_Merge` is
//! `-noname` in the spec, and `DPA_EnumCallback`, `DPA_DestroyCallback`, `DSA_EnumCallback`
//! and `DSA_DestroyCallback` are ordinal exports.
//!
//! Not ported, and not re-exported: `DPA_GetSize`, `DSA_Clone` and `DSA_GetSize`, which
//! `mpf-comctl32` does not port; `DPA_LoadStream` and `DPA_SaveStream`, which need an `IStream`;
//! the MRU list, `ImageList_*`, `TaskDialog`, `TaskDialogIndirect`, `LoadIconMetric`, `DllInstall`
//! and `DllGetVersion`. The `mpf-comctl32` stub records are not re-exported, because their module
//! name is `comctl32.dll`, not `comctl32_v6.dll`.
//!
//! Ported:
//! - `get_button_type`: [`button_type`].
//! - `button_centers_text`: [`button_centers_text`].
//! - `BUTTON_BStoDT`: [`bs_to_dt`]. It maps button styles to DrawText flags.
//! - `BUTTON_ILStoBS`: [`il_align_to_bs`]. It maps an image list alignment to button alignment.
//! - `WM_GETDLGCODE`: [`button_dialog_code`]. It maps button types to dialog navigation flags.
//!
//! Skipped: the window procedures, painting, sizing and ideal-size code, the themed paths, and
//! the custom draw and notification code. They need window state, device contexts, theme handles
//! or the OS.
//!
//! Reference quirks that are kept:
//! - `BS_PUSHLIKE` clears the type bits before the centering test, so a push-like radio button
//!   centers its text.
//! - `WS_EX_RIGHT` overrides the horizontal alignment and clears `DT_CENTER`.
//! - `BS_GROUPBOX` gets no vertical alignment flag.
//! - An unknown image list alignment maps to `BS_LEFT | BS_VCENTER`.

const BS_TYPEMASK: u32 = 0x0000_000f;
const BS_DEFPUSHBUTTON: u32 = 0x0000_0001;
const BS_GROUPBOX: u32 = 0x0000_0007;
const BS_SPLITBUTTON: u32 = 0x0000_000c;
const BS_DEFSPLITBUTTON: u32 = 0x0000_000d;
const BS_PUSHLIKE: u32 = 0x0000_1000;
const BS_MULTILINE: u32 = 0x0000_2000;
const BS_LEFT: u32 = 0x0000_0100;
const BS_RIGHT: u32 = 0x0000_0200;
const BS_CENTER: u32 = 0x0000_0300;
const BS_TOP: u32 = 0x0000_0400;
const BS_BOTTOM: u32 = 0x0000_0800;
const BS_VCENTER: u32 = 0x0000_0c00;

const WS_EX_RIGHT: u32 = 0x0000_1000;

const DT_CENTER: u32 = 0x0000_0001;
const DT_RIGHT: u32 = 0x0000_0002;
const DT_VCENTER: u32 = 0x0000_0004;
const DT_BOTTOM: u32 = 0x0000_0008;
const DT_WORDBREAK: u32 = 0x0000_0010;
const DT_SINGLELINE: u32 = 0x0000_0020;
const DT_NOCLIP: u32 = 0x0000_0100;

const BUTTON_IMAGELIST_ALIGN_RIGHT: u32 = 1;
const BUTTON_IMAGELIST_ALIGN_TOP: u32 = 2;
const BUTTON_IMAGELIST_ALIGN_BOTTOM: u32 = 3;
const BUTTON_IMAGELIST_ALIGN_CENTER: u32 = 4;

/// Dialog navigation code flags returned for a button type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogCode(u32);

impl DialogCode {
    /// The control is a button.
    pub const BUTTON: Self = Self(0x2000);
    /// The control is a static control rather than an interactive button.
    pub const STATIC: Self = Self(0x0100);
    /// The button is not the dialog's default push button.
    pub const UNDEF_PUSH_BUTTON: Self = Self(0x0020);
    /// The button is the dialog's default push button.
    pub const DEF_PUSH_BUTTON: Self = Self(0x0010);
    /// The button is a radio button.
    pub const RADIO_BUTTON: Self = Self(0x0040);
    /// The control wants arrow-key input.
    pub const WANT_ARROWS: Self = Self(0x0001);
}

impl std::ops::BitOr for DialogCode {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

/// The button type, which is the low four bits of the window style.
pub fn button_type(window_style: i32) -> u32 {
    (window_style as u32) & BS_TYPEMASK
}

/// Whether the text of this button type is centered by default.
pub fn button_centers_text(window_style: i32) -> bool {
    let kind = button_type(window_style);
    kind <= BS_DEFPUSHBUTTON || kind == BS_SPLITBUTTON || kind == BS_DEFSPLITBUTTON
}

/// Maps a button type to the dialog-code flags Wine returns for `WM_GETDLGCODE`.
///
/// `button_type` must be the low four-bit button type, not a complete window style.
#[must_use]
pub fn button_dialog_code(button_type: u32) -> DialogCode {
    match button_type & BS_TYPEMASK {
        // BS_PUSHBUTTON (0), BS_USERBUTTON (8), BS_COMMANDLINK (14)
        0 | 8 | 14 => DialogCode::BUTTON | DialogCode::UNDEF_PUSH_BUTTON,
        // BS_DEFPUSHBUTTON (1), BS_DEFCOMMANDLINK (15)
        1 | 15 => DialogCode::BUTTON | DialogCode::DEF_PUSH_BUTTON,
        // BS_RADIOBUTTON (4), BS_AUTORADIOBUTTON (9)
        4 | 9 => DialogCode::BUTTON | DialogCode::RADIO_BUTTON,
        // BS_GROUPBOX (7)
        7 => DialogCode::STATIC,
        // BS_SPLITBUTTON (12)
        12 => DialogCode::BUTTON | DialogCode::UNDEF_PUSH_BUTTON | DialogCode::WANT_ARROWS,
        // BS_DEFSPLITBUTTON (13)
        13 => DialogCode::BUTTON | DialogCode::DEF_PUSH_BUTTON | DialogCode::WANT_ARROWS,
        _ => DialogCode::BUTTON,
    }
}

/// Converts button styles to DrawText flags.
pub fn bs_to_dt(style: u32, ex_style: u32) -> u32 {
    let mut style = style;
    let mut dt = DT_NOCLIP;

    if style & BS_PUSHLIKE != 0 {
        style &= !BS_TYPEMASK;
    }

    if style & BS_MULTILINE == 0 {
        dt |= DT_SINGLELINE;
    } else {
        dt |= DT_WORDBREAK;
    }

    match style & BS_CENTER {
        BS_LEFT => {}
        BS_RIGHT => dt |= DT_RIGHT,
        BS_CENTER => dt |= DT_CENTER,
        _ => {
            if button_centers_text(style as i32) {
                dt |= DT_CENTER;
            }
        }
    }

    // DT_LEFT is 0, so clearing DT_CENTER is enough to select left alignment.
    if ex_style & WS_EX_RIGHT != 0 {
        dt = DT_RIGHT | (dt & !DT_CENTER);
    }

    if button_type(style as i32) != BS_GROUPBOX {
        match style & BS_VCENTER {
            BS_TOP => {}
            BS_BOTTOM => dt |= DT_BOTTOM,
            _ => dt |= DT_VCENTER,
        }
    }

    dt
}

/// Converts an image list alignment to button alignment flags.
pub fn il_align_to_bs(align: u32) -> u32 {
    match align {
        BUTTON_IMAGELIST_ALIGN_TOP => BS_CENTER | BS_TOP,
        BUTTON_IMAGELIST_ALIGN_BOTTOM => BS_CENTER | BS_BOTTOM,
        BUTTON_IMAGELIST_ALIGN_CENTER => BS_CENTER | BS_VCENTER,
        BUTTON_IMAGELIST_ALIGN_RIGHT => BS_RIGHT | BS_VCENTER,
        // BUTTON_IMAGELIST_ALIGN_LEFT (0) and any unknown value.
        _ => BS_LEFT | BS_VCENTER,
    }
}

pub use mpf_comctl32::{
    dpa_clone, dpa_clone_into, dpa_create, dpa_create_ex, dpa_delete_all_ptrs, dpa_delete_ptr,
    dpa_destroy, dpa_destroy_callback, dpa_enum_callback, dpa_get_ptr, dpa_get_ptr_index, dpa_grow,
    dpa_insert_ptr, dpa_merge, dpa_search, dpa_set_ptr, dpa_sort, dsa_create, dsa_delete_all_items,
    dsa_delete_item, dsa_destroy, dsa_destroy_callback, dsa_enum_callback, dsa_get_item,
    dsa_get_item_ptr, dsa_insert_item, dsa_set_item, str_get_ptr_a, str_get_ptr_w, str_set_ptr_a,
    str_set_ptr_w, Dpa, Dsa, MergeOp, DPAMM_DELETE, DPAMM_INSERT, DPAMM_MERGE, DPAM_INTERSECT,
    DPAM_NORMAL, DPAM_SORTED, DPAM_UNION, DPAS_INSERTAFTER, DPAS_INSERTBEFORE, DPAS_SORTED,
};

#[cfg(test)]
mod dlgcode_checks;
#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
