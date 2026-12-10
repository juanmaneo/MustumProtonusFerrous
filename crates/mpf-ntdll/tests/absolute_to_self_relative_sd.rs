//! Public conformance tests for `RtlAbsoluteToSelfRelativeSD`.

use mpf_ntdll::ntstatus::{
    STATUS_BAD_DESCRIPTOR_FORMAT, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_PARAMETER,
    STATUS_INVALID_SECURITY_DESCR, STATUS_SUCCESS,
};
use mpf_ntdll::security::{
    rtl_absolute_to_self_relative_security_descriptor, AbsoluteSecurityDescriptorData,
    SECURITY_DESCRIPTOR_REVISION, SE_SELF_RELATIVE,
};

const RELATIVE_HEADER_SIZE: usize = 20;

fn empty_absolute_descriptor(control: u16) -> AbsoluteSecurityDescriptorData<'static> {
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

#[test]
fn rtl_absolute_to_self_relative_sd_queries_size_and_converts() {
    let absolute_descriptor = empty_absolute_descriptor(0);
    let mut buffer_length = 0;

    assert_eq!(
        rtl_absolute_to_self_relative_security_descriptor(
            absolute_descriptor,
            None,
            Some(&mut buffer_length)
        ),
        STATUS_BUFFER_TOO_SMALL,
        "a zero-capacity query should delegate to RtlMakeSelfRelativeSD"
    );
    assert_eq!(
        buffer_length, RELATIVE_HEADER_SIZE as u32,
        "the size query should report the 20-byte relative header"
    );

    let mut destination = [0xA5; RELATIVE_HEADER_SIZE + 4];
    buffer_length = destination.len() as u32;
    assert_eq!(
        rtl_absolute_to_self_relative_security_descriptor(
            absolute_descriptor,
            Some(&mut destination),
            Some(&mut buffer_length)
        ),
        STATUS_SUCCESS,
        "a valid absolute descriptor should convert successfully"
    );
    assert_eq!(
        &destination[..4],
        &[SECURITY_DESCRIPTOR_REVISION, 0x5A, 0, 0x80],
        "conversion should preserve the header and add SE_SELF_RELATIVE"
    );
    assert_eq!(
        &destination[4..RELATIVE_HEADER_SIZE],
        &[0; RELATIVE_HEADER_SIZE - 4],
        "a descriptor without components should have zero component offsets"
    );
    assert_eq!(
        &destination[RELATIVE_HEADER_SIZE..],
        &[0xA5; 4],
        "conversion should preserve output slack"
    );
    assert_eq!(
        buffer_length,
        (RELATIVE_HEADER_SIZE + 4) as u32,
        "successful conversion should preserve the caller's capacity"
    );
}

#[test]
fn rtl_absolute_to_self_relative_sd_rejects_relative_flag_before_output_checks() {
    let absolute_descriptor = empty_absolute_descriptor(SE_SELF_RELATIVE);
    let mut destination = [0xA5; RELATIVE_HEADER_SIZE];
    let original_destination = destination;
    let mut buffer_length = 0;

    assert_eq!(
        rtl_absolute_to_self_relative_security_descriptor(
            absolute_descriptor,
            Some(&mut destination),
            Some(&mut buffer_length)
        ),
        STATUS_BAD_DESCRIPTOR_FORMAT,
        "a self-relative source should be rejected before the size query"
    );
    assert_eq!(
        buffer_length, 0,
        "rejection should preserve the supplied length"
    );
    assert_eq!(
        destination, original_destination,
        "rejection should leave the output bytes unchanged"
    );
    assert_eq!(
        STATUS_BAD_DESCRIPTOR_FORMAT,
        0xC000_00E7u32.cast_signed(),
        "the status should match the Windows STATUS_BAD_DESCRIPTOR_FORMAT value"
    );
    assert_eq!(
        rtl_absolute_to_self_relative_security_descriptor(absolute_descriptor, None, None),
        STATUS_BAD_DESCRIPTOR_FORMAT,
        "the self-relative flag should be checked before output pointers"
    );
}

#[test]
fn rtl_absolute_to_self_relative_sd_delegates_parameter_and_descriptor_errors() {
    let absolute_descriptor = empty_absolute_descriptor(0);
    let mut destination = [0xA5; RELATIVE_HEADER_SIZE];
    let original_destination = destination;

    assert_eq!(
        rtl_absolute_to_self_relative_security_descriptor(
            absolute_descriptor,
            Some(&mut destination),
            None
        ),
        STATUS_INVALID_PARAMETER,
        "a missing length pointer should be rejected by the delegated conversion"
    );
    assert_eq!(
        destination, original_destination,
        "a missing length pointer should not modify the output"
    );

    let truncated_sid = [1];
    let malformed_descriptor = AbsoluteSecurityDescriptorData {
        owner: Some(&truncated_sid),
        ..absolute_descriptor
    };
    let mut buffer_length = RELATIVE_HEADER_SIZE as u32;
    assert_eq!(
        rtl_absolute_to_self_relative_security_descriptor(
            malformed_descriptor,
            Some(&mut destination),
            Some(&mut buffer_length)
        ),
        STATUS_INVALID_SECURITY_DESCR,
        "descriptor validation errors should propagate from the delegated conversion"
    );
    assert_eq!(
        destination, original_destination,
        "a malformed component should not modify the output"
    );
    assert_eq!(
        buffer_length, RELATIVE_HEADER_SIZE as u32,
        "a malformed component should not modify the supplied length"
    );
}
