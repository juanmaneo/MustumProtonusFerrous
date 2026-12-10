//! Integration tests for `mpf_ntdll::port`.
//!
//! Tests named `test_nt_port_*` port one case from Wine's
//! `dlls/ntdll/tests/port.c`. Tests named `ours_*` check behaviour of the
//! message model that the Wine test does not reach.
//!
//! # Skipped Wine cases
//!
//! - `init_function_ptrs` (lines 137-166). It loads `ntdll.dll` and looks up
//!   the port exports. The crate has no export table.
//! - `ProcessConnectionRequest` (lines 168-190) and the accept and complete
//!   calls in it. `NtAcceptConnectPort` and `NtCompleteConnectPort` are
//!   `STATUS_NOT_IMPLEMENTED` stubs in Wine 11.22.
//! - `ProcessLpcRequest` (lines 192-225) and its `NtReplyPort` call. The stub
//!   returns `STATUS_NOT_IMPLEMENTED`. The message checks are covered by
//!   `test_nt_port_request_data_roundtrip` and `test_nt_port_reply_roundtrip`.
//! - `test_ports_client` (lines 228-308). Its `NtConnectPort`,
//!   `NtRegisterThreadTerminatePort`, `NtRequestPort` and
//!   `NtRequestWaitReplyPort` calls go to the stubs. The message checks are
//!   covered by the `test_nt_port_*` tests.
//! - `test_ports_server` (lines 311-368). It calls `NtReplyWaitReceivePort` on
//!   a live port. Its `LPC_CLIENT_DIED` check (line 356) needs a completed
//!   request, which the model does not have.
//! - `START_TEST(port)` (lines 370-398). It creates `\MyPort` with
//!   `NtCreatePort`, starts a thread and waits on it. These need a live port
//!   and a thread.
//! - The native 32-bit `LPC_MESSAGE` layout used in the `else` branches (lines
//!   178, 211, 276) is covered by `Message::encode_32` and
//!   `Message::decode_32`; the port calls remain skipped with the other live
//!   endpoint behavior. The `else` at lines 350 and 387 belong to the skipped
//!   server and START_TEST code. Wine uses the 64-bit layout for Wow64.
//!
//! # Deviations from Wine
//!
//! - Wine's tests build data with `strlen(...) + 1`, so the NUL is part of
//!   `DataSize`. The model keeps the bytes as given, so the NUL stays in
//!   [`Message::data`].
//! - `MessageType` 0 is the `UNUSED_MSG_TYPE` value. The model does not
//!   rewrite the type of a sent message, so `test_nt_port_unused_type_is_zero`
//!   checks encoding only.

use std::error::Error;

use mpf_ntdll::port::{
    ClientId, Message, MessageType, PortError, MESSAGE_HEADER_LEN, MESSAGE_HEADER_LEN_32,
};

/// The header size from the `LPC_MESSAGE64` struct in `tests/port.c`. The
/// tests use this value directly so that they check the crate against the C
/// layout, not against its own constant.
const HEADER_LEN: usize = 40;

/// `offsetof(Data)` for the native 32-bit `LPC_MESSAGE` layout.
const HEADER_LEN_32: usize = 24;

/// `MAX_MESSAGE_LEN` from `tests/port.c` (line 110).
const MAX_MESSAGE_LEN: usize = 30;

/// The NUL-terminated bytes of `text`, as the test writes them with `strcpy`.
fn c_string(text: &str) -> Vec<u8> {
    let mut out = text.as_bytes().to_vec();
    out.push(0);
    out
}

/// Builds the raw header bytes followed by `body`. The fields are written from
/// the C struct, and the rest of the header is zero. `data_size`,
/// `message_size` and `message_type` are the first three `USHORT` fields.
fn raw_message(data_size: u16, message_size: u16, message_type: u16, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&message_size.to_le_bytes());
    out.extend_from_slice(&message_type.to_le_bytes());
    out.resize(HEADER_LEN, 0);
    out.extend_from_slice(body);
    out
}

/// Encodes a message that the tests expect to be valid.
fn encode_ok(message: &Message) -> Vec<u8> {
    message
        .encode()
        .expect("a message with a short payload should encode")
}

#[test]
fn test_nt_port_message_types() {
    // `LPC_*` values from port.c lines 92-102.
    let expected = [
        (0, MessageType::Unused),
        (1, MessageType::Request),
        (2, MessageType::Reply),
        (3, MessageType::Datagram),
        (4, MessageType::LostReply),
        (5, MessageType::PortClosed),
        (6, MessageType::ClientDied),
        (7, MessageType::Exception),
        (8, MessageType::DebugEvent),
        (9, MessageType::ErrorEvent),
        (10, MessageType::ConnectionRequest),
    ];
    for (value, message_type) in expected {
        assert_eq!(
            MessageType::try_from(value),
            Ok(message_type),
            "LPC type {value} should decode"
        );
        assert_eq!(
            u16::from(message_type),
            value,
            "{message_type:?} should encode as {value}"
        );
    }
}

#[test]
fn test_nt_port_request_sizes() {
    // port.c lines 254-255 and 266-267: DataSize is strlen + 1, and
    // MessageSize is FIELD_OFFSET(Data[DataSize]).
    for text in ["Request1", "Request2"] {
        let message = Message::new(MessageType::Request, &c_string(text));
        let bytes = encode_ok(&message);
        assert_eq!(
            bytes.get(0..2),
            Some(&9u16.to_le_bytes()[..]),
            "DataSize of {text} should be strlen + 1"
        );
        assert_eq!(
            bytes.get(2..4),
            Some(&49u16.to_le_bytes()[..]),
            "MessageSize of {text} should be 40 + 9"
        );
    }
}

#[test]
fn test_nt_port_max_message_len_buffer() {
    // port.c line 250: the buffer is FIELD_OFFSET(Data[MAX_MESSAGE_LEN]).
    let payload = vec![b'x'; MAX_MESSAGE_LEN];
    let message = Message::new(MessageType::Request, &payload);
    let bytes = encode_ok(&message);
    assert_eq!(
        bytes.len(),
        HEADER_LEN + MAX_MESSAGE_LEN,
        "a MAX_MESSAGE_LEN payload should occupy FIELD_OFFSET(Data[30]) bytes"
    );
    assert_eq!(
        Message::decode(&bytes).map(|decoded| decoded.data().to_vec()),
        Ok(payload),
        "the MAX_MESSAGE_LEN payload should decode unchanged"
    );
}

#[test]
fn test_nt_port_request_data_roundtrip() {
    // port.c lines 200, 215, 261 and 289: the request data is read back as
    // the NUL-terminated string that was sent.
    for text in ["Request1", "Request2"] {
        let message = Message::new(MessageType::Request, &c_string(text));
        let decoded = Message::decode(&encode_ok(&message));
        assert_eq!(
            decoded.as_ref().map(Message::data),
            Ok(c_string(text).as_slice()),
            "{text} should be read back with its NUL"
        );
    }
}

#[test]
fn test_nt_port_reply_roundtrip() {
    // port.c lines 206-208, 274 and 302: the reply is `Reply`, and its type
    // is LPC_REPLY on the receiving side.
    let reply = Message::new(MessageType::Reply, &c_string("Reply"));
    let decoded = Message::decode(&encode_ok(&reply)).expect("a reply should decode");
    assert_eq!(
        decoded.message_type,
        MessageType::Reply,
        "the reply should carry LPC_REPLY"
    );
    assert_eq!(
        decoded.data(),
        c_string("Reply").as_slice(),
        "the reply should carry the bytes Reply and a NUL"
    );
}

#[test]
fn test_nt_port_connection_request_empty_data() {
    // port.c lines 172-182: a connection request has type LPC_CONNECTION_REQUEST
    // and an empty string as its data.
    let request = Message::new(MessageType::ConnectionRequest, &[]);
    let decoded =
        Message::decode(&encode_ok(&request)).expect("a connection request should decode");
    assert_eq!(
        decoded.message_type,
        MessageType::ConnectionRequest,
        "the connection request should carry LPC_CONNECTION_REQUEST"
    );
    assert!(
        decoded.data().is_empty(),
        "the connection request should have empty data"
    );
}

#[test]
fn test_nt_port_datagram_request1() {
    // port.c lines 346-352: a LPC_DATAGRAM message carries Request1.
    let datagram = Message::new(MessageType::Datagram, &c_string("Request1"));
    let decoded = Message::decode(&encode_ok(&datagram)).expect("a datagram should decode");
    assert_eq!(
        decoded.message_type,
        MessageType::Datagram,
        "the message should carry LPC_DATAGRAM"
    );
    assert_eq!(
        decoded.data(),
        c_string("Request1").as_slice(),
        "the datagram should carry Request1 and a NUL"
    );
}

#[test]
fn test_nt_port_unused_type_is_zero() {
    // port.c lines 260 and 288: a message whose type has not been set reads
    // back as type 0.
    let message = Message::new(MessageType::Unused, &c_string("Request1"));
    let bytes = encode_ok(&message);
    assert_eq!(
        bytes.get(4..6),
        Some(&0u16.to_le_bytes()[..]),
        "an unclassified message should have MessageType 0"
    );
}

#[test]
fn ours_header_len_is_40_and_field_offsets() {
    assert_eq!(
        MESSAGE_HEADER_LEN, HEADER_LEN,
        "the header should be 40 bytes, the offset of Data in LPC_MESSAGE64"
    );
    let mut message = Message::new(MessageType::Request, &[]);
    message.client_id = ClientId {
        unique_process: 0x0102_0304_0506_0708,
        unique_thread: 0x1112_1314_1516_1718,
    };
    message.message_id = 0x2122_2324_2526_2728;
    message.section_size = 0x3132_3334_3536_3738;
    let bytes = encode_ok(&message);
    assert_eq!(
        bytes.len(),
        HEADER_LEN,
        "an empty message should be only the header"
    );
    let expected = [
        (0, 2, 0u16.to_le_bytes().to_vec()),
        (2, 4, 40u16.to_le_bytes().to_vec()),
        (4, 6, 1u16.to_le_bytes().to_vec()),
        (6, 8, 0u16.to_le_bytes().to_vec()),
        (8, 16, 0x0102_0304_0506_0708u64.to_le_bytes().to_vec()),
        (16, 24, 0x1112_1314_1516_1718u64.to_le_bytes().to_vec()),
        (24, 32, 0x2122_2324_2526_2728u64.to_le_bytes().to_vec()),
        (32, 40, 0x3132_3334_3536_3738u64.to_le_bytes().to_vec()),
    ];
    for (start, end, want) in expected {
        assert_eq!(
            bytes.get(start..end),
            Some(want.as_slice()),
            "bytes {start}..{end} should hold the header field at its C offset"
        );
    }
}

#[test]
fn ours_32_bit_layout_matches_native_lpc_message() {
    assert_eq!(
        MESSAGE_HEADER_LEN_32, HEADER_LEN_32,
        "native 32-bit LPC_MESSAGE has Data at byte 24"
    );
    let mut message = Message::new(MessageType::Request, &c_string("Request1"));
    message.client_id = ClientId {
        unique_process: 0x0102_0304,
        unique_thread: 0x1112_1314,
    };
    message.message_id = 0x2122_2324;
    message.section_size = 0x3132_3334;

    let bytes = message
        .encode_32()
        .expect("32-bit header values and a short payload should encode");
    assert_eq!(bytes.len(), HEADER_LEN_32 + 9);
    let expected = [
        (0, 2, 9u16.to_le_bytes().to_vec()),
        (2, 4, 33u16.to_le_bytes().to_vec()),
        (4, 6, 1u16.to_le_bytes().to_vec()),
        (6, 8, 0u16.to_le_bytes().to_vec()),
        (8, 12, 0x0102_0304u32.to_le_bytes().to_vec()),
        (12, 16, 0x1112_1314u32.to_le_bytes().to_vec()),
        (16, 20, 0x2122_2324u32.to_le_bytes().to_vec()),
        (20, 24, 0x3132_3334u32.to_le_bytes().to_vec()),
    ];
    for (start, end, want) in expected {
        assert_eq!(
            bytes.get(start..end),
            Some(want.as_slice()),
            "bytes {start}..{end} should hold the native 32-bit C field"
        );
    }
    assert_eq!(
        bytes.get(HEADER_LEN_32..),
        Some(c_string("Request1").as_slice()),
        "Data should start at the native 32-bit header offset"
    );
    let decoded = Message::decode_32(&bytes).expect("a native 32-bit message should decode");
    assert_eq!(
        decoded, message,
        "the 32-bit header fields should roundtrip"
    );
}

#[test]
fn ours_encode_32_rejects_header_fields_outside_u32() {
    let mut message = Message::new(MessageType::Request, &[]);
    let too_large = u64::from(u32::MAX) + 1;
    message.message_id = too_large;
    assert_eq!(
        message.encode_32(),
        Err(PortError::HeaderValueTooLarge {
            field: "MessageId",
            value: too_large,
        }),
        "a 64-bit value must not be truncated into a 32-bit LPC field"
    );
}

#[test]
fn ours_decode_rejects_each_truncated_header() {
    let bytes = encode_ok(&Message::new(MessageType::Unused, &[]));
    for len in 0..HEADER_LEN {
        let truncated = bytes
            .get(..len)
            .expect("a prefix of a valid message should exist");
        assert!(
            matches!(
                Message::decode(truncated),
                Err(PortError::TooShort { available, .. }) if available == len
            ),
            "a {len}-byte header should be rejected as too short"
        );
    }
}

#[test]
fn ours_decode_rejects_unknown_type() {
    for value in [11u16, 0xFFFF] {
        let bytes = raw_message(0, 40, value, &[]);
        assert_eq!(
            Message::decode(&bytes),
            Err(PortError::UnknownMessageType(value)),
            "type {value} is not an LPC type and should be rejected"
        );
    }
}

#[test]
fn ours_decode_rejects_small_message_size() {
    for message_size in [0u16, 39] {
        let bytes = raw_message(0, message_size, 1, &[]);
        assert_eq!(
            Message::decode(&bytes),
            Err(PortError::BadMessageSize { message_size }),
            "MessageSize {message_size} is smaller than the header"
        );
    }
}

#[test]
fn ours_decode_rejects_data_size_mismatch() {
    let bytes = raw_message(5, 49, 1, &[0; 9]);
    assert_eq!(
        Message::decode(&bytes),
        Err(PortError::DataSizeMismatch {
            data_size: 5,
            message_size: 49,
        }),
        "DataSize 5 with MessageSize 49 should be rejected"
    );
}

#[test]
fn ours_decode_rejects_truncated_body() {
    let bytes = raw_message(9, 49, 1, b"Request");
    assert_eq!(
        Message::decode(&bytes),
        Err(PortError::TooShort {
            needed: 49,
            available: 47,
        }),
        "a body shorter than DataSize should be rejected"
    );
}

#[test]
fn ours_decode_ignores_trailing_bytes() {
    let mut body = c_string("Request1");
    body.extend_from_slice(&[0xAA; 4]);
    let bytes = raw_message(9, 49, 1, &body);
    let decoded =
        Message::decode(&bytes).expect("trailing bytes after MessageSize should be ignored");
    assert_eq!(
        decoded.data(),
        c_string("Request1").as_slice(),
        "only DataSize bytes should be read"
    );
}

#[test]
fn ours_decode_accepts_empty_message() {
    let bytes = raw_message(0, 40, 10, &[]);
    let decoded = Message::decode(&bytes).expect("a header-only message should decode");
    assert_eq!(decoded.message_type, MessageType::ConnectionRequest);
    assert!(
        decoded.data().is_empty(),
        "a header-only message should have no data"
    );
}

#[test]
fn ours_encode_rejects_data_over_16_bit_data_size() {
    let message = Message::new(MessageType::Request, &vec![0u8; 65536]);
    assert_eq!(
        message.encode(),
        Err(PortError::TooLong { len: 65536 }),
        "65536 data bytes do not fit in DataSize"
    );
}

#[test]
fn ours_encode_rejects_message_over_16_bit_message_size() {
    let message = Message::new(MessageType::Request, &vec![0u8; 65520]);
    assert_eq!(
        message.encode(),
        Err(PortError::TooLong { len: 65520 }),
        "65520 data bytes fit in DataSize, but header plus data does not fit in MessageSize"
    );
}

#[test]
fn ours_encode_accepts_largest_message() {
    let payload = vec![0xABu8; 65495];
    let message = Message::new(MessageType::Datagram, &payload);
    let bytes = encode_ok(&message);
    assert_eq!(
        bytes.len(),
        65535,
        "the largest message is 65535 bytes, the 16-bit MessageSize limit"
    );
    assert_eq!(
        Message::decode(&bytes).map(|decoded| decoded.data().to_vec()),
        Ok(payload),
        "the largest message should decode unchanged"
    );
}

#[test]
fn ours_roundtrip_keeps_header_fields() {
    let mut original = Message::new(MessageType::ClientDied, &c_string("bye"));
    original.client_id = ClientId {
        unique_process: 1234,
        unique_thread: 5678,
    };
    original.message_id = 9;
    original.section_size = 4096;
    let decoded = Message::decode(&encode_ok(&original)).expect("a valid message should decode");
    assert_eq!(
        decoded, original,
        "every header field should survive encode and decode"
    );
}

#[test]
fn ours_error_display_names_the_values() {
    fn text(err: impl Error) -> String {
        err.to_string()
    }
    assert_eq!(
        text(PortError::TooShort {
            needed: 49,
            available: 47,
        }),
        "LPC message needs 49 bytes, got 47"
    );
    assert_eq!(
        text(PortError::BadMessageSize { message_size: 39 }),
        "LPC message size 39 is smaller than the header"
    );
    assert_eq!(
        text(PortError::DataSizeMismatch {
            data_size: 5,
            message_size: 49,
        }),
        "LPC data size 5 does not match message size 49"
    );
    assert_eq!(
        text(PortError::HeaderValueTooLarge {
            field: "MessageId",
            value: u64::from(u32::MAX) + 1,
        }),
        "LPC header field MessageId value 4294967296 does not fit in 32 bits"
    );
    assert_eq!(
        text(PortError::UnknownMessageType(11)),
        "unknown LPC message type 11"
    );
    assert_eq!(
        text(PortError::TooLong { len: 65536 }),
        "LPC data of 65536 bytes does not fit in a 16-bit size"
    );
}
