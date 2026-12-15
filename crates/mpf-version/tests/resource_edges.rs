//! Wine 11.22 `dlls/kernelbase/version.c:409-433`: NE lookup returns at the
//! first matching name, without inspecting the rest of the advertised entries.

use mpf_version::{
    get_file_version_info_ex_w, read_version_resource, read_version_resource_ne, version_info_size,
};

const NE_AT: usize = 0x40;
const TABLE_AT: usize = 0x80;
const RESOURCE_AT: usize = 0x100;
const PAYLOAD_LEN: usize = 72;

fn word(bytes: &mut [u8], at: usize, value: u16) {
    bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn dword(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn ne_payload() -> Vec<u8> {
    let mut payload = vec![0; PAYLOAD_LEN];
    word(&mut payload, 0, PAYLOAD_LEN as u16);
    word(&mut payload, 2, 52);
    payload[4..20].copy_from_slice(b"VS_VERSION_INFO\0");
    dword(&mut payload, 20, 0xfeef_04bd);
    dword(&mut payload, 24, 0x0001_0000);
    dword(&mut payload, 28, 0x0002_0003);
    dword(&mut payload, 32, 0x0004_0005);
    payload
}

fn ne_image(name_ids: &[u16], advertised_count: u16) -> Vec<u8> {
    let table_end = TABLE_AT + 2 + 8 + name_ids.len() * 12 + 2;
    assert!(table_end <= RESOURCE_AT);
    let mut image = vec![0; RESOURCE_AT + PAYLOAD_LEN];
    image[..2].copy_from_slice(b"MZ");
    dword(&mut image, 0x3c, NE_AT as u32);
    image[NE_AT..NE_AT + 2].copy_from_slice(b"NE");
    word(&mut image, NE_AT + 0x24, (TABLE_AT - NE_AT) as u16);
    word(&mut image, NE_AT + 0x26, (table_end - NE_AT) as u16);
    word(&mut image, TABLE_AT + 2, 0x8010);
    word(&mut image, TABLE_AT + 4, advertised_count);
    for (index, &id) in name_ids.iter().enumerate() {
        let entry = TABLE_AT + 2 + 8 + index * 12;
        word(&mut image, entry, RESOURCE_AT as u16);
        word(&mut image, entry + 2, PAYLOAD_LEN as u16);
        word(&mut image, entry + 6, id);
    }
    image[RESOURCE_AT..].copy_from_slice(&ne_payload());
    image
}

#[test]
fn ne_lookup_does_not_require_unvisited_declared_names() {
    // All fields read by Wine are present. Only names after the match are absent.
    let cases: &[(u16, &[u16])] = &[(1, &[0x8001]), (2, &[0x8001]), (3, &[0x8002, 0x8001])];
    let payload = ne_payload();
    for &(count, names) in cases {
        let image = ne_image(names, count);
        assert_eq!(
            read_version_resource_ne(&image),
            Some(payload.clone()),
            "advertised count {count}, stored names {names:x?}"
        );
        for localised in [false, true] {
            let block = read_version_resource(&image, localised).expect("matching NE name");
            assert_eq!(block, payload);
            assert_eq!(version_info_size(&block), Some(80));
            let mut output = [0xa5; 80];
            assert!(get_file_version_info_ex_w(&block, &mut output));
            assert_eq!(&output[..PAYLOAD_LEN], payload.as_slice());
            assert_eq!(&output[PAYLOAD_LEN..], &[0xa5; 8]);
        }
    }
}

#[test]
fn ne_lookup_still_bounds_checks_names_it_must_visit() {
    let image = ne_image(&[0x8002], 2);
    assert_eq!(read_version_resource_ne(&image), None);

    let mut skipped_type = ne_image(&[0x8001], 2);
    word(&mut skipped_type, TABLE_AT + 2, 0x800f);
    assert_eq!(read_version_resource_ne(&skipped_type), None);

    let mut partial_name = ne_image(&[0x8001], 1);
    // End the table halfway through the selected entry's name ID. The payload
    // remains in the file, but cannot make missing table fields readable.
    word(&mut partial_name, NE_AT + 0x26, 0x40 + 2 + 8 + 7);
    assert_eq!(read_version_resource_ne(&partial_name), None);
}
