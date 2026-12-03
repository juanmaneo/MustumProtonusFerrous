//! Expectations from `dlls/userenv/userenv_main.c` (Wine 11.22) for the exports
//! that are FIXME stubs there.

use std::error::Error;

use mpf_userenv::{
    create_app_container_profile, enter_critical_policy_section, get_all_users_profile_directory,
    get_applied_gpo_list, get_default_user_profile_directory, get_profile_type,
    leave_critical_policy_section, load_user_profile, register_gp_notification,
    unload_user_profile, unregister_gp_notification, userenv_138, UserenvError,
    ERROR_ACCESS_DENIED, E_NOTIMPL, HKEY_CURRENT_USER,
};

#[test]
fn get_profile_type_reports_no_flags() {
    assert_eq!(get_profile_type(), 0, "Wine stores 0 and returns TRUE");
}

#[test]
fn load_user_profile_returns_hkcu() {
    assert_eq!(
        load_user_profile(),
        HKEY_CURRENT_USER,
        "hProfile is HKEY_CURRENT_USER"
    );
}

#[test]
fn gp_notification_and_policy_leave_succeed() {
    assert!(register_gp_notification(), "RegisterGPNotification is TRUE");
    assert!(
        unregister_gp_notification(),
        "UnregisterGPNotification is TRUE"
    );
    assert!(
        leave_critical_policy_section(),
        "LeaveCriticalPolicySection is TRUE"
    );
}

#[test]
fn plain_false_stubs_leave_last_error_untouched() {
    let results = [
        get_default_user_profile_directory(),
        get_all_users_profile_directory(),
        unload_user_profile(),
        userenv_138(),
    ];
    for result in results {
        assert_eq!(
            result,
            Err(UserenvError::Unimplemented),
            "returns FALSE only"
        );
    }
    assert_eq!(
        UserenvError::Unimplemented.last_error(),
        None,
        "no SetLastError"
    );
}

#[test]
fn enter_critical_policy_section_is_access_denied() {
    let err = enter_critical_policy_section().expect_err("Wine returns NULL");
    assert_eq!(err, UserenvError::AccessDenied);
    assert_eq!(
        err.last_error(),
        Some(ERROR_ACCESS_DENIED),
        "SetLastError(5)"
    );
}

#[test]
fn get_applied_gpo_list_returns_access_denied() {
    let err = get_applied_gpo_list().expect_err("Wine returns ERROR_ACCESS_DENIED");
    assert_eq!(err.last_error(), None, "Wine leaves last error unchanged");
    assert_eq!(
        err.status_code(),
        Some(ERROR_ACCESS_DENIED),
        "status code is 5"
    );
}

#[test]
fn create_app_container_profile_is_notimpl() {
    let err = create_app_container_profile().expect_err("Wine returns E_NOTIMPL");
    assert_eq!(err, UserenvError::NotImplemented);
    assert_eq!(err.hresult(), Some(E_NOTIMPL), "HRESULT is E_NOTIMPL");
}

#[test]
fn errors_display_and_have_no_source() {
    assert!(
        !UserenvError::Unimplemented.to_string().is_empty(),
        "display text"
    );
    assert!(UserenvError::AccessDenied.source().is_none(), "leaf error");
    assert_eq!(
        UserenvError::NotImplemented.last_error(),
        None,
        "HRESULT only"
    );
    assert_eq!(
        UserenvError::AccessDenied.hresult(),
        None,
        "Win32 code only"
    );
}
