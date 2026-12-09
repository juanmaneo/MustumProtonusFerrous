//! Conformance tests for `RtlFirstFreeAce` in `dlls/ntdll/tests/rtl.c`.

use mpf_ntdll::acl::{rtl_first_free_ace, FirstFreeAceResult};

const ACL_HEADER_SIZE: usize = 8;

fn acl_bytes(storage_size: usize, declared_size: u16, ace_count: u16) -> Vec<u8> {
    assert!(storage_size >= ACL_HEADER_SIZE);
    let mut bytes = vec![0; storage_size];
    bytes[2..4].copy_from_slice(&declared_size.to_le_bytes());
    bytes[4..6].copy_from_slice(&ace_count.to_le_bytes());
    bytes
}

fn set_ace_size(acl: &mut [u8], ace_offset: usize, ace_size: u16) {
    let size_start = ace_offset + 2;
    acl[size_start..size_start + 2].copy_from_slice(&ace_size.to_le_bytes());
}

#[test]
fn rtl_first_free_ace_matches_wine_zero_ace_cases() {
    let full_acl = acl_bytes(8, 8, 0);
    assert_eq!(
        rtl_first_free_ace(&full_acl),
        FirstFreeAceResult::Succeeded { offset: Some(8) },
        "an empty ACL with its full header size should return the first ACE position"
    );

    let undersized_acl = acl_bytes(8, 7, 0);
    assert_eq!(
        rtl_first_free_ace(&undersized_acl),
        FirstFreeAceResult::Succeeded { offset: None },
        "Wine returns TRUE but leaves the output null when an empty ACL is smaller than its header"
    );
}

#[test]
fn rtl_first_free_ace_preserves_zero_sized_ace_behavior() {
    let acl = acl_bytes(20, 20, 1);
    assert_eq!(
        rtl_first_free_ace(&acl),
        FirstFreeAceResult::Succeeded { offset: Some(8) },
        "Wine does not reject a zero-sized ACE and leaves the cursor at its original position"
    );
}

#[test]
fn rtl_first_free_ace_fails_when_a_counted_ace_starts_at_or_past_acl_end() {
    for declared_size in [7, 8] {
        let acl = acl_bytes(20, declared_size, 1);
        assert_eq!(
            rtl_first_free_ace(&acl),
            FirstFreeAceResult::Failed,
            "an ACE beginning at offset 8 must fail when AclSize is {declared_size}"
        );
    }
}

#[test]
fn rtl_first_free_ace_accepts_cursor_exactly_at_acl_end() {
    let mut acl = acl_bytes(16, 16, 1);
    set_ace_size(&mut acl, 8, 8);
    assert_eq!(
        rtl_first_free_ace(&acl),
        FirstFreeAceResult::Succeeded { offset: Some(16) },
        "a cursor equal to AclSize should be returned as the first free ACE position"
    );
}

#[test]
fn rtl_first_free_ace_returns_true_with_null_output_when_cursor_passes_acl_end() {
    let mut acl = acl_bytes(20, 16, 1);
    set_ace_size(&mut acl, 8, 9);
    assert_eq!(
        rtl_first_free_ace(&acl),
        FirstFreeAceResult::Succeeded { offset: None },
        "Wine returns TRUE but leaves the output null when the final cursor exceeds AclSize"
    );
}

#[test]
fn rtl_first_free_ace_fails_when_the_next_ace_starts_at_acl_end() {
    let mut acl = acl_bytes(16, 16, 2);
    set_ace_size(&mut acl, 8, 8);
    assert_eq!(
        rtl_first_free_ace(&acl),
        FirstFreeAceResult::Failed,
        "a counted ACE may not begin at AclSize, even when the preceding ACE ends there"
    );
}

#[test]
fn rtl_first_free_ace_rejects_a_truncated_acl_header() {
    let acl = [0; ACL_HEADER_SIZE - 1];
    assert_eq!(
        rtl_first_free_ace(&acl),
        FirstFreeAceResult::Failed,
        "a truncated ACL header must not be read past the input slice"
    );
}

#[test]
fn rtl_first_free_ace_rejects_a_truncated_ace_size_field() {
    let acl = acl_bytes(11, 16, 1);
    assert_eq!(
        rtl_first_free_ace(&acl),
        FirstFreeAceResult::Failed,
        "an incomplete AceSize field must not be read past the input slice"
    );
}

#[test]
fn rtl_first_free_ace_does_not_return_offsets_past_the_input_slice() {
    let mut acl = acl_bytes(12, 16, 1);
    set_ace_size(&mut acl, 8, 5);
    assert_eq!(
        rtl_first_free_ace(&acl),
        FirstFreeAceResult::Succeeded { offset: None },
        "the Windows return value is preserved while an out-of-slice pointer is withheld"
    );
}
