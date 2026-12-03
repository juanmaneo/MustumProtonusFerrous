use mpf_credui::{
    cred_ui_validate_prompt_for_credentials_w, CREDUI_FLAGS_ALWAYS_SHOW_UI,
    CREDUI_FLAGS_GENERIC_CREDENTIALS, CREDUI_FLAGS_SHOW_SAVE_CHECK_BOX, ERROR_INVALID_FLAGS,
    ERROR_INVALID_PARAMETER,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn always_show_ui_without_generic_credentials_fails_before_other_checks() {
    assert_eq!(
        cred_ui_validate_prompt_for_credentials_w(None, None, CREDUI_FLAGS_ALWAYS_SHOW_UI),
        Err(ERROR_INVALID_FLAGS)
    );
}

#[test]
fn always_show_ui_with_generic_credentials_proceeds_to_target_check() {
    assert_eq!(
        cred_ui_validate_prompt_for_credentials_w(
            None,
            None,
            CREDUI_FLAGS_ALWAYS_SHOW_UI | CREDUI_FLAGS_GENERIC_CREDENTIALS,
        ),
        Err(ERROR_INVALID_PARAMETER)
    );
}

#[test]
fn save_checkbox_requires_a_save_output_pointer() {
    assert_eq!(
        cred_ui_validate_prompt_for_credentials_w(
            Some(&wide("WineTest")),
            None,
            CREDUI_FLAGS_SHOW_SAVE_CHECK_BOX,
        ),
        Err(ERROR_INVALID_PARAMETER)
    );
}

#[test]
fn valid_arguments_pass_and_save_output_is_not_modified() {
    let target = wide("WineTest");
    let mut save = true;

    assert_eq!(
        cred_ui_validate_prompt_for_credentials_w(
            Some(&target),
            Some(&mut save),
            CREDUI_FLAGS_SHOW_SAVE_CHECK_BOX,
        ),
        Ok(())
    );
    assert!(save);

    assert_eq!(
        cred_ui_validate_prompt_for_credentials_w(Some(&target), None, 0),
        Ok(())
    );
}
