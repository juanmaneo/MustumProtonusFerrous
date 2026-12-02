use mpf_apisetschema::Schema;

// Layout from `output_apiset_section` in `tools/winebuild/spec32.c`: the header is 0x1c bytes,
// one name entry is 0x18 bytes, and each value entry is 0x14 bytes starting with `Flags`.
const VALUE_ENTRY: usize = 52;
const STRINGS_START: usize = 72;

fn dword(section: &[u8], offset: usize) -> u32 {
    let bytes: [u8; 4] = section[offset..offset + 4]
        .try_into()
        .expect("section dword should be present");
    u32::from_le_bytes(bytes)
}

#[test]
fn value_without_name_has_zero_name_fields_and_utf16_lengths() {
    let schema = Schema::parse_spec(b"apiset api-a-1 = kernelbase.dll\n")
        .expect("Wine apiset declaration should parse");
    let section = schema.section();

    assert_eq!(
        dword(&section, VALUE_ENTRY),
        0,
        "value flags should be zero"
    );
    assert_eq!(
        dword(&section, VALUE_ENTRY + 4),
        0,
        "unnamed value name offset should be zero"
    );
    assert_eq!(
        dword(&section, VALUE_ENTRY + 8),
        0,
        "unnamed value name length should be zero"
    );
    assert_eq!(
        dword(&section, VALUE_ENTRY + 12),
        (STRINGS_START + 7 * 2) as u32,
        "value offset should point after the name in the UTF-16 pool"
    );
    assert_eq!(
        dword(&section, VALUE_ENTRY + 16),
        28,
        "value length should count UTF-16 bytes"
    );
}

#[test]
fn named_value_splits_at_first_colon() {
    let schema = Schema::parse_spec(b"apiset api-a-1 = host:target:tail\n")
        .expect("Wine apiset declaration should parse");
    let section = schema.section();

    assert_eq!(
        dword(&section, VALUE_ENTRY + 4),
        (STRINGS_START + 7 * 2) as u32,
        "named value offset should point to the name in the pool"
    );
    assert_eq!(
        dword(&section, VALUE_ENTRY + 8),
        8,
        "name length should cover bytes before first colon"
    );
    assert_eq!(
        dword(&section, VALUE_ENTRY + 12),
        (STRINGS_START + 11 * 2) as u32,
        "value offset should point after the name, with later colons kept"
    );
    assert_eq!(
        dword(&section, VALUE_ENTRY + 16),
        22,
        "value should include later colons"
    );
}
