//! UUID string conversions from Wine's `dlls/rpcrt4/rpcrt4_main.c`.
//!
//! This is a string-only subset. It mirrors Wine's case-insensitive hex parser
//! and 8-4-4-4-12 formatting. `None` models the C API's null string, which
//! parses as the nil UUID. Allocation and RPC_STATUS constants are not ABI
//! compatible; errors are represented by `UuidError`.

/// Successful RPC operation (`RPC_S_OK`).
pub const RPC_S_OK: u32 = 0;

/// The RPC UUID string parsing error (`RPC_S_INVALID_STRING_UUID`, 1705).
pub const RPC_S_INVALID_STRING_UUID: u32 = 1705;

/// UUID fields in Windows `UUID` layout.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Uuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// Invalid UUID input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UuidError;

/// Writes the nil UUID to `out` and returns `RPC_S_OK`, like `UuidCreateNil`.
pub fn uuid_create_nil(out: &mut Uuid) -> u32 {
    *out = Uuid::default();
    RPC_S_OK
}

/// Parses Wine-compatible UUID text; `None` yields the nil UUID.
pub fn from_string(input: Option<&str>) -> Result<Uuid, UuidError> {
    let Some(input) = input else {
        return Ok(Uuid::default());
    };
    let bytes = input.as_bytes();
    if bytes.len() != 36 {
        return Err(UuidError);
    }
    if bytes[8] != b'-' || bytes[13] != b'-' || bytes[18] != b'-' || bytes[23] != b'-' {
        return Err(UuidError);
    }
    let mut nibbles = [0u8; 32];
    let mut out = 0;
    for (i, &byte) in bytes.iter().enumerate() {
        if i == 8 || i == 13 || i == 18 || i == 23 {
            continue;
        }
        nibbles[out] = hex(byte).ok_or(UuidError)?;
        out += 1;
    }
    let data1 = nibbles[0..8]
        .iter()
        .fold(0u32, |v, n| (v << 4) | u32::from(*n));
    let data2 = nibbles[8..12]
        .iter()
        .fold(0u16, |v, n| (v << 4) | u16::from(*n));
    let data3 = nibbles[12..16]
        .iter()
        .fold(0u16, |v, n| (v << 4) | u16::from(*n));
    let mut data4 = [0; 8];
    for i in 0..8 {
        data4[i] = (nibbles[16 + i * 2] << 4) | nibbles[17 + i * 2];
    }
    Ok(Uuid {
        data1,
        data2,
        data3,
        data4,
    })
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Formats a UUID as lowercase 8-4-4-4-12 text.
pub fn to_string(uuid: Option<&Uuid>) -> String {
    let uuid = uuid.copied().unwrap_or_default();
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        uuid.data1,
        uuid.data2,
        uuid.data3,
        uuid.data4[0],
        uuid.data4[1],
        uuid.data4[2],
        uuid.data4[3],
        uuid.data4[4],
        uuid.data4[5],
        uuid.data4[6],
        uuid.data4[7]
    )
}

/// Parses NUL-terminated UTF-16 UUID text. An empty slice models a null pointer.
pub fn from_string_wide(input: &[u16]) -> Result<Uuid, UuidError> {
    let len = input.iter().position(|c| *c == 0).unwrap_or(input.len());
    let bytes: Option<Vec<u8>> = input[..len].iter().map(|c| u8::try_from(*c).ok()).collect();
    if input.is_empty() {
        return Ok(Uuid::default());
    }
    match bytes {
        Some(bytes) => match std::str::from_utf8(&bytes) {
            Ok(text) => from_string(Some(text)),
            Err(_) => Err(UuidError),
        },
        None => Err(UuidError),
    }
}

/// Formats as NUL-terminated UTF-16, matching `UuidToStringW` output shape.
pub fn to_string_wide(uuid: Option<&Uuid>) -> Vec<u16> {
    to_string(uuid)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect()
}

/// Orders UUIDs field by field like `UuidCompare`; `None` models the nil UUID.
pub fn uuid_compare(a: Option<&Uuid>, b: Option<&Uuid>) -> i32 {
    let a = a.copied().unwrap_or_default();
    let b = b.copied().unwrap_or_default();
    (a.data1, a.data2, a.data3, a.data4).cmp(&(b.data1, b.data2, b.data3, b.data4)) as i32
}

/// `UuidEqual`: true when `uuid_compare` returns zero.
pub fn uuid_equal(a: Option<&Uuid>, b: Option<&Uuid>) -> bool {
    uuid_compare(a, b) == 0
}

/// `UuidIsNil`: `None` and the all-zero UUID are both nil.
pub fn uuid_is_nil(uuid: Option<&Uuid>) -> bool {
    uuid.copied().unwrap_or_default() == Uuid::default()
}

fn uuid_bytes(uuid: &Uuid) -> [u8; 16] {
    let mut bytes = [0u8; 16];
    bytes[0..4].copy_from_slice(&uuid.data1.to_le_bytes());
    bytes[4..6].copy_from_slice(&uuid.data2.to_le_bytes());
    bytes[6..8].copy_from_slice(&uuid.data3.to_le_bytes());
    bytes[8..16].copy_from_slice(&uuid.data4);
    bytes
}

/// `UuidHash` (FreeDCE checksum over the 16-byte memory image).
///
/// The C code keeps `c0`/`c1` in `short` (wrapping) and uses truncated `%`
/// followed by a `+255` fixup for negatives, which is `rem_euclid(255)`.
pub fn uuid_hash(uuid: Option<&Uuid>) -> u16 {
    let uuid = uuid.copied().unwrap_or_default();
    let mut c0: i16 = 0;
    let mut c1: i16 = 0;
    for byte in uuid_bytes(&uuid) {
        c0 = c0.wrapping_add(i16::from(byte));
        c1 = c1.wrapping_add(c0);
    }
    let x = (-i32::from(c1)).rem_euclid(255);
    let y = (i32::from(c1) - i32::from(c0)).rem_euclid(255);
    (y * 256 + x) as u16
}

/// Maps Win32 and RPC status codes to their NTSTATUS equivalents, as in
/// Wine's `I_RpcMapWin32Status`. Unknown statuses are returned unchanged.
pub fn i_rpc_map_win32_status(status: u32) -> u32 {
    match status {
        0x0000_0005 => 0xc000_0022, // ERROR_ACCESS_DENIED
        0x0000_0006 => 0xc003_0005, // ERROR_INVALID_HANDLE
        0x0000_000e => 0xc000_0017, // ERROR_OUTOFMEMORY
        0x0000_0057 => 0xc000_000d, // ERROR_INVALID_PARAMETER
        0x0000_007a => 0xc000_0023, // ERROR_INSUFFICIENT_BUFFER
        0x0000_00a4 => 0xc000_0017, // ERROR_MAX_THRDS_REACHED
        0x0000_03e6 => 0xc000_0005, // ERROR_NOACCESS
        0x0000_046a => 0xc000_0205, // ERROR_NOT_ENOUGH_SERVER_MEMORY
        0x0000_052b => 0xc000_006a, // ERROR_WRONG_PASSWORD
        0x0000_0530 => 0xc000_006f, // ERROR_INVALID_LOGON_HOURS
        0x0000_0532 => 0xc000_0071, // ERROR_PASSWORD_EXPIRED
        0x0000_0533 => 0xc000_0072, // ERROR_ACCOUNT_DISABLED
        0x0000_053a => 0xc000_0079, // ERROR_INVALID_SECURITY_DESCR
        0x0000_06a4 => 0xc002_0001, // RPC_S_INVALID_STRING_BINDING
        0x0000_06a5 => 0xc002_0002, // RPC_S_WRONG_KIND_OF_BINDING
        0x0000_06a6 => 0xc002_0003, // RPC_S_INVALID_BINDING
        0x0000_06a7 => 0xc002_0004, // RPC_S_PROTSEQ_NOT_SUPPORTED
        0x0000_06a8 => 0xc002_0005, // RPC_S_INVALID_RPC_PROTSEQ
        0x0000_06a9 => 0xc002_0006, // RPC_S_INVALID_STRING_UUID
        0x0000_06aa => 0xc002_0007, // RPC_S_INVALID_ENDPOINT_FORMAT
        0x0000_06ab => 0xc002_0008, // RPC_S_INVALID_NET_ADDR
        0x0000_06ac => 0xc002_0009, // RPC_S_NO_ENDPOINT_FOUND
        0x0000_06ad => 0xc002_000a, // RPC_S_INVALID_TIMEOUT
        0x0000_06ae => 0xc002_000b, // RPC_S_OBJECT_NOT_FOUND
        0x0000_06af => 0xc002_000c, // RPC_S_ALREADY_REGISTERED
        0x0000_06b0 => 0xc002_000d, // RPC_S_TYPE_ALREADY_REGISTERED
        0x0000_06b1 => 0xc002_000e, // RPC_S_ALREADY_LISTENING
        0x0000_06b2 => 0xc002_000f, // RPC_S_NO_PROTSEQS_REGISTERED
        0x0000_06b3 => 0xc002_0010, // RPC_S_NOT_LISTENING
        0x0000_06b4 => 0xc002_0011, // RPC_S_UNKNOWN_MGR_TYPE
        0x0000_06b5 => 0xc002_0012, // RPC_S_UNKNOWN_IF
        0x0000_06b6 => 0xc002_0013, // RPC_S_NO_BINDINGS
        0x0000_06b7 => 0xc002_0014, // RPC_S_NO_PROTSEQS
        0x0000_06b8 => 0xc002_0015, // RPC_S_CANT_CREATE_ENDPOINT
        0x0000_06b9 => 0xc002_0016, // RPC_S_OUT_OF_RESOURCES
        0x0000_06ba => 0xc002_0017, // RPC_S_SERVER_UNAVAILABLE
        0x0000_06bb => 0xc002_0018, // RPC_S_SERVER_TOO_BUSY
        0x0000_06bc => 0xc002_0019, // RPC_S_INVALID_NETWORK_OPTIONS
        0x0000_06bd => 0xc002_001a, // RPC_S_NO_CALL_ACTIVE
        0x0000_06be => 0xc002_001b, // RPC_S_CALL_FAILED
        0x0000_06bf => 0xc002_001c, // RPC_S_CALL_FAILED_DNE
        0x0000_06c0 => 0xc002_001d, // RPC_S_PROTOCOL_ERROR
        0x0000_06c2 => 0xc002_001f, // RPC_S_UNSUPPORTED_TRANS_SYN
        0x0000_06c4 => 0xc002_0021, // RPC_S_UNSUPPORTED_TYPE
        0x0000_06c5 => 0xc002_0022, // RPC_S_INVALID_TAG
        0x0000_06c6 => 0xc002_0023, // RPC_S_INVALID_BOUND
        0x0000_06c7 => 0xc002_0024, // RPC_S_NO_ENTRY_NAME
        0x0000_06c8 => 0xc002_0025, // RPC_S_INVALID_NAME_SYNTAX
        0x0000_06c9 => 0xc002_0026, // RPC_S_UNSUPPORTED_NAME_SYNTAX
        0x0000_06cb => 0xc002_0028, // RPC_S_UUID_NO_ADDRESS
        0x0000_06cc => 0xc002_0029, // RPC_S_DUPLICATE_ENDPOINT
        0x0000_06cd => 0xc002_002a, // RPC_S_UNKNOWN_AUTHN_TYPE
        0x0000_06ce => 0xc002_002b, // RPC_S_MAX_CALLS_TOO_SMALL
        0x0000_06cf => 0xc002_002c, // RPC_S_STRING_TOO_LONG
        0x0000_06d0 => 0xc002_002d, // RPC_S_PROTSEQ_NOT_FOUND
        0x0000_06d1 => 0xc002_002e, // RPC_S_PROCNUM_OUT_OF_RANGE
        0x0000_06d2 => 0xc002_002f, // RPC_S_BINDING_HAS_NO_AUTH
        0x0000_06d3 => 0xc002_0030, // RPC_S_UNKNOWN_AUTHN_SERVICE
        0x0000_06d4 => 0xc002_0031, // RPC_S_UNKNOWN_AUTHN_LEVEL
        0x0000_06d5 => 0xc002_0032, // RPC_S_INVALID_AUTH_IDENTITY
        0x0000_06d6 => 0xc002_0033, // RPC_S_UNKNOWN_AUTHZ_SERVICE
        0x0000_06d7 => 0xc002_0034, // EPT_S_INVALID_ENTRY
        0x0000_06d8 => 0xc002_0035, // EPT_S_CANT_PERFORM_OP
        0x0000_06d9 => 0xc002_0036, // EPT_S_NOT_REGISTERED
        0x0000_076b => 0xc002_004c, // EPT_S_CANT_CREATE
        0x0000_06da => 0xc002_0037, // RPC_S_NOTHING_TO_EXPORT
        0x0000_06db => 0xc002_0038, // RPC_S_INCOMPLETE_NAME
        0x0000_06dc => 0xc002_0039, // RPC_S_INVALID_VERS_OPTION
        0x0000_06dd => 0xc002_003a, // RPC_S_NO_MORE_MEMBERS
        0x0000_06de => 0xc002_003b, // RPC_S_NOT_ALL_OBJS_UNEXPORTED
        0x0000_06df => 0xc002_003c, // RPC_S_INTERFACE_NOT_FOUND
        0x0000_06e0 => 0xc002_003d, // RPC_S_ENTRY_ALREADY_EXISTS
        0x0000_06e1 => 0xc002_003e, // RPC_S_ENTRY_NOT_FOUND
        0x0000_06e2 => 0xc002_003f, // RPC_S_NAME_SERVICE_UNAVAILABLE
        0x0000_06e3 => 0xc002_0040, // RPC_S_INVALID_NAF_ID
        0x0000_06e4 => 0xc002_0041, // RPC_S_CANNOT_SUPPORT
        0x0000_06e5 => 0xc002_0042, // RPC_S_NO_CONTEXT_AVAILABLE
        0x0000_06e6 => 0xc002_0043, // RPC_S_INTERNAL_ERROR
        0x0000_06e7 => 0xc002_0044, // RPC_S_ZERO_DIVIDE
        0x0000_06e8 => 0xc002_0045, // RPC_S_ADDRESS_ERROR
        0x0000_06e9 => 0xc002_0046, // RPC_S_FP_DIV_ZERO
        0x0000_06ea => 0xc002_0047, // RPC_S_FP_UNDERFLOW
        0x0000_06eb => 0xc002_0048, // RPC_S_FP_OVERFLOW
        0x0000_06ff => 0xc002_0049, // RPC_S_CALL_IN_PROGRESS
        0x0000_070e => 0xc002_004a, // RPC_S_NO_MORE_BINDINGS
        0x0000_071a => 0xc002_0050, // RPC_S_CALL_CANCELLED
        0x0000_076c => 0xc002_004d, // RPC_S_INVALID_OBJECT
        0x0000_077a => 0xc002_0062, // RPC_S_INVALID_ASYNC_HANDLE
        0x0000_077b => 0xc002_0063, // RPC_S_INVALID_ASYNC_CALL
        0x0000_076a => 0xc002_004b, // RPC_S_GROUP_MEMBER_NOT_FOUND
        0x0000_06ec => 0xc003_0001, // RPC_X_NO_MORE_ENTRIES
        0x0000_06ed => 0xc003_0002, // RPC_X_SS_CHAR_TRANS_OPEN_FAIL
        0x0000_06ee => 0xc003_0003, // RPC_X_SS_CHAR_TRANS_SHORT_FILE
        0x0000_06ef => 0xc003_0004, // RPC_X_SS_IN_NULL_CONTEXT
        0x0000_06f1 => 0xc003_0006, // RPC_X_SS_CONTEXT_DAMAGED
        0x0000_06f2 => 0xc003_0007, // RPC_X_SS_HANDLES_MISMATCH
        0x0000_06f3 => 0xc003_0008, // RPC_X_SS_CANNOT_GET_CALL_HANDLE
        0x0000_06f4 => 0xc003_0009, // RPC_X_NULL_REF_POINTER
        0x0000_06f5 => 0xc003_000a, // RPC_X_ENUM_VALUE_OUT_OF_RANGE
        0x0000_06f6 => 0xc003_000b, // RPC_X_BYTE_COUNT_TOO_SMALL
        0x0000_06f7 => 0xc003_000c, // RPC_X_BAD_STUB_DATA
        0x0000_077c => 0xc003_005f, // RPC_X_PIPE_CLOSED
        0x0000_077d => 0xc003_0060, // RPC_X_PIPE_DISCIPLINE_ERROR
        0x0000_077e => 0xc003_0061, // RPC_X_PIPE_EMPTY
        0x0000_0773 => 0xc000_0224, // ERROR_PASSWORD_MUST_CHANGE
        0x0000_0775 => 0xc000_0234, // ERROR_ACCOUNT_LOCKED_OUT
        _ => status,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "00112233-4455-6677-8899-aabbccddeeff";

    #[test]
    fn parse_and_format_roundtrip() {
        let uuid = from_string(Some(SAMPLE)).unwrap();
        assert_eq!(uuid.data1, 0x0011_2233);
        assert_eq!(uuid.data2, 0x4455);
        assert_eq!(uuid.data3, 0x6677);
        assert_eq!(uuid.data4, [0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff]);
        assert_eq!(to_string(Some(&uuid)), SAMPLE);
        assert_eq!(from_string(Some(&to_string(Some(&uuid)))).unwrap(), uuid);
        assert_eq!(
            from_string(Some("00112233-4455-6677-8899-AABBCCDDEEFF")),
            Ok(uuid)
        );
    }

    #[test]
    fn create_nil_overwrites_existing_uuid_and_succeeds() {
        let mut uuid = from_string(Some(SAMPLE)).unwrap();
        assert_eq!(uuid_create_nil(&mut uuid), RPC_S_OK);
        assert_eq!(uuid, Uuid::default());
    }

    #[test]
    fn null_formats_and_parses_as_nil() {
        assert_eq!(from_string(None), Ok(Uuid::default()));
        assert_eq!(to_string(None), "00000000-0000-0000-0000-000000000000");
    }

    #[test]
    fn rejects_wrong_length_and_separators() {
        assert_eq!(from_string(Some("short")), Err(UuidError));
        assert_eq!(
            from_string(Some("00112233_4455-6677-8899-aabbccddeeff")),
            Err(UuidError)
        );
    }

    #[test]
    fn rejects_invalid_digits_at_each_field_kind() {
        for index in [0, 9, 14, 19, 24, 35] {
            let mut value = SAMPLE.as_bytes().to_vec();
            value[index] = b'g';
            assert_eq!(
                from_string(Some(std::str::from_utf8(&value).unwrap())),
                Err(UuidError)
            );
        }
        assert_eq!(
            from_string(Some("00112233-4455-6677-8899-GABBCCDDEEFF")),
            Err(UuidError)
        );
    }

    #[test]
    fn wide_roundtrip_and_invalid_code_unit() {
        let wide: Vec<u16> = SAMPLE.encode_utf16().chain([0]).collect();
        let uuid = from_string_wide(&wide).unwrap();
        assert_eq!(to_string_wide(Some(&uuid)), wide);
        assert_eq!(from_string_wide(&[0x100]), Err(UuidError));
        assert_eq!(from_string_wide(&[0x80]), Err(UuidError));
        assert_eq!(from_string_wide(&[]), Ok(Uuid::default()));
        assert_eq!(from_string_wide(&[0]), Err(UuidError));
    }

    #[test]
    fn rpc_status_constant_matches_wine() {
        assert_eq!(RPC_S_INVALID_STRING_UUID, 1705);
    }

    const NIL: Uuid = Uuid {
        data1: 0,
        data2: 0,
        data3: 0,
        data4: [0; 8],
    };

    fn uuid_from_memory(bytes: [u8; 16]) -> Uuid {
        Uuid {
            data1: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            data2: u16::from_le_bytes([bytes[4], bytes[5]]),
            data3: u16::from_le_bytes([bytes[6], bytes[7]]),
            data4: [
                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14],
                bytes[15],
            ],
        }
    }

    #[test]
    fn compare_orders_by_each_field() {
        let fields = [
            Uuid { data1: 1, ..NIL },
            Uuid { data2: 1, ..NIL },
            Uuid { data3: 1, ..NIL },
            Uuid {
                data4: [0, 0, 0, 0, 0, 0, 0, 1],
                ..NIL
            },
        ];
        for field in fields {
            assert_eq!(uuid_compare(Some(&NIL), Some(&field)), -1);
            assert_eq!(uuid_compare(Some(&field), Some(&NIL)), 1);
        }
        assert_eq!(uuid_compare(None, None), 0);
        assert_eq!(uuid_compare(None, Some(&NIL)), 0);
        let high = Uuid {
            data1: 0x8000_0000,
            ..NIL
        };
        assert_eq!(uuid_compare(Some(&high), None), 1);
        let hi_byte = Uuid {
            data4: [0, 0, 0, 0, 0, 0, 0, 0x80],
            ..NIL
        };
        let lo_byte = Uuid {
            data4: [0, 0, 0, 0, 0, 0, 0, 0x7f],
            ..NIL
        };
        assert_eq!(uuid_compare(Some(&hi_byte), Some(&lo_byte)), 1);
    }

    #[test]
    fn equal_and_nil_predicates() {
        let nonzero = Uuid { data3: 1, ..NIL };
        assert!(uuid_equal(None, Some(&NIL)));
        assert!(uuid_equal(Some(&nonzero), Some(&nonzero)));
        assert!(!uuid_equal(Some(&nonzero), None));
        assert!(uuid_is_nil(None));
        assert!(uuid_is_nil(Some(&NIL)));
        assert!(!uuid_is_nil(Some(&nonzero)));
    }

    #[test]
    fn hash_matches_freedce_checksum_vectors() {
        let vectors: [([u8; 16], u16); 6] = [
            ([0; 16], 0),
            ([0xff; 16], 65025),
            (
                [
                    0x04, 0x03, 0x02, 0x01, 0x06, 0x05, 0x08, 0x07, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
                    0x0e, 0x0f, 0x0a,
                ],
                46790,
            ),
            ([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 4079),
            ([0, 0xff, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 0),
            (
                [
                    0x78, 0x56, 0x34, 0x12, 0xbc, 0x9a, 0xf0, 0xde, 0x11, 0x22, 0x33, 0x44, 0x55,
                    0x66, 0x77, 0x88,
                ],
                30438,
            ),
        ];
        for (bytes, expected) in vectors {
            assert_eq!(uuid_hash(Some(&uuid_from_memory(bytes))), expected);
        }
        assert_eq!(uuid_hash(None), 0);
    }

    #[test]
    fn map_win32_status_matches_wine_table() {
        let vectors: &[(u32, u32)] = &[
            (0x5, 0xc0000022),   // ERROR_ACCESS_DENIED
            (0x6, 0xc0030005),   // ERROR_INVALID_HANDLE
            (0xe, 0xc0000017),   // ERROR_OUTOFMEMORY
            (0x57, 0xc000000d),  // ERROR_INVALID_PARAMETER
            (0x7a, 0xc0000023),  // ERROR_INSUFFICIENT_BUFFER
            (0xa4, 0xc0000017),  // ERROR_MAX_THRDS_REACHED
            (0x3e6, 0xc0000005), // ERROR_NOACCESS
            (0x46a, 0xc0000205), // ERROR_NOT_ENOUGH_SERVER_MEMORY
            (0x52b, 0xc000006a), // ERROR_WRONG_PASSWORD
            (0x530, 0xc000006f), // ERROR_INVALID_LOGON_HOURS
            (0x532, 0xc0000071), // ERROR_PASSWORD_EXPIRED
            (0x533, 0xc0000072), // ERROR_ACCOUNT_DISABLED
            (0x53a, 0xc0000079), // ERROR_INVALID_SECURITY_DESCR
            (0x6a4, 0xc0020001), // RPC_S_INVALID_STRING_BINDING
            (0x6a5, 0xc0020002), // RPC_S_WRONG_KIND_OF_BINDING
            (0x6a6, 0xc0020003), // RPC_S_INVALID_BINDING
            (0x6a7, 0xc0020004), // RPC_S_PROTSEQ_NOT_SUPPORTED
            (0x6a8, 0xc0020005), // RPC_S_INVALID_RPC_PROTSEQ
            (0x6a9, 0xc0020006), // RPC_S_INVALID_STRING_UUID
            (0x6aa, 0xc0020007), // RPC_S_INVALID_ENDPOINT_FORMAT
            (0x6ab, 0xc0020008), // RPC_S_INVALID_NET_ADDR
            (0x6ac, 0xc0020009), // RPC_S_NO_ENDPOINT_FOUND
            (0x6ad, 0xc002000a), // RPC_S_INVALID_TIMEOUT
            (0x6ae, 0xc002000b), // RPC_S_OBJECT_NOT_FOUND
            (0x6af, 0xc002000c), // RPC_S_ALREADY_REGISTERED
            (0x6b0, 0xc002000d), // RPC_S_TYPE_ALREADY_REGISTERED
            (0x6b1, 0xc002000e), // RPC_S_ALREADY_LISTENING
            (0x6b2, 0xc002000f), // RPC_S_NO_PROTSEQS_REGISTERED
            (0x6b3, 0xc0020010), // RPC_S_NOT_LISTENING
            (0x6b4, 0xc0020011), // RPC_S_UNKNOWN_MGR_TYPE
            (0x6b5, 0xc0020012), // RPC_S_UNKNOWN_IF
            (0x6b6, 0xc0020013), // RPC_S_NO_BINDINGS
            (0x6b7, 0xc0020014), // RPC_S_NO_PROTSEQS
            (0x6b8, 0xc0020015), // RPC_S_CANT_CREATE_ENDPOINT
            (0x6b9, 0xc0020016), // RPC_S_OUT_OF_RESOURCES
            (0x6ba, 0xc0020017), // RPC_S_SERVER_UNAVAILABLE
            (0x6bb, 0xc0020018), // RPC_S_SERVER_TOO_BUSY
            (0x6bc, 0xc0020019), // RPC_S_INVALID_NETWORK_OPTIONS
            (0x6bd, 0xc002001a), // RPC_S_NO_CALL_ACTIVE
            (0x6be, 0xc002001b), // RPC_S_CALL_FAILED
            (0x6bf, 0xc002001c), // RPC_S_CALL_FAILED_DNE
            (0x6c0, 0xc002001d), // RPC_S_PROTOCOL_ERROR
            (0x6c2, 0xc002001f), // RPC_S_UNSUPPORTED_TRANS_SYN
            (0x6c4, 0xc0020021), // RPC_S_UNSUPPORTED_TYPE
            (0x6c5, 0xc0020022), // RPC_S_INVALID_TAG
            (0x6c6, 0xc0020023), // RPC_S_INVALID_BOUND
            (0x6c7, 0xc0020024), // RPC_S_NO_ENTRY_NAME
            (0x6c8, 0xc0020025), // RPC_S_INVALID_NAME_SYNTAX
            (0x6c9, 0xc0020026), // RPC_S_UNSUPPORTED_NAME_SYNTAX
            (0x6cb, 0xc0020028), // RPC_S_UUID_NO_ADDRESS
            (0x6cc, 0xc0020029), // RPC_S_DUPLICATE_ENDPOINT
            (0x6cd, 0xc002002a), // RPC_S_UNKNOWN_AUTHN_TYPE
            (0x6ce, 0xc002002b), // RPC_S_MAX_CALLS_TOO_SMALL
            (0x6cf, 0xc002002c), // RPC_S_STRING_TOO_LONG
            (0x6d0, 0xc002002d), // RPC_S_PROTSEQ_NOT_FOUND
            (0x6d1, 0xc002002e), // RPC_S_PROCNUM_OUT_OF_RANGE
            (0x6d2, 0xc002002f), // RPC_S_BINDING_HAS_NO_AUTH
            (0x6d3, 0xc0020030), // RPC_S_UNKNOWN_AUTHN_SERVICE
            (0x6d4, 0xc0020031), // RPC_S_UNKNOWN_AUTHN_LEVEL
            (0x6d5, 0xc0020032), // RPC_S_INVALID_AUTH_IDENTITY
            (0x6d6, 0xc0020033), // RPC_S_UNKNOWN_AUTHZ_SERVICE
            (0x6d7, 0xc0020034), // EPT_S_INVALID_ENTRY
            (0x6d8, 0xc0020035), // EPT_S_CANT_PERFORM_OP
            (0x6d9, 0xc0020036), // EPT_S_NOT_REGISTERED
            (0x76b, 0xc002004c), // EPT_S_CANT_CREATE
            (0x6da, 0xc0020037), // RPC_S_NOTHING_TO_EXPORT
            (0x6db, 0xc0020038), // RPC_S_INCOMPLETE_NAME
            (0x6dc, 0xc0020039), // RPC_S_INVALID_VERS_OPTION
            (0x6dd, 0xc002003a), // RPC_S_NO_MORE_MEMBERS
            (0x6de, 0xc002003b), // RPC_S_NOT_ALL_OBJS_UNEXPORTED
            (0x6df, 0xc002003c), // RPC_S_INTERFACE_NOT_FOUND
            (0x6e0, 0xc002003d), // RPC_S_ENTRY_ALREADY_EXISTS
            (0x6e1, 0xc002003e), // RPC_S_ENTRY_NOT_FOUND
            (0x6e2, 0xc002003f), // RPC_S_NAME_SERVICE_UNAVAILABLE
            (0x6e3, 0xc0020040), // RPC_S_INVALID_NAF_ID
            (0x6e4, 0xc0020041), // RPC_S_CANNOT_SUPPORT
            (0x6e5, 0xc0020042), // RPC_S_NO_CONTEXT_AVAILABLE
            (0x6e6, 0xc0020043), // RPC_S_INTERNAL_ERROR
            (0x6e7, 0xc0020044), // RPC_S_ZERO_DIVIDE
            (0x6e8, 0xc0020045), // RPC_S_ADDRESS_ERROR
            (0x6e9, 0xc0020046), // RPC_S_FP_DIV_ZERO
            (0x6ea, 0xc0020047), // RPC_S_FP_UNDERFLOW
            (0x6eb, 0xc0020048), // RPC_S_FP_OVERFLOW
            (0x6ff, 0xc0020049), // RPC_S_CALL_IN_PROGRESS
            (0x70e, 0xc002004a), // RPC_S_NO_MORE_BINDINGS
            (0x71a, 0xc0020050), // RPC_S_CALL_CANCELLED
            (0x76c, 0xc002004d), // RPC_S_INVALID_OBJECT
            (0x77a, 0xc0020062), // RPC_S_INVALID_ASYNC_HANDLE
            (0x77b, 0xc0020063), // RPC_S_INVALID_ASYNC_CALL
            (0x76a, 0xc002004b), // RPC_S_GROUP_MEMBER_NOT_FOUND
            (0x6ec, 0xc0030001), // RPC_X_NO_MORE_ENTRIES
            (0x6ed, 0xc0030002), // RPC_X_SS_CHAR_TRANS_OPEN_FAIL
            (0x6ee, 0xc0030003), // RPC_X_SS_CHAR_TRANS_SHORT_FILE
            (0x6ef, 0xc0030004), // RPC_X_SS_IN_NULL_CONTEXT
            (0x6f1, 0xc0030006), // RPC_X_SS_CONTEXT_DAMAGED
            (0x6f2, 0xc0030007), // RPC_X_SS_HANDLES_MISMATCH
            (0x6f3, 0xc0030008), // RPC_X_SS_CANNOT_GET_CALL_HANDLE
            (0x6f4, 0xc0030009), // RPC_X_NULL_REF_POINTER
            (0x6f5, 0xc003000a), // RPC_X_ENUM_VALUE_OUT_OF_RANGE
            (0x6f6, 0xc003000b), // RPC_X_BYTE_COUNT_TOO_SMALL
            (0x6f7, 0xc003000c), // RPC_X_BAD_STUB_DATA
            (0x77c, 0xc003005f), // RPC_X_PIPE_CLOSED
            (0x77d, 0xc0030060), // RPC_X_PIPE_DISCIPLINE_ERROR
            (0x77e, 0xc0030061), // RPC_X_PIPE_EMPTY
            (0x773, 0xc0000224), // ERROR_PASSWORD_MUST_CHANGE
            (0x775, 0xc0000234), // ERROR_ACCOUNT_LOCKED_OUT
        ];
        for (win32, nt) in vectors.iter().copied() {
            assert_eq!(i_rpc_map_win32_status(win32), nt);
        }
    }

    #[test]
    fn map_win32_status_passes_unmapped_codes_through() {
        assert_eq!(i_rpc_map_win32_status(RPC_S_OK), RPC_S_OK);
        assert_eq!(i_rpc_map_win32_status(0), 0);
        assert_eq!(i_rpc_map_win32_status(0x1234), 0x1234);
        assert_eq!(i_rpc_map_win32_status(0xc000_0022), 0xc000_0022);
    }
}
