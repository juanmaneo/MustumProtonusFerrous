//! Public-API checks of `RasEntryDlgW` from `dlls/rasdlg/rasdlg_main.c`.
//!
//! The C body traces its phonebook, entry and info arguments and returns `FALSE`. The port takes
//! no arguments, so these checks cover the one observable result: a `BOOL` of 0.

use mpf_rasdlg::{export_kind, ras_entry_dlg_w, ExportKind};

#[test]
fn ras_entry_dlg_w_returns_false() {
    assert!(
        !ras_entry_dlg_w(),
        "RasEntryDlgW must return FALSE, as rasdlg_main.c does"
    );
}

#[test]
fn ras_entry_dlg_w_bool_is_zero() {
    assert_eq!(
        i32::from(ras_entry_dlg_w()),
        0,
        "FALSE is 0 when widened to the Windows BOOL"
    );
}

#[test]
fn ras_entry_dlg_w_is_stable_across_calls() {
    for call in 0..3 {
        assert!(
            !ras_entry_dlg_w(),
            "call {call} of RasEntryDlgW must still return FALSE"
        );
    }
}

#[test]
fn ras_entry_dlg_w_is_the_stdcall_export() {
    assert_eq!(
        export_kind("RasEntryDlgW"),
        Some(ExportKind::Stdcall),
        "RasEntryDlgW is the one @ stdcall line of rasdlg.spec"
    );
}
