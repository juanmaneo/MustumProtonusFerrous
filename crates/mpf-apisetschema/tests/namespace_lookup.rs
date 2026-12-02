//! Public-API tests for `get_apiset_entry`, `get_apiset_target`, and the presence queries in
//! Wine's `dlls/ntdll/loader.c`. These expectations are source-derived, not captured oracle output.

use mpf_apisetschema::{apisetschema, LookupError, Namespace, Presence, Schema, RECORDS};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn section_of(spec: &str) -> Vec<u8> {
    Schema::parse_spec(spec.as_bytes())
        .expect("apiset declaration should parse")
        .section()
}

fn put_dword(section: &mut [u8], at: usize, value: u32) {
    section[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn dword(section: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(section[at..at + 4].try_into().expect("dword in section"))
}

#[test]
fn every_spec_record_resolves_to_its_default_or_reports_no_target() {
    let section = apisetschema().section();
    let namespace = Namespace::parse(&section).expect("writer section should parse");

    for &(name, values) in RECORDS {
        let expected = match values.first() {
            Some(value) => Ok(wide(value)),
            None => Err(LookupError::TargetNotFound),
        };
        assert_eq!(namespace.resolve(&wide(name), None), expected, "{name}");
        assert_eq!(
            namespace.presence(&wide(name)),
            Ok(Presence {
                in_schema: true,
                present: !values.is_empty(),
            }),
            "{name}"
        );
    }
}

#[test]
fn lookup_ignores_the_last_version_component_and_extension() {
    let section = apisetschema().section();
    let namespace = Namespace::parse(&section).expect("writer section should parse");

    for name in [
        "api-ms-win-appmodel-runtime-l1-1-2",
        "api-ms-win-core-synch-l1-2-0",
        "api-ms-win-core-synch-l1-2-0.dll",
        "API-MS-WIN-CORE-SYNCH-L1-2-0.DLL",
    ] {
        assert_eq!(
            namespace.resolve(&wide(name), None),
            Ok(wide("kernelbase.dll")),
            "{name}"
        );
    }
}

#[test]
fn invalid_missing_and_targetless_names_are_distinct() {
    let section = apisetschema().section();
    let namespace = Namespace::parse(&section).expect("writer section should parse");

    for name in ["api-", "ext", "foo-bar-1", "ext-"] {
        assert_eq!(
            namespace.resolve(&wide(name), None),
            Err(LookupError::InvalidName),
            "{name}"
        );
    }
    assert_eq!(
        namespace.resolve(&wide("api-ms-win-core-nosuch-l1-1-0"), None),
        Err(LookupError::NotPresent)
    );
    assert_eq!(
        namespace.resolve(&wide("ext-ms-win-xblauth-console-l1-1-0"), None),
        Err(LookupError::TargetNotFound)
    );
}

#[test]
fn hash_equality_does_not_replace_the_name_comparison() {
    // 31 * 'a' + 'b' == 31 * 'c' + '$'. Both names have the same hashed length.
    let section = section_of("apiset api-ab-1 = x.dll\n");
    let namespace = Namespace::parse(&section).expect("writer section should parse");

    assert_eq!(
        namespace.resolve(&wide("api-c$-1"), None),
        Err(LookupError::NotPresent)
    );
}

#[test]
fn host_specific_values_start_after_the_default_and_require_a_full_match() {
    let section = section_of("apiset api-a-1 = default.dll app.exe:app.dll other:other.dll\n");
    let namespace = Namespace::parse(&section).expect("writer section should parse");
    let name = wide("api-a-1");

    assert_eq!(namespace.resolve(&name, None), Ok(wide("default.dll")));
    for (host, expected) in [
        ("app.exe", "app.dll"),
        ("APP.EXE", "app.dll"),
        ("other", "other.dll"),
        ("app", "default.dll"),
        ("app.exe.x", "default.dll"),
        ("unknown.exe", "default.dll"),
    ] {
        assert_eq!(
            namespace.resolve(&name, Some(&wide(host))),
            Ok(wide(expected)),
            "{host}"
        );
    }
}

#[test]
fn first_value_is_the_default_even_when_it_has_a_name() {
    let section = section_of("apiset api-a-1 = named:default.dll\n");
    let namespace = Namespace::parse(&section).expect("writer section should parse");
    let name = wide("api-a-1");

    assert_eq!(namespace.resolve(&name, None), Ok(wide("default.dll")));
    assert_eq!(
        namespace.resolve(&name, Some(&wide("named"))),
        Ok(wide("default.dll"))
    );
}

#[test]
fn extended_presence_requires_an_exact_name_and_disallows_extensions() {
    let section = apisetschema().section();
    let namespace = Namespace::parse(&section).expect("writer section should parse");

    for name in [
        "api-ms-win-core-synch-l1-2-1",
        "API-MS-WIN-CORE-SYNCH-L1-2-1",
    ] {
        assert_eq!(
            namespace.presence(&wide(name)),
            Ok(Presence {
                in_schema: true,
                present: true,
            })
        );
    }
    for name in ["api-ms-win-core-synch-l1-2-0", "api-nosuch-1"] {
        assert_eq!(
            namespace.presence(&wide(name)),
            Ok(Presence {
                in_schema: false,
                present: false,
            })
        );
    }
    assert_eq!(
        namespace.presence(&wide("api-ms-win-core-synch-l1-2-1.dll")),
        Err(LookupError::InvalidName)
    );
    assert_eq!(
        namespace.presence(&wide("api-")),
        Err(LookupError::InvalidName)
    );
    assert_eq!(
        namespace.presence(&wide("ext-ms-win-xblauth-console-l1-1-0")),
        Ok(Presence {
            in_schema: true,
            present: false,
        })
    );
}

#[test]
fn basic_presence_accepts_extensions_and_turns_lookup_failures_into_false() {
    let section = apisetschema().section();
    let namespace = Namespace::parse(&section).expect("writer section should parse");

    assert_eq!(
        namespace.is_present(&wide("api-ms-win-core-synch-l1-2-0.dll")),
        Ok(true)
    );
    for name in ["api-", "api-nosuch-1", "ext-ms-win-xblauth-console-l1-1-0"] {
        assert_eq!(namespace.is_present(&wide(name)), Ok(false), "{name}");
    }
}

#[test]
fn invalid_offsets_return_typed_errors_instead_of_reading_outside_the_section() {
    let original = section_of("apiset api-a-1 = x.dll\n");
    let hash_offset = dword(&original, 20) as usize;
    for (at, value) in [(hash_offset + 4, 1000), (32, u32::MAX), (64, u32::MAX)] {
        let mut section = original.clone();
        put_dword(&mut section, at, value);
        let namespace = Namespace::parse(&section).expect("header remains valid");
        assert_eq!(
            namespace.resolve(&wide("api-a-1"), None),
            Err(LookupError::Malformed),
            "dword at {at}"
        );
    }
}

#[test]
fn zero_value_offset_and_zero_value_count_report_target_not_found() {
    for at in [64, 48] {
        let mut section = section_of("apiset api-a-1 = x.dll\n");
        put_dword(&mut section, at, 0);
        let namespace = Namespace::parse(&section).expect("header remains valid");
        assert_eq!(
            namespace.resolve(&wide("api-a-1"), None),
            Err(LookupError::TargetNotFound)
        );
    }
}
