//! Conformance tests for `RtlUnicodeToUTF8N` and `RtlUTF8ToUnicodeN`.

use mpf_ntdll::ntstatus::{STATUS_BUFFER_TOO_SMALL, STATUS_SOME_NOT_MAPPED, STATUS_SUCCESS};
use mpf_ntdll::rtlstr::{rtl_unicode_to_utf8_n, rtl_utf8_to_unicode_n, RtlUtf8Status};

type UnicodeToUtf8Case = (&'static [u16], &'static str, RtlUtf8Status);
type Utf8ToUnicodeCase = (&'static [u8], &'static str, RtlUtf8Status);

const SUCCESS: RtlUtf8Status = RtlUtf8Status::Success;
const SOME_NOT_MAPPED: RtlUtf8Status = RtlUtf8Status::SomeNotMapped;
const BUFFER_TOO_SMALL: RtlUtf8Status = RtlUtf8Status::BufferTooSmall;

const UNICODE_TO_UTF8_CASES: &[UnicodeToUtf8Case] = &[
    (&[], "", SUCCESS),
    (&[0x2D], "-", SUCCESS),
    (&[0x68, 0x65, 0x6C, 0x6C, 0x6F], "hello", SUCCESS),
    (
        &[0x2D, 0x7F, 0x2D, 0x80, 0x2D, 0xFF, 0x2D, 0x100, 0x2D],
        "-\u{7F}-\u{80}-\u{FF}-\u{100}-",
        SUCCESS,
    ),
    (
        &[0x2D, 0x7FF, 0x2D, 0x800, 0x2D],
        "-\u{7FF}-\u{800}-",
        SUCCESS,
    ),
    (
        &[0x2D, 0xD7FF, 0x2D, 0xE000, 0x2D],
        "-\u{D7FF}-\u{E000}-",
        SUCCESS,
    ),
    (
        &[0x2D, 0xFFFF, 0x2D, 0xD800, 0xDC00, 0x2D],
        "-\u{FFFF}-\u{10000}-",
        SUCCESS,
    ),
    (
        &[0x2D, 0xD800, 0xDFFF, 0x2D, 0xD801, 0xDC00, 0x2D],
        "-\u{103FF}-\u{10400}-",
        SUCCESS,
    ),
    (&[0x2D, 0xDBFF, 0xDFFF, 0x2D], "-\u{10FFFF}-", SUCCESS),
    (
        &[0x2D, 0xD800, 0x2D, 0xDBFF, 0x2D],
        "-\u{FFFD}-\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        &[0x2D, 0xDC00, 0x2D, 0xDFFF, 0x2D],
        "-\u{FFFD}-\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        &[0x2D, 0xDFFF, 0xDBFF, 0x2D],
        "-\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        &[0x2D, 0xFEFF, 0x2D, 0xFFFE, 0x2D],
        "-\u{FEFF}-\u{FFFE}-",
        SUCCESS,
    ),
    (&[0xFEFF, 0x2D], "\u{FEFF}-", SUCCESS),
    (&[0xFFFE, 0x2D], "\u{FFFE}-", SUCCESS),
    (
        &[0xFFFD, 0x2D, 0xFFFE, 0x2D, 0xFFFF, 0x2D],
        "\u{FFFD}-\u{FFFE}-\u{FFFF}-",
        SUCCESS,
    ),
    (&[0x2D, 0x1E09, 0x2D], "-\u{1E09}-", SUCCESS),
    (&[0x2D, 0x0107, 0x0327, 0x2D], "-\u{0107}\u{0327}-", SUCCESS),
    (&[0x2D, 0x00E7, 0x0301, 0x2D], "-\u{00E7}\u{0301}-", SUCCESS),
    (
        &[0x2D, 0x0063, 0x0327, 0x0301, 0x2D],
        "-c\u{0327}\u{0301}-",
        SUCCESS,
    ),
    (
        &[0x2D, 0x0063, 0x0301, 0x0327, 0x2D],
        "-c\u{0301}\u{0327}-",
        SUCCESS,
    ),
];

const UTF8_TO_UNICODE_CASES: &[Utf8ToUnicodeCase] = &[
    (b"", "", SUCCESS),
    (b"-", "-", SUCCESS),
    (b"hello", "hello", SUCCESS),
    (
        b"-\x7F-\xC2\x80-\xC3\xBF-\xC4\x80-",
        "-\u{7F}-\u{80}-\u{FF}-\u{100}-",
        SUCCESS,
    ),
    (b"-\xDF\xBF-\xE0\xA0\x80-", "-\u{7FF}-\u{800}-", SUCCESS),
    (
        b"-\xED\x9F\xBF-\xEE\x80\x80-",
        "-\u{D7FF}-\u{E000}-",
        SUCCESS,
    ),
    (
        b"-\xEF\xBF\xBF-\xF0\x90\x80\x80-",
        "-\u{FFFF}-\u{10000}-",
        SUCCESS,
    ),
    (
        b"-\xF0\x90\x8F\xBF-\xF0\x90\x90\x80-",
        "-\u{103FF}-\u{10400}-",
        SUCCESS,
    ),
    (b"-\xF4\x8F\xBF\xBF-", "-\u{10FFFF}-", SUCCESS),
    (
        b"-\xED\xA0\x80-\xED\xAF\xBF-",
        "-\u{FFFD}\u{FFFD}-\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xED\xB0\x80-\xED\xBF\xBF-",
        "-\u{FFFD}\u{FFFD}-\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xED\xAF\xBF\xED\xBF\xBF-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xED\xBF\xBF\xED\xAF\xBF-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xF4\x90\x80\x80-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xF7\xBF\xBF\xBF-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xFA\x80\x80\x80\x80-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xFB\xBF\xBF\xBF\xBF-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xFC\x84\x80\x80\x80\x80-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xFD\xBF\xBF\xBF\xBF\xBF-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xC0\xAD-\xC0\x80-\xC1\xBF-",
        "-\u{FFFD}\u{FFFD}-\u{FFFD}\u{FFFD}-\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xE0\x80\xAD-\xE0\x80\x80-\xE0\x9F\xBF-",
        "-\u{FFFD}\u{FFFD}-\u{FFFD}\u{FFFD}-\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xF0\x80\x80\xAD-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xF0\x80\x80\x80-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xF0\x8F\xBF\xBF-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xF8\x80\x80\x80\xAD-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xF8\x80\x80\x80\x80-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xF8\x87\xBF\xBF\xBF-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xFC\x80\x80\x80\x80\xAD-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xFC\x80\x80\x80\x80\x80-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"-\xFC\x83\xBF\xBF\xBF\xBF-",
        "-\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (b"\xFE", "\u{FFFD}", SOME_NOT_MAPPED),
    (b"\xFF", "\u{FFFD}", SOME_NOT_MAPPED),
    (
        b"\xFE\xBF\xBF\xBF\xBF\xBF\xBF\xBF\xBF",
        "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
        SOME_NOT_MAPPED,
    ),
    (
        b"\xFF\xBF\xBF\xBF\xBF\xBF\xBF\xBF\xBF",
        "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
        SOME_NOT_MAPPED,
    ),
    (
        b"\xFF\x80\x80\x80\x80\x80\x80\x80\x80",
        "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
        SOME_NOT_MAPPED,
    ),
    (
        b"\xFF\x40\x80\x80\x80\x80\x80\x80\x80",
        "\u{FFFD}@\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}",
        SOME_NOT_MAPPED,
    ),
    (b"\x80", "\u{FFFD}", SOME_NOT_MAPPED),
    (b"\x80\x80", "\u{FFFD}\u{FFFD}", SOME_NOT_MAPPED),
    (b"\xBF", "\u{FFFD}", SOME_NOT_MAPPED),
    (b"\xBF\xBF", "\u{FFFD}\u{FFFD}", SOME_NOT_MAPPED),
    (b"\xC2-", "\u{FFFD}-", SOME_NOT_MAPPED),
    (b"\xE0\xA0-", "\u{FFFD}-", SOME_NOT_MAPPED),
    (b"\xF0\x90\x80-", "\u{FFFD}-", SOME_NOT_MAPPED),
    (b"\xF4\x8F\xBF-", "\u{FFFD}-", SOME_NOT_MAPPED),
    (
        b"\xFA\x80\x80\x80-",
        "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (
        b"\xFC\x84\x80\x80\x80-",
        "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}-",
        SOME_NOT_MAPPED,
    ),
    (b"\xE0\xA0\x80\x80-", "\u{800}\u{FFFD}-", SOME_NOT_MAPPED),
    (
        b"-\xEF\xBB\xBF-\xEF\xBF\xBE-",
        "-\u{FEFF}-\u{FFFE}-",
        SUCCESS,
    ),
    (b"\xEF\xBB\xBF-", "\u{FEFF}-", SUCCESS),
    (b"\xEF\xBF\xBE-", "\u{FFFE}-", SUCCESS),
    (
        b"\xEF\xBF\xBD-\xEF\xBF\xBE-\xEF\xBF\xBF-",
        "\u{FFFD}-\u{FFFE}-\u{FFFF}-",
        SUCCESS,
    ),
    (b"-\xE1\xB8\x89-", "-\u{1E09}-", SUCCESS),
    (b"-\xC4\x87\xCC\xA7-", "-\u{0107}\u{0327}-", SUCCESS),
    (b"-\xC3\xA7\xCC\x81-", "-\u{00E7}\u{0301}-", SUCCESS),
    (b"-c\xCC\xA7\xCC\x81-", "-c\u{0327}\u{0301}-", SUCCESS),
    (b"-c\xCC\x81\xCC\xA7-", "-c\u{0301}\u{0327}-", SUCCESS),
];

fn assert_unicode_to_utf8_case(
    source: &[u16],
    expected: &str,
    expected_status: RtlUtf8Status,
    vector_index: usize,
) {
    let query = rtl_unicode_to_utf8_n(source, None);
    assert_eq!(
        query.bytes_out,
        expected.len(),
        "Wine Unicode-to-UTF-8 vector {vector_index} should report the required byte count"
    );
    assert_eq!(
        query.status, expected_status,
        "Wine Unicode-to-UTF-8 vector {vector_index} should report the expected query status"
    );

    let mut output = vec![0x55_u8; expected.len() + 1];
    let converted = rtl_unicode_to_utf8_n(source, Some(&mut output[..expected.len()]));
    assert_eq!(
        converted.bytes_out,
        expected.len(),
        "Wine Unicode-to-UTF-8 vector {vector_index} should write its full result"
    );
    assert_eq!(
        converted.status, expected_status,
        "Wine Unicode-to-UTF-8 vector {vector_index} should report its conversion status"
    );
    assert_eq!(
        &output[..expected.len()],
        expected.as_bytes(),
        "Wine Unicode-to-UTF-8 vector {vector_index} should emit the expected bytes"
    );
    assert_eq!(
        output[expected.len()],
        0x55,
        "Wine Unicode-to-UTF-8 vector {vector_index} should not write past its result"
    );
}

fn assert_utf8_to_unicode_case(
    source: &[u8],
    expected: &str,
    expected_status: RtlUtf8Status,
    vector_index: usize,
) {
    let expected_units: Vec<u16> = expected.encode_utf16().collect();
    let expected_bytes = expected_units.len() * 2;
    let query = rtl_utf8_to_unicode_n(source, None);
    assert_eq!(
        query.bytes_out, expected_bytes,
        "Wine UTF-8-to-Unicode vector {vector_index} should report the required byte count"
    );
    assert_eq!(
        query.status, expected_status,
        "Wine UTF-8-to-Unicode vector {vector_index} should report the expected query status"
    );

    let mut output = vec![0x5555_u16; expected_units.len() + 1];
    let converted = rtl_utf8_to_unicode_n(source, Some(&mut output[..expected_units.len()]));
    assert_eq!(
        converted.bytes_out, expected_bytes,
        "Wine UTF-8-to-Unicode vector {vector_index} should write its full result"
    );
    assert_eq!(
        converted.status, expected_status,
        "Wine UTF-8-to-Unicode vector {vector_index} should report its conversion status"
    );
    assert_eq!(
        &output[..expected_units.len()],
        expected_units.as_slice(),
        "Wine UTF-8-to-Unicode vector {vector_index} should emit the expected UTF-16 units"
    );
    assert_eq!(
        output[expected_units.len()],
        0x5555,
        "Wine UTF-8-to-Unicode vector {vector_index} should not write past its result"
    );
}

#[test]
fn test_rtl_unicode_to_utf8_n_matches_wine_vectors() {
    for (vector_index, &(source, expected, status)) in UNICODE_TO_UTF8_CASES.iter().enumerate() {
        assert_unicode_to_utf8_case(source, expected, status, vector_index);
    }
}

#[test]
fn test_rtl_utf8_to_unicode_n_matches_wine_vectors() {
    for (vector_index, &(source, expected, status)) in UTF8_TO_UNICODE_CASES.iter().enumerate() {
        assert_utf8_to_unicode_case(source, expected, status, vector_index);
    }
}

#[test]
fn ours_unicode_to_utf8_n_preserves_counted_nuls_and_prefix_lengths() {
    let source = [0x41_u16, 0, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0];
    for unit_count in 0..=source.len() {
        let expected: Vec<u8> = source[..unit_count]
            .iter()
            .map(|unit| u8::try_from(*unit).expect("the counted test units are ASCII"))
            .collect();
        let query = rtl_unicode_to_utf8_n(&source[..unit_count], None);
        assert_eq!(
            query.bytes_out,
            expected.len(),
            "Unicode-to-UTF-8 sizing should count every unit through {unit_count}"
        );
        assert_eq!(
            query.status, SUCCESS,
            "Unicode-to-UTF-8 sizing should succeed through {unit_count} ASCII units"
        );

        let mut output = vec![0x55_u8; expected.len() + 1];
        let converted =
            rtl_unicode_to_utf8_n(&source[..unit_count], Some(&mut output[..expected.len()]));
        assert_eq!(
            converted.bytes_out,
            expected.len(),
            "Unicode-to-UTF-8 should emit every counted unit through {unit_count}"
        );
        assert_eq!(
            converted.status, SUCCESS,
            "Unicode-to-UTF-8 should succeed through {unit_count} ASCII units"
        );
        assert_eq!(
            &output[..expected.len()],
            expected.as_slice(),
            "Unicode-to-UTF-8 should preserve embedded and counted NULs"
        );
        assert_eq!(
            output[expected.len()],
            0x55,
            "Unicode-to-UTF-8 should leave the byte after its counted output untouched"
        );
    }
}

#[test]
fn ours_unicode_to_utf8_n_truncates_only_at_complete_utf8_sequences() {
    let source = [0x58_u16, 0x80, 0xD800, 0];
    let expected = b"X\xC2\x80\xEF\xBF\xBD\0";
    let bytes_written = [0, 1, 1, 3, 3, 3, 6, 7];

    for (capacity, &expected_bytes) in bytes_written.iter().enumerate() {
        let mut output = vec![0x55_u8; capacity + 1];
        let converted = rtl_unicode_to_utf8_n(&source, Some(&mut output[..capacity]));
        let expected_status = if capacity == expected.len() {
            SOME_NOT_MAPPED
        } else {
            BUFFER_TOO_SMALL
        };
        assert_eq!(
            converted.bytes_out, expected_bytes,
            "Unicode-to-UTF-8 should emit only complete characters at capacity {capacity}"
        );
        assert_eq!(
            converted.status, expected_status,
            "Unicode-to-UTF-8 should report truncation or replacement at capacity {capacity}"
        );
        assert_eq!(
            &output[..expected_bytes],
            &expected[..expected_bytes],
            "Unicode-to-UTF-8 should preserve the valid output prefix at capacity {capacity}"
        );
        assert!(
            output[expected_bytes..].iter().all(|byte| *byte == 0x55),
            "Unicode-to-UTF-8 should leave bytes after the converted prefix untouched"
        );
    }

    let query = rtl_unicode_to_utf8_n(&source, None);
    assert_eq!(query.bytes_out, expected.len());
    assert_eq!(query.status, SOME_NOT_MAPPED);
}

#[test]
fn ours_utf8_to_unicode_n_preserves_counted_nuls_and_prefix_lengths() {
    let source = b"A\0abcdefg\0";
    for byte_count in 0..=source.len() {
        let expected: Vec<u16> = source[..byte_count]
            .iter()
            .copied()
            .map(u16::from)
            .collect();
        let query = rtl_utf8_to_unicode_n(&source[..byte_count], None);
        assert_eq!(
            query.bytes_out,
            expected.len() * 2,
            "UTF-8-to-Unicode sizing should count every byte through {byte_count}"
        );
        assert_eq!(
            query.status, SUCCESS,
            "UTF-8-to-Unicode sizing should succeed through {byte_count} ASCII bytes"
        );

        let mut output = vec![0x5555_u16; expected.len() + 1];
        let converted =
            rtl_utf8_to_unicode_n(&source[..byte_count], Some(&mut output[..expected.len()]));
        assert_eq!(
            converted.bytes_out,
            expected.len() * 2,
            "UTF-8-to-Unicode should emit every counted byte through {byte_count}"
        );
        assert_eq!(
            converted.status, SUCCESS,
            "UTF-8-to-Unicode should succeed through {byte_count} ASCII bytes"
        );
        assert_eq!(
            &output[..expected.len()],
            expected.as_slice(),
            "UTF-8-to-Unicode should preserve embedded and counted NULs"
        );
        assert_eq!(
            output[expected.len()],
            0x5555,
            "UTF-8-to-Unicode should leave the unit after its counted output untouched"
        );
    }
}

#[test]
fn ours_utf8_to_unicode_n_size_query_handles_incomplete_prefixes() {
    let source = [0x58, 0xC2, 0x80, 0xF0, 0x90, 0x80, 0x80, 0];
    let expected = [
        (0, 0, SUCCESS),
        (1, 1, SUCCESS),
        (2, 2, SOME_NOT_MAPPED),
        (3, 2, SUCCESS),
        (4, 3, SOME_NOT_MAPPED),
        (5, 3, SOME_NOT_MAPPED),
        (6, 3, SOME_NOT_MAPPED),
        (7, 4, SUCCESS),
        (8, 5, SUCCESS),
    ];

    for (input_bytes, output_units, expected_status) in expected {
        let query = rtl_utf8_to_unicode_n(&source[..input_bytes], None);
        assert_eq!(
            query.bytes_out,
            output_units * 2,
            "UTF-8 sizing should report the output for the first {input_bytes} bytes"
        );
        assert_eq!(
            query.status, expected_status,
            "UTF-8 sizing should report the status for the first {input_bytes} bytes"
        );
    }
}

#[test]
fn ours_utf8_to_unicode_n_preserves_partial_surrogate_and_buffer_status_precedence() {
    let source = [0x58, 0xC2, 0x80, 0xF0, 0x90, 0x80, 0x80, 0];
    let expected = [0x58_u16, 0x80, 0xD800, 0xDC00, 0];
    let units_written = [0, 1, 2, 3, 4, 5];

    for (capacity, &expected_units) in units_written.iter().enumerate() {
        let mut output = vec![0x5555_u16; capacity + 1];
        let converted = rtl_utf8_to_unicode_n(&source, Some(&mut output[..capacity]));
        let expected_status = if capacity == expected.len() {
            SUCCESS
        } else {
            BUFFER_TOO_SMALL
        };
        assert_eq!(
            converted.bytes_out,
            expected_units * 2,
            "UTF-8-to-Unicode should report the emitted units at capacity {capacity}"
        );
        assert_eq!(
            converted.status, expected_status,
            "UTF-8-to-Unicode should report truncation at capacity {capacity}"
        );
        assert_eq!(
            &output[..expected_units],
            &expected[..expected_units],
            "UTF-8-to-Unicode should preserve the emitted prefix at capacity {capacity}"
        );
        assert!(
            output[expected_units..].iter().all(|unit| *unit == 0x5555),
            "UTF-8-to-Unicode should leave units after the converted prefix untouched"
        );
    }

    let malformed = [0xFF, 0x61];
    let mut output = [0_u16; 1];
    let converted = rtl_utf8_to_unicode_n(&malformed, Some(&mut output));
    assert_eq!(
        converted.bytes_out, 2,
        "UTF-8-to-Unicode should report the one replacement unit that fit"
    );
    assert_eq!(
        converted.status, BUFFER_TOO_SMALL,
        "buffer exhaustion should take precedence over an earlier malformed byte"
    );
    assert_eq!(
        output[0], 0xFFFD,
        "UTF-8-to-Unicode should replace an invalid leading byte"
    );
}

#[test]
fn ours_utf8_status_maps_to_ntstatus() {
    let statuses = [
        (SUCCESS, STATUS_SUCCESS),
        (SOME_NOT_MAPPED, STATUS_SOME_NOT_MAPPED),
        (BUFFER_TOO_SMALL, STATUS_BUFFER_TOO_SMALL),
    ];

    for (status, expected) in statuses {
        assert_eq!(
            status.status(),
            expected,
            "each UTF-8 conversion status should map to its NTSTATUS code"
        );
    }
}
