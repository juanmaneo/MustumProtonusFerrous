//! Public tests for Wine `RtlImageRvaToVa` behavior.

use mpf_ntdll::image::{rtl_image_nt_header, rtl_image_rva_to_va};

const DOS_SIGNATURE: u16 = 0x5A4D;
const NT_SIGNATURE: u32 = 0x0000_4550;
const NT_HEADER_OFFSET: usize = 0x80;
const OPTIONAL_HEADER_SIZE: u16 = 0xE0;
const NT_HEADER_PREFIX_SIZE: usize = 24;
const SECTION_HEADER_SIZE: usize = 40;

#[derive(Clone, Copy)]
struct SectionFixture {
    virtual_address: u32,
    raw_data_size: u32,
    raw_data_pointer: u32,
}

fn section_header_offset(section_index: usize) -> usize {
    NT_HEADER_OFFSET
        + NT_HEADER_PREFIX_SIZE
        + usize::from(OPTIONAL_HEADER_SIZE)
        + section_index * SECTION_HEADER_SIZE
}

fn image_with_sections(sections: &[SectionFixture]) -> Vec<u8> {
    let first_section_offset = section_header_offset(0);
    let section_table_end = first_section_offset + sections.len() * SECTION_HEADER_SIZE;
    let raw_data_end = sections
        .iter()
        .fold(section_table_end, |current_end, section| {
            current_end.max(section.raw_data_pointer as usize + section.raw_data_size as usize)
        });
    let mut image_bytes = vec![0xCC; raw_data_end];
    image_bytes[..2].copy_from_slice(&DOS_SIGNATURE.to_le_bytes());
    image_bytes[0x3C..0x40].copy_from_slice(&(NT_HEADER_OFFSET as u32).to_le_bytes());
    image_bytes[NT_HEADER_OFFSET..NT_HEADER_OFFSET + 4]
        .copy_from_slice(&NT_SIGNATURE.to_le_bytes());

    let file_header_offset = NT_HEADER_OFFSET + 4;
    image_bytes[file_header_offset + 2..file_header_offset + 4]
        .copy_from_slice(&(sections.len() as u16).to_le_bytes());
    image_bytes[file_header_offset + 16..file_header_offset + 18]
        .copy_from_slice(&OPTIONAL_HEADER_SIZE.to_le_bytes());

    for (section_index, section) in sections.iter().enumerate() {
        let header_offset = section_header_offset(section_index);
        image_bytes[header_offset + 12..header_offset + 16]
            .copy_from_slice(&section.virtual_address.to_le_bytes());
        image_bytes[header_offset + 16..header_offset + 20]
            .copy_from_slice(&section.raw_data_size.to_le_bytes());
        image_bytes[header_offset + 20..header_offset + 24]
            .copy_from_slice(&section.raw_data_pointer.to_le_bytes());
    }
    image_bytes
}

fn two_section_image() -> Vec<u8> {
    image_with_sections(&[
        SectionFixture {
            virtual_address: 0x1000,
            raw_data_size: 0x100,
            raw_data_pointer: 0x200,
        },
        SectionFixture {
            virtual_address: 0x2000,
            raw_data_size: 0x80,
            raw_data_pointer: 0x400,
        },
    ])
}

#[test]
fn rtl_image_rva_to_va_maps_to_raw_data_and_updates_the_section_cache() {
    let mut image_bytes = two_section_image();
    image_bytes[0x210..0x214].copy_from_slice(b"ONE!");
    let nt_header_offset = rtl_image_nt_header(Some(&image_bytes));
    let mut section_cache = None;

    assert_eq!(
        rtl_image_rva_to_va(
            Some(&image_bytes),
            nt_header_offset,
            0x1010,
            Some(&mut section_cache),
        ),
        Some(0x210)
    );
    assert_eq!(section_cache, Some(section_header_offset(0)));
    assert_eq!(image_bytes.get(0x210..0x214), Some(&b"ONE!"[..]));
}

#[test]
fn rtl_image_rva_to_va_reuses_a_matching_cache_without_an_nt_header() {
    let image_bytes = two_section_image();
    let second_section_offset = section_header_offset(1);
    let mut section_cache = Some(second_section_offset);

    assert_eq!(
        rtl_image_rva_to_va(Some(&image_bytes), None, 0x2020, Some(&mut section_cache),),
        Some(0x420)
    );
    assert_eq!(section_cache, Some(second_section_offset));
}

#[test]
fn rtl_image_rva_to_va_replaces_a_readable_but_nonmatching_cached_section() {
    let image_bytes = two_section_image();
    let nt_header_offset = rtl_image_nt_header(Some(&image_bytes));
    let second_section_offset = section_header_offset(1);
    let mut section_cache = Some(section_header_offset(0));

    assert_eq!(
        rtl_image_rva_to_va(
            Some(&image_bytes),
            nt_header_offset,
            0x2020,
            Some(&mut section_cache),
        ),
        Some(0x420)
    );
    assert_eq!(section_cache, Some(second_section_offset));
}

#[test]
fn rtl_image_rva_to_va_uses_no_cache_and_leaves_old_cache_unchanged_on_miss() {
    let image_bytes = two_section_image();
    let nt_header_offset = rtl_image_nt_header(Some(&image_bytes));
    let first_section_offset = section_header_offset(0);

    assert_eq!(
        rtl_image_rva_to_va(Some(&image_bytes), nt_header_offset, 0x1010, None),
        Some(0x210)
    );

    let mut section_cache = Some(first_section_offset);
    assert_eq!(
        rtl_image_rva_to_va(
            Some(&image_bytes),
            nt_header_offset,
            0x3000,
            Some(&mut section_cache),
        ),
        None
    );
    assert_eq!(section_cache, Some(first_section_offset));
}

#[test]
fn rtl_image_rva_to_va_rejects_unreadable_cached_sections_and_truncated_raw_offsets() {
    let image_bytes = two_section_image();
    let nt_header_offset = rtl_image_nt_header(Some(&image_bytes));
    let mut unreadable_cache = Some(usize::MAX);

    assert_eq!(
        rtl_image_rva_to_va(
            Some(&image_bytes),
            nt_header_offset,
            0x1010,
            Some(&mut unreadable_cache),
        ),
        None
    );
    assert_eq!(unreadable_cache, Some(usize::MAX));

    let single_section_image = image_with_sections(&[SectionFixture {
        virtual_address: 0x1000,
        raw_data_size: 0x20,
        raw_data_pointer: 0x200,
    }]);
    let section_offset = section_header_offset(0);
    let mut truncated_pointer_field = single_section_image;
    truncated_pointer_field.truncate(section_offset + 20);
    let mut section_cache = None;

    assert_eq!(
        rtl_image_rva_to_va(
            Some(&truncated_pointer_field),
            Some(NT_HEADER_OFFSET),
            0x1000,
            Some(&mut section_cache),
        ),
        None
    );
    assert_eq!(section_cache, None);
}
