//! Public tests for Wine `RtlImageRvaToSection` behavior.

use mpf_ntdll::image::{rtl_image_nt_header, rtl_image_rva_to_section};

const DOS_SIGNATURE: u16 = 0x5A4D;
const NT_SIGNATURE: u32 = 0x0000_4550;
const NT_HEADER_OFFSET: usize = 0x80;
const NT_HEADER_PREFIX_SIZE: usize = 4 + FILE_HEADER_SIZE;
const FILE_HEADER_SIZE: usize = 20;
const SECTION_HEADER_SIZE: usize = 40;

#[derive(Clone, Copy)]
struct SectionFixture {
    virtual_size: u32,
    virtual_address: u32,
    raw_data_size: u32,
}

fn section_header_offset(optional_header_size: u16, section_index: usize) -> usize {
    NT_HEADER_OFFSET
        + NT_HEADER_PREFIX_SIZE
        + usize::from(optional_header_size)
        + section_index * SECTION_HEADER_SIZE
}

fn image_with_sections(optional_header_size: u16, sections: &[SectionFixture]) -> Vec<u8> {
    let first_section_offset = section_header_offset(optional_header_size, 0);
    let image_length = first_section_offset + sections.len() * SECTION_HEADER_SIZE;
    let mut image_bytes = vec![0xCC; image_length];
    image_bytes[..2].copy_from_slice(&DOS_SIGNATURE.to_le_bytes());
    image_bytes[0x3C..0x40].copy_from_slice(&(NT_HEADER_OFFSET as u32).to_le_bytes());
    image_bytes[NT_HEADER_OFFSET..NT_HEADER_OFFSET + 4]
        .copy_from_slice(&NT_SIGNATURE.to_le_bytes());

    let file_header_offset = NT_HEADER_OFFSET + 4;
    image_bytes[file_header_offset + 2..file_header_offset + 4]
        .copy_from_slice(&(sections.len() as u16).to_le_bytes());
    image_bytes[file_header_offset + 16..file_header_offset + 18]
        .copy_from_slice(&optional_header_size.to_le_bytes());

    for (section_index, section) in sections.iter().enumerate() {
        let header_offset = section_header_offset(optional_header_size, section_index);
        image_bytes[header_offset + 8..header_offset + 12]
            .copy_from_slice(&section.virtual_size.to_le_bytes());
        image_bytes[header_offset + 12..header_offset + 16]
            .copy_from_slice(&section.virtual_address.to_le_bytes());
        image_bytes[header_offset + 16..header_offset + 20]
            .copy_from_slice(&section.raw_data_size.to_le_bytes());
    }
    image_bytes
}

#[test]
fn rtl_image_rva_to_section_uses_optional_header_size_and_raw_data_range() {
    let optional_header_size = 0xE0;
    let image_bytes = image_with_sections(
        optional_header_size,
        &[
            SectionFixture {
                virtual_size: 0x500,
                virtual_address: 0x1000,
                raw_data_size: 0x200,
            },
            SectionFixture {
                virtual_size: 0x100,
                virtual_address: 0x2000,
                raw_data_size: 0x100,
            },
        ],
    );
    let nt_header_offset = rtl_image_nt_header(Some(&image_bytes));
    let first_section_offset = section_header_offset(optional_header_size, 0);
    let second_section_offset = section_header_offset(optional_header_size, 1);

    assert_eq!(
        rtl_image_rva_to_section(Some(&image_bytes), nt_header_offset, 0x1000),
        Some(first_section_offset)
    );
    assert_eq!(
        rtl_image_rva_to_section(Some(&image_bytes), nt_header_offset, 0x11FF),
        Some(first_section_offset)
    );
    assert_eq!(
        rtl_image_rva_to_section(Some(&image_bytes), nt_header_offset, 0x1200),
        None,
        "the raw-data range is end-exclusive and does not use VirtualSize"
    );
    assert_eq!(
        rtl_image_rva_to_section(Some(&image_bytes), nt_header_offset, 0x2000),
        Some(second_section_offset)
    );
}

#[test]
fn rtl_image_rva_to_section_returns_the_first_matching_section() {
    let optional_header_size = 0xF0;
    let image_bytes = image_with_sections(
        optional_header_size,
        &[
            SectionFixture {
                virtual_size: 0x200,
                virtual_address: 0x3000,
                raw_data_size: 0x200,
            },
            SectionFixture {
                virtual_size: 0x400,
                virtual_address: 0x3000,
                raw_data_size: 0x400,
            },
        ],
    );
    let nt_header_offset = rtl_image_nt_header(Some(&image_bytes));

    assert_eq!(
        rtl_image_rva_to_section(Some(&image_bytes), nt_header_offset, 0x3100),
        Some(section_header_offset(optional_header_size, 0))
    );
}

#[test]
fn rtl_image_rva_to_section_does_not_recheck_the_nt_signature() {
    let optional_header_size = 0xE0;
    let mut image_bytes = image_with_sections(
        optional_header_size,
        &[SectionFixture {
            virtual_size: 0x100,
            virtual_address: 0x4000,
            raw_data_size: 0x100,
        }],
    );
    image_bytes[NT_HEADER_OFFSET..NT_HEADER_OFFSET + 4].fill(0);

    assert_eq!(
        rtl_image_rva_to_section(Some(&image_bytes), Some(NT_HEADER_OFFSET), 0x4080),
        Some(section_header_offset(optional_header_size, 0))
    );
}

#[test]
fn rtl_image_rva_to_section_returns_none_for_missing_inputs_and_no_match() {
    let image_bytes = image_with_sections(
        0xE0,
        &[SectionFixture {
            virtual_size: 0x100,
            virtual_address: 0x1000,
            raw_data_size: 0x100,
        }],
    );
    let nt_header_offset = rtl_image_nt_header(Some(&image_bytes));

    assert_eq!(
        rtl_image_rva_to_section(None, nt_header_offset, 0x1000),
        None
    );
    assert_eq!(
        rtl_image_rva_to_section(Some(&image_bytes), None, 0x1000),
        None
    );
    assert_eq!(
        rtl_image_rva_to_section(Some(&image_bytes), nt_header_offset, 0x0FFF),
        None
    );
    assert_eq!(
        rtl_image_rva_to_section(Some(&image_bytes), nt_header_offset, 0x1100),
        None
    );
}

#[test]
fn rtl_image_rva_to_section_safely_rejects_truncated_headers_and_sections() {
    let mut short_file_header = vec![0; NT_HEADER_OFFSET + 7];
    assert_eq!(
        rtl_image_rva_to_section(Some(&short_file_header), Some(NT_HEADER_OFFSET), 0x1000),
        None
    );

    let mut short_optional_header_size = vec![0; NT_HEADER_OFFSET + 21];
    short_optional_header_size[NT_HEADER_OFFSET + 4 + 2..NT_HEADER_OFFSET + 4 + 4]
        .copy_from_slice(&1u16.to_le_bytes());
    assert_eq!(
        rtl_image_rva_to_section(
            Some(&short_optional_header_size),
            Some(NT_HEADER_OFFSET),
            0x1000,
        ),
        None
    );

    short_file_header.resize(NT_HEADER_OFFSET + 22, 0);
    short_file_header[NT_HEADER_OFFSET + 4 + 2..NT_HEADER_OFFSET + 4 + 4]
        .copy_from_slice(&1u16.to_le_bytes());
    short_file_header[NT_HEADER_OFFSET + 4 + 16..NT_HEADER_OFFSET + 4 + 18]
        .copy_from_slice(&0u16.to_le_bytes());
    assert_eq!(
        rtl_image_rva_to_section(Some(&short_file_header), Some(NT_HEADER_OFFSET), 0x1000),
        None
    );

    let optional_header_size = 0;
    let valid_image = image_with_sections(
        optional_header_size,
        &[SectionFixture {
            virtual_size: 0,
            virtual_address: 0x1000,
            raw_data_size: 0x20,
        }],
    );
    let first_section_offset = section_header_offset(optional_header_size, 0);
    let mut missing_raw_size = valid_image.clone();
    missing_raw_size.truncate(first_section_offset + 19);
    assert_eq!(
        rtl_image_rva_to_section(Some(&missing_raw_size), Some(NT_HEADER_OFFSET), 0x1000),
        None
    );

    let mut fields_only = valid_image;
    fields_only.truncate(first_section_offset + 20);
    assert_eq!(
        rtl_image_rva_to_section(Some(&fields_only), Some(NT_HEADER_OFFSET), 0x1000),
        Some(first_section_offset),
        "Wine reads the range fields only and returns that section pointer"
    );
}

#[test]
fn rtl_image_rva_to_section_uses_wrapping_dword_end_arithmetic() {
    let optional_header_size = 0xE0;
    let image_bytes = image_with_sections(
        optional_header_size,
        &[SectionFixture {
            virtual_size: 0x100,
            virtual_address: 0xFFFF_FFF0,
            raw_data_size: 0x40,
        }],
    );
    let nt_header_offset = rtl_image_nt_header(Some(&image_bytes));

    assert_eq!(
        rtl_image_rva_to_section(Some(&image_bytes), nt_header_offset, 0xFFFF_FFF8,),
        None
    );
}
