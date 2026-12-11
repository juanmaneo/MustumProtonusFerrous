//! Safe model of the SID helpers in `dlls/ntdll/sec.c`.
//!
//! A SID is a byte slice in the Windows `SID` layout: `Revision` (u8),
//! `SubAuthorityCount` (u8), `IdentifierAuthority` (6 bytes) and
//! `SubAuthority` (u32 values, little-endian).
//!
//! # Deviations
//! - C reads SIDs through raw pointers. Every routine here checks slice bounds
//!   first. A slice too short for the bytes C would read returns
//!   [`SidError::Truncated`], or `false` where the result is a bool.
//! - Invalid and null C pointers cannot be represented by these slice APIs, so
//!   their fault behavior is not modeled. `rtl_copy_sid` also cannot represent
//!   overlapping source and destination pointers.
//! - [`rtl_valid_sid`] reads only the two header bytes, as C does. A one-byte
//!   slice is invalid.
//! - [`rtl_length_required_sid`] keeps the C unsigned arithmetic. A count of
//!   0 yields 8, the header length.
//! - [`rtl_allocate_and_initialize_sid`] returns an owned SID. When the
//!   identifier authority is absent, it zero-initializes those bytes rather
//!   than exposing uninitialized heap data.
//! - [`rtl_free_sid`] consumes owned SID storage instead of accepting a raw
//!   pointer. Security descriptor routines remain out of scope. Selected ACL
//!   operations are in `acl`.

use std::fmt;

use crate::ntstatus::{
    NtStatus, STATUS_BUFFER_OVERFLOW, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_PARAMETER,
    STATUS_INVALID_SID, STATUS_NO_MEMORY, STATUS_SUCCESS,
};

/// `SID_REVISION`: the only revision Windows defines.
pub const SID_REVISION: u8 = 1;
/// `SID_MAX_SUB_AUTHORITIES`: the largest accepted sub-authority count.
pub const SID_MAX_SUB_AUTHORITIES: u8 = 15;

/// `IdentifierAuthority` bytes, as stored in the SID.
pub type IdentifierAuthority = [u8; 6];

const HEADER_LENGTH: usize = 8;
const SUB_AUTHORITY_LENGTH: usize = 4;
/// `sizeof(SID)`, which includes one sub-authority.
const SID_STRUCT_LENGTH: u32 = 12;
const ALLOCATE_AND_INITIALIZE_MAX_SUB_AUTHORITIES: usize = 8;
const MAX_U32_DECIMAL_UNITS: usize = 10;
/// Maximum output for any count byte, including the terminating NUL.
const MAX_SID_STRING_UNITS: usize =
    1 + 1 + 3 + 1 + MAX_U32_DECIMAL_UNITS + (u8::MAX as usize) * (1 + MAX_U32_DECIMAL_UNITS) + 1;

/// Failure of a SID routine. Each variant maps to one NTSTATUS code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SidError {
    /// The slice is shorter than the SID it must describe. `STATUS_INVALID_SID`.
    Truncated,
    /// The sub-authority count is above [`SID_MAX_SUB_AUTHORITIES`].
    /// `STATUS_INVALID_PARAMETER`.
    InvalidParameter,
    /// The destination cannot hold the SID. `STATUS_BUFFER_TOO_SMALL`.
    BufferTooSmall,
}

impl SidError {
    /// Returns the NTSTATUS code that Wine returns for this error.
    #[must_use]
    pub const fn status(self) -> NtStatus {
        match self {
            Self::Truncated => STATUS_INVALID_SID,
            Self::InvalidParameter => STATUS_INVALID_PARAMETER,
            Self::BufferTooSmall => STATUS_BUFFER_TOO_SMALL,
        }
    }
}

impl fmt::Display for SidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("truncated SID"),
            Self::InvalidParameter => f.write_str("invalid sub-authority count"),
            Self::BufferTooSmall => f.write_str("buffer too small for SID"),
        }
    }
}

impl std::error::Error for SidError {}

/// Byte length of a SID with `count` sub-authorities.
fn length_bytes(count: u8) -> usize {
    HEADER_LENGTH + SUB_AUTHORITY_LENGTH * usize::from(count)
}

/// The `SubAuthorityCount` byte, or `Truncated` if the header is missing.
fn sub_authority_count(sid: &[u8]) -> Result<u8, SidError> {
    sid.get(1).copied().ok_or(SidError::Truncated)
}

/// The `SubAuthorityCount` of a valid SID, or `None` if it is not valid.
fn valid_count(sid: &[u8]) -> Option<u8> {
    match sid {
        [revision, count, ..] if *revision == SID_REVISION && *count <= SID_MAX_SUB_AUTHORITIES => {
            Some(*count)
        }
        _ => None,
    }
}

/// Byte length of a SID with `nr_of_sub_authorities` sub-authorities, as
/// `RtlLengthRequiredSid` computes it. The C unsigned arithmetic wraps when the
/// count is 0, which yields the header length.
#[must_use]
pub const fn rtl_length_required_sid(nr_of_sub_authorities: u32) -> u32 {
    nr_of_sub_authorities
        .wrapping_sub(1)
        .wrapping_mul(4)
        .wrapping_add(SID_STRUCT_LENGTH)
}

/// Returns whether `sid` has revision [`SID_REVISION`] and at most
/// [`SID_MAX_SUB_AUTHORITIES`] sub-authorities. Only the header is checked.
#[must_use]
pub fn rtl_valid_sid(sid: &[u8]) -> bool {
    valid_count(sid).is_some()
}

/// Returns the byte length of `sid`, from its sub-authority count.
///
/// # Errors
/// `Truncated` if `sid` has no `SubAuthorityCount` byte.
pub fn rtl_length_sid(sid: &[u8]) -> Result<u32, SidError> {
    sub_authority_count(sid).map(|count| rtl_length_required_sid(u32::from(count)))
}

/// Returns whether two valid SIDs have the same bytes, including every
/// sub-authority. A SID that is not valid, or a second SID shorter than the
/// first, compares unequal.
#[must_use]
pub fn rtl_equal_sid(first: &[u8], second: &[u8]) -> bool {
    let (Some(count), Some(other)) = (valid_count(first), valid_count(second)) else {
        return false;
    };
    if count != other {
        return false;
    }
    let len = length_bytes(count);
    match (first.get(..len), second.get(..len)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// Returns whether two valid SIDs match in everything except their last
/// sub-authority. The compared prefix is `RtlLengthRequiredSid(count - 1)`
/// bytes. With zero sub-authorities, Wine's unsigned arithmetic yields a
/// four-byte prefix of the SID header.
#[must_use]
pub fn rtl_equal_prefix_sid(first: &[u8], second: &[u8]) -> bool {
    let (Some(count), Some(other)) = (valid_count(first), valid_count(second)) else {
        return false;
    };
    if count != other {
        return false;
    }
    let prefix_count = u32::from(count).wrapping_sub(1);
    let len = match usize::try_from(rtl_length_required_sid(prefix_count)) {
        Ok(length) => length,
        Err(_) => return false,
    };
    match (first.get(..len), second.get(..len)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// Copies the SID `source` into the start of `dest`. Only the SID's own bytes
/// are written. `dest.len()` supplies the destination capacity, while the SID's
/// count byte determines the required copy length. Safe callers cannot provide
/// overlapping source and destination slices.
///
/// # Errors
/// - `BufferTooSmall` if `dest` is shorter than the SID.
/// - `Truncated` if `source` is shorter than the SID it describes.
pub fn rtl_copy_sid(dest: &mut [u8], source: &[u8]) -> Result<(), SidError> {
    let len = length_bytes(sub_authority_count(source)?);
    let out = dest.get_mut(..len).ok_or(SidError::BufferTooSmall)?;
    let src = source.get(..len).ok_or(SidError::Truncated)?;
    out.copy_from_slice(src);
    Ok(())
}

/// Writes a SID header and zeroed sub-authorities into `dest`. A `None`
/// authority leaves the existing authority bytes untouched, as C does.
///
/// # Errors
/// - `InvalidParameter` if `count` is above [`SID_MAX_SUB_AUTHORITIES`].
/// - `BufferTooSmall` if `dest` cannot hold the header and `count` sub-authorities.
pub fn rtl_initialize_sid(
    dest: &mut [u8],
    authority: Option<IdentifierAuthority>,
    count: u8,
) -> Result<(), SidError> {
    if count > SID_MAX_SUB_AUTHORITIES {
        return Err(SidError::InvalidParameter);
    }
    let out = dest
        .get_mut(..length_bytes(count))
        .ok_or(SidError::BufferTooSmall)?;
    out[0] = SID_REVISION;
    out[1] = count;
    if let Some(bytes) = authority {
        out[2..HEADER_LENGTH].copy_from_slice(&bytes);
    }
    out[HEADER_LENGTH..].fill(0);
    Ok(())
}

/// Allocates and initializes a SID, as Wine `RtlAllocateAndInitializeSid` does.
///
/// The slice length supplies the sub-authority count; at most eight values are
/// accepted, matching Wine's fixed-parameter export. If `identifier_authority`
/// is `None`, the six authority bytes are zeroed rather than exposing
/// uninitialized heap memory. The new SID replaces `sid_output` only after the
/// allocation and initialization succeed.
///
/// # Status
/// Returns `STATUS_INVALID_SID` for more than eight sub-authorities,
/// `STATUS_NO_MEMORY` if the output allocation fails, and `STATUS_SUCCESS` when
/// `sid_output` receives the initialized SID.
#[must_use]
pub fn rtl_allocate_and_initialize_sid(
    identifier_authority: Option<IdentifierAuthority>,
    sub_authorities: &[u32],
    sid_output: &mut Option<Vec<u8>>,
) -> NtStatus {
    if sub_authorities.len() > ALLOCATE_AND_INITIALIZE_MAX_SUB_AUTHORITIES {
        return STATUS_INVALID_SID;
    }
    let sub_authority_count = match u8::try_from(sub_authorities.len()) {
        Ok(count) => count,
        Err(_) => return STATUS_INVALID_SID,
    };
    let sid_length = length_bytes(sub_authority_count);
    let mut new_sid = Vec::new();
    match new_sid.try_reserve_exact(sid_length) {
        Ok(()) => {}
        Err(_) => return STATUS_NO_MEMORY,
    }
    new_sid.resize(sid_length, 0);
    new_sid[0] = SID_REVISION;
    new_sid[1] = sub_authority_count;
    if let Some(authority_bytes) = identifier_authority {
        new_sid[2..HEADER_LENGTH].copy_from_slice(&authority_bytes);
    }
    for (destination, sub_authority) in new_sid[HEADER_LENGTH..]
        .as_chunks_mut::<SUB_AUTHORITY_LENGTH>()
        .0
        .iter_mut()
        .zip(sub_authorities)
    {
        destination.copy_from_slice(&sub_authority.to_le_bytes());
    }
    *sid_output = Some(new_sid);
    STATUS_SUCCESS
}

/// Frees SID storage previously returned by [`rtl_allocate_and_initialize_sid`].
///
/// `None` models a null SID pointer. Wine returns `STATUS_SUCCESS` without
/// checking the result of its heap-free call, so this consumes the owned buffer
/// if present and returns success in either case.
#[must_use]
pub fn rtl_free_sid(sid: Option<Vec<u8>>) -> NtStatus {
    drop(sid);
    STATUS_SUCCESS
}

fn append_decimal_utf16(
    output: &mut [u16; MAX_SID_STRING_UNITS],
    written_units: &mut usize,
    value: u32,
) {
    let mut reversed_digits = [0u16; MAX_U32_DECIMAL_UNITS];
    let mut digit_count = 0;
    let mut remaining = value;

    loop {
        reversed_digits[digit_count] = u16::from(b'0') + (remaining % 10) as u16;
        digit_count += 1;
        remaining /= 10;
        if remaining == 0 {
            break;
        }
    }

    for digit in reversed_digits[..digit_count].iter().rev() {
        output[*written_units] = *digit;
        *written_units += 1;
    }
}

/// Converts a SID byte slice to its decimal, NUL-terminated `S-...` form.
///
/// Matches Wine `RtlConvertSidToUnicodeString`, including its use of only the
/// final four identifier-authority bytes and its acceptance of revisions and
/// count bytes that other SID helpers reject. `output.length` is the text size
/// in bytes, excluding the NUL. In allocation mode, `maximum_length` includes
/// the NUL; in caller-buffer mode it is preserved. Wine writes `length` before
/// reporting `STATUS_BUFFER_OVERFLOW` for an undersized caller buffer.
///
/// The safe slice is bounds-checked; a truncated SID returns
/// [`STATUS_INVALID_SID`] without modifying `output`. Caller-buffer mode also
/// returns [`STATUS_BUFFER_OVERFLOW`] if the owned Rust vector cannot back the
/// declared output length.
#[must_use]
pub fn rtl_convert_sid_to_unicode_string(
    sid: &[u8],
    output: &mut crate::rtlstr::UnicodeString,
    allocate_string: bool,
) -> NtStatus {
    let Some(&revision) = sid.first() else {
        return STATUS_INVALID_SID;
    };
    let Some(&sub_authority_count) = sid.get(1) else {
        return STATUS_INVALID_SID;
    };
    let required_sid_length = length_bytes(sub_authority_count);
    let Some(sid_bytes) = sid.get(..required_sid_length) else {
        return STATUS_INVALID_SID;
    };
    let identifier_authority = match sid_bytes.get(2..HEADER_LENGTH) {
        Some(&[_, _, first, second, third, fourth]) => {
            u32::from_be_bytes([first, second, third, fourth])
        }
        _ => return STATUS_INVALID_SID,
    };

    let mut formatted = [0u16; MAX_SID_STRING_UNITS];
    let mut written_units = 0;
    formatted[written_units] = u16::from(b'S');
    written_units += 1;
    formatted[written_units] = u16::from(b'-');
    written_units += 1;
    append_decimal_utf16(&mut formatted, &mut written_units, u32::from(revision));
    formatted[written_units] = u16::from(b'-');
    written_units += 1;
    append_decimal_utf16(&mut formatted, &mut written_units, identifier_authority);

    for sub_authority_index in 0..usize::from(sub_authority_count) {
        formatted[written_units] = u16::from(b'-');
        written_units += 1;
        let start = HEADER_LENGTH + sub_authority_index * SUB_AUTHORITY_LENGTH;
        let sub_authority = match sid_bytes.get(start..start + SUB_AUTHORITY_LENGTH) {
            Some(&[first, second, third, fourth]) => {
                u32::from_le_bytes([first, second, third, fourth])
            }
            _ => return STATUS_INVALID_SID,
        };
        append_decimal_utf16(&mut formatted, &mut written_units, sub_authority);
    }

    let required_units = written_units + 1;
    formatted[written_units] = 0;
    let text_length_bytes = match u16::try_from(written_units * std::mem::size_of::<u16>()) {
        Ok(length) => length,
        Err(_) => return STATUS_INVALID_SID,
    };
    let required_buffer_bytes = match text_length_bytes.checked_add(2) {
        Some(length) => length,
        None => return STATUS_INVALID_SID,
    };
    output.length = text_length_bytes;

    if allocate_string {
        output.maximum_length = required_buffer_bytes;
        output.buffer = None;
        let mut allocated_buffer = Vec::new();
        if allocated_buffer.try_reserve_exact(required_units).is_err() {
            return STATUS_NO_MEMORY;
        }
        allocated_buffer.extend_from_slice(&formatted[..required_units]);
        output.buffer = Some(allocated_buffer);
        return STATUS_SUCCESS;
    }

    if required_buffer_bytes > output.maximum_length {
        return STATUS_BUFFER_OVERFLOW;
    }
    let Some(output_buffer) = output.buffer.as_mut() else {
        return STATUS_BUFFER_OVERFLOW;
    };
    if output_buffer.len() < required_units {
        return STATUS_BUFFER_OVERFLOW;
    }
    output_buffer[..required_units].copy_from_slice(&formatted[..required_units]);
    STATUS_SUCCESS
}

/// Returns the `SubAuthorityCount` byte of `sid`.
///
/// # Errors
/// `Truncated` if `sid` has no count byte.
pub fn rtl_sub_authority_count_sid(sid: &[u8]) -> Result<u8, SidError> {
    sub_authority_count(sid)
}

/// Returns the identifier authority bytes of `sid`.
///
/// # Errors
/// `Truncated` if `sid` is shorter than the header.
pub fn rtl_identifier_authority_sid(sid: &[u8]) -> Result<IdentifierAuthority, SidError> {
    match sid.get(2..HEADER_LENGTH) {
        Some(&[a, b, c, d, e, f]) => Ok([a, b, c, d, e, f]),
        _ => Err(SidError::Truncated),
    }
}

/// Returns the sub-authority at `index`, which C reads without checking the
/// count. The value is read from the bytes that follow the header.
///
/// # Errors
/// `Truncated` if the slice does not contain the sub-authority.
pub fn rtl_sub_authority_sid(sid: &[u8], index: usize) -> Result<u32, SidError> {
    let start = index
        .checked_mul(SUB_AUTHORITY_LENGTH)
        .and_then(|offset| offset.checked_add(HEADER_LENGTH))
        .ok_or(SidError::Truncated)?;
    let end = start
        .checked_add(SUB_AUTHORITY_LENGTH)
        .ok_or(SidError::Truncated)?;
    match sid.get(start..end) {
        Some(&[a, b, c, d]) => Ok(u32::from_le_bytes([a, b, c, d])),
        _ => Err(SidError::Truncated),
    }
}

const SERVICE_SID_SUB_AUTHORITY_COUNT: u8 = 6;
const SERVICE_SID_LENGTH: usize = 8 + 4 * 6;
const SECURITY_SERVICE_ID_BASE_RID: u32 = 80;

/// Creates a service SID from a counted UTF-16 service name, following Wine's
/// `RtlCreateServiceSid` layout and hashing algorithm.
///
/// `sid_length` is an in/out byte capacity. If it or the actual `sid_output`
/// slice is too small, it is set to the required SID size and the output is not
/// modified. The hash input is the service name uppercased using the Unicode
/// mappings currently represented by [`crate::unicode::rtl_upcase_unicode_char`]
/// (ASCII and a Latin-1 subset); other units are preserved.
///
/// # Errors
/// Returns `STATUS_BUFFER_TOO_SMALL` if either the declared capacity or backing
/// slice cannot hold the SID, `STATUS_NO_MEMORY` if a temporary allocation
/// fails, and `STATUS_INVALID_PARAMETER` if the UTF-16 byte or SHA-1 bit length
/// cannot be represented.
#[must_use]
pub fn rtl_create_service_sid(
    service_name: &[u16],
    sid_output: &mut [u8],
    sid_length: &mut u32,
) -> NtStatus {
    let required_length = match u32::try_from(SERVICE_SID_LENGTH) {
        Ok(length) => length,
        Err(_) => return STATUS_INVALID_PARAMETER,
    };
    if *sid_length < required_length || sid_output.len() < SERVICE_SID_LENGTH {
        *sid_length = required_length;
        return STATUS_BUFFER_TOO_SMALL;
    }

    let Some(name_byte_length) = service_name.len().checked_mul(2) else {
        return STATUS_INVALID_PARAMETER;
    };
    let mut uppercase_name = Vec::new();
    if uppercase_name.try_reserve_exact(name_byte_length).is_err() {
        return STATUS_NO_MEMORY;
    }
    for &unit in service_name {
        let uppercase_unit = crate::unicode::rtl_upcase_unicode_char(unit);
        uppercase_name.extend_from_slice(&uppercase_unit.to_le_bytes());
    }

    let digest = match sha1_digest(&uppercase_name) {
        Ok(digest) => digest,
        Err(status) => return status,
    };

    sid_output[..HEADER_LENGTH].copy_from_slice(&[
        SID_REVISION,
        SERVICE_SID_SUB_AUTHORITY_COUNT,
        0,
        0,
        0,
        0,
        0,
        5,
    ]);
    sid_output[HEADER_LENGTH..HEADER_LENGTH + SUB_AUTHORITY_LENGTH]
        .copy_from_slice(&SECURITY_SERVICE_ID_BASE_RID.to_le_bytes());
    sid_output[HEADER_LENGTH + SUB_AUTHORITY_LENGTH..SERVICE_SID_LENGTH].copy_from_slice(&digest);
    *sid_length = required_length;
    STATUS_SUCCESS
}

fn sha1_digest(message: &[u8]) -> Result<[u8; 20], NtStatus> {
    let bit_length = u64::try_from(message.len())
        .ok()
        .and_then(|length| length.checked_mul(8))
        .ok_or(STATUS_INVALID_PARAMETER)?;
    let padded_length = message
        .len()
        .checked_add(9)
        .and_then(|length| length.checked_add(63))
        .map(|length| (length / 64) * 64)
        .ok_or(STATUS_INVALID_PARAMETER)?;

    let mut padded = Vec::new();
    padded
        .try_reserve_exact(padded_length)
        .map_err(|_| STATUS_NO_MEMORY)?;
    padded.resize(padded_length, 0);
    padded[..message.len()].copy_from_slice(message);
    padded[message.len()] = 0x80;
    padded[padded_length - 8..].copy_from_slice(&bit_length.to_be_bytes());

    let mut state = [
        0x6745_2301_u32,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    for block in padded.as_chunks::<64>().0 {
        let mut schedule = [0_u32; 80];
        for (word, bytes) in schedule[..16].iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*bytes);
        }
        for index in 16..80 {
            schedule[index] = (schedule[index - 3]
                ^ schedule[index - 8]
                ^ schedule[index - 14]
                ^ schedule[index - 16])
                .rotate_left(1);
        }

        let [mut a, mut b, mut c, mut d, mut e] = state;
        for (index, &word) in schedule.iter().enumerate() {
            let (function, constant) = match index {
                0..=19 => ((b & c) | (!b & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let next = a
                .rotate_left(5)
                .wrapping_add(function)
                .wrapping_add(e)
                .wrapping_add(constant)
                .wrapping_add(word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = next;
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
    }

    let mut digest = [0_u8; 20];
    for (bytes, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *bytes = word.to_be_bytes();
    }
    Ok(digest)
}
