//! Wine 11.22 `dlls/kernelbase/version.c:1154-1164`: PE ANSI conversion
//! uses root wLength minus the value's byte offset, not the backing slice size.

use mpf_version::{query_value_a, query_value_w, VersionQueryAnsiCodec, VersionValueA};

struct Utf8;

impl VersionQueryAnsiCodec for Utf8 {
    fn ansi_to_wide(&self, text: &[u8]) -> Option<Vec<u16>> {
        Some(std::str::from_utf8(text).ok()?.encode_utf16().collect())
    }

    fn wide_to_ansi(&self, text: &[u16]) -> Option<Vec<u8>> {
        Some(String::from_utf16(text).ok()?.into_bytes())
    }
}

const PATH: &[u8] = b"\\StringFileInfo\\040904E4\\FileDescription";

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

fn fixture(value: &[u16]) -> Vec<u8> {
    let payload: Vec<_> = value.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    let leaf = node(
        "FileDescription",
        value.len().try_into().unwrap(),
        1,
        &payload,
    );
    let table = node("040904E4", 0, 1, &leaf);
    let group = node("StringFileInfo", 0, 1, &table);
    let mut fixed = vec![0; 52];
    fixed[..4].copy_from_slice(&0xfeef_04bd_u32.to_le_bytes());
    fixed[4..8].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
    fixed.extend(group);
    node("VS_VERSION_INFO", 52, 0, &fixed)
}

#[test]
fn insufficient_pe_ansi_scratch_keeps_lookup_success_but_returns_zero_bytes() {
    let mut block = fixture(&[0x4e00, 0x4e00, 0]);
    assert_eq!(block.len(), 198);
    // The value is at byte 192: six scratch bytes cannot hold seven UTF-8 bytes.
    let expected = Some(VersionValueA {
        bytes: Vec::new(),
        len: 0,
        is_text: true,
    });
    assert_eq!(query_value_a(&block, PATH, &Utf8), expected);

    // Neither the advertised allocation nor extra storage changes wLength - pos.
    for size in [2 * 198 + 4, 4096] {
        block.resize(size, 0xa5);
        assert_eq!(query_value_a(&block, PATH, &Utf8), expected);
    }
}

#[test]
fn exact_and_spare_pe_ansi_scratch_include_the_terminator() {
    for (value, capacity, expected_bytes) in [
        (vec![0x4e00, 0x4e00, 65, 0], 8, "一一A\0".as_bytes()),
        (vec![0x4e00, 0x4e00, 65, 65, 0], 10, "一一AA\0".as_bytes()),
    ] {
        let block = fixture(&value);
        assert_eq!(block.len() - 192, capacity);
        assert_eq!(
            query_value_a(&block, PATH, &Utf8),
            Some(VersionValueA {
                bytes: expected_bytes.to_vec(),
                len: expected_bytes.len(),
                is_text: true,
            })
        );
    }
}

#[test]
fn pe_ansi_capacity_does_not_change_wide_queries_or_raw_root_values() {
    let block = fixture(&[0x4e00, 0x4e00, 0]);
    let wide_path: Vec<_> = PATH.iter().map(|&byte| u16::from(byte)).collect();
    let wide = query_value_w(&block, &wide_path).unwrap();
    assert_eq!((wide.offset, wide.len, wide.is_text), (192, 3, true));
    assert_eq!(
        query_value_a(&block, b"\\", &Utf8),
        Some(VersionValueA {
            bytes: block[40..92].to_vec(),
            len: 52,
            is_text: false,
        })
    );
}

#[test]
fn pe_ascii_and_zero_length_text_keep_their_existing_results() {
    for value in [vec![65, 66, 0], Vec::new()] {
        let block = fixture(&value);
        let expected_bytes = String::from_utf16(&value).unwrap().into_bytes();
        assert_eq!(
            query_value_a(&block, PATH, &Utf8),
            Some(VersionValueA {
                len: expected_bytes.len(),
                bytes: expected_bytes,
                is_text: true,
            })
        );
    }
}
