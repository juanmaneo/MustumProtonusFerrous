//! Source-derived conformance checks for Wine 11.22
//! `dlls/bcp47langs/main.c::GetFontFallbackLanguageList`.
//!
//! These pin the implemented C body's buffer validation, `wcslen` sizing,
//! locale fallback, and all-or-nothing copy behavior.

use mpf_bcp47langs::{
    get_font_fallback_language_list, get_font_fallback_language_list_with_locale, E_FAIL,
    E_INVALIDARG, E_NOT_SUFFICIENT_BUFFER, S_OK,
};

const FILL: u16 = 0xcccc;
const UNTOUCHED: usize = 0xdead_beef;

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

#[test]
fn copies_through_the_first_nul_and_counts_the_terminator() {
    let lang = wide("en\0-US");
    let mut buffer = [FILL; 8];
    let mut required = UNTOUCHED;

    assert_eq!(
        get_font_fallback_language_list(&lang, Some(&mut buffer), &mut required),
        S_OK
    );
    assert_eq!(required, 3);
    assert_eq!(
        buffer,
        [
            u16::from(b'e'),
            u16::from(b'n'),
            0,
            FILL,
            FILL,
            FILL,
            FILL,
            FILL
        ]
    );
}

#[test]
fn insufficient_buffer_reports_size_without_partial_copy() {
    let lang = wide("zh-Hant-TW");
    let mut buffer = [FILL; 10];
    let mut required = UNTOUCHED;

    assert_eq!(
        get_font_fallback_language_list(&lang, Some(&mut buffer), &mut required),
        E_NOT_SUFFICIENT_BUFFER
    );
    assert_eq!(required, 11);
    assert_eq!(buffer, [FILL; 10]);
}

#[test]
fn null_language_copies_the_injected_default_locale_or_fails_untouched() {
    let locale = wide("fr-CA");
    let mut buffer = [FILL; 8];
    let mut required = UNTOUCHED;

    assert_eq!(
        get_font_fallback_language_list_with_locale(
            None,
            Some(&locale),
            Some(&mut buffer),
            &mut required,
        ),
        S_OK
    );
    assert_eq!(required, 6);
    assert_eq!(
        &buffer[..6],
        &[
            u16::from(b'f'),
            u16::from(b'r'),
            u16::from(b'-'),
            u16::from(b'C'),
            u16::from(b'A'),
            0,
        ]
    );

    buffer.fill(FILL);
    required = UNTOUCHED;
    assert_eq!(
        get_font_fallback_language_list_with_locale(None, None, Some(&mut buffer), &mut required),
        E_FAIL
    );
    assert_eq!(required, UNTOUCHED);
    assert_eq!(buffer, [FILL; 8]);
}

#[test]
fn buffer_validation_precedes_default_locale_lookup() {
    let mut required = UNTOUCHED;

    assert_eq!(
        get_font_fallback_language_list_with_locale(None, None, None, &mut required),
        E_INVALIDARG
    );
    assert_eq!(required, UNTOUCHED);

    assert_eq!(
        get_font_fallback_language_list_with_locale(None, None, Some(&mut []), &mut required),
        E_INVALIDARG
    );
    assert_eq!(required, UNTOUCHED);
}
