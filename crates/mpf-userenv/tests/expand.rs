//! `ExpandEnvironmentStringsForUserW` returns kernelbase's expansion length as a BOOL.

use mpf_userenv::expand_environment_strings_for_user;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn env() -> Vec<u16> {
    let mut block = wide("Abc=1\0LONG=value\0");
    block.push(0);
    block
}

fn run(src: &str, capacity: usize) -> (String, usize, bool) {
    let out = expand_environment_strings_for_user(&env(), &wide(src), capacity);
    (
        String::from_utf16_lossy(&out.text),
        out.required,
        out.complete,
    )
}

#[test]
fn expands_known_variable_case_insensitively() {
    assert_eq!(
        run("x%aBC%y", 16),
        ("x1y".into(), 4, true),
        "length includes NUL"
    );
}

#[test]
fn unknown_and_unfinished_variables_stay_literal() {
    assert_eq!(run("%NO%", 16), ("%NO%".into(), 5, true), "unknown kept");
    assert_eq!(run("a%b", 16), ("a%b".into(), 4, true), "unfinished kept");
}

#[test]
fn exact_buffer_succeeds() {
    assert_eq!(run("%LONG%", 6), ("value".into(), 6, true), "fits with NUL");
}

#[test]
fn short_buffer_reports_required_length_and_incomplete() {
    let (text, required, complete) = run("%LONG%", 5);
    assert_eq!(required, 6, "required length is still nonzero");
    assert!(!complete, "buffer too small");
    assert!(text.is_empty(), "variable that does not fit is not copied");
}

#[test]
fn zero_capacity_queries_length() {
    assert_eq!(run("%LONG%!", 0), (String::new(), 7, false), "length query");
}

#[test]
fn source_stops_at_nul() {
    assert_eq!(
        run("a\0ignored", 16),
        ("a".into(), 2, true),
        "source is NUL terminated"
    );
}

#[test]
fn source_length_is_limited_by_unicode_string() {
    let source = "a".repeat(32768);
    let out = expand_environment_strings_for_user(&env(), &wide(&source), 32767);
    assert_eq!(
        out.required, 32767,
        "RtlInitUnicodeString caps the source at 32766 characters"
    );
    assert!(out.complete, "the capped source fits with its terminator");
}

#[test]
fn empty_source_needs_one_character() {
    assert_eq!(run("", 1), (String::new(), 1, true), "only the NUL");
}
