//! Public conformance tests for `RtlMakeSelfRelativeSD`.

use mpf_ntdll::ntstatus::{
    STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_PARAMETER, STATUS_INVALID_SECURITY_DESCR,
    STATUS_SUCCESS,
};
use mpf_ntdll::security::{
    rtl_make_self_relative_security_descriptor, AbsoluteSecurityDescriptorData,
    SelfRelativeSecurityDescriptorSource, SECURITY_DESCRIPTOR_REVISION, SE_DACL_PRESENT,
    SE_SACL_PRESENT, SE_SELF_RELATIVE,
};

const RELATIVE_HEADER_SIZE: usize = 20;

fn empty_absolute_data(control: u16) -> AbsoluteSecurityDescriptorData<'static> {
    AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0x5A,
        control,
        owner: None,
        group: None,
        sacl: None,
        dacl: None,
    }
}

fn relative_descriptor_header(
    revision: u8,
    sbz1: u8,
    control: u16,
    offsets: [u32; 4],
) -> [u8; RELATIVE_HEADER_SIZE] {
    let [owner_offset, group_offset, sacl_offset, dacl_offset] = offsets;
    let mut header_bytes = [0; RELATIVE_HEADER_SIZE];
    header_bytes[0] = revision;
    header_bytes[1] = sbz1;
    header_bytes[2..4].copy_from_slice(&control.to_le_bytes());
    header_bytes[4..8].copy_from_slice(&owner_offset.to_le_bytes());
    header_bytes[8..12].copy_from_slice(&group_offset.to_le_bytes());
    header_bytes[12..16].copy_from_slice(&sacl_offset.to_le_bytes());
    header_bytes[16..20].copy_from_slice(&dacl_offset.to_le_bytes());
    header_bytes
}

fn assert_invalid_source_is_atomic(source: SelfRelativeSecurityDescriptorSource<'_>) {
    let mut destination = [0xA5; 64];
    let original_destination = destination;
    let mut buffer_length = 64;

    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            Some(source),
            Some(&mut destination),
            Some(&mut buffer_length)
        ),
        STATUS_INVALID_SECURITY_DESCR,
        "malformed descriptor backing should return STATUS_INVALID_SECURITY_DESCR"
    );
    assert_eq!(
        destination, original_destination,
        "invalid descriptor input should leave the output bytes unchanged"
    );
    assert_eq!(
        buffer_length, 64,
        "invalid descriptor input should leave the supplied length unchanged"
    );
}

#[test]
fn rtl_make_self_relative_sd_reports_required_size_before_null_destination() {
    let absolute_data = empty_absolute_data(0);
    let mut buffer_length = 0;

    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            Some(SelfRelativeSecurityDescriptorSource::Absolute(
                absolute_data
            )),
            None,
            Some(&mut buffer_length)
        ),
        STATUS_BUFFER_TOO_SMALL,
        "the empty descriptor size query should report STATUS_BUFFER_TOO_SMALL"
    );
    assert_eq!(
        buffer_length, 20,
        "the size query should report the 20-byte relative descriptor header"
    );
}

#[test]
fn rtl_make_self_relative_sd_rejects_null_source_or_length_without_writes() {
    let absolute_data = empty_absolute_data(0);
    let mut destination = [0xA5; RELATIVE_HEADER_SIZE];
    let original_destination = destination;
    let mut buffer_length = 20;

    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            None,
            Some(&mut destination),
            Some(&mut buffer_length)
        ),
        STATUS_INVALID_PARAMETER,
        "a null source descriptor should return STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        destination, original_destination,
        "a null source descriptor should not write to the destination"
    );
    assert_eq!(
        buffer_length, 20,
        "a null source descriptor should not change the supplied length"
    );

    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            Some(SelfRelativeSecurityDescriptorSource::Absolute(
                absolute_data
            )),
            Some(&mut destination),
            None
        ),
        STATUS_INVALID_PARAMETER,
        "a null length pointer should return STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        destination, original_destination,
        "a null length pointer should not write to the destination"
    );
}

#[test]
fn rtl_make_self_relative_sd_writes_header_and_preserves_slack_and_length() {
    let absolute_data = empty_absolute_data(0x0100);
    let mut destination = [0xA5; RELATIVE_HEADER_SIZE + 4];
    let mut buffer_length = 24;
    let expected_header =
        relative_descriptor_header(SECURITY_DESCRIPTOR_REVISION, 0x5A, 0x8100, [0, 0, 0, 0]);

    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            Some(SelfRelativeSecurityDescriptorSource::Absolute(
                absolute_data
            )),
            Some(&mut destination),
            Some(&mut buffer_length)
        ),
        STATUS_SUCCESS,
        "a sufficiently sized output should convert the absolute header"
    );
    assert_eq!(
        &destination[..RELATIVE_HEADER_SIZE],
        &expected_header,
        "conversion should preserve the header and set SE_SELF_RELATIVE"
    );
    assert_eq!(
        &destination[RELATIVE_HEADER_SIZE..],
        &[0xA5; 4],
        "conversion should not clear bytes past the descriptor"
    );
    assert_eq!(
        buffer_length, 24,
        "successful conversion should preserve the caller's capacity"
    );
}

#[test]
fn rtl_make_self_relative_sd_short_capacity_updates_length_without_writing() {
    let absolute_data = empty_absolute_data(0);
    let mut destination = [0xA5; RELATIVE_HEADER_SIZE];
    let original_destination = destination;
    let mut buffer_length = 19;

    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            Some(SelfRelativeSecurityDescriptorSource::Absolute(
                absolute_data
            )),
            Some(&mut destination),
            Some(&mut buffer_length)
        ),
        STATUS_BUFFER_TOO_SMALL,
        "a short capacity should return STATUS_BUFFER_TOO_SMALL"
    );
    assert_eq!(
        buffer_length, 20,
        "a short capacity should be replaced by the required size"
    );
    assert_eq!(
        destination, original_destination,
        "a short capacity should not modify the destination"
    );
}

#[test]
fn rtl_make_self_relative_sd_rejects_null_or_short_output_storage() {
    let absolute_data = empty_absolute_data(0);
    let mut buffer_length = 20;

    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            Some(SelfRelativeSecurityDescriptorSource::Absolute(
                absolute_data
            )),
            None,
            Some(&mut buffer_length)
        ),
        STATUS_INVALID_PARAMETER,
        "a null destination with sufficient capacity should return STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        buffer_length, 20,
        "a null destination with sufficient capacity should preserve the length"
    );

    let mut short_destination = [0xA5; RELATIVE_HEADER_SIZE - 1];
    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            Some(SelfRelativeSecurityDescriptorSource::Absolute(
                absolute_data
            )),
            Some(&mut short_destination),
            Some(&mut buffer_length)
        ),
        STATUS_BUFFER_TOO_SMALL,
        "a short safe backing slice should return STATUS_BUFFER_TOO_SMALL"
    );
    assert_eq!(
        buffer_length, 20,
        "a short safe backing slice should report the required size"
    );
    assert_eq!(
        short_destination,
        [0xA5; RELATIVE_HEADER_SIZE - 1],
        "a short safe backing slice should remain unchanged"
    );
}

#[test]
fn rtl_make_self_relative_sd_packs_absolute_components_in_wine_order() {
    let owner_sid = [1, 1, 0, 0, 0, 0, 0, 5, 1, 0, 0, 0];
    let group_sid = [1, 0, 0, 0, 0, 0, 0, 5];
    let sacl = [2, 0, 8, 0, 0, 0, 0, 0];
    let dacl = [2, 0, 8, 0, 0, 0, 0, 0];
    let control = SE_SACL_PRESENT | SE_DACL_PRESENT | 0x0100;
    let absolute_data = AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0x5A,
        control,
        owner: Some(&owner_sid),
        group: Some(&group_sid),
        sacl: Some(&sacl),
        dacl: Some(&dacl),
    };
    let mut destination = [0xA5; 60];
    let mut buffer_length = 60;
    let expected_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0x5A,
        control | SE_SELF_RELATIVE,
        [20, 32, 40, 48],
    );

    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            Some(SelfRelativeSecurityDescriptorSource::Absolute(
                absolute_data
            )),
            Some(&mut destination),
            Some(&mut buffer_length)
        ),
        STATUS_SUCCESS,
        "valid SID and ACL components should be packed successfully"
    );
    assert_eq!(
        &destination[..RELATIVE_HEADER_SIZE],
        &expected_header,
        "relative offsets should follow owner, group, SACL, then DACL order"
    );
    assert_eq!(
        &destination[20..32],
        &owner_sid,
        "the owner SID should immediately follow the relative header"
    );
    assert_eq!(
        &destination[32..40],
        &group_sid,
        "the group SID should follow the owner SID"
    );
    assert_eq!(
        &destination[40..48],
        &sacl,
        "the SACL should follow both SIDs"
    );
    assert_eq!(
        &destination[48..56],
        &dacl,
        "the DACL should follow the SACL"
    );
    assert_eq!(
        &destination[56..],
        &[0xA5; 4],
        "packing should not modify output slack"
    );
    assert_eq!(
        buffer_length, 60,
        "successful packing should preserve the caller's capacity"
    );
}

#[test]
fn rtl_make_self_relative_sd_copies_relative_bytes_without_normalizing_them() {
    let owner_sid = [1, 1, 0, 0, 0, 0, 0, 5, 1, 0, 0, 0];
    let group_sid = [1, 0, 0, 0, 0, 0, 0, 5];
    let sacl = [2, 0, 8, 0, 0, 0, 0, 0];
    let dacl = [2, 0, 8, 0, 0, 0, 0, 0];
    let relative_header = relative_descriptor_header(
        2,
        0x6D,
        SE_SELF_RELATIVE | SE_SACL_PRESENT | SE_DACL_PRESENT,
        [20, 32, 40, 48],
    );
    let mut relative_bytes = relative_header.to_vec();
    relative_bytes.extend_from_slice(&owner_sid);
    relative_bytes.extend_from_slice(&group_sid);
    relative_bytes.extend_from_slice(&sacl);
    relative_bytes.extend_from_slice(&dacl);
    let mut destination = [0xA5; 60];
    let mut buffer_length = 60;

    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            Some(SelfRelativeSecurityDescriptorSource::Relative(
                &relative_bytes
            )),
            Some(&mut destination),
            Some(&mut buffer_length)
        ),
        STATUS_SUCCESS,
        "a backed self-relative descriptor should be copied successfully"
    );
    assert_eq!(
        &destination[..56],
        &relative_bytes,
        "the relative path should copy the computed prefix without changing its header"
    );
    assert_eq!(
        &destination[56..],
        &[0xA5; 4],
        "the relative path should leave bytes beyond the computed prefix unchanged"
    );
    assert_eq!(
        buffer_length, 60,
        "successful relative copying should preserve the caller's capacity"
    );
}

#[test]
fn rtl_make_self_relative_sd_ignores_unpresent_relative_acl_offsets_for_length() {
    let relative_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [0, 0, 0, 20],
    );
    let mut destination = [0xA5; RELATIVE_HEADER_SIZE];
    let mut buffer_length = 20;

    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            Some(SelfRelativeSecurityDescriptorSource::Relative(
                &relative_header
            )),
            Some(&mut destination),
            Some(&mut buffer_length)
        ),
        STATUS_SUCCESS,
        "an ACL offset without its PRESENT bit should not be dereferenced"
    );
    assert_eq!(
        destination, relative_header,
        "the raw relative header should be copied unchanged"
    );
}

#[test]
fn rtl_make_self_relative_sd_accepts_present_relative_acls_with_zero_offsets() {
    let relative_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE | SE_SACL_PRESENT | SE_DACL_PRESENT,
        [0, 0, 0, 0],
    );
    let mut destination = [0xA5; RELATIVE_HEADER_SIZE];
    let mut buffer_length = 20;

    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            Some(SelfRelativeSecurityDescriptorSource::Relative(
                &relative_header
            )),
            Some(&mut destination),
            Some(&mut buffer_length)
        ),
        STATUS_SUCCESS,
        "present relative ACLs with null offsets should not contribute component bytes"
    );
    assert_eq!(
        destination, relative_header,
        "null ACL offsets should be preserved in the copied relative header"
    );
}

#[test]
fn rtl_make_self_relative_sd_rejects_malformed_absolute_components_atomically() {
    let truncated_sid = [1];
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Absolute(
        AbsoluteSecurityDescriptorData {
            owner: Some(&truncated_sid),
            ..empty_absolute_data(0)
        },
    ));

    let short_sid = [1, 1, 0, 0, 0, 0, 0, 5];
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Absolute(
        AbsoluteSecurityDescriptorData {
            owner: Some(&short_sid),
            ..empty_absolute_data(0)
        },
    ));
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Absolute(
        AbsoluteSecurityDescriptorData {
            group: Some(&short_sid),
            ..empty_absolute_data(0)
        },
    ));

    let short_acl_header = [2, 0];
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Absolute(
        AbsoluteSecurityDescriptorData {
            sacl: Some(&short_acl_header),
            ..empty_absolute_data(SE_SACL_PRESENT)
        },
    ));

    let short_acl = [2, 0, 8, 0];
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Absolute(
        AbsoluteSecurityDescriptorData {
            dacl: Some(&short_acl),
            ..empty_absolute_data(SE_DACL_PRESENT)
        },
    ));

    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Absolute(
        empty_absolute_data(SE_SELF_RELATIVE),
    ));
}

#[test]
fn rtl_make_self_relative_sd_copies_nonnull_acls_without_present_flags() {
    let acl = [2, 0, 8, 0, 0, 0, 0, 0];
    let absolute_data = AbsoluteSecurityDescriptorData {
        sacl: Some(&acl),
        dacl: Some(&acl),
        ..empty_absolute_data(0)
    };
    let mut output_bytes = [0xA5; RELATIVE_HEADER_SIZE + 2 * 8];
    let mut buffer_length = 20;

    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            Some(SelfRelativeSecurityDescriptorSource::Absolute(
                absolute_data
            )),
            Some(&mut output_bytes),
            Some(&mut buffer_length)
        ),
        STATUS_SUCCESS,
        "Wine copies non-null ACL pointers even when their PRESENT flags are clear"
    );
    assert_eq!(
        buffer_length, 20,
        "Wine leaves the input length at its ACL-omitting size on success"
    );
    assert_eq!(
        &output_bytes[2..4],
        &SE_SELF_RELATIVE.to_le_bytes(),
        "the relative header should keep both PRESENT bits clear"
    );
    assert_eq!(
        &output_bytes[12..16],
        &20_u32.to_le_bytes(),
        "the SACL offset should follow the relative header"
    );
    assert_eq!(
        &output_bytes[16..20],
        &28_u32.to_le_bytes(),
        "the DACL offset should follow the copied SACL"
    );
    assert_eq!(
        &output_bytes[20..28],
        &acl,
        "the non-present SACL pointer should still be copied"
    );
    assert_eq!(
        &output_bytes[28..36],
        &acl,
        "the non-present DACL pointer should still be copied"
    );
}

#[test]
fn rtl_make_self_relative_sd_requires_safe_backing_for_nonpresent_acl_copy() {
    let acl = [2, 0, 8, 0, 0, 0, 0, 0];
    let absolute_data = AbsoluteSecurityDescriptorData {
        dacl: Some(&acl),
        ..empty_absolute_data(0)
    };
    let mut output_bytes = [0xA5; RELATIVE_HEADER_SIZE];
    let unchanged_output = output_bytes;
    let mut buffer_length = 20;

    assert_eq!(
        rtl_make_self_relative_security_descriptor(
            Some(SelfRelativeSecurityDescriptorSource::Absolute(
                absolute_data
            )),
            Some(&mut output_bytes),
            Some(&mut buffer_length)
        ),
        STATUS_BUFFER_TOO_SMALL,
        "the safe model should reject an output slice too short for Wine's extra ACL copy"
    );
    assert_eq!(
        buffer_length, 28,
        "the safe output length should include the non-present ACL bytes"
    );
    assert_eq!(
        output_bytes, unchanged_output,
        "a too-short backing slice should remain unchanged"
    );
}

#[test]
fn rtl_make_self_relative_sd_rejects_malformed_relative_components_atomically() {
    let short_header = [0; RELATIVE_HEADER_SIZE - 1];
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Relative(
        &short_header,
    ));

    let absolute_flag_header =
        relative_descriptor_header(SECURITY_DESCRIPTOR_REVISION, 0, 0, [0, 0, 0, 0]);
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Relative(
        &absolute_flag_header,
    ));

    let invalid_owner_offset_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [u32::MAX, 0, 0, 0],
    );
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Relative(
        &invalid_owner_offset_header,
    ));

    let invalid_group_offset_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [0, u32::MAX, 0, 0],
    );
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Relative(
        &invalid_group_offset_header,
    ));

    let invalid_sacl_offset_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE | SE_SACL_PRESENT,
        [0, 0, u32::MAX, 0],
    );
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Relative(
        &invalid_sacl_offset_header,
    ));

    let invalid_dacl_offset_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE | SE_DACL_PRESENT,
        [0, 0, 0, u32::MAX],
    );
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Relative(
        &invalid_dacl_offset_header,
    ));

    let missing_sid_count_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [20, 0, 0, 0],
    );
    let mut missing_sid_count = missing_sid_count_header.to_vec();
    missing_sid_count.push(1);
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Relative(
        &missing_sid_count,
    ));

    let truncated_sid_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [20, 0, 0, 0],
    );
    let mut truncated_sid = truncated_sid_header.to_vec();
    truncated_sid.extend_from_slice(&[1, 1, 0, 0, 0, 0, 0, 5]);
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Relative(
        &truncated_sid,
    ));

    let truncated_acl_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE | SE_SACL_PRESENT,
        [0, 0, 20, 0],
    );
    let mut truncated_acl = truncated_acl_header.to_vec();
    truncated_acl.extend_from_slice(&[2, 0, 8, 0]);
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Relative(
        &truncated_acl,
    ));

    let overlapping_components_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [20, 20, 0, 0],
    );
    let mut overlapping_components = overlapping_components_header.to_vec();
    overlapping_components.extend_from_slice(&[1, 1, 0, 0, 0, 0, 0, 5, 1, 0, 0, 0]);
    assert_invalid_source_is_atomic(SelfRelativeSecurityDescriptorSource::Relative(
        &overlapping_components,
    ));
}
