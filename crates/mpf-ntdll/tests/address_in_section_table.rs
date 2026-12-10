//! Public tests for Wine `RtlAddressInSectionTable` behavior.

use mpf_ntdll::image::rtl_address_in_section_table;

const NT_HEADER_OFFSET: usize = 0x80;
const NT_HEADER_PREFIX_SIZE: usize = 24;
const OPTIONAL_HEADER_SIZE: u16 = 0xE0;
const SECTION_HEADER_SIZE: usize = 40;

fn write_u16(image_bytes: &mut [u8], offset: usize, value: u16) {
    image_bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(image_bytes: &mut [u8], offset: usize, value: u32) {
    image_bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn image_with_one_section() -> Vec<u8> {
    let section_header_offset =
        NT_HEADER_OFFSET + NT_HEADER_PREFIX_SIZE + usize::from(OPTIONAL_HEADER_SIZE);
    let image_size = section_header_offset + SECTION_HEADER_SIZE;
    let mut image_bytes = vec![0; image_size];
    let file_header_offset = NT_HEADER_OFFSET + 4;
    write_u16(&mut image_bytes, file_header_offset + 2, 1);
    write_u16(
        &mut image_bytes,
        file_header_offset + 16,
        OPTIONAL_HEADER_SIZE,
    );
    write_u32(&mut image_bytes, section_header_offset + 12, 0x1000);
    write_u32(&mut image_bytes, section_header_offset + 16, 0x100);
    write_u32(&mut image_bytes, section_header_offset + 20, 0x400);
    image_bytes
}

#[test]
fn address_in_section_table_translates_an_rva_to_raw_file_offset() {
    let image_bytes = image_with_one_section();

    assert_eq!(
        rtl_address_in_section_table(Some(&image_bytes), Some(NT_HEADER_OFFSET), 0x1020),
        Some(0x420),
        "an RVA inside a section should resolve to its raw-file offset",
    );
}

#[test]
fn address_in_section_table_rejects_missing_metadata_and_unmatched_rvas() {
    let image_bytes = image_with_one_section();

    assert_eq!(
        rtl_address_in_section_table(None, Some(NT_HEADER_OFFSET), 0x1020),
        None,
        "a missing image should not resolve an RVA",
    );
    assert_eq!(
        rtl_address_in_section_table(Some(&image_bytes), None, 0x1020),
        None,
        "a missing NT-header offset should not resolve an RVA",
    );
    assert_eq!(
        rtl_address_in_section_table(Some(&image_bytes), Some(NT_HEADER_OFFSET), 0x2000),
        None,
        "an RVA outside every section should not resolve",
    );
}
