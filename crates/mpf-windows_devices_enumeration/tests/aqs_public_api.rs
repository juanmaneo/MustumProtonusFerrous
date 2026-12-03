use mpf_windows_devices_enumeration::aqs::{
    is_whitespace_query, parse_guid, parse_query, property_description, PropertyType, Value,
};
use mpf_windows_devices_enumeration::{E_INVALIDARG, TYPE_E_ELEMENTNOTFOUND};

#[test]
fn public_query_parser_accepts_each_comparison_operator_form() {
    let comparisons = [
        ("System.ItemNameDisplay:=\"alpha\"", 2),
        ("System.ItemNameDisplay:\"alpha\"", 2),
        ("System.ItemNameDisplay:<\"alpha\"", 4),
        ("System.ItemNameDisplay:<=\"alpha\"", 6),
        ("System.ItemNameDisplay:>\"alpha\"", 3),
        ("System.ItemNameDisplay:>=\"alpha\"", 5),
        ("System.ItemNameDisplay:-\"alpha\"", 0x1_0002),
        ("System.ItemNameDisplay:≠\"alpha\"", 0x1_0002),
        ("System.ItemNameDisplay:<>\"alpha\"", 0x1_0002),
        ("System.ItemNameDisplay:≤\"alpha\"", 6),
        ("System.ItemNameDisplay:≥\"alpha\"", 5),
        ("System.ItemNameDisplay:--\"alpha\"", 0x1_0002),
        ("System.ItemNameDisplay ~<\"alpha\"", 0x2_0009),
        ("System.ItemNameDisplay ~>\"alpha\"", 0x2_000a),
        ("System.ItemNameDisplay ~=\"alpha\"", 0x2_000b),
        ("System.ItemNameDisplay ~~\"alpha\"", 0x2_000b),
        ("System.ItemNameDisplay ~!\"alpha\"", 0x3_000b),
        ("System.ItemNameDisplay ~\"alpha\"", 0xb),
        ("System.ItemNameDisplay $=\"alpha\"", 2),
        ("System.ItemNameDisplay $$\"alpha\"", 2),
        ("System.ItemNameDisplay $<\"alpha\"", 0x2_0009),
    ];

    for (query, expected_operator) in comparisons {
        let filters = parse_query(query).unwrap_or_else(|hr| panic!("{query:?}: {hr:#x}"));
        assert_eq!(filters.len(), 1, "{query:?} should produce one filter");
        assert_eq!(filters[0].operator, expected_operator, "{query:?}");
        assert!(filters[0].key.is_some());
    }
}

#[test]
fn public_query_parser_preserves_grouping_and_boolean_precedence_markers() {
    let grouped = parse_query(
        "(System.ItemNameDisplay:=\"a\" OR System.ItemNameDisplay:=\"b\") AND System.Devices.Connected:=System.StructuredQueryType.Boolean#True",
    )
    .expect("parenthesized expression should parse");
    assert!(grouped.len() > 3);
    assert_eq!(grouped.first().and_then(|filter| filter.key), None);
    assert_eq!(grouped.last().and_then(|filter| filter.key), None);
    assert_eq!(
        grouped.iter().filter(|filter| filter.key.is_some()).count(),
        3
    );

    let negated =
        parse_query("NOT System.ItemNameDisplay:=\"a\"").expect("NOT comparison should parse");
    assert_eq!(negated.len(), 3);
    assert_eq!(negated[0].key, None);
    assert_eq!(negated[1].value, Value::String("a".to_owned()));
    assert_eq!(negated[2].key, None);

    let explicit_and =
        parse_query("System.ItemNameDisplay:=\"a\" AND System.ItemNameDisplay:=\"b\"")
            .expect("explicit AND should parse");
    assert_eq!(
        explicit_and
            .iter()
            .filter(|filter| filter.key.is_some())
            .count(),
        2
    );

    let nested =
        parse_query("NOT (System.ItemNameDisplay:=\"a\" OR System.ItemNameDisplay:=\"b\")")
            .expect("negated parenthesized disjunction should parse");
    assert_eq!(
        nested.iter().filter(|filter| filter.key.is_some()).count(),
        2
    );

    let grouped_single = parse_query("(System.ItemNameDisplay:=\"a\")")
        .expect("a single parenthesized comparison should parse");
    assert_eq!(grouped_single.len(), 1);
    assert!(grouped_single[0].key.is_some());
    assert_eq!(grouped_single[0].value, Value::String("a".to_owned()));

    let disjunction = parse_query(
        "System.ItemNameDisplay:=\"a\" OR System.ItemNameDisplay:=\"b\" OR System.ItemNameDisplay:=\"c\"",
    )
    .expect("a three-term OR chain should parse");
    assert_eq!(
        disjunction
            .iter()
            .filter(|filter| filter.key.is_some())
            .count(),
        3
    );
    assert_eq!(disjunction.first().and_then(|filter| filter.key), None);
    assert_eq!(disjunction.last().and_then(|filter| filter.key), None);

    let conjunction = parse_query(
        "System.ItemNameDisplay:=\"a\" AND System.ItemNameDisplay:=\"b\" AND System.ItemNameDisplay:=\"c\"",
    )
    .expect("a three-term AND chain should parse");
    assert_eq!(
        conjunction
            .iter()
            .filter(|filter| filter.key.is_some())
            .count(),
        3
    );
    assert_eq!(conjunction.first().and_then(|filter| filter.key), None);
    assert_eq!(conjunction.last().and_then(|filter| filter.key), None);
}

#[test]
fn public_query_parser_converts_supported_property_values_and_empty_values() {
    let string_from_number = parse_query("System.ItemNameDisplay:=17").unwrap();
    assert_eq!(string_from_number[0].value, Value::String("17".to_owned()));

    let prefixed_number =
        parse_query("System.Devices.Aep.Bluetooth.Le.AddressType:=\" +0X10suffix\"").unwrap();
    assert_eq!(prefixed_number[0].value, Value::U8(16));

    let u16_value = parse_query("System.Devices.DeviceCapabilities:=65535").unwrap();
    assert_eq!(u16_value[0].value, Value::U16(u16::MAX));
    let u32_value = parse_query("System.Devices.DevObjectType:=42").unwrap();
    assert_eq!(u32_value[0].value, Value::U32(42));
    let bool_value =
        parse_query("System.Devices.Connected:=System.StructuredQueryType.Boolean#True").unwrap();
    assert_eq!(bool_value[0].value, Value::Boolean(true));

    let empty = parse_query("System.Devices.Connected:=[]").unwrap();
    assert_eq!(empty[0].value, Value::Empty);
    assert_eq!(empty[0].operator, 0x10001);
    let present = parse_query("System.Devices.Connected:<>[]")
        .expect("inequality with an empty value should test property existence");
    assert_eq!(present[0].operator, 1, "expected the EXISTS operator");

    for (query, expected_hr) in [
        ("System.Devices.Connected:=1", E_INVALIDARG),
        (
            "System.Devices.DevObjectType:=\"not-a-number\"",
            0x8002_0005,
        ),
        ("System.Devices.DeviceCapabilities:=65536", 0x8007_0216),
        ("System.Devices.DevObjectType:=\"-1\"", 0x8007_0216),
        (
            "System.Devices.Aep.Bluetooth.Le.AddressType:=System.StructuredQueryType.Boolean#True",
            E_INVALIDARG,
        ),
        ("1:=1", E_INVALIDARG),
        ("System.ItemNameDisplay:=\"unterminated", E_INVALIDARG),
        ("System.ItemNameDisplay:=@", E_INVALIDARG),
    ] {
        assert_eq!(parse_query(query), Err(expected_hr), "{query}");
    }
}

#[test]
fn public_query_helpers_enforce_property_names_guid_syntax_and_nul_termination() {
    assert_eq!(
        property_description("System.Devices.InterfaceEnabled")
            .unwrap()
            .kind,
        PropertyType::Boolean
    );
    assert_eq!(
        property_description("system.devices.interfaceenabled"),
        Err(TYPE_E_ELEMENTNOTFOUND)
    );
    assert_eq!(
        parse_guid("{00112233-4455-6677-8899-aabbccddeeff}"),
        Ok(0x0011_2233_4455_6677_8899_aabb_ccdd_eeff)
    );
    assert_eq!(
        parse_guid("{00112233-4455-6677-8899-aabbccddeefg}"),
        Err(E_INVALIDARG)
    );
    assert_eq!(
        parse_guid("{00112233-4455-6677-8899aabb-ccddeeff}"),
        Err(E_INVALIDARG)
    );

    let quoted = parse_query("System.ItemNameDisplay:=\"a\"\"b\"\0 ignored").unwrap();
    assert_eq!(quoted[0].value, Value::String("a\"\"b".to_owned()));
    assert_eq!(parse_query("\0ignored"), Ok(Vec::new()));
    assert!(is_whitespace_query(" \t\n"));
    assert!(!is_whitespace_query(""));
    assert!(!is_whitespace_query("\0 "));
}
