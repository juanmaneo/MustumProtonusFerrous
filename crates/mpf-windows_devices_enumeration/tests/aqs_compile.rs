use mpf_windows_devices_enumeration::aqs::{
    is_whitespace_query, parse_guid, parse_query, property_description, Value,
};
use mpf_windows_devices_enumeration::E_INVALIDARG;

const OVERFLOW: u32 = 0x8007_0216;

#[test]
fn aqs_numeric_literals_convert_by_property_width() {
    let decimal = parse_query("System.Devices.Aep.Bluetooth.Le.AddressType:=5").unwrap();
    assert_eq!(decimal[0].value, Value::U8(5));
    let hex = parse_query("System.Devices.Aep.Bluetooth.Le.AddressType:=\"0x10\"").unwrap();
    assert_eq!(hex[0].value, Value::U8(16));
    let octal = parse_query("System.Devices.Aep.Bluetooth.Le.AddressType:=\"010\"").unwrap();
    assert_eq!(octal[0].value, Value::U8(8));
}

#[test]
fn aqs_numeric_literal_out_of_range_for_property_width_is_rejected() {
    assert_eq!(
        parse_query("System.Devices.Aep.Bluetooth.Le.AddressType:=300").map(|_| ()),
        Err(OVERFLOW)
    );
    assert_eq!(
        parse_query("System.Devices.Aep.Bluetooth.Le.AddressType:=\"-1\"").map(|_| ()),
        Err(OVERFLOW)
    );
}

#[test]
fn aqs_boolean_literal_maps_to_boolean_value() {
    let filters =
        parse_query("System.Devices.Connected:=System.StructuredQueryType.Boolean#False").unwrap();
    assert_eq!(filters[0].value, Value::Boolean(false));
}

#[test]
fn aqs_braced_guid_literal_is_parsed_into_guid_value() {
    let filters =
        parse_query("System.Devices.Aep.ProtocolId:=\"{12345678-1234-1234-1234-123456789abc}\"")
            .unwrap();
    assert_eq!(
        filters[0].value,
        Value::Guid(0x1234_5678_1234_1234_1234_1234_5678_9abc)
    );
}

#[test]
fn aqs_malformed_guid_literal_is_rejected() {
    assert_eq!(
        parse_query("System.Devices.Aep.ProtocolId:=\"12345678-1234-1234-1234-123456789abc\"")
            .map(|_| ()),
        Err(E_INVALIDARG)
    );
}

#[test]
fn aqs_unsupported_property_type_rejects_a_value() {
    assert_eq!(
        parse_query("System.Devices.Category:=1").map(|_| ()),
        Err(E_INVALIDARG)
    );
}

#[test]
fn aqs_explicit_or_and_not_produce_logical_markers() {
    let or = parse_query("System.ItemNameDisplay:=\"a\" OR System.ItemNameDisplay:=\"b\"").unwrap();
    assert_eq!(or.first().map(|f| f.key), Some(None));
    assert_eq!(or.last().map(|f| f.key), Some(None));
    assert_eq!(or.iter().filter(|f| f.key.is_some()).count(), 2);

    let not = parse_query("NOT System.ItemNameDisplay:=\"a\"").unwrap();
    assert_eq!(not.first().map(|f| f.key), Some(None));
    assert_eq!(not.iter().filter(|f| f.key.is_some()).count(), 1);
}

#[test]
fn aqs_implicit_conjunction_keeps_each_comparison_in_order() {
    let filters = parse_query(
        "System.ItemNameDisplay:=\"a\" System.Devices.Connected:=System.StructuredQueryType.Boolean#True",
    )
    .unwrap();
    let keys: Vec<_> = filters.iter().filter_map(|f| f.key).collect();
    assert_eq!(keys.len(), 2);
    assert_eq!(
        keys[0],
        property_description("System.ItemNameDisplay").unwrap().key
    );
    assert_eq!(filters[0].value, Value::String("a".to_owned()));
}

#[test]
fn aqs_whitespace_query_is_detected_but_empty_is_not() {
    assert!(is_whitespace_query(" \t\n"));
    assert!(!is_whitespace_query(""));
    assert!(!is_whitespace_query("System.ItemNameDisplay:=\"a\""));
}

#[test]
fn aqs_compiled_query_stops_at_nul_terminator() {
    let filters = parse_query("System.ItemNameDisplay:=\"a\"\0garbage").unwrap();
    assert_eq!(filters.len(), 1);
    assert_eq!(parse_query("\0"), Ok(Vec::new()));
}

#[test]
fn parse_guid_accepts_only_strict_braced_form() {
    assert_eq!(parse_guid("{00000000-0000-0000-0000-000000000001}"), Ok(1));
    assert_eq!(
        parse_guid("{00000000-0000-0000-0000-00000000000g}"),
        Err(E_INVALIDARG)
    );
    assert_eq!(
        parse_guid("{0000000x-0000-0000-0000-000000000001}"),
        Err(E_INVALIDARG)
    );
    assert_eq!(parse_guid("short"), Err(E_INVALIDARG));
}

#[test]
fn value_reports_devprop_type_and_utf16_buffer_size() {
    assert_eq!(Value::Empty.property_type(), 0);
    assert_eq!(Value::Empty.buffer_size(), 0);
    assert_eq!(Value::Boolean(true).property_type(), 0x11);
    assert_eq!(Value::Boolean(true).buffer_size(), 1);
    assert_eq!(Value::Guid(0).property_type(), 0x0d);
    assert_eq!(Value::Guid(0).buffer_size(), 16);
    assert_eq!(Value::U8(1).property_type(), 3);
    assert_eq!(Value::U16(1).property_type(), 5);
    assert_eq!(Value::U16(1).buffer_size(), 2);
    assert_eq!(Value::U32(1).property_type(), 7);
    assert_eq!(Value::U32(1).buffer_size(), 4);
    assert_eq!(Value::String("ab".to_owned()).property_type(), 0x12);
    assert_eq!(Value::String("ab".to_owned()).buffer_size(), 6);
}
