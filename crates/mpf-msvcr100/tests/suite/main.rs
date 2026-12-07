//! Public-API tests for `mpf-msvcr100`: its own-code ports and its re-exports of `mpf-msvcrt`.

use mpf_msvcr100::{_stricmp, _tolower, _toupper, _wtoi64, atoi, llabs, lldiv, strcmp, wcstoul};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `(value, end, overflow)` of `wcstoul`, or `None` for an invalid base.
fn parse_ul(text: &str, base: u32) -> Option<(u32, usize, bool)> {
    wcstoul(&wide(text), base).map(|parsed| (parsed.value, parsed.end, parsed.overflow))
}

#[test]
fn tolower_and_toupper_shift_by_the_ascii_case_offset() {
    assert_eq!(_tolower(0x41), 0x61);
    assert_eq!(_toupper(0x61), 0x41);
    // Wine does not range-check these, so out-of-range input wraps instead of overflowing.
    assert_eq!(_tolower(i32::MAX), i32::MIN + 31);
    assert_eq!(_toupper(i32::MIN), i32::MAX - 31);
}

#[test]
fn wtoi64_parses_base_ten_and_saturates() {
    assert_eq!(_wtoi64(&wide("123")), 123);
    assert_eq!(_wtoi64(&wide("")), 0);
    assert_eq!(_wtoi64(&wide(" -42xyz")), -42);
    assert_eq!(_wtoi64(&wide("99999999999999999999")), i64::MAX);
}

#[test]
fn lldiv_returns_quotient_and_remainder_or_none() {
    assert_eq!(lldiv(7, 2), Some((3, 1)));
    assert_eq!(lldiv(-7, 2), Some((-3, -1)));
    assert_eq!(lldiv(7, 0), None);
    assert_eq!(lldiv(i64::MIN, -1), None);
}

#[test]
fn wcstoul_clamps_to_the_unsigned_long_range() {
    assert_eq!(parse_ul("4294967295", 10), Some((u32::MAX, 10, false)));
    assert_eq!(parse_ul("4294967296", 10), Some((u32::MAX, 10, true)));
    assert_eq!(parse_ul("-4294967295", 10), Some((1, 11, false)));
    assert_eq!(parse_ul("-4294967296", 10), Some((1, 11, true)));
    assert_eq!(parse_ul("-1", 10), Some((u32::MAX, 2, false)));
}

#[test]
fn wcstoul_stops_at_the_first_invalid_digit_and_honours_the_base() {
    assert_eq!(parse_ul("12abc", 10), Some((12, 2, false)));
    assert_eq!(parse_ul("ff", 16), Some((255, 2, false)));
    assert_eq!(parse_ul("12", 1), None);
}

#[test]
fn reexports_resolve_to_the_mpf_msvcrt_implementation() {
    assert_eq!(strcmp(b"abc", b"abd"), mpf_msvcrt::strcmp(b"abc", b"abd"));
    assert!(strcmp(b"abc", b"abd") < 0);
    assert_eq!(
        _stricmp(b"ABC", b"abc"),
        mpf_msvcrt::stricmp(b"ABC", b"abc")
    );
    assert_eq!(atoi(b"-42"), mpf_msvcrt::atoi(b"-42"));
    assert_eq!(llabs(-5), mpf_msvcrt::math::abs64(-5));
}
