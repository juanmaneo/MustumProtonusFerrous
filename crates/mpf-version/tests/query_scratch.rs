//! Source-seeded cases for Wine 11.22 `dlls/kernelbase/version.c:1207-1219`.
//! A successful NE lookup can still have an insufficient conversion buffer.

use mpf_version::{query_value_a, query_value_w_ne, NeValueW, VersionQueryAnsiCodec};

struct Ascii;

impl VersionQueryAnsiCodec for Ascii {
    fn ansi_to_wide(&self, text: &[u8]) -> Option<Vec<u16>> {
        text.is_ascii()
            .then(|| text.iter().map(|&byte| u16::from(byte)).collect())
    }

    fn wide_to_ansi(&self, text: &[u16]) -> Option<Vec<u8>> {
        text.iter()
            .map(|&unit| u8::try_from(unit).ok().filter(u8::is_ascii))
            .collect()
    }
}

const PATH: &str = "\\StringFileInfo\\040904E4\\FileDescription";

fn node(key: &str, value: &[u8], children: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0, 0];
    bytes.extend(u16::try_from(value.len()).unwrap().to_le_bytes());
    bytes.extend(key.bytes().chain([0]));
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes.extend(value);
    if !children.is_empty() {
        bytes.resize(bytes.len().next_multiple_of(4), 0);
        bytes.extend(children);
    }
    let length = u16::try_from(bytes.len()).unwrap();
    bytes[..2].copy_from_slice(&length.to_le_bytes());
    bytes
}

fn fixture(value_length: usize) -> (Vec<u8>, Vec<u8>) {
    let mut value = vec![b'A'; value_length];
    *value.last_mut().unwrap() = 0;
    let leaf = node("FileDescription", &value, &[]);
    let table = node("040904E4", &[], &leaf);
    let group = node("StringFileInfo", &[], &table);
    let mut fixed = vec![0; 52];
    fixed[..4].copy_from_slice(&0xfeef_04bd_u32.to_le_bytes());
    fixed[4..8].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
    (node("VS_VERSION_INFO", &fixed, &group), value)
}

fn wide_query(block: &[u8]) -> Option<NeValueW> {
    query_value_w_ne(block, &PATH.encode_utf16().collect::<Vec<_>>(), &Ascii)
}

#[test]
fn insufficient_ne_scratch_returns_success_with_zero_length() {
    for (value_length, expected_capacity) in [(32, 8), (78, 77)] {
        let (mut block, _) = fixture(value_length);
        let root_length = block.len();
        assert_eq!(root_length, 128 + value_length);
        // The value is at byte 128. Wine counts that byte offset as WCHARs.
        assert_eq!((3 * root_length - 208) / 2 - 128, expected_capacity);
        assert_eq!(wide_query(&block), Some(NeValueW::Wide(Vec::new())));

        // Extra backing storage must not increase the capacity computed from wLength.
        block.resize((root_length - 52) * 4, 0xa5);
        assert_eq!(wide_query(&block), Some(NeValueW::Wide(Vec::new())));
    }
}

#[test]
fn ne_scratch_accepts_an_exact_fit_and_includes_the_terminator() {
    for (value_length, expected_capacity) in [(80, 80), (82, 83)] {
        let (block, value) = fixture(value_length);
        assert_eq!((3 * block.len() - 208) / 2 - 128, expected_capacity);
        let expected = value.iter().map(|&byte| u16::from(byte)).collect();
        assert_eq!(wide_query(&block), Some(NeValueW::Wide(expected)));
    }
}

#[test]
fn ne_scratch_limit_does_not_apply_to_ansi_or_raw_root_queries() {
    let (block, value) = fixture(32);
    let ansi = query_value_a(&block, PATH.as_bytes(), &Ascii).unwrap();
    assert_eq!(ansi.len, value.len());
    assert_eq!(ansi.bytes, value);
    assert!(!ansi.is_text);

    let root = query_value_w_ne(&block, &[u16::from(b'\\')], &Ascii);
    assert_eq!(root, Some(NeValueW::Raw(block[20..72].to_vec())));
}

#[test]
fn small_ne_blocks_preserve_wines_unsigned_scratch_arithmetic() {
    let value = node("Name", b"AB\0", &[]);
    let group = node("Group", &[], &value);
    let block = node("VS_VERSION_INFO", &[], &group);
    assert_eq!(block.len(), 47);
    // Wine's DWORD scratch size wraps below sizeof(VS_FIXEDFILEINFO),
    // so this existing small-block use case must not start failing.
    let path = "\\Group\\Name".encode_utf16().collect::<Vec<_>>();
    assert_eq!(
        query_value_w_ne(&block, &path, &Ascii),
        Some(NeValueW::Wide(vec![65, 66, 0]))
    );
}
