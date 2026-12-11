//! Wine 11.22's `NtQueryValueKey` value-name boundary.

use mpf_ntdll::ntstatus::STATUS_SUCCESS;
use mpf_ntdll::reg::{
    query_value_key_basic_information, query_value_key_full_information,
    KeyValueBasicInformationError, KeyValueFullInformationError, RegType, RegValue,
    KEY_VALUE_BASIC_INFORMATION_HEADER_SIZE, KEY_VALUE_FULL_INFORMATION_HEADER_SIZE,
};

const MAX_VALUE_NAME_UNITS: usize = 16_383;

fn empty_value() -> RegValue {
    RegValue {
        value_type: RegType::BINARY,
        data: Vec::new(),
    }
}

#[test]
fn wine_11_22_maximum_value_name_is_encodable() {
    let name = vec![0x78_u16; MAX_VALUE_NAME_UNITS];
    let value = empty_value();
    let mut basic_buffer = vec![0_u8; KEY_VALUE_BASIC_INFORMATION_HEADER_SIZE + name.len() * 2];
    let mut full_buffer = vec![0_u8; KEY_VALUE_FULL_INFORMATION_HEADER_SIZE + name.len() * 2];

    let basic = query_value_key_basic_information(&name, &value, &mut basic_buffer);
    assert_eq!(
        basic.map(|result| (result.status, result.return_length)),
        Ok((STATUS_SUCCESS, 32_778)),
        "the maximum value name should fit a complete basic-information record"
    );

    let full = query_value_key_full_information(&name, &value, &mut full_buffer);
    assert_eq!(
        full.map(|result| (result.status, result.return_length)),
        Ok((STATUS_SUCCESS, 32_786)),
        "the maximum value name should fit a complete full-information record"
    );
}

#[test]
fn wine_11_22_rejects_value_names_over_the_registry_limit_without_writing() {
    let name = vec![0x78_u16; MAX_VALUE_NAME_UNITS + 1];
    let value = empty_value();
    let mut basic_buffer = vec![0xa5_u8; KEY_VALUE_BASIC_INFORMATION_HEADER_SIZE];
    let mut full_buffer = vec![0xa5_u8; KEY_VALUE_FULL_INFORMATION_HEADER_SIZE];
    let original_basic_buffer = basic_buffer.clone();
    let original_full_buffer = full_buffer.clone();

    assert_eq!(
        query_value_key_basic_information(&name, &value, &mut basic_buffer),
        Err(KeyValueBasicInformationError::RegistryNameTooLong),
        "a name over Wine's value-name limit should be rejected"
    );
    assert_eq!(basic_buffer, original_basic_buffer);

    assert_eq!(
        query_value_key_full_information(&name, &value, &mut full_buffer),
        Err(KeyValueFullInformationError::RegistryNameTooLong),
        "a name over Wine's value-name limit should be rejected"
    );
    assert_eq!(full_buffer, original_full_buffer);
}
