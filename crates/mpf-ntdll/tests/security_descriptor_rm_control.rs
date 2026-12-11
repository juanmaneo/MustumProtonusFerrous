//! Public conformance tests for RM-control security-descriptor helpers.

use mpf_ntdll::security::{
    rtl_get_security_descriptor_rm_control, rtl_set_security_descriptor_rm_control,
    SecurityDescriptor, SecurityDescriptorRelative, SecurityDescriptorView,
    SecurityDescriptorViewMut, SECURITY_DESCRIPTOR_REVISION, SE_RM_CONTROL_VALID,
};

#[test]
fn rtl_get_security_descriptor_rm_control_reads_rm_byte_only_when_valid() {
    let descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0xA7,
        control: SE_RM_CONTROL_VALID | 0x0080,
        ..SecurityDescriptor::default()
    };
    let mut rm_control = 0x11;

    assert!(rtl_get_security_descriptor_rm_control(
        Some(SecurityDescriptorView::Absolute(&descriptor)),
        Some(&mut rm_control),
    ));
    assert_eq!(rm_control, 0xA7);
}

#[test]
fn rtl_get_security_descriptor_rm_control_clears_output_when_rm_control_is_absent() {
    let descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0xA7,
        control: 0x0080,
        ..SecurityDescriptor::default()
    };
    let mut rm_control = 0x11;

    assert!(!rtl_get_security_descriptor_rm_control(
        Some(SecurityDescriptorView::Absolute(&descriptor)),
        Some(&mut rm_control),
    ));
    assert_eq!(
        rm_control, 0,
        "an invalid RM-control byte is returned as zero"
    );
}

#[test]
fn rtl_get_security_descriptor_rm_control_supports_relative_storage_and_ignores_revision() {
    let descriptor = SecurityDescriptorRelative {
        revision: 2,
        sbz1: 0x5C,
        control: SE_RM_CONTROL_VALID | 0x0080 | 0x8000,
        ..SecurityDescriptorRelative::default()
    };
    let mut rm_control = 0;

    assert!(rtl_get_security_descriptor_rm_control(
        Some(SecurityDescriptorView::Relative(&descriptor)),
        Some(&mut rm_control),
    ));
    assert_eq!(rm_control, 0x5C);
}

#[test]
fn rtl_get_security_descriptor_rm_control_handles_null_arguments_without_writes() {
    let descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0xA7,
        control: SE_RM_CONTROL_VALID,
        ..SecurityDescriptor::default()
    };
    let mut rm_control = 0x11;

    assert!(!rtl_get_security_descriptor_rm_control(
        None,
        Some(&mut rm_control)
    ));
    assert_eq!(
        rm_control, 0x11,
        "a null descriptor leaves the output untouched"
    );
    assert!(!rtl_get_security_descriptor_rm_control(
        Some(SecurityDescriptorView::Absolute(&descriptor)),
        None,
    ));
}

#[test]
fn rtl_set_security_descriptor_rm_control_sets_value_and_validity_bit() {
    let mut descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0x11,
        control: 0x0080,
        ..SecurityDescriptor::default()
    };

    rtl_set_security_descriptor_rm_control(
        Some(SecurityDescriptorViewMut::Absolute(&mut descriptor)),
        Some(0xA7),
    );

    assert_eq!(descriptor.sbz1, 0xA7);
    assert_eq!(descriptor.control, SE_RM_CONTROL_VALID | 0x0080);
}

#[test]
fn rtl_set_security_descriptor_rm_control_sets_validity_even_for_zero() {
    let mut descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0xA7,
        control: 0x0080,
        ..SecurityDescriptor::default()
    };

    rtl_set_security_descriptor_rm_control(
        Some(SecurityDescriptorViewMut::Absolute(&mut descriptor)),
        Some(0),
    );

    assert_eq!(descriptor.sbz1, 0);
    assert_eq!(descriptor.control, SE_RM_CONTROL_VALID | 0x0080);
}

#[test]
fn rtl_set_security_descriptor_rm_control_clears_byte_and_only_validity_bit_for_null_value() {
    let mut descriptor = SecurityDescriptor {
        revision: 2,
        sbz1: 0xA7,
        control: SE_RM_CONTROL_VALID | 0x0080,
        ..SecurityDescriptor::default()
    };

    rtl_set_security_descriptor_rm_control(
        Some(SecurityDescriptorViewMut::Absolute(&mut descriptor)),
        None,
    );

    assert_eq!(descriptor.sbz1, 0);
    assert_eq!(descriptor.control, 0x0080);
}

#[test]
fn rtl_set_security_descriptor_rm_control_supports_relative_storage() {
    let mut descriptor = SecurityDescriptorRelative {
        revision: SECURITY_DESCRIPTOR_REVISION,
        sbz1: 0,
        control: 0x0080 | 0x8000,
        ..SecurityDescriptorRelative::default()
    };

    rtl_set_security_descriptor_rm_control(
        Some(SecurityDescriptorViewMut::Relative(&mut descriptor)),
        Some(0x39),
    );

    assert_eq!(descriptor.sbz1, 0x39);
    assert_eq!(descriptor.control, SE_RM_CONTROL_VALID | 0x0080 | 0x8000);
}

#[test]
fn rtl_set_security_descriptor_rm_control_ignores_null_descriptor() {
    rtl_set_security_descriptor_rm_control(None, Some(0xA7));
}
