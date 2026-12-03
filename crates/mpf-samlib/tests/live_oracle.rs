//! Live x86_64 Wine oracle for the named `samlib.dll` stub exports.
//!
//! Runs the project's real `stubprobe.exe` against the oracle Wine build. All 65 public export
//! names fit in one invocation, and each observed row is compared with its corresponding Rust
//! helper's returned exception record. The inspected PE has 65 named exports at ordinals 1–65,
//! with no ordinal-only exports. This oracle tree provides only the x86_64 DLL; other architectures
//! are not covered.

use mpf_samlib::{
    sam_add_member_to_alias, sam_add_member_to_group, sam_add_multiple_members_to_alias,
    sam_change_password_user, sam_change_password_user2, sam_change_password_user3,
    sam_close_handle, sam_connect, sam_connect_with_creds, sam_create_alias_in_domain,
    sam_create_group_in_domain, sam_create_user2_in_domain, sam_create_user_in_domain,
    sam_delete_alias, sam_delete_group, sam_delete_user, sam_enumerate_aliases_in_domain,
    sam_enumerate_domains_in_sam_server, sam_enumerate_groups_in_domain,
    sam_enumerate_users_in_domain, sam_free_memory, sam_get_alias_membership,
    sam_get_compatibility_mode, sam_get_display_enumeration_index, sam_get_groups_for_user,
    sam_get_members_in_alias, sam_get_members_in_group, sam_lookup_domain_in_sam_server,
    sam_lookup_ids_in_domain, sam_lookup_names_in_domain, sam_open_alias, sam_open_domain,
    sam_open_group, sam_open_user, sam_query_display_information, sam_query_information_alias,
    sam_query_information_domain, sam_query_information_group, sam_query_information_user,
    sam_query_security_object, sam_remove_member_from_alias, sam_remove_member_from_foreign_domain,
    sam_remove_member_from_group, sam_remove_multiple_members_from_alias, sam_rid_to_sid,
    sam_set_information_alias, sam_set_information_domain, sam_set_information_group,
    sam_set_information_user, sam_set_member_attributes_of_group, sam_set_security_object,
    sam_shutdown_sam_server, sam_test_private_functions_domain, sam_test_private_functions_user,
    sami_change_keys, sami_change_password_user, sami_change_password_user2,
    sami_change_password_user3, sami_encrypt_passwords, sami_get_boot_key_information,
    sami_lm_change_password_user, sami_oem_change_password_user2, sami_set_boot_key_information,
    sami_set_dsrm_password, sami_set_dsrm_password_owf, ExportKind, StubException, EXPORTS,
};
use std::{path::PathBuf, process::Command};

type StubFunction = fn() -> StubException;

// Parallel to `EXPORTS` in spec order. Export names are always taken from the public table below.
const STUB_FUNCTIONS: [StubFunction; 65] = [
    sam_add_member_to_alias,
    sam_add_member_to_group,
    sam_add_multiple_members_to_alias,
    sam_change_password_user2,
    sam_change_password_user3,
    sam_change_password_user,
    sam_close_handle,
    sam_connect,
    sam_connect_with_creds,
    sam_create_alias_in_domain,
    sam_create_group_in_domain,
    sam_create_user2_in_domain,
    sam_create_user_in_domain,
    sam_delete_alias,
    sam_delete_group,
    sam_delete_user,
    sam_enumerate_aliases_in_domain,
    sam_enumerate_domains_in_sam_server,
    sam_enumerate_groups_in_domain,
    sam_enumerate_users_in_domain,
    sam_free_memory,
    sam_get_alias_membership,
    sam_get_compatibility_mode,
    sam_get_display_enumeration_index,
    sam_get_groups_for_user,
    sam_get_members_in_alias,
    sam_get_members_in_group,
    sam_lookup_domain_in_sam_server,
    sam_lookup_ids_in_domain,
    sam_lookup_names_in_domain,
    sam_open_alias,
    sam_open_domain,
    sam_open_group,
    sam_open_user,
    sam_query_display_information,
    sam_query_information_alias,
    sam_query_information_domain,
    sam_query_information_group,
    sam_query_information_user,
    sam_query_security_object,
    sam_remove_member_from_alias,
    sam_remove_member_from_foreign_domain,
    sam_remove_member_from_group,
    sam_remove_multiple_members_from_alias,
    sam_rid_to_sid,
    sam_set_information_alias,
    sam_set_information_domain,
    sam_set_information_group,
    sam_set_information_user,
    sam_set_member_attributes_of_group,
    sam_set_security_object,
    sam_shutdown_sam_server,
    sam_test_private_functions_domain,
    sam_test_private_functions_user,
    sami_change_keys,
    sami_change_password_user2,
    sami_change_password_user3,
    sami_change_password_user,
    sami_encrypt_passwords,
    sami_get_boot_key_information,
    sami_lm_change_password_user,
    sami_oem_change_password_user2,
    sami_set_boot_key_information,
    sami_set_dsrm_password,
    sami_set_dsrm_password_owf,
];

#[test]
fn live_wine_matches_every_named_stub_export() {
    assert_eq!(EXPORTS.len(), STUB_FUNCTIONS.len());

    let names: Vec<_> = EXPORTS
        .iter()
        .map(|&(name, kind)| {
            assert_eq!(
                kind,
                ExportKind::Stub,
                "{name} must remain a named stub export"
            );
            name
        })
        .collect();

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let oracle = root.join("target/oracle");
    let output = Command::new("timeout")
        .arg("60")
        .arg(oracle.join("wine-build/wine"))
        .arg(oracle.join("probes/stubprobe.exe"))
        .arg("samlib.dll")
        .args(names.iter().copied())
        .env("WINEPREFIX", oracle.join("prefix"))
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", oracle.join("wine-build/dlls"))
        .output()
        .expect("`timeout` and the Wine oracle must be runnable");
    assert!(
        output.status.success(),
        "stubprobe must exit successfully (status: {:?})\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    // Wine's Windows-side stdout writes CRLF; compare normalized rows.
    let stdout = String::from_utf8(output.stdout)
        .expect("probe stdout must be UTF-8")
        .replace("\r\n", "\n");
    assert!(
        stdout.ends_with('\n'),
        "probe output must end with a newline"
    );
    let actual_rows: Vec<_> = stdout.lines().collect();
    assert_eq!(
        actual_rows.len(),
        EXPORTS.len(),
        "one oracle row per export"
    );

    for (((name, kind), stub), actual) in EXPORTS.iter().zip(STUB_FUNCTIONS.iter()).zip(actual_rows)
    {
        assert_eq!(*kind, ExportKind::Stub, "{name} must be a stub");
        let record = (*stub)();
        assert_eq!(
            record.function, *name,
            "the Rust helper paired with {name} must identify that export"
        );
        let expected = format!(
            "{name} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]",
            record.code, record.flags, record.number_parameters, record.module, record.function
        );
        assert_eq!(actual, expected, "live Wine row for {name}");
    }
}
