//! Source-derived cases for add_column_values and search_GetColumn.
use crate::column::{decode_column, get_column, AdsValue, ColumnError, RawValues, SystemTime};
use crate::fixtures::wide;
use crate::schema::{AdsType, AttributeType};

fn bytes(ty: AdsType, inputs: &[&[u8]]) -> Vec<AdsValue> {
    let values: Vec<_> = inputs.iter().map(|v| v.to_vec()).collect();
    decode_column(&wide("x"), ty, Some(RawValues::Bytes(&values)))
        .unwrap()
        .values
}
fn text(ty: AdsType, inputs: &[&str]) -> Result<Vec<AdsValue>, ColumnError> {
    let values: Vec<_> = inputs.iter().map(|v| wide(v)).collect();
    decode_column(&wide("x"), ty, Some(RawValues::Wide(&values))).map(|c| c.values)
}

#[test]
fn strings_booleans_and_binary_keep_wine_semantics() {
    for ty in [AdsType::DnString, AdsType::CaseIgnoreString] {
        assert_eq!(
            text(ty, &["a\0tail", ""]).unwrap(),
            vec![AdsValue::String(wide("a")), AdsValue::String(vec![])]
        );
    }
    assert_eq!(
        text(
            AdsType::Boolean,
            &["TrUe", "FALSE", " true", "1", "TRUE\0x"]
        )
        .unwrap(),
        vec![
            AdsValue::Boolean(true),
            AdsValue::Boolean(false),
            AdsValue::Boolean(false),
            AdsValue::Boolean(false),
            AdsValue::Boolean(true)
        ]
    );
    for ty in [AdsType::OctetString, AdsType::NtSecurityDescriptor] {
        assert_eq!(
            bytes(ty, &[b"\0\xffx", b""]),
            vec![AdsValue::Bytes(vec![0, 255, 120]), AdsValue::Bytes(vec![])]
        );
    }
    assert_eq!(
        decode_column(&wide("x"), AdsType::Integer, None),
        Err(ColumnError::NotSet)
    );
    assert_eq!(
        text(AdsType::Integer, &["1"]),
        Err(ColumnError::WrongRepresentation)
    );
    assert!(text(AdsType::Boolean, &[]).unwrap().is_empty());
}

#[test]
fn integers_use_decimal_prefix_and_ucrt_saturation() {
    assert_eq!(
        bytes(
            AdsType::Integer,
            &[
                b" \t-42suffix",
                b"+",
                b"0x10",
                b"12\x0034",
                b"2147483648",
                b"-2147483649"
            ]
        ),
        vec![
            AdsValue::Integer(-42),
            AdsValue::Integer(0),
            AdsValue::Integer(0),
            AdsValue::Integer(12),
            AdsValue::Integer(i32::MAX),
            AdsValue::Integer(i32::MIN)
        ]
    );
    assert_eq!(
        bytes(
            AdsType::LargeInteger,
            &[b"9223372036854775808", b"-9223372036854775809", b"+123x"]
        ),
        vec![
            AdsValue::LargeInteger(i64::MAX),
            AdsValue::LargeInteger(i64::MIN),
            AdsValue::LargeInteger(123)
        ]
    );
}

#[test]
fn utc_time_is_six_width_limited_unsigned_fields_not_timezone_conversion() {
    let normal = SystemTime {
        year: 2024,
        month: 12,
        day: 31,
        hour: 23,
        minute: 59,
        second: 58,
        ..SystemTime::default()
    };
    assert_eq!(
        bytes(
            AdsType::UtcTime,
            &[b"20241231235958.0Z", b"20241231235958+0530"]
        ),
        vec![AdsValue::UtcTime(normal); 2]
    );
    assert_eq!(
        bytes(AdsType::UtcTime, &[b"2024123123595", b"2024xx31235958Z"]),
        vec![AdsValue::UtcTime(SystemTime::default()); 2]
    );
    assert_eq!(
        bytes(AdsType::UtcTime, &[b"2024 1 2 3 4 5Z"]),
        vec![AdsValue::UtcTime(SystemTime {
            year: 2024,
            month: 1,
            day: 2,
            hour: 3,
            minute: 4,
            second: 5,
            ..SystemTime::default()
        })]
    );
    assert_eq!(
        bytes(AdsType::UtcTime, &[b"-123-1+2999999Z"]),
        vec![AdsValue::UtcTime(SystemTime {
            year: 65413,
            month: 65535,
            day: 2,
            hour: 99,
            minute: 99,
            second: 99,
            ..SystemTime::default()
        })]
    );
}

#[test]
fn dn_binary_decodes_and_preserves_defined_malformed_input_quirks() {
    for input in ["B:4:00aF:CN=x", "x!4!00aF!CN=x", "B:5:00aF:CN=x"] {
        assert_eq!(
            text(AdsType::DnWithBinary, &[input]).unwrap(),
            vec![AdsValue::DnWithBinary {
                binary: vec![0, 175],
                dn: wide("CN=x")
            }]
        );
    }
    // Invalid hex leaves the original byte of the UTF-16LE backing buffer unchanged.
    assert_eq!(
        text(AdsType::DnWithBinary, &["B:4:zzqq:DN"]).unwrap(),
        vec![AdsValue::DnWithBinary {
            binary: vec![b'z', 0],
            dn: wide("DN")
        }]
    );
    assert_eq!(
        text(AdsType::DnWithBinary, &["B::xDN"]).unwrap(),
        vec![AdsValue::DnWithBinary {
            binary: vec![],
            dn: wide("DN")
        }]
    );
    for input in ["", "B", "B:4:0", "B:-4:abcd:DN", "B:2147483647:x"] {
        assert_eq!(
            text(AdsType::DnWithBinary, &[input]),
            Err(ColumnError::MalformedDnWithBinary),
            "{input}"
        );
    }
}

#[test]
fn column_dispatch_uses_schema_and_synthesizes_adspath_without_port() {
    let singles = vec![AttributeType {
        names: vec![wide("flag")],
        syntax: Some(wide("1.3.6.1.4.1.1466.115.121.1.7")),
    }];
    let input = vec![wide("TRUE")];
    let column = get_column(
        &wide("FLAG"),
        &singles,
        &[],
        Some(RawValues::Wide(&input)),
        None,
        None,
    )
    .unwrap();
    assert_eq!(column.name, wide("FLAG"));
    assert_eq!(column.ads_type, AdsType::Boolean);
    assert_eq!(column.values, vec![AdsValue::Boolean(true)]);
    for (host, dn, expected) in [
        (
            Some("ldap.forumsys.com"),
            Some(""),
            "LDAP://ldap.forumsys.com/",
        ),
        (Some("h\0tail"), Some("CN=x\0tail"), "LDAP://h/CN=x"),
        (None, Some("CN=x"), "LDAP://CN=x"),
        (None, None, "LDAP://"),
    ] {
        let host = host.map(wide);
        let dn = dn.map(wide);
        let col = get_column(
            &wide("adSPATH"),
            &[],
            &[],
            None,
            host.as_deref(),
            dn.as_deref(),
        )
        .unwrap();
        assert_eq!(col.ads_type, AdsType::CaseIgnoreString);
        assert_eq!(col.values, vec![AdsValue::String(wide(expected))]);
    }
}
