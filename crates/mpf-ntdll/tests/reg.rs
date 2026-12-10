//! Integration tests for `mpf_ntdll::reg`.
//!
//! Tests named `test_nt_reg_query_*` port one case from the
//! `RtlQueryRegistryValues` part of Wine's `dlls/ntdll/tests/reg.c`
//! (lines 2624-3155). Tests named `test_nt_query_value_key_basic_information_*` port
//! the `KeyValueBasicInformation` rows of `test_NtQueryValueKey`
//! (lines 661-677) using explicit name/value inputs. Tests named
//! `test_nt_query_value_key_full_information_*` port the
//! `KeyValueFullInformation` assertions at lines 735-757. Tests named
//! `test_nt_query_value_key_partial_information_align64_*` port the
//! `KeyValuePartialInformationAlign64` assertions at lines 699-734. Tests named
//! `test_nt_query_value_key_partial_information_*` port the partial-information
//! assertions at lines 680-697, 762-786, and 795-799 with explicit values.
//! Tests named `ours_reg_*` check behaviour of `dlls/ntdll/reg.c` that no Wine
//! case covers, and the deviations listed below.
//!
//! The registry is a [`FakeRegistry`] below the public `RegistrySource`
//! trait. It holds the keys that the C test creates in `WineTest`.
//!
//! # Skipped Wine cases
//!
//! - Lines 225-2623: the registry-backed tests and their helpers. They need
//!   the wineserver registry: `test_NtOpenKey` through `test_NtRegLoadKeyEx`,
//!   `test_RtlCheckRegistryKey` (lines 600-623) and `set_privileges` (line
//!   2498).
//! - `reg.c:575-585`, `643-660`, `759-761`, and `791-793`: registry setup,
//!   key/name construction, and the `NtSetValueKey` mutation are replaced by
//!   explicit input values and names.
//! - No `KeyValueBasicInformation` assertions at lines 661-677,
//!   `KeyValueFullInformation` assertions at lines 735-757,
//!   `KeyValuePartialInformationAlign64` assertions at lines 699-734, or
//!   `KeyValuePartialInformation` assertions at lines 680-697, 762-786, and
//!   795-799 are skipped.
//! - Lines 2790-2794, 2805-2809 and 2932-2937: commented-out cases. They are
//!   ported as `ours_reg_direct_multi_expand_is_invalid` and
//!   `ours_reg_direct_without_target_is_invalid`.
//! - Lines 2624-2686 (`query_routine`) and 2688-2706 (the buffers): replaced
//!   by `recorder` and the target helpers.
//! - Lines 2984-3010 (setup of the keys): replaced by `FakeRegistry::winetest`.
//! - Lines 3152-3153 (the final `RegDeleteKeyValueW` check): replaced by
//!   checking the fake registry directly.
//! - Line 3156 (`START_TEST`): the harness.
//!
//! # Deviations from Wine
//!
//! Each deviation is covered by an `ours_*` test. See the `reg` module docs
//! for the full list.
//!
//! - A `REQUIRED` entry with a usable default succeeds.
//! - A `REG_QWORD` default of 26 bytes is written into a typed buffer.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::error::Error;

use mpf_ntdll::env::{EnvError, Environment};
use mpf_ntdll::ntstatus::{
    NtStatus, STATUS_BUFFER_OVERFLOW, STATUS_BUFFER_TOO_SMALL, STATUS_DATA_OVERRUN,
    STATUS_INVALID_PARAMETER, STATUS_OBJECT_NAME_NOT_FOUND, STATUS_SUCCESS, STATUS_UNSUCCESSFUL,
};
use mpf_ntdll::reg::{
    query_registry_values, query_value_key_basic_information, query_value_key_full_information,
    query_value_key_partial_information, query_value_key_partial_information_align64, DefaultValue,
    KeyValueBasicInformationError, KeyValueFullInformationError, KeyValuePartialInformationError,
    QueryEntry, QueryFlags, RegError, RegString, RegType, RegValue, RegistrySource, Target,
    KEY_VALUE_BASIC_INFORMATION_HEADER_SIZE, KEY_VALUE_FULL_INFORMATION_HEADER_SIZE,
    KEY_VALUE_PARTIAL_INFORMATION_ALIGN64_HEADER_SIZE, KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE,
};

const WINETEST: &str = "\\WineTest";
const EMPTY: &[u8] = &[];

/// One value as the routine received it.
#[derive(Debug, PartialEq)]
struct Call {
    name: Option<String>,
    value_type: RegType,
    data: Vec<u8>,
}

fn call(name: Option<&str>, value_type: RegType, data: Vec<u8>) -> Call {
    Call {
        name: name.map(str::to_owned),
        value_type,
        data,
    }
}

/// A routine that records each call and returns `status`.
fn recorder(
    calls: &RefCell<Vec<Call>>,
    status: NtStatus,
) -> impl FnMut(Option<&str>, RegType, &[u8]) -> NtStatus + '_ {
    move |name: Option<&str>, value_type: RegType, data: &[u8]| {
        calls
            .borrow_mut()
            .push(call(name, value_type, data.to_vec()));
        status
    }
}

/// An in-memory registry. Values keep their insertion order, which is the
/// order that enumeration reports them in.
struct FakeRegistry {
    keys: BTreeMap<String, Vec<(String, RegValue)>>,
}

impl FakeRegistry {
    /// The keys of the C test: `WineTest` with four values, `WineTest\subkey`
    /// with one, and an empty `WineTest\empty`.
    fn winetest() -> Self {
        let root = vec![
            (
                "WindowsDrive".to_owned(),
                regvalue(RegType::EXPAND_SZ, wide_nul("%SYSTEMDRIVE%")),
            ),
            (
                "CapitalsOfEurope".to_owned(),
                regvalue(RegType::MULTI_SZ, text_bytes("Brussels\0Paris\0%PATH%")),
            ),
            (
                "MeaningOfLife32".to_owned(),
                regvalue(RegType::DWORD, dword(0x2a)),
            ),
            (
                "MeaningOfLife64".to_owned(),
                regvalue(RegType::QWORD, qword(0x2a)),
            ),
        ];
        let mut keys = BTreeMap::new();
        keys.insert("WineTest".to_owned(), root);
        keys.insert(
            "WineTest\\subkey".to_owned(),
            vec![(
                "Color".to_owned(),
                regvalue(RegType::SZ, wide_nul("Yellow")),
            )],
        );
        keys.insert("WineTest\\empty".to_owned(), Vec::new());
        Self { keys }
    }
}

impl RegistrySource for FakeRegistry {
    fn key_exists(&self, key: &str) -> bool {
        self.keys.contains_key(key)
    }

    fn values(&self, key: &str) -> Vec<(String, RegValue)> {
        self.keys.get(key).map_or_else(Vec::new, Vec::clone)
    }

    fn value(&self, key: &str, name: &str) -> Option<RegValue> {
        let values = self.keys.get(key)?;
        values
            .iter()
            .find(|(value_name, _)| value_name.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
    }

    fn delete_value(&mut self, key: &str, name: &str) {
        if let Some(values) = self.keys.get_mut(key) {
            values.retain(|(value_name, _)| !value_name.eq_ignore_ascii_case(name));
        }
    }
}

fn regvalue(value_type: RegType, data: Vec<u8>) -> RegValue {
    RegValue { value_type, data }
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn units_bytes(units: &[u16]) -> Vec<u8> {
    units.iter().flat_map(|unit| unit.to_le_bytes()).collect()
}

fn text_bytes(text: &str) -> Vec<u8> {
    units_bytes(&utf16(text))
}

/// The UTF-16 bytes of `text` with a terminating NUL.
fn wide_nul(text: &str) -> Vec<u8> {
    let mut units = utf16(text);
    units.push(0);
    units_bytes(&units)
}

fn dword(value: u32) -> Vec<u8> {
    value.to_le_bytes().to_vec()
}

fn basic_information_value() -> (Vec<u16>, RegValue) {
    (utf16("deletetest"), regvalue(RegType::DWORD, dword(711)))
}

fn qword(value: u64) -> Vec<u8> {
    value.to_le_bytes().to_vec()
}

/// The environment `SYSTEMDRIVE=C:`.
fn environment() -> Environment {
    let mut units = utf16("SYSTEMDRIVE=C:");
    units.extend_from_slice(&[0, 0]);
    Environment::from_units(&units).expect("the test block should be well formed")
}

/// An environment with `BIG` of 30000 units. Two expansions of `%BIG%`
/// overflow the expansion buffer.
fn big_environment() -> Environment {
    let mut units = utf16("BIG=");
    units.extend(std::iter::repeat_n(0x78u16, 30000));
    units.extend_from_slice(&[0, 0]);
    Environment::from_units(&units).expect("the test block should be well formed")
}

/// A `UNICODE_STRING` target of `max_bytes` bytes. The buffer is filled with
/// the 0x2323 sentinel, as in the C test, so a write that does not happen is
/// visible. A NUL ends the buffer, and the length leaves room for it.
fn direct_string(max_bytes: usize) -> Target {
    let mut buffer = vec![0x2323u16; max_bytes / 2];
    buffer[(max_bytes - 2) / 2] = 0;
    Target::String(
        RegString::with_buffer(buffer, max_bytes - 2).expect("the length should fit the buffer"),
    )
}

/// A 32-byte binary target. Its first four bytes are `header`, as in the C
/// `size`/data union. The rest is the 0x23 sentinel.
fn sized(header: i32) -> Target {
    let mut bytes = header.to_le_bytes().to_vec();
    bytes.resize(32, 0x23);
    Target::Binary(bytes)
}

/// A 40-byte `size`/`type`/data target. `size` is in the first four bytes.
fn typed(size: u32) -> Target {
    let mut bytes = size.to_le_bytes().to_vec();
    bytes.resize(40, 0x23);
    Target::Binary(bytes)
}

fn string_of(target: &Target) -> Option<&RegString> {
    match target {
        Target::String(string) => Some(string),
        Target::Binary(_) => None,
    }
}

fn binary_of(target: &Target) -> Option<&[u8]> {
    match target {
        Target::Binary(bytes) => Some(bytes.as_slice()),
        Target::String(_) => None,
    }
}

fn assert_string(target: &Target, length: usize, prefix: &[u16]) {
    let string = string_of(target).expect("the target should be a string");
    assert_eq!(string.length(), length, "the string length in bytes");
    let buffer = string.buffer().expect("the string should have a buffer");
    assert_eq!(
        buffer.get(..prefix.len()),
        Some(prefix),
        "the leading units of the buffer"
    );
}

fn assert_binary_prefix(target: &Target, expected: &[u8]) {
    let bytes = binary_of(target).expect("the target should be binary");
    assert_eq!(
        bytes.get(..expected.len()),
        Some(expected),
        "the leading bytes of the target"
    );
}

fn walk(
    registry: &mut FakeRegistry,
    path: &str,
    table: &mut [QueryEntry<'_>],
) -> Result<(), RegError> {
    query_registry_values(registry, path, table, &environment())
}

/// Runs the walk with the environment that overflows on `%BIG%%BIG%` and
/// returns the error.
fn env_overflow() -> RegError {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("%BIG%%BIG%");
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(direct_string(64))
        .with_default(DefaultValue::new(
            RegType::EXPAND_SZ,
            Some(data.as_slice()),
            0,
        ))];
    query_registry_values(&mut registry, WINETEST, &mut table, &big_environment())
        .expect_err("expanding %BIG%%BIG% should overflow the environment")
}

const DELETETEST_BASIC_HEADER: [u8; KEY_VALUE_BASIC_INFORMATION_HEADER_SIZE] =
    [0, 0, 0, 0, 4, 0, 0, 0, 20, 0, 0, 0];
const DELETETEST_FULL_HEADER: [u8; KEY_VALUE_FULL_INFORMATION_HEADER_SIZE] =
    [0, 0, 0, 0, 4, 0, 0, 0, 40, 0, 0, 0, 4, 0, 0, 0, 20, 0, 0, 0];
const DELETETEST_PARTIAL_HEADER: [u8; KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE] =
    [0, 0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0];
const DELETETEST_ALIGN64_PARTIAL_HEADER: [u8; KEY_VALUE_PARTIAL_INFORMATION_ALIGN64_HEADER_SIZE] =
    [4, 0, 0, 0, 4, 0, 0, 0];
const STRINGTEST_PARTIAL_HEADER: [u8; KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE] =
    [0, 0, 0, 0, 1, 0, 0, 0, 12, 0, 0, 0];
const CUSTTEST_PARTIAL_HEADER: [u8; KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE] =
    [0, 0, 0, 0, 0, 255, 0, 255, 0, 0, 0, 0];

#[test]
fn test_nt_query_value_key_basic_information_empty_and_short_buffers() {
    let (name, value) = basic_information_value();

    for capacity in [0, 1, KEY_VALUE_BASIC_INFORMATION_HEADER_SIZE - 1] {
        let mut buffer = vec![0xbd; capacity];
        let result = query_value_key_basic_information(&name, &value, &mut buffer)
            .expect("the Wine value name should fit the UNICODE_STRING length field");
        assert_eq!(
            result.status, STATUS_BUFFER_TOO_SMALL,
            "a buffer shorter than the fixed header should be too small"
        );
        assert_eq!(
            result.return_length, 32,
            "short buffers should report the full 12-byte-header-plus-name length"
        );
        assert_eq!(
            buffer.as_slice(),
            &DELETETEST_BASIC_HEADER[..capacity],
            "only the available prefix of the fixed header should be written"
        );
    }
}

#[test]
fn test_nt_query_value_key_basic_information_header_only_overflows() {
    let (name, value) = basic_information_value();
    let mut buffer = [0xbd; KEY_VALUE_BASIC_INFORMATION_HEADER_SIZE];
    let result = query_value_key_basic_information(&name, &value, &mut buffer)
        .expect("the Wine value name should fit the UNICODE_STRING length field");

    assert_eq!(
        result.status, STATUS_BUFFER_OVERFLOW,
        "a header-sized buffer should report an incomplete name"
    );
    assert_eq!(
        result.return_length, 32,
        "the result length should include the full value name"
    );
    assert_eq!(
        buffer, DELETETEST_BASIC_HEADER,
        "the fixed header should contain title index, type, and name length"
    );
}

#[test]
fn test_nt_query_value_key_basic_information_partial_name_overflows() {
    let (name, value) = basic_information_value();
    let name_bytes = units_bytes(&name);
    let copied_name_bytes = 3;
    let mut expected = DELETETEST_BASIC_HEADER.to_vec();
    expected.extend_from_slice(&name_bytes[..copied_name_bytes]);
    let mut buffer = vec![0xbd; expected.len()];
    let result = query_value_key_basic_information(&name, &value, &mut buffer)
        .expect("the Wine value name should fit the UNICODE_STRING length field");

    assert_eq!(
        result.status, STATUS_BUFFER_OVERFLOW,
        "a buffer with only part of the name should report overflow"
    );
    assert_eq!(
        result.return_length, 32,
        "a partial name should still report the complete record length"
    );
    assert_eq!(
        buffer, expected,
        "the buffer should contain the header and only available UTF-16LE name bytes"
    );
}

#[test]
fn test_nt_query_value_key_basic_information_full_buffer_succeeds() {
    let (name, value) = basic_information_value();
    let mut expected = DELETETEST_BASIC_HEADER.to_vec();
    expected.extend_from_slice(&units_bytes(&name));
    let mut buffer = vec![0xbd; expected.len()];
    let result = query_value_key_basic_information(&name, &value, &mut buffer)
        .expect("the Wine value name should fit the UNICODE_STRING length field");

    assert_eq!(
        result.status, STATUS_SUCCESS,
        "a buffer holding the whole record should succeed"
    );
    assert_eq!(
        result.return_length, 32,
        "the result length should be the fixed header plus the name"
    );
    assert_eq!(
        buffer, expected,
        "the full record should match the Wine header and UTF-16LE name layout"
    );
}

#[test]
fn test_nt_query_value_key_full_information_empty_and_short_buffers() {
    let (name, value) = basic_information_value();

    for capacity in [0, 1, KEY_VALUE_FULL_INFORMATION_HEADER_SIZE - 1] {
        let mut buffer = vec![0xbd; capacity];
        let result = query_value_key_full_information(&name, &value, &mut buffer)
            .expect("the Wine value name and data should fit native length fields");
        assert_eq!(
            result.status, STATUS_BUFFER_TOO_SMALL,
            "a buffer shorter than the fixed header should be too small"
        );
        assert_eq!(
            result.return_length, 44,
            "short buffers should report header, name, and data length"
        );
        assert_eq!(
            buffer.as_slice(),
            &DELETETEST_FULL_HEADER[..capacity],
            "only the available prefix of the fixed header should be written"
        );
    }
}

#[test]
fn test_nt_query_value_key_full_information_header_only_overflows() {
    let (name, value) = basic_information_value();
    let mut buffer = [0xbd; KEY_VALUE_FULL_INFORMATION_HEADER_SIZE];
    let result = query_value_key_full_information(&name, &value, &mut buffer)
        .expect("the Wine value name and data should fit native length fields");

    assert_eq!(
        result.status, STATUS_BUFFER_OVERFLOW,
        "a header-sized buffer should report the missing name and data"
    );
    assert_eq!(result.return_length, 44);
    assert_eq!(
        buffer, DELETETEST_FULL_HEADER,
        "the header should contain offset 40, four data bytes, and a 20-byte name"
    );
}

#[test]
fn test_nt_query_value_key_full_information_partial_name_overflows() {
    let (name, value) = basic_information_value();
    let name_bytes = units_bytes(&name);
    let copied_name_bytes = 3;
    let mut expected = DELETETEST_FULL_HEADER.to_vec();
    expected.extend_from_slice(&name_bytes[..copied_name_bytes]);
    let mut buffer = vec![0xbd; KEY_VALUE_FULL_INFORMATION_HEADER_SIZE + name_bytes.len() + 5];
    let result = query_value_key_full_information(&name, &value, &mut buffer[..expected.len()])
        .expect("the Wine value name and data should fit native length fields");

    assert_eq!(
        result.status, STATUS_BUFFER_OVERFLOW,
        "a buffer with only part of the name should report overflow"
    );
    assert_eq!(result.return_length, 44);
    assert_eq!(
        &buffer[..expected.len()],
        expected.as_slice(),
        "the available prefix should contain the header and partial UTF-16LE name"
    );
    assert!(
        buffer[expected.len()..].iter().all(|byte| *byte == 0xbd),
        "bytes beyond the supplied buffer length should retain the sentinel"
    );
}

#[test]
fn test_nt_query_value_key_full_information_partial_data_overflows() {
    let (name, value) = basic_information_value();
    let name_bytes = units_bytes(&name);
    let copied_data_bytes = 2;
    let supplied_length =
        KEY_VALUE_FULL_INFORMATION_HEADER_SIZE + name_bytes.len() + copied_data_bytes;
    let mut expected = DELETETEST_FULL_HEADER.to_vec();
    expected.extend_from_slice(&name_bytes);
    expected.extend_from_slice(&value.data[..copied_data_bytes]);
    let mut buffer = vec![0xbd; supplied_length + 1];
    let result = query_value_key_full_information(&name, &value, &mut buffer[..supplied_length])
        .expect("the Wine value name and data should fit native length fields");

    assert_eq!(
        result.status, STATUS_BUFFER_OVERFLOW,
        "a buffer ending partway through data should report overflow"
    );
    assert_eq!(result.return_length, 44);
    assert_eq!(
        &buffer[..supplied_length],
        expected.as_slice(),
        "the name should be followed immediately by the available data prefix"
    );
    assert_eq!(
        buffer[supplied_length], 0xbd,
        "the byte after the supplied buffer should retain the sentinel"
    );
}

#[test]
fn test_nt_query_value_key_full_information_full_buffer_succeeds() {
    let (name, value) = basic_information_value();
    let name_bytes = units_bytes(&name);
    let mut expected = DELETETEST_FULL_HEADER.to_vec();
    expected.extend_from_slice(&name_bytes);
    expected.extend_from_slice(&value.data);
    let mut buffer = vec![0xbd; expected.len() + 1];
    let result = query_value_key_full_information(&name, &value, &mut buffer[..expected.len()])
        .expect("the Wine value name and data should fit native length fields");

    assert_eq!(result.status, STATUS_SUCCESS);
    assert_eq!(result.return_length, 44);
    assert_eq!(
        &buffer[..expected.len()],
        expected.as_slice(),
        "the complete record should match Wine's full-information layout"
    );
    assert_eq!(
        buffer[expected.len()],
        0xbd,
        "the byte after the complete record should retain the sentinel"
    );
}

#[test]
fn test_nt_query_value_key_full_information_data_offset_is_not_aligned() {
    let name = utf16("x");
    let value = regvalue(RegType::DWORD, dword(711));
    let mut expected = vec![0; KEY_VALUE_FULL_INFORMATION_HEADER_SIZE];
    expected[4..8].copy_from_slice(&RegType::DWORD.raw().to_le_bytes());
    expected[8..12].copy_from_slice(&22_u32.to_le_bytes());
    expected[12..16].copy_from_slice(&4_u32.to_le_bytes());
    expected[16..20].copy_from_slice(&2_u32.to_le_bytes());
    expected.extend_from_slice(&units_bytes(&name));
    expected.extend_from_slice(&value.data);
    let mut buffer = vec![0xbd; expected.len()];
    let result = query_value_key_full_information(&name, &value, &mut buffer)
        .expect("the one-unit value name and DWORD should fit native length fields");

    assert_eq!(result.status, STATUS_SUCCESS);
    assert_eq!(result.return_length, 26);
    assert_eq!(
        buffer, expected,
        "DataOffset should be 20 plus the two-byte name, with no alignment padding"
    );
}

#[test]
fn test_nt_query_value_key_full_information_rejects_unrepresentable_name() {
    let name = vec![0; usize::from(u16::MAX) / std::mem::size_of::<u16>() + 1];
    let value = regvalue(RegType::DWORD, dword(711));
    let mut buffer = [0xbd; KEY_VALUE_FULL_INFORMATION_HEADER_SIZE];
    let result = query_value_key_full_information(&name, &value, &mut buffer);

    assert_eq!(
        result,
        Err(KeyValueFullInformationError::NameTooLong),
        "a name longer than UNICODE_STRING.Length can represent should fail"
    );
    assert_eq!(
        buffer, [0xbd; KEY_VALUE_FULL_INFORMATION_HEADER_SIZE],
        "an unrepresentable name should not modify the output buffer"
    );
}

#[test]
fn test_nt_query_value_key_basic_information_rejects_unrepresentable_name() {
    let name = vec![0; usize::from(u16::MAX) / std::mem::size_of::<u16>() + 1];
    let value = regvalue(RegType::DWORD, dword(711));
    let mut buffer = [0xbd; KEY_VALUE_BASIC_INFORMATION_HEADER_SIZE];
    let result = query_value_key_basic_information(&name, &value, &mut buffer);

    assert_eq!(
        result,
        Err(KeyValueBasicInformationError::NameTooLong),
        "a name longer than UNICODE_STRING.Length can represent should fail"
    );
    assert_eq!(
        buffer, [0xbd; KEY_VALUE_BASIC_INFORMATION_HEADER_SIZE],
        "an unrepresentable name should not modify the output buffer"
    );
}

#[test]
fn test_nt_query_value_key_partial_information_dword_header_overflows() {
    let (_, value) = basic_information_value();
    let mut buffer = [0xbd; KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE];
    let result = query_value_key_partial_information(&value, &mut buffer)
        .expect("the DWORD value should fit native length fields");

    assert_eq!(
        result.status, STATUS_BUFFER_OVERFLOW,
        "a header-sized buffer should report missing DWORD data"
    );
    assert_eq!(
        result.return_length, 16,
        "the return length should include the 12-byte header and four data bytes"
    );
    assert_eq!(
        buffer, DELETETEST_PARTIAL_HEADER,
        "the header should contain title index, type, and data length"
    );
}

#[test]
fn test_nt_query_value_key_partial_information_dword_succeeds() {
    let (_, value) = basic_information_value();
    let mut expected = DELETETEST_PARTIAL_HEADER.to_vec();
    expected.extend_from_slice(&value.data);
    let mut buffer = vec![0xbd; expected.len()];
    let result = query_value_key_partial_information(&value, &mut buffer)
        .expect("the DWORD value should fit native length fields");

    assert_eq!(
        result.status, STATUS_SUCCESS,
        "a buffer holding the whole DWORD record should succeed"
    );
    assert_eq!(
        result.return_length, 16,
        "the return length should include the header and DWORD data"
    );
    assert_eq!(
        buffer, expected,
        "the full record should contain the little-endian DWORD bytes"
    );
}

#[test]
fn test_nt_query_value_key_partial_information_string_preserves_sentinel() {
    let value = regvalue(RegType::SZ, text_bytes("string"));
    let required_length = KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE + value.data.len();
    let mut expected = STRINGTEST_PARTIAL_HEADER.to_vec();
    expected.extend_from_slice(&value.data);
    let mut buffer = vec![0xbd; required_length + 1];
    let result = query_value_key_partial_information(&value, &mut buffer[..required_length])
        .expect("the truncated REG_SZ data should fit native length fields");

    assert_eq!(
        result.status, STATUS_SUCCESS,
        "a buffer holding the whole string record should succeed"
    );
    assert_eq!(
        result.return_length, 24,
        "the return length should include the 12-byte header and 12 data bytes"
    );
    assert_eq!(
        &buffer[..required_length],
        expected.as_slice(),
        "the record should contain the truncated UTF-16LE string bytes"
    );
    assert_eq!(
        buffer[required_length], 0xbd,
        "the byte after the returned record should retain the Wine sentinel"
    );
}

#[test]
fn test_nt_query_value_key_partial_information_short_buffer_boundaries() {
    let value = regvalue(RegType::SZ, text_bytes("string"));
    let mut empty_buffer: [u8; 0] = [];
    let empty_result = query_value_key_partial_information(&value, &mut empty_buffer)
        .expect("the string data should fit native length fields");
    assert_eq!(
        empty_result.status, STATUS_BUFFER_TOO_SMALL,
        "a zero-length buffer should be too small for the fixed header"
    );
    assert_eq!(
        empty_result.return_length, 24,
        "a zero-length buffer should report the complete string record size"
    );

    for (capacity, expected_status) in [
        (0, STATUS_BUFFER_TOO_SMALL),
        (1, STATUS_BUFFER_TOO_SMALL),
        (
            KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE - 1,
            STATUS_BUFFER_TOO_SMALL,
        ),
        (
            KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE,
            STATUS_BUFFER_OVERFLOW,
        ),
    ] {
        let mut buffer = [0xbd; 25];
        let result = query_value_key_partial_information(&value, &mut buffer[..capacity])
            .expect("the string data should fit native length fields");
        assert_eq!(
            result.status, expected_status,
            "the status should change at the fixed-header boundary"
        );
        assert_eq!(
            result.return_length, 24,
            "every short-buffer query should report the complete string record size"
        );
        assert_eq!(
            &buffer[..capacity],
            &STRINGTEST_PARTIAL_HEADER[..capacity],
            "the available header prefix should be written"
        );
        assert!(
            buffer[capacity..].iter().all(|byte| *byte == 0xbd),
            "bytes beyond the supplied buffer length should retain the sentinel"
        );
    }
}

#[test]
fn test_nt_query_value_key_partial_information_empty_data_keeps_raw_type() {
    let value = regvalue(RegType::from_raw(0xff00_ff00), EMPTY.to_vec());
    let mut buffer = [0xbd; KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE + 4];
    let result = query_value_key_partial_information(&value, &mut buffer)
        .expect("an empty value should fit native length fields");

    assert_eq!(
        result.status, STATUS_SUCCESS,
        "an empty-data value should succeed when the fixed header fits"
    );
    assert_eq!(
        result.return_length, 12,
        "an empty-data record should have only the fixed header"
    );
    assert_eq!(
        &buffer[..KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE],
        &CUSTTEST_PARTIAL_HEADER,
        "the unknown registry type and zero data length should be preserved"
    );
    assert_eq!(
        &buffer[KEY_VALUE_PARTIAL_INFORMATION_HEADER_SIZE..],
        &[0xbd; 4],
        "an empty data field should leave the trailing buffer bytes unchanged"
    );
}

#[test]
fn test_nt_query_value_key_partial_information_align64_short_buffer_boundaries() {
    let (_, value) = basic_information_value();
    let required_length = KEY_VALUE_PARTIAL_INFORMATION_ALIGN64_HEADER_SIZE + value.data.len();

    for (capacity, expected_status) in [
        (0, STATUS_BUFFER_TOO_SMALL),
        (1, STATUS_BUFFER_TOO_SMALL),
        (
            KEY_VALUE_PARTIAL_INFORMATION_ALIGN64_HEADER_SIZE - 1,
            STATUS_BUFFER_TOO_SMALL,
        ),
        (
            KEY_VALUE_PARTIAL_INFORMATION_ALIGN64_HEADER_SIZE,
            STATUS_BUFFER_OVERFLOW,
        ),
    ] {
        let mut buffer = vec![0xbd; required_length + 1];
        let result = query_value_key_partial_information_align64(&value, &mut buffer[..capacity])
            .expect("the DWORD value should fit native length fields");

        assert_eq!(result.status, expected_status);
        assert_eq!(result.return_length, 12);
        assert_eq!(
            &buffer[..capacity],
            &DELETETEST_ALIGN64_PARTIAL_HEADER[..capacity],
            "the available Type/DataLength header prefix should be written"
        );
        assert!(
            buffer[capacity..].iter().all(|byte| *byte == 0xbd),
            "bytes beyond the supplied buffer length should retain the sentinel"
        );
    }
}

#[test]
fn test_nt_query_value_key_partial_information_align64_partial_data_overflows() {
    let (_, value) = basic_information_value();
    let copied_data_bytes = 2;
    let supplied_length = KEY_VALUE_PARTIAL_INFORMATION_ALIGN64_HEADER_SIZE + copied_data_bytes;
    let mut expected = DELETETEST_ALIGN64_PARTIAL_HEADER.to_vec();
    expected.extend_from_slice(&value.data[..copied_data_bytes]);
    let mut buffer = vec![0xbd; supplied_length + 1];
    let result =
        query_value_key_partial_information_align64(&value, &mut buffer[..supplied_length])
            .expect("the DWORD value should fit native length fields");

    assert_eq!(result.status, STATUS_BUFFER_OVERFLOW);
    assert_eq!(result.return_length, 12);
    assert_eq!(&buffer[..supplied_length], expected.as_slice());
    assert_eq!(buffer[supplied_length], 0xbd);
}

#[test]
fn test_nt_query_value_key_partial_information_align64_succeeds_on_aligned_and_unaligned_buffers() {
    let (_, value) = basic_information_value();
    let required_length = KEY_VALUE_PARTIAL_INFORMATION_ALIGN64_HEADER_SIZE + value.data.len();
    let mut expected = DELETETEST_ALIGN64_PARTIAL_HEADER.to_vec();
    expected.extend_from_slice(&value.data);

    let mut aligned_buffer = vec![0xbd; required_length + 8];
    let aligned_start = aligned_buffer.as_ptr().align_offset(8);
    assert_ne!(
        aligned_start,
        usize::MAX,
        "the byte buffer can be aligned to 8"
    );
    let aligned_end = aligned_start
        .checked_add(required_length)
        .expect("the aligned record end should be representable");
    let aligned_result = query_value_key_partial_information_align64(
        &value,
        &mut aligned_buffer[aligned_start..aligned_end],
    )
    .expect("the DWORD value should fit native length fields");

    assert_eq!(aligned_result.status, STATUS_SUCCESS);
    assert_eq!(aligned_result.return_length, 12);
    assert_eq!(
        &aligned_buffer[aligned_start..aligned_end],
        expected.as_slice()
    );
    assert!(aligned_buffer[..aligned_start]
        .iter()
        .all(|byte| *byte == 0xbd));
    assert!(aligned_buffer[aligned_end..]
        .iter()
        .all(|byte| *byte == 0xbd));

    let mut unaligned_buffer = vec![0xbd; required_length + 12];
    let next_aligned_offset = unaligned_buffer.as_ptr().align_offset(8);
    assert_ne!(
        next_aligned_offset,
        usize::MAX,
        "the byte buffer can be aligned to 8"
    );
    let unaligned_start = next_aligned_offset
        .checked_add(4)
        .expect("the misaligned record start should be representable");
    let unaligned_end = unaligned_start
        .checked_add(required_length)
        .expect("the misaligned record end should be representable");
    let unaligned_slice = &mut unaligned_buffer[unaligned_start..unaligned_end];
    assert_eq!(
        unaligned_slice.as_ptr().align_offset(8),
        4,
        "the test buffer should start four bytes off an 8-byte boundary"
    );
    let unaligned_result = query_value_key_partial_information_align64(&value, unaligned_slice)
        .expect("the DWORD value should fit native length fields");

    assert_eq!(unaligned_result.status, STATUS_SUCCESS);
    assert_eq!(unaligned_result.return_length, 12);
    assert_eq!(
        &unaligned_buffer[unaligned_start..unaligned_end],
        expected.as_slice()
    );
    assert!(unaligned_buffer[..unaligned_start]
        .iter()
        .all(|byte| *byte == 0xbd));
    assert!(unaligned_buffer[unaligned_end..]
        .iter()
        .all(|byte| *byte == 0xbd));
}

#[test]
fn ours_reg_key_value_full_information_error_display() {
    assert_eq!(
        KeyValueFullInformationError::NameTooLong.to_string(),
        "value name exceeds the UNICODE_STRING length limit"
    );
    assert_eq!(
        KeyValueFullInformationError::ValueTooLarge.to_string(),
        "value data, data offset, or record length exceeds the native 32-bit limit"
    );
}

#[test]
fn ours_reg_key_value_partial_information_error_display() {
    assert_eq!(
        KeyValuePartialInformationError::ValueTooLarge.to_string(),
        "value data or record length exceeds the native 32-bit limit",
        "the length error should describe the native record limit"
    );
}

/// The model error explains which native limit the name exceeded.
#[test]
fn ours_reg_key_value_basic_information_error_display() {
    assert_eq!(
        KeyValueBasicInformationError::NameTooLong.to_string(),
        "value name exceeds the UNICODE_STRING length limit",
        "the name-length error should describe its native limit"
    );
}

#[test]
fn test_nt_reg_query_routine_enumerates_root() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(None).with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "enumerating the root should succeed");
    assert_eq!(
        calls.into_inner(),
        vec![
            call(None, RegType::SZ, wide_nul("C:")),
            call(None, RegType::SZ, wide_nul("Brussels")),
            call(None, RegType::SZ, wide_nul("Paris")),
            call(None, RegType::SZ, wide_nul("%PATH%")),
            call(None, RegType::DWORD, dword(0x2a)),
            call(None, RegType::QWORD, qword(0x2a)),
        ],
        "an unnamed query entry should pass no callback name while enumerating values"
    );
}

#[test]
fn test_nt_reg_query_unnamed_enumeration_callback_name_for_named_value() {
    let mut registry = FakeRegistry {
        keys: BTreeMap::from([(
            "WineTest".to_owned(),
            vec![(
                "NamedValue".to_owned(),
                regvalue(RegType::SZ, wide_nul("value")),
            )],
        )]),
    };
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(None).with_routine(&mut routine)];
        query_registry_values(&mut registry, WINETEST, &mut table, &environment())
    };
    assert_eq!(result, Ok(()), "enumerating a named value should succeed");
    assert_eq!(
        calls.into_inner(),
        vec![call(None, RegType::SZ, wide_nul("value"))],
        "the callback should receive the unnamed query entry's name, not the registry value name"
    );
}

#[test]
fn test_nt_reg_query_name_without_routine() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [
        QueryEntry::new(Some("WindowsDrive")),
        QueryEntry::new(Some("CapitalsOfEurope")),
    ];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "named entries without a routine should be ignored"
    );
}

#[test]
fn test_nt_reg_query_novalue_named() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("WindowsDrive"))
            .with_flags(QueryFlags::NOVALUE)
            .with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "a named NOVALUE entry should succeed");
    assert_eq!(
        calls.into_inner(),
        vec![call(Some("WindowsDrive"), RegType::NONE, Vec::new())],
        "Wine should pass the entry name without reading its value"
    );
}

#[test]
fn test_nt_reg_query_novalue_unnamed() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut first = recorder(&calls, STATUS_SUCCESS);
        let mut second = recorder(&calls, STATUS_SUCCESS);
        let mut table = [
            QueryEntry::new(None)
                .with_flags(QueryFlags::NOVALUE)
                .with_routine(&mut first),
            QueryEntry::new(None)
                .with_flags(QueryFlags::NOVALUE)
                .with_routine(&mut second),
        ];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "two unnamed NOVALUE entries should succeed");
    assert_eq!(
        calls.into_inner(),
        vec![
            call(None, RegType::NONE, Vec::new()),
            call(None, RegType::NONE, Vec::new()),
        ],
        "each unnamed NOVALUE entry should call the routine once with no data"
    );
}

#[test]
fn test_nt_reg_query_direct_routine_is_invalid() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("WindowsDrive"))
            .with_flags(QueryFlags::DIRECT)
            .with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::InvalidParameter),
        "DIRECT with a routine should be refused"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn test_nt_reg_query_subkey_routine() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("subkey"))
            .with_flags(QueryFlags::SUBKEY)
            .with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Ok(()),
        "a SUBKEY entry with a routine should succeed"
    );
    assert_eq!(
        calls.into_inner(),
        vec![call(Some("subkey"), RegType::SZ, wide_nul("Yellow"))],
        "the callback should receive the query entry name, not the subkey value name"
    );
}

#[test]
fn test_nt_reg_query_subkey_then_value() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [
            QueryEntry::new(Some("subkey")).with_flags(QueryFlags::SUBKEY),
            QueryEntry::new(Some("Color")).with_routine(&mut routine),
        ];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Ok(()),
        "the SUBKEY entry should set the current key"
    );
    assert_eq!(
        calls.into_inner(),
        vec![call(Some("Color"), RegType::SZ, wide_nul("Yellow"))],
        "the next entry should read its value from the subkey"
    );
}

#[test]
fn test_nt_reg_query_noexpand_routine() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("WindowsDrive"))
            .with_flags(QueryFlags::NOEXPAND)
            .with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "a NOEXPAND routine entry should succeed");
    assert_eq!(
        calls.into_inner(),
        vec![call(
            Some("WindowsDrive"),
            RegType::EXPAND_SZ,
            wide_nul("%SYSTEMDRIVE%")
        )],
        "NOEXPAND should pass the value unexpanded with its type"
    );
}

#[test]
fn test_nt_reg_query_routine_splits_multi_sz() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("CapitalsOfEurope")).with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "a MULTI_SZ routine entry should succeed");
    assert_eq!(
        calls.into_inner(),
        vec![
            call(Some("CapitalsOfEurope"), RegType::SZ, wide_nul("Brussels")),
            call(Some("CapitalsOfEurope"), RegType::SZ, wide_nul("Paris")),
            call(Some("CapitalsOfEurope"), RegType::SZ, wide_nul("%PATH%")),
        ],
        "each piece of the MULTI_SZ should be passed as an SZ"
    );
}

#[test]
fn test_nt_reg_query_noexpand_multi_sz() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("CapitalsOfEurope"))
            .with_flags(QueryFlags::NOEXPAND)
            .with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "a NOEXPAND MULTI_SZ entry should succeed");
    assert_eq!(
        calls.into_inner(),
        vec![call(
            Some("CapitalsOfEurope"),
            RegType::MULTI_SZ,
            text_bytes("Brussels\0Paris\0%PATH%\0\0")
        )],
        "NOEXPAND should pass the whole MULTI_SZ once"
    );
}

#[test]
fn test_nt_reg_query_default_sz_routine() {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("Some default");
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(RegType::SZ, Some(data.as_slice()), 8))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "a default SZ should be routed");
    assert_eq!(
        calls.into_inner(),
        vec![call(Some("Missing"), RegType::SZ, text_bytes("Some"))],
        "an explicit length of 8 should cut the default to four units"
    );
}

#[test]
fn test_nt_reg_query_default_sz_computed() {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("Some default");
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(RegType::SZ, Some(data.as_slice()), 0))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "a computed default SZ should be routed");
    assert_eq!(
        calls.into_inner(),
        vec![call(Some("Missing"), RegType::SZ, wide_nul("Some default"))],
        "a zero length should end the default at its NUL"
    );
}

#[test]
fn test_nt_reg_query_default_expand_computed() {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("C:");
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(
                RegType::EXPAND_SZ,
                Some(data.as_slice()),
                0,
            ))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Ok(()),
        "a computed default EXPAND_SZ should be routed"
    );
    assert_eq!(
        calls.into_inner(),
        vec![call(Some("Missing"), RegType::SZ, wide_nul("C:"))],
        "an EXPAND_SZ default should be expanded and passed as SZ"
    );
}

#[test]
fn test_nt_reg_query_default_multi_computed() {
    let mut registry = FakeRegistry::winetest();
    let data = text_bytes("Brussels\0Paris\0%PATH%\0\0");
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(
                RegType::MULTI_SZ,
                Some(data.as_slice()),
                0,
            ))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Ok(()),
        "a computed default MULTI_SZ should be routed"
    );
    assert_eq!(
        calls.into_inner(),
        vec![
            call(Some("Missing"), RegType::SZ, wide_nul("Brussels")),
            call(Some("Missing"), RegType::SZ, wide_nul("Paris")),
            call(Some("Missing"), RegType::SZ, wide_nul("%PATH%")),
        ],
        "the computed MULTI_SZ should end at its empty piece and split"
    );
}

#[test]
fn test_nt_reg_query_default_multi_explicit_length() {
    let mut registry = FakeRegistry::winetest();
    let data = [text_bytes("A\0B\0C"), vec![0, 0]].concat();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(
                RegType::MULTI_SZ,
                Some(data.as_slice()),
                12,
            ))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Ok(()),
        "a MULTI_SZ default with a length should be routed"
    );
    assert_eq!(
        calls.into_inner(),
        vec![
            call(Some("Missing"), RegType::SZ, wide_nul("A")),
            call(Some("Missing"), RegType::SZ, wide_nul("B")),
        ],
        "the walk should stop before the final NUL pair"
    );
}

#[test]
fn test_nt_reg_query_default_multi_explicit_10() {
    let mut registry = FakeRegistry::winetest();
    let data = text_bytes("A\0B\0C");
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(
                RegType::MULTI_SZ,
                Some(data.as_slice()),
                10,
            ))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Ok(()),
        "a MULTI_SZ default without a final NUL should be routed"
    );
    assert_eq!(
        calls.into_inner(),
        vec![
            call(Some("Missing"), RegType::SZ, wide_nul("A")),
            call(Some("Missing"), RegType::SZ, wide_nul("B")),
        ],
        "the trailing unit without a NUL should not be passed"
    );
}

#[test]
fn test_nt_reg_query_default_dword_computed() {
    let mut registry = FakeRegistry::winetest();
    let data = dword(0x2a);
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(RegType::DWORD, Some(data.as_slice()), 0))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Ok(()),
        "a DWORD default with no length should be routed"
    );
    assert_eq!(
        calls.into_inner(),
        vec![call(Some("Missing"), RegType::DWORD, Vec::new())],
        "a DWORD default with no length has no computed data"
    );
}

#[test]
fn test_nt_reg_query_default_no_data() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(RegType::SZ, None, 0))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::DataOverrun),
        "a default SZ with no data should fail"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn test_nt_reg_query_default_none_routine() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(RegType::NONE, Some(EMPTY), 0))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "a REG_NONE default should be ignored");
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn test_nt_reg_query_required_default_sz() {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("Some default");
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_flags(QueryFlags::REQUIRED)
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(RegType::SZ, Some(data.as_slice()), 0))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Ok(()),
        "a REQUIRED value with a usable default should succeed"
    );
    assert_eq!(
        calls.into_inner(),
        vec![call(Some("Missing"), RegType::SZ, wide_nul("Some default"))],
        "the default should be routed"
    );
}

#[test]
fn test_nt_reg_query_required_default_none() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_flags(QueryFlags::REQUIRED)
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(RegType::NONE, Some(EMPTY), 0))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::ObjectNameNotFound),
        "a REQUIRED value with no usable default should not be found"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn test_nt_reg_query_delete_value() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("WindowsDrive"))
            .with_flags(QueryFlags::DELETE)
            .with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "a DELETE entry should succeed");
    assert_eq!(
        calls.into_inner(),
        vec![call(Some("WindowsDrive"), RegType::SZ, wide_nul("C:"))],
        "the routine should see the value before it is deleted"
    );
    assert!(
        registry.value(WINETEST, "WindowsDrive").is_none(),
        "the value should be deleted after its routine call"
    );
}

#[test]
fn test_nt_reg_query_direct_sz_string() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("WindowsDrive"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(direct_string(64))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a direct EXPAND_SZ into a string should succeed"
    );
    let target = table[0].target().expect("the entry should keep its target");
    assert_string(target, 4, &utf16("C:\0"));
}

#[test]
fn test_nt_reg_query_direct_noexpand_string() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("WindowsDrive"))
        .with_flags(QueryFlags::DIRECT | QueryFlags::NOEXPAND)
        .with_target(direct_string(64))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a NOEXPAND direct string should succeed"
    );
    let target = table[0].target().expect("the entry should keep its target");
    assert_string(target, 26, &utf16("%SYSTEMDRIVE%\0"));
}

#[test]
fn test_nt_reg_query_direct_small_string_unchanged() {
    for flags in [
        QueryFlags::DIRECT,
        QueryFlags::DIRECT | QueryFlags::NOEXPAND,
    ] {
        let mut registry = FakeRegistry::winetest();
        let mut table = [QueryEntry::new(Some("WindowsDrive"))
            .with_flags(flags)
            .with_target(direct_string(4))];
        assert_eq!(
            walk(&mut registry, WINETEST, &mut table),
            Ok(()),
            "a value that does not fit should not stop the walk"
        );
        assert_eq!(
            table[0].target(),
            Some(&direct_string(4)),
            "a 4-byte string should be left unchanged"
        );
    }
}

#[test]
fn test_nt_reg_query_direct_multi_noexpand() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("CapitalsOfEurope"))
        .with_flags(QueryFlags::DIRECT | QueryFlags::NOEXPAND)
        .with_target(direct_string(64))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a NOEXPAND MULTI_SZ into a string should succeed"
    );
    let target = table[0].target().expect("the entry should keep its target");
    assert_string(target, 44, &utf16("Brussels\0Paris\0%PATH%\0\0"));
}

#[test]
fn test_nt_reg_query_direct_multi_small_unchanged() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("CapitalsOfEurope"))
        .with_flags(QueryFlags::DIRECT | QueryFlags::NOEXPAND)
        .with_target(direct_string(4))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a MULTI_SZ that does not fit should not stop the walk"
    );
    assert_eq!(
        table[0].target(),
        Some(&direct_string(4)),
        "a 4-byte string should be left unchanged"
    );
}

#[test]
fn test_nt_reg_query_direct_default_sz() {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("Some default");
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(direct_string(64))
        .with_default(DefaultValue::new(RegType::SZ, Some(data.as_slice()), 8))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a direct default SZ should succeed"
    );
    let target = table[0].target().expect("the entry should keep its target");
    assert_string(target, 6, &utf16("Some"));
}

#[test]
fn test_nt_reg_query_direct_default_sz_computed() {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("%SYSTEMDRIVE%");
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(direct_string(64))
        .with_default(DefaultValue::new(RegType::SZ, Some(data.as_slice()), 0))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a computed direct default SZ should succeed"
    );
    let target = table[0].target().expect("the entry should keep its target");
    assert_string(target, 26, &utf16("%SYSTEMDRIVE%\0"));
}

#[test]
fn test_nt_reg_query_direct_default_small_unchanged() {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("%SYSTEMDRIVE%");
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(direct_string(4))
        .with_default(DefaultValue::new(RegType::SZ, Some(data.as_slice()), 0))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a default that does not fit should not stop the walk"
    );
    assert_eq!(
        table[0].target(),
        Some(&direct_string(4)),
        "a 4-byte string should be left unchanged"
    );
}

#[test]
fn test_nt_reg_query_direct_default_expand_computed() {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("C:");
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(direct_string(64))
        .with_default(DefaultValue::new(
            RegType::EXPAND_SZ,
            Some(data.as_slice()),
            0,
        ))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a computed direct default EXPAND_SZ should succeed"
    );
    let target = table[0].target().expect("the entry should keep its target");
    assert_string(target, 4, &utf16("C:\0"));
}

#[test]
fn test_nt_reg_query_direct_default_multi_noexpand() {
    let mut registry = FakeRegistry::winetest();
    let data = text_bytes("A\0B\0C");
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT | QueryFlags::NOEXPAND)
        .with_target(direct_string(64))
        .with_default(DefaultValue::new(
            RegType::MULTI_SZ,
            Some(data.as_slice()),
            10,
        ))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a NOEXPAND direct default MULTI_SZ should succeed"
    );
    let target = table[0].target().expect("the entry should keep its target");
    assert_string(target, 8, &utf16("A\0B\0C"));
}

#[test]
fn test_nt_reg_query_direct_default_none() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(direct_string(64))
        .with_default(DefaultValue::new(RegType::NONE, Some(EMPTY), 0))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a REG_NONE default should be ignored"
    );
    assert_eq!(
        table[0].target(),
        Some(&direct_string(64)),
        "the string should be unchanged"
    );
}

#[test]
fn test_nt_reg_query_direct_allocates_string() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("WindowsDrive"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(Target::String(RegString::empty()))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a direct string with no buffer should be allocated"
    );
    let target = table[0].target().expect("the entry should keep its target");
    assert_string(target, 4, &utf16("C:\0"));
    let string = string_of(target).expect("the target should be a string");
    assert_eq!(
        string.maximum_length(),
        6,
        "the allocated buffer should hold the NUL"
    );
}

#[test]
fn test_nt_reg_query_direct_int() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("MeaningOfLife32"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(Target::Binary(vec![1, 0, 0, 0]))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a direct DWORD into a 4-byte target should succeed"
    );
    assert_eq!(
        table[0].target(),
        Some(&Target::Binary(vec![0x2a, 0, 0, 0])),
        "the DWORD should be copied into the target"
    );
}

#[test]
fn test_nt_reg_query_direct_default_dword_computed() {
    let mut registry = FakeRegistry::winetest();
    let data = dword(0x2a);
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(Target::Binary(vec![1, 0, 0, 0]))
        .with_default(DefaultValue::new(RegType::DWORD, Some(data.as_slice()), 0))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a DWORD default with no length should succeed"
    );
    assert_eq!(
        table[0].target(),
        Some(&Target::Binary(vec![1, 0, 0, 0])),
        "a DWORD default with no length should write nothing"
    );
}

#[test]
fn test_nt_reg_query_direct_default_dword_explicit() {
    let mut registry = FakeRegistry::winetest();
    let data = dword(0x2a);
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(Target::Binary(vec![1, 0, 0, 0]))
        .with_default(DefaultValue::new(RegType::DWORD, Some(data.as_slice()), 4))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a DWORD default with length 4 should succeed"
    );
    assert_eq!(
        table[0].target(),
        Some(&Target::Binary(vec![0x2a, 0, 0, 0])),
        "the DWORD default should be copied into the target"
    );
}

#[test]
fn test_nt_reg_query_direct_sized_qword() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("MeaningOfLife64"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(sized(-32))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a QWORD into a negative-header target should succeed"
    );
    let target = table[0].target().expect("the entry should keep its target");
    assert_binary_prefix(target, &qword(0x2a));
}

#[test]
fn test_nt_reg_query_direct_sized_small() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("MeaningOfLife64"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(sized(-1))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a QWORD that does not fit should not stop the walk"
    );
    assert_eq!(
        table[0].target(),
        Some(&sized(-1)),
        "the target should be unchanged"
    );
}

#[test]
fn test_nt_reg_query_direct_default_sized_text() {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("Some default");
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(sized(-32))
        .with_default(DefaultValue::new(RegType::DWORD, Some(data.as_slice()), 26))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a 26-byte default into a negative-header target should succeed"
    );
    let target = table[0].target().expect("the entry should keep its target");
    assert_binary_prefix(target, &wide_nul("Some default"));
}

#[test]
fn test_nt_reg_query_direct_typed_qword() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("MeaningOfLife64"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(typed(32))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a QWORD into a typed target should succeed"
    );
    let expected = [dword(8), dword(11), qword(0x2a)].concat();
    let target = table[0].target().expect("the entry should keep its target");
    assert_binary_prefix(target, &expected);
}

#[test]
fn test_nt_reg_query_direct_typed_small() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("MeaningOfLife64"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(typed(1))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a QWORD that does not fit should not stop the walk"
    );
    assert_eq!(
        table[0].target(),
        Some(&typed(1)),
        "the target should be unchanged"
    );
}

#[test]
fn test_nt_reg_query_direct_default_qword_typed() {
    let mut registry = FakeRegistry::winetest();
    let data = qword(0x2a);
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(typed(32))
        .with_default(DefaultValue::new(RegType::QWORD, Some(data.as_slice()), 8))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "an 8-byte QWORD default into a typed target should succeed"
    );
    let expected = [dword(8), dword(11), qword(0x2a)].concat();
    let target = table[0].target().expect("the entry should keep its target");
    assert_binary_prefix(target, &expected);
}

#[test]
fn test_nt_reg_query_direct_default_none_typed() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(typed(32))
        .with_default(DefaultValue::new(RegType::NONE, Some(EMPTY), 0))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a REG_NONE default should be ignored"
    );
    assert_eq!(
        table[0].target(),
        Some(&typed(32)),
        "the typed target should be unchanged"
    );
}

#[test]
fn ours_reg_empty_table_is_ok() {
    let mut registry = FakeRegistry::winetest();
    assert_eq!(
        walk(&mut registry, WINETEST, &mut []),
        Ok(()),
        "an empty table should succeed without reading"
    );
}

#[test]
fn ours_reg_unnamed_entry_without_routine_ends_table() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [
            QueryEntry::new(None),
            QueryEntry::new(Some("WindowsDrive")).with_routine(&mut routine),
        ];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "a table that ends early should succeed");
    assert_eq!(
        calls.borrow().len(),
        0,
        "entries after an unnamed entry without a routine should not run"
    );
}

#[test]
fn ours_reg_missing_root_fails() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("WindowsDrive"))];
    assert_eq!(
        query_registry_values(&mut registry, "\\Missing", &mut table, &environment()),
        Err(RegError::ObjectNameNotFound),
        "a missing root key should fail"
    );
}

#[test]
fn ours_reg_missing_subkey_fails() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("nothere")).with_flags(QueryFlags::SUBKEY)];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Err(RegError::ObjectNameNotFound),
        "a missing subkey should fail"
    );
}

#[test]
fn ours_reg_subkey_without_name_enumerates_root() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(None)
            .with_flags(QueryFlags::SUBKEY)
            .with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "an unnamed SUBKEY entry should succeed");
    assert_eq!(
        calls.borrow().len(),
        6,
        "an unnamed SUBKEY entry should keep the root as the current key"
    );
}

#[test]
fn ours_reg_current_key_persists_until_topkey() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [
            QueryEntry::new(Some("subkey")).with_flags(QueryFlags::SUBKEY),
            QueryEntry::new(Some("WindowsDrive")).with_routine(&mut routine),
        ];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "the walk should succeed");
    assert_eq!(
        calls.borrow().len(),
        0,
        "the root value should not be found under the subkey"
    );
}

#[test]
fn ours_reg_topkey_resets_current_key() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [
            QueryEntry::new(Some("subkey")).with_flags(QueryFlags::SUBKEY),
            QueryEntry::new(Some("WindowsDrive"))
                .with_flags(QueryFlags::TOPKEY)
                .with_routine(&mut routine),
        ];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "the TOPKEY entry should succeed");
    assert_eq!(
        calls.into_inner(),
        vec![call(Some("WindowsDrive"), RegType::SZ, wide_nul("C:"))],
        "TOPKEY should return the current key to the root"
    );
}

#[test]
fn ours_reg_missing_value_is_ok() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing")).with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Ok(()),
        "a missing value with no default should succeed"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn ours_reg_missing_value_required_fails() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_flags(QueryFlags::REQUIRED)
            .with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::ObjectNameNotFound),
        "a REQUIRED value that is missing should fail"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn ours_reg_direct_enumeration_is_invalid() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(None)
            .with_flags(QueryFlags::DIRECT)
            .with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::InvalidParameter),
        "DIRECT cannot enumerate values"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn ours_reg_direct_without_target_is_invalid() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("WindowsDrive")).with_flags(QueryFlags::DIRECT)];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Err(RegError::InvalidParameter),
        "a DIRECT entry with no target should be refused"
    );
}

#[test]
fn ours_reg_direct_multi_expand_is_invalid() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("CapitalsOfEurope"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(direct_string(64))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Err(RegError::InvalidParameter),
        "a MULTI_SZ into a string needs NOEXPAND"
    );
}

#[test]
fn ours_reg_direct_default_with_routine_is_invalid() {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("Some default");
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_flags(QueryFlags::DIRECT)
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(RegType::SZ, Some(data.as_slice()), 0))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::InvalidParameter),
        "DIRECT with a routine should be refused for a default too"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn ours_reg_direct_binary_rejects_text_types() {
    let data = [wide_nul("x"), vec![0, 0]].concat();
    for value_type in [
        RegType::SZ,
        RegType::EXPAND_SZ,
        RegType::LINK,
        RegType::MULTI_SZ,
    ] {
        let mut registry = FakeRegistry::winetest();
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_flags(QueryFlags::DIRECT)
            .with_target(Target::Binary(vec![0; 8]))
            .with_default(DefaultValue::new(value_type, Some(data.as_slice()), 0))];
        assert_eq!(
            walk(&mut registry, WINETEST, &mut table),
            Err(RegError::InvalidParameter),
            "a text type should not be written into a binary target"
        );
    }
}

#[test]
fn ours_reg_direct_string_rejects_binary_type() {
    let mut registry = FakeRegistry::winetest();
    let data = dword(1);
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(direct_string(64))
        .with_default(DefaultValue::new(RegType::DWORD, Some(data.as_slice()), 0))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Err(RegError::InvalidParameter),
        "a DWORD should not be written into a string target"
    );
}

#[test]
fn ours_reg_binary_too_small_keeps_target() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("MeaningOfLife32"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(Target::Binary(vec![0; 2]))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a 2-byte target should not stop the walk"
    );
    assert_eq!(
        table[0].target(),
        Some(&Target::Binary(vec![0; 2])),
        "a 2-byte target should be unchanged"
    );
}

#[test]
fn ours_reg_binary_header_too_small_keeps_target() {
    let mut registry = FakeRegistry::winetest();
    let mut table = [QueryEntry::new(Some("MeaningOfLife64"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(Target::Binary(vec![0; 3]))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a 3-byte target has no header and should not stop the walk"
    );
    assert_eq!(
        table[0].target(),
        Some(&Target::Binary(vec![0; 3])),
        "a 3-byte target should be unchanged"
    );
}

#[test]
fn ours_reg_typed_qword_26_is_written() {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("Some default");
    let mut table = [QueryEntry::new(Some("Missing"))
        .with_flags(QueryFlags::DIRECT)
        .with_target(typed(32))
        .with_default(DefaultValue::new(RegType::QWORD, Some(data.as_slice()), 26))];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a 26-byte QWORD default into a typed target should succeed"
    );
    let expected = [dword(26), dword(11), wide_nul("Some default")].concat();
    let target = table[0].target().expect("the entry should keep its target");
    assert_binary_prefix(target, &expected);
}

#[test]
fn ours_reg_query_entry_debug_shows_public_fields() {
    let entry = QueryEntry::new(Some("Color"));
    let debug = format!("{entry:?}");
    for field in ["QueryEntry", "name", "Color", "flags", "target", "default"] {
        assert!(debug.contains(field), "debug output should include {field}");
    }
}

#[test]
fn ours_reg_errors_have_descriptive_messages() {
    let cases = [
        (
            RegError::InvalidParameter,
            "query entry flags, target or routine conflict",
        ),
        (
            RegError::ObjectNameNotFound,
            "registry key or required value not found",
        ),
        (
            RegError::DataOverrun,
            "default data is missing or not terminated",
        ),
        (RegError::BufferTooSmall, "destination buffer too small"),
        (
            RegError::Environment(EnvError::VariableNotFound),
            "environment expansion failed: variable not found",
        ),
        (
            RegError::Routine(STATUS_UNSUCCESSFUL),
            "query routine returned 0xc0000001",
        ),
    ];
    for (error, expected) in cases {
        assert_eq!(
            error.to_string(),
            expected,
            "the error should explain its cause"
        );
    }
}

#[test]
fn ours_reg_empty_root_joins_subkey_without_root_prefix() {
    let mut registry = FakeRegistry::winetest();
    registry.keys.insert(String::new(), Vec::new());
    registry.keys.insert("child".to_owned(), Vec::new());
    let mut table = [QueryEntry::new(Some("child")).with_flags(QueryFlags::SUBKEY)];
    assert_eq!(
        walk(&mut registry, "", &mut table),
        Ok(()),
        "a subkey of an empty root should be queried without a separator"
    );
}

#[test]
fn ours_reg_novalue_successful_routine_receives_empty_value() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(None)
            .with_flags(QueryFlags::NOVALUE)
            .with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Ok(()),
        "a successful NOVALUE routine should complete"
    );
    assert_eq!(
        calls.borrow().as_slice(),
        &[call(None, RegType::NONE, Vec::new())],
        "the routine should receive a valueless notification"
    );
}

#[test]
fn ours_reg_novalue_subkey_without_routine_is_ok() {
    let mut registry = FakeRegistry::winetest();
    let mut table =
        [QueryEntry::new(Some("subkey")).with_flags(QueryFlags::SUBKEY | QueryFlags::NOVALUE)];
    assert_eq!(
        walk(&mut registry, WINETEST, &mut table),
        Ok(()),
        "a NOVALUE subkey without a routine should be entered and skipped"
    );
}

#[test]
fn ours_reg_novalue_subkey_callback_receives_name_without_value() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("subkey"))
            .with_flags(QueryFlags::SUBKEY | QueryFlags::NOVALUE)
            .with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "a named NOVALUE subkey should succeed");
    assert_eq!(
        calls.into_inner(),
        vec![call(Some("subkey"), RegType::NONE, Vec::new())],
        "Wine should pass the subkey name without enumerating or reading values"
    );
}

#[test]
fn ours_reg_buffer_too_small_direct_target_continues_to_next_entry() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [
            QueryEntry::new(Some("MeaningOfLife32"))
                .with_flags(QueryFlags::DIRECT)
                .with_target(Target::Binary(vec![0; 2])),
            QueryEntry::new(Some("WindowsDrive")).with_routine(&mut routine),
        ];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Ok(()),
        "a too-small direct target should not stop subsequent registry queries"
    );
    assert_eq!(
        calls.borrow().as_slice(),
        &[call(Some("WindowsDrive"), RegType::SZ, wide_nul("C:"))],
        "the following entry should still be reported"
    );
}

#[test]
fn ours_reg_buffer_too_small_multisz_continues_each_piece() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_BUFFER_TOO_SMALL);
        let mut table = [QueryEntry::new(Some("CapitalsOfEurope")).with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Ok(()),
        "a too-small routine result should be tolerated for split MULTI_SZ values"
    );
    assert_eq!(
        calls.borrow().len(),
        3,
        "all three MULTI_SZ pieces should be offered to the routine"
    );
}

#[test]
fn ours_reg_routine_error_stops_walk() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_UNSUCCESSFUL);
        let mut table = [QueryEntry::new(None).with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::Routine(STATUS_UNSUCCESSFUL)),
        "a routine error should be returned"
    );
    assert_eq!(
        calls.borrow().len(),
        1,
        "the walk should stop after the failing call"
    );
}

#[test]
fn ours_reg_buffer_too_small_continues() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_BUFFER_TOO_SMALL);
        let mut table = [QueryEntry::new(None).with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Ok(()),
        "STATUS_BUFFER_TOO_SMALL from a routine should not stop the walk"
    );
    assert_eq!(
        calls.borrow().len(),
        6,
        "the walk should continue to the last value"
    );
}

#[test]
fn ours_reg_routine_error_in_split_stops() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_UNSUCCESSFUL);
        let mut table = [QueryEntry::new(Some("CapitalsOfEurope")).with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::Routine(STATUS_UNSUCCESSFUL)),
        "a routine error on a MULTI_SZ piece should be returned"
    );
    assert_eq!(
        calls.borrow().len(),
        1,
        "the split should stop after the failing piece"
    );
}

#[test]
fn ours_reg_novalue_routine_error_propagates() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_UNSUCCESSFUL);
        let mut table = [QueryEntry::new(None)
            .with_flags(QueryFlags::NOVALUE)
            .with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::Routine(STATUS_UNSUCCESSFUL)),
        "a routine error on a NOVALUE call should be returned"
    );
    assert_eq!(calls.borrow().len(), 1, "the routine should be called once");
}

#[test]
fn ours_reg_split_without_terminator_fails() {
    let mut registry = FakeRegistry::winetest();
    let data = text_bytes("ABC");
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(
                RegType::MULTI_SZ,
                Some(data.as_slice()),
                6,
            ))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::DataOverrun),
        "a MULTI_SZ piece with no NUL should fail"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn ours_reg_sz_computed_without_nul_fails() {
    let mut registry = FakeRegistry::winetest();
    let data = text_bytes("ABC");
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(RegType::SZ, Some(data.as_slice()), 0))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::DataOverrun),
        "an SZ with no NUL has no computed length"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn ours_reg_multi_last_piece_unterminated_fails() {
    let mut registry = FakeRegistry::winetest();
    let data = text_bytes("A\0B");
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(
                RegType::MULTI_SZ,
                Some(data.as_slice()),
                0,
            ))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::DataOverrun),
        "a MULTI_SZ whose last piece has no NUL has no computed length"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn ours_reg_multi_without_empty_piece_fails() {
    let mut registry = FakeRegistry::winetest();
    let data = text_bytes("A\0B\0");
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(
                RegType::MULTI_SZ,
                Some(data.as_slice()),
                0,
            ))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::DataOverrun),
        "a MULTI_SZ with no empty piece has no computed length"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn ours_reg_default_length_beyond_data_fails() {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("Some default");
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(RegType::SZ, Some(data.as_slice()), 40))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::DataOverrun),
        "a default whose length exceeds its data should fail"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn ours_reg_default_without_data_fails() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(RegType::DWORD, None, 4))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::DataOverrun),
        "a default with a NULL pointer should fail"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn ours_reg_odd_length_data_truncated() {
    let mut registry = FakeRegistry::winetest();
    let data = vec![0x41, 0, 0, 0, 0x7f];
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(RegType::SZ, Some(data.as_slice()), 0))];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "odd-length data should be routed");
    assert_eq!(
        calls.into_inner(),
        vec![call(Some("Missing"), RegType::SZ, wide_nul("A"))],
        "the trailing odd byte should be dropped"
    );
}

#[test]
fn ours_reg_env_overflow_direct_fails() {
    assert!(
        matches!(env_overflow(), RegError::Environment(_)),
        "an overflowing expansion should fail in the environment"
    );
}

#[test]
fn ours_reg_env_overflow_routine_fails() {
    let mut registry = FakeRegistry::winetest();
    let data = wide_nul("%BIG%%BIG%");
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(Some("Missing"))
            .with_routine(&mut routine)
            .with_default(DefaultValue::new(
                RegType::EXPAND_SZ,
                Some(data.as_slice()),
                0,
            ))];
        query_registry_values(&mut registry, WINETEST, &mut table, &big_environment())
    };
    assert!(
        matches!(result, Err(RegError::Environment(_))),
        "an overflowing expansion for a routine should fail in the environment"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn ours_reg_error_status_matches_ntstatus() {
    assert_eq!(
        RegError::InvalidParameter.status(),
        STATUS_INVALID_PARAMETER,
        "InvalidParameter should map to its NTSTATUS"
    );
    assert_eq!(
        RegError::ObjectNameNotFound.status(),
        STATUS_OBJECT_NAME_NOT_FOUND,
        "ObjectNameNotFound should map to its NTSTATUS"
    );
    assert_eq!(
        RegError::DataOverrun.status(),
        STATUS_DATA_OVERRUN,
        "DataOverrun should map to STATUS_DATA_OVERRUN"
    );
    assert_eq!(
        RegError::BufferTooSmall.status(),
        STATUS_BUFFER_TOO_SMALL,
        "BufferTooSmall should map to its NTSTATUS"
    );
    assert_eq!(
        RegError::Routine(STATUS_UNSUCCESSFUL).status(),
        STATUS_UNSUCCESSFUL,
        "a routine status should be passed through"
    );
    let environment_error = env_overflow();
    let RegError::Environment(inner) = environment_error else {
        panic!("the overflow should be an environment error");
    };
    assert_eq!(
        environment_error.status(),
        inner.status(),
        "an environment error should keep the environment's NTSTATUS"
    );
}

#[test]
fn ours_reg_error_source_is_environment_only() {
    let variants = [
        RegError::InvalidParameter,
        RegError::ObjectNameNotFound,
        RegError::DataOverrun,
        RegError::BufferTooSmall,
        RegError::Routine(STATUS_UNSUCCESSFUL),
    ];
    for variant in variants {
        assert!(
            variant.source().is_none(),
            "{variant:?} should have no source"
        );
    }
    let environment_error = env_overflow();
    assert!(
        environment_error.source().is_some(),
        "an environment error should keep its cause"
    );
    assert!(
        !environment_error.to_string().is_empty(),
        "an environment error should have a message"
    );
}

#[test]
fn ours_reg_required_empty_enumeration_fails() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(None)
            .with_flags(QueryFlags::REQUIRED)
            .with_routine(&mut routine)];
        walk(&mut registry, "\\WineTest\\empty", &mut table)
    };
    assert_eq!(
        result,
        Err(RegError::ObjectNameNotFound),
        "a REQUIRED enumeration of an empty key should fail"
    );
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn ours_reg_empty_enumeration_is_ok() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(None).with_routine(&mut routine)];
        walk(&mut registry, "\\WineTest\\empty", &mut table)
    };
    assert_eq!(result, Ok(()), "an empty key should enumerate to nothing");
    assert_eq!(calls.borrow().len(), 0, "the routine should not be called");
}

#[test]
fn ours_reg_path_trailing_backslash_trimmed() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(None).with_routine(&mut routine)];
        walk(&mut registry, "\\WineTest\\", &mut table)
    };
    assert_eq!(result, Ok(()), "a trailing backslash should be ignored");
    assert_eq!(
        calls.borrow().first().map(|first| first.data.clone()),
        Some(wide_nul("C:")),
        "the path should read the same root value"
    );
    assert_eq!(
        calls.borrow().len(),
        6,
        "the root should be fully enumerated"
    );
}

#[test]
fn ours_reg_delete_during_enumeration() {
    let mut registry = FakeRegistry::winetest();
    let calls = RefCell::new(Vec::new());
    let result = {
        let mut routine = recorder(&calls, STATUS_SUCCESS);
        let mut table = [QueryEntry::new(None)
            .with_flags(QueryFlags::DELETE)
            .with_routine(&mut routine)];
        walk(&mut registry, WINETEST, &mut table)
    };
    assert_eq!(result, Ok(()), "deleting during enumeration should succeed");
    assert_eq!(
        calls.borrow().len(),
        6,
        "every value should be routed before it is deleted"
    );
    assert!(
        registry.values(WINETEST).is_empty(),
        "every enumerated value should be deleted"
    );
}

#[test]
fn ours_reg_string_with_buffer_checks_length() {
    assert_eq!(
        RegString::with_buffer(vec![0; 2], 5),
        Err(RegError::InvalidParameter),
        "a length larger than its buffer should be refused"
    );
    let string = RegString::with_buffer(vec![0; 2], 4).expect("a length that fits should succeed");
    assert_eq!(string.length(), 4, "the length should be kept");
    assert_eq!(
        string.maximum_length(),
        4,
        "the maximum should be the buffer size"
    );
    assert_eq!(
        string.buffer(),
        Some(&[0u16, 0][..]),
        "the buffer should be kept"
    );
    let empty = RegString::empty();
    assert_eq!(empty.length(), 0, "an empty string should have length 0");
    assert_eq!(
        empty.maximum_length(),
        0,
        "an empty string should have no buffer"
    );
    assert!(
        empty.buffer().is_none(),
        "an empty string should have no buffer"
    );
}

#[test]
fn ours_reg_query_flags_bits() {
    assert_eq!(
        QueryFlags::empty().bits(),
        0,
        "the empty set should have no bits"
    );
    assert_eq!(
        QueryFlags::TYPECHECK.bits(),
        0x100,
        "TYPECHECK should be 0x100"
    );
    assert_eq!(QueryFlags::DELETE.bits(), 0x40, "DELETE should be 0x40");
    let combined = QueryFlags::DIRECT | QueryFlags::NOEXPAND;
    assert_eq!(combined.bits(), 0x30, "BitOr should combine the bits");
    assert!(
        combined.contains(QueryFlags::NOEXPAND),
        "NOEXPAND should be set"
    );
    assert!(
        !combined.contains(QueryFlags::REQUIRED),
        "REQUIRED should not be set"
    );
    assert_eq!(
        QueryFlags::from_bits(0x30).bits(),
        combined.bits(),
        "from_bits should round-trip"
    );
}

#[test]
fn ours_reg_reg_type_raw_round_trip() {
    assert_eq!(
        RegType::from_raw(7),
        RegType::MULTI_SZ,
        "7 should be REG_MULTI_SZ"
    );
    assert_eq!(RegType::QWORD.raw(), 11, "REG_QWORD should be 11");
    assert_eq!(
        RegType::from_raw(99).raw(),
        99,
        "an unknown type should keep its raw value"
    );
}
