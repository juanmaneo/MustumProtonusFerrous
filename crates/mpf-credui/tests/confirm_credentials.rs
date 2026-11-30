use mpf_credui::{
    PendingCredentials, SavedCredential, CRED_PERSIST_ENTERPRISE, CRED_TYPE_DOMAIN_PASSWORD,
    CRED_TYPE_GENERIC, ERROR_INVALID_PARAMETER, ERROR_NOT_FOUND, ERROR_SUCCESS,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn wide_le_bytes(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

#[test]
fn null_target_returns_invalid_parameter_without_touching_pending_entries() {
    let mut store = PendingCredentials::new();
    store.stage(&wide("WineTest"), &wide("alice"), &wide("secret"), false);
    let mut saved = false;

    let rc_confirm = store.confirm_credentials_w(None, true, |_| {
        saved = true;
        ERROR_SUCCESS
    });
    let rc_discard = store.confirm_credentials_w(None, false, |_| {
        saved = true;
        ERROR_SUCCESS
    });

    assert_eq!(
        rc_confirm, ERROR_INVALID_PARAMETER,
        "NULL target with confirm=true must return ERROR_INVALID_PARAMETER"
    );
    assert_eq!(
        rc_discard, ERROR_INVALID_PARAMETER,
        "NULL target with confirm=false must return ERROR_INVALID_PARAMETER"
    );
    assert!(!saved, "saver must not be called for NULL target");
    assert_eq!(store.len(), 1, "existing pending entry must remain intact");
}

#[test]
fn missing_target_returns_not_found() {
    let mut store = PendingCredentials::default();
    assert!(store.is_empty());
    let mut called = false;

    let rc_confirm = store.confirm_credentials_w(Some(&wide("WineTest")), true, |_| {
        called = true;
        ERROR_SUCCESS
    });
    let rc_discard = store.confirm_credentials_w(Some(&wide("WineTest")), false, |_| {
        called = true;
        ERROR_SUCCESS
    });

    assert_eq!(
        rc_confirm, ERROR_NOT_FOUND,
        "confirming an unknown target must return ERROR_NOT_FOUND"
    );
    assert_eq!(
        rc_discard, ERROR_NOT_FOUND,
        "discarding an unknown target must return ERROR_NOT_FOUND"
    );
    assert!(!called, "saver must not be called when target is missing");
}

#[test]
fn confirm_domain_credential_saves_expected_payload_and_removes_entry() {
    let mut store = PendingCredentials::new();
    store.stage(
        &wide("WineTest"),
        &wide("DOMAIN\\alice"),
        &wide("p@ss"),
        false,
    );
    assert_eq!(store.len(), 1);
    assert!(!store.is_empty());

    let mut captured: Option<SavedCredential> = None;
    let rc = store.confirm_credentials_w(Some(&wide("WineTest")), true, |cred| {
        captured = Some(cred.clone());
        ERROR_SUCCESS
    });

    assert_eq!(
        rc, ERROR_SUCCESS,
        "confirming staged credential should succeed"
    );
    assert!(
        store.is_empty(),
        "confirmed credential must be removed from pending store"
    );
    assert_eq!(
        captured,
        Some(SavedCredential {
            cred_type: CRED_TYPE_DOMAIN_PASSWORD,
            persist: CRED_PERSIST_ENTERPRISE,
            target_name: wide("WineTest"),
            user_name: wide("DOMAIN\\alice"),
            credential_blob: wide_le_bytes("p@ss"),
        }),
        "saved credential fields must match Wine's save_credentials"
    );

    let second = store.confirm_credentials_w(Some(&wide("WineTest")), true, |_| ERROR_SUCCESS);
    assert_eq!(
        second, ERROR_NOT_FOUND,
        "a second confirm for the same target must return ERROR_NOT_FOUND"
    );
}

#[test]
fn confirm_generic_credential_sets_generic_type() {
    let mut store = PendingCredentials::new();
    store.stage(&wide("GenericTarget"), &wide("bob"), &wide("tok3n"), true);

    let mut cred_type = 0;
    let rc = store.confirm_credentials_w(Some(&wide("GenericTarget")), true, |cred| {
        cred_type = cred.cred_type;
        ERROR_SUCCESS
    });

    assert_eq!(rc, ERROR_SUCCESS);
    assert_eq!(
        cred_type, CRED_TYPE_GENERIC,
        "generic flag must map to CRED_TYPE_GENERIC"
    );
}

#[test]
fn discard_removes_entry_without_invoking_saver() {
    let mut store = PendingCredentials::new();
    store.stage(&wide("WineTest"), &wide("alice"), &wide("secret"), false);
    let mut saved = false;

    let rc = store.confirm_credentials_w(Some(&wide("WineTest")), false, |_| {
        saved = true;
        ERROR_SUCCESS
    });

    assert_eq!(
        rc, ERROR_SUCCESS,
        "discarding a pending credential must return ERROR_SUCCESS"
    );
    assert!(!saved, "discarding must not invoke the vault saver");
    assert!(store.is_empty());

    let again = store.confirm_credentials_w(Some(&wide("WineTest")), false, |_| ERROR_SUCCESS);
    assert_eq!(again, ERROR_NOT_FOUND);
}

#[test]
fn saver_error_is_propagated_and_entry_is_still_removed() {
    const ERROR_ACCESS_DENIED: u32 = 5;

    let mut store = PendingCredentials::new();
    store.stage(&wide("WineTest"), &wide("alice"), &wide("secret"), false);

    let rc = store.confirm_credentials_w(Some(&wide("WineTest")), true, |_| ERROR_ACCESS_DENIED);

    assert_eq!(
        rc, ERROR_ACCESS_DENIED,
        "CredUIConfirmCredentialsW must return the error code from CredWriteW"
    );
    assert!(
        store.is_empty(),
        "Wine removes the pending entry even when save_credentials fails"
    );
}

#[test]
fn restaging_same_target_overwrites_existing_entry() {
    let mut store = PendingCredentials::new();
    store.stage(
        &wide("WineTest"),
        &wide("old_user"),
        &wide("old_pass"),
        false,
    );
    store.stage(
        &wide("WineTest"),
        &wide("new_user"),
        &wide("new_pass"),
        true,
    );

    assert_eq!(
        store.len(),
        1,
        "re-staging the same target must overwrite in place"
    );

    let mut captured = None;
    let rc = store.confirm_credentials_w(Some(&wide("WineTest")), true, |cred| {
        captured = Some(cred.clone());
        ERROR_SUCCESS
    });

    assert_eq!(rc, ERROR_SUCCESS);
    assert_eq!(
        captured,
        Some(SavedCredential {
            cred_type: CRED_TYPE_GENERIC,
            persist: CRED_PERSIST_ENTERPRISE,
            target_name: wide("WineTest"),
            user_name: wide("new_user"),
            credential_blob: wide_le_bytes("new_pass"),
        })
    );
}

#[test]
fn target_matching_is_case_sensitive_and_distinct_targets_coexist() {
    let mut store = PendingCredentials::new();
    store.stage(&wide("WineTest"), &wide("upper"), &wide("p1"), false);
    store.stage(&wide("winetest"), &wide("lower"), &wide("p2"), true);
    assert_eq!(store.len(), 2);

    let mut first_user = Vec::new();
    let rc_first = store.confirm_credentials_w(Some(&wide("winetest")), true, |cred| {
        first_user = cred.user_name.clone();
        ERROR_SUCCESS
    });
    assert_eq!(rc_first, ERROR_SUCCESS);
    assert_eq!(first_user, wide("lower"));
    assert_eq!(store.len(), 1);

    let mut second_user = Vec::new();
    let rc_second = store.confirm_credentials_w(Some(&wide("WineTest")), true, |cred| {
        second_user = cred.user_name.clone();
        ERROR_SUCCESS
    });
    assert_eq!(rc_second, ERROR_SUCCESS);
    assert_eq!(second_user, wide("upper"));
    assert!(store.is_empty());
}

#[test]
fn strings_stop_at_first_nul_and_empty_password_produces_empty_blob() {
    let mut store = PendingCredentials::new();
    let target_with_nul = [b'T' as u16, b'1' as u16, 0, b'X' as u16];
    let user_with_nul = [b'u' as u16, 0, b'y' as u16];
    let empty_pass_with_nul = [0, b'z' as u16];

    store.stage(
        &target_with_nul,
        &user_with_nul,
        &empty_pass_with_nul,
        false,
    );

    let mut captured = None;
    let rc = store.confirm_credentials_w(Some(&wide("T1")), true, |cred| {
        captured = Some(cred.clone());
        ERROR_SUCCESS
    });

    assert_eq!(rc, ERROR_SUCCESS);
    assert_eq!(
        captured,
        Some(SavedCredential {
            cred_type: CRED_TYPE_DOMAIN_PASSWORD,
            persist: CRED_PERSIST_ENTERPRISE,
            target_name: wide("T1"),
            user_name: wide("u"),
            credential_blob: Vec::new(),
        })
    );
}

#[test]
fn clear_removes_all_pending_credentials() {
    let mut store = PendingCredentials::new();
    store.stage(&wide("A"), &wide("u1"), &wide("p1"), false);
    store.stage(&wide("B"), &wide("u2"), &wide("p2"), true);
    assert_eq!(store.len(), 2);

    store.clear();

    assert!(store.is_empty());
    assert_eq!(store.len(), 0);
    assert_eq!(
        store.confirm_credentials_w(Some(&wide("A")), true, |_| ERROR_SUCCESS),
        ERROR_NOT_FOUND
    );
}
