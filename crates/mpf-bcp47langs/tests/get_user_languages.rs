//! `GetUserLanguages` from `dlls/bcp47langs/main.c`: a FIXME stub that returns `S_OK`.
//! Wine never reads the delimiter and never writes `*langs`, so the port has no output.

use mpf_bcp47langs::{get_user_languages, S_OK};

#[test]
fn get_user_languages_returns_s_ok_for_any_delimiter() {
    for delim in [0, u16::from(b','), u16::from(b';'), u16::MAX] {
        assert_eq!(
            get_user_languages(delim),
            S_OK,
            "GetUserLanguages with delimiter {delim:#x} should return S_OK"
        );
    }
}
