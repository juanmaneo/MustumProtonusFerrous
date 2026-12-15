//! Wine 11.22 kernelbase/version.c:1002-1013 imports ntdll's ASCII-only
//! `_wcsnicmp` (ntdll/wcstring.c:138-147), not locale-sensitive CRT lowercase.

use mpf_version::query_value_w;

// Shared with the live oracle so it verifies the precise native inputs as well
// as the expected outcomes. All strings encode to well-formed UTF-16.
pub(crate) const CASES: [(&str, &str, &str, bool); 19] = [
    ("ascii_i", "I", "i", true),
    ("exact_nonascii", "Ä", "Ä", true),
    ("mixed_ascii", "PreÄFix", "pREÄfIX", true),
    ("mixed_nonascii", "PreÄFix", "pREäfIX", false),
    ("latin", "Ä", "ä", false),
    ("sigma", "Σ", "σ", false),
    ("sigma_final", "Σ", "ς", false),
    ("lower_sigma_final", "σ", "ς", false),
    ("turkish_dotless", "I", "ı", false),
    ("turkish_dotted", "İ", "i", false),
    ("turkish_expansion", "İ", "i\u{0307}", false),
    ("kelvin_upper", "K", "K", false),
    ("kelvin_lower", "K", "k", false),
    ("cyrillic_ya", "Я", "я", false),
    ("cyrillic_yo", "Ё", "ё", false),
    ("normalization", "Ä", "A\u{0308}", false),
    ("prefix", "Äx", "Ä", false),
    ("surrogate_exact", "\u{10400}", "\u{10400}", true),
    ("surrogate_unequal", "\u{10400}", "\u{10428}", false),
];

pub(crate) struct Fixture {
    pub block: Vec<u8>,
    pub path: Vec<u16>,
    pub value: Vec<u16>,
    pub offset: usize,
}

fn node(key: &str, value_length: u16, kind: u16, payload: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0, 0];
    bytes.extend(value_length.to_le_bytes());
    bytes.extend(kind.to_le_bytes());
    bytes.extend(key.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes.extend(payload);
    let length = u16::try_from(bytes.len()).unwrap();
    bytes[..2].copy_from_slice(&length.to_le_bytes());
    bytes
}

pub(crate) fn fixture(index: usize, reverse: bool) -> Fixture {
    let (_, left, right, _) = CASES[index];
    let (key, wanted) = if reverse {
        (right, left)
    } else {
        (left, right)
    };
    let value = vec![
        u16::from(b'V'),
        u16::from(b'0') + u16::try_from(index / 10).unwrap(),
        u16::from(b'0') + u16::try_from(index % 10).unwrap(),
        u16::from(if reverse { b'R' } else { b'F' }),
        0x03a9,
        0,
    ];
    let payload: Vec<_> = value.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    let mut children = node("Unrelated", 2, 1, &[b'N', 0, 0, 0]);
    children.extend(node(key, value.len().try_into().unwrap(), 1, &payload));
    let table = node("040904B0", 0, 1, &children);
    let group = node("StringFileInfo", 0, 1, &table);
    let mut fixed = vec![0; 52];
    fixed[..4].copy_from_slice(&0xfeef_04bd_u32.to_le_bytes());
    fixed[4..8].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
    fixed.extend(group);
    let block = node("VS_VERSION_INFO", 52, 0, &fixed);
    let offset = block.len() - payload.len();
    let path = format!("\\sTrInGfIlEiNfO\\040904b0\\{wanted}")
        .encode_utf16()
        .chain([0])
        .collect();
    Fixture {
        block,
        path,
        value,
        offset,
    }
}

#[test]
fn bounded_pe_text_keys_use_ascii_only_case_comparison() {
    let mut found = 0;
    for (index, &(label, _, _, matches)) in CASES.iter().enumerate() {
        for reverse in [false, true] {
            let fixture = fixture(index, reverse);
            assert_eq!(
                usize::from(u16::from_le_bytes(fixture.block[..2].try_into().unwrap())),
                fixture.block.len()
            );
            let result = query_value_w(&fixture.block, &fixture.path);
            assert_eq!(result.is_some(), matches, "{label}, reverse={reverse}");
            if let Some(result) = result {
                assert!(result.is_text, "{label}");
                assert_eq!(result.len, 6, "{label}");
                assert_eq!(result.offset, fixture.offset, "{label}");
                let bytes =
                    &fixture.block[result.offset..result.offset + usize::from(result.len) * 2];
                let decoded: Vec<_> = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| u16::from_le_bytes(*pair))
                    .collect();
                assert_eq!(decoded, fixture.value, "{label}, reverse={reverse}");
                found += 1;
            }
        }
    }
    assert_eq!(
        found, 8,
        "positive controls must return their text payloads"
    );
    assert_eq!(fixture(0, false).offset, 196);
    assert_eq!(fixture(2, false).offset, 208);
    assert_eq!(
        "\u{10400}".encode_utf16().collect::<Vec<_>>(),
        [0xd801, 0xdc00]
    );
    assert_eq!(
        "\u{10428}".encode_utf16().collect::<Vec<_>>(),
        [0xd801, 0xdc28]
    );
}
