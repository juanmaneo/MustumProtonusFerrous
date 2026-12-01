//! Portable behavior from Wine 11.22's `dlls/commdlg.dll16`.
//!
//! This crate models deterministic Win16-to-Win32 structure/flag translations, callback
//! decisions, fixed-return dialog procedures, and the DLL's spec export table. It does not
//! invoke Win32 dialogs, map segmented pointers, or call the Win16 callback machinery.
//!
//! Ported from `colordlg.c`, `filedlg.c`, `finddlg.c`, `fontdlg.c`, `printdlg.c`,
//! `cdlg16.h`, and `commdlg.dll16.spec`:
//! - common-dialog export ordinal/name table ([`EXPORTS`]);
//! - `ChooseColor16` flag filtering and success-only RGB result propagation;
//! - Find/Replace dialog flag initialization and button-command transitions;
//! - `ChooseFont16`'s `LOGFONT16`/`LOGFONTA` field copy, including its bounded face-name copy;
//! - `PrintDlg16` flag/field conversion, size-validation adjustment, and global-block copying;
//! - dialog procedures that unconditionally return `FALSE`, enumeration procedures that return 0,
//!   and the `PrintSetupDlgProc16` message/result decisions.
//!
//! The actual common dialogs, resources/templates, segmented-pointer resolution, HWND/HDC
//! conversion, hook execution, global-memory allocation, and `GetFileTitleA` /
//! `CommDlgExtendedError` OS calls remain outside this portable model.

mod color;
mod dialog;
mod exports;
mod file;
mod font;
mod print;
mod structures;

pub use color::{ChooseColor16, ChooseColor32Fields};
pub use dialog::{
    find_command, find_init_flags, print_setup_message, replace_command, replace_init_flags,
    DialogCommand, DialogCommandOutcome, FindReplaceNotification, PrintSetupMessage,
    PrintSetupOutcome, FR_DIALOGTERM, FR_DOWN, FR_FINDNEXT, FR_MATCHCASE, FR_REPLACE,
    FR_REPLACEALL, FR_WHOLEWORD,
};
pub use exports::{Export, EXPORTS};
pub use file::{
    file_hook_call16, FileDialogHook, FileHookCall16, OpenFileName16, OpenFileName32Fields,
    OFN_ENABLEHOOK, OFN_ENABLETEMPLATE, OFN_ENABLETEMPLATEHANDLE,
};
pub use font::{copy_logfont16_to_32, LogFont16, LogFont32, LF_FACESIZE};
pub use print::{
    copy_global_block, print_dialog_flags, print_dialog_struct_size, PrintDialog16,
    PrintDialog32Fields, PD_ENABLEPRINTHOOK, PD_ENABLEPRINTTEMPLATE, PD_ENABLEPRINTTEMPLATEHANDLE,
    PD_ENABLESETUPHOOK, PD_ENABLESETUPTEMPLATE, PD_ENABLESETUPTEMPLATEHANDLE,
};
pub use structures::{
    window_pos_16_to_32, window_pos_32_to_16, MinMaxInfo16, MinMaxInfo32, Point16, Point32, Rect16,
    Rect32, WindowPos16, WindowPos32,
};

/// `CC_ENABLEHOOK`, `CC_ENABLETEMPLATE`, and `CC_ENABLETEMPLATEHANDLE` from `commdlg.h`.
pub const CC_ENABLEHOOK: u32 = 0x0000_0010;
pub const CC_ENABLETEMPLATE: u32 = 0x0000_0020;
pub const CC_ENABLETEMPLATEHANDLE: u32 = 0x0000_0040;

/// Flags passed to the underlying `ChooseColorA` by `ChooseColor16`.
pub fn choose_color_flags(flags: u32) -> u32 {
    flags & !(CC_ENABLETEMPLATE | CC_ENABLETEMPLATEHANDLE | CC_ENABLEHOOK)
}

/// Copies `ChooseColorA`'s selected color back only when the dialog succeeds, as in Wine's wrapper.
pub fn choose_color_result(success: bool, original_rgb: u32, result_rgb: u32) -> u32 {
    if success {
        result_rgb
    } else {
        original_rgb
    }
}

/// The dialog procedures in this component whose Wine bodies are unconditional `return FALSE` stubs.
pub fn stub_dialog_proc(_hwnd: u16, _message: u16, _wparam: u16, _lparam: isize) -> bool {
    false
}

/// `FontFamilyEnumProc16` and `FontStyleEnumProc16` both return 0 without using their arguments.
pub fn font_enum_proc(_font: u32, _metrics: u32, _font_type: u16, _lparam: isize) -> i16 {
    0
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod hook_checks;
#[cfg(test)]
mod oracle_checks;
