//! Public conformance tests for `RtlSelfRelativeToAbsoluteSD`.

use std::mem::size_of;

use mpf_ntdll::ntstatus::{
    STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_PARAMETER, STATUS_INVALID_SECURITY_DESCR,
    STATUS_SUCCESS,
};
use mpf_ntdll::security::{
    rtl_self_relative_to_absolute_security_descriptor, AbsoluteSecurityDescriptorData,
    SecurityDescriptor, SecurityDescriptorOutputBuffer, SECURITY_DESCRIPTOR_REVISION,
    SE_DACL_PRESENT, SE_SACL_PRESENT, SE_SELF_RELATIVE,
};

const RELATIVE_HEADER_SIZE: usize = 20;
const OWNER_SID: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 5, 1, 0, 0, 0];
const GROUP_SID: [u8; 8] = [1, 0, 0, 0, 0, 0, 0, 5];
const SACL: [u8; 8] = [2, 0, 8, 0, 0, 0, 0, 0];
const DACL: [u8; 8] = [2, 0, 8, 0, 0, 0, 0, 0];

fn empty_absolute_output<'a>(sbz1: u8) -> AbsoluteSecurityDescriptorData<'a> {
    AbsoluteSecurityDescriptorData {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1,
        control: 0,
        owner: None,
        group: None,
        sacl: None,
        dacl: None,
    }
}

fn component_output<'buffer, 'length>(
    buffer: Option<&'buffer mut [u8]>,
    length: Option<&'length mut u32>,
) -> SecurityDescriptorOutputBuffer<'buffer, 'length> {
    SecurityDescriptorOutputBuffer { buffer, length }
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

fn full_relative_descriptor() -> Vec<u8> {
    let relative_header = relative_descriptor_header(
        2,
        0x77,
        SE_SELF_RELATIVE | SE_SACL_PRESENT | SE_DACL_PRESENT | 0x0100,
        [20, 32, 40, 48],
    );
    let mut descriptor_bytes = relative_header.to_vec();
    descriptor_bytes.extend_from_slice(&OWNER_SID);
    descriptor_bytes.extend_from_slice(&GROUP_SID);
    descriptor_bytes.extend_from_slice(&SACL);
    descriptor_bytes.extend_from_slice(&DACL);
    descriptor_bytes
}

fn assert_invalid_source_is_atomic(source_bytes: &[u8]) {
    let mut absolute_descriptor_output = empty_absolute_output(0xD4);
    let original_descriptor_output = absolute_descriptor_output;
    let mut dacl_output = [0xA5; 16];
    let original_dacl_output = dacl_output;
    let mut sacl_output = [0xA5; 16];
    let original_sacl_output = sacl_output;
    let mut owner_output = [0xA5; 16];
    let original_owner_output = owner_output;
    let mut group_output = [0xA5; 16];
    let original_group_output = group_output;
    let mut absolute_descriptor_length = 64;
    let mut dacl_length = 16;
    let mut sacl_length = 16;
    let mut owner_length = 16;
    let mut group_length = 16;

    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(source_bytes),
            Some(&mut absolute_descriptor_output),
            Some(&mut absolute_descriptor_length),
            component_output(Some(&mut dacl_output), Some(&mut dacl_length)),
            component_output(Some(&mut sacl_output), Some(&mut sacl_length)),
            component_output(Some(&mut owner_output), Some(&mut owner_length)),
            component_output(Some(&mut group_output), Some(&mut group_length)),
        ),
        STATUS_INVALID_SECURITY_DESCR,
        "malformed source backing should return STATUS_INVALID_SECURITY_DESCR"
    );
    assert_eq!(absolute_descriptor_output, original_descriptor_output);
    assert_eq!(dacl_output, original_dacl_output);
    assert_eq!(sacl_output, original_sacl_output);
    assert_eq!(owner_output, original_owner_output);
    assert_eq!(group_output, original_group_output);
    assert_eq!(absolute_descriptor_length, 64);
    assert_eq!(dacl_length, 16);
    assert_eq!(sacl_length, 16);
    assert_eq!(owner_length, 16);
    assert_eq!(group_length, 16);
}

#[test]
fn rtl_self_relative_to_absolute_sd_copies_components_and_preserves_destination_sbz1() {
    let source_bytes = full_relative_descriptor();
    let mut absolute_descriptor_output = empty_absolute_output(0xD4);
    let mut dacl_output = [0xA5; DACL.len()];
    let mut sacl_output = [0xA5; SACL.len()];
    let mut owner_output = [0xA5; OWNER_SID.len()];
    let mut group_output = [0xA5; GROUP_SID.len()];
    let mut absolute_descriptor_length = size_of::<SecurityDescriptor>() as u32;
    let mut dacl_length = DACL.len() as u32;
    let mut sacl_length = SACL.len() as u32;
    let mut owner_length = OWNER_SID.len() as u32;
    let mut group_length = GROUP_SID.len() as u32;

    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&source_bytes),
            Some(&mut absolute_descriptor_output),
            Some(&mut absolute_descriptor_length),
            component_output(Some(&mut dacl_output), Some(&mut dacl_length)),
            component_output(Some(&mut sacl_output), Some(&mut sacl_length)),
            component_output(Some(&mut owner_output), Some(&mut owner_length)),
            component_output(Some(&mut group_output), Some(&mut group_length)),
        ),
        STATUS_SUCCESS,
        "a valid self-relative descriptor should convert successfully"
    );
    assert_eq!(absolute_descriptor_output.revision, 2);
    assert_eq!(absolute_descriptor_output.sbz1, 0xD4);
    assert_eq!(
        absolute_descriptor_output.control,
        SE_SACL_PRESENT | SE_DACL_PRESENT | 0x0100
    );
    assert_eq!(absolute_descriptor_output.owner, Some(&OWNER_SID[..]));
    assert_eq!(absolute_descriptor_output.group, Some(&GROUP_SID[..]));
    assert_eq!(absolute_descriptor_output.sacl, Some(&SACL[..]));
    assert_eq!(absolute_descriptor_output.dacl, Some(&DACL[..]));
    assert_eq!(
        absolute_descriptor_length,
        size_of::<SecurityDescriptor>() as u32
    );
    assert_eq!(dacl_length, DACL.len() as u32);
    assert_eq!(sacl_length, SACL.len() as u32);
    assert_eq!(owner_length, OWNER_SID.len() as u32);
    assert_eq!(group_length, GROUP_SID.len() as u32);
}

#[test]
fn rtl_self_relative_to_absolute_sd_updates_all_short_lengths_without_writing() {
    let source_bytes = full_relative_descriptor();
    let mut absolute_descriptor_output = empty_absolute_output(0xD4);
    let original_descriptor_output = absolute_descriptor_output;
    let mut dacl_output = [0xA5; DACL.len()];
    let original_dacl_output = dacl_output;
    let mut sacl_output = [0xA5; SACL.len()];
    let original_sacl_output = sacl_output;
    let mut owner_output = [0xA5; OWNER_SID.len()];
    let original_owner_output = owner_output;
    let mut group_output = [0xA5; GROUP_SID.len()];
    let original_group_output = group_output;
    let mut absolute_descriptor_length = 0;
    let mut dacl_length = 0;
    let mut sacl_length = 0;
    let mut owner_length = 0;
    let mut group_length = 0;

    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&source_bytes),
            Some(&mut absolute_descriptor_output),
            Some(&mut absolute_descriptor_length),
            component_output(Some(&mut dacl_output), Some(&mut dacl_length)),
            component_output(Some(&mut sacl_output), Some(&mut sacl_length)),
            component_output(Some(&mut owner_output), Some(&mut owner_length)),
            component_output(Some(&mut group_output), Some(&mut group_length)),
        ),
        STATUS_BUFFER_TOO_SMALL,
        "undersized capacities should return STATUS_BUFFER_TOO_SMALL"
    );
    assert_eq!(
        absolute_descriptor_length,
        size_of::<SecurityDescriptor>() as u32
    );
    assert_eq!(dacl_length, DACL.len() as u32);
    assert_eq!(sacl_length, SACL.len() as u32);
    assert_eq!(owner_length, OWNER_SID.len() as u32);
    assert_eq!(group_length, GROUP_SID.len() as u32);
    assert_eq!(absolute_descriptor_output, original_descriptor_output);
    assert_eq!(dacl_output, original_dacl_output);
    assert_eq!(sacl_output, original_sacl_output);
    assert_eq!(owner_output, original_owner_output);
    assert_eq!(group_output, original_group_output);
}

#[test]
fn rtl_self_relative_to_absolute_sd_rejects_missing_outputs_and_flags() {
    let relative_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [0, 0, 0, 0],
    );
    let absolute_header =
        relative_descriptor_header(SECURITY_DESCRIPTOR_REVISION, 0, 0, [0, 0, 0, 0]);
    let mut absolute_descriptor_output = empty_absolute_output(0xD4);
    let original_descriptor_output = absolute_descriptor_output;
    let mut absolute_descriptor_length = size_of::<SecurityDescriptor>() as u32;
    let mut dacl_length = 11;
    let mut sacl_length = 12;
    let mut owner_length = 13;
    let mut group_length = 14;

    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            None,
            Some(&mut absolute_descriptor_output),
            Some(&mut absolute_descriptor_length),
            component_output(None, Some(&mut dacl_length)),
            component_output(None, Some(&mut sacl_length)),
            component_output(None, Some(&mut owner_length)),
            component_output(None, Some(&mut group_length)),
        ),
        STATUS_INVALID_PARAMETER,
        "a missing source should return STATUS_INVALID_PARAMETER"
    );
    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&relative_header),
            Some(&mut absolute_descriptor_output),
            None,
            component_output(None, Some(&mut dacl_length)),
            component_output(None, Some(&mut sacl_length)),
            component_output(None, Some(&mut owner_length)),
            component_output(None, Some(&mut group_length)),
        ),
        STATUS_INVALID_PARAMETER,
        "the absolute descriptor size pointer is required"
    );
    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&relative_header),
            Some(&mut absolute_descriptor_output),
            Some(&mut absolute_descriptor_length),
            component_output(None, None),
            component_output(None, Some(&mut sacl_length)),
            component_output(None, Some(&mut owner_length)),
            component_output(None, Some(&mut group_length)),
        ),
        STATUS_INVALID_PARAMETER,
        "the DACL size pointer is required even when the DACL is absent"
    );
    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&relative_header),
            Some(&mut absolute_descriptor_output),
            Some(&mut absolute_descriptor_length),
            component_output(None, Some(&mut dacl_length)),
            component_output(None, None),
            component_output(None, Some(&mut owner_length)),
            component_output(None, Some(&mut group_length)),
        ),
        STATUS_INVALID_PARAMETER,
        "the SACL size pointer is required even when the SACL is absent"
    );
    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&relative_header),
            Some(&mut absolute_descriptor_output),
            Some(&mut absolute_descriptor_length),
            component_output(None, Some(&mut dacl_length)),
            component_output(None, Some(&mut sacl_length)),
            component_output(None, None),
            component_output(None, Some(&mut group_length)),
        ),
        STATUS_INVALID_PARAMETER,
        "the owner size pointer is required even when the owner is absent"
    );
    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&relative_header),
            Some(&mut absolute_descriptor_output),
            Some(&mut absolute_descriptor_length),
            component_output(None, Some(&mut dacl_length)),
            component_output(None, Some(&mut sacl_length)),
            component_output(None, Some(&mut owner_length)),
            component_output(None, None),
        ),
        STATUS_INVALID_PARAMETER,
        "the group size pointer is required even when the group is absent"
    );
    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&absolute_header),
            Some(&mut absolute_descriptor_output),
            Some(&mut absolute_descriptor_length),
            component_output(None, Some(&mut dacl_length)),
            component_output(None, Some(&mut sacl_length)),
            component_output(None, Some(&mut owner_length)),
            component_output(None, Some(&mut group_length)),
        ),
        STATUS_INVALID_PARAMETER,
        "a source without SE_SELF_RELATIVE should return STATUS_INVALID_PARAMETER"
    );
    assert_eq!(absolute_descriptor_output, original_descriptor_output);
    assert_eq!(
        absolute_descriptor_length,
        size_of::<SecurityDescriptor>() as u32
    );
    assert_eq!(dacl_length, 11);
    assert_eq!(sacl_length, 12);
    assert_eq!(owner_length, 13);
    assert_eq!(group_length, 14);
}

#[test]
fn rtl_self_relative_to_absolute_sd_checks_header_output_after_capacity() {
    let relative_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [0, 0, 0, 0],
    );
    let mut absolute_descriptor_length = 0;
    let mut dacl_length = 0;
    let mut sacl_length = 0;
    let mut owner_length = 0;
    let mut group_length = 0;

    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&relative_header),
            None,
            Some(&mut absolute_descriptor_length),
            component_output(None, Some(&mut dacl_length)),
            component_output(None, Some(&mut sacl_length)),
            component_output(None, Some(&mut owner_length)),
            component_output(None, Some(&mut group_length)),
        ),
        STATUS_BUFFER_TOO_SMALL,
        "a size query should be answered before checking the output descriptor"
    );
    assert_eq!(
        absolute_descriptor_length,
        size_of::<SecurityDescriptor>() as u32
    );

    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&relative_header),
            None,
            Some(&mut absolute_descriptor_length),
            component_output(None, Some(&mut dacl_length)),
            component_output(None, Some(&mut sacl_length)),
            component_output(None, Some(&mut owner_length)),
            component_output(None, Some(&mut group_length)),
        ),
        STATUS_INVALID_PARAMETER,
        "a missing safe output view should be rejected once capacity is sufficient"
    );
}

#[test]
fn rtl_self_relative_to_absolute_sd_ignores_zero_and_unpresent_acl_offsets() {
    let present_null_acls = relative_descriptor_header(
        2,
        0x77,
        SE_SELF_RELATIVE | SE_SACL_PRESENT | SE_DACL_PRESENT,
        [0, 0, 0, 0],
    );
    let mut absolute_descriptor_output = empty_absolute_output(0xD4);
    let mut absolute_descriptor_length = size_of::<SecurityDescriptor>() as u32;
    let mut dacl_length = 21;
    let mut sacl_length = 22;
    let mut owner_length = 23;
    let mut group_length = 24;

    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&present_null_acls),
            Some(&mut absolute_descriptor_output),
            Some(&mut absolute_descriptor_length),
            component_output(None, Some(&mut dacl_length)),
            component_output(None, Some(&mut sacl_length)),
            component_output(None, Some(&mut owner_length)),
            component_output(None, Some(&mut group_length)),
        ),
        STATUS_SUCCESS,
        "present ACLs with zero offsets should not require component buffers"
    );
    assert_eq!(absolute_descriptor_output.revision, 2);
    assert_eq!(absolute_descriptor_output.sbz1, 0xD4);
    assert_eq!(
        absolute_descriptor_output.control,
        SE_SACL_PRESENT | SE_DACL_PRESENT
    );
    assert_eq!(absolute_descriptor_output.sacl, None);
    assert_eq!(absolute_descriptor_output.dacl, None);
    assert_eq!(dacl_length, 21);
    assert_eq!(sacl_length, 22);
    assert_eq!(owner_length, 23);
    assert_eq!(group_length, 24);

    let unpresent_acl_offsets = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [0, 0, u32::MAX, u32::MAX],
    );
    let mut output_without_acls = empty_absolute_output(0xD4);
    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&unpresent_acl_offsets),
            Some(&mut output_without_acls),
            Some(&mut absolute_descriptor_length),
            component_output(None, Some(&mut dacl_length)),
            component_output(None, Some(&mut sacl_length)),
            component_output(None, Some(&mut owner_length)),
            component_output(None, Some(&mut group_length)),
        ),
        STATUS_SUCCESS,
        "ACL offsets without PRESENT bits should not be dereferenced"
    );
    assert_eq!(output_without_acls.dacl, None);
    assert_eq!(output_without_acls.sacl, None);
}

#[test]
fn rtl_self_relative_to_absolute_sd_reports_missing_or_short_component_storage() {
    let source_bytes = full_relative_descriptor();
    let mut absolute_descriptor_output = empty_absolute_output(0xD4);
    let original_descriptor_output = absolute_descriptor_output;
    let mut owner_output = [0xA5; 1];
    let original_owner_output = owner_output;
    let mut absolute_descriptor_length = size_of::<SecurityDescriptor>() as u32;
    let mut dacl_length = 99;
    let mut sacl_length = 99;
    let mut owner_length = 99;
    let mut group_length = 99;

    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&source_bytes),
            Some(&mut absolute_descriptor_output),
            Some(&mut absolute_descriptor_length),
            component_output(None, Some(&mut dacl_length)),
            component_output(None, Some(&mut sacl_length)),
            component_output(Some(&mut owner_output), Some(&mut owner_length)),
            component_output(None, Some(&mut group_length)),
        ),
        STATUS_BUFFER_TOO_SMALL,
        "missing or short safe component buffers should be reported as undersized"
    );
    assert_eq!(dacl_length, DACL.len() as u32);
    assert_eq!(sacl_length, SACL.len() as u32);
    assert_eq!(owner_length, OWNER_SID.len() as u32);
    assert_eq!(group_length, GROUP_SID.len() as u32);
    assert_eq!(absolute_descriptor_output, original_descriptor_output);
    assert_eq!(owner_output, original_owner_output);
}

#[test]
fn rtl_self_relative_to_absolute_sd_reports_missing_owner_storage() {
    let source_bytes = full_relative_descriptor();
    let mut absolute_descriptor_output = empty_absolute_output(0xD4);
    let original_descriptor_output = absolute_descriptor_output;
    let mut dacl_output = [0xA5; DACL.len()];
    let original_dacl_output = dacl_output;
    let mut sacl_output = [0xA5; SACL.len()];
    let original_sacl_output = sacl_output;
    let mut group_output = [0xA5; GROUP_SID.len()];
    let original_group_output = group_output;
    let mut absolute_descriptor_length = size_of::<SecurityDescriptor>() as u32;
    let mut dacl_length = DACL.len() as u32;
    let mut sacl_length = SACL.len() as u32;
    let mut owner_length = 0;
    let mut group_length = GROUP_SID.len() as u32;

    assert_eq!(
        rtl_self_relative_to_absolute_security_descriptor(
            Some(&source_bytes),
            Some(&mut absolute_descriptor_output),
            Some(&mut absolute_descriptor_length),
            component_output(Some(&mut dacl_output), Some(&mut dacl_length)),
            component_output(Some(&mut sacl_output), Some(&mut sacl_length)),
            component_output(None, Some(&mut owner_length)),
            component_output(Some(&mut group_output), Some(&mut group_length)),
        ),
        STATUS_BUFFER_TOO_SMALL,
        "a present owner requires safe output storage"
    );
    assert_eq!(owner_length, OWNER_SID.len() as u32);
    assert_eq!(absolute_descriptor_output, original_descriptor_output);
    assert_eq!(dacl_output, original_dacl_output);
    assert_eq!(sacl_output, original_sacl_output);
    assert_eq!(group_output, original_group_output);
}

#[test]
fn rtl_self_relative_to_absolute_sd_rejects_malformed_backing_atomically() {
    let short_header = [0; RELATIVE_HEADER_SIZE - 1];
    assert_invalid_source_is_atomic(&short_header);

    let invalid_owner_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [20, 0, 0, 0],
    );
    let mut invalid_owner = invalid_owner_header.to_vec();
    invalid_owner.push(1);
    assert_invalid_source_is_atomic(&invalid_owner);

    let invalid_group_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE,
        [0, 20, 0, 0],
    );
    let mut invalid_group = invalid_group_header.to_vec();
    invalid_group.push(1);
    assert_invalid_source_is_atomic(&invalid_group);

    let invalid_sacl_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE | SE_SACL_PRESENT,
        [0, 0, 20, 0],
    );
    let mut invalid_sacl = invalid_sacl_header.to_vec();
    invalid_sacl.extend_from_slice(&[2, 0]);
    assert_invalid_source_is_atomic(&invalid_sacl);

    let invalid_dacl_header = relative_descriptor_header(
        SECURITY_DESCRIPTOR_REVISION,
        0,
        SE_SELF_RELATIVE | SE_DACL_PRESENT,
        [0, 0, 0, 20],
    );
    let mut invalid_dacl = invalid_dacl_header.to_vec();
    invalid_dacl.extend_from_slice(&[2, 0]);
    assert_invalid_source_is_atomic(&invalid_dacl);
}
