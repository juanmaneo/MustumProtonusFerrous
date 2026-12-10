//! Integration tests for `mpf_ntdll::unicode`.

use mpf_ntdll::ntstatus::{
    STATUS_BUFFER_OVERFLOW, STATUS_INVALID_PARAMETER, STATUS_NOT_FOUND, STATUS_SUCCESS,
};
use mpf_ntdll::unicode::{
    rtl_downcase_unicode_char, rtl_find_char_in_unicode_string, rtl_integer_to_unicode_string,
    rtl_unicode_string_to_integer, rtl_upcase_unicode_char, rtl_upcase_unicode_string,
    IntegerError, WideString,
};

#[test]
fn wide_string_rtl_init_clamps_lengths_to_wine_limit() {
    for unit_count in [32_766, 32_767, 32_768] {
        let units = vec![u16::from(b'x'); unit_count];
        let source = WideString::from_slice(&units);
        let view = source.rtl_init();

        assert_eq!(
            view.length, 0xFFFC,
            "Length for {unit_count} UTF-16 units should clamp to Wine's maximum"
        );
        assert_eq!(
            view.maximum_length, 0xFFFE,
            "MaximumLength for {unit_count} UTF-16 units should include the NUL"
        );
    }
}

#[test]
fn downcase_unicode_char_maps_capital_y_diaeresis_to_small_y_diaeresis() {
    assert_eq!(
        rtl_downcase_unicode_char(0x0178),
        0x00FF,
        "Wine downcases U+0178 to U+00FF"
    );
}

#[test]
fn upcase_unicode_char_maps_y_diaeresis_to_capital_y_diaeresis() {
    assert_eq!(
        rtl_upcase_unicode_char(0x00FF),
        0x0178,
        "Wine uppercases U+00FF to U+0178"
    );
    let text = WideString::from_utf8("ÿ");
    assert_eq!(
        rtl_upcase_unicode_string(&text).to_string_lossy(),
        "Ÿ",
        "uppercasing a Unicode string should use the U+00FF mapping"
    );
}

#[test]
fn upcase_unicode_char_maps_greek_alpha_to_capital_alpha() {
    assert_eq!(
        rtl_upcase_unicode_char(0x03B1),
        0x0391,
        "Wine's uppercase NLS table maps U+03B1 to U+0391"
    );
    let text = WideString::from_utf8("α");
    assert_eq!(
        rtl_upcase_unicode_string(&text).to_string_lossy(),
        "Α",
        "uppercasing a string should use Wine's Greek alpha mapping"
    );
}

#[test]
fn base_zero_uses_decimal_without_a_radix_prefix() {
    let decimal = WideString::from_utf8("123");
    assert_eq!(
        rtl_unicode_string_to_integer(&decimal, 0),
        Ok(123),
        "an unprefixed base-zero value should be parsed as decimal"
    );
}

#[test]
fn unsupported_integer_base_is_reported() {
    let digits = WideString::from_utf8("123");
    assert_eq!(
        rtl_unicode_string_to_integer(&digits, 3),
        Err(IntegerError::InvalidBase(3)),
        "a radix other than 2, 8, 10, or 16 should be rejected"
    );
}

#[test]
fn invalid_find_flags_preserve_the_position() {
    let main = WideString::from_utf8("abc");
    let search_chars = WideString::from_utf8("a");
    let mut position = 23;
    assert_eq!(
        rtl_find_char_in_unicode_string(4, &main, &search_chars, &mut position),
        STATUS_NOT_FOUND,
        "flags outside 0 through 3 should report not found"
    );
    assert_eq!(
        position, 23,
        "an invalid flag value should leave the output position unchanged"
    );
}

#[test]
fn find_char_modes_report_offsets_for_matches_and_misses() {
    let main = WideString::from_utf8("abcda");
    let search_chars = WideString::from_utf8("bd");
    let mut position = 99;
    for (flags, expected_position) in [(0, 4), (1, 6), (2, 2), (3, 8)] {
        assert_eq!(
            rtl_find_char_in_unicode_string(flags, &main, &search_chars, &mut position),
            STATUS_SUCCESS,
            "valid search flags {flags} should find a matching character"
        );
        assert_eq!(
            position, expected_position,
            "flags {flags} should report the documented byte offset"
        );
    }

    let no_match = WideString::from_utf8("z");
    assert_eq!(
        rtl_find_char_in_unicode_string(0, &main, &no_match, &mut position),
        STATUS_NOT_FOUND,
        "a search with no matching character should report not found"
    );
    assert_eq!(
        position, 0,
        "a valid search that misses should reset the output position"
    );
}

#[test]
fn integer_parsing_honors_signs_prefixes_and_stops_at_non_digits() {
    let negative_hex = WideString::from_utf8("-0x2a!");
    assert_eq!(
        rtl_unicode_string_to_integer(&negative_hex, 0),
        Ok(42_u32.wrapping_neg()),
        "a signed base-zero hexadecimal value should keep its low 32 bits"
    );

    let positive_binary = WideString::from_utf8("+0b101");
    assert_eq!(
        rtl_unicode_string_to_integer(&positive_binary, 0),
        Ok(5),
        "a plus sign and binary prefix should parse together"
    );

    let octal = WideString::from_utf8("0o17");
    assert_eq!(
        rtl_unicode_string_to_integer(&octal, 0),
        Ok(15),
        "the base-zero octal prefix should select radix eight"
    );

    let stopped = WideString::from_utf8("2A!");
    assert_eq!(
        rtl_unicode_string_to_integer(&stopped, 16),
        Ok(42),
        "parsing should stop at the first character that is not a radix digit"
    );
}

#[test]
fn base_zero_non_byte_prefix_marker_falls_back_to_decimal() {
    let units = [u16::from(b'0'), 0x0100, u16::from(b'9')];
    let input = WideString::from_slice(&units);
    assert_eq!(
        rtl_unicode_string_to_integer(&input, 0),
        Ok(0),
        "a prefix marker outside one byte should not select a radix; decimal parsing stops there"
    );
}

#[test]
fn integer_formatting_reports_radices_and_capacity_errors() {
    for (radix, expected) in [(2, "101010"), (8, "52"), (10, "42"), (16, "2A")] {
        let formatted = rtl_integer_to_unicode_string(42, radix, expected.len() + 1)
            .expect("the buffer should include all digits and a terminator slot");
        assert_eq!(
            formatted.to_string_lossy(),
            expected,
            "42 should format in radix {radix}"
        );
    }

    let too_small = rtl_integer_to_unicode_string(255, 16, 2)
        .expect_err("two units cannot hold two digits and the terminator slot");
    assert_eq!(
        too_small,
        IntegerError::BufferOverflow { required: 3 },
        "formatting should report the digit count plus one required unit"
    );
    assert_eq!(
        too_small.status(),
        STATUS_BUFFER_OVERFLOW,
        "a short formatting buffer should map to STATUS_BUFFER_OVERFLOW"
    );
    assert_eq!(
        too_small.to_string(),
        "buffer too small: 3 units required",
        "the capacity error should explain the required size"
    );

    let invalid_base = rtl_integer_to_unicode_string(42, 3, 8)
        .expect_err("radix three is not supported for integer formatting");
    assert_eq!(invalid_base, IntegerError::InvalidBase(3));
    assert_eq!(
        invalid_base.status(),
        STATUS_INVALID_PARAMETER,
        "an unsupported formatting radix should map to invalid parameter"
    );
    assert_eq!(invalid_base.to_string(), "invalid conversion base 3");
}
