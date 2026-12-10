//! Public conformance tests for Wine `RtlCopySecurityDescriptor` behavior.

use std::borrow::Cow;

use mpf_ntdll::ntstatus::{
    STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_PARAMETER, STATUS_INVALID_SECURITY_DESCR,
    STATUS_SUCCESS, STATUS_UNKNOWN_REVISION,
};
use mpf_ntdll::security::{
    rtl_copy_security_descriptor, AbsoluteSecurityDescriptorData, CopiedAbsoluteSecurityDescriptor,
    SecurityDescriptorCopyDestination, SecurityDescriptorCopySource, SECURITY_DESCRIPTOR_REVISION,
    SE_DACL_PRESENT, SE_GROUP_DEFAULTED, SE_OWNER_DEFAULTED, SE_SACL_PRESENT, SE_SELF_RELATIVE,
};

const RELATIVE_HEADER_SIZE: usize = 20;
const OWNER_SID: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 5, 1, 0, 0, 0];
const GROUP_SID: [u8; 8] = [1, 0, 0, 0, 0, 0, 0, 5];
const ACL: [u8; 8] = [2, 0, 8, 0, 0, 0, 0, 0];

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

fn relative_descriptor_with_gaps() -> Vec<u8> {
    let relative_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0x77,
        SE_SELF_RELATIVE | SE_SACL_PRESENT | SE_DACL_PRESENT | 0x0100,
        [40, 24, 64, 52],
    );
    let mut descriptor_bytes = vec![0xEE; 72];
    descriptor_bytes[..RELATIVE_HEADER_SIZE].copy_from_slice(&relative_header);
    descriptor_bytes[24..32].copy_from_slice(&GROUP_SID);
    descriptor_bytes[40..52].copy_from_slice(&OWNER_SID);
    descriptor_bytes[52..60].copy_from_slice(&ACL);
    descriptor_bytes[64..72].copy_from_slice(&ACL);
    descriptor_bytes
}

fn assert_relative_copy_failure(source_bytes: &[u8], destination_length: usize, expected: i32) {
    let mut destination = vec![0xA5; destination_length];
    let original_destination = destination.clone();

    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Relative(source_bytes)),
            Some(SecurityDescriptorCopyDestination::Relative(
                &mut destination
            )),
        ),
        expected
    );
    assert_eq!(destination, original_destination);
}

#[test]
fn rtl_copy_security_descriptor_deep_copies_absolute_components() {
    let source = AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0x7A,
        control: SE_OWNER_DEFAULTED
            | SE_GROUP_DEFAULTED
            | SE_SACL_PRESENT
            | SE_DACL_PRESENT
            | 0x0100,
        owner: Some(&OWNER_SID),
        group: Some(&GROUP_SID),
        sacl: Some(&ACL),
        dacl: Some(&ACL),
    };
    let mut destination = CopiedAbsoluteSecurityDescriptor::default();

    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Absolute(source)),
            Some(SecurityDescriptorCopyDestination::Absolute(
                &mut destination
            )),
        ),
        STATUS_SUCCESS
    );
    assert_eq!(destination.revision, SECURITY_DESCRIPTOR_REVISION);
    assert_eq!(destination.sbz1, 0x7A);
    assert_eq!(destination.control, source.control);
    assert_eq!(destination.owner.as_deref(), Some(&OWNER_SID[..]));
    assert_eq!(destination.group.as_deref(), Some(&GROUP_SID[..]));
    assert_eq!(destination.sacl.as_deref(), Some(&ACL[..]));
    assert_eq!(destination.dacl.as_deref(), Some(&ACL[..]));
    assert!(matches!(destination.sacl.as_ref(), Some(Cow::Owned(_))));
    assert!(matches!(destination.dacl.as_ref(), Some(Cow::Owned(_))));
}

#[test]
fn rtl_copy_security_descriptor_keeps_nonpresent_acl_pointers_borrowed() {
    let stray_acl = [0xA5];
    let source = AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0x33,
        control: 0x0100,
        owner: None,
        group: None,
        sacl: Some(&stray_acl),
        dacl: None,
    };
    let mut destination = CopiedAbsoluteSecurityDescriptor::default();

    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Absolute(source)),
            Some(SecurityDescriptorCopyDestination::Absolute(
                &mut destination
            )),
        ),
        STATUS_SUCCESS
    );
    assert_eq!(destination.sacl.as_deref(), Some(&stray_acl[..]));
    assert!(matches!(destination.sacl.as_ref(), Some(Cow::Borrowed(_))));
    assert_eq!(destination.dacl, None);
}

#[test]
fn rtl_copy_security_descriptor_preserves_null_present_absolute_acls_safely() {
    let source = AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0x44,
        control: SE_SACL_PRESENT | SE_DACL_PRESENT,
        owner: None,
        group: None,
        sacl: None,
        dacl: None,
    };
    let mut destination = CopiedAbsoluteSecurityDescriptor::default();

    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Absolute(source)),
            Some(SecurityDescriptorCopyDestination::Absolute(
                &mut destination
            )),
        ),
        STATUS_SUCCESS
    );
    assert_eq!(destination.control, source.control);
    assert_eq!(destination.sacl, None);
    assert_eq!(destination.dacl, None);
}

#[test]
fn rtl_copy_security_descriptor_preserves_relative_offsets_gaps_and_tail() {
    let source_bytes = relative_descriptor_with_gaps();
    let mut destination = [0xA5; 80];
    let original_destination = destination;

    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Relative(&source_bytes)),
            Some(SecurityDescriptorCopyDestination::Relative(
                &mut destination
            )),
        ),
        STATUS_SUCCESS
    );
    assert_eq!(
        &destination[..RELATIVE_HEADER_SIZE],
        &source_bytes[..RELATIVE_HEADER_SIZE]
    );
    assert_eq!(&destination[24..32], &GROUP_SID);
    assert_eq!(&destination[40..52], &OWNER_SID);
    assert_eq!(&destination[52..60], &ACL);
    assert_eq!(&destination[64..72], &ACL);
    assert_eq!(&destination[20..24], &original_destination[20..24]);
    assert_eq!(&destination[32..40], &original_destination[32..40]);
    assert_eq!(&destination[60..64], &original_destination[60..64]);
    assert_eq!(&destination[72..], &original_destination[72..]);
}

#[test]
fn rtl_copy_security_descriptor_requires_relative_destination_through_highest_offset() {
    let source_bytes = relative_descriptor_with_gaps();
    assert_relative_copy_failure(&source_bytes, 71, STATUS_BUFFER_TOO_SMALL);
}

#[test]
fn rtl_copy_security_descriptor_copies_relative_header_without_dereferencing_unused_offsets() {
    let source_bytes = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0x66,
        SE_SELF_RELATIVE,
        [0, 0, u32::MAX, u32::MAX],
    );
    let mut destination = [0xA5; 24];

    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Relative(&source_bytes)),
            Some(SecurityDescriptorCopyDestination::Relative(
                &mut destination
            )),
        ),
        STATUS_SUCCESS
    );
    assert_eq!(&destination[..RELATIVE_HEADER_SIZE], &source_bytes);
    assert_eq!(&destination[RELATIVE_HEADER_SIZE..], &[0xA5; 4]);
}

#[test]
fn rtl_copy_security_descriptor_preserves_present_relative_null_acls() {
    let source_bytes = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0x66,
        SE_SELF_RELATIVE | SE_SACL_PRESENT | SE_DACL_PRESENT,
        [0, 0, 0, 0],
    );
    let mut destination = [0xA5; RELATIVE_HEADER_SIZE];

    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Relative(&source_bytes)),
            Some(SecurityDescriptorCopyDestination::Relative(
                &mut destination
            )),
        ),
        STATUS_SUCCESS
    );
    assert_eq!(destination, source_bytes);
}

#[test]
fn rtl_copy_security_descriptor_rejects_unknown_revision_before_writing() {
    let mut absolute_destination = CopiedAbsoluteSecurityDescriptor {
        revision: 0xA5,
        sbz1: 0x5A,
        ..CopiedAbsoluteSecurityDescriptor::default()
    };
    let original_absolute_destination = absolute_destination.clone();
    let unsupported_absolute_source = AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION + 1,
        sbz1: 0,
        control: 0,
        owner: None,
        group: None,
        sacl: None,
        dacl: None,
    };

    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Absolute(
                unsupported_absolute_source,
            )),
            Some(SecurityDescriptorCopyDestination::Absolute(
                &mut absolute_destination,
            )),
        ),
        STATUS_UNKNOWN_REVISION
    );
    assert_eq!(absolute_destination, original_absolute_destination);

    let relative_source = relative_descriptor_header(2, 0, SE_SELF_RELATIVE, [0; 4]);
    let mut relative_destination = [0xA5; RELATIVE_HEADER_SIZE];
    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Relative(&relative_source)),
            Some(SecurityDescriptorCopyDestination::Relative(
                &mut relative_destination,
            )),
        ),
        STATUS_UNKNOWN_REVISION
    );
    assert_eq!(relative_destination, [0xA5; RELATIVE_HEADER_SIZE]);

    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Absolute(
                unsupported_absolute_source,
            )),
            None,
        ),
        STATUS_UNKNOWN_REVISION
    );
}

#[test]
fn rtl_copy_security_descriptor_rejects_malformed_absolute_components_atomically() {
    let truncated_sid = [1, 1, 0, 0, 0, 0, 0, 5];
    let invalid_sid = [2, 1, 0, 0, 0, 0, 0, 5, 1, 0, 0, 0];
    let invalid_acl = [1, 0, 8, 0, 0, 0, 0, 0];
    let mut destination = CopiedAbsoluteSecurityDescriptor {
        revision: 0xA5,
        sbz1: 0x5A,
        ..CopiedAbsoluteSecurityDescriptor::default()
    };
    let original_destination = destination.clone();

    let truncated_sid_source = AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0,
        control: 0,
        owner: Some(&truncated_sid),
        group: None,
        sacl: None,
        dacl: None,
    };
    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Absolute(truncated_sid_source)),
            Some(SecurityDescriptorCopyDestination::Absolute(
                &mut destination
            )),
        ),
        STATUS_INVALID_SECURITY_DESCR
    );
    assert_eq!(destination, original_destination);

    let invalid_owner_source = AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0,
        control: 0,
        owner: Some(&invalid_sid),
        group: None,
        sacl: None,
        dacl: None,
    };
    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Absolute(invalid_owner_source)),
            Some(SecurityDescriptorCopyDestination::Absolute(
                &mut destination
            )),
        ),
        STATUS_INVALID_SECURITY_DESCR
    );
    assert_eq!(destination, original_destination);

    let invalid_group_source = AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0,
        control: 0,
        owner: Some(&OWNER_SID),
        group: Some(&invalid_sid),
        sacl: None,
        dacl: None,
    };
    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Absolute(invalid_group_source)),
            Some(SecurityDescriptorCopyDestination::Absolute(
                &mut destination
            )),
        ),
        STATUS_INVALID_SECURITY_DESCR
    );
    assert_eq!(destination, original_destination);

    let invalid_acl_source = AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0,
        control: SE_SACL_PRESENT,
        owner: None,
        group: None,
        sacl: Some(&invalid_acl),
        dacl: None,
    };
    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Absolute(invalid_acl_source)),
            Some(SecurityDescriptorCopyDestination::Absolute(
                &mut destination
            )),
        ),
        STATUS_INVALID_SECURITY_DESCR
    );
    assert_eq!(destination, original_destination);

    let invalid_dacl_source = AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0,
        control: SE_DACL_PRESENT,
        owner: None,
        group: None,
        sacl: None,
        dacl: Some(&invalid_acl),
    };
    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Absolute(invalid_dacl_source)),
            Some(SecurityDescriptorCopyDestination::Absolute(
                &mut destination
            )),
        ),
        STATUS_INVALID_SECURITY_DESCR
    );
    assert_eq!(destination, original_destination);

    let relative_control_source = AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0,
        control: SE_SELF_RELATIVE,
        owner: None,
        group: None,
        sacl: None,
        dacl: None,
    };
    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Absolute(
                relative_control_source
            )),
            Some(SecurityDescriptorCopyDestination::Absolute(
                &mut destination
            )),
        ),
        STATUS_INVALID_SECURITY_DESCR
    );
    assert_eq!(destination, original_destination);
}

#[test]
fn rtl_copy_security_descriptor_rejects_malformed_relative_components_atomically() {
    let short_header = [0; RELATIVE_HEADER_SIZE - 1];
    assert_relative_copy_failure(&short_header, 64, STATUS_INVALID_SECURITY_DESCR);

    let sid_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [20, 0, 0, 0],
    );
    let mut truncated_sid = sid_header.to_vec();
    truncated_sid.extend_from_slice(&[1]);
    assert_relative_copy_failure(&truncated_sid, 64, STATUS_INVALID_SECURITY_DESCR);

    let mut invalid_sid = sid_header.to_vec();
    invalid_sid.extend_from_slice(&[2, 0, 0, 0, 0, 0, 0, 5]);
    assert_relative_copy_failure(&invalid_sid, 64, STATUS_INVALID_SECURITY_DESCR);

    let owner_and_group_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [20, 32, 0, 0],
    );
    let mut invalid_group = owner_and_group_header.to_vec();
    invalid_group.extend_from_slice(&OWNER_SID);
    invalid_group.extend_from_slice(&[2, 0, 0, 0, 0, 0, 0, 5]);
    assert_relative_copy_failure(&invalid_group, 64, STATUS_INVALID_SECURITY_DESCR);

    let acl_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE | SE_SACL_PRESENT,
        [0, 0, 20, 0],
    );
    let mut truncated_acl = acl_header.to_vec();
    truncated_acl.extend_from_slice(&[2, 0, 8, 0]);
    assert_relative_copy_failure(&truncated_acl, 64, STATUS_INVALID_SECURITY_DESCR);

    let mut invalid_acl = acl_header.to_vec();
    invalid_acl.extend_from_slice(&[1, 0, 8, 0, 0, 0, 0, 0]);
    assert_relative_copy_failure(&invalid_acl, 64, STATUS_INVALID_SECURITY_DESCR);

    let both_acl_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE | SE_SACL_PRESENT | SE_DACL_PRESENT,
        [0, 0, 20, 28],
    );
    let mut invalid_dacl = both_acl_header.to_vec();
    invalid_dacl.extend_from_slice(&ACL);
    invalid_dacl.extend_from_slice(&[1, 0, 8, 0, 0, 0, 0, 0]);
    assert_relative_copy_failure(&invalid_dacl, 64, STATUS_INVALID_SECURITY_DESCR);
}

#[test]
fn rtl_copy_security_descriptor_requires_matching_safe_source_and_destination_forms() {
    let mut absolute_destination = CopiedAbsoluteSecurityDescriptor::default();
    let original_absolute_destination = absolute_destination.clone();
    let absolute_source = AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0,
        control: 0,
        owner: None,
        group: None,
        sacl: None,
        dacl: None,
    };
    let mut relative_destination = [0xA5; RELATIVE_HEADER_SIZE];
    let original_relative_destination = relative_destination;
    let relative_source =
        relative_descriptor_header(SECURITY_DESCRIPTOR_REVISION, 0, SE_SELF_RELATIVE, [0; 4]);
    let nonrelative_source = relative_descriptor_header(SECURITY_DESCRIPTOR_REVISION, 0, 0, [0; 4]);

    assert_eq!(
        rtl_copy_security_descriptor(None, None),
        STATUS_INVALID_PARAMETER
    );
    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Absolute(absolute_source)),
            None,
        ),
        STATUS_INVALID_PARAMETER
    );
    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Absolute(absolute_source)),
            Some(SecurityDescriptorCopyDestination::Relative(
                &mut relative_destination,
            )),
        ),
        STATUS_INVALID_PARAMETER
    );
    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Relative(&relative_source)),
            Some(SecurityDescriptorCopyDestination::Absolute(
                &mut absolute_destination,
            )),
        ),
        STATUS_INVALID_PARAMETER
    );
    assert_eq!(
        rtl_copy_security_descriptor(
            Some(SecurityDescriptorCopySource::Relative(&nonrelative_source)),
            Some(SecurityDescriptorCopyDestination::Relative(
                &mut relative_destination,
            )),
        ),
        STATUS_INVALID_SECURITY_DESCR
    );
    assert_eq!(absolute_destination, original_absolute_destination);
    assert_eq!(relative_destination, original_relative_destination);
}
