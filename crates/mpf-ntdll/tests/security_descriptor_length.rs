//! Public conformance tests for `RtlLengthSecurityDescriptor`.

use std::mem::size_of;

use mpf_ntdll::ntstatus::STATUS_INVALID_SECURITY_DESCR;
use mpf_ntdll::security::{
    rtl_length_security_descriptor, AbsoluteSecurityDescriptorData, SecurityDescriptor,
    SecurityDescriptorLengthSource, SECURITY_DESCRIPTOR_REVISION, SE_DACL_PRESENT, SE_SACL_PRESENT,
    SE_SELF_RELATIVE,
};

const RELATIVE_HEADER_SIZE: usize = 20;

fn empty_absolute_descriptor(control: u16) -> AbsoluteSecurityDescriptorData<'static> {
    AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0,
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

fn assert_invalid_length(source: SecurityDescriptorLengthSource<'_>) {
    assert_eq!(
        rtl_length_security_descriptor(Some(source)),
        Err(STATUS_INVALID_SECURITY_DESCR),
        "malformed safe backing should return STATUS_INVALID_SECURITY_DESCR"
    );
}

#[test]
fn rtl_length_security_descriptor_handles_null_and_empty_absolute_inputs() {
    assert_eq!(
        rtl_length_security_descriptor(None),
        Ok(0),
        "Wine reports zero for a null security descriptor"
    );

    let empty_descriptor = AbsoluteSecurityDescriptorData {
        revision: 0,
        ..empty_absolute_descriptor(0)
    };
    assert_eq!(
        rtl_length_security_descriptor(Some(SecurityDescriptorLengthSource::Absolute(
            empty_descriptor,
        ))),
        Ok(size_of::<SecurityDescriptor>() as u32),
        "length calculation should not validate revision"
    );
}

#[test]
fn rtl_length_security_descriptor_counts_absolute_sid_and_present_acl_bytes() {
    let owner_sid = [1, 1, 0, 0, 0, 0, 0, 5, 1, 0, 0, 0];
    let group_sid = [1, 0, 0, 0, 0, 0, 0, 5];
    let sacl = [2, 0, 8, 0, 0, 0, 0, 0];
    let dacl = [2, 0, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let descriptor = AbsoluteSecurityDescriptorData {
        owner: Some(&owner_sid),
        group: Some(&group_sid),
        sacl: Some(&sacl),
        dacl: Some(&dacl),
        ..empty_absolute_descriptor(SE_SACL_PRESENT | SE_DACL_PRESENT)
    };
    let expected_length = size_of::<SecurityDescriptor>() as u32 + 12 + 8 + 8 + 12;

    assert_eq!(
        rtl_length_security_descriptor(Some(SecurityDescriptorLengthSource::Absolute(descriptor,))),
        Ok(expected_length),
        "length should include both SIDs and only the declared ACL sizes"
    );
}

#[test]
fn rtl_length_security_descriptor_counts_only_present_absolute_acls() {
    let malformed_acl = [0];
    let unpresent_acls = AbsoluteSecurityDescriptorData {
        sacl: Some(&malformed_acl),
        dacl: Some(&malformed_acl),
        ..empty_absolute_descriptor(0)
    };
    assert_eq!(
        rtl_length_security_descriptor(Some(SecurityDescriptorLengthSource::Absolute(
            unpresent_acls,
        ))),
        Ok(size_of::<SecurityDescriptor>() as u32),
        "ACL pointers without PRESENT bits should not be read or counted"
    );

    let null_present_acls = empty_absolute_descriptor(SE_SACL_PRESENT | SE_DACL_PRESENT);
    assert_eq!(
        rtl_length_security_descriptor(Some(SecurityDescriptorLengthSource::Absolute(
            null_present_acls,
        ))),
        Ok(size_of::<SecurityDescriptor>() as u32),
        "PRESENT ACLs with null pointers should not add component bytes"
    );
}

#[test]
fn rtl_length_security_descriptor_counts_relative_components() {
    let owner_sid = [1, 1, 0, 0, 0, 0, 0, 5, 1, 0, 0, 0];
    let group_sid = [1, 0, 0, 0, 0, 0, 0, 5];
    let sacl = [2, 0, 8, 0, 0, 0, 0, 0];
    let dacl = [2, 0, 8, 0, 0, 0, 0, 0];
    let relative_header = relative_descriptor_header(
        2,
        0,
        SE_SELF_RELATIVE | SE_SACL_PRESENT | SE_DACL_PRESENT,
        [20, 32, 40, 48],
    );
    let mut descriptor_bytes = relative_header.to_vec();
    descriptor_bytes.extend_from_slice(&owner_sid);
    descriptor_bytes.extend_from_slice(&group_sid);
    descriptor_bytes.extend_from_slice(&sacl);
    descriptor_bytes.extend_from_slice(&dacl);

    assert_eq!(
        rtl_length_security_descriptor(Some(SecurityDescriptorLengthSource::Relative(
            &descriptor_bytes,
        ))),
        Ok(56),
        "relative length should be the header plus every non-null component size"
    );
}

#[test]
fn rtl_length_security_descriptor_ignores_unpresent_or_null_relative_acls() {
    let unpresent_acl_offset = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [0, 0, 0, u32::MAX],
    );
    assert_eq!(
        rtl_length_security_descriptor(Some(SecurityDescriptorLengthSource::Relative(
            &unpresent_acl_offset,
        ))),
        Ok(RELATIVE_HEADER_SIZE as u32),
        "an ACL offset without its PRESENT bit should not be dereferenced"
    );

    let null_present_acl_offsets = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE | SE_SACL_PRESENT | SE_DACL_PRESENT,
        [0, 0, 0, 0],
    );
    assert_eq!(
        rtl_length_security_descriptor(Some(SecurityDescriptorLengthSource::Relative(
            &null_present_acl_offsets,
        ))),
        Ok(RELATIVE_HEADER_SIZE as u32),
        "PRESENT relative ACLs with zero offsets should add no component bytes"
    );
}

#[test]
fn rtl_length_security_descriptor_rejects_malformed_safe_backing() {
    let truncated_sid = [1];
    assert_invalid_length(SecurityDescriptorLengthSource::Absolute(
        empty_absolute_descriptor(SE_SELF_RELATIVE),
    ));
    assert_invalid_length(SecurityDescriptorLengthSource::Absolute(
        AbsoluteSecurityDescriptorData {
            owner: Some(&truncated_sid),
            ..empty_absolute_descriptor(0)
        },
    ));
    assert_invalid_length(SecurityDescriptorLengthSource::Absolute(
        AbsoluteSecurityDescriptorData {
            group: Some(&truncated_sid),
            ..empty_absolute_descriptor(0)
        },
    ));
    assert_invalid_length(SecurityDescriptorLengthSource::Absolute(
        AbsoluteSecurityDescriptorData {
            sacl: Some(&truncated_sid),
            ..empty_absolute_descriptor(SE_SACL_PRESENT)
        },
    ));
    assert_invalid_length(SecurityDescriptorLengthSource::Absolute(
        AbsoluteSecurityDescriptorData {
            dacl: Some(&truncated_sid),
            ..empty_absolute_descriptor(SE_DACL_PRESENT)
        },
    ));

    let short_header = [0; RELATIVE_HEADER_SIZE - 1];
    assert_invalid_length(SecurityDescriptorLengthSource::Relative(&short_header));

    let absolute_flag_header =
        relative_descriptor_header(SECURITY_DESCRIPTOR_REVISION, 0, 0, [0, 0, 0, 0]);
    assert_invalid_length(SecurityDescriptorLengthSource::Relative(
        &absolute_flag_header,
    ));

    let invalid_owner_offset = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [u32::MAX, 0, 0, 0],
    );
    assert_invalid_length(SecurityDescriptorLengthSource::Relative(
        &invalid_owner_offset,
    ));

    let invalid_group_offset = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [0, u32::MAX, 0, 0],
    );
    assert_invalid_length(SecurityDescriptorLengthSource::Relative(
        &invalid_group_offset,
    ));

    let invalid_sacl_offset = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE | SE_SACL_PRESENT,
        [0, 0, u32::MAX, 0],
    );
    assert_invalid_length(SecurityDescriptorLengthSource::Relative(
        &invalid_sacl_offset,
    ));

    let invalid_dacl_offset = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE | SE_DACL_PRESENT,
        [0, 0, 0, u32::MAX],
    );
    assert_invalid_length(SecurityDescriptorLengthSource::Relative(
        &invalid_dacl_offset,
    ));

    let overlapping_components = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [20, 20, 0, 0],
    );
    let mut overlapping_bytes = overlapping_components.to_vec();
    overlapping_bytes.extend_from_slice(&group_sid_bytes());
    assert_invalid_length(SecurityDescriptorLengthSource::Relative(&overlapping_bytes));
}

fn group_sid_bytes() -> [u8; 8] {
    [1, 0, 0, 0, 0, 0, 0, 5]
}
