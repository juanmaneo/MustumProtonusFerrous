//! Integration tests for `mpf_ntdll::env`.
//!
//! Ported from Wine's `dlls/ntdll/tests/env.c`. Each Wine test function has
//! one test here, named after it in snake case. Wine's `testQuery` runs the
//! same table through `RtlQueryEnvironmentVariable_U` and through
//! `RtlQueryEnvironmentVariable`, so it is split into two tests.
//!
//! # Skipped Wine cases
//! - `test_process_params`: builds process parameters in the process heap and
//!   needs the PEB, which this crate does not model.
//! - `test_RtlSetCurrentEnvironment`: needs the live PEB, the heap size of the
//!   process environment, and kernel32's `SetEnvironmentVariableA` and
//!   `GetEnvironmentVariableA`.
//!
//! Wine's `RtlMultiByteToUnicodeN` and `GetProcAddress` calls become plain
//! `&str` to UTF-16 conversions, and the process environment becomes an
//! [`Environment`] built in the test.

use mpf_ntdll::env::{block_length, EnvError, Environment};
use mpf_ntdll::ntstatus::{
    NtStatus, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_PARAMETER, STATUS_INVALID_PARAMETER_1,
    STATUS_NO_MEMORY, STATUS_SUCCESS, STATUS_VARIABLE_NOT_FOUND,
};

/// Fills the output area so that a write past the end of the output is seen.
const SENTINEL: u16 = b'@' as u16;
const PREFIX: &str = "abcdefghijklmnopqrstuv";
const BUF_LEN: usize = 256;

type QueryFn = fn(&Environment, &[u16], &mut [u16]) -> Result<usize, EnvError>;
type ExpandFn = fn(&Environment, &[u16], &mut [u16]) -> Result<usize, EnvError>;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Builds a block from `entries`, each followed by NUL, then the final NUL.
fn block_from(entries: &[&str]) -> Vec<u16> {
    let mut block = Vec::new();
    for entry in entries {
        block.extend(wide(entry));
        block.push(0);
    }
    block.push(0);
    block
}

/// Wine's `small_env` fixture. The `g` value is 250 `a` units.
fn small_env() -> Environment {
    let g_entry = format!("g={}", "a".repeat(250));
    let block = block_from(&[
        "foo=toto",
        "fo=titi",
        "fooo=tutu",
        "sr=an=ouo",
        g_entry.as_str(),
        "=oOH=III",
        "nul=",
    ]);
    Environment::from_units(&block).expect("fixture is a well-formed block")
}

fn set_env_var(env: &mut Environment, name: &str, value: Option<&str>) -> Result<(), EnvError> {
    env.set_variable(&wide(name), value.map(wide).as_deref())
}

/// The NTSTATUS for a result, as ntdll reports it.
fn status_of<T>(result: &Result<T, EnvError>) -> NtStatus {
    match result {
        Ok(_) => STATUS_SUCCESS,
        Err(error) => error.status(),
    }
}

/// The result of an expansion that writes `total` units into a `count`-unit
/// buffer. Wine reports success exactly when the output and its NUL fit.
fn expected_expansion(count: usize, total: usize) -> Result<usize, EnvError> {
    if count >= total {
        Ok(total)
    } else {
        Err(EnvError::BufferTooSmall { required: total })
    }
}

/// The text before the first NUL, or the whole slice if it has no NUL.
fn text_before_nul(buf: &[u16]) -> &[u16] {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    &buf[..end]
}

/// Checks a variable value through the query function, as Wine's
/// `query_env_var_` helper does with a 9-unit buffer.
fn query_env_var(env: &Environment, name: &str, expected: Option<&str>) {
    let mut buf = [SENTINEL; 9];
    let result = env.query_variable_unicode(&wide(name), &mut buf);
    match expected {
        Some(value) => {
            let units = wide(value);
            assert_eq!(result, Ok(units.len()), "length of '{name}'");
            assert_eq!(
                buf.get(..units.len()),
                Some(units.as_slice()),
                "value of '{name}'"
            );
            assert_eq!(buf.get(units.len()), Some(&0), "NUL after '{name}'");
        }
        None => assert_eq!(
            result,
            Err(EnvError::VariableNotFound),
            "'{name}' should be undefined"
        ),
    }
}

struct QueryCase<'a> {
    var: &'a str,
    len: usize,
    status: NtStatus,
    value: Option<&'a str>,
    /// A second status that Wine also accepts for this row.
    alt: Option<NtStatus>,
}

fn query_cases(g_value: &str) -> Vec<QueryCase<'_>> {
    vec![
        QueryCase {
            var: "foo",
            len: 256,
            status: STATUS_SUCCESS,
            value: Some("toto"),
            alt: None,
        },
        QueryCase {
            var: "FoO",
            len: 256,
            status: STATUS_SUCCESS,
            value: Some("toto"),
            alt: None,
        },
        QueryCase {
            var: "foo=",
            len: 256,
            status: STATUS_VARIABLE_NOT_FOUND,
            value: None,
            alt: None,
        },
        QueryCase {
            var: "foo ",
            len: 256,
            status: STATUS_VARIABLE_NOT_FOUND,
            value: None,
            alt: None,
        },
        QueryCase {
            var: "foo",
            len: 1,
            status: STATUS_BUFFER_TOO_SMALL,
            value: Some("toto"),
            alt: None,
        },
        QueryCase {
            var: "foo",
            len: 3,
            status: STATUS_BUFFER_TOO_SMALL,
            value: Some("toto"),
            alt: None,
        },
        QueryCase {
            var: "foo",
            len: 4,
            status: STATUS_SUCCESS,
            value: Some("toto"),
            alt: Some(STATUS_BUFFER_TOO_SMALL),
        },
        QueryCase {
            var: "foo",
            len: 5,
            status: STATUS_SUCCESS,
            value: Some("toto"),
            alt: None,
        },
        QueryCase {
            var: "fooo",
            len: 256,
            status: STATUS_SUCCESS,
            value: Some("tutu"),
            alt: None,
        },
        QueryCase {
            var: "f",
            len: 256,
            status: STATUS_VARIABLE_NOT_FOUND,
            value: None,
            alt: None,
        },
        QueryCase {
            var: "g",
            len: 256,
            status: STATUS_SUCCESS,
            value: Some(g_value),
            alt: None,
        },
        QueryCase {
            var: "sr=an",
            len: 256,
            status: STATUS_SUCCESS,
            value: Some("ouo"),
            alt: Some(STATUS_VARIABLE_NOT_FOUND),
        },
        QueryCase {
            var: "sr",
            len: 256,
            status: STATUS_SUCCESS,
            value: Some("an=ouo"),
            alt: None,
        },
        QueryCase {
            var: "=oOH",
            len: 256,
            status: STATUS_SUCCESS,
            value: Some("III"),
            alt: None,
        },
        QueryCase {
            var: "",
            len: 256,
            status: STATUS_VARIABLE_NOT_FOUND,
            value: None,
            alt: None,
        },
        QueryCase {
            var: "nul",
            len: 256,
            status: STATUS_SUCCESS,
            value: Some(""),
            alt: None,
        },
    ]
}

/// Runs Wine's query table through one query function. `extra` is added to the
/// value length in a buffer-too-small result: 0 for the `_U` form, which reports
/// the value length, and 1 for the counted form, which also reports the NUL.
fn check_query(env: &Environment, cases: &[QueryCase<'_>], query: QueryFn, extra: usize) {
    for case in cases {
        let mut buf = vec![SENTINEL; case.len + 1];
        let (room, guard) = buf.split_at_mut(case.len);
        let outcome = query(env, &wide(case.var), room);
        let status = status_of(&outcome);
        assert!(
            status == case.status || case.alt == Some(status),
            "'{}' with length {}: expected {:#x}, got {:#x}",
            case.var,
            case.len,
            case.status,
            status
        );
        assert_eq!(
            guard.first(),
            Some(&SENTINEL),
            "'{}' wrote past the buffer",
            case.var
        );

        // Wine checks the value only when the primary status comes back.
        if status != case.status {
            continue;
        }
        let Some(text) = case.value else {
            continue;
        };
        let units = wide(text);
        match status {
            STATUS_SUCCESS => {
                assert_eq!(outcome, Ok(units.len()), "length of '{}'", case.var);
                assert_eq!(
                    room.get(..units.len()),
                    Some(units.as_slice()),
                    "value of '{}'",
                    case.var
                );
            }
            STATUS_BUFFER_TOO_SMALL => assert_eq!(
                outcome,
                Err(EnvError::BufferTooSmall {
                    required: units.len() + extra
                }),
                "required length of '{}'",
                case.var
            ),
            _ => {}
        }
    }
}

#[test]
fn test_query_unicode() {
    let g_value = "a".repeat(250);
    check_query(
        &small_env(),
        &query_cases(&g_value),
        Environment::query_variable_unicode,
        0,
    );
}

#[test]
fn query_unicode_wraps_long_value_lengths_but_counted_query_does_not() {
    // Wine 11.22 env.c narrows wcslen(var) * sizeof(WCHAR) to USHORT.
    // These extend testQuery's exact-fit and returned-length checks across
    // that boundary, including a second wrap.
    let boundaries = [
        (32_767, 32_767),
        (32_768, 0),
        (32_769, 1),
        (65_535, 32_767),
        (65_536, 0),
    ];
    let variable_name = wide("LONG");
    for (value_length, reported_length) in boundaries {
        let value_units = vec![u16::from(b'v'); value_length];
        let mut block_units = wide("LONG=");
        block_units.extend_from_slice(&value_units);
        block_units.extend_from_slice(&[0, 0]);
        let environment =
            Environment::from_units(&block_units).expect("the long value block is terminated");

        let mut unicode_output = vec![SENTINEL; reported_length + 1];
        assert_eq!(
            environment.query_variable_unicode(
                &variable_name,
                &mut unicode_output[..reported_length]
            ),
            Ok(reported_length),
            "the Unicode length should wrap before checking an exact-fit buffer for {value_length} units"
        );
        assert_eq!(
            &unicode_output[..reported_length],
            &value_units[..reported_length],
            "an exact-fit Unicode query should copy only the reported prefix for {value_length} units"
        );
        assert_eq!(
            unicode_output[reported_length], SENTINEL,
            "an exact-fit Unicode query must not write outside its buffer, even at a zero-length wrap"
        );

        let mut counted_output = vec![SENTINEL; value_length + 2];
        assert_eq!(
            environment.query_variable(&variable_name, &mut counted_output[..value_length + 1]),
            Ok(value_length),
            "the counted query should retain the full {value_length}-unit length"
        );
        assert_eq!(
            &counted_output[..value_length],
            value_units.as_slice(),
            "the counted query should copy the entire long value"
        );
        assert_eq!(
            &counted_output[value_length..],
            &[0, SENTINEL],
            "the counted query should terminate the full value without writing past its buffer"
        );
    }
}

#[test]
fn query_unicode_uses_wrapped_length_for_errors_and_copy_limits() {
    let mut block_units = wide("LONG=head");
    block_units.resize(5 + 32_771, u16::from(b'v'));
    block_units.extend_from_slice(&[0, 0]);
    let environment =
        Environment::from_units(&block_units).expect("the long value block is terminated");
    let variable_name = wide("LONG");
    let cases = [
        (0, Err(EnvError::BufferTooSmall { required: 3 }), ""),
        (1, Err(EnvError::BufferTooSmall { required: 3 }), ""),
        (2, Err(EnvError::BufferTooSmall { required: 3 }), ""),
        (3, Ok(3), "hea"),
        (4, Ok(3), "head"),
        (5, Ok(3), "head"),
    ];
    for (capacity, expected_result, expected_text) in cases {
        let mut unicode_output = [SENTINEL; 6];
        assert_eq!(
            environment.query_variable_unicode(&variable_name, &mut unicode_output[..capacity]),
            expected_result,
            "a {capacity}-unit Unicode buffer should be checked against the wrapped three-unit length"
        );
        let expected_units = wide(expected_text);
        assert_eq!(
            &unicode_output[..expected_units.len()],
            expected_units.as_slice(),
            "a successful Unicode query should copy the stored prefix, not synthesize a NUL"
        );
        assert!(
            unicode_output[expected_units.len()..]
                .iter()
                .all(|&unit| unit == SENTINEL),
            "a Unicode query must leave all units beyond its bounded copy unchanged at capacity {capacity}"
        );

        let mut counted_output = [SENTINEL; 6];
        assert_eq!(
            environment.query_variable(&variable_name, &mut counted_output[..capacity]),
            Err(EnvError::BufferTooSmall { required: 32_772 }),
            "the counted query should still require the full value plus its NUL at capacity {capacity}"
        );
        assert_eq!(
            counted_output, [SENTINEL; 6],
            "a failing counted query must not copy even a prefix of the long value"
        );
    }
}

#[test]
fn ours_query_unicode_matches_greek_case_insensitive_name() {
    let block = block_from(&["α=value"]);
    let env = Environment::from_units(&block).expect("Greek environment block is well-formed");
    query_env_var(&env, "Α", Some("value"));
}

#[test]
fn test_query_counted() {
    let g_value = "a".repeat(250);
    check_query(
        &small_env(),
        &query_cases(&g_value),
        Environment::query_variable,
        1,
    );
}

#[test]
fn test_expand() {
    let env = small_env();
    let rows = [
        ("hello%foo%world", "hellototoworld"),
        ("hello%=oOH%world", "helloIIIworld"),
        ("hello%foo", "hello%foo"),
        ("hello%bar%world", "hello%bar%world"),
    ];
    for (src, expected) in rows {
        let src_units = wide(src);
        let expected_units = wide(expected);
        let total = expected_units.len() + 1;

        assert_eq!(
            env.expand_strings_unicode(&src_units, &mut []),
            Err(EnvError::BufferTooSmall { required: total }),
            "probe length of '{src}'"
        );

        let mut full = vec![0u16; BUF_LEN];
        assert_eq!(
            env.expand_strings_unicode(&src_units, &mut full),
            Ok(total),
            "length of '{src}'"
        );
        assert_eq!(
            text_before_nul(&full),
            expected_units.as_slice(),
            "result of '{src}'"
        );

        let mut small = [0u16; 9];
        small[8] = u16::from(b'-');
        assert_eq!(
            env.expand_strings_unicode(&src_units, &mut small[..8]),
            Err(EnvError::BufferTooSmall { required: total }),
            "small buffer for '{src}'"
        );
        assert_eq!(small[8], u16::from(b'-'), "'{src}' wrote past the buffer");
    }
}

#[test]
fn expansion_leaves_a_terminator_when_a_variable_value_does_not_fit() {
    let mut environment = Environment::new();
    let variable_name = wide("TOKEN");
    let variable_value = wide("abc");
    environment
        .set_variable(&variable_name, Some(&variable_value))
        .expect("TOKEN should be stored in the environment");

    let source_units = wide("%TOKEN%");
    let mut output_units = [SENTINEL; 2];
    assert_eq!(
        environment.expand_strings(&source_units, &mut output_units),
        Err(EnvError::BufferTooSmall { required: 4 }),
        "the truncated expansion should report the value and final NUL length"
    );
    assert_eq!(
        output_units,
        [0, SENTINEL],
        "a too-small output should retain a NUL at its first available unit"
    );
}

#[test]
fn expansion_of_empty_source_writes_only_the_terminator_when_possible() {
    let environment = Environment::new();
    let mut output_units = [SENTINEL; 2];
    assert_eq!(
        environment.expand_strings(&[], &mut output_units),
        Ok(1),
        "an empty source expands to its terminating NUL"
    );
    assert_eq!(
        output_units,
        [0, SENTINEL],
        "the terminator should be written without changing later buffer units"
    );
    assert_eq!(
        environment.expand_strings(&[], &mut []),
        Err(EnvError::BufferTooSmall { required: 1 }),
        "an empty destination cannot hold the required terminator"
    );
}

#[test]
fn expansion_of_empty_variable_preserves_following_literal_text() {
    let mut environment = Environment::new();
    let variable_name = wide("EMPTY");
    let empty_value: [u16; 0] = [];
    environment
        .set_variable(&variable_name, Some(&empty_value))
        .expect("an empty variable value should be stored");

    let source_units = wide("%EMPTY%tail");
    let mut output_units = [SENTINEL; 5];
    assert_eq!(
        environment.expand_strings(&source_units, &mut output_units),
        Ok(5),
        "an empty variable contributes no text but still allows the literal suffix"
    );
    let expected_output = wide("tail\0");
    assert_eq!(
        output_units.as_slice(),
        expected_output.as_slice(),
        "the expanded suffix should be followed by exactly one NUL"
    );
}

#[test]
fn unicode_expansion_rejects_total_length_above_its_limit() {
    let environment = Environment::new();
    let within_limit_source = vec![u16::from(b'x'); 32_766];
    let mut within_limit_output = vec![SENTINEL; 32_767];
    assert_eq!(
        environment.expand_strings_unicode(&within_limit_source, &mut within_limit_output),
        Ok(32_767),
        "a total length equal to the Unicode string limit should succeed"
    );

    let over_limit_source = vec![u16::from(b'x'); 32_767];
    let mut over_limit_output = vec![SENTINEL; 32_768];
    assert_eq!(
        environment.expand_strings_unicode(&over_limit_source, &mut over_limit_output),
        Err(EnvError::BufferTooSmall { required: 32_768 }),
        "the Unicode form should reject a total length above its string limit"
    );
    assert_eq!(
        over_limit_output.last(),
        Some(&0),
        "the output should still include its terminator when it fits"
    );
    assert_eq!(
        environment.expand_strings(&over_limit_source, &mut over_limit_output),
        Ok(32_768),
        "the non-Unicode form should accept the same fully fitting output"
    );
}

/// Rows of Wine's `test_RtlExpandEnvironmentStrings` table: input, expected
/// buffer contents, buffer size, and expected total length. `TVAR` is `WINE`
/// and `TVAR2` is undefined.
const EXPAND_ROWS: &[(&str, &str, usize, usize)] = &[
    ("Long long value", "abcdefghijklmnopqrstuv", 0, 16),
    ("Long long value", "abcdefghijklmnopqrstuv", 1, 16),
    ("Long long value", "Lbcdefghijklmnopqrstuv", 2, 16),
    ("Long long value", "Locdefghijklmnopqrstuv", 3, 16),
    ("Long long value", "Long long valuopqrstuv", 15, 16),
    ("Long long value", "Long long value", 16, 16),
    ("Long long value", "Long long value", 17, 16),
    ("%TVAR% long long", "abcdefghijklmnopqrstuv", 0, 15),
    ("%TVAR% long long", "", 1, 15),
    ("%TVAR% long long", "", 2, 15),
    ("%TVAR% long long", "", 4, 15),
    ("%TVAR% long long", "WINE", 5, 15),
    ("%TVAR% long long", "WINE fghijklmnopqrstuv", 6, 15),
    ("%TVAR% long long", "WINE lghijklmnopqrstuv", 7, 15),
    ("%TVAR% long long", "WINE long long", 15, 15),
    ("%TVAR% long long", "WINE long long", 16, 15),
    ("%TVAR%%TVAR% long", "", 4, 14),
    ("%TVAR%%TVAR% long", "WINE", 5, 14),
    ("%TVAR%%TVAR% long", "WINE", 6, 14),
    ("%TVAR%%TVAR% long", "WINE", 8, 14),
    ("%TVAR%%TVAR% long", "WINEWINE", 9, 14),
    ("%TVAR%%TVAR% long", "WINEWINE jklmnopqrstuv", 10, 14),
    ("%TVAR%%TVAR% long", "WINEWINE long", 14, 14),
    ("%TVAR%%TVAR% long", "WINEWINE long", 15, 14),
    ("%TVAR% %TVAR% long", "WINE", 5, 15),
    ("%TVAR% %TVAR% long", "WINE ", 6, 15),
    ("%TVAR% %TVAR% long", "WINE ", 8, 15),
    ("%TVAR% %TVAR% long", "WINE ", 9, 15),
    ("%TVAR% %TVAR% long", "WINE WINE", 10, 15),
    ("%TVAR% %TVAR% long", "WINE WINE klmnopqrstuv", 11, 15),
    ("%TVAR% %TVAR% long", "WINE WINE llmnopqrstuv", 12, 15),
    ("%TVAR% %TVAR% long", "WINE WINE lonnopqrstuv", 14, 15),
    ("%TVAR% %TVAR% long", "WINE WINE long", 15, 15),
    ("%TVAR% %TVAR% long", "WINE WINE long", 16, 15),
    ("%TVAR2% long long", "abcdefghijklmnopqrstuv", 1, 18),
    ("%TVAR2% long long", "%bcdefghijklmnopqrstuv", 2, 18),
    ("%TVAR2% long long", "%TVdefghijklmnopqrstuv", 4, 18),
    ("%TVAR2% long long", "%TVAR2ghijklmnopqrstuv", 7, 18),
    ("%TVAR2% long long", "%TVAR2%hijklmnopqrstuv", 8, 18),
    ("%TVAR2% long long", "%TVAR2% ijklmnopqrstuv", 9, 18),
    ("%TVAR2% long long", "%TVAR2% ljklmnopqrstuv", 10, 18),
    ("%TVAR2% long long", "%TVAR2% long long", 18, 18),
    ("%TVAR2% long long", "%TVAR2% long long", 19, 18),
    ("%TVAR long long", "abcdefghijklmnopqrstuv", 1, 16),
    ("%TVAR long long", "%bcdefghijklmnopqrstuv", 2, 16),
    ("%TVAR long long", "%Tcdefghijklmnopqrstuv", 3, 16),
    ("%TVAR long long", "%TVAR long lonopqrstuv", 15, 16),
    ("%TVAR long long", "%TVAR long long", 16, 16),
    ("%TVAR long long", "%TVAR long long", 17, 16),
];

#[test]
fn test_rtl_expand_environment_strings() {
    let mut env = Environment::new();
    set_env_var(&mut env, "TVAR", Some("WINE")).expect("TVAR is a valid name");

    let expanders: [(&str, ExpandFn); 2] = [
        ("expand_strings", Environment::expand_strings),
        (
            "expand_strings_unicode",
            Environment::expand_strings_unicode,
        ),
    ];
    for (form, expand) in expanders {
        for (index, &(input, expected, count_in, expected_out)) in EXPAND_ROWS.iter().enumerate() {
            let src = wide(input);
            let mut buf = wide(PREFIX);
            buf.resize(BUF_LEN, 0);

            let result = expand(&env, &src, &mut buf[..count_in]);
            assert_eq!(
                result,
                expected_expansion(count_in, expected_out),
                "{form} row {index}: '{input}' into {count_in} units"
            );
            assert_eq!(
                text_before_nul(&buf),
                wide(expected).as_slice(),
                "{form} row {index}: contents for '{input}' into {count_in} units"
            );
        }
    }
}

#[test]
fn test_rtl_set_environment_variable() {
    let mut env = Environment::new();

    assert_eq!(set_env_var(&mut env, "cat", Some("dog")), Ok(()));
    query_env_var(&env, "cat", Some("dog"));

    assert_eq!(set_env_var(&mut env, "cat", Some("horse")), Ok(()));
    query_env_var(&env, "cat", Some("horse"));

    assert_eq!(set_env_var(&mut env, "cat", None), Ok(()));
    query_env_var(&env, "cat", None);

    assert_eq!(set_env_var(&mut env, "cat", None), Ok(()));

    assert_eq!(set_env_var(&mut env, "foo", Some("meouw")), Ok(()));
    query_env_var(&env, "foo", Some("meouw"));

    assert_eq!(set_env_var(&mut env, "fOo", None), Ok(()));
    query_env_var(&env, "foo", None);

    assert_eq!(set_env_var(&mut env, "horse", None), Ok(()));
    query_env_var(&env, "horse", None);

    let rejected = set_env_var(&mut env, "me=too", Some("also"));
    assert_eq!(status_of(&rejected), STATUS_INVALID_PARAMETER);

    assert_eq!(set_env_var(&mut env, "me", Some("too=also")), Ok(()));
    query_env_var(&env, "me", Some("too=also"));

    assert_eq!(set_env_var(&mut env, "=too", Some("also")), Ok(()));
    query_env_var(&env, "=too", Some("also"));

    assert_eq!(set_env_var(&mut env, "=", Some("also")), Ok(()));
    query_env_var(&env, "=", Some("also"));
}

#[test]
fn query_exact_fit_writes_no_nul() {
    let env = small_env();
    let mut buf = [SENTINEL; 5];
    assert_eq!(env.query_variable(&wide("foo"), &mut buf[..4]), Ok(4));
    assert_eq!(&buf[..4], wide("toto").as_slice());
    assert_eq!(buf[4], SENTINEL);
}

#[test]
fn set_variable_empty_value_stores_name_equals() {
    let mut env = Environment::new();
    assert_eq!(set_env_var(&mut env, "EMPTY", Some("")), Ok(()));
    assert_eq!(env.as_units(), block_from(&["EMPTY="]).as_slice());
    query_env_var(&env, "EMPTY", Some(""));
}

#[test]
fn set_variable_insert_replace_and_remove_keeps_block_well_formed() {
    let mut environment = Environment::new();
    let first_name = wide("FIRST");
    let initial_value = wide("one");
    environment
        .set_variable(&first_name, Some(&initial_value))
        .expect("a new variable should be appended");
    assert_eq!(
        environment.as_units(),
        block_from(&["FIRST=one"]).as_slice(),
        "inserting into an empty environment should keep its final terminator"
    );

    let replacement_value = wide("updated");
    environment
        .set_variable(&first_name, Some(&replacement_value))
        .expect("an existing variable should be replaceable");
    let second_name = wide("SECOND");
    let second_value = wide("two");
    environment
        .set_variable(&second_name, Some(&second_value))
        .expect("another new variable should be appended after the replacement");
    assert_eq!(
        environment.as_units(),
        block_from(&["FIRST=updated", "SECOND=two"]).as_slice(),
        "replacement should keep its position and insertion should preserve order"
    );

    environment
        .set_variable(&first_name, None)
        .expect("an existing variable should be removable");
    assert_eq!(
        environment.as_units(),
        block_from(&["SECOND=two"]).as_slice(),
        "removing the first variable should leave a valid block with the second"
    );
}

#[test]
fn set_variable_rejects_empty_name() {
    let mut env = Environment::new();
    let result = set_env_var(&mut env, "", Some("x"));
    assert_eq!(result, Err(EnvError::EmptyName));
    assert_eq!(status_of(&result), STATUS_INVALID_PARAMETER_1);
    assert_eq!(env, Environment::new());
}

#[test]
fn set_variable_rejects_nul_in_name() {
    let mut env = Environment::new();
    assert_eq!(
        set_env_var(&mut env, "a\0b", Some("x")),
        Err(EnvError::InvalidName)
    );
    assert_eq!(env, Environment::new());
}

#[test]
fn set_variable_rejects_nul_in_value_and_keeps_block() {
    let mut env = Environment::from_units(&block_from(&["a=1"])).expect("well-formed block");
    let before = env.clone();
    assert_eq!(
        set_env_var(&mut env, "b", Some("x\0y")),
        Err(EnvError::InvalidValue)
    );
    assert_eq!(env, before);
}

#[test]
fn set_variable_replaces_in_place_with_new_case() {
    let block = block_from(&["a=1", "b=2", "c=3"]);
    let mut env = Environment::from_units(&block).expect("well-formed block");
    assert_eq!(set_env_var(&mut env, "B", Some("x")), Ok(()));
    assert_eq!(
        env.as_units(),
        block_from(&["a=1", "B=x", "c=3"]).as_slice()
    );
}

#[test]
fn from_units_rejects_unterminated_block() {
    assert_eq!(
        Environment::from_units(&wide("a=b")),
        Err(EnvError::MalformedBlock)
    );
    assert_eq!(
        Environment::from_units(&wide("a=b\0")),
        Err(EnvError::MalformedBlock)
    );
}

#[test]
fn from_units_ignores_units_after_terminator() {
    let env = Environment::from_units(&wide("a=b\0\0junk")).expect("terminated block");
    assert_eq!(env.as_units(), wide("a=b\0\0").as_slice());
}

#[test]
fn block_length_counts_terminator() {
    assert_eq!(block_length(&block_from(&["a=b"])), Ok(5));
    assert_eq!(block_length(&[0]), Ok(1));
    assert_eq!(block_length(&[]), Err(EnvError::MalformedBlock));
}

#[test]
fn default_environment_is_empty() {
    assert_eq!(
        Environment::default(),
        Environment::new(),
        "the default environment should contain only its terminator"
    );
}

#[test]
fn environment_errors_have_descriptive_messages() {
    let cases = [
        (EnvError::EmptyName, "variable name is empty"),
        (
            EnvError::InvalidName,
            "variable name has '=' after its first character or contains NUL",
        ),
        (EnvError::InvalidValue, "variable value contains NUL"),
        (EnvError::VariableNotFound, "variable not found"),
        (
            EnvError::BufferTooSmall { required: 4 },
            "buffer too small: 4 units required",
        ),
        (EnvError::NoMemory, "out of memory"),
        (
            EnvError::MalformedBlock,
            "environment block is not terminated",
        ),
    ];
    for (error, expected) in cases {
        assert_eq!(
            error.to_string(),
            expected,
            "the error should explain its cause"
        );
    }
}

#[test]
fn error_status_codes() {
    assert_eq!(EnvError::EmptyName.status(), STATUS_INVALID_PARAMETER_1);
    assert_eq!(EnvError::InvalidName.status(), STATUS_INVALID_PARAMETER);
    assert_eq!(EnvError::InvalidValue.status(), STATUS_INVALID_PARAMETER);
    assert_eq!(
        EnvError::VariableNotFound.status(),
        STATUS_VARIABLE_NOT_FOUND
    );
    assert_eq!(
        EnvError::BufferTooSmall { required: 1 }.status(),
        STATUS_BUFFER_TOO_SMALL
    );
    assert_eq!(EnvError::NoMemory.status(), STATUS_NO_MEMORY);
    assert_eq!(EnvError::MalformedBlock.status(), STATUS_INVALID_PARAMETER);
}
