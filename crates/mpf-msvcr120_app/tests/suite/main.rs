//! Public-API tests for `mpf-msvcr120_app`: its re-exports of `mpf-msvcr120` and `mpf-msvcrt`.
//!
//! `msvcr120_app.dll` has no sources of its own, so these tests check that each re-export reaches the
//! same implementation as the crate it forwards to.

use mpf_msvcr120_app::{
    _stricmp, _tolower, _toupper, _wtoi64, _wtoll, atoi, imaxdiv, llabs, lldiv, strcmp, towctrans,
    wcstoul, wctrans, wctype,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn own_code_reexports_match_mpf_msvcr120() {
    assert_eq!(_tolower(0x41), mpf_msvcr120::_tolower(0x41));
    assert_eq!(_toupper(0x61), mpf_msvcr120::_toupper(0x61));
    assert_eq!(
        _wtoi64(&wide("-42xyz")),
        mpf_msvcr120::_wtoi64(&wide("-42xyz"))
    );
    assert_eq!(_wtoll(&wide("99999999999999999999")), i64::MAX);
    assert_eq!(lldiv(7, 2), mpf_msvcr120::lldiv(7, 2));
    assert_eq!(imaxdiv(-7, 2), mpf_msvcr120::imaxdiv(-7, 2));
    assert_eq!(imaxdiv(7, 0), None);
    assert_eq!(
        wcstoul(&wide("4294967296"), 10).map(|parsed| parsed.overflow),
        Some(true)
    );
    assert_eq!(wctype(b"alnum"), 0x107);
    assert_eq!(wctype(b"alnum"), mpf_msvcr120::wctype(b"alnum"));
    assert_eq!(wctrans(b"tolower"), mpf_msvcr120::wctrans(b"tolower"));
    assert_eq!(
        towctrans(u16::from(b'T'), 2),
        mpf_msvcr120::towctrans(u16::from(b'T'), 2)
    );
}

#[test]
fn forwarded_reexports_match_mpf_msvcrt() {
    assert_eq!(strcmp(b"abc", b"abd"), mpf_msvcrt::strcmp(b"abc", b"abd"));
    assert!(strcmp(b"abc", b"abd") < 0);
    assert_eq!(
        _stricmp(b"ABC", b"abc"),
        mpf_msvcrt::stricmp(b"ABC", b"abc")
    );
    assert_eq!(atoi(b"-42"), mpf_msvcrt::atoi(b"-42"));
    assert_eq!(llabs(-5), mpf_msvcrt::math::abs64(-5));
}
