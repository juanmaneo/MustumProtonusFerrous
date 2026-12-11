//! Safe model of pure record behavior from Wine `dlls/ntdll/reg.c`: the
//! `KeyValueBasicInformation`, `KeyValueFullInformation`,
//! `KeyValuePartialInformation`, and `KeyValuePartialInformationAlign64` results
//! of `NtQueryValueKey`, plus the value-type rules and query-table walk of
//! `RtlQueryRegistryValues`.
//!
//! The basic- and full-information records are encoded from a supplied
//! [`RegValue`] and UTF-16 name. The partial-information records use a supplied
//! [`RegValue`] and its raw data bytes. `RtlQueryRegistryValues` reads through
//! [`RegistrySource`], so it runs against any store that answers key and value
//! queries. The walk follows the C code entry by entry. The current key persists
//! between entries until a `TOPKEY` or `SUBKEY` entry changes it.
//!
//! The `RTL_QUERY_REGISTRY_*` flag values come from
//! `target/wine/include/winternl.h`. `TYPECHECK` is accepted and ignored.
//! `NOVALUE` calls the entry's routine with its name (if any), `REG_NONE`, and
//! empty data without looking up a registry value.
//!
//! # Deviations
//!
//! - A `REG_NONE` default is ignored. It causes no routine call and no write
//!   to a direct target. C calls the routine once and writes the default into
//!   binary targets.
//! - A `REQUIRED` entry with a usable default succeeds. C fails with
//!   `STATUS_OBJECT_NAME_NOT_FOUND`, which Wine's test marks as todo.
//! - A `SUBKEY` entry names a subkey of the root `Path`, not of the current
//!   key. C passes the name as `RelativeTo`, which Wine's test marks as todo.
//! - Routines called for enumerated values receive the real value name. C
//!   passes NULL.
//! - `DELETE` works on a snapshot of the values. C's index loop skips the
//!   value after a deleted one.
//! - A default with no data, or with no terminator where the length is
//!   computed, fails with `DataOverrun`. A default whose explicit length
//!   exceeds its data also fails with `DataOverrun`. C reads past the data.
//! - A `REG_MULTI_SZ` value that is split for a routine must end each piece
//!   with a NUL. A split without one fails with `DataOverrun`.
//! - The environment is an explicit argument. C treats a NULL environment as
//!   empty.
//! - A routine error stops the walk, including on `NOVALUE`. C ignores the
//!   error there.
//! - A type that does not fit its target, and a `DIRECT` entry with a routine,
//!   fail with `InvalidParameter`.
//! - Odd-length data is truncated to whole UTF-16 units.
//! - A 26-byte `REG_QWORD` default is written into a typed buffer, with size 26
//!   and type `REG_QWORD`. Wine's test expects it refused and marks that as todo.
//! - A missing root key fails with `ObjectNameNotFound`. `Path` is always
//!   absolute, as with `RTL_REGISTRY_ABSOLUTE`.
//!
//! # Out of scope
//!
//! - Live registry state: `NtOpenKey`, value lookup and enumeration, and the
//!   hive store. The Basic, Full, and Partial Information encoders use explicit
//!   inputs.
//! - The process environment that C reads. Callers pass an [`Environment`].
//! - `RtlCheckRegistryKey`, `RtlOpenCurrentUser`, `RtlFormatCurrentUserKeyPath`,
//!   `RtlWriteRegistryValue`, `RtlCreateRegistryKey` and `RelativeTo` bases.
//! - The notify and symlink paths of `reg.c`.

use std::fmt;
use std::mem::size_of;
use std::ops::BitOr;

use crate::env::{EnvError, Environment};
use crate::ntstatus::{
    NtStatus, STATUS_BUFFER_OVERFLOW, STATUS_BUFFER_TOO_SMALL, STATUS_DATA_OVERRUN,
    STATUS_INVALID_PARAMETER, STATUS_OBJECT_NAME_NOT_FOUND, STATUS_SUCCESS,
};

/// Capacity of the scratch buffer that expands `REG_EXPAND_SZ`. It is larger
/// than `UNICODE_STRING_MAX_CHARS`, so the environment reports the overflow.
const EXPAND_CAPACITY: usize = 0x8000;

/// `NtQueryValueKey`'s maximum value-name length in Wine 11.22.
const MAX_VALUE_NAME_LENGTH: usize = 16_383 * size_of::<u16>();

/// A registry value type (`REG_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RegType(u32);

impl RegType {
    /// `REG_NONE`.
    pub const NONE: Self = Self(0);
    /// `REG_SZ`.
    pub const SZ: Self = Self(1);
    /// `REG_EXPAND_SZ`.
    pub const EXPAND_SZ: Self = Self(2);
    /// `REG_BINARY`.
    pub const BINARY: Self = Self(3);
    /// `REG_DWORD`.
    pub const DWORD: Self = Self(4);
    /// `REG_DWORD_BIG_ENDIAN`.
    pub const DWORD_BIG_ENDIAN: Self = Self(5);
    /// `REG_LINK`.
    pub const LINK: Self = Self(6);
    /// `REG_MULTI_SZ`.
    pub const MULTI_SZ: Self = Self(7);
    /// `REG_RESOURCE_LIST`.
    pub const RESOURCE_LIST: Self = Self(8);
    /// `REG_FULL_RESOURCE_DESCRIPTOR`.
    pub const FULL_RESOURCE_DESCRIPTOR: Self = Self(9);
    /// `REG_RESOURCE_REQUIREMENTS_LIST`.
    pub const RESOURCE_REQUIREMENTS_LIST: Self = Self(10);
    /// `REG_QWORD`.
    pub const QWORD: Self = Self(11);

    /// Wraps a raw `REG_*` number. Unknown numbers are kept as they are.
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// Returns the raw `REG_*` number.
    pub const fn raw(self) -> u32 {
        self.0
    }
}

/// The `RTL_QUERY_REGISTRY_*` flags of a query table entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QueryFlags(u32);

impl QueryFlags {
    /// `RTL_QUERY_REGISTRY_SUBKEY`: the entry names a subkey that becomes the
    /// current key.
    pub const SUBKEY: Self = Self(0x01);
    /// `RTL_QUERY_REGISTRY_TOPKEY`: the current key is reset to the root
    /// before this entry.
    pub const TOPKEY: Self = Self(0x02);
    /// `RTL_QUERY_REGISTRY_REQUIRED`: the walk fails when the value or the
    /// enumeration finds nothing.
    pub const REQUIRED: Self = Self(0x04);
    /// `RTL_QUERY_REGISTRY_NOVALUE`: the routine is called once with the entry
    /// name, if any, and no value.
    pub const NOVALUE: Self = Self(0x08);
    /// `RTL_QUERY_REGISTRY_NOEXPAND`: `REG_EXPAND_SZ` and `REG_MULTI_SZ` are not
    /// expanded or split.
    pub const NOEXPAND: Self = Self(0x10);
    /// `RTL_QUERY_REGISTRY_DIRECT`: the value is written into the entry's
    /// target, and no routine is called.
    pub const DIRECT: Self = Self(0x20);
    /// `RTL_QUERY_REGISTRY_DELETE`: the value is deleted after it is read.
    pub const DELETE: Self = Self(0x40);
    /// `RTL_QUERY_REGISTRY_TYPECHECK`. Accepted and ignored, see the deviations.
    pub const TYPECHECK: Self = Self(0x100);

    /// Returns the set with no flags.
    pub const fn empty() -> Self {
        Self(0)
    }

    /// Wraps raw flag bits. Bits that are not named constants are kept.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the raw flag bits.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns whether every flag in `other` is set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for QueryFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// A registry value: its type and its raw bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegValue {
    /// The `REG_*` type.
    pub value_type: RegType,
    /// The data, as stored. Text is UTF-16LE.
    pub data: Vec<u8>,
}

const KEY_VALUE_INFORMATION_HEADER_SIZE: usize = 3 * size_of::<u32>();

/// Offset of the `Name` field in `KEY_VALUE_BASIC_INFORMATION`.
pub const KEY_VALUE_BASIC_INFORMATION_HEADER_SIZE: usize = KEY_VALUE_INFORMATION_HEADER_SIZE;

/// Offset of the `Name` field in `KEY_VALUE_FULL_INFORMATION`.
pub const KEY_VALUE_FULL_INFORMATION_HEADER_SIZE: usize = 5 * size_of::<u32>();

/// Offset of the `Data` field in `KEY_VALUE_PARTIAL_INFORMATION`.
pub const KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE: usize = KEY_VALUE_INFORMATION_HEADER_SIZE;

/// Offset of the `Data` field in `KEY_VALUE_PARTIAL_INFORMATION_ALIGN64`.
pub const KEY_VALUE_PARTIAL_INFORMATION_ALIGN64_HEADER_SIZE: usize = 2 * size_of::<u32>();

/// An input name cannot be represented in a `KeyValueBasicInformation` record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyValueBasicInformationError {
    /// The UTF-16 name byte length does not fit `UNICODE_STRING.Length`.
    NameTooLong,
    /// The value name exceeds the registry's maximum value-name length.
    RegistryNameTooLong,
}

impl fmt::Display for KeyValueBasicInformationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NameTooLong => f.write_str("value name exceeds the UNICODE_STRING length limit"),
            Self::RegistryNameTooLong => {
                f.write_str("value name exceeds the registry length limit")
            }
        }
    }
}

impl std::error::Error for KeyValueBasicInformationError {}

/// A full value-information record cannot represent the supplied name or value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyValueFullInformationError {
    /// The UTF-16 name byte length does not fit `UNICODE_STRING.Length`.
    NameTooLong,
    /// The value name exceeds the registry's maximum value-name length.
    RegistryNameTooLong,
    /// A value field or complete record length does not fit a native 32-bit field.
    ValueTooLarge,
}

impl fmt::Display for KeyValueFullInformationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NameTooLong => f.write_str("value name exceeds the UNICODE_STRING length limit"),
            Self::RegistryNameTooLong => {
                f.write_str("value name exceeds the registry length limit")
            }
            Self::ValueTooLarge => f.write_str(
                "value data, data offset, or record length exceeds the native 32-bit limit",
            ),
        }
    }
}

impl std::error::Error for KeyValueFullInformationError {}

/// A partial value-information record cannot represent the supplied value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyValuePartialInformationError {
    /// The data length or complete record length does not fit the native 32-bit fields.
    ValueTooLarge,
}

impl fmt::Display for KeyValuePartialInformationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ValueTooLarge => {
                f.write_str("value data or record length exceeds the native 32-bit limit")
            }
        }
    }
}

impl std::error::Error for KeyValuePartialInformationError {}

/// The status and required size returned by a basic value-information query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyValueBasicInformationQueryResult {
    /// The query status: success, buffer too small, or buffer overflow.
    pub status: NtStatus,
    /// The complete record length in bytes, even when the buffer is short.
    pub return_length: u32,
}

/// The status and required size returned by a full value-information query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyValueFullInformationQueryResult {
    /// The query status: success, buffer too small, or buffer overflow.
    pub status: NtStatus,
    /// The complete record length in bytes, even when the buffer is short.
    pub return_length: u32,
}

/// The status and required size returned by a partial value-information query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyValuePartialInformationQueryResult {
    /// The query status: success, buffer too small, or buffer overflow.
    pub status: NtStatus,
    /// The complete record length in bytes, even when the buffer is short.
    pub return_length: u32,
}

fn write_value_information_header(buffer: &mut [u8], value_type: RegType, field_length: u32) {
    let type_offset = size_of::<u32>();
    let field_length_offset = 2 * size_of::<u32>();
    let mut header = [0_u8; KEY_VALUE_INFORMATION_HEADER_SIZE];
    header[..type_offset].copy_from_slice(&0_u32.to_le_bytes());
    header[type_offset..field_length_offset].copy_from_slice(&value_type.raw().to_le_bytes());
    header[field_length_offset..].copy_from_slice(&field_length.to_le_bytes());
    let header_bytes_to_copy = buffer.len().min(header.len());
    buffer[..header_bytes_to_copy].copy_from_slice(&header[..header_bytes_to_copy]);
}

fn write_partial_information_align64_header(
    buffer: &mut [u8],
    value_type: RegType,
    data_length: u32,
) {
    let data_length_offset = size_of::<u32>();
    let mut header = [0_u8; KEY_VALUE_PARTIAL_INFORMATION_ALIGN64_HEADER_SIZE];
    header[..data_length_offset].copy_from_slice(&value_type.raw().to_le_bytes());
    header[data_length_offset..].copy_from_slice(&data_length.to_le_bytes());
    let header_bytes_to_copy = buffer.len().min(header.len());
    buffer[..header_bytes_to_copy].copy_from_slice(&header[..header_bytes_to_copy]);
}

fn write_full_value_information_header(
    buffer: &mut [u8],
    value_type: RegType,
    data_offset: u32,
    data_length: u32,
    name_length: u32,
) {
    let type_offset = size_of::<u32>();
    let data_offset_offset = 2 * size_of::<u32>();
    let data_length_offset = 3 * size_of::<u32>();
    let name_length_offset = 4 * size_of::<u32>();
    let mut header = [0_u8; KEY_VALUE_FULL_INFORMATION_HEADER_SIZE];
    header[..type_offset].copy_from_slice(&0_u32.to_le_bytes());
    header[type_offset..data_offset_offset].copy_from_slice(&value_type.raw().to_le_bytes());
    header[data_offset_offset..data_length_offset].copy_from_slice(&data_offset.to_le_bytes());
    header[data_length_offset..name_length_offset].copy_from_slice(&data_length.to_le_bytes());
    header[name_length_offset..].copy_from_slice(&name_length.to_le_bytes());
    let header_bytes_to_copy = buffer.len().min(header.len());
    buffer[..header_bytes_to_copy].copy_from_slice(&header[..header_bytes_to_copy]);
}

enum ValueNameLengthError {
    NativeLimit,
    RegistryLimit,
}

fn checked_value_name_length(name: &[u16]) -> Result<u16, ValueNameLengthError> {
    let byte_length = name
        .len()
        .checked_mul(size_of::<u16>())
        .ok_or(ValueNameLengthError::NativeLimit)?;
    let native_length =
        u16::try_from(byte_length).map_err(|_| ValueNameLengthError::NativeLimit)?;
    if byte_length > MAX_VALUE_NAME_LENGTH {
        return Err(ValueNameLengthError::RegistryLimit);
    }
    Ok(native_length)
}

/// Writes the `KeyValueBasicInformation` record for `name` and `value`.
///
/// The `value` data is not included in this information class; only its type is
/// written. `name` is a sequence of UTF-16 code units and is copied without a
/// terminating NUL. The record is encoded little-endian. Available bytes of
/// the fixed header and name are written, while bytes beyond the record remain
/// unchanged.
///
/// The returned status is `STATUS_BUFFER_TOO_SMALL` when `buffer` is shorter
/// than the fixed header, `STATUS_BUFFER_OVERFLOW` when the header fits but the
/// complete name does not, and `STATUS_SUCCESS` when the full record fits.
/// `return_length` always reports the full required length.
///
/// # Errors
///
/// Returns [`KeyValueBasicInformationError::NameTooLong`] if the UTF-16 name
/// length cannot fit `UNICODE_STRING.Length`, or
/// [`KeyValueBasicInformationError::RegistryNameTooLong`] if it exceeds Wine's
/// registry value-name limit. The buffer is unchanged on either error.
#[must_use = "check the NTSTATUS and required output length"]
pub fn query_value_key_basic_information(
    name: &[u16],
    value: &RegValue,
    buffer: &mut [u8],
) -> Result<KeyValueBasicInformationQueryResult, KeyValueBasicInformationError> {
    let name_length_bytes = match checked_value_name_length(name) {
        Ok(byte_length) => byte_length,
        Err(ValueNameLengthError::NativeLimit) => {
            return Err(KeyValueBasicInformationError::NameTooLong);
        }
        Err(ValueNameLengthError::RegistryLimit) => {
            return Err(KeyValueBasicInformationError::RegistryNameTooLong);
        }
    };
    let required_length =
        match KEY_VALUE_BASIC_INFORMATION_HEADER_SIZE.checked_add(usize::from(name_length_bytes)) {
            Some(total_length) => total_length,
            None => return Err(KeyValueBasicInformationError::NameTooLong),
        };
    let return_length = match u32::try_from(required_length) {
        Ok(result_length) => result_length,
        Err(_) => return Err(KeyValueBasicInformationError::NameTooLong),
    };

    write_value_information_header(buffer, value.value_type, u32::from(name_length_bytes));
    if let Some(name_buffer) = buffer.get_mut(KEY_VALUE_BASIC_INFORMATION_HEADER_SIZE..) {
        for (destination, source) in name_buffer
            .iter_mut()
            .zip(name.iter().flat_map(|unit| unit.to_le_bytes()))
        {
            *destination = source;
        }
    }

    let status = if buffer.len() < KEY_VALUE_BASIC_INFORMATION_HEADER_SIZE {
        STATUS_BUFFER_TOO_SMALL
    } else if buffer.len() < required_length {
        STATUS_BUFFER_OVERFLOW
    } else {
        STATUS_SUCCESS
    };
    Ok(KeyValueBasicInformationQueryResult {
        status,
        return_length,
    })
}

/// Writes the `KeyValueFullInformation` record for `name` and `value`.
///
/// The record contains a zero title index, the value type, a data offset, the
/// byte lengths of the data and UTF-16 name, then the name and raw data bytes.
/// `DataOffset` is the header size plus the full name length, without padding.
/// Available bytes of the fixed header, name, and data are written, while bytes
/// beyond the record remain unchanged.
///
/// The returned status is `STATUS_BUFFER_TOO_SMALL` when `buffer` is shorter
/// than the fixed header, `STATUS_BUFFER_OVERFLOW` when the complete record does
/// not fit, and `STATUS_SUCCESS` when it does. `return_length` always reports
/// the full required length.
///
/// # Errors
///
/// Returns [`KeyValueFullInformationError::NameTooLong`] if the UTF-16 name
/// length cannot fit `UNICODE_STRING.Length`,
/// [`KeyValueFullInformationError::RegistryNameTooLong`] if it exceeds Wine's
/// registry value-name limit, or
/// [`KeyValueFullInformationError::ValueTooLarge`] if a native 32-bit value or
/// record length cannot represent the data. The buffer is unchanged on error.
#[must_use = "check the NTSTATUS and required output length"]
pub fn query_value_key_full_information(
    name: &[u16],
    value: &RegValue,
    buffer: &mut [u8],
) -> Result<KeyValueFullInformationQueryResult, KeyValueFullInformationError> {
    let name_length_u16 = match checked_value_name_length(name) {
        Ok(byte_length) => byte_length,
        Err(ValueNameLengthError::NativeLimit) => {
            return Err(KeyValueFullInformationError::NameTooLong);
        }
        Err(ValueNameLengthError::RegistryLimit) => {
            return Err(KeyValueFullInformationError::RegistryNameTooLong);
        }
    };
    let name_byte_length = usize::from(name_length_u16);
    let data_offset = match KEY_VALUE_FULL_INFORMATION_HEADER_SIZE.checked_add(name_byte_length) {
        Some(offset) => offset,
        None => return Err(KeyValueFullInformationError::ValueTooLarge),
    };
    let data_offset_u32 = match u32::try_from(data_offset) {
        Ok(converted_offset) => converted_offset,
        Err(_) => return Err(KeyValueFullInformationError::ValueTooLarge),
    };
    let data_length_u32 = match u32::try_from(value.data.len()) {
        Ok(converted_data_length) => converted_data_length,
        Err(_) => return Err(KeyValueFullInformationError::ValueTooLarge),
    };
    let required_length = match data_offset.checked_add(value.data.len()) {
        Some(total_length) => total_length,
        None => return Err(KeyValueFullInformationError::ValueTooLarge),
    };
    let return_length = match u32::try_from(required_length) {
        Ok(converted_return_length) => converted_return_length,
        Err(_) => return Err(KeyValueFullInformationError::ValueTooLarge),
    };

    write_full_value_information_header(
        buffer,
        value.value_type,
        data_offset_u32,
        data_length_u32,
        u32::from(name_length_u16),
    );
    if let Some(name_buffer) = buffer.get_mut(KEY_VALUE_FULL_INFORMATION_HEADER_SIZE..) {
        for (destination, source) in name_buffer
            .iter_mut()
            .zip(name.iter().flat_map(|unit| unit.to_le_bytes()))
        {
            *destination = source;
        }
    }
    if let Some(data_buffer) = buffer.get_mut(data_offset..) {
        let data_bytes_to_copy = data_buffer.len().min(value.data.len());
        data_buffer[..data_bytes_to_copy].copy_from_slice(&value.data[..data_bytes_to_copy]);
    }

    let status = if buffer.len() < KEY_VALUE_FULL_INFORMATION_HEADER_SIZE {
        STATUS_BUFFER_TOO_SMALL
    } else if buffer.len() < required_length {
        STATUS_BUFFER_OVERFLOW
    } else {
        STATUS_SUCCESS
    };
    Ok(KeyValueFullInformationQueryResult {
        status,
        return_length,
    })
}

/// Writes the `KeyValuePartialInformation` record for `value`.
///
/// The record contains a zero title index, the value type, the byte length of
/// `value.data`, and the raw data bytes. `buffer` is the entire output region;
/// available bytes of the fixed header and data are written, while bytes beyond
/// the record remain unchanged.
///
/// The returned status is `STATUS_BUFFER_TOO_SMALL` when `buffer` is shorter
/// than the fixed header, `STATUS_BUFFER_OVERFLOW` when the header fits but the
/// complete data does not, and `STATUS_SUCCESS` when the full record fits.
/// `return_length` always reports the full required length.
///
/// # Errors
///
/// Returns [`KeyValuePartialInformationError::ValueTooLarge`] if the data
/// length or complete record length cannot fit the native 32-bit length fields.
/// The buffer is unchanged in that case.
#[must_use = "check the NTSTATUS and required output length"]
pub fn query_value_key_partial_information(
    value: &RegValue,
    buffer: &mut [u8],
) -> Result<KeyValuePartialInformationQueryResult, KeyValuePartialInformationError> {
    let data_length = match u32::try_from(value.data.len()) {
        Ok(converted_data_length) => converted_data_length,
        Err(_) => return Err(KeyValuePartialInformationError::ValueTooLarge),
    };
    let required_length =
        match KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE.checked_add(value.data.len()) {
            Some(total_length) => total_length,
            None => return Err(KeyValuePartialInformationError::ValueTooLarge),
        };
    let return_length = match u32::try_from(required_length) {
        Ok(native_return_length) => native_return_length,
        Err(_) => return Err(KeyValuePartialInformationError::ValueTooLarge),
    };

    write_value_information_header(buffer, value.value_type, data_length);
    if let Some(data_buffer) = buffer.get_mut(KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE..) {
        let data_bytes_to_copy = data_buffer.len().min(value.data.len());
        data_buffer[..data_bytes_to_copy].copy_from_slice(&value.data[..data_bytes_to_copy]);
    }

    let status = if buffer.len() < KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE {
        STATUS_BUFFER_TOO_SMALL
    } else if buffer.len() < required_length {
        STATUS_BUFFER_OVERFLOW
    } else {
        STATUS_SUCCESS
    };
    Ok(KeyValuePartialInformationQueryResult {
        status,
        return_length,
    })
}

/// Writes the `KeyValuePartialInformationAlign64` record for `value`.
///
/// This information class has no title index: its 8-byte header contains the
/// type and data length, followed immediately by the raw data. The byte-wise
/// encoder accepts buffers at any address, matching Wine's handling of aligned
/// and misaligned caller buffers.
///
/// The returned status is `STATUS_BUFFER_TOO_SMALL` when `buffer` is shorter
/// than the fixed header, `STATUS_BUFFER_OVERFLOW` when the header fits but the
/// complete data does not, and `STATUS_SUCCESS` when the full record fits.
/// `return_length` always reports the full required length.
///
/// # Errors
///
/// Returns [`KeyValuePartialInformationError::ValueTooLarge`] if the data length
/// or complete record length cannot fit the native 32-bit fields. The buffer is
/// unchanged in that case.
#[must_use = "check the NTSTATUS and required output length"]
pub fn query_value_key_partial_information_align64(
    value: &RegValue,
    buffer: &mut [u8],
) -> Result<KeyValuePartialInformationQueryResult, KeyValuePartialInformationError> {
    let data_length = match u32::try_from(value.data.len()) {
        Ok(converted_data_length) => converted_data_length,
        Err(_) => return Err(KeyValuePartialInformationError::ValueTooLarge),
    };
    let required_length =
        match KEY_VALUE_PARTIAL_INFORMATION_ALIGN64_HEADER_SIZE.checked_add(value.data.len()) {
            Some(total_length) => total_length,
            None => return Err(KeyValuePartialInformationError::ValueTooLarge),
        };
    let return_length = match u32::try_from(required_length) {
        Ok(converted_return_length) => converted_return_length,
        Err(_) => return Err(KeyValuePartialInformationError::ValueTooLarge),
    };

    write_partial_information_align64_header(buffer, value.value_type, data_length);
    if let Some(data_buffer) = buffer.get_mut(KEY_VALUE_PARTIAL_INFORMATION_ALIGN64_HEADER_SIZE..) {
        let data_bytes_to_copy = data_buffer.len().min(value.data.len());
        data_buffer[..data_bytes_to_copy].copy_from_slice(&value.data[..data_bytes_to_copy]);
    }

    let status = if buffer.len() < KEY_VALUE_PARTIAL_INFORMATION_ALIGN64_HEADER_SIZE {
        STATUS_BUFFER_TOO_SMALL
    } else if buffer.len() < required_length {
        STATUS_BUFFER_OVERFLOW
    } else {
        STATUS_SUCCESS
    };
    Ok(KeyValuePartialInformationQueryResult {
        status,
        return_length,
    })
}

/// The store that the query walk reads. Keys are paths relative to the hive
/// root, with no leading or trailing `\`.
pub trait RegistrySource {
    /// Returns whether `key` exists.
    fn key_exists(&self, key: &str) -> bool;

    /// Returns every value of `key` with its name, in any order.
    fn values(&self, key: &str) -> Vec<(String, RegValue)>;

    /// Returns the value `name` of `key`, or `None` if it does not exist.
    fn value(&self, key: &str, name: &str) -> Option<RegValue>;

    /// Deletes the value `name` of `key`. Deleting a missing value does nothing.
    fn delete_value(&mut self, key: &str, name: &str);
}

/// A `UNICODE_STRING` destination for a `DIRECT` string entry.
///
/// `length` is in bytes, as in `UNICODE_STRING`. A `None` buffer means the
/// walk allocates one. The C code does this with `RtlCreateUnicodeString`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegString {
    buffer: Option<Vec<u16>>,
    length: usize,
}

impl RegString {
    /// Returns a string with no buffer and length 0.
    pub const fn empty() -> Self {
        Self {
            buffer: None,
            length: 0,
        }
    }

    /// Returns a string over `buffer` with the given `length` in bytes.
    ///
    /// # Errors
    ///
    /// Returns [`RegError::InvalidParameter`] if `length` is larger than the
    /// buffer, which is `buffer.len() * 2` bytes.
    pub fn with_buffer(buffer: Vec<u16>, length: usize) -> Result<Self, RegError> {
        if length > buffer.len() * 2 {
            return Err(RegError::InvalidParameter);
        }
        Ok(Self {
            buffer: Some(buffer),
            length,
        })
    }

    /// Returns the buffer, or `None` if the walk has not allocated one yet.
    pub fn buffer(&self) -> Option<&[u16]> {
        self.buffer.as_deref()
    }

    /// Returns the length in bytes.
    pub fn length(&self) -> usize {
        self.length
    }

    /// Returns the buffer size in bytes, or 0 when there is no buffer.
    pub fn maximum_length(&self) -> usize {
        self.buffer.as_ref().map_or(0, |buffer| buffer.len() * 2)
    }
}

/// The destination of a `DIRECT` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A `UNICODE_STRING` for text values.
    String(RegString),
    /// A binary buffer. It holds the bytes written, or a `size`/`type`
    /// header followed by the bytes for the `UNICODE_STRING`-like layouts that
    /// [`query_registry_values`] describes.
    Binary(Vec<u8>),
}

/// The default of a query table entry, used when its value does not exist.
#[derive(Debug, Clone, Copy)]
pub struct DefaultValue<'a> {
    value_type: RegType,
    data: Option<&'a [u8]>,
    length: usize,
}

impl<'a> DefaultValue<'a> {
    /// Returns a default of type `value_type`. `data` is `None` for a NULL
    /// pointer. A `length` of 0 means the length is computed from the data.
    pub fn new(value_type: RegType, data: Option<&'a [u8]>, length: usize) -> Self {
        Self {
            value_type,
            data,
            length,
        }
    }
}

/// The routine that receives each value of a query entry. It gets the entry
/// name (or `None` if unnamed), the type and the data. A `NOVALUE` call receives
/// `RegType::NONE` and empty data regardless of whether it has a name. It returns
/// an NTSTATUS. `STATUS_SUCCESS` and `STATUS_BUFFER_TOO_SMALL` continue the walk.
pub type QueryRoutine<'a> = dyn FnMut(Option<&str>, RegType, &[u8]) -> NtStatus + 'a;

/// One entry of a query table, as `RTL_QUERY_REGISTRY_TABLE`.
pub struct QueryEntry<'a> {
    name: Option<&'a str>,
    flags: QueryFlags,
    routine: Option<&'a mut QueryRoutine<'a>>,
    target: Option<Target>,
    default: Option<DefaultValue<'a>>,
}

impl<'a> QueryEntry<'a> {
    /// Returns an entry for `name` with no flags, routine, target or default.
    /// A `None` name with no routine ends the table.
    pub fn new(name: Option<&'a str>) -> Self {
        Self {
            name,
            flags: QueryFlags::empty(),
            routine: None,
            target: None,
            default: None,
        }
    }

    /// Sets the flags of the entry.
    #[must_use]
    pub fn with_flags(mut self, flags: QueryFlags) -> Self {
        self.flags = flags;
        self
    }

    /// Sets the routine that receives the values.
    #[must_use]
    pub fn with_routine(mut self, routine: &'a mut QueryRoutine<'a>) -> Self {
        self.routine = Some(routine);
        self
    }

    /// Sets the destination of a `DIRECT` entry.
    #[must_use]
    pub fn with_target(mut self, target: Target) -> Self {
        self.target = Some(target);
        self
    }

    /// Sets the default that is used when the value does not exist.
    #[must_use]
    pub fn with_default(mut self, default: DefaultValue<'a>) -> Self {
        self.default = Some(default);
        self
    }

    /// Returns the destination of the entry, after the walk has written it.
    pub fn target(&self) -> Option<&Target> {
        self.target.as_ref()
    }
}

impl fmt::Debug for QueryEntry<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QueryEntry")
            .field("name", &self.name)
            .field("flags", &self.flags)
            .field("target", &self.target)
            .field("default", &self.default)
            .finish_non_exhaustive()
    }
}

/// Failure of [`query_registry_values`] or of a [`RegString`] constructor.
/// [`RegError::status`] gives the NTSTATUS that ntdll returns.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegError {
    /// The entry's flags, target or routine do not fit together, or the
    /// string length is larger than its buffer.
    InvalidParameter,
    /// The key, or a required value or enumeration, does not exist.
    ObjectNameNotFound,
    /// A default has no data, or its data is shorter than its length, or it
    /// has no terminator where one is needed.
    DataOverrun,
    /// A destination is too small for the value.
    BufferTooSmall,
    /// Environment expansion of a `REG_EXPAND_SZ` value failed.
    Environment(EnvError),
    /// A query routine returned this status, which is neither success nor
    /// `STATUS_BUFFER_TOO_SMALL`.
    Routine(NtStatus),
}

impl RegError {
    /// Returns the NTSTATUS that ntdll reports for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidParameter => STATUS_INVALID_PARAMETER,
            Self::ObjectNameNotFound => STATUS_OBJECT_NAME_NOT_FOUND,
            Self::DataOverrun => STATUS_DATA_OVERRUN,
            Self::BufferTooSmall => STATUS_BUFFER_TOO_SMALL,
            Self::Environment(error) => error.status(),
            Self::Routine(status) => status,
        }
    }
}

impl fmt::Display for RegError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter => f.write_str("query entry flags, target or routine conflict"),
            Self::ObjectNameNotFound => f.write_str("registry key or required value not found"),
            Self::DataOverrun => f.write_str("default data is missing or not terminated"),
            Self::BufferTooSmall => f.write_str("destination buffer too small"),
            Self::Environment(error) => write!(f, "environment expansion failed: {error}"),
            Self::Routine(status) => write!(f, "query routine returned {status:#010x}"),
        }
    }
}

impl std::error::Error for RegError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Environment(error) => Some(error),
            _ => None,
        }
    }
}

/// Walks `table` against `Path` `path` in `source`, as
/// `RtlQueryRegistryValues` does with `RTL_REGISTRY_ABSOLUTE`.
///
/// The walk stops at the first entry without a name and without a routine.
/// A `DIRECT` target that is too small, or a routine that returns
/// `STATUS_BUFFER_TOO_SMALL`, does not stop the walk.
///
/// # Errors
///
/// Returns [`RegError::ObjectNameNotFound`] if the root key or a `SUBKEY` does
/// not exist, or if a `REQUIRED` value or enumeration finds nothing. Returns
/// [`RegError::InvalidParameter`] for a `DIRECT` entry with a routine, a
/// `DIRECT` enumeration, or a type that does not fit its target. Returns
/// [`RegError::DataOverrun`] for an unusable default, and
/// [`RegError::Environment`] if expanding a `REG_EXPAND_SZ` value fails.
/// Returns [`RegError::Routine`] for a routine status other than success or
/// `STATUS_BUFFER_TOO_SMALL`. The walk stops at the first error.
pub fn query_registry_values<S: RegistrySource>(
    source: &mut S,
    path: &str,
    table: &mut [QueryEntry<'_>],
    environment: &Environment,
) -> Result<(), RegError> {
    let root = path.trim_matches('\\');
    if !source.key_exists(root) {
        return Err(RegError::ObjectNameNotFound);
    }
    let mut key = root.to_owned();
    for entry in table.iter_mut() {
        if entry.name.is_none() && entry.routine.is_none() {
            break;
        }
        if entry.flags.contains(QueryFlags::TOPKEY) {
            key = root.to_owned();
        }
        let name = if entry.flags.contains(QueryFlags::SUBKEY) {
            let subkey = entry.name.map_or("", |sub| sub.trim_matches('\\'));
            key = join_key(root, subkey);
            if !source.key_exists(&key) {
                return Err(RegError::ObjectNameNotFound);
            }
            None
        } else {
            entry.name
        };

        if entry.flags.contains(QueryFlags::NOVALUE) {
            if let Some(routine) = entry.routine.as_deref_mut() {
                routine_result(routine(entry.name, RegType::NONE, &[]))?;
            }
        } else if let Some(value_name) = name {
            query_named(source, &key, value_name, entry, environment)?;
        } else {
            enumerate(source, &key, entry, environment)?;
        }
    }
    Ok(())
}

/// Joins a subkey to the root path. An empty root or subkey adds nothing.
fn join_key(root: &str, subkey: &str) -> String {
    match (root.is_empty(), subkey.is_empty()) {
        (_, true) => root.to_owned(),
        (true, false) => subkey.to_owned(),
        (false, false) => format!("{root}\\{subkey}"),
    }
}

fn query_named<S: RegistrySource>(
    source: &mut S,
    key: &str,
    name: &str,
    entry: &mut QueryEntry<'_>,
    environment: &Environment,
) -> Result<(), RegError> {
    if let Some(value) = source.value(key, name) {
        let normalised = normalise(value);
        tolerate(report(
            entry,
            Some(name),
            normalised.value_type,
            &normalised.data,
            environment,
        ))?;
        if entry.flags.contains(QueryFlags::DELETE) {
            source.delete_value(key, name);
        }
        return Ok(());
    }

    let datum = entry.default.map(default_datum).transpose()?;
    match datum {
        Some((value_type, data)) if value_type != RegType::NONE => {
            tolerate(report(entry, Some(name), value_type, data, environment))
        }
        _ if entry.flags.contains(QueryFlags::REQUIRED) => Err(RegError::ObjectNameNotFound),
        _ => Ok(()),
    }
}

fn enumerate<S: RegistrySource>(
    source: &mut S,
    key: &str,
    entry: &mut QueryEntry<'_>,
    environment: &Environment,
) -> Result<(), RegError> {
    if entry.flags.contains(QueryFlags::DIRECT) {
        return Err(RegError::InvalidParameter);
    }
    let values = source.values(key);
    if values.is_empty() && entry.flags.contains(QueryFlags::REQUIRED) {
        return Err(RegError::ObjectNameNotFound);
    }
    let callback_name = entry.name;
    for (value_name, value) in values {
        let normalised = normalise(value);
        tolerate(report(
            entry,
            callback_name,
            normalised.value_type,
            &normalised.data,
            environment,
        ))?;
        if entry.flags.contains(QueryFlags::DELETE) {
            source.delete_value(key, &value_name);
        }
    }
    Ok(())
}

/// Keeps the walk going when a destination is too small. C skips that entry's
/// write and moves on to the next entry.
fn tolerate(result: Result<(), RegError>) -> Result<(), RegError> {
    match result {
        Err(RegError::BufferTooSmall) => Ok(()),
        other => other,
    }
}

/// Makes a `REG_MULTI_SZ` value end with two NULs, as the C code expects. Other
/// types are returned unchanged.
fn normalise(value: RegValue) -> RegValue {
    if value.value_type != RegType::MULTI_SZ {
        return value;
    }
    let mut units = to_units(&value.data);
    while !units.ends_with(&[0, 0]) {
        units.push(0);
    }
    RegValue {
        value_type: value.value_type,
        data: to_bytes(&units),
    }
}

/// Returns the type and bytes of a default. A `length` of 0 computes the length
/// from the data.
fn default_datum<'a>(default: DefaultValue<'a>) -> Result<(RegType, &'a [u8]), RegError> {
    let data = default.data.ok_or(RegError::DataOverrun)?;
    let length = if default.length == 0 {
        computed_length(default.value_type, data)?
    } else {
        default.length
    };
    let bytes = data.get(..length).ok_or(RegError::DataOverrun)?;
    Ok((default.value_type, bytes))
}

/// Returns the length in bytes of a default with no explicit length. Strings
/// end at their first NUL. A multi-string ends at its empty piece. Other types
/// have no computed length.
fn computed_length(value_type: RegType, data: &[u8]) -> Result<usize, RegError> {
    match value_type {
        RegType::SZ | RegType::EXPAND_SZ | RegType::LINK => {
            let units = to_units(data);
            let end = units
                .iter()
                .position(|&unit| unit == 0)
                .ok_or(RegError::DataOverrun)?;
            Ok((end + 1) * 2)
        }
        RegType::MULTI_SZ => {
            let units = to_units(data);
            let mut total = 0;
            for piece in units.split_inclusive(|unit| *unit == 0) {
                if piece.last() != Some(&0) {
                    return Err(RegError::DataOverrun);
                }
                total += piece.len();
                if piece.len() == 1 {
                    return Ok(total * 2);
                }
            }
            Err(RegError::DataOverrun)
        }
        _ => Ok(0),
    }
}

/// Delivers one value to the entry: to its target for `DIRECT`, otherwise to
/// its routine.
fn report(
    entry: &mut QueryEntry<'_>,
    name: Option<&str>,
    value_type: RegType,
    data: &[u8],
    environment: &Environment,
) -> Result<(), RegError> {
    let expand = !entry.flags.contains(QueryFlags::NOEXPAND);
    if entry.flags.contains(QueryFlags::DIRECT) {
        return report_direct(entry, value_type, data, expand, environment);
    }
    match entry.routine.as_deref_mut() {
        Some(routine) => call_routine(routine, name, value_type, data, expand, environment),
        None => Ok(()),
    }
}

fn report_direct(
    entry: &mut QueryEntry<'_>,
    value_type: RegType,
    data: &[u8],
    expand: bool,
    environment: &Environment,
) -> Result<(), RegError> {
    if entry.routine.is_some() {
        return Err(RegError::InvalidParameter);
    }
    let target = entry.target.as_mut().ok_or(RegError::InvalidParameter)?;
    match target {
        Target::String(string) => {
            store_direct_string(string, value_type, data, expand, environment)
        }
        Target::Binary(binary) => match value_type {
            RegType::SZ | RegType::EXPAND_SZ | RegType::LINK | RegType::MULTI_SZ => {
                Err(RegError::InvalidParameter)
            }
            _ => store_binary(binary, value_type, data),
        },
    }
}

fn store_direct_string(
    string: &mut RegString,
    value_type: RegType,
    data: &[u8],
    expand: bool,
    environment: &Environment,
) -> Result<(), RegError> {
    match (expand, value_type) {
        (true, RegType::EXPAND_SZ) => {
            let expanded = expand_text(data, environment)?;
            store_string(string, &expanded)
        }
        (_, RegType::SZ | RegType::LINK | RegType::EXPAND_SZ) => {
            store_string(string, &to_units(data))
        }
        (false, RegType::MULTI_SZ) => store_raw(string, &to_units(data)),
        _ => Err(RegError::InvalidParameter),
    }
}

fn call_routine(
    routine: &mut QueryRoutine<'_>,
    name: Option<&str>,
    value_type: RegType,
    data: &[u8],
    expand: bool,
    environment: &Environment,
) -> Result<(), RegError> {
    match (expand, value_type) {
        (true, RegType::EXPAND_SZ) => {
            let expanded = to_bytes(&expand_text(data, environment)?);
            routine_result(routine(name, RegType::SZ, &expanded))
        }
        (true, RegType::MULTI_SZ) => {
            let units = to_units(data);
            let mut rest = units.as_slice();
            // The C loop stops once two bytes remain, which is the final NUL
            // of a multi-string.
            while rest.len() > 2 {
                let nul = rest
                    .iter()
                    .position(|&unit| unit == 0)
                    .ok_or(RegError::DataOverrun)?;
                let (piece, after) = rest.split_at(nul + 1);
                routine_result(routine(name, RegType::SZ, &to_bytes(piece)))?;
                rest = after;
            }
            Ok(())
        }
        _ => routine_result(routine(name, value_type, data)),
    }
}

fn routine_result(status: NtStatus) -> Result<(), RegError> {
    match status {
        STATUS_SUCCESS | STATUS_BUFFER_TOO_SMALL => Ok(()),
        other => Err(RegError::Routine(other)),
    }
}

/// Expands the `REG_EXPAND_SZ` text in `data`. The result keeps its NUL.
fn expand_text(data: &[u8], environment: &Environment) -> Result<Vec<u16>, RegError> {
    let units = to_units(data);
    let mut expanded = vec![0u16; EXPAND_CAPACITY];
    let total = environment
        .expand_strings_unicode(text(&units), &mut expanded)
        .map_err(RegError::Environment)?;
    expanded.truncate(total);
    Ok(expanded)
}

/// Stores text into `string`. With no buffer, the walk allocates one holding
/// the text up to its NUL, plus that NUL. C does the same with
/// `RtlCreateUnicodeString`. With a buffer, the units are copied as they are.
fn store_string(string: &mut RegString, units: &[u16]) -> Result<(), RegError> {
    if string.buffer.is_none() {
        let mut owned = text(units).to_vec();
        owned.push(0);
        store_raw(string, &owned)
    } else {
        store_raw(string, units)
    }
}

fn store_raw(string: &mut RegString, units: &[u16]) -> Result<(), RegError> {
    if let Some(buffer) = string.buffer.as_mut() {
        buffer
            .get_mut(..units.len())
            .ok_or(RegError::BufferTooSmall)?
            .copy_from_slice(units);
    } else {
        string.buffer = Some(units.to_vec());
    }
    string.length = (units.len() * 2).saturating_sub(2);
    Ok(())
}

/// Writes `data` into a binary target. Data of up to 4 bytes is copied as it
/// is. Longer data goes into a `size`/`type`/data layout, unless the header
/// is negative, which means a plain copy.
fn store_binary(binary: &mut [u8], value_type: RegType, data: &[u8]) -> Result<(), RegError> {
    if data.len() <= 4 {
        return copy_into(binary, data);
    }
    let header = i32::from_le_bytes(*binary.first_chunk::<4>().ok_or(RegError::BufferTooSmall)?);
    let capacity = header.unsigned_abs();
    // Saturating keeps the capacity check exact. Any length above `u32::MAX`
    // is above the capacity either way, which is at most 2^31.
    let length = u32::try_from(data.len()).unwrap_or(u32::MAX);
    if length > capacity {
        return Ok(());
    }
    if header < 0 {
        return copy_into(binary, data);
    }
    let mut image = Vec::with_capacity(8 + data.len());
    image.extend_from_slice(&length.to_le_bytes());
    image.extend_from_slice(&value_type.raw().to_le_bytes());
    image.extend_from_slice(data);
    copy_into(binary, &image)
}

fn copy_into(destination: &mut [u8], source: &[u8]) -> Result<(), RegError> {
    destination
        .get_mut(..source.len())
        .ok_or(RegError::BufferTooSmall)?
        .copy_from_slice(source);
    Ok(())
}

/// Reads UTF-16LE units. A trailing odd byte is dropped.
fn to_units(data: &[u8]) -> Vec<u16> {
    data.as_chunks::<2>()
        .0
        .iter()
        .map(|&[lo, hi]| u16::from_le_bytes([lo, hi]))
        .collect()
}

fn to_bytes(units: &[u16]) -> Vec<u8> {
    units.iter().flat_map(|unit| unit.to_le_bytes()).collect()
}

/// Returns the units before the first NUL, or all of them if there is none.
fn text(units: &[u16]) -> &[u16] {
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    &units[..end]
}
