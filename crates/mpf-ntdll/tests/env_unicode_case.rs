//! Public integration coverage for Unicode environment-name matching.

use mpf_ntdll::env::{EnvError, Environment};
use mpf_ntdll::ntstatus::{STATUS_INVALID_PARAMETER, STATUS_VARIABLE_NOT_FOUND};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn block_from(entries: &[&str]) -> Vec<u16> {
    let mut block = Vec::new();
    for entry in entries {
        block.extend(wide(entry));
        block.push(0);
    }
    block.push(0);
    block
}

#[test]
fn unicode_case_insensitive_query_set_and_remove() {
    let mut env = Environment::new();
    let stored_name = wide("βeta");
    let initial_value = wide("first");

    env.set_variable(&stored_name, Some(&initial_value))
        .expect("a Unicode variable name should be insertable");

    let mut output = [0u16; 8];
    assert_eq!(
        env.query_variable_unicode(&wide("ΒETA"), &mut output),
        Ok(5),
        "Greek lowercase beta and uppercase beta should match"
    );
    assert_eq!(&output[..5], wide("first").as_slice());
    assert_eq!(output[5], 0);

    let replacement_name = wide("ΒETA");
    let replacement_value = wide("second");
    env.set_variable(&replacement_name, Some(&replacement_value))
        .expect("case-insensitive set should replace the existing entry");
    assert_eq!(
        env.as_units(),
        block_from(&["ΒETA=second"]).as_slice(),
        "replacement should retain its position, use the new casing, and not duplicate the entry"
    );

    assert_eq!(
        env.query_variable(&wide("βeta"), &mut output),
        Ok(6),
        "the counted query should find the replacement using the old casing"
    );
    assert_eq!(&output[..6], wide("second").as_slice());
    assert_eq!(output[6], 0);

    env.set_variable(&stored_name, None)
        .expect("case-insensitive set should remove the replacement");
    assert_eq!(env.as_units(), &[0]);
    assert_eq!(
        env.query_variable_unicode(&replacement_name, &mut output),
        Err(EnvError::VariableNotFound)
    );
    assert_eq!(
        EnvError::VariableNotFound.status(),
        STATUS_VARIABLE_NOT_FOUND
    );
}

#[test]
fn extended_bmp_uppercase_matches_environment_names() {
    let mut env = Environment::new();
    let value = wide("ready");
    env.set_variable(&wide("ſtatus"), Some(&value))
        .expect("a variable name with long s should be insertable");

    let mut output = [0u16; 8];
    assert_eq!(
        env.query_variable_unicode(&wide("STATUS"), &mut output),
        Ok(5),
        "Rust's one-unit long-s mapping should match the ASCII uppercase name"
    );
    assert_eq!(&output[..5], wide("ready").as_slice());
    assert_eq!(output[5], 0);
}

#[test]
fn expanding_uppercase_mapping_is_not_applied_to_name_matching() {
    let mut env = Environment::new();
    let value = wide("sharp s");
    env.set_variable(&wide("ß"), Some(&value))
        .expect("a variable name with sharp s should be insertable");

    let mut output = [0u16; 8];
    assert_eq!(
        env.query_variable_unicode(&wide("ẞ"), &mut output),
        Err(EnvError::VariableNotFound),
        "a multi-character uppercase expansion should not become a one-unit match"
    );
}

#[test]
fn supplementary_case_pair_is_not_combined_during_name_matching() {
    let mut env = Environment::new();
    let value = wide("deseret");
    env.set_variable(&wide("𐐨"), Some(&value))
        .expect("a supplementary-character variable name should be insertable");

    let mut output = [0u16; 8];
    assert_eq!(
        env.query_variable_unicode(&wide("𐐀"), &mut output),
        Err(EnvError::VariableNotFound),
        "surrogate pairs should not be decoded into a supplementary uppercase mapping"
    );
}

#[test]
fn set_validation_order_preserves_environment_state() {
    let mut env = Environment::from_units(&block_from(&["keep=value"]))
        .expect("fixture should be a well-formed environment");
    let before = env.clone();
    let invalid_name = wide("bad=name");
    let invalid_value = [b'x' as u16, 0, b'y' as u16];

    let result = env.set_variable(&invalid_name, Some(&invalid_value));
    assert_eq!(result, Err(EnvError::InvalidName));
    assert_eq!(
        result.expect_err("the name is invalid").status(),
        STATUS_INVALID_PARAMETER
    );
    assert_eq!(env, before, "rejected sets must not mutate the environment");
}
