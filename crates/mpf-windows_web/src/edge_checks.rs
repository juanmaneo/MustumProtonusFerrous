//! Expectations come from target/repos/wine/dlls/windows.web/{tests/web.c,json_value.c,
//! json_array.c,json_object.c,main.c}; CRT-specific cases cite the transitive wcstold implementation.
use super::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn parsed(s: &str) -> JsonValue {
    JsonValue::parse_str(s).unwrap()
}
fn number(s: &str) -> f64 {
    parsed(s).get_number(true).unwrap()
}
fn error(s: &str, hr: HResult) {
    assert_eq!(JsonValue::parse_str(s).err(), Some(hr), "{s:?}");
}

#[test]
fn reference_contract() {
    assert_eq!(MODULE, "windows.web.dll");
    assert_eq!(IMPORTS, "combase");
    assert_eq!(
        (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
        (6, 0, 5)
    );
    // include/winerror.h and include/windows.data.json.idl.
    assert_eq!(
        [
            S_OK,
            E_BOUNDS,
            E_ILLEGAL_METHOD_CALL,
            E_NOTIMPL,
            E_NOINTERFACE,
            E_POINTER,
            CLASS_E_CLASSNOTAVAILABLE,
            E_OUTOFMEMORY,
            E_INVALIDARG,
            WEB_E_INVALID_JSON_STRING,
            WEB_E_INVALID_JSON_NUMBER,
            WEB_E_JSON_VALUE_NOT_FOUND
        ],
        [
            0, 0x8000000b, 0x8000000e, 0x80004001, 0x80004002, 0x80004003, 0x80040111, 0x8007000e,
            0x80070057, 0x83750007, 0x83750008, 0x83750009
        ]
    );
    for (i, ty) in [
        JsonValueType::Null,
        JsonValueType::Boolean,
        JsonValueType::Number,
        JsonValueType::String,
        JsonValueType::Array,
        JsonValueType::Object,
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(*ty as usize, i);
    }
}

#[test]
fn activation_and_stubs() {
    // main.c DllGetActivationFactory/DllGetClassObject; factory_ActivateInstance in each source.
    for (suffix, kind) in [
        ("JsonArray", ActivationFactory::JsonArray),
        ("JsonObject", ActivationFactory::JsonObject),
        ("JsonValue", ActivationFactory::JsonValue),
    ] {
        let name = format!("Windows.Data.Json.{suffix}");
        assert_eq!(dll_get_activation_factory(&wide(&name)), Ok(kind));
        assert_eq!(
            dll_get_activation_factory(&wide(&format!("{name}\0ignored"))),
            Ok(kind)
        );
    }
    for name in [
        "",
        "windows.Data.Json.JsonArray",
        "Windows.Data.Json.JsonValueX",
    ] {
        assert_eq!(
            dll_get_activation_factory(&wide(name)),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
    }
    assert_eq!(
        dll_get_activation_factory(&[0xd800]),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
    assert_eq!(dll_get_class_object(), CLASS_E_CLASSNOTAVAILABLE);
    assert!(activate_instance(ActivationFactory::JsonArray)
        .unwrap()
        .get_array(true)
        .unwrap()
        .is_empty());
    assert!(activate_instance(ActivationFactory::JsonObject)
        .unwrap()
        .get_object(true)
        .unwrap()
        .is_empty());
    assert_eq!(
        activate_instance(ActivationFactory::JsonValue).err(),
        Some(E_NOTIMPL)
    );
    assert_eq!(try_parse(), E_NOTIMPL);
    assert_eq!(JsonValue::Null.stringify(), E_NOTIMPL);
}

#[test]
fn factories_and_null_arguments() {
    // tests/web.c test_JsonValueStatics: Create*Value and Parse NULL argument checks.
    for out in [false, true] {
        assert_eq!(
            JsonValue::create_boolean(false, out).err(),
            (!out).then_some(E_POINTER)
        );
        assert_eq!(
            JsonValue::create_number(0.0, out).err(),
            (!out).then_some(E_POINTER)
        );
        assert_eq!(
            JsonValue::create_string(None, out).err(),
            (!out).then_some(E_POINTER)
        );
    }
    assert!(JsonValue::create_string(None, true)
        .unwrap()
        .get_string(true)
        .unwrap()
        .is_empty());
    let text = [0, 0xd800, 0xffff];
    assert_eq!(
        JsonValue::create_string(Some(&text), true)
            .unwrap()
            .get_string(true)
            .unwrap(),
        text
    );
    assert!(JsonValue::create_boolean(true, true)
        .unwrap()
        .get_boolean(true)
        .unwrap());
    assert_eq!(
        JsonValue::create_number(-0.0, true)
            .unwrap()
            .get_number(true)
            .unwrap()
            .to_bits(),
        (-0.0f64).to_bits()
    );
    assert!(JsonValue::create_number(f64::NAN, true)
        .unwrap()
        .get_number(true)
        .unwrap()
        .is_nan());
    assert_eq!(
        JsonValue::parse(None, true).err(),
        Some(WEB_E_INVALID_JSON_STRING)
    );
    assert_eq!(JsonValue::parse(None, false).err(), Some(E_POINTER));
    assert_eq!(
        JsonValue::parse(Some(&wide("Wine")), false).err(),
        Some(E_POINTER)
    );
}

#[test]
fn value_getter_error_precedence() {
    // json_value.c GetString/GetNumber/GetBoolean check type first; GetArray/GetObject pointer first.
    // tests/web.c check_json_ checks both NULL and non-NULL output for each value type.
    for (index, input) in ["null", "false", "9.22", "\"true\"", "[]", "{}"]
        .iter()
        .enumerate()
    {
        let value = parsed(input);
        assert_eq!(value.value_type(true).unwrap() as usize, index);
        assert_eq!(value.value_type(false), Err(E_POINTER));
        for out in [false, true] {
            for (actual, expected_index) in [
                (value.get_boolean(out).err(), 1),
                (value.get_number(out).err(), 2),
                (value.get_string(out).err(), 3),
            ] {
                let expected = if index != expected_index {
                    Some(E_ILLEGAL_METHOD_CALL)
                } else if !out {
                    Some(E_POINTER)
                } else {
                    None
                };
                assert_eq!(actual, expected);
            }
            for (actual, expected_index) in [
                (value.get_array(out).err(), 4),
                (value.get_object(out).err(), 5),
            ] {
                let expected = if !out {
                    Some(E_POINTER)
                } else if index != expected_index {
                    Some(E_ILLEGAL_METHOD_CALL)
                } else {
                    None
                };
                assert_eq!(actual, expected);
            }
        }
    }
}

#[test]
fn web_c_valid_json_and_utf16_escapes() {
    // tests/web.c test_JsonValueStatics, valid JSON and 15-code-unit escaped string.
    let cases = [
        ("null", JsonValueType::Null),
        ("false", JsonValueType::Boolean),
        (" true ", JsonValueType::Boolean),
        ("\"true\"", JsonValueType::String),
        (" 9.22 ", JsonValueType::Number),
        (" \"The Wine     Project\"", JsonValueType::String),
        ("\r\t\n \"The Wine     Project\"", JsonValueType::String),
        (r#"["Wine", "Linux"]"#, JsonValueType::Array),
        (
            r#"{ "Wine": "The Wine Project", "Linux": ["Arch", "BTW"] }"#,
            JsonValueType::Object,
        ),
    ];
    for (input, ty) in cases {
        assert_eq!(parsed(input).value_type(true), Ok(ty));
        // create_non_null_terminated appends 0x0001 in tests/web.c.
        error(&format!("{input}\u{1}"), WEB_E_INVALID_JSON_STRING);
    }
    assert_eq!(
        parsed(r#""Wine\"""#).get_string(true).unwrap(),
        wide("Wine\"")
    );
    assert_eq!(
        parsed(r#""\"\\\/\b\f\n\r\t\u0000\u0057\u0069\u006e\u0065\udAbC\uDcEf""#)
            .get_string(true)
            .unwrap(),
        [34, 92, 47, 8, 12, 10, 13, 9, 0, 87, 105, 110, 101, 0xdabc, 0xdcef]
    );
    assert_eq!(number(" 9.22 "), 9.22);
}

#[test]
fn web_c_invalid_json() {
    // tests/web.c test_JsonValueStatics, Invalid JSON block.
    for input in [
        "Wine",
        "\" \"\"",
        "True",
        " \"Wine\":",
        " \"The Wine \t Project\"",
        "\u{b} \"The Wine     Project\"",
        "\"\\\"",
        "\"\\u123\"",
        r#"["Wine" "Linux"]"#,
        r#"["Wine", "Linux",]"#,
        r#"{"Wine":"The Wine Project","Linux":["Arch","BTW"]"#,
        r#"{"Wine":"The Wine Project","Linux":["Arch","BTW"],}"#,
    ] {
        error(input, WEB_E_INVALID_JSON_STRING);
    }
    for input in ["1.7976931348623158e+3080", "2.2250738585072014e-3080"] {
        error(input, WEB_E_INVALID_JSON_NUMBER);
    }
}

#[test]
fn strings_and_malformed_container_edges() {
    // json_value.c parse_json_string falls back to copying unknown escapes, preserves surrogates.
    assert_eq!(
        parsed(r#""\x\U1234""#).get_string(true).unwrap(),
        wide(r"\x\U1234")
    );
    assert_eq!(
        parsed(r#""\uD800x\uDC00""#).get_string(true).unwrap(),
        [0xd800, 120, 0xdc00]
    );
    assert_eq!(
        JsonValue::parse(Some(&[34, 0xdfff, 34]), true)
            .unwrap()
            .get_string(true)
            .unwrap(),
        [0xdfff]
    );
    assert!(parsed("\"\"").get_string(true).unwrap().is_empty());
    for input in [
        "\"",
        "\"abc",
        "\"\\",
        "\"\\u",
        "\"\\u00g0\"",
        "\"\\u000\0\"",
        "[",
        "{",
        "{ }",
        "{x:1}",
        "{\"x\" 1}",
        "{\"x\":Wine}",
        "{\"x\"",
        "{\"x\"1}",
        "{\"x\":1 \"y\":2}",
        "[Wine]",
        "[1 2]",
        "[true,]",
        "[true, ]",
        "[\"abc]",
        "[1",
        "{\"x\":1",
        "true false",
    ] {
        error(input, WEB_E_INVALID_JSON_STRING);
    }
    // parse_json_key_value propagates parse_json_string and parse_json_value failures.
    error("{\"a\\u12g\":1}", WEB_E_INVALID_JSON_STRING);
    error("{\"a\":\"\\u12g\"}", WEB_E_INVALID_JSON_STRING);
    error("{\"a\":1e999}", WEB_E_INVALID_JSON_NUMBER);
    error("[1e999]", WEB_E_INVALID_JSON_NUMBER);
    for c in 0..32 {
        assert_eq!(
            JsonValue::parse(Some(&[34, c, 34]), true).err(),
            Some(WEB_E_INVALID_JSON_STRING)
        );
    }
}

#[test]
fn parser_reference_quirks() {
    // json_value.c: wcstold is not checked for an empty conversion; while loops test delimiters
    // before skipping whitespace. Thus [ ] has a zero element, whereas { } fails.
    for input in ["", " ", "\t\n\r", "\0"] {
        assert_eq!(number(input), 0.0);
    }
    for input in ["[]", "[ ]", "[,1]", "[1,,2]", "[1, ]"] {
        let result = JsonValue::parse_str(input);
        if input == "[1, ]" {
            assert_eq!(result.err(), Some(WEB_E_INVALID_JSON_STRING));
            continue;
        }
        let array = result.unwrap().get_array(true).unwrap();
        let expected: &[f64] = match input {
            "[]" => &[],
            "[ ]" => &[0.0],
            "[,1]" => &[0.0, 1.0],
            _ => &[1.0, 0.0, 2.0],
        };
        assert_eq!(array.len(), expected.len());
        for (i, n) in expected.iter().enumerate() {
            assert_eq!(array.get_number_at(i, true), Ok(*n));
        }
    }
    assert_eq!(
        parsed("{\"x\":}")
            .get_object(true)
            .unwrap()
            .get_named_number(Some(&wide("x")), true),
        Ok(0.0)
    );
    // json_buffer_next(valid_whitespace): wcschr includes NUL, consumes one then returns zero.
    assert!(parsed("\0true\0").get_boolean(true).unwrap());
    error("true\0\0", WEB_E_INVALID_JSON_STRING);
    assert_eq!(number("1\u{ffff}"), 1.0); // CRT strtod_wstr_get treats U+FFFF as WEOF.
}

#[test]
fn array_getters() {
    // tests/web.c test_JsonArray: empty errors, then [{}], [[]], ["Hello, World!"], [12.6], [true].
    let array = parsed(r#"[{},[],"Hello, World!",12.6,true,null]"#)
        .get_array(true)
        .unwrap();
    assert_eq!(array.len(), 6);
    assert!(!array.is_empty());
    assert!(array.ptr_eq(&array.clone()));
    assert!(!array.ptr_eq(&JsonArray::default()));
    assert!(array.get_object_at(0, true).unwrap().is_empty());
    assert!(array.get_array_at(1, true).unwrap().is_empty());
    assert_eq!(array.get_string_at(2, true).unwrap(), wide("Hello, World!"));
    assert_eq!(array.get_number_at(3, true), Ok(12.6));
    assert_eq!(array.get_boolean_at(4, true), Ok(true));
    for a in [array, JsonArray::default()] {
        for index in 0..=6 {
            for out in [false, true] {
                let errors = [
                    a.get_object_at(index, out).err(),
                    a.get_array_at(index, out).err(),
                    a.get_string_at(index, out).err(),
                    a.get_number_at(index, out).err(),
                    a.get_boolean_at(index, out).err(),
                ];
                for (kind, error) in errors.into_iter().enumerate() {
                    let expected = if !out {
                        Some(E_INVALIDARG)
                    } else if index >= a.len() {
                        Some(E_BOUNDS)
                    } else if index != kind {
                        Some(E_ILLEGAL_METHOD_CALL)
                    } else {
                        None
                    };
                    assert_eq!(error, expected);
                }
            }
        }
    }
}

#[test]
fn object_getters_and_replacement() {
    // tests/web.c test_JsonObject; json_object.c GetNamedValue and all typed getters.
    let object = parsed(r#"{"o":{},"a":[],"s":"Hello, World!","n":12.6,"b":true,"z":null}"#)
        .get_object(true)
        .unwrap();
    assert_eq!(object.len(), 6);
    assert!(!object.is_empty());
    assert!(object.ptr_eq(&object.clone()));
    assert!(!object.ptr_eq(&JsonObject::default()));
    assert!(object
        .get_named_object(Some(&wide("o")), true)
        .unwrap()
        .is_empty());
    assert!(object
        .get_named_array(Some(&wide("a")), true)
        .unwrap()
        .is_empty());
    assert_eq!(
        object.get_named_string(Some(&wide("s")), true).unwrap(),
        wide("Hello, World!")
    );
    assert_eq!(object.get_named_number(Some(&wide("n")), true), Ok(12.6));
    assert_eq!(object.get_named_boolean(Some(&wide("b")), true), Ok(true));
    for (index, name) in ["o", "a", "s", "n", "b", "z", "missing"].iter().enumerate() {
        for out in [false, true] {
            let name = wide(name);
            let errors = [
                object.get_named_object(Some(&name), out).err(),
                object.get_named_array(Some(&name), out).err(),
                object.get_named_string(Some(&name), out).err(),
                object.get_named_number(Some(&name), out).err(),
                object.get_named_boolean(Some(&name), out).err(),
            ];
            for (kind, error) in errors.into_iter().enumerate() {
                let expected = if !out {
                    Some(E_POINTER)
                } else if index == 6 {
                    Some(WEB_E_JSON_VALUE_NOT_FOUND)
                } else if index != kind {
                    Some(E_ILLEGAL_METHOD_CALL)
                } else {
                    None
                };
                assert_eq!(error, expected);
            }
        }
    }
    assert_eq!(object.get_named_value(None, false).err(), Some(E_POINTER));
    assert_eq!(
        object.get_named_value(None, true).err(),
        Some(WEB_E_JSON_VALUE_NOT_FOUND)
    );
    assert_eq!(object.set_named_value(None, JsonValue::Number(1.0)), S_OK);
    assert_eq!(object.get_named_number(Some(&[]), true), Ok(1.0));
    assert_eq!(
        object.set_named_value(Some(&[]), JsonValue::Number(2.0)),
        S_OK
    );
    assert_eq!(object.get_named_number(None, true), Ok(2.0));
    assert_eq!(object.len(), 7);
}

#[test]
fn sharing_duplicates_and_ordinal_names() {
    // json_object.c stores the same child in PropertySet; Insert replaces identical HSTRING keys.
    let value = parsed(r#"{"x":1,"x":2,"nested":{"a":[]},"":"empty"}"#);
    let object = value.get_object(true).unwrap();
    assert!(object.ptr_eq(&value.clone().get_object(true).unwrap()));
    assert_eq!(object.get_named_number(Some(&wide("x")), true), Ok(2.0));
    assert_eq!(object.len(), 3);
    let nested = object
        .get_named_object(Some(&wide("nested")), true)
        .unwrap();
    let alias = object
        .clone()
        .get_named_object(Some(&wide("nested")), true)
        .unwrap();
    nested.set_named_value(None, JsonValue::Boolean(true));
    assert_eq!(alias.get_named_boolean(None, true), Ok(true));
    let array = nested.get_named_array(Some(&wide("a")), true).unwrap();
    assert!(array.ptr_eq(&alias.get_named_array(Some(&wide("a")), true).unwrap()));
    let array_value = JsonValue::Array(array.clone());
    assert!(array.ptr_eq(&array_value.clone().get_array(true).unwrap()));
    // wintypes PropertySet map compares ordinal UTF-16, including NUL and lone surrogates.
    let map = JsonObject::default();
    for key in [
        vec![0xffff],
        vec![0xd800],
        vec![0],
        vec![65],
        vec![97],
        vec![],
    ] {
        map.set_named_value(Some(&key), JsonValue::Null);
    }
    assert_eq!(
        map.keys(),
        [
            vec![],
            vec![0],
            vec![65],
            vec![97],
            vec![0xd800],
            vec![0xffff]
        ]
    );
}

#[test]
fn decimal_crt_grammar_and_ranges() {
    // json_value.c wcstold -> msvcrt/wcs.c _wcstod_l -> string.c fpnum_parse_bnum/fpnum_double.
    for (input, value) in [
        ("+1", 1.0),
        ("01", 1.0),
        (".5", 0.5),
        ("1.", 1.0),
        ("1e2", 100.0),
        ("1D+2", 100.0),
        ("1d-2", 0.01),
        ("000.001230", 0.00123),
        ("-12.5E1", -125.0),
        ("0e99999999999999", 0.0),
        ("-0e-999999999999", -0.0),
        ("0.000", 0.0),
        ("1e-323", 1e-323),
        ("1.7976931348623157e308", f64::MAX),
    ] {
        assert_eq!(number(input).to_bits(), value.to_bits(), "{input}");
    }
    for input in [
        "1e999999999999",
        "1e-999999999999",
        "1e309",
        "1e-340",
        "1e-324",
        "-1e400",
    ] {
        error(input, WEB_E_INVALID_JSON_NUMBER);
    }
    for input in [
        "+", "-", ".", "-.", "1e", "1e+", "1e-", "1E+x", "1dX", "1z", "0.0.1",
    ] {
        error(input, WEB_E_INVALID_JSON_STRING);
    }
    for c in [
        9, 10, 11, 12, 13, 32, 0x85, 0xa0, 0x1680, 0x2000, 0x200a, 0x2028, 0x2029, 0x202f, 0x205f,
        0x3000,
    ] {
        // CRT whitespace is broader than json_buffer_take whitespace, and only applies to numbers.
        assert_eq!(
            JsonValue::parse(Some(&[c, 49]), true)
                .unwrap()
                .get_number(true),
            Ok(1.0)
        );
    }
    error("1\u{a0}", WEB_E_INVALID_JSON_STRING);
    assert_eq!(number("-0").to_bits(), (-0.0f64).to_bits());
    // No conversion resets the CRT end pointer to before whitespace.
    assert_eq!(number::scan(&wide("\u{b}x")).unwrap(), (0.0, 0));
    assert_eq!(number::scan(&wide("\u{b} 12x")).unwrap(), (12.0, 4));
}

#[test]
fn crt_special_values_and_prefix_rollback() {
    // msvcrt/string.c fpnum_parse_bnum: keep 3 or 8 letters, reject partial spellings, no nan(payload).
    for input in ["inf", "+INF", "infinity", "InFiNiTy"] {
        assert_eq!(number(input), f64::INFINITY);
    }
    assert_eq!(number("-inf"), f64::NEG_INFINITY);
    assert_eq!(number("NaN").to_bits(), 0x7fffffffffffffff);
    assert_eq!(number("-nan").to_bits(), 0xffffffffffffffff);
    for input in ["i", "in", "-i", "+n", "na", "infin", "infinityx", "nan(x)"] {
        error(input, WEB_E_INVALID_JSON_STRING);
    }
    let (inf, consumed) = number::scan(&wide("-infinX")).unwrap();
    assert_eq!(inf, f64::NEG_INFINITY);
    assert_eq!(consumed, 4);
}

#[test]
fn hex_crt_scanning_and_rounding() {
    // msvcrt/string.c fpnum_parse16/fpnum_double: hex exponents, binary ties, subnormals.
    for (input, expected) in [
        ("0x1", 1.0),
        ("0XAp+1", 20.0),
        ("-0x.8p1", -1.0),
        ("0x1p-1", 0.5),
        ("0x000.000p+999999999999999", 0.0),
        ("0x1p-1074", f64::from_bits(1)),
        ("0x1.fffffffffffffp1023", f64::MAX),
        ("0x1.00000000000008p0", 1.0),
        ("0x1.00000000000018p0", f64::from_bits(1.0f64.to_bits() + 2)),
        ("0x1.fffffffffffff8p0", 2.0),
        ("0x0.fffffffffffff8p-1022", f64::MIN_POSITIVE),
        ("0x10000000000000000p-64", 1.0),
        ("0x10000000000000001p-64", 1.0),
        ("0x1.000000000000000000001p0", 1.0),
    ] {
        assert_eq!(number(input).to_bits(), expected.to_bits(), "{input}");
    }
    for input in [
        "0x1p1024",
        "0x1p-1075",
        "0x1p99999999999999",
        "0x1p-999999999999",
        "0x1p-2000",
    ] {
        error(input, WEB_E_INVALID_JSON_NUMBER);
    }
    for input in ["0x", "0x.", "0x.p1", "0xz", "0x1p", "0x1p-", "0x1p+x"] {
        error(input, WEB_E_INVALID_JSON_STRING);
    }
    // fpnum_parse16 doesn't unget non-exponent lookahead: unlike decimal, a trailing junk unit is eaten.
    assert_eq!(number("0x1z"), 1.0);
    error("[0x1]", WEB_E_INVALID_JSON_STRING);
    assert_eq!(
        parsed("[0x1 ]")
            .get_array(true)
            .unwrap()
            .get_number_at(0, true),
        Ok(1.0)
    );
    // Digits beyond the 64-bit mantissa feed fpnum_parse16's round state (zero, half, above half),
    // and the low mantissa bits then feed fpnum_double's sticky-round state machine.
    for input in [
        "0x1.0000000000000008",
        "0x1.0000000000000009",
        "0x1.000000000000003",
        "0x1.0000000000000081",
        "0x10000000000000081p-64",
    ] {
        assert_eq!(number(input), 1.0, "{input}");
    }
    assert_eq!(number("-0x0").to_bits(), (-0.0f64).to_bits());
    assert_eq!(number("0x\u{131}"), 1.0); // hex2int(char) truncates the WCHAR to ASCII '1'.
}
