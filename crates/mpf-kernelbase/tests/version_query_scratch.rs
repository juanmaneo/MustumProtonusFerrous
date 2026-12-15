//! Public version export regressions seeded from Wine 11.22
//! `dlls/kernelbase/version.c:1186-1219` and the mpf-version live scratch oracle.

use mpf_kernelbase::ver_query_value_w_export;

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

fn fixture(value_length: usize) -> Vec<u8> {
    let mut value = vec![b'A'; value_length];
    *value.last_mut().unwrap() = 0;
    let leaf = node("FileDescription", &value, &[]);
    let table = node("040904E4", &[], &leaf);
    let group = node("StringFileInfo", &[], &table);
    let mut fixed = vec![0; 52];
    fixed[..4].copy_from_slice(&0xfeef_04bd_u32.to_le_bytes());
    fixed[4..8].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
    node("VS_VERSION_INFO", &fixed, &group)
}

#[test]
fn public_export_applies_ne_conversion_capacity() {
    let path: Vec<u16> = "\\StringFileInfo\\040904E4\\FileDescription"
        .encode_utf16()
        .collect();
    for (value_length, expected_length) in [(32, 0), (78, 0), (80, 80), (82, 82)] {
        let block = fixture(value_length);
        let value = ver_query_value_w_export(Some(&block), Some(&path)).unwrap();
        assert_eq!(value.len, expected_length, "value length {value_length}");
        assert!(value.is_text);
        assert_eq!(value.offset, None);
        let expected: Vec<u8> = if expected_length == 0 {
            Vec::new()
        } else {
            std::iter::repeat_n(u16::from(b'A'), value_length - 1)
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect()
        };
        assert_eq!(value.value, expected);
    }
}

#[test]
fn public_export_keeps_ne_root_queries_raw() {
    let block = fixture(32);
    for path in [None, Some(&[][..]), Some(&[0][..]), Some(&[92, 0][..])] {
        let value = ver_query_value_w_export(Some(&block), path).unwrap();
        assert_eq!(value.len, 52);
        assert!(!value.is_text);
        assert_eq!(value.offset, Some(20));
        assert_eq!(value.value, block[20..72]);
    }
}
