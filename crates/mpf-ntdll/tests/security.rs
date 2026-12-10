//! Conformance tests for safe security helpers in `dlls/ntdll/sec.c`.

use mpf_ntdll::ntstatus::{
    STATUS_INVALID_PARAMETER, STATUS_INVALID_SECURITY_DESCR, STATUS_SUCCESS,
    STATUS_UNKNOWN_REVISION,
};
use mpf_ntdll::security::{
    rtl_are_all_accesses_granted, rtl_are_any_accesses_granted, rtl_copy_luid,
    rtl_copy_luid_and_attributes_array, rtl_create_security_descriptor, rtl_equal_luid,
    rtl_get_control_security_descriptor, rtl_get_dacl_security_descriptor,
    rtl_get_group_security_descriptor, rtl_get_owner_security_descriptor,
    rtl_get_sacl_security_descriptor, rtl_map_generic_mask, rtl_set_control_security_descriptor,
    rtl_set_dacl_security_descriptor, rtl_set_group_security_descriptor,
    rtl_set_owner_security_descriptor, rtl_set_sacl_security_descriptor,
    rtl_valid_relative_security_descriptor, rtl_valid_security_descriptor, GenericMapping, Luid,
    LuidAndAttributes, LuidArrayCopyError, SecurityDescriptor, SecurityDescriptorComponent,
    SecurityDescriptorRelative, SecurityDescriptorView, GENERIC_ALL, GENERIC_EXECUTE, GENERIC_READ,
    GENERIC_WRITE, SECURITY_DESCRIPTOR_REVISION, SE_DACL_DEFAULTED, SE_DACL_PRESENT,
    SE_GROUP_DEFAULTED, SE_OWNER_DEFAULTED, SE_SACL_DEFAULTED, SE_SACL_PRESENT, SE_SELF_RELATIVE,
};

#[test]
fn rtl_are_all_accesses_granted_matches_wine_cases() {
    let cases = [
        (0xFEDC_BA76, 0xFEDC_BA76, true),
        (0x0000_0000, 0xFEDC_BA76, false),
        (0xFEDC_BA76, 0x0000_0000, true),
        (0x0000_0000, 0x0000_0000, true),
        (0xFEDC_BA76, 0xFEDC_BA70, true),
        (0xFEDC_BA70, 0xFEDC_BA76, false),
        (0xFEDC_BA76, 0xFEDC_8A76, true),
        (0xFEDC_8A76, 0xFEDC_BA76, false),
        (0xFEDC_BA76, 0xC8C4_B242, true),
        (0xC8C4_B242, 0xFEDC_BA76, false),
    ];

    for (case_index, (granted, desired, expected)) in cases.into_iter().enumerate() {
        assert_eq!(
            rtl_are_all_accesses_granted(granted, desired),
            expected,
            "Wine RtlAreAllAccessesGranted case {case_index} should match its conformance result"
        );
    }
}

#[test]
fn rtl_are_any_accesses_granted_matches_wine_cases() {
    let cases = [
        (0xFEDC_BA76, 0xFEDC_BA76, true),
        (0x0000_0000, 0xFEDC_BA76, false),
        (0xFEDC_BA76, 0x0000_0000, false),
        (0x0000_0000, 0x0000_0000, false),
        (0xFEDC_BA76, 0x0123_4589, false),
        (0x0004_0000, 0xFEDC_BA76, true),
        (0x0004_0000, 0xFED8_BA76, false),
        (0xFEDC_BA76, 0x0004_0000, true),
        (0xFED8_BA76, 0x0004_0000, false),
    ];

    for (case_index, (granted, desired, expected)) in cases.into_iter().enumerate() {
        assert_eq!(
            rtl_are_any_accesses_granted(granted, desired),
            expected,
            "Wine RtlAreAnyAccessesGranted case {case_index} should match its conformance result"
        );
    }
}

#[test]
fn ours_map_generic_mask_replaces_all_generic_bits() {
    let mapping = GenericMapping {
        generic_read: 0x1,
        generic_write: 0x2,
        generic_execute: 0x4,
        generic_all: 0x8,
    };
    let mut mask = GENERIC_READ | GENERIC_WRITE | GENERIC_EXECUTE | GENERIC_ALL | 0x10;

    rtl_map_generic_mask(&mut mask, &mapping);

    assert_eq!(
        mask, 0x1F,
        "generic bits should be replaced with all four mappings while specific bits remain"
    );
}

#[test]
fn ours_map_generic_mask_preserves_non_generic_access() {
    let mapping = GenericMapping {
        generic_read: 0x1,
        generic_write: 0x2,
        generic_execute: 0x4,
        generic_all: 0x8,
    };
    let mut mask = 0xA5;

    rtl_map_generic_mask(&mut mask, &mapping);

    assert_eq!(
        mask, 0xA5,
        "a mask without generic bits should be left unchanged"
    );
}

#[test]
fn ours_map_generic_mask_applies_mappings_in_wine_order() {
    let mapping = GenericMapping {
        generic_read: GENERIC_WRITE,
        generic_write: 0x4,
        generic_execute: 0x8,
        generic_all: 0x10,
    };
    let mut mask = GENERIC_READ;

    rtl_map_generic_mask(&mut mask, &mapping);

    assert_eq!(
        mask, 0x4,
        "a generic bit added by the read mapping should be processed by the later write mapping"
    );
}

#[test]
fn ours_copy_luid_copies_both_fields() {
    let source = Luid {
        low_part: 0xFEDC_BA98,
        high_part: -0x1234,
    };
    let mut destination = Luid {
        low_part: 0,
        high_part: 0,
    };

    rtl_copy_luid(&mut destination, &source);

    assert_eq!(
        destination, source,
        "RtlCopyLuid should copy both the unsigned low part and signed high part"
    );
}

#[test]
fn ours_equal_luid_compares_both_fields() {
    let source = Luid {
        low_part: 0xFEDC_BA98,
        high_part: -0x1234,
    };
    let same = source;
    let different_low = Luid {
        low_part: 0xFEDC_BA99,
        high_part: -0x1234,
    };
    let different_high = Luid {
        low_part: 0xFEDC_BA98,
        high_part: 0x1234,
    };

    assert!(
        rtl_equal_luid(&source, &same),
        "LUIDs with equal low and high parts should compare equal"
    );
    assert!(
        !rtl_equal_luid(&source, &different_low),
        "a different low part should make LUIDs unequal"
    );
    assert!(
        !rtl_equal_luid(&source, &different_high),
        "a different high part should make LUIDs unequal"
    );
}

#[test]
fn ours_security_types_have_windows_c_layouts() {
    assert_eq!(
        std::mem::size_of::<GenericMapping>(),
        16,
        "GENERIC_MAPPING should contain four DWORD fields"
    );
    assert_eq!(
        std::mem::align_of::<GenericMapping>(),
        4,
        "GENERIC_MAPPING should have DWORD alignment"
    );
    assert_eq!(
        std::mem::size_of::<Luid>(),
        8,
        "LUID should contain two 32-bit fields"
    );
    assert_eq!(
        std::mem::align_of::<Luid>(),
        4,
        "LUID should have DWORD alignment"
    );
    assert_eq!(
        std::mem::size_of::<LuidAndAttributes>(),
        12,
        "LUID_AND_ATTRIBUTES should contain a LUID and a DWORD"
    );
    assert_eq!(
        std::mem::align_of::<LuidAndAttributes>(),
        4,
        "LUID_AND_ATTRIBUTES should use four-byte packing"
    );
    let expected_descriptor_layout = match std::mem::size_of::<usize>() {
        4 => (20, 4),
        8 => (40, 8),
        pointer_size => panic!("unsupported pointer width: {pointer_size} bytes"),
    };
    assert_eq!(
        std::mem::size_of::<SecurityDescriptor>(),
        expected_descriptor_layout.0,
        "SECURITY_DESCRIPTOR should have the Windows pointer-width-dependent size"
    );
    assert_eq!(
        std::mem::align_of::<SecurityDescriptor>(),
        expected_descriptor_layout.1,
        "SECURITY_DESCRIPTOR should align to its pointer fields"
    );
    assert_eq!(
        std::mem::offset_of!(SecurityDescriptor, owner),
        expected_descriptor_layout.1,
        "the owner SID pointer should follow the fixed four-byte header and padding"
    );
}

#[test]
fn ours_copy_luid_and_attributes_array_copies_only_the_requested_count() {
    let source = [
        LuidAndAttributes {
            luid: Luid {
                low_part: 1,
                high_part: -2,
            },
            attributes: 3,
        },
        LuidAndAttributes {
            luid: Luid {
                low_part: 4,
                high_part: -5,
            },
            attributes: 6,
        },
    ];
    let sentinel = LuidAndAttributes {
        luid: Luid {
            low_part: 0xAA,
            high_part: -0xAA,
        },
        attributes: 0xBB,
    };
    let mut destination = [sentinel; 3];

    assert_eq!(
        rtl_copy_luid_and_attributes_array(&source, &mut destination, 1),
        Ok(()),
        "a destination with at least one entry should accept a one-entry copy"
    );
    assert_eq!(
        destination[0], source[0],
        "the requested first entry should be copied"
    );
    assert_eq!(
        destination[1], sentinel,
        "entries after the requested count should remain unchanged"
    );
    assert_eq!(
        destination[2], sentinel,
        "destination entries beyond the count should not be overwritten"
    );
}

#[test]
fn ours_copy_luid_and_attributes_array_zero_count_touches_nothing() {
    let mut destination = [];
    assert_eq!(
        rtl_copy_luid_and_attributes_array(&[], &mut destination, 0),
        Ok(()),
        "zero entries should copy successfully without requiring storage"
    );
}

#[test]
fn ours_copy_luid_and_attributes_array_source_short_is_atomic() {
    let source = [LuidAndAttributes {
        luid: Luid {
            low_part: 1,
            high_part: 2,
        },
        attributes: 3,
    }];
    let sentinel = LuidAndAttributes {
        luid: Luid {
            low_part: 0xAA,
            high_part: -0xAA,
        },
        attributes: 0xBB,
    };
    let mut destination = [sentinel; 2];

    assert_eq!(
        rtl_copy_luid_and_attributes_array(&source, &mut destination, 2),
        Err(LuidArrayCopyError::SourceTooShort {
            required: 2,
            available: 1,
        }),
        "a source shorter than count should return its available length"
    );
    assert_eq!(
        destination, [sentinel; 2],
        "a short source should not partially update the destination"
    );
}

#[test]
fn ours_copy_luid_and_attributes_array_destination_short_is_atomic() {
    let source = [
        LuidAndAttributes {
            luid: Luid {
                low_part: 1,
                high_part: 2,
            },
            attributes: 3,
        },
        LuidAndAttributes {
            luid: Luid {
                low_part: 4,
                high_part: 5,
            },
            attributes: 6,
        },
    ];
    let sentinel = LuidAndAttributes {
        luid: Luid {
            low_part: 0xAA,
            high_part: -0xAA,
        },
        attributes: 0xBB,
    };
    let mut destination = [sentinel; 1];

    assert_eq!(
        rtl_copy_luid_and_attributes_array(&source, &mut destination, 2),
        Err(LuidArrayCopyError::DestinationTooShort {
            required: 2,
            available: 1,
        }),
        "a destination shorter than count should return its available length"
    );
    assert_eq!(
        destination, [sentinel; 1],
        "a short destination should not receive a partial copy"
    );
}

#[test]
fn ours_luid_array_copy_error_display_is_descriptive() {
    assert_eq!(
        LuidArrayCopyError::SourceTooShort {
            required: 4,
            available: 2,
        }
        .to_string(),
        "LUID array source has 2 entries, needs 4",
        "source length errors should identify their required and available counts"
    );
    assert_eq!(
        LuidArrayCopyError::DestinationTooShort {
            required: 4,
            available: 2,
        }
        .to_string(),
        "LUID array destination has 2 entries, needs 4",
        "destination length errors should identify their required and available counts"
    );
}

#[test]
fn ours_create_security_descriptor_initializes_all_fields() {
    let mut descriptor = SecurityDescriptor {
        revision: 0xFF,
        sbz1: 0xAA,
        control: 0xBEEF,
        owner: Some(std::ptr::NonNull::dangling()),
        group: Some(std::ptr::NonNull::dangling()),
        sacl: Some(std::ptr::NonNull::dangling()),
        dacl: Some(std::ptr::NonNull::dangling()),
    };

    assert_eq!(
        rtl_create_security_descriptor(&mut descriptor, u32::from(SECURITY_DESCRIPTOR_REVISION)),
        STATUS_SUCCESS,
        "revision 1 should initialize the descriptor successfully"
    );
    assert_eq!(
        descriptor,
        SecurityDescriptor {
            revision: SECURITY_DESCRIPTOR_REVISION,
            ..SecurityDescriptor::default()
        },
        "initialization should set revision 1 and zero every other field"
    );
}

#[test]
fn ours_create_security_descriptor_rejects_unknown_revision_without_mutation() {
    let original_descriptor = SecurityDescriptor {
        revision: 0xFF,
        sbz1: 0xAA,
        control: 0xBEEF,
        owner: Some(std::ptr::NonNull::dangling()),
        group: Some(std::ptr::NonNull::dangling()),
        sacl: Some(std::ptr::NonNull::dangling()),
        dacl: Some(std::ptr::NonNull::dangling()),
    };

    for revision in [0, 2, u32::MAX] {
        let mut descriptor = original_descriptor;
        assert_eq!(
            rtl_create_security_descriptor(&mut descriptor, revision),
            STATUS_UNKNOWN_REVISION,
            "unsupported revision {revision} should return STATUS_UNKNOWN_REVISION"
        );
        assert_eq!(
            descriptor, original_descriptor,
            "an unsupported revision must leave all descriptor fields unchanged"
        );
    }
}

#[test]
fn rtl_valid_security_descriptor_matches_wine_null_revision_and_created_cases() {
    let empty_descriptor = SecurityDescriptor::default();
    let unsupported_descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION + 1,
        ..SecurityDescriptor::default()
    };
    let relative_descriptor = SecurityDescriptorRelative {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: SE_SELF_RELATIVE,
        ..SecurityDescriptorRelative::default()
    };
    let unsupported_relative_descriptor = SecurityDescriptorRelative {
        revision: SECURITY_DESCRIPTOR_REVISION + 1,
        control: SE_SELF_RELATIVE,
        ..SecurityDescriptorRelative::default()
    };
    let mut initialized_descriptor = SecurityDescriptor::default();

    assert!(
        !rtl_valid_security_descriptor(None),
        "a null descriptor pointer should be invalid"
    );
    assert!(
        !rtl_valid_security_descriptor(Some(SecurityDescriptorView::Absolute(&empty_descriptor))),
        "a zeroed descriptor has revision 0 and should be invalid"
    );
    assert!(
        !rtl_valid_security_descriptor(Some(SecurityDescriptorView::Absolute(
            &unsupported_descriptor
        ))),
        "an absolute descriptor with an unsupported revision should be invalid"
    );
    assert!(
        rtl_valid_security_descriptor(Some(SecurityDescriptorView::Relative(&relative_descriptor))),
        "a self-relative descriptor with revision 1 should be valid"
    );
    assert!(
        !rtl_valid_security_descriptor(Some(SecurityDescriptorView::Relative(
            &unsupported_relative_descriptor
        ))),
        "a self-relative descriptor with an unsupported revision should be invalid"
    );
    assert_eq!(
        rtl_create_security_descriptor(
            &mut initialized_descriptor,
            u32::from(SECURITY_DESCRIPTOR_REVISION)
        ),
        STATUS_SUCCESS,
        "the conformance descriptor should initialize successfully"
    );
    assert!(
        rtl_valid_security_descriptor(Some(SecurityDescriptorView::Absolute(
            &initialized_descriptor,
        ))),
        "a revision-1 descriptor should be valid, even when its components are null"
    );
}

#[test]
fn rtl_valid_relative_security_descriptor_matches_wine_semistub_quirks() {
    let valid_relative_descriptor = SecurityDescriptorRelative {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: SE_SELF_RELATIVE,
        ..SecurityDescriptorRelative::default()
    };
    let invalid_absolute_descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION + 1,
        ..SecurityDescriptor::default()
    };

    assert!(
        rtl_valid_relative_security_descriptor(None, 0, 0),
        "Wine's comparison to STATUS_SUCCESS reports a null descriptor as valid"
    );
    assert!(
        !rtl_valid_relative_security_descriptor(
            Some(SecurityDescriptorView::Relative(&valid_relative_descriptor)),
            0,
            u32::MAX,
        ),
        "Wine rejects the revision-1 boolean result and ignores length/information"
    );
    assert!(
        rtl_valid_relative_security_descriptor(
            Some(SecurityDescriptorView::Absolute(
                &invalid_absolute_descriptor
            )),
            u32::MAX,
            0,
        ),
        "Wine accepts the false result for an unsupported revision"
    );
}

#[test]
fn rtl_get_control_security_descriptor_returns_outputs_in_wine_order() {
    let descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: 0xA55A,
        ..SecurityDescriptor::default()
    };
    let mut control_output = 0xFFFF;
    let mut revision_output = u32::MAX;

    assert_eq!(
        rtl_get_control_security_descriptor(
            SecurityDescriptorView::Absolute(&descriptor),
            &mut control_output,
            &mut revision_output,
        ),
        STATUS_SUCCESS,
        "revision 1 should return the descriptor control successfully"
    );
    assert_eq!(
        control_output, 0xA55A,
        "the descriptor control should be returned"
    );
    assert_eq!(
        revision_output,
        u32::from(SECURITY_DESCRIPTOR_REVISION),
        "the descriptor revision should be returned as a DWORD"
    );
}

#[test]
fn rtl_get_control_security_descriptor_writes_revision_before_rejecting_it() {
    let descriptor = SecurityDescriptor {
        revision: 2,
        control: 0xA55A,
        ..SecurityDescriptor::default()
    };
    let mut control_output = 0xFFFF;
    let mut revision_output = u32::MAX;

    assert_eq!(
        rtl_get_control_security_descriptor(
            SecurityDescriptorView::Absolute(&descriptor),
            &mut control_output,
            &mut revision_output,
        ),
        STATUS_UNKNOWN_REVISION,
        "an unsupported revision should return STATUS_UNKNOWN_REVISION"
    );
    assert_eq!(
        revision_output, 2,
        "Wine writes the revision before validation"
    );
    assert_eq!(
        control_output, 0xFFFF,
        "Wine leaves the control output unchanged for an unsupported revision"
    );
}

#[test]
fn rtl_get_control_security_descriptor_returns_relative_outputs_in_wine_order() {
    let descriptor = SecurityDescriptorRelative {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: SE_SELF_RELATIVE | 0x055A,
        ..SecurityDescriptorRelative::default()
    };
    let mut control_output = 0xFFFF;
    let mut revision_output = u32::MAX;

    assert_eq!(
        rtl_get_control_security_descriptor(
            SecurityDescriptorView::Relative(&descriptor),
            &mut control_output,
            &mut revision_output,
        ),
        STATUS_SUCCESS,
        "revision 1 should return the relative descriptor control successfully"
    );
    assert_eq!(
        control_output,
        SE_SELF_RELATIVE | 0x055A,
        "the relative descriptor control should be returned unchanged"
    );
    assert_eq!(
        revision_output,
        u32::from(SECURITY_DESCRIPTOR_REVISION),
        "the relative descriptor revision should be returned as a DWORD"
    );
}

#[test]
fn rtl_get_control_security_descriptor_writes_relative_revision_before_rejecting_it() {
    let descriptor = SecurityDescriptorRelative {
        revision: 2,
        control: SE_SELF_RELATIVE | 0x055A,
        ..SecurityDescriptorRelative::default()
    };
    let mut control_output = 0xFFFF;
    let mut revision_output = u32::MAX;

    assert_eq!(
        rtl_get_control_security_descriptor(
            SecurityDescriptorView::Relative(&descriptor),
            &mut control_output,
            &mut revision_output,
        ),
        STATUS_UNKNOWN_REVISION,
        "an unsupported relative revision should return STATUS_UNKNOWN_REVISION"
    );
    assert_eq!(
        revision_output, 2,
        "Wine writes the relative revision before validation"
    );
    assert_eq!(
        control_output, 0xFFFF,
        "Wine leaves the control output unchanged for an unsupported relative revision"
    );
}

#[test]
fn rtl_set_control_security_descriptor_updates_only_selected_mutable_bits() {
    let mut descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: 0x0004 | 0x0040 | 0x0100 | 0x0800,
        ..SecurityDescriptor::default()
    };

    assert_eq!(
        rtl_set_control_security_descriptor(
            &mut descriptor,
            0x0100 | 0x0200 | 0x0800,
            0x0200 | 0x0800
        ),
        STATUS_SUCCESS,
        "mutable bits should be set or cleared according to the two masks"
    );
    assert_eq!(
        descriptor.control,
        0x0004 | 0x0040 | 0x0200 | 0x0800,
        "unselected bits should be preserved while selected bits are updated"
    );
}

#[test]
fn rtl_set_control_security_descriptor_rejects_immutable_bits_without_mutation() {
    const IMMUTABLE_BITS: [u16; 8] = [
        0x0001, 0x0002, 0x0004, 0x0008, 0x0010, 0x0020, 0x4000, 0x8000,
    ];
    let original_control = 0xA5A5;

    for immutable_bit in IMMUTABLE_BITS {
        let mut interest_descriptor = SecurityDescriptor {
            control: original_control,
            ..SecurityDescriptor::default()
        };
        assert_eq!(
            rtl_set_control_security_descriptor(&mut interest_descriptor, immutable_bit, 0),
            STATUS_INVALID_PARAMETER,
            "an immutable bit in the interest mask should be rejected"
        );
        assert_eq!(
            interest_descriptor.control, original_control,
            "a rejected interest mask must leave the descriptor unchanged"
        );

        let mut set_descriptor = SecurityDescriptor {
            control: original_control,
            ..SecurityDescriptor::default()
        };
        assert_eq!(
            rtl_set_control_security_descriptor(&mut set_descriptor, 0, immutable_bit),
            STATUS_INVALID_PARAMETER,
            "an immutable bit in the set mask should be rejected even when unselected"
        );
        assert_eq!(
            set_descriptor.control, original_control,
            "a rejected set mask must leave the descriptor unchanged"
        );
    }
}

#[test]
fn rtl_set_dacl_security_descriptor_sets_pointer_and_defaulted_state() {
    let mut descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: 0x0040,
        ..SecurityDescriptor::default()
    };

    assert_eq!(
        rtl_set_dacl_security_descriptor(
            &mut descriptor,
            true,
            Some(std::ptr::NonNull::dangling()),
            true
        ),
        STATUS_SUCCESS,
        "a present DACL should be stored with its defaulted flag"
    );
    assert_eq!(descriptor.dacl, Some(std::ptr::NonNull::dangling()));
    assert_eq!(
        descriptor.control,
        0x0040 | SE_DACL_PRESENT | SE_DACL_DEFAULTED,
        "setting a defaulted DACL should set both DACL control bits"
    );

    assert_eq!(
        rtl_set_dacl_security_descriptor(&mut descriptor, true, None, false),
        STATUS_SUCCESS,
        "a present null DACL is allowed"
    );
    assert_eq!(
        descriptor.dacl, None,
        "the null DACL pointer should be stored"
    );
    assert_eq!(
        descriptor.control,
        0x0040 | SE_DACL_PRESENT,
        "a non-defaulted DACL should clear only the defaulted bit"
    );
}

#[test]
fn rtl_set_dacl_security_descriptor_clears_only_presence_when_absent() {
    let stored_dacl = Some(std::ptr::NonNull::dangling());
    let mut descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: 0x0040 | SE_DACL_PRESENT | SE_DACL_DEFAULTED,
        dacl: stored_dacl,
        ..SecurityDescriptor::default()
    };

    assert_eq!(
        rtl_set_dacl_security_descriptor(&mut descriptor, false, None, false),
        STATUS_SUCCESS,
        "an absent DACL should clear its presence flag"
    );
    assert_eq!(
        descriptor.dacl, stored_dacl,
        "Wine retains the stored DACL pointer"
    );
    assert_eq!(
        descriptor.control,
        0x0040 | SE_DACL_DEFAULTED,
        "Wine retains the defaulted flag while clearing only DACL_PRESENT"
    );
}

#[test]
fn rtl_set_dacl_security_descriptor_rejects_invalid_and_relative_descriptors() {
    let mut unknown_revision = SecurityDescriptor {
        revision: 2,
        control: SE_SELF_RELATIVE,
        dacl: Some(std::ptr::NonNull::dangling()),
        ..SecurityDescriptor::default()
    };
    let original_unknown_revision = unknown_revision;
    assert_eq!(
        rtl_set_dacl_security_descriptor(&mut unknown_revision, true, None, true),
        STATUS_UNKNOWN_REVISION,
        "revision validation should precede the self-relative check"
    );
    assert_eq!(unknown_revision, original_unknown_revision);

    let mut self_relative = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: SE_SELF_RELATIVE,
        dacl: Some(std::ptr::NonNull::dangling()),
        ..SecurityDescriptor::default()
    };
    let original_self_relative = self_relative;
    assert_eq!(
        rtl_set_dacl_security_descriptor(&mut self_relative, true, None, true),
        STATUS_INVALID_SECURITY_DESCR,
        "a revision-1 self-relative descriptor should be rejected"
    );
    assert_eq!(self_relative, original_self_relative);
}

#[test]
fn rtl_set_owner_security_descriptor_updates_sid_and_defaulted_bit() {
    let mut descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: 0x0040,
        ..SecurityDescriptor::default()
    };

    assert_eq!(
        rtl_set_owner_security_descriptor(
            &mut descriptor,
            Some(std::ptr::NonNull::dangling()),
            true
        ),
        STATUS_SUCCESS,
        "a valid absolute descriptor should accept its owner SID and defaulted flag"
    );
    assert_eq!(
        descriptor.owner,
        Some(std::ptr::NonNull::dangling()),
        "the owner SID pointer should be stored"
    );
    assert_eq!(
        descriptor.control,
        0x0040 | SE_OWNER_DEFAULTED,
        "setting the defaulted value should preserve other control bits"
    );

    assert_eq!(
        rtl_set_owner_security_descriptor(&mut descriptor, None, false),
        STATUS_SUCCESS,
        "a null owner SID pointer should be accepted"
    );
    assert_eq!(
        descriptor.owner, None,
        "the null owner pointer should be stored"
    );
    assert_eq!(
        descriptor.control, 0x0040,
        "a non-defaulted owner should clear only OWNER_DEFAULTED"
    );
}

#[test]
fn rtl_set_owner_security_descriptor_rejects_unknown_revision_and_relative_descriptor() {
    let mut unknown_revision = SecurityDescriptor {
        revision: 2,
        control: SE_SELF_RELATIVE,
        owner: Some(std::ptr::NonNull::dangling()),
        ..SecurityDescriptor::default()
    };
    let original_unknown_revision = unknown_revision;
    assert_eq!(
        rtl_set_owner_security_descriptor(&mut unknown_revision, None, false),
        STATUS_UNKNOWN_REVISION,
        "revision validation should precede the self-relative check"
    );
    assert_eq!(unknown_revision, original_unknown_revision);

    let mut self_relative = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: SE_SELF_RELATIVE,
        owner: Some(std::ptr::NonNull::dangling()),
        ..SecurityDescriptor::default()
    };
    let original_self_relative = self_relative;
    assert_eq!(
        rtl_set_owner_security_descriptor(&mut self_relative, None, false),
        STATUS_INVALID_SECURITY_DESCR,
        "a revision-1 self-relative descriptor should be rejected"
    );
    assert_eq!(self_relative, original_self_relative);
}

#[test]
fn rtl_set_group_security_descriptor_updates_sid_and_defaulted_bit() {
    let mut descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: 0x0040,
        ..SecurityDescriptor::default()
    };

    assert_eq!(
        rtl_set_group_security_descriptor(
            &mut descriptor,
            Some(std::ptr::NonNull::dangling()),
            true
        ),
        STATUS_SUCCESS,
        "a valid absolute descriptor should accept its group SID and defaulted flag"
    );
    assert_eq!(
        descriptor.group,
        Some(std::ptr::NonNull::dangling()),
        "the group SID pointer should be stored"
    );
    assert_eq!(
        descriptor.control,
        0x0040 | SE_GROUP_DEFAULTED,
        "setting the defaulted value should preserve other control bits"
    );

    assert_eq!(
        rtl_set_group_security_descriptor(&mut descriptor, None, false),
        STATUS_SUCCESS,
        "a null group SID pointer should be accepted"
    );
    assert_eq!(
        descriptor.group, None,
        "the null group pointer should be stored"
    );
    assert_eq!(
        descriptor.control, 0x0040,
        "a non-defaulted group should clear only GROUP_DEFAULTED"
    );
}

#[test]
fn rtl_set_group_security_descriptor_rejects_unknown_revision_and_relative_descriptor() {
    let mut unknown_revision = SecurityDescriptor {
        revision: 2,
        control: SE_SELF_RELATIVE,
        group: Some(std::ptr::NonNull::dangling()),
        ..SecurityDescriptor::default()
    };
    let original_unknown_revision = unknown_revision;
    assert_eq!(
        rtl_set_group_security_descriptor(&mut unknown_revision, None, false),
        STATUS_UNKNOWN_REVISION,
        "revision validation should precede the self-relative check"
    );
    assert_eq!(unknown_revision, original_unknown_revision);

    let mut self_relative = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: SE_SELF_RELATIVE,
        group: Some(std::ptr::NonNull::dangling()),
        ..SecurityDescriptor::default()
    };
    let original_self_relative = self_relative;
    assert_eq!(
        rtl_set_group_security_descriptor(&mut self_relative, None, false),
        STATUS_INVALID_SECURITY_DESCR,
        "a revision-1 self-relative descriptor should be rejected"
    );
    assert_eq!(self_relative, original_self_relative);
}

#[test]
fn rtl_set_sacl_security_descriptor_sets_pointer_and_defaulted_state() {
    let mut descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: 0x0040,
        ..SecurityDescriptor::default()
    };

    assert_eq!(
        rtl_set_sacl_security_descriptor(
            &mut descriptor,
            true,
            Some(std::ptr::NonNull::dangling()),
            true
        ),
        STATUS_SUCCESS,
        "a present SACL should be stored with its defaulted flag"
    );
    assert_eq!(descriptor.sacl, Some(std::ptr::NonNull::dangling()));
    assert_eq!(
        descriptor.control,
        0x0040 | SE_SACL_PRESENT | SE_SACL_DEFAULTED,
        "setting a defaulted SACL should set both SACL control bits"
    );

    assert_eq!(
        rtl_set_sacl_security_descriptor(&mut descriptor, true, None, false),
        STATUS_SUCCESS,
        "a present null SACL is allowed"
    );
    assert_eq!(
        descriptor.sacl, None,
        "the null SACL pointer should be stored"
    );
    assert_eq!(
        descriptor.control,
        0x0040 | SE_SACL_PRESENT,
        "a non-defaulted SACL should clear only the defaulted bit"
    );
}

#[test]
fn rtl_set_sacl_security_descriptor_clears_only_presence_when_absent() {
    let stored_sacl = Some(std::ptr::NonNull::dangling());
    let mut descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: 0x0040 | SE_SACL_PRESENT | SE_SACL_DEFAULTED,
        sacl: stored_sacl,
        ..SecurityDescriptor::default()
    };

    assert_eq!(
        rtl_set_sacl_security_descriptor(&mut descriptor, false, None, false),
        STATUS_SUCCESS,
        "an absent SACL should clear its presence flag"
    );
    assert_eq!(
        descriptor.sacl, stored_sacl,
        "Wine retains the stored SACL pointer"
    );
    assert_eq!(
        descriptor.control,
        0x0040 | SE_SACL_DEFAULTED,
        "Wine retains the defaulted flag while clearing only SACL_PRESENT"
    );
}

#[test]
fn rtl_set_sacl_security_descriptor_rejects_unknown_revision_and_relative_descriptor() {
    let mut unknown_revision = SecurityDescriptor {
        revision: 2,
        control: SE_SELF_RELATIVE,
        sacl: Some(std::ptr::NonNull::dangling()),
        ..SecurityDescriptor::default()
    };
    let original_unknown_revision = unknown_revision;
    assert_eq!(
        rtl_set_sacl_security_descriptor(&mut unknown_revision, true, None, true),
        STATUS_UNKNOWN_REVISION,
        "revision validation should precede the self-relative check"
    );
    assert_eq!(unknown_revision, original_unknown_revision);

    let mut self_relative = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: SE_SELF_RELATIVE,
        sacl: Some(std::ptr::NonNull::dangling()),
        ..SecurityDescriptor::default()
    };
    let original_self_relative = self_relative;
    assert_eq!(
        rtl_set_sacl_security_descriptor(&mut self_relative, true, None, true),
        STATUS_INVALID_SECURITY_DESCR,
        "a revision-1 self-relative descriptor should be rejected"
    );
    assert_eq!(self_relative, original_self_relative);
}

#[test]
fn security_descriptor_relative_has_windows_c_layout() {
    assert_eq!(
        std::mem::size_of::<SecurityDescriptorRelative>(),
        20,
        "SECURITY_DESCRIPTOR_RELATIVE should contain a four-byte header and four DWORD offsets"
    );
    assert_eq!(
        std::mem::align_of::<SecurityDescriptorRelative>(),
        4,
        "SECURITY_DESCRIPTOR_RELATIVE should use DWORD alignment"
    );
    assert_eq!(
        std::mem::offset_of!(SecurityDescriptorRelative, owner_offset),
        4,
        "the first component offset should follow the four-byte header"
    );
    assert_eq!(
        std::mem::offset_of!(SecurityDescriptorRelative, dacl_offset),
        16,
        "the final component offset should occupy the last DWORD"
    );
}

#[test]
fn rtl_get_owner_security_descriptor_returns_absolute_pointer_and_defaulted_flag() {
    let owner_pointer: std::ptr::NonNull<std::ffi::c_void> = std::ptr::NonNull::dangling();
    let absolute_descriptor = SecurityDescriptor {
        revision: 0,
        control: SE_OWNER_DEFAULTED,
        owner: Some(owner_pointer),
        ..SecurityDescriptor::default()
    };
    let mut owner_output = SecurityDescriptorComponent::RelativeOffset(Some(0x24));
    let mut defaulted_output = false;

    assert_eq!(
        rtl_get_owner_security_descriptor(
            Some(SecurityDescriptorView::Absolute(&absolute_descriptor)),
            Some(&mut owner_output),
            Some(&mut defaulted_output)
        ),
        STATUS_SUCCESS,
        "Wine does not validate the descriptor revision in this getter"
    );
    assert_eq!(
        owner_output,
        SecurityDescriptorComponent::AbsolutePointer(Some(owner_pointer)),
        "an absolute descriptor should return its opaque owner pointer"
    );
    assert!(
        defaulted_output,
        "the owner defaulted flag should come from the control field"
    );

    let null_owner_descriptor = SecurityDescriptor::default();
    assert_eq!(
        rtl_get_owner_security_descriptor(
            Some(SecurityDescriptorView::Absolute(&null_owner_descriptor)),
            Some(&mut owner_output),
            Some(&mut defaulted_output)
        ),
        STATUS_SUCCESS,
        "a null owner pointer is a valid getter result"
    );
    assert_eq!(
        owner_output,
        SecurityDescriptorComponent::AbsolutePointer(None),
        "a null absolute owner pointer should be preserved"
    );
    assert!(
        !defaulted_output,
        "a descriptor without OWNER_DEFAULTED should return false"
    );
}

#[test]
fn rtl_get_owner_security_descriptor_returns_self_relative_offset() {
    let relative_descriptor = SecurityDescriptorRelative {
        revision: 0,
        control: SE_SELF_RELATIVE | SE_OWNER_DEFAULTED,
        owner_offset: 24,
        ..SecurityDescriptorRelative::default()
    };
    let mut owner_output = SecurityDescriptorComponent::AbsolutePointer(None);
    let mut defaulted_output = false;

    assert_eq!(
        rtl_get_owner_security_descriptor(
            Some(SecurityDescriptorView::Relative(&relative_descriptor)),
            Some(&mut owner_output),
            Some(&mut defaulted_output)
        ),
        STATUS_SUCCESS,
        "a relative descriptor should return its owner offset without dereferencing it"
    );
    assert_eq!(
        owner_output,
        SecurityDescriptorComponent::RelativeOffset(Some(24)),
        "the owner output should retain the byte offset from the descriptor base"
    );
    assert!(
        defaulted_output,
        "the owner defaulted flag should be returned"
    );

    let relative_descriptor_without_owner = SecurityDescriptorRelative {
        control: SE_SELF_RELATIVE,
        owner_offset: 0,
        ..relative_descriptor
    };
    assert_eq!(
        rtl_get_owner_security_descriptor(
            Some(SecurityDescriptorView::Relative(
                &relative_descriptor_without_owner
            )),
            Some(&mut owner_output),
            Some(&mut defaulted_output)
        ),
        STATUS_SUCCESS,
        "a zero relative offset should represent a null owner pointer"
    );
    assert_eq!(
        owner_output,
        SecurityDescriptorComponent::RelativeOffset(None)
    );
    assert!(
        !defaulted_output,
        "the updated control flags should clear OWNER_DEFAULTED"
    );
}

#[test]
fn rtl_get_owner_security_descriptor_rejects_null_arguments_without_writes() {
    let absolute_descriptor = SecurityDescriptor::default();
    let initial_owner_output =
        SecurityDescriptorComponent::AbsolutePointer(Some(std::ptr::NonNull::dangling()));
    let mut owner_output = initial_owner_output;
    let mut defaulted_output = true;

    assert_eq!(
        rtl_get_owner_security_descriptor(
            None,
            Some(&mut owner_output),
            Some(&mut defaulted_output)
        ),
        STATUS_INVALID_PARAMETER,
        "a null descriptor pointer should be rejected"
    );
    assert_eq!(owner_output, initial_owner_output);
    assert!(defaulted_output);

    assert_eq!(
        rtl_get_owner_security_descriptor(
            Some(SecurityDescriptorView::Absolute(&absolute_descriptor)),
            None,
            Some(&mut defaulted_output)
        ),
        STATUS_INVALID_PARAMETER,
        "a null owner output should be rejected"
    );
    assert_eq!(owner_output, initial_owner_output);
    assert!(defaulted_output);

    assert_eq!(
        rtl_get_owner_security_descriptor(
            Some(SecurityDescriptorView::Absolute(&absolute_descriptor)),
            Some(&mut owner_output),
            None
        ),
        STATUS_INVALID_PARAMETER,
        "a null defaulted output should be rejected"
    );
    assert_eq!(owner_output, initial_owner_output);
    assert!(defaulted_output);
}

#[test]
fn rtl_get_group_security_descriptor_returns_absolute_pointer_and_defaulted_flag() {
    let group_pointer: std::ptr::NonNull<std::ffi::c_void> = std::ptr::NonNull::dangling();
    let absolute_descriptor = SecurityDescriptor {
        revision: 0,
        control: SE_GROUP_DEFAULTED,
        group: Some(group_pointer),
        ..SecurityDescriptor::default()
    };
    let mut group_output = SecurityDescriptorComponent::RelativeOffset(Some(0x24));
    let mut defaulted_output = false;

    assert_eq!(
        rtl_get_group_security_descriptor(
            Some(SecurityDescriptorView::Absolute(&absolute_descriptor)),
            Some(&mut group_output),
            Some(&mut defaulted_output)
        ),
        STATUS_SUCCESS,
        "Wine does not validate the descriptor revision in this getter"
    );
    assert_eq!(
        group_output,
        SecurityDescriptorComponent::AbsolutePointer(Some(group_pointer)),
        "an absolute descriptor should return its opaque group pointer"
    );
    assert!(
        defaulted_output,
        "the group defaulted flag should come from the control field"
    );

    let null_group_descriptor = SecurityDescriptor::default();
    assert_eq!(
        rtl_get_group_security_descriptor(
            Some(SecurityDescriptorView::Absolute(&null_group_descriptor)),
            Some(&mut group_output),
            Some(&mut defaulted_output)
        ),
        STATUS_SUCCESS,
        "a null group pointer is a valid getter result"
    );
    assert_eq!(
        group_output,
        SecurityDescriptorComponent::AbsolutePointer(None),
        "a null absolute group pointer should be preserved"
    );
    assert!(
        !defaulted_output,
        "a descriptor without GROUP_DEFAULTED should return false"
    );
}

#[test]
fn rtl_get_group_security_descriptor_returns_self_relative_offset() {
    let relative_descriptor = SecurityDescriptorRelative {
        revision: 0,
        control: SE_SELF_RELATIVE | SE_GROUP_DEFAULTED,
        group_offset: 24,
        ..SecurityDescriptorRelative::default()
    };
    let mut group_output = SecurityDescriptorComponent::AbsolutePointer(None);
    let mut defaulted_output = false;

    assert_eq!(
        rtl_get_group_security_descriptor(
            Some(SecurityDescriptorView::Relative(&relative_descriptor)),
            Some(&mut group_output),
            Some(&mut defaulted_output)
        ),
        STATUS_SUCCESS,
        "a relative descriptor should return its group offset without dereferencing it"
    );
    assert_eq!(
        group_output,
        SecurityDescriptorComponent::RelativeOffset(Some(24)),
        "the group output should retain the byte offset from the descriptor base"
    );
    assert!(
        defaulted_output,
        "the group defaulted flag should be returned"
    );

    let relative_descriptor_without_group = SecurityDescriptorRelative {
        control: SE_SELF_RELATIVE,
        group_offset: 0,
        ..relative_descriptor
    };
    assert_eq!(
        rtl_get_group_security_descriptor(
            Some(SecurityDescriptorView::Relative(
                &relative_descriptor_without_group
            )),
            Some(&mut group_output),
            Some(&mut defaulted_output)
        ),
        STATUS_SUCCESS,
        "a zero relative offset should represent a null group pointer"
    );
    assert_eq!(
        group_output,
        SecurityDescriptorComponent::RelativeOffset(None)
    );
    assert!(
        !defaulted_output,
        "the updated control flags should clear GROUP_DEFAULTED"
    );
}

#[test]
fn rtl_get_group_security_descriptor_rejects_null_arguments_without_writes() {
    let absolute_descriptor = SecurityDescriptor::default();
    let initial_group_output =
        SecurityDescriptorComponent::AbsolutePointer(Some(std::ptr::NonNull::dangling()));
    let mut group_output = initial_group_output;
    let mut defaulted_output = true;

    assert_eq!(
        rtl_get_group_security_descriptor(
            None,
            Some(&mut group_output),
            Some(&mut defaulted_output)
        ),
        STATUS_INVALID_PARAMETER,
        "a null descriptor pointer should be rejected"
    );
    assert_eq!(group_output, initial_group_output);
    assert!(defaulted_output);

    assert_eq!(
        rtl_get_group_security_descriptor(
            Some(SecurityDescriptorView::Absolute(&absolute_descriptor)),
            None,
            Some(&mut defaulted_output)
        ),
        STATUS_INVALID_PARAMETER,
        "a null group output should be rejected"
    );
    assert_eq!(group_output, initial_group_output);
    assert!(defaulted_output);

    assert_eq!(
        rtl_get_group_security_descriptor(
            Some(SecurityDescriptorView::Absolute(&absolute_descriptor)),
            Some(&mut group_output),
            None
        ),
        STATUS_INVALID_PARAMETER,
        "a null defaulted output should be rejected"
    );
    assert_eq!(group_output, initial_group_output);
    assert!(defaulted_output);
}

#[test]
fn rtl_get_dacl_security_descriptor_returns_absolute_dacl_outputs() {
    let dacl_pointer: std::ptr::NonNull<std::ffi::c_void> = std::ptr::NonNull::dangling();
    let absolute_descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: SE_DACL_PRESENT | SE_DACL_DEFAULTED,
        dacl: Some(dacl_pointer),
        ..SecurityDescriptor::default()
    };
    let mut dacl_present_output = false;
    let mut dacl_output = SecurityDescriptorComponent::RelativeOffset(Some(0x24));
    let mut dacl_defaulted_output = false;

    assert_eq!(
        rtl_get_dacl_security_descriptor(
            SecurityDescriptorView::Absolute(&absolute_descriptor),
            &mut dacl_present_output,
            &mut dacl_output,
            &mut dacl_defaulted_output
        ),
        STATUS_SUCCESS,
        "a revision-1 descriptor should return its DACL outputs"
    );
    assert!(
        dacl_present_output,
        "DACL_PRESENT should be returned as true"
    );
    assert_eq!(
        dacl_output,
        SecurityDescriptorComponent::AbsolutePointer(Some(dacl_pointer)),
        "the absolute DACL pointer should be returned"
    );
    assert!(
        dacl_defaulted_output,
        "DACL_DEFAULTED should be returned when DACL_PRESENT is set"
    );
}

#[test]
fn rtl_get_dacl_security_descriptor_clears_outputs_when_dacl_is_absent() {
    let dacl_pointer: std::ptr::NonNull<std::ffi::c_void> = std::ptr::NonNull::dangling();
    let absolute_descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: SE_DACL_DEFAULTED,
        dacl: Some(dacl_pointer),
        ..SecurityDescriptor::default()
    };
    let mut dacl_present_output = true;
    let mut dacl_output = SecurityDescriptorComponent::AbsolutePointer(Some(dacl_pointer));
    let mut dacl_defaulted_output = true;

    assert_eq!(
        rtl_get_dacl_security_descriptor(
            SecurityDescriptorView::Absolute(&absolute_descriptor),
            &mut dacl_present_output,
            &mut dacl_output,
            &mut dacl_defaulted_output
        ),
        STATUS_SUCCESS,
        "an absent DACL is a successful query"
    );
    assert!(!dacl_present_output);
    assert_eq!(
        dacl_output,
        SecurityDescriptorComponent::AbsolutePointer(None),
        "Wine clears the DACL output even if a pointer is stored"
    );
    assert!(
        !dacl_defaulted_output,
        "Wine clears DACL_DEFAULTED when DACL_PRESENT is not set"
    );
}

#[test]
fn rtl_get_dacl_security_descriptor_returns_relative_dacl_offset() {
    let relative_descriptor = SecurityDescriptorRelative {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: SE_SELF_RELATIVE | SE_DACL_PRESENT | SE_DACL_DEFAULTED,
        dacl_offset: 24,
        ..SecurityDescriptorRelative::default()
    };
    let mut dacl_present_output = false;
    let mut dacl_output = SecurityDescriptorComponent::AbsolutePointer(None);
    let mut dacl_defaulted_output = false;

    assert_eq!(
        rtl_get_dacl_security_descriptor(
            SecurityDescriptorView::Relative(&relative_descriptor),
            &mut dacl_present_output,
            &mut dacl_output,
            &mut dacl_defaulted_output
        ),
        STATUS_SUCCESS,
        "a self-relative descriptor should return its DACL offset"
    );
    assert!(dacl_present_output);
    assert_eq!(
        dacl_output,
        SecurityDescriptorComponent::RelativeOffset(Some(24))
    );
    assert!(dacl_defaulted_output);

    let relative_descriptor_without_dacl = SecurityDescriptorRelative {
        control: SE_SELF_RELATIVE | SE_DACL_PRESENT,
        dacl_offset: 0,
        ..relative_descriptor
    };
    assert_eq!(
        rtl_get_dacl_security_descriptor(
            SecurityDescriptorView::Relative(&relative_descriptor_without_dacl),
            &mut dacl_present_output,
            &mut dacl_output,
            &mut dacl_defaulted_output
        ),
        STATUS_SUCCESS,
        "a present relative DACL with offset zero should return a null component"
    );
    assert!(dacl_present_output);
    assert_eq!(
        dacl_output,
        SecurityDescriptorComponent::RelativeOffset(None)
    );
    assert!(!dacl_defaulted_output);
}

#[test]
fn rtl_get_dacl_security_descriptor_preserves_outputs_for_unknown_revision() {
    let absolute_descriptor = SecurityDescriptor {
        revision: 2,
        control: SE_DACL_PRESENT | SE_DACL_DEFAULTED,
        dacl: Some(std::ptr::NonNull::dangling()),
        ..SecurityDescriptor::default()
    };
    let mut dacl_present_output = false;
    let mut dacl_output = SecurityDescriptorComponent::RelativeOffset(Some(0x24));
    let mut dacl_defaulted_output = false;

    assert_eq!(
        rtl_get_dacl_security_descriptor(
            SecurityDescriptorView::Absolute(&absolute_descriptor),
            &mut dacl_present_output,
            &mut dacl_output,
            &mut dacl_defaulted_output
        ),
        STATUS_UNKNOWN_REVISION,
        "an unsupported revision should return STATUS_UNKNOWN_REVISION"
    );
    assert!(!dacl_present_output);
    assert_eq!(
        dacl_output,
        SecurityDescriptorComponent::RelativeOffset(Some(0x24))
    );
    assert!(!dacl_defaulted_output);
}

#[test]
fn rtl_get_sacl_security_descriptor_returns_absolute_sacl_outputs() {
    let sacl_pointer: std::ptr::NonNull<std::ffi::c_void> = std::ptr::NonNull::dangling();
    let absolute_descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: SE_SACL_PRESENT | SE_SACL_DEFAULTED,
        sacl: Some(sacl_pointer),
        ..SecurityDescriptor::default()
    };
    let mut sacl_present_output = false;
    let mut sacl_output = SecurityDescriptorComponent::RelativeOffset(Some(0x24));
    let mut sacl_defaulted_output = false;

    assert_eq!(
        rtl_get_sacl_security_descriptor(
            SecurityDescriptorView::Absolute(&absolute_descriptor),
            &mut sacl_present_output,
            &mut sacl_output,
            &mut sacl_defaulted_output
        ),
        STATUS_SUCCESS,
        "a revision-1 descriptor should return its SACL outputs"
    );
    assert!(
        sacl_present_output,
        "SACL_PRESENT should be returned as true"
    );
    assert_eq!(
        sacl_output,
        SecurityDescriptorComponent::AbsolutePointer(Some(sacl_pointer)),
        "the absolute SACL pointer should be returned"
    );
    assert!(
        sacl_defaulted_output,
        "SACL_DEFAULTED should be returned when SACL_PRESENT is set"
    );
}

#[test]
fn rtl_get_sacl_security_descriptor_preserves_pointer_and_defaulted_when_absent() {
    let sacl_pointer: std::ptr::NonNull<std::ffi::c_void> = std::ptr::NonNull::dangling();
    let absolute_descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: SE_SACL_DEFAULTED,
        sacl: Some(sacl_pointer),
        ..SecurityDescriptor::default()
    };
    let mut sacl_present_output = true;
    let initial_sacl_output = SecurityDescriptorComponent::RelativeOffset(Some(0x24));
    let mut sacl_output = initial_sacl_output;
    let mut sacl_defaulted_output = true;

    assert_eq!(
        rtl_get_sacl_security_descriptor(
            SecurityDescriptorView::Absolute(&absolute_descriptor),
            &mut sacl_present_output,
            &mut sacl_output,
            &mut sacl_defaulted_output
        ),
        STATUS_SUCCESS,
        "an absent SACL is a successful query"
    );
    assert!(
        !sacl_present_output,
        "SACL_PRESENT should be returned as false"
    );
    assert_eq!(
        sacl_output, initial_sacl_output,
        "Wine leaves the SACL output untouched when SACL_PRESENT is clear"
    );
    assert!(
        sacl_defaulted_output,
        "Wine also leaves the defaulted output untouched when SACL_PRESENT is clear"
    );
}

#[test]
fn rtl_get_sacl_security_descriptor_returns_relative_sacl_offset() {
    let relative_descriptor = SecurityDescriptorRelative {
        revision: SECURITY_DESCRIPTOR_REVISION,
        control: SE_SELF_RELATIVE | SE_SACL_PRESENT | SE_SACL_DEFAULTED,
        sacl_offset: 24,
        ..SecurityDescriptorRelative::default()
    };
    let mut sacl_present_output = false;
    let mut sacl_output = SecurityDescriptorComponent::AbsolutePointer(None);
    let mut sacl_defaulted_output = false;

    assert_eq!(
        rtl_get_sacl_security_descriptor(
            SecurityDescriptorView::Relative(&relative_descriptor),
            &mut sacl_present_output,
            &mut sacl_output,
            &mut sacl_defaulted_output
        ),
        STATUS_SUCCESS,
        "a self-relative descriptor should return its SACL offset"
    );
    assert!(sacl_present_output);
    assert_eq!(
        sacl_output,
        SecurityDescriptorComponent::RelativeOffset(Some(24))
    );
    assert!(sacl_defaulted_output);

    let relative_descriptor_with_null_sacl = SecurityDescriptorRelative {
        sacl_offset: 0,
        ..relative_descriptor
    };
    assert_eq!(
        rtl_get_sacl_security_descriptor(
            SecurityDescriptorView::Relative(&relative_descriptor_with_null_sacl),
            &mut sacl_present_output,
            &mut sacl_output,
            &mut sacl_defaulted_output
        ),
        STATUS_SUCCESS,
        "a present relative SACL with offset zero should return a null component"
    );
    assert!(sacl_present_output);
    assert_eq!(
        sacl_output,
        SecurityDescriptorComponent::RelativeOffset(None)
    );
    assert!(sacl_defaulted_output);
}

#[test]
fn rtl_get_sacl_security_descriptor_preserves_outputs_for_unknown_revision() {
    let absolute_descriptor = SecurityDescriptor {
        revision: 2,
        control: SE_SACL_PRESENT | SE_SACL_DEFAULTED,
        sacl: Some(std::ptr::NonNull::dangling()),
        ..SecurityDescriptor::default()
    };
    let mut sacl_present_output = false;
    let initial_sacl_output = SecurityDescriptorComponent::RelativeOffset(Some(0x24));
    let mut sacl_output = initial_sacl_output;
    let mut sacl_defaulted_output = false;

    assert_eq!(
        rtl_get_sacl_security_descriptor(
            SecurityDescriptorView::Absolute(&absolute_descriptor),
            &mut sacl_present_output,
            &mut sacl_output,
            &mut sacl_defaulted_output
        ),
        STATUS_UNKNOWN_REVISION,
        "an unsupported revision should return STATUS_UNKNOWN_REVISION"
    );
    assert!(!sacl_present_output);
    assert_eq!(sacl_output, initial_sacl_output);
    assert!(!sacl_defaulted_output);
}
