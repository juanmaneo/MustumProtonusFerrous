//! Integration tests for `mpf_ntdll::alpc`.
//!
//! Tests named `test_nt_alpc_*` port one case from Wine's
//! `dlls/ntdll/tests/alpc.c`. Tests named `ours_*` cover behavior of
//! `dlls/ntdll/alpc.c` and its Unix stubs that the Wine test does not reach.
//!
//! # Skipped Wine cases
//!
//! - `init_functions` and its `GetProcAddress` checks (lines 36-51), plus the
//!   `win_skip` branches (lines 122-125, 173-176, 273-276, and 378-381). This
//!   crate does not dynamically resolve ntdll exports.
//! - Handle validity, object-name collision, and duplicate-name checks (lines
//!   391-407 and 410-445, plus the handle/name checks inside the flags loop at
//!   lines 464-467). These require the wineserver object namespace.
//! - `init_port_attr` fields `SecurityQos`, `MemoryBandwidth`, and
//!   `DupObjectTypes` (lines 53-67). The pure request model only needs the
//!   fields Wine reads in the port checks.

use mpf_ntdll::alpc::{
    create_port_request, header_size, initialize_message_attribute, message_attribute_offset,
    AlpcError, MessageAttribute, MessageAttributeBuffer, PortAttributes, PortRequest,
    UnimplementedCall, MESSAGE_ATTRIBUTES_SIZE, MESSAGE_ATTRIBUTE_ALL, PORT_ATTRIBUTES_SIZE,
};
use mpf_ntdll::ntstatus::{
    STATUS_ACCESS_VIOLATION, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_PARAMETER,
    STATUS_NOT_IMPLEMENTED,
};

const ATTRIBUTES: [MessageAttribute; 7] = [
    MessageAttribute::Security,
    MessageAttribute::View,
    MessageAttribute::Context,
    MessageAttribute::Handle,
    MessageAttribute::Token,
    MessageAttribute::Direct,
    MessageAttribute::WorkOnBehalf,
];
const ATTRIBUTE_FLAGS: [u32; 8] = [
    0,
    0x0200_0000,
    0x0400_0000,
    0x0800_0000,
    0x1000_0000,
    0x2000_0000,
    0x4000_0000,
    0x8000_0000,
];

fn expected_offset(allocated: u32, attribute_flag: u32) -> Option<usize> {
    if attribute_flag == 0 {
        None
    } else {
        Some(header_size(
            allocated & !(attribute_flag | (attribute_flag - 1)),
        ))
    }
}

fn read_header(bytes: &[u8]) -> (u32, u32) {
    let allocated = bytes
        .get(0..4)
        .expect("header contains the allocated attributes")
        .try_into()
        .expect("allocated attributes contain four bytes");
    let valid = bytes
        .get(4..8)
        .expect("header contains the valid attributes")
        .try_into()
        .expect("valid attributes contain four bytes");
    (u32::from_ne_bytes(allocated), u32::from_ne_bytes(valid))
}

#[test]
fn test_nt_alpc_get_header_size() {
    for bit in 0..25 {
        assert_eq!(header_size(1_u32 << bit), MESSAGE_ATTRIBUTES_SIZE);
    }
    for attribute in ATTRIBUTES {
        assert_eq!(
            header_size(attribute.flag()),
            MESSAGE_ATTRIBUTES_SIZE + attribute.size()
        );
    }
    for first in ATTRIBUTES {
        for second in ATTRIBUTES {
            if first.flag() != second.flag() {
                assert_eq!(
                    header_size(first.flag() | second.flag()),
                    MESSAGE_ATTRIBUTES_SIZE + first.size() + second.size()
                );
            }
        }
    }
    assert_eq!(header_size(u32::MAX), 160);
}

#[test]
fn test_nt_alpc_get_message_attribute() {
    for attribute_flag in ATTRIBUTE_FLAGS {
        let mut block = vec![0_u8; header_size(MESSAGE_ATTRIBUTE_ALL)];
        let allocated_bytes = MESSAGE_ATTRIBUTE_ALL.to_ne_bytes();
        block
            .get_mut(0..4)
            .expect("block contains allocated field")
            .copy_from_slice(&allocated_bytes);
        assert_eq!(
            message_attribute_offset(&block, attribute_flag),
            expected_offset(MESSAGE_ATTRIBUTE_ALL, attribute_flag)
        );
    }

    let mut empty_attributes = vec![0_u8; MESSAGE_ATTRIBUTES_SIZE];
    assert_eq!(
        message_attribute_offset(&empty_attributes, 0x8000_0000),
        None
    );
    let zero = 0_u32.to_ne_bytes();
    empty_attributes
        .get_mut(0..4)
        .expect("block contains allocated field")
        .copy_from_slice(&zero);
    assert_eq!(
        message_attribute_offset(&empty_attributes, 0x8000_0000),
        None
    );

    let mut block = vec![0_u8; header_size(MESSAGE_ATTRIBUTE_ALL)];
    block
        .get_mut(0..4)
        .expect("block contains allocated field")
        .copy_from_slice(&MESSAGE_ATTRIBUTE_ALL.to_ne_bytes());
    assert_eq!(message_attribute_offset(&block, 0x1), None);
    for first in ATTRIBUTES {
        for second in ATTRIBUTES {
            if first.flag() != second.flag() {
                assert_eq!(
                    message_attribute_offset(&block, first.flag() | second.flag()),
                    None
                );
            }
        }
    }
}

#[test]
fn test_nt_alpc_initialize_message_attribute() {
    for attribute_flags in [
        0,
        0x0200_0000,
        0x0400_0000,
        0x0800_0000,
        0x1000_0000,
        0x2000_0000,
        0x4000_0000,
        0x8000_0000,
        u32::MAX,
    ] {
        let required_size = header_size(attribute_flags);
        assert_eq!(
            initialize_message_attribute(
                attribute_flags,
                MessageAttributeBuffer::Null {
                    size: required_size
                }
            ),
            Ok(required_size)
        );

        let mut undersized = vec![0xde_u8; required_size - 1];
        let original_undersized = undersized.clone();
        assert_eq!(
            initialize_message_attribute(
                attribute_flags,
                MessageAttributeBuffer::Bytes(&mut undersized)
            ),
            Err(AlpcError::BufferTooSmall { required_size })
        );
        assert_eq!(undersized, original_undersized);

        let mut oversized = vec![0xef_u8; required_size + 1];
        assert_eq!(
            initialize_message_attribute(
                attribute_flags,
                MessageAttributeBuffer::Bytes(&mut oversized)
            ),
            Ok(required_size)
        );
        assert_eq!(read_header(&oversized), (attribute_flags, 0));
        assert_eq!(oversized.get(required_size), Some(&0xef));

        let mut exact = vec![0xa1_u8; required_size];
        assert_eq!(
            initialize_message_attribute(
                attribute_flags,
                MessageAttributeBuffer::Bytes(&mut exact)
            ),
            Ok(required_size)
        );
        assert_eq!(read_header(&exact), (attribute_flags, 0));
        assert!(exact
            .get(MESSAGE_ATTRIBUTES_SIZE..)
            .is_some_and(|tail| { tail.iter().all(|byte| *byte == 0xa1) }));
    }

    for first in ATTRIBUTES {
        for second in ATTRIBUTES {
            if first.flag() != second.flag() {
                let attribute_flags = first.flag() | second.flag();
                let required_size = header_size(attribute_flags);
                let mut bytes = vec![0xb2_u8; required_size];
                assert_eq!(
                    initialize_message_attribute(
                        attribute_flags,
                        MessageAttributeBuffer::Bytes(&mut bytes)
                    ),
                    Ok(required_size)
                );
                assert_eq!(read_header(&bytes), (attribute_flags, 0));
            }
        }
    }
}

#[test]
fn test_nt_alpc_create_port_default_attributes() {
    let mut output_handle = 0xfeed_u64;
    assert_eq!(
        create_port_request(Some(&mut output_handle), None),
        Ok(PortRequest {
            flags: 0,
            max_message_length: 65535,
        })
    );
    assert_eq!(output_handle, 0);
}

#[test]
fn test_nt_alpc_create_port_normal_call() {
    let attributes = PortAttributes {
        flags: 0,
        max_message_length: 1024,
    };
    let mut output_handle = 0xfeed_u64;
    assert_eq!(
        create_port_request(Some(&mut output_handle), Some(&attributes)),
        Ok(PortRequest {
            flags: 0,
            max_message_length: 1024,
        })
    );
    assert_eq!(output_handle, 0);
}

#[test]
fn test_nt_alpc_create_port_flags() {
    for bit in 0..32 {
        let flags = 1_u32 << bit;
        let attributes = PortAttributes {
            flags,
            max_message_length: 1024,
        };
        let mut output_handle = 0xfeed_u64;
        if flags == 0x0010_0000 {
            assert_eq!(
                create_port_request(Some(&mut output_handle), Some(&attributes)),
                Err(AlpcError::InvalidParameter)
            );
        } else {
            assert_eq!(
                create_port_request(Some(&mut output_handle), Some(&attributes)),
                Ok(PortRequest {
                    flags,
                    max_message_length: 1024,
                })
            );
        }
        assert_eq!(output_handle, 0, "flags {flags:#x} should clear the slot");
    }
}

#[test]
fn ours_create_port_rejects_null_output_before_invalid_flags() {
    let invalid_attributes = PortAttributes {
        flags: 0x0010_0000,
        max_message_length: 1024,
    };
    assert_eq!(
        create_port_request(None, Some(&invalid_attributes)),
        Err(AlpcError::AccessViolation),
        "a null output pointer fails before flags are checked"
    );

    let mut output_handle = 0xfeed_u64;
    assert_eq!(
        create_port_request(Some(&mut output_handle), Some(&invalid_attributes)),
        Err(AlpcError::InvalidParameter),
        "a present output pointer reaches the invalid-flag check"
    );
    assert_eq!(
        output_handle, 0,
        "Wine clears the output handle before checking flags"
    );
}

#[test]
fn ours_attribute_layout_and_storage_order() {
    let expected = [
        (MessageAttribute::Security, 0x8000_0000, 24),
        (MessageAttribute::View, 0x4000_0000, 32),
        (MessageAttribute::Context, 0x2000_0000, 32),
        (MessageAttribute::Handle, 0x1000_0000, 24),
        (MessageAttribute::Token, 0x0800_0000, 24),
        (MessageAttribute::Direct, 0x0400_0000, 8),
        (MessageAttribute::WorkOnBehalf, 0x0200_0000, 8),
    ];
    let mut combined_flags = 0_u32;
    for (attribute, flag, size) in expected {
        assert_eq!(attribute.flag(), flag);
        assert_eq!(attribute.size(), size);
        combined_flags |= flag;
    }
    assert_eq!(combined_flags, MESSAGE_ATTRIBUTE_ALL);
    assert_eq!(header_size(MESSAGE_ATTRIBUTE_ALL), 160);
    assert_eq!(PORT_ATTRIBUTES_SIZE, 72);

    let mut block = vec![0_u8; header_size(MESSAGE_ATTRIBUTE_ALL)];
    block
        .get_mut(0..4)
        .expect("block contains allocated field")
        .copy_from_slice(&MESSAGE_ATTRIBUTE_ALL.to_ne_bytes());
    assert_eq!(
        message_attribute_offset(&block, MessageAttribute::Security.flag()),
        Some(8)
    );
    let work_offset = message_attribute_offset(&block, MessageAttribute::WorkOnBehalf.flag())
        .expect("allocated work-on-behalf attribute has an offset");
    assert_eq!(work_offset, 152);
    assert_eq!(work_offset + MessageAttribute::WorkOnBehalf.size(), 160);
}

#[test]
fn ours_message_attribute_offset_rejects_short_blocks_and_unknown_bits() {
    assert_eq!(message_attribute_offset(&[], 0x8000_0000), None);
    assert_eq!(message_attribute_offset(&[0, 0, 0], 0x8000_0000), None);

    let mut block = vec![0_u8; MESSAGE_ATTRIBUTES_SIZE];
    block
        .get_mut(0..4)
        .expect("block contains allocated field")
        .copy_from_slice(&1_u32.to_ne_bytes());
    assert_eq!(message_attribute_offset(&block, 0x1), None);
}

#[test]
fn ours_initialize_preserves_unknown_attribute_bits() {
    let mut bytes = vec![0_u8; MESSAGE_ATTRIBUTES_SIZE];
    assert_eq!(
        initialize_message_attribute(0x1, MessageAttributeBuffer::Bytes(&mut bytes)),
        Ok(MESSAGE_ATTRIBUTES_SIZE)
    );
    assert_eq!(read_header(&bytes), (0x1, 0));
}

#[test]
fn ours_initialize_null_buffer_reports_required_size() {
    let required_size = header_size(MessageAttribute::Security.flag());
    assert_eq!(required_size, 32);
    assert_eq!(
        initialize_message_attribute(
            MessageAttribute::Security.flag(),
            MessageAttributeBuffer::Null {
                size: required_size - 1,
            }
        ),
        Err(AlpcError::BufferTooSmall { required_size })
    );
}

#[test]
fn ours_create_port_rejects_combined_invalid_flags() {
    let attributes = PortAttributes {
        flags: 0x0010_0001,
        max_message_length: 1024,
    };
    let mut output_handle = 0xfeed_u64;
    assert_eq!(
        create_port_request(Some(&mut output_handle), Some(&attributes)),
        Err(AlpcError::InvalidParameter)
    );
    assert_eq!(output_handle, 0);
}

#[test]
fn ours_unimplemented_alpc_calls_return_not_implemented() {
    for call in [
        UnimplementedCall::AcceptConnectPort,
        UnimplementedCall::ConnectPort,
        UnimplementedCall::DisconnectPort,
        UnimplementedCall::SendWaitReceivePort,
        UnimplementedCall::ImpersonateClientOfPort,
    ] {
        assert_eq!(call.status(), STATUS_NOT_IMPLEMENTED);
    }
}

#[test]
fn ours_error_status_display_and_error_trait() {
    let access_violation = AlpcError::AccessViolation;
    assert_eq!(access_violation.status(), STATUS_ACCESS_VIOLATION);
    assert_eq!(access_violation.to_string(), "port_handle is null");

    let too_small = AlpcError::BufferTooSmall { required_size: 32 };
    assert_eq!(too_small.status(), STATUS_BUFFER_TOO_SMALL);
    assert_eq!(too_small.to_string(), "buffer too small, 32 bytes required");
    let invalid_parameter = AlpcError::InvalidParameter;
    assert_eq!(invalid_parameter.status(), STATUS_INVALID_PARAMETER);
    assert_eq!(invalid_parameter.to_string(), "invalid port flags");

    let errors: [&dyn std::error::Error; 3] = [&access_violation, &too_small, &invalid_parameter];
    for error in errors {
        assert!(!error.to_string().is_empty());
    }
}
