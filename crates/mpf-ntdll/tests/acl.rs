//! Tests for ACL helpers from Wine `dlls/ntdll/sec.c`.

use mpf_ntdll::acl::{
    rtl_add_access_allowed_ace, rtl_add_access_allowed_ace_ex, rtl_add_access_allowed_object_ace,
    rtl_add_access_denied_ace, rtl_add_access_denied_ace_ex, rtl_add_access_denied_object_ace,
    rtl_add_ace, rtl_add_audit_access_ace, rtl_add_audit_access_ace_ex,
    rtl_add_audit_access_object_ace, rtl_add_mandatory_ace, rtl_add_process_trust_label_ace,
    rtl_create_acl, rtl_default_np_acl, rtl_delete_ace, rtl_first_free_ace, rtl_get_ace,
    rtl_query_information_acl, rtl_set_information_acl, rtl_valid_acl, DeleteAceResult,
    FirstFreeAceResult, GetAceResult,
};
use mpf_ntdll::ntstatus::{
    STATUS_ALLOTTED_SPACE_EXCEEDED, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_ACL,
    STATUS_INVALID_PARAMETER, STATUS_INVALID_SID, STATUS_NOT_IMPLEMENTED, STATUS_REVISION_MISMATCH,
    STATUS_SUCCESS,
};

const ACL_HEADER_SIZE: usize = 8;

fn acl_bytes(storage_size: usize, declared_size: u16, ace_count: u16) -> Vec<u8> {
    assert!(
        storage_size >= ACL_HEADER_SIZE,
        "test ACL storage must contain the fixed header"
    );
    let mut bytes = vec![0; storage_size];
    bytes[0] = 2;
    bytes[2..4].copy_from_slice(&declared_size.to_le_bytes());
    bytes[4..6].copy_from_slice(&ace_count.to_le_bytes());
    bytes
}

fn set_ace_size(acl: &mut [u8], ace_offset: usize, ace_size: u16) {
    let size_start = ace_offset + 2;
    acl[size_start..size_start + 2].copy_from_slice(&ace_size.to_le_bytes());
}

fn valid_sid(sub_authorities: &[u32]) -> Vec<u8> {
    let mut sid = Vec::with_capacity(8 + 4 * sub_authorities.len());
    sid.push(1);
    sid.push(u8::try_from(sub_authorities.len()).expect("test SID count fits in one byte"));
    sid.extend_from_slice(&[0, 0, 0, 0, 0, 5]);
    for sub_authority in sub_authorities {
        sid.extend_from_slice(&sub_authority.to_le_bytes());
    }
    sid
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

#[test]
fn rtl_create_acl_initializes_only_the_acl_header() {
    let mut acl = [0xAA; 16];
    assert_eq!(
        rtl_create_acl(&mut acl, 16, 2),
        STATUS_SUCCESS,
        "a valid revision and size should initialize the ACL"
    );
    assert_eq!(
        &acl[..ACL_HEADER_SIZE],
        &[2, 0, 16, 0, 0, 0, 0, 0],
        "RtlCreateAcl should zero the fixed header and store its revision and size"
    );
    assert_eq!(
        &acl[ACL_HEADER_SIZE..],
        &[0xAA; 8],
        "bytes after the fixed ACL header should remain unchanged"
    );
}

#[test]
fn rtl_create_acl_accepts_each_supported_revision() {
    for (revision, expected_byte) in [(2, 2), (3, 3), (4, 4)] {
        let mut acl = [0xAA; ACL_HEADER_SIZE];
        assert_eq!(
            rtl_create_acl(&mut acl, 8, revision),
            STATUS_SUCCESS,
            "ACL revision {revision} should be accepted"
        );
        assert_eq!(
            acl[0], expected_byte,
            "the accepted ACL revision should be stored in the header"
        );
    }
}

#[test]
fn rtl_create_acl_rejects_revisions_outside_wine_range_without_writing() {
    for revision in [1, 5, u32::MAX] {
        let mut acl = [0xAA; ACL_HEADER_SIZE];
        assert_eq!(
            rtl_create_acl(&mut acl, 16, revision),
            STATUS_INVALID_PARAMETER,
            "revision {revision} is outside Wine's supported ACL revision range"
        );
        assert_eq!(
            acl, [0xAA; ACL_HEADER_SIZE],
            "an unsupported revision must not modify the destination"
        );
    }
}

#[test]
fn rtl_create_acl_checks_revision_before_declared_size() {
    let mut acl = [0xAA; ACL_HEADER_SIZE];
    assert_eq!(
        rtl_create_acl(&mut acl, 7, 1),
        STATUS_INVALID_PARAMETER,
        "Wine rejects the revision before checking the too-small size"
    );
    assert_eq!(
        acl, [0xAA; ACL_HEADER_SIZE],
        "invalid revision precedence must leave the destination unchanged"
    );
}

#[test]
fn rtl_create_acl_rejects_declared_sizes_smaller_than_the_header() {
    for size in [0, 7] {
        let mut acl = [0xAA; ACL_HEADER_SIZE];
        assert_eq!(
            rtl_create_acl(&mut acl, size, 2),
            STATUS_BUFFER_TOO_SMALL,
            "declared size {size} cannot contain an ACL header"
        );
        assert_eq!(
            acl, [0xAA; ACL_HEADER_SIZE],
            "a too-small declared size must not modify the destination"
        );
    }
}

#[test]
fn rtl_create_acl_rejects_sizes_above_the_acl_field_limit() {
    let mut acl = [0xAA; ACL_HEADER_SIZE];
    assert_eq!(
        rtl_create_acl(&mut acl, 0x1_0000, 2),
        STATUS_INVALID_PARAMETER,
        "an ACL size above u16::MAX should return STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        acl, [0xAA; ACL_HEADER_SIZE],
        "an oversized ACL must not modify the destination"
    );
}

#[test]
fn rtl_create_acl_returns_buffer_too_small_for_a_slice_shorter_than_the_header() {
    let mut acl = [0xAA; ACL_HEADER_SIZE - 1];
    assert_eq!(
        rtl_create_acl(&mut acl, 8, 2),
        STATUS_BUFFER_TOO_SMALL,
        "a slice shorter than the declared ACL size must be rejected safely"
    );
    assert_eq!(
        acl,
        [0xAA; ACL_HEADER_SIZE - 1],
        "a short destination must remain unchanged"
    );
}

#[test]
fn rtl_create_acl_rejects_a_slice_shorter_than_the_declared_size() {
    let mut acl = [0xAA; ACL_HEADER_SIZE];
    assert_eq!(
        rtl_create_acl(&mut acl, 16, 2),
        STATUS_BUFFER_TOO_SMALL,
        "the slice must contain the full declared ACL allocation"
    );
    assert_eq!(
        acl, [0xAA; ACL_HEADER_SIZE],
        "a slice shorter than the declared size must remain unchanged"
    );
}

#[test]
fn rtl_create_acl_accepts_the_maximum_declared_size() {
    let mut acl = vec![0xAA; usize::from(u16::MAX)];
    assert_eq!(
        rtl_create_acl(&mut acl, u32::from(u16::MAX), 4),
        STATUS_SUCCESS,
        "u16::MAX is the largest ACL size accepted by Wine"
    );
    assert_eq!(
        &acl[2..4],
        &u16::MAX.to_le_bytes(),
        "the maximum declared size should be stored without truncation"
    );
}

#[test]
fn rtl_valid_acl_accepts_an_empty_acl_at_the_header_boundary() {
    let acl = acl_bytes(8, 8, 0);
    assert!(
        rtl_valid_acl(&acl),
        "an empty ACL whose declared size is exactly its header should be valid"
    );
}

#[test]
fn rtl_valid_acl_rejects_unsupported_revisions() {
    for revision in [1, 5] {
        let mut acl = acl_bytes(8, 8, 0);
        acl[0] = revision;
        assert!(
            !rtl_valid_acl(&acl),
            "revision {revision} is outside Wine's supported ACL range"
        );
    }
}

#[test]
fn rtl_valid_acl_rejects_declared_sizes_smaller_than_the_header() {
    let acl = acl_bytes(8, 7, 0);
    assert!(
        !rtl_valid_acl(&acl),
        "the ACL cursor starts beyond a declared size smaller than its header"
    );
}

#[test]
fn rtl_valid_acl_rejects_declared_sizes_larger_than_the_slice() {
    let acl = acl_bytes(8, 16, 0);
    assert!(
        !rtl_valid_acl(&acl),
        "a declared ACL size must fit in the supplied slice"
    );
}

#[test]
fn rtl_valid_acl_accepts_an_ace_cursor_exactly_at_acl_end() {
    let mut acl = acl_bytes(16, 16, 1);
    set_ace_size(&mut acl, 8, 8);
    assert!(
        rtl_valid_acl(&acl),
        "Wine accepts a final ACE cursor exactly at AclSize"
    );
}

#[test]
fn rtl_valid_acl_accepts_a_zero_sized_ace() {
    let acl = acl_bytes(16, 16, 1);
    assert!(
        rtl_valid_acl(&acl),
        "Wine does not validate AceSize as nonzero"
    );
}

#[test]
fn rtl_valid_acl_checks_cursor_greater_than_end_not_greater_or_equal() {
    let mut acl = acl_bytes(12, 8, 1);
    set_ace_size(&mut acl, 8, 0);
    assert!(
        rtl_valid_acl(&acl),
        "Wine permits an ACE cursor equal to AclSize before reading AceSize"
    );
}

#[test]
fn rtl_valid_acl_rejects_a_cursor_past_acl_end() {
    let mut acl = acl_bytes(20, 16, 1);
    set_ace_size(&mut acl, 8, 9);
    assert!(
        !rtl_valid_acl(&acl),
        "an ACE cursor past AclSize must invalidate the ACL"
    );
}

#[test]
fn rtl_valid_acl_rejects_a_truncated_acl_header() {
    let acl = [0; ACL_HEADER_SIZE - 1];
    assert!(
        !rtl_valid_acl(&acl),
        "a truncated ACL header must not be read past the slice"
    );
}

#[test]
fn rtl_valid_acl_rejects_an_unreadable_ace_size_field() {
    let acl = acl_bytes(11, 11, 1);
    assert!(
        !rtl_valid_acl(&acl),
        "a truncated AceSize field must not be read past the slice"
    );
}

#[test]
fn rtl_valid_acl_accepts_counted_zero_sized_ace_at_acl_end() {
    let mut acl = acl_bytes(20, 16, 2);
    set_ace_size(&mut acl, 8, 8);
    assert!(
        rtl_valid_acl(&acl),
        "Wine accepts a counted ACE cursor at AclSize when the trailing AceSize is readable"
    );
}

#[test]
fn rtl_get_ace_returns_the_first_ace_without_reading_its_header() {
    let acl = acl_bytes(8, 8, 1);
    assert_eq!(
        rtl_get_ace(&acl, 0),
        GetAceResult::Succeeded { offset: Some(8) },
        "index zero should return the first ACE position after the ACL header"
    );
}

#[test]
fn rtl_get_ace_rejects_indexes_at_or_above_ace_count() {
    let acl = acl_bytes(8, 8, 1);
    for index in [1, u32::MAX] {
        assert_eq!(
            rtl_get_ace(&acl, index),
            GetAceResult::InvalidIndex,
            "index {index} must return STATUS_INVALID_PARAMETER when AceCount is 1"
        );
    }
}

#[test]
fn rtl_get_ace_walks_prior_ace_sizes() {
    let mut acl = acl_bytes(16, 16, 2);
    set_ace_size(&mut acl, 8, 8);
    assert_eq!(
        rtl_get_ace(&acl, 1),
        GetAceResult::Succeeded { offset: Some(16) },
        "index one should advance by the first ACE's AceSize"
    );
}

#[test]
fn rtl_get_ace_does_not_check_acl_size() {
    let mut acl = acl_bytes(12, 8, 2);
    set_ace_size(&mut acl, 8, 4);
    assert_eq!(
        rtl_get_ace(&acl, 1),
        GetAceResult::Succeeded { offset: Some(12) },
        "Wine walks by AceCount and AceSize without validating AclSize"
    );
}

#[test]
fn rtl_get_ace_preserves_success_when_the_offset_exceeds_the_slice() {
    let mut acl = acl_bytes(12, 12, 2);
    set_ace_size(&mut acl, 8, 5);
    assert_eq!(
        rtl_get_ace(&acl, 1),
        GetAceResult::Succeeded { offset: None },
        "Wine returns STATUS_SUCCESS even when its computed pointer is not representable in the slice"
    );
}

#[test]
fn rtl_get_ace_reuses_zero_sized_ace_offsets() {
    let acl = acl_bytes(12, 12, 2);
    assert_eq!(
        rtl_get_ace(&acl, 1),
        GetAceResult::Succeeded { offset: Some(8) },
        "a zero-sized preceding ACE leaves the cursor at the same offset"
    );
}

#[test]
fn rtl_get_ace_rejects_a_truncated_acl_header_safely() {
    let acl = [0; ACL_HEADER_SIZE - 1];
    assert_eq!(
        rtl_get_ace(&acl, 0),
        GetAceResult::TruncatedInput,
        "a short ACL header must not be read past the input slice"
    );
}

#[test]
fn rtl_get_ace_rejects_a_truncated_preceding_ace_size_safely() {
    let acl = acl_bytes(11, 11, 2);
    assert_eq!(
        rtl_get_ace(&acl, 1),
        GetAceResult::TruncatedInput,
        "a short AceSize field must not be read past the input slice"
    );
}

#[test]
fn rtl_delete_ace_shifts_following_aces_and_decrements_count() {
    let mut acl = acl_bytes(24, 24, 3);
    acl[8..16].fill(0xA1);
    set_ace_size(&mut acl, 8, 8);
    acl[16..20].fill(0xB2);
    set_ace_size(&mut acl, 16, 4);
    acl[20..24].fill(0xC3);
    set_ace_size(&mut acl, 20, 4);

    assert_eq!(
        rtl_delete_ace(&mut acl, 1),
        DeleteAceResult::Deleted,
        "deleting a valid middle ACE should succeed"
    );
    assert_eq!(
        &acl[4..6],
        &[2, 0],
        "deleting one ACE should decrement AceCount"
    );
    assert_eq!(
        &acl[2..4],
        &[24, 0],
        "deleting an ACE should leave AclSize unchanged"
    );
    assert_eq!(
        &acl[16..20],
        &[0xC3, 0xC3, 4, 0],
        "the remaining ACE bytes should move backward over the deleted ACE"
    );
    assert_eq!(
        &acl[20..24],
        &[0xC3, 0xC3, 4, 0],
        "Wine does not clear the bytes left after the shifted ACE data"
    );
}

#[test]
fn rtl_delete_ace_deletes_the_last_ace_without_clearing_its_bytes() {
    let mut acl = acl_bytes(20, 20, 2);
    set_ace_size(&mut acl, 8, 8);
    set_ace_size(&mut acl, 16, 4);
    let last_ace = acl[16..20].to_vec();

    assert_eq!(
        rtl_delete_ace(&mut acl, 1),
        DeleteAceResult::Deleted,
        "deleting the last ACE should succeed without moving a tail"
    );
    assert_eq!(
        &acl[4..6],
        &[1, 0],
        "deleting the last ACE should decrement AceCount"
    );
    assert_eq!(
        &acl[16..20],
        last_ace,
        "bytes belonging to the deleted last ACE should remain untouched"
    );
}

#[test]
fn rtl_delete_ace_preserves_zero_sized_ace_behavior() {
    let mut acl = acl_bytes(12, 12, 2);
    let original_ace_bytes = acl[8..].to_vec();

    assert_eq!(
        rtl_delete_ace(&mut acl, 0),
        DeleteAceResult::Deleted,
        "Wine deletes a zero-sized ACE without rejecting its size"
    );
    assert_eq!(
        &acl[4..6],
        &[1, 0],
        "a zero-sized ACE still decrements AceCount"
    );
    assert_eq!(
        &acl[8..],
        original_ace_bytes,
        "a zero-sized ACE moves no bytes"
    );
}

#[test]
fn rtl_delete_ace_rejects_an_invalid_index_without_mutating_acl() {
    let mut acl = acl_bytes(8, 8, 1);
    let original_acl = acl.clone();

    assert_eq!(
        rtl_delete_ace(&mut acl, 1),
        DeleteAceResult::InvalidIndex,
        "an index at AceCount should map to STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        acl, original_acl,
        "an invalid ACE index must not modify the ACL"
    );
}

#[test]
fn rtl_delete_ace_does_not_validate_acl_size() {
    let mut acl = acl_bytes(12, 8, 1);
    set_ace_size(&mut acl, 8, 4);

    assert_eq!(
        rtl_delete_ace(&mut acl, 0),
        DeleteAceResult::Deleted,
        "Wine deletes by AceCount and AceSize without checking AclSize"
    );
    assert_eq!(
        &acl[4..6],
        &[0, 0],
        "the ACE count should still be decremented"
    );
}

#[test]
fn rtl_delete_ace_rejects_a_truncated_acl_header() {
    let mut acl = [0xAA; ACL_HEADER_SIZE - 1];
    assert_eq!(
        rtl_delete_ace(&mut acl, 0),
        DeleteAceResult::TruncatedInput,
        "a truncated ACL header must not be read past the slice"
    );
    assert_eq!(
        acl,
        [0xAA; ACL_HEADER_SIZE - 1],
        "a truncated ACL header must remain unchanged"
    );
}

#[test]
fn rtl_delete_ace_rejects_a_truncated_target_size_without_mutation() {
    let mut acl = acl_bytes(11, 11, 1);
    let original_acl = acl.clone();

    assert_eq!(
        rtl_delete_ace(&mut acl, 0),
        DeleteAceResult::TruncatedInput,
        "a truncated target AceSize field must be rejected safely"
    );
    assert_eq!(
        acl, original_acl,
        "a truncated target header must not partially mutate the ACL"
    );
}

#[test]
fn rtl_delete_ace_rejects_a_truncated_following_size_without_mutation() {
    let mut acl = acl_bytes(14, 14, 2);
    set_ace_size(&mut acl, 8, 6);
    let original_acl = acl.clone();

    assert_eq!(
        rtl_delete_ace(&mut acl, 0),
        DeleteAceResult::TruncatedInput,
        "a truncated following AceSize field must be rejected safely"
    );
    assert_eq!(
        acl, original_acl,
        "a truncated following ACE must not partially move bytes"
    );
}

#[test]
fn rtl_delete_ace_rejects_a_tail_copy_outside_the_slice_without_mutation() {
    let mut acl = acl_bytes(16, 16, 2);
    set_ace_size(&mut acl, 8, 4);
    set_ace_size(&mut acl, 12, 8);
    let original_acl = acl.clone();

    assert_eq!(
        rtl_delete_ace(&mut acl, 0),
        DeleteAceResult::TruncatedInput,
        "a tail copy that extends past the input slice must be rejected"
    );
    assert_eq!(
        acl, original_acl,
        "an out-of-slice tail must not partially move bytes"
    );
}

#[test]
fn rtl_delete_ace_rejects_a_target_offset_outside_the_slice_without_mutation() {
    let mut acl = acl_bytes(12, 12, 2);
    set_ace_size(&mut acl, 8, u16::MAX);
    let original_acl = acl.clone();

    assert_eq!(
        rtl_delete_ace(&mut acl, 1),
        DeleteAceResult::TruncatedInput,
        "a target offset outside the slice must be rejected safely"
    );
    assert_eq!(
        acl, original_acl,
        "an out-of-slice target must not mutate the ACL"
    );
}

#[test]
fn rtl_add_ace_copies_the_source_and_counts_aces_instead_of_using_the_hint() {
    let mut acl = acl_bytes(16, 16, 0);
    let aces = [0xA1, 0xA2, 4, 0, 0xB1, 0xB2, 4, 0];
    assert_eq!(
        rtl_add_ace(&mut acl, 3, 0, &aces, 8),
        STATUS_SUCCESS,
        "a valid ACE stream that fits the ACL should be appended"
    );
    assert_eq!(
        &acl[8..16],
        &aces,
        "RtlAddAce should copy exactly the requested ACE bytes"
    );
    assert_eq!(
        &acl[4..6],
        &[2, 0],
        "AceCount should be computed from the source ACE sizes, not the count hint"
    );
    assert_eq!(
        acl[0], 3,
        "a greater ACE revision should replace the ACL revision"
    );
}

#[test]
fn rtl_add_ace_rejects_an_invalid_acl_without_mutating_it() {
    let mut acl = acl_bytes(16, 16, 0);
    acl[0] = 1;
    let original_acl = acl.clone();
    let aces = [0, 0, 4, 0];

    assert_eq!(
        rtl_add_ace(&mut acl, 2, 1, &aces, 4),
        STATUS_INVALID_PARAMETER,
        "an invalid destination ACL should return STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        acl, original_acl,
        "an invalid destination ACL must remain unchanged"
    );
}

#[test]
fn rtl_add_ace_rejects_a_first_free_ace_failure() {
    let mut acl = acl_bytes(12, 8, 1);
    set_ace_size(&mut acl, 8, 0);
    let original_acl = acl.clone();
    let aces = [0, 0, 4, 0];

    assert_eq!(
        rtl_add_ace(&mut acl, 2, 1, &aces, 4),
        STATUS_INVALID_PARAMETER,
        "a valid ACL whose first-free search fails should map to STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        acl, original_acl,
        "a failed first-free search must not modify the ACL"
    );
}

#[test]
fn rtl_add_ace_rejects_input_that_exceeds_acl_capacity() {
    let mut acl = acl_bytes(16, 16, 1);
    set_ace_size(&mut acl, 8, 8);
    let original_acl = acl.clone();
    let aces = [0, 0, 4, 0];

    assert_eq!(
        rtl_add_ace(&mut acl, 2, 1, &aces, 4),
        STATUS_INVALID_PARAMETER,
        "the requested ACE bytes must fit after the first free ACE"
    );
    assert_eq!(
        acl, original_acl,
        "an ACL-capacity failure must not modify the destination"
    );
}

#[test]
fn rtl_add_ace_rejects_zero_sized_source_aces_without_hanging() {
    let mut acl = acl_bytes(16, 16, 0);
    let original_acl = acl.clone();
    let aces = [0, 0, 0, 0];

    assert_eq!(
        rtl_add_ace(&mut acl, 2, 1, &aces, 4),
        STATUS_INVALID_PARAMETER,
        "a zero AceSize must be rejected instead of making Wine's loop stall"
    );
    assert_eq!(
        acl, original_acl,
        "a zero-sized source ACE must not modify the destination"
    );
}

#[test]
fn rtl_add_ace_rejects_truncated_source_ace_sizes() {
    let mut acl = acl_bytes(16, 16, 0);
    let original_acl = acl.clone();
    let aces = [0, 0, 4];

    assert_eq!(
        rtl_add_ace(&mut acl, 2, 1, &aces, 3),
        STATUS_INVALID_PARAMETER,
        "an unreadable source AceSize must be rejected safely"
    );
    assert_eq!(
        acl, original_acl,
        "a truncated source ACE must not modify the destination"
    );
}

#[test]
fn rtl_add_ace_rejects_source_shorter_than_the_requested_copy_length() {
    let mut acl = acl_bytes(16, 16, 0);
    let original_acl = acl.clone();
    let aces = [0, 0, 4, 0];

    assert_eq!(
        rtl_add_ace(&mut acl, 2, 1, &aces, 8),
        STATUS_INVALID_PARAMETER,
        "the source slice must contain all requested copy bytes"
    );
    assert_eq!(
        acl, original_acl,
        "a short source slice must not partially update the ACL"
    );
}

#[test]
fn rtl_add_ace_counts_a_partial_final_ace_by_its_size_header() {
    let mut acl = acl_bytes(16, 16, 0);
    let aces = [0xA1, 0xA2, 8, 0];

    assert_eq!(
        rtl_add_ace(&mut acl, 2, 0, &aces, 3),
        STATUS_SUCCESS,
        "Wine counts an ACE whose AceSize advances beyond acelen and copies acelen bytes"
    );
    assert_eq!(
        &acl[8..11],
        &aces[..3],
        "RtlAddAce should copy the requested partial final ACE bytes"
    );
    assert_eq!(
        &acl[4..6],
        &[1, 0],
        "the partial final ACE should count as one ACE"
    );
}

#[test]
fn rtl_add_ace_stores_only_the_low_revision_byte() {
    let mut acl = acl_bytes(12, 12, 0);
    let aces = [0, 0, 4, 0];

    assert_eq!(
        rtl_add_ace(&mut acl, 0x101, 1, &aces, 4),
        STATUS_SUCCESS,
        "Wine does not validate the DWORD revision before storing it as a byte"
    );
    assert_eq!(
        acl[0], 1,
        "the ACL revision assignment should retain the low byte"
    );
}

#[test]
fn rtl_add_ace_wraps_ace_count_to_the_acl_header_width() {
    let mut acl = acl_bytes(usize::from(u16::MAX), u16::MAX, u16::MAX);
    let aces = [0, 0, 4, 0];

    assert_eq!(
        rtl_add_ace(&mut acl, 2, 0, &aces, 4),
        STATUS_SUCCESS,
        "a fitting ACE should be added even when the existing count is u16::MAX"
    );
    assert_eq!(
        &acl[4..6],
        &[0, 0],
        "the DWORD addition should wrap when stored back into the 16-bit AceCount field"
    );
}

#[test]
fn rtl_add_access_allowed_ace_ex_writes_a_windows_layout_ace() {
    let mut acl = acl_bytes(36, 32, 0);
    acl[28..].fill(0xA5);
    let untouched_tail = acl[28..].to_vec();
    let sid = valid_sid(&[0x1234_5678]);

    assert_eq!(
        rtl_add_access_allowed_ace_ex(&mut acl, 3, 0x101, 0x1122_3344, &sid),
        STATUS_SUCCESS,
        "a fitting SID should be appended as an access-allowed ACE"
    );
    assert_eq!(
        acl[0], 3,
        "the ACL revision should be raised to the ACE revision"
    );
    assert_eq!(&acl[4..6], &[1, 0], "AceCount should increase by one");
    assert_eq!(
        &acl[8..28],
        &[0, 1, 20, 0, 0x44, 0x33, 0x22, 0x11, 1, 1, 0, 0, 0, 0, 0, 5, 0x78, 0x56, 0x34, 0x12,],
        "the ACE should contain its type, low flag byte, size, mask, and SID"
    );
    assert_eq!(
        &acl[28..],
        untouched_tail,
        "free ACL bytes and bytes beyond AclSize should remain unchanged"
    );
}

#[test]
fn rtl_add_access_allowed_ace_ex_appends_after_existing_aces_without_downgrading_revision() {
    let mut acl = acl_bytes(48, 48, 0);
    let first_sid = valid_sid(&[1]);
    let second_sid = valid_sid(&[2]);

    assert_eq!(
        rtl_add_access_allowed_ace_ex(&mut acl, 3, 0, 1, &first_sid),
        STATUS_SUCCESS,
        "the first ACE should be appended"
    );
    assert_eq!(
        rtl_add_access_allowed_ace_ex(&mut acl, 2, 0x42, 0xAABB_CCDD, &second_sid),
        STATUS_SUCCESS,
        "the next ACE should be appended at the first free position"
    );
    assert_eq!(
        acl[0], 3,
        "a lower ACE revision should not downgrade the ACL"
    );
    assert_eq!(&acl[4..6], &[2, 0], "both ACEs should be counted");
    assert_eq!(
        &acl[28..48],
        &[0, 0x42, 20, 0, 0xDD, 0xCC, 0xBB, 0xAA, 1, 1, 0, 0, 0, 0, 0, 5, 2, 0, 0, 0,],
        "the second ACE should follow the first without overwriting it"
    );
}

#[test]
fn rtl_add_access_allowed_ace_ex_accepts_zero_revision_and_zero_sub_authorities() {
    let mut acl = acl_bytes(24, 24, 0);
    let sid = valid_sid(&[]);

    assert_eq!(
        rtl_add_access_allowed_ace_ex(&mut acl, 0, 0, 0, &sid),
        STATUS_SUCCESS,
        "Wine accepts an ACE revision below the ACL minimum and a zero-sub-authority SID"
    );
    assert_eq!(acl[0], 2, "the ACL revision should not be lowered");
    assert_eq!(
        &acl[8..24],
        &[0, 0, 16, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 5],
        "the zero-sub-authority SID occupies its eight-byte header"
    );
}

#[test]
fn rtl_add_access_allowed_ace_ex_checks_sid_before_revisions_and_acl() {
    let mut acl = acl_bytes(8, 8, 0);
    acl[0] = 1;
    let original_acl = acl.clone();

    assert_eq!(
        rtl_add_access_allowed_ace_ex(&mut acl, 5, 0, 0, &[0, 0]),
        STATUS_INVALID_SID,
        "Wine validates the SID before checking the unsupported revisions or invalid ACL"
    );
    assert_eq!(acl, original_acl, "a rejected SID must not mutate the ACL");
}

#[test]
fn rtl_add_access_allowed_ace_ex_rejects_revisions_above_the_acl_limit() {
    let sid = valid_sid(&[1]);
    let mut invalid_acl_revision = acl_bytes(16, 16, 0);
    invalid_acl_revision[0] = 5;
    let original_acl_revision = invalid_acl_revision.clone();
    assert_eq!(
        rtl_add_access_allowed_ace_ex(&mut invalid_acl_revision, 2, 0, 0, &sid),
        STATUS_REVISION_MISMATCH,
        "an ACL revision above MAX_ACL_REVISION takes precedence over ACL validation"
    );
    assert_eq!(invalid_acl_revision, original_acl_revision);

    let mut invalid_ace_revision = acl_bytes(16, 16, 0);
    let original_ace_revision = invalid_ace_revision.clone();
    assert_eq!(
        rtl_add_access_allowed_ace_ex(&mut invalid_ace_revision, 5, 0, 0, &sid),
        STATUS_REVISION_MISMATCH,
        "an ACE revision above MAX_ACL_REVISION should be rejected"
    );
    assert_eq!(invalid_ace_revision, original_ace_revision);
}

#[test]
fn rtl_add_access_allowed_ace_ex_rejects_invalid_acls_without_mutation() {
    let mut acl = acl_bytes(16, 16, 0);
    acl[0] = 1;
    let original_acl = acl.clone();
    let sid = valid_sid(&[1]);

    assert_eq!(
        rtl_add_access_allowed_ace_ex(&mut acl, 2, 0, 0, &sid),
        STATUS_INVALID_ACL,
        "an unsupported low ACL revision is reported as an invalid ACL"
    );
    assert_eq!(acl, original_acl, "an invalid ACL must remain unchanged");
}

#[test]
fn rtl_add_access_allowed_ace_ex_reports_acl_capacity_exhaustion() {
    let mut acl = acl_bytes(8, 8, 0);
    let original_acl = acl.clone();
    let sid = valid_sid(&[1]);

    assert_eq!(
        rtl_add_access_allowed_ace_ex(&mut acl, 2, 0, 0, &sid),
        STATUS_ALLOTTED_SPACE_EXCEEDED,
        "a valid ACL without room for the ACE should report allotted-space exhaustion"
    );
    assert_eq!(
        acl, original_acl,
        "a capacity failure must not mutate the ACL"
    );
}

#[test]
fn rtl_add_access_allowed_ace_ex_safely_rejects_truncated_sid_data_after_capacity_check() {
    let truncated_sid = [1, 1];
    let mut acl = acl_bytes(32, 32, 0);
    let original_acl = acl.clone();

    assert_eq!(
        rtl_add_access_allowed_ace_ex(&mut acl, 2, 0, 0, &truncated_sid),
        STATUS_INVALID_SID,
        "a count-declared SID that is truncated must be rejected without writing an ACE"
    );
    assert_eq!(acl, original_acl);

    let mut full_acl = acl_bytes(8, 8, 0);
    let original_full_acl = full_acl.clone();
    assert_eq!(
        rtl_add_access_allowed_ace_ex(&mut full_acl, 2, 0, 0, &truncated_sid),
        STATUS_ALLOTTED_SPACE_EXCEEDED,
        "Wine reports insufficient ACL capacity before it reads the truncated SID body"
    );
    assert_eq!(full_acl, original_full_acl);
}

#[test]
fn rtl_add_access_allowed_ace_ex_wraps_ace_count_to_the_acl_header_width() {
    let mut acl = acl_bytes(usize::from(u16::MAX), u16::MAX, u16::MAX);
    let sid = valid_sid(&[]);

    assert_eq!(
        rtl_add_access_allowed_ace_ex(&mut acl, 2, 0, 0, &sid),
        STATUS_SUCCESS,
        "Wine increments the 16-bit AceCount field with wrapping arithmetic"
    );
    assert_eq!(
        &acl[4..6],
        &[0, 0],
        "AceCount should wrap from u16::MAX to zero"
    );
}

#[test]
fn rtl_add_access_allowed_ace_matches_the_zero_flag_ex_form() {
    let sid = valid_sid(&[0x1020_3040]);
    let mut acl = acl_bytes(32, 32, 0);
    let mut ex_acl = acl_bytes(32, 32, 0);

    assert_eq!(
        rtl_add_access_allowed_ace(&mut acl, 3, 0xAABB_CCDD, &sid),
        STATUS_SUCCESS,
        "the non-extended API should append an access-allowed ACE"
    );
    assert_eq!(
        rtl_add_access_allowed_ace_ex(&mut ex_acl, 3, 0, 0xAABB_CCDD, &sid),
        STATUS_SUCCESS,
        "the Ex API with zero flags should have the same result"
    );
    assert_eq!(
        acl, ex_acl,
        "the base API delegates to the Ex form with zero flags"
    );
    assert_eq!(acl[9], 0, "the ACE flags byte should be zero");
}

#[test]
fn rtl_add_access_denied_ace_ex_writes_an_access_denied_ace() {
    let mut acl = acl_bytes(32, 32, 0);
    let sid = valid_sid(&[0x1234_5678]);

    assert_eq!(
        rtl_add_access_denied_ace_ex(&mut acl, 3, 0x180, 0x0102_0304, &sid),
        STATUS_SUCCESS,
        "a fitting SID should be appended as an access-denied ACE"
    );
    assert_eq!(
        acl[0], 3,
        "the ACL revision should be raised to the ACE revision"
    );
    assert_eq!(&acl[4..6], &[1, 0], "AceCount should increase by one");
    assert_eq!(
        &acl[8..28],
        &[1, 0x80, 20, 0, 4, 3, 2, 1, 1, 1, 0, 0, 0, 0, 0, 5, 0x78, 0x56, 0x34, 0x12],
        "the ACE should use the denied type and low flag byte while preserving mask and SID"
    );
}

#[test]
fn rtl_add_access_denied_ace_matches_the_zero_flag_ex_form() {
    let sid = valid_sid(&[0x1020_3040]);
    let mut acl = acl_bytes(32, 32, 0);
    let mut ex_acl = acl_bytes(32, 32, 0);

    assert_eq!(
        rtl_add_access_denied_ace(&mut acl, 3, 0xAABB_CCDD, &sid),
        STATUS_SUCCESS,
        "the non-extended API should append an access-denied ACE"
    );
    assert_eq!(
        rtl_add_access_denied_ace_ex(&mut ex_acl, 3, 0, 0xAABB_CCDD, &sid),
        STATUS_SUCCESS,
        "the Ex API with zero flags should have the same result"
    );
    assert_eq!(
        acl, ex_acl,
        "the base API delegates to the Ex form with zero flags"
    );
    assert_eq!(acl[8], 1, "the ACE type should be access denied");
    assert_eq!(acl[9], 0, "the ACE flags byte should be zero");
}

#[test]
fn rtl_add_audit_access_ace_ex_combines_success_and_failure_flags() {
    let sid = valid_sid(&[0x1234_5678]);
    let cases = [
        (false, false, 0x01_u8),
        (true, false, 0x41),
        (false, true, 0x81),
        (true, true, 0xC1),
    ];

    for (audit_success, audit_failure, expected_flags) in cases {
        let mut acl = acl_bytes(32, 32, 0);
        assert_eq!(
            rtl_add_audit_access_ace_ex(
                &mut acl,
                3,
                0x101,
                0x0102_0304,
                &sid,
                audit_success,
                audit_failure,
            ),
            STATUS_SUCCESS,
            "a valid audit ACE should be appended"
        );
        assert_eq!(acl[8], 2, "the ACE type should be system-audit");
        assert_eq!(
            acl[9], expected_flags,
            "audit booleans should OR their bits into the low ACE-flags byte"
        );
        assert_eq!(
            &acl[12..16],
            &[4, 3, 2, 1],
            "the access mask should remain unchanged"
        );
    }
}

#[test]
fn rtl_add_audit_access_ace_matches_the_zero_flag_ex_form_with_both_audit_bits() {
    let sid = valid_sid(&[0x1020_3040]);
    let mut acl = acl_bytes(32, 32, 0);
    let mut ex_acl = acl_bytes(32, 32, 0);

    assert_eq!(
        rtl_add_audit_access_ace(&mut acl, 3, 0xAABB_CCDD, &sid, true, true),
        STATUS_SUCCESS,
        "the non-extended API should append an audit ACE"
    );
    assert_eq!(
        rtl_add_audit_access_ace_ex(&mut ex_acl, 3, 0, 0xAABB_CCDD, &sid, true, true,),
        STATUS_SUCCESS,
        "the Ex API with zero initial flags should have the same result"
    );
    assert_eq!(
        acl, ex_acl,
        "the base API should delegate to the Ex form with zero initial flags"
    );
    assert_eq!(acl[8], 2, "the ACE type should be system-audit");
    assert_eq!(
        acl[9], 0xC0,
        "both audit booleans should set their successful and failed access bits"
    );
}

#[test]
fn rtl_add_access_allowed_object_ace_matches_wine_not_implemented_stub() {
    let sid = valid_sid(&[0x1020_3040]);
    let object_type_guid = [0xA5; 16];
    let inherited_object_type_guid = [0x5A; 16];
    let mut valid_acl = acl_bytes(32, 32, 0);
    let original_valid_acl = valid_acl.clone();

    assert_eq!(
        rtl_add_access_allowed_object_ace(
            &mut valid_acl,
            3,
            0x40,
            0xAABB_CCDD,
            Some(&object_type_guid),
            Some(&inherited_object_type_guid),
            &sid,
        ),
        STATUS_NOT_IMPLEMENTED,
        "Wine's object-ACE export remains an unconditional not-implemented stub"
    );
    assert_eq!(
        valid_acl, original_valid_acl,
        "the stub should leave even a valid ACL unchanged"
    );

    let mut invalid_acl = acl_bytes(8, 8, 0);
    invalid_acl[0] = 1;
    let original_invalid_acl = invalid_acl.clone();
    assert_eq!(
        rtl_add_access_allowed_object_ace(&mut invalid_acl, 5, 0, 0, None, None, &[],),
        STATUS_NOT_IMPLEMENTED,
        "Wine's stub does not validate the ACL, GUIDs, SID, or revision"
    );
    assert_eq!(
        invalid_acl, original_invalid_acl,
        "the stub should not mutate an invalid ACL either"
    );
}

#[test]
fn rtl_add_access_denied_object_ace_matches_wine_not_implemented_stub() {
    let sid = valid_sid(&[0x1020_3040]);
    let object_type_guid = [0xA5; 16];
    let inherited_object_type_guid = [0x5A; 16];
    let mut valid_acl = acl_bytes(32, 32, 0);
    let original_valid_acl = valid_acl.clone();

    assert_eq!(
        rtl_add_access_denied_object_ace(
            &mut valid_acl,
            3,
            0x40,
            0xAABB_CCDD,
            Some(&object_type_guid),
            Some(&inherited_object_type_guid),
            &sid,
        ),
        STATUS_NOT_IMPLEMENTED,
        "Wine's denied object-ACE export remains an unconditional not-implemented stub"
    );
    assert_eq!(
        valid_acl, original_valid_acl,
        "the stub should leave even a valid ACL unchanged"
    );

    let mut invalid_acl = acl_bytes(8, 8, 0);
    invalid_acl[0] = 1;
    let original_invalid_acl = invalid_acl.clone();
    assert_eq!(
        rtl_add_access_denied_object_ace(&mut invalid_acl, 5, 0, 0, None, None, &[],),
        STATUS_NOT_IMPLEMENTED,
        "Wine's stub does not validate the ACL, GUIDs, SID, or revision"
    );
    assert_eq!(
        invalid_acl, original_invalid_acl,
        "the stub should not mutate an invalid ACL either"
    );
}

#[test]
fn rtl_add_audit_access_object_ace_matches_wine_not_implemented_stub() {
    let sid = valid_sid(&[0x1020_3040]);
    let object_type_guid = [0xA5; 16];
    let inherited_object_type_guid = [0x5A; 16];
    let mut valid_acl = acl_bytes(32, 32, 0);
    let original_valid_acl = valid_acl.clone();

    assert_eq!(
        rtl_add_audit_access_object_ace(
            &mut valid_acl,
            3,
            0x40,
            0xAABB_CCDD,
            Some(&object_type_guid),
            Some(&inherited_object_type_guid),
            &sid,
            true,
            true,
        ),
        STATUS_NOT_IMPLEMENTED,
        "Wine's audit object-ACE export remains an unconditional not-implemented stub"
    );
    assert_eq!(
        valid_acl, original_valid_acl,
        "the stub should leave even a valid ACL unchanged"
    );

    let mut invalid_acl = acl_bytes(8, 8, 0);
    invalid_acl[0] = 1;
    let original_invalid_acl = invalid_acl.clone();
    assert_eq!(
        rtl_add_audit_access_object_ace(&mut invalid_acl, 5, 0, 0, None, None, &[], false, false,),
        STATUS_NOT_IMPLEMENTED,
        "Wine's stub does not validate the ACL, GUIDs, SID, revision, or audit booleans"
    );
    assert_eq!(
        invalid_acl, original_invalid_acl,
        "the stub should not mutate an invalid ACL either"
    );
}

#[test]
fn rtl_add_mandatory_ace_writes_each_supported_mandatory_flag_value() {
    let sid = valid_sid(&[0x1234_5678]);

    for mandatory_flags in 0..=7_u32 {
        let mut acl = acl_bytes(32, 32, 0);
        assert_eq!(
            rtl_add_mandatory_ace(&mut acl, 3, 0x181, mandatory_flags, 0x11, &sid),
            STATUS_SUCCESS,
            "mandatory mask {mandatory_flags:#x} uses only valid label bits"
        );
        assert_eq!(acl[0], 3, "the ACL revision should rise to three");
        assert_eq!(acl[4..6], [1, 0], "one mandatory ACE should be counted");
        assert_eq!(
            acl[8], 0x11,
            "the ACE type should be system mandatory label"
        );
        assert_eq!(acl[9], 0x81, "the low ACE-flags byte should be preserved");
        assert_eq!(acl[10..12], [20, 0], "the ACE size should include its SID");
        assert_eq!(
            &acl[12..16],
            &mandatory_flags.to_le_bytes(),
            "mandatory flags should be stored in the access-mask field"
        );
        assert_eq!(
            &acl[16..28],
            sid.as_slice(),
            "the SID should follow the access-mask field"
        );
    }
}

#[test]
fn rtl_add_mandatory_ace_rejects_an_unsupported_type_without_mutation() {
    let mut acl = acl_bytes(32, 32, 0);
    let original_acl = acl.clone();
    let sid = valid_sid(&[1]);

    assert_eq!(
        rtl_add_mandatory_ace(&mut acl, 3, 0, 0x1, 0x10, &sid),
        STATUS_INVALID_PARAMETER,
        "only SYSTEM_MANDATORY_LABEL_ACE_TYPE should be accepted"
    );
    assert_eq!(
        acl, original_acl,
        "an unsupported ACE type must not mutate the ACL"
    );
}

#[test]
fn rtl_add_mandatory_ace_rejects_unsupported_flag_bits_without_mutation() {
    let sid = valid_sid(&[1]);

    for mandatory_flags in [0x8, u32::MAX] {
        let mut acl = acl_bytes(32, 32, 0);
        let original_acl = acl.clone();
        assert_eq!(
            rtl_add_mandatory_ace(&mut acl, 3, 0, mandatory_flags, 0x11, &sid),
            STATUS_INVALID_PARAMETER,
            "mandatory mask {mandatory_flags:#x} contains bits outside the valid mask"
        );
        assert_eq!(
            acl, original_acl,
            "invalid mandatory flags must not mutate the ACL"
        );
    }
}

#[test]
fn rtl_add_process_trust_label_ace_writes_supported_mask_boundaries() {
    let sid = valid_sid(&[0x1234_5678]);

    for mask in [0, 1, 0x0080_0000, 0x00ff_ffff] {
        let mut acl = acl_bytes(32, 32, 0);
        assert_eq!(
            rtl_add_process_trust_label_ace(&mut acl, 3, 0x181, &sid, 0x14, mask),
            STATUS_SUCCESS,
            "process-trust mask {mask:#x} is within the valid 24-bit range"
        );
        assert_eq!(acl[0], 3, "the ACL revision should rise to three");
        assert_eq!(acl[4..6], [1, 0], "one process-trust ACE should be counted");
        assert_eq!(acl[8], 0x14, "the ACE type should be process-trust label");
        assert_eq!(acl[9], 0x81, "the low ACE-flags byte should be preserved");
        assert_eq!(acl[10..12], [20, 0], "the ACE size should include its SID");
        assert_eq!(
            &acl[12..16],
            &mask.to_le_bytes(),
            "the process-trust mask should occupy the access-mask field"
        );
        assert_eq!(
            &acl[16..28],
            sid.as_slice(),
            "the SID should follow the access-mask field"
        );
    }
}

#[test]
fn rtl_add_process_trust_label_ace_rejects_an_unsupported_type_without_mutation() {
    let sid = valid_sid(&[1]);
    let mut acl = acl_bytes(32, 32, 0);
    let original_acl = acl.clone();

    assert_eq!(
        rtl_add_process_trust_label_ace(&mut acl, 3, 0, &sid, 0x13, 0x1),
        STATUS_INVALID_PARAMETER,
        "only SYSTEM_PROCESS_TRUST_LABEL_ACE_TYPE should be accepted"
    );
    assert_eq!(
        acl, original_acl,
        "an unsupported process-trust ACE type must not mutate the ACL"
    );
}

#[test]
fn rtl_add_process_trust_label_ace_rejects_mask_bits_above_bit_23_without_mutation() {
    let sid = valid_sid(&[1]);

    for mask in [0x0100_0000, u32::MAX] {
        let mut acl = acl_bytes(32, 32, 0);
        let original_acl = acl.clone();
        assert_eq!(
            rtl_add_process_trust_label_ace(&mut acl, 3, 0, &sid, 0x14, mask),
            STATUS_INVALID_PARAMETER,
            "process-trust mask {mask:#x} exceeds the 24-bit valid mask"
        );
        assert_eq!(
            acl, original_acl,
            "an unsupported process-trust mask must not mutate the ACL"
        );
    }
}

#[test]
fn rtl_query_information_acl_writes_revision_as_a_dword_and_preserves_the_tail() {
    let mut acl = acl_bytes(8, 8, 0);
    acl[0] = 1;
    let mut information = [0xAA; 8];

    assert_eq!(
        rtl_query_information_acl(&acl, &mut information, 1),
        STATUS_SUCCESS,
        "Wine returns the ACL revision without validating its value"
    );
    assert_eq!(
        &information[..4],
        &1_u32.to_le_bytes(),
        "AclRevisionInformation contains a 32-bit revision"
    );
    assert_eq!(
        &information[4..],
        &[0xAA; 4],
        "bytes beyond ACL_REVISION_INFORMATION should remain unchanged"
    );
}

#[test]
fn rtl_query_information_acl_reports_ace_count_bytes_in_use_and_free_space() {
    let mut acl = acl_bytes(32, 32, 1);
    set_ace_size(&mut acl, 8, 20);
    let mut information = [0xAA; 16];

    assert_eq!(
        rtl_query_information_acl(&acl, &mut information, 2),
        STATUS_SUCCESS,
        "size information should be returned for the counted ACE"
    );
    assert_eq!(
        &information[..12],
        &[1, 0, 0, 0, 28, 0, 0, 0, 4, 0, 0, 0],
        "AclSizeInformation contains count, bytes used, and bytes free as DWORDs"
    );
    assert_eq!(
        &information[12..],
        &[0xAA; 4],
        "bytes beyond ACL_SIZE_INFORMATION should remain unchanged"
    );
}

#[test]
fn rtl_query_information_acl_clamps_bytes_in_use_to_declared_acl_size() {
    let mut acl = acl_bytes(32, 16, 1);
    acl[0] = 1;
    set_ace_size(&mut acl, 8, 20);
    let mut information = [0; 12];

    assert_eq!(
        rtl_query_information_acl(&acl, &mut information, 2),
        STATUS_SUCCESS,
        "Wine does not reject an invalid revision or an ACE extending past AclSize"
    );
    assert_eq!(
        information,
        [1, 0, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0],
        "bytes in use should clamp to AclSize and bytes free should be zero"
    );
}

#[test]
fn rtl_query_information_acl_rejects_unknown_classes_and_short_output_without_writing() {
    let acl = acl_bytes(8, 8, 0);

    for (information_class, output_size) in [(1, 3), (2, 11)] {
        let mut information = vec![0xAA; output_size];
        let original_information = information.clone();
        assert_eq!(
            rtl_query_information_acl(&acl, &mut information, information_class),
            STATUS_INVALID_PARAMETER,
            "class {information_class} needs a larger output structure"
        );
        assert_eq!(information, original_information);
    }

    for information_class in [0, 3, u32::MAX] {
        let mut information = [0xAA; 12];
        assert_eq!(
            rtl_query_information_acl(&[], &mut information, information_class),
            STATUS_INVALID_PARAMETER,
            "unknown class {information_class} should be rejected before reading the ACL"
        );
        assert_eq!(information, [0xAA; 12]);
    }
}

#[test]
fn rtl_query_information_acl_rejects_truncated_acl_data_without_writing() {
    let mut revision_information = [0xAA; 4];
    assert_eq!(
        rtl_query_information_acl(&[], &mut revision_information, 1),
        STATUS_INVALID_ACL,
        "revision information needs the ACL revision byte"
    );
    assert_eq!(revision_information, [0xAA; 4]);

    let mut size_information = [0xAA; 12];
    assert_eq!(
        rtl_query_information_acl(&[0; 7], &mut size_information, 2),
        STATUS_INVALID_ACL,
        "size information needs the complete ACL header"
    );
    assert_eq!(size_information, [0xAA; 12]);

    let truncated_ace = acl_bytes(11, 11, 1);
    assert_eq!(
        rtl_query_information_acl(&truncated_ace, &mut size_information, 2),
        STATUS_INVALID_ACL,
        "size information needs every counted AceSize field"
    );
    assert_eq!(size_information, [0xAA; 12]);
}

#[test]
fn rtl_default_np_acl_returns_success_and_clears_the_acl_output() {
    let mut acl = Some(vec![0xAA; ACL_HEADER_SIZE]);

    assert_eq!(
        rtl_default_np_acl(&mut acl),
        STATUS_SUCCESS,
        "Wine's default named-pipe ACL stub returns success"
    );
    assert_eq!(acl, None, "Wine's stub writes a null ACL output pointer");
}

#[test]
fn rtl_set_information_acl_matches_wine_stub_without_mutating_the_acl() {
    let mut acl = acl_bytes(16, 16, 0);
    let original_acl = acl.clone();
    let information = [0xAA; 4];

    assert_eq!(
        rtl_set_information_acl(&mut acl, &information, 1),
        STATUS_NOT_IMPLEMENTED,
        "Wine's generated RtlSetInformationAcl stub always returns not implemented"
    );
    assert_eq!(acl, original_acl, "the stub should not modify the ACL");

    let mut invalid_acl = [0xAA; ACL_HEADER_SIZE - 1];
    let original_invalid_acl = invalid_acl;
    assert_eq!(
        rtl_set_information_acl(&mut invalid_acl, &[], u32::MAX),
        STATUS_NOT_IMPLEMENTED,
        "the stub does not validate the ACL, buffer, or information class"
    );
    assert_eq!(
        invalid_acl, original_invalid_acl,
        "the stub should not modify a truncated ACL either"
    );
}
