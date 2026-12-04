//! Source-derived checks for Wine 11.22 `dlls/bcp47langs/main.c`.
//!
//! The FIXME trace formats both parameters, then the function returns `S_OK`
//! without initializing the caller's `HSTRING` output slot.

use mpf_bcp47langs::{get_user_languages, S_OK};

#[test]
fn get_user_languages_returns_s_ok_and_preserves_the_output_slot() {
    let mut langs = Some(vec![u16::from(b'e'), u16::from(b'n'), 0]);
    let original = langs.clone();

    for delim in [0, u16::from(b','), u16::from(b';'), u16::MAX] {
        assert_eq!(
            get_user_languages(delim, Some(&mut langs)),
            S_OK,
            "GetUserLanguages with delimiter {delim:#x} should return S_OK"
        );
        assert_eq!(langs, original, "the FIXME stub must not write *langs");
    }
}

#[test]
fn get_user_languages_also_ignores_a_null_output_pointer() {
    assert_eq!(get_user_languages::<Option<Vec<u16>>>(u16::MAX, None), S_OK);
}
