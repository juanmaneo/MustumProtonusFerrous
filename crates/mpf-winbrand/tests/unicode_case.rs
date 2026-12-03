//! Case folding of environment names through the public API. Expectations marked "oracle" come
//! from `RtlUpcaseUnicodeChar` in Wine 11.22, run under `wine` (`target/winbrand-probe/probe.c`).

use mpf_winbrand::{expand_environment_strings, find_environment_variable, STATUS_SUCCESS};

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn find_matches_latin1_and_greek_names_case_insensitively() {
    let block = units("\u{c9}T\u{c9}=summer\0\u{3a3}=sigma\0");
    assert_eq!(
        find_environment_variable(&block, &units("\u{e9}t\u{e9}")),
        Some(&units("summer")[..]),
        "a Latin-1 name should match its uppercase form"
    );
    assert_eq!(
        find_environment_variable(&block, &units("\u{3c3}")),
        Some(&units("sigma")[..]),
        "a Greek name should match its uppercase form"
    );
}

#[test]
fn find_leaves_multi_char_uppercase_unfolded() {
    // Oracle: U+00DF upcases to itself in Wine, so it does not match "SS".
    let block = units("SS=x\0");
    assert_eq!(
        find_environment_variable(&block, &units("\u{df}")),
        None,
        "sharp s must not fold to SS"
    );
}

#[test]
fn find_does_not_fold_long_s_to_s() {
    // Oracle: RtlUpcaseUnicodeChar(U+017F) == U+017F, although Rust maps it to 'S'.
    let block = units("S=x\0");
    assert_eq!(
        find_environment_variable(&block, &units("\u{17f}")),
        None,
        "long s must not fold to S"
    );
}

#[test]
fn find_does_not_fold_dotless_i_to_i() {
    // Oracle: RtlUpcaseUnicodeChar(U+0131) == U+0131, although Rust maps it to 'I'.
    let block = units("I=x\0");
    assert_eq!(
        find_environment_variable(&block, &units("\u{131}")),
        None,
        "dotless i must not fold to I"
    );
}

#[test]
fn find_does_not_fold_final_sigma_to_capital_sigma() {
    // Oracle: RtlUpcaseUnicodeChar(U+03C2) == U+03C2, although Rust maps it to U+03A3.
    let block = units("\u{3a3}=x\0");
    assert_eq!(
        find_environment_variable(&block, &units("\u{3c2}")),
        None,
        "final sigma must not fold to capital sigma"
    );
}

#[test]
fn find_folds_greek_iota_subscript_to_wines_uppercase() {
    // Oracle: RtlUpcaseUnicodeChar(U+1F80) == U+1F88, which Rust maps to two characters.
    let block = units("\u{1f88}=x\0");
    assert_eq!(
        find_environment_variable(&block, &units("\u{1f80}")),
        Some(&units("x")[..]),
        "U+1F80 should fold to U+1F88"
    );
}

#[test]
fn expand_uses_unicode_folded_lookup() {
    let env = units("\u{c9}=ok\0");
    let src = units("%\u{e9}%");
    let mut dst = vec![0u16; 3];
    let (status, len) = expand_environment_strings(&env, &src, &mut dst);
    assert_eq!((status, len), (STATUS_SUCCESS, 3));
    assert_eq!(dst, units("ok\0"));
}
