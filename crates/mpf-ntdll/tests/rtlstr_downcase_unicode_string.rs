//! Public integration coverage for Wine's `RtlDowncaseUnicodeString`.

use mpf_ntdll::ntstatus::{STATUS_ACCESS_VIOLATION, STATUS_BUFFER_OVERFLOW};
use mpf_ntdll::rtlstr::{rtl_downcase_unicode_string, RtlStrError, UnicodeString};

fn counted(units: &[u16], length: u16, maximum_length: u16) -> UnicodeString {
    UnicodeString {
        length,
        maximum_length,
        buffer: Some(units.to_vec()),
    }
}

#[test]
fn downcases_wine_ascii_latin1_and_greek_units_in_both_modes() {
    // Wine 11.22's test_RtlDowncaseUnicodeString checks these alphabetic
    // ranges, and its implementation keeps surrogate units unchanged. U+0130
    // stays unchanged because its lowercase form expands to multiple scalars.
    let source = counted(&[0x0041, 0x00C9, 0x0391, 0x0130, 0xD83D, 0xDE00], 12, 14);
    let expected = [0x0061, 0x00E9, 0x03B1, 0x0130, 0xD83D, 0xDE00];
    let expected_fixed = [0x0061, 0x00E9, 0x03B1, 0x0130, 0xD83D, 0xDE00, 0xCCCC];

    let mut fixed = counted(&[0xCCCC; 7], 0, 16);
    rtl_downcase_unicode_string(&mut fixed, &source, false).unwrap();
    assert_eq!(fixed.length, 12);
    assert_eq!(fixed.maximum_length, 16);
    assert_eq!(fixed.buffer.as_deref(), Some(expected_fixed.as_slice()));

    let mut allocated = counted(&[0xAAAA], 2, 2);
    rtl_downcase_unicode_string(&mut allocated, &source, true).unwrap();
    assert_eq!(allocated.length, 12);
    assert_eq!(allocated.maximum_length, 12);
    assert_eq!(allocated.buffer.as_deref(), Some(expected.as_slice()));
}

#[test]
fn downcase_preserves_odd_counted_byte_length_and_does_not_append_a_nul() {
    let source = counted(&[0x0041], 3, 3);
    let mut destination = counted(&[0xCCCC, 0xDDDD], 0, 3);

    rtl_downcase_unicode_string(&mut destination, &source, false).unwrap();

    assert_eq!(destination.length, 3);
    assert_eq!(destination.maximum_length, 3);
    assert_eq!(destination.buffer.as_deref(), Some(&[0x0061, 0xDDDD][..]));
}

#[test]
fn downcase_short_buffers_and_unbacked_counted_units_return_errors_without_writes() {
    let source = counted(&[0x0041, 0x0042], 4, 4);
    let mut short = counted(&[0xCCCC, 0xDDDD], 2, 2);
    let before_short = short.clone();

    assert_eq!(
        rtl_downcase_unicode_string(&mut short, &source, false),
        Err(RtlStrError::BufferOverflow)
    );
    assert_eq!(RtlStrError::BufferOverflow.status(), STATUS_BUFFER_OVERFLOW);
    assert_eq!(
        short, before_short,
        "buffer overflow must leave output unchanged"
    );

    let mut missing_storage = UnicodeString {
        length: 4,
        maximum_length: 4,
        buffer: None,
    };
    assert_eq!(
        rtl_downcase_unicode_string(&mut missing_storage, &source, false),
        Err(RtlStrError::AccessViolation)
    );
    assert_eq!(
        RtlStrError::AccessViolation.status(),
        STATUS_ACCESS_VIOLATION
    );
    assert_eq!(missing_storage.length, 4);
    assert_eq!(missing_storage.buffer, None);

    let unbacked_source = UnicodeString {
        length: 2,
        maximum_length: 2,
        buffer: None,
    };
    let mut destination = counted(&[0xCCCC], 0, 2);
    let before_destination = destination.clone();
    assert_eq!(
        rtl_downcase_unicode_string(&mut destination, &unbacked_source, false),
        Err(RtlStrError::AccessViolation)
    );
    assert_eq!(destination, before_destination);
}
