//! Public-API checks for Wine's `WM_GETDLGCODE` button-type mapping.

use crate::{button_dialog_code, DialogCode};

#[test]
fn push_button_types_request_the_correct_dialog_keys() {
    assert_eq!(
        button_dialog_code(0x0),
        DialogCode::BUTTON | DialogCode::UNDEF_PUSH_BUTTON
    );
    assert_eq!(
        button_dialog_code(0x8),
        DialogCode::BUTTON | DialogCode::UNDEF_PUSH_BUTTON
    );
    assert_eq!(
        button_dialog_code(0xe),
        DialogCode::BUTTON | DialogCode::UNDEF_PUSH_BUTTON
    );
    assert_eq!(
        button_dialog_code(0x1),
        DialogCode::BUTTON | DialogCode::DEF_PUSH_BUTTON
    );
    assert_eq!(
        button_dialog_code(0xf),
        DialogCode::BUTTON | DialogCode::DEF_PUSH_BUTTON
    );
    assert_eq!(
        button_dialog_code(0xc),
        DialogCode::BUTTON | DialogCode::UNDEF_PUSH_BUTTON | DialogCode::WANT_ARROWS
    );
    assert_eq!(
        button_dialog_code(0xd),
        DialogCode::BUTTON | DialogCode::DEF_PUSH_BUTTON | DialogCode::WANT_ARROWS
    );
}

#[test]
fn special_button_types_use_their_specific_dialog_code() {
    assert_eq!(
        button_dialog_code(0x4),
        DialogCode::BUTTON | DialogCode::RADIO_BUTTON
    );
    assert_eq!(
        button_dialog_code(0x9),
        DialogCode::BUTTON | DialogCode::RADIO_BUTTON
    );
    assert_eq!(button_dialog_code(0x7), DialogCode::STATIC);
    for other in [0x2, 0x3, 0x5, 0x6, 0xa, 0xb] {
        assert_eq!(button_dialog_code(other), DialogCode::BUTTON);
    }
}

#[test]
fn dialog_code_mapping_ignores_style_bits_above_type() {
    assert_eq!(button_dialog_code(0x0001_0001), button_dialog_code(0x1));
    assert_eq!(button_dialog_code(0xffff_ffff), button_dialog_code(0xf));
}
