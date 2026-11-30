/// HRESULT returned by successful COM operations.
pub const S_OK: i32 = 0;
/// `CO_E_CLASSSTRING` from Wine's Win32 headers.
pub const CO_E_CLASSSTRING: i32 = 0x8004_01f3u32 as i32;
/// `E_OUTOFMEMORY` from Wine's Win32 headers.
pub const E_OUTOFMEMORY: i32 = 0x8007_000eu32 as i32;
/// Length of the GUID string including its terminating NUL, as `CHARS_IN_GUID` in compobj.c.
pub const CHARS_IN_GUID: usize = 39;

/// The Windows GUID layout used by `GUID`/`CLSID` in compobj.dll16.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    /// The all-zero value exported as `_GUID_NULL`.
    pub const NULL: Self = Self {
        data1: 0,
        data2: 0,
        data3: 0,
        data4: [0; 8],
    };

    /// Formats exactly as `StringFromGUID2`: uppercase hex and braces, without the NUL byte.
    pub fn to_guid_string(self) -> String {
        format!(
            "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7]
        )
    }
}

/// Implements `CLSIDFromString16` for an ANSI/byte string.
///
/// Like the C routine, a null input writes the zero CLSID and succeeds. Non-null strings must be
/// exactly 38 bytes and use the braced `8-4-4-4-12` form; both cases of ASCII hex are accepted.
pub fn clsid_from_string(input: Option<&[u8]>) -> Result<Guid, i32> {
    let Some(input) = input else {
        return Ok(Guid::NULL);
    };
    if input.len() != 38
        || input[0] != b'{'
        || input[9] != b'-'
        || input[14] != b'-'
        || input[19] != b'-'
        || input[24] != b'-'
        || input[37] != b'}'
    {
        return Err(CO_E_CLASSSTRING);
    }

    let mut digits = [0u8; 32];
    let mut count = 0;
    for (index, &byte) in input.iter().enumerate().take(37).skip(1) {
        if matches!(index, 9 | 14 | 19 | 24) {
            continue;
        }
        let Some(nibble) = hex_nibble(byte) else {
            return Err(CO_E_CLASSSTRING);
        };
        digits[count] = nibble;
        count += 1;
    }

    let data1 = fold_hex(&digits[0..8]) as u32;
    let data2 = fold_hex(&digits[8..12]) as u16;
    let data3 = fold_hex(&digits[12..16]) as u16;
    let mut data4 = [0; 8];
    for (target, pair) in data4.iter_mut().zip(digits[16..].as_chunks::<2>().0) {
        *target = pair[0] << 4 | pair[1];
    }
    Ok(Guid {
        data1,
        data2,
        data3,
        data4,
    })
}

fn fold_hex(digits: &[u8]) -> u64 {
    digits
        .iter()
        .fold(0u64, |value, digit| (value << 4) | u64::from(*digit))
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Implements `IsEqualGUID16`, which compares the complete in-memory GUID value.
pub fn is_equal_guid(left: &Guid, right: &Guid) -> bool {
    left == right
}

/// Models the `StringFromGUID2` output/count pair.
///
/// The C body returns zero for a null GUID pointer or when `cmax < 39`; otherwise it writes a
/// NUL-terminated 38-character value and returns 38. The returned Rust string excludes the NUL.
pub fn string_from_guid2(guid: Option<&Guid>, cmax: i16) -> (i16, Option<String>) {
    let Some(guid) = guid else {
        return (0, None);
    };
    if cmax < CHARS_IN_GUID as i16 {
        return (0, None);
    }
    (38, Some(guid.to_guid_string()))
}

/// Portable output of `StringFromCLSID16` after successful task-allocation and ANSI conversion.
///
/// Wine requests 40 bytes from `CoMemAlloc`, calls `StringFromGUID2`, then converts its wide
/// buffer using `CP_ACP`. The GUID alphabet is ASCII, so the resulting bytes are the same ASCII
/// characters plus a terminating NUL. Allocation failure is represented as `E_OUTOFMEMORY`.
pub fn string_from_clsid(guid: &Guid, allocation_succeeds: bool) -> Result<Vec<u8>, i32> {
    if !allocation_succeeds {
        return Err(E_OUTOFMEMORY);
    }
    let mut output = guid.to_guid_string().into_bytes();
    output.push(0);
    Ok(output)
}
