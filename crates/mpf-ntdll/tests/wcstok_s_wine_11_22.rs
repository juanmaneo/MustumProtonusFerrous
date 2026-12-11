//! Conformance tests for Wine 11.22's wide `wcstok_s` behavior in
//! `dlls/ntdll/wcstring.c`.

use mpf_ntdll::string::wcstok_s;

fn unit(byte: u8) -> u16 {
    u16::from(byte)
}

#[test]
fn wcstok_s_matches_wine_11_22_for_utf16_tokens_and_nul_terminated_delimiters() {
    let mut input = [
        unit(b'|'),
        unit(b'|'),
        0x03bb,
        0x03b2,
        unit(b';'),
        unit(b';'),
        unit(b'x'),
        0,
        unit(b'!'),
    ];
    let delimiters = [unit(b'|'), unit(b';'), 0, unit(b'!')];
    let mut context = Some(0);

    assert_eq!(
        wcstok_s(&mut input, Some(&delimiters), &mut context),
        Some(2),
        "leading separators should be skipped before the first UTF-16 token"
    );
    assert_eq!(
        context,
        Some(5),
        "the context should follow the replaced separator"
    );
    assert_eq!(
        input[4], 0,
        "the first separator after a token should be replaced with NUL"
    );
    assert_eq!(
        &input[2..4],
        &[0x03bb, 0x03b2],
        "wide token contents should be preserved as raw UTF-16 code units"
    );

    assert_eq!(
        wcstok_s(&mut input, Some(&delimiters), &mut context),
        Some(6),
        "repeated separators should be skipped before the next token"
    );
    assert_eq!(
        context,
        Some(7),
        "a token ending at NUL should leave context at NUL"
    );
    assert_eq!(
        input[8],
        unit(b'!'),
        "units after the input NUL should be ignored"
    );
    assert_eq!(
        wcstok_s(&mut input, Some(&delimiters), &mut context),
        None,
        "tokenization should stop at the input NUL"
    );
    assert_eq!(
        context,
        Some(7),
        "an exhausted scan should keep its NUL position"
    );
}

#[test]
fn wcstok_s_handles_missing_arguments_without_mutating_state() {
    let mut input = [unit(b'a'), unit(b','), unit(b'b'), 0];
    let original = input;
    let mut context = Some(0);

    assert_eq!(
        wcstok_s(&mut input, None, &mut context),
        None,
        "Wine returns no token when the delimiter pointer is missing"
    );
    assert_eq!(
        input, original,
        "a missing delimiter should not mutate the buffer"
    );
    assert_eq!(
        context,
        Some(0),
        "a missing delimiter should not advance context"
    );

    let mut missing_context = None;
    assert_eq!(
        wcstok_s(&mut input, Some(&[unit(b',')]), &mut missing_context),
        None,
        "a missing continuation state should return no token"
    );
    assert_eq!(
        input, original,
        "a missing context should not mutate the buffer"
    );
    assert_eq!(
        missing_context, None,
        "a missing context should remain absent"
    );
}

#[test]
fn wcstok_s_handles_empty_delimiters_and_slice_end_without_a_nul() {
    let mut input = [unit(b'a'), 0x03bb, unit(b'b')];
    let mut context = Some(0);

    assert_eq!(
        wcstok_s(&mut input, Some(&[]), &mut context),
        Some(0),
        "an empty delimiter set should return the entire remaining slice"
    );
    assert_eq!(
        context,
        Some(input.len()),
        "an unterminated token should advance to slice end"
    );
    assert_eq!(
        wcstok_s(&mut input, Some(&[]), &mut context),
        None,
        "slice end should act as the terminating NUL"
    );
    assert_eq!(
        context,
        Some(input.len()),
        "an exhausted slice should retain its end position"
    );

    let mut out_of_range_input = [unit(b'x'), 0];
    let mut out_of_range_context = Some(usize::MAX);
    assert_eq!(
        wcstok_s(
            &mut out_of_range_input,
            Some(&[unit(b',')]),
            &mut out_of_range_context
        ),
        None,
        "an out-of-range context should safely behave like an already-ended scan"
    );
    assert_eq!(out_of_range_context, Some(usize::MAX));
}
