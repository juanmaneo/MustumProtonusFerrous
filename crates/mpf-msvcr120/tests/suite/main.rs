//! Public-API tests for `mpf-msvcr120`: its own-code ports and its re-exports of `mpf-msvcrt`.

use mpf_msvcr120::{
    _stricmp, _tolower, _toupper, _wtoi64, _wtoll, atoi, imaxdiv, llabs, lldiv, strcmp, towctrans,
    wcstoul, wctrans, wctype,
};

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
fn wtoi64_and_wtoll_parse_base_ten_and_saturate() {
    assert_eq!(_wtoi64(&wide("123")), 123);
    assert_eq!(_wtoi64(&wide("")), 0);
    assert_eq!(_wtoi64(&wide(" -42xyz")), -42);
    assert_eq!(_wtoi64(&wide("99999999999999999999")), i64::MAX);
    assert_eq!(_wtoll(&wide("-42xyz")), _wtoi64(&wide("-42xyz")));
    assert_eq!(_wtoll(&wide("99999999999999999999")), i64::MAX);
}

#[test]
fn lldiv_and_imaxdiv_return_quotient_and_remainder_or_none() {
    assert_eq!(lldiv(7, 2), Some((3, 1)));
    assert_eq!(lldiv(-7, 2), Some((-3, -1)));
    assert_eq!(lldiv(7, 0), None);
    assert_eq!(lldiv(i64::MIN, -1), None);
    assert_eq!(imaxdiv(7, 2), Some((3, 1)));
    assert_eq!(imaxdiv(7, 0), None);
}

#[test]
fn wcstoul_clamps_to_the_unsigned_long_range() {
    assert_eq!(parse_ul("4294967295", 10), Some((u32::MAX, 10, false)));
    assert_eq!(parse_ul("4294967296", 10), Some((u32::MAX, 10, true)));
    assert_eq!(parse_ul("-4294967295", 10), Some((1, 11, false)));
    assert_eq!(parse_ul("-4294967296", 10), Some((1, 11, true)));
    assert_eq!(parse_ul("-1", 10), Some((u32::MAX, 2, false)));
    assert_eq!(parse_ul("12abc", 10), Some((12, 2, false)));
    assert_eq!(parse_ul("ff", 16), Some((255, 2, false)));
    assert_eq!(parse_ul("12", 1), None);
}

#[test]
fn wctype_returns_the_class_mask_for_each_class_name() {
    assert_eq!(wctype(b"alnum"), 0x107);
    assert_eq!(wctype(b"alpha"), 0x103);
    assert_eq!(wctype(b"cntrl"), 0x020);
    assert_eq!(wctype(b"digit"), 0x004);
    assert_eq!(wctype(b"graph"), 0x117);
    assert_eq!(wctype(b"lower"), 0x002);
    assert_eq!(wctype(b"print"), 0x157);
    assert_eq!(wctype(b"punct"), 0x010);
    assert_eq!(wctype(b"space"), 0x008);
    assert_eq!(wctype(b"upper"), 0x001);
    assert_eq!(wctype(b"xdigit"), 0x080);
}

#[test]
fn wctype_is_case_sensitive_and_stops_at_nul() {
    assert_eq!(wctype(b"ALNUM"), 0);
    assert_eq!(wctype(b"Alnum"), 0);
    assert_eq!(wctype(b""), 0);
    assert_eq!(wctype(b"alnum\0junk"), 0x107);
}

#[test]
fn wctrans_maps_the_two_case_names_to_categories() {
    assert_eq!(wctrans(b"tolower"), 2);
    assert_eq!(wctrans(b"toupper"), 1);
    assert_eq!(wctrans(b"toLower"), 0);
    assert_eq!(wctrans(b""), 0);
}

#[test]
fn towctrans_maps_ascii_letters_by_category() {
    assert_eq!(towctrans(u16::from(b't'), 2), u16::from(b't'));
    assert_eq!(towctrans(u16::from(b'T'), 2), u16::from(b't'));
    assert_eq!(towctrans(u16::from(b'T'), 0), u16::from(b't'));
    assert_eq!(towctrans(u16::from(b'T'), 3), u16::from(b't'));
    assert_eq!(towctrans(u16::from(b't'), 1), u16::from(b'T'));
    assert_eq!(towctrans(u16::from(b'T'), 1), u16::from(b'T'));
}

#[test]
fn towctrans_leaves_the_bytes_around_the_letter_ranges_unchanged() {
    for c in *b"@[`{0" {
        for category in [1, 2] {
            assert_eq!(towctrans(u16::from(c), category), u16::from(c));
        }
    }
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
