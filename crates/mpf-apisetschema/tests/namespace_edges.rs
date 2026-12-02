//! Counted UTF-16 and table edge cases from Wine's ntdll namespace reader.

use mpf_apisetschema::{apisetschema, LookupError, Namespace, Schema, RECORDS};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn section(spec: &str) -> Vec<u8> {
    Schema::parse_spec(spec.as_bytes())
        .expect("valid spec")
        .section()
}

fn patch(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn built_in_schema_matches_the_fallible_parser_byte_for_byte() {
    let mut spec = String::new();
    for &(name, values) in RECORDS {
        assert!(name.rsplit_once('-').is_some());
        assert!(values.len() <= 1);
        assert!(values.iter().all(|value| !value.contains(':')));
        spec.push_str(&format!("apiset {name} = {}\n", values.join(" ")));
    }
    assert_eq!(apisetschema().section(), section(&spec));
}

#[test]
fn an_empty_namespace_reports_not_present() {
    let bytes = section("");
    let namespace = Namespace::parse(&bytes).expect("valid header");
    assert_eq!(
        namespace.resolve(&wide("api-a-1"), None),
        Err(LookupError::NotPresent)
    );
}

#[test]
fn an_empty_host_can_select_a_later_unnamed_value() {
    let bytes = section("apiset api-a-1 = default.dll second.dll");
    let namespace = Namespace::parse(&bytes).expect("valid header");
    assert_eq!(
        namespace.resolve(&wide("api-a-1"), Some(&[])),
        Ok(wide("second.dll"))
    );
    assert_eq!(
        namespace.resolve(&wide("api-a-1"), None),
        Ok(wide("default.dll"))
    );
}

#[test]
fn host_comparison_treats_nul_as_a_terminator() {
    let bytes = section("apiset api-a-1 = default.dll app:app.dll");
    let namespace = Namespace::parse(&bytes).expect("valid header");
    assert_eq!(
        namespace.resolve(&wide("api-a-1"), Some(&wide("app\0extra"))),
        Ok(wide("app.dll"))
    );
}

#[test]
fn a_selected_host_with_no_target_does_not_fall_back_to_the_default() {
    let mut bytes = section("apiset api-a-1 = default.dll app:app.dll");
    patch(&mut bytes, 84, 0); // Second value's ValueOffset.
    let namespace = Namespace::parse(&bytes).expect("valid header");
    assert_eq!(
        namespace.resolve(&wide("api-a-1"), Some(&wide("app"))),
        Err(LookupError::TargetNotFound)
    );
}

#[test]
fn matching_hash_requires_matching_hashed_length() {
    let mut bytes = section("apiset api-a-1 = x.dll");
    patch(&mut bytes, 40, 2);
    let namespace = Namespace::parse(&bytes).expect("valid header");
    assert_eq!(
        namespace.resolve(&wide("api-a-1"), None),
        Err(LookupError::NotPresent)
    );
}

#[test]
fn lookup_uses_the_header_hash_factor() {
    let mut bytes = section("apiset api-a-1 = x.dll");
    let hash_offset = u32::from_le_bytes(bytes[20..24].try_into().expect("hash offset")) as usize;
    patch(&mut bytes, 24, 1);
    let hash = b"api-a".iter().map(|&byte| u32::from(byte)).sum();
    patch(&mut bytes, hash_offset, hash);
    let namespace = Namespace::parse(&bytes).expect("valid header");
    assert_eq!(namespace.resolve(&wide("api-a-1"), None), Ok(wide("x.dll")));
}

#[test]
fn target_length_is_assigned_to_a_ushort_and_counts_complete_utf16_units() {
    for (length, expected) in [(0, ""), (3, "x"), (0x10002, "x")] {
        let mut bytes = section("apiset api-a-1 = x.dll");
        patch(&mut bytes, 68, length);
        let namespace = Namespace::parse(&bytes).expect("valid header");
        assert_eq!(
            namespace.resolve(&wide("api-a-1"), None),
            Ok(wide(expected))
        );
    }
}

#[test]
fn trailing_input_bytes_cannot_rescue_a_table_outside_declared_size() {
    let mut bytes = section("apiset api-a-1 = x.dll");
    patch(&mut bytes, 4, 28);
    let namespace = Namespace::parse(&bytes).expect("valid header");
    assert_eq!(
        namespace.resolve(&wide("api-a-1"), None),
        Err(LookupError::Malformed)
    );
    assert_eq!(
        namespace.is_present(&wide("api-a-1")),
        Err(LookupError::Malformed)
    );
    assert_eq!(
        namespace.presence(&wide("api-a-1")),
        Err(LookupError::Malformed)
    );
}
