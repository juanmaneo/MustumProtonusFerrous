//! Public tests for Wine `RtlImageDirectoryEntryToData` behavior.

use mpf_ntdll::image::{rtl_image_directory_entry_to_data, ImageMapping};

const DOS_SIGNATURE: u16 = 0x5A4D;
const NT_SIGNATURE: u32 = 0x0000_4550;
const NT_HEADER_OFFSET: usize = 0x80;
const NT_HEADER_PREFIX_SIZE: usize = 24;
const SECTION_HEADER_SIZE: usize = 40;
const OPTIONAL_HEADER_SIZE_OF_HEADERS_OFFSET: usize = 60;
const IMAGE_DATA_DIRECTORY_ENTRY_SIZE: usize = 8;
const IMAGE_DATA_DIRECTORY_SIZE_OFFSET: usize = 4;

#[derive(Clone, Copy)]
enum PeFormat {
    Pe32,
    Pe32Plus,
}

impl PeFormat {
    fn optional_header_size(self) -> u16 {
        match self {
            Self::Pe32 => 0xE0,
            Self::Pe32Plus => 0xF0,
        }
    }

    fn optional_header_magic(self) -> u16 {
        match self {
            Self::Pe32 => 0x010B,
            Self::Pe32Plus => 0x020B,
        }
    }

    fn number_of_rva_and_sizes_offset(self) -> usize {
        match self {
            Self::Pe32 => 92,
            Self::Pe32Plus => 108,
        }
    }

    fn data_directory_offset(self) -> usize {
        match self {
            Self::Pe32 => 96,
            Self::Pe32Plus => 112,
        }
    }
}

#[derive(Clone, Copy)]
struct SectionFixture {
    virtual_address: u32,
    raw_data_size: u32,
    raw_data_pointer: u32,
}

fn optional_header_offset() -> usize {
    NT_HEADER_OFFSET + NT_HEADER_PREFIX_SIZE
}

fn section_header_offset(format: PeFormat, section_index: usize) -> usize {
    NT_HEADER_OFFSET
        + NT_HEADER_PREFIX_SIZE
        + usize::from(format.optional_header_size())
        + section_index * SECTION_HEADER_SIZE
}

fn write_u16(image_bytes: &mut [u8], offset: usize, value: u16) {
    image_bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(image_bytes: &mut [u8], offset: usize, value: u32) {
    image_bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn image_with_directory(
    format: PeFormat,
    directory_index: u16,
    number_of_directories: u32,
    directory_rva: u32,
    directory_size: u32,
    size_of_headers: u32,
    sections: &[SectionFixture],
) -> Vec<u8> {
    let first_section_header_offset = section_header_offset(format, 0);
    let section_table_end = first_section_header_offset + sections.len() * SECTION_HEADER_SIZE;
    let mut image_bytes = vec![0; section_table_end];
    let nt_header_offset_u32 =
        u32::try_from(NT_HEADER_OFFSET).expect("the fixture NT-header offset fits in the PE field");
    write_u16(&mut image_bytes, 0, DOS_SIGNATURE);
    write_u32(&mut image_bytes, 0x3C, nt_header_offset_u32);
    write_u32(&mut image_bytes, NT_HEADER_OFFSET, NT_SIGNATURE);

    let file_header_offset = NT_HEADER_OFFSET + 4;
    let section_count =
        u16::try_from(sections.len()).expect("fixture section count fits in the PE field");
    write_u16(&mut image_bytes, file_header_offset + 2, section_count);
    write_u16(
        &mut image_bytes,
        file_header_offset + 16,
        format.optional_header_size(),
    );

    let optional_header_base = optional_header_offset();
    write_u16(
        &mut image_bytes,
        optional_header_base,
        format.optional_header_magic(),
    );
    write_u32(
        &mut image_bytes,
        optional_header_base + OPTIONAL_HEADER_SIZE_OF_HEADERS_OFFSET,
        size_of_headers,
    );
    write_u32(
        &mut image_bytes,
        optional_header_base + format.number_of_rva_and_sizes_offset(),
        number_of_directories,
    );

    let directory_offset = optional_header_base
        + format.data_directory_offset()
        + usize::from(directory_index) * IMAGE_DATA_DIRECTORY_ENTRY_SIZE;
    write_u32(&mut image_bytes, directory_offset, directory_rva);
    write_u32(
        &mut image_bytes,
        directory_offset + IMAGE_DATA_DIRECTORY_SIZE_OFFSET,
        directory_size,
    );

    for (section_index, section) in sections.iter().enumerate() {
        let header_offset = section_header_offset(format, section_index);
        write_u32(
            &mut image_bytes,
            header_offset + 12,
            section.virtual_address,
        );
        write_u32(&mut image_bytes, header_offset + 16, section.raw_data_size);
        write_u32(
            &mut image_bytes,
            header_offset + 20,
            section.raw_data_pointer,
        );
    }
    image_bytes
}

#[test]
fn mapped_image_returns_directory_rvas_for_pe32_and_pe32_plus() {
    for format in [PeFormat::Pe32, PeFormat::Pe32Plus] {
        let image_bytes = image_with_directory(format, 3, 4, 0x9876, 0x40, 0x100, &[]);
        let mut size = 0xDEAD_BEEF;

        assert_eq!(
            rtl_image_directory_entry_to_data(
                Some(&image_bytes),
                ImageMapping::MappedImage,
                3,
                &mut size,
            ),
            Some(0x9876),
            "a loaded image directory should resolve to its RVA",
        );
        assert_eq!(size, 0x40, "the selected directory size should be written");
    }
}

#[test]
fn file_mapping_returns_header_rvas_without_section_translation() {
    let image_bytes = image_with_directory(PeFormat::Pe32, 0, 1, 0x1F0, 0x30, 0x200, &[]);
    let mut size = 0;

    assert_eq!(
        rtl_image_directory_entry_to_data(
            Some(&image_bytes),
            ImageMapping::MappedFile,
            0,
            &mut size,
        ),
        Some(0x1F0),
        "a file-layout RVA below SizeOfHeaders should be returned directly",
    );
    assert_eq!(size, 0x30, "the header directory size should be written");
}

#[test]
fn file_and_datafile_mappings_translate_rvas_to_raw_offsets() {
    let section = SectionFixture {
        virtual_address: 0x1000,
        raw_data_size: 0x100,
        raw_data_pointer: 0x9000,
    };
    let image_bytes =
        image_with_directory(PeFormat::Pe32Plus, 1, 2, 0x1020, 0x80, 0x400, &[section]);

    for mapping in [ImageMapping::MappedFile, ImageMapping::DataFile] {
        let mut size = 0;
        assert_eq!(
            rtl_image_directory_entry_to_data(Some(&image_bytes), mapping, 1, &mut size),
            Some(0x9020),
            "file-layout and tagged data-file modules should map section RVAs to raw data",
        );
        assert_eq!(
            size, 0x80,
            "the translated directory size should be written"
        );
    }
}

#[test]
fn pretranslation_file_failures_still_write_the_directory_size() {
    let image_bytes = image_with_directory(PeFormat::Pe32, 0, 1, 0x3000, 0x40, 0x200, &[]);
    let mut size = 0xDEAD_BEEF;

    assert_eq!(
        rtl_image_directory_entry_to_data(
            Some(&image_bytes),
            ImageMapping::MappedFile,
            0,
            &mut size,
        ),
        None,
        "an RVA outside headers with no matching section should not resolve",
    );
    assert_eq!(
        size, 0x40,
        "Wine writes the directory size before attempting file-layout translation",
    );
}

#[test]
fn absent_and_invalid_directories_leave_the_size_unchanged() {
    let mut size = 0xDEAD_BEEF;
    assert_eq!(
        rtl_image_directory_entry_to_data(None, ImageMapping::MappedImage, 0, &mut size),
        None,
        "an absent module should not resolve a directory",
    );
    assert_eq!(size, 0xDEAD_BEEF, "an absent module should not modify size");

    let mut invalid_signature_image =
        image_with_directory(PeFormat::Pe32, 0, 1, 0x1000, 0x40, 0x200, &[]);
    write_u32(&mut invalid_signature_image, NT_HEADER_OFFSET, 0xDEAD_BEEF);
    assert_eq!(
        rtl_image_directory_entry_to_data(
            Some(&invalid_signature_image),
            ImageMapping::MappedImage,
            0,
            &mut size,
        ),
        None,
        "an invalid NT signature should not resolve a directory",
    );
    assert_eq!(
        size, 0xDEAD_BEEF,
        "an invalid NT signature should not modify size"
    );

    let mut unsupported_image =
        image_with_directory(PeFormat::Pe32, 0, 1, 0x1000, 0x40, 0x200, &[]);
    let optional_header_magic_offset = optional_header_offset();
    write_u16(&mut unsupported_image, optional_header_magic_offset, 0x9999);
    assert_eq!(
        rtl_image_directory_entry_to_data(
            Some(&unsupported_image),
            ImageMapping::MappedImage,
            0,
            &mut size,
        ),
        None,
        "an unsupported optional-header magic should not resolve a directory",
    );
    assert_eq!(
        size, 0xDEAD_BEEF,
        "unsupported headers should not modify size"
    );

    let out_of_range_image = image_with_directory(PeFormat::Pe32, 1, 1, 0x1000, 0x40, 0x200, &[]);
    assert_eq!(
        rtl_image_directory_entry_to_data(
            Some(&out_of_range_image),
            ImageMapping::MappedImage,
            1,
            &mut size,
        ),
        None,
        "a directory index at NumberOfRvaAndSizes should be rejected",
    );
    assert_eq!(
        size, 0xDEAD_BEEF,
        "an out-of-range directory should not modify size"
    );

    let empty_directory_image = image_with_directory(PeFormat::Pe32, 0, 1, 0, 0x40, 0x200, &[]);
    assert_eq!(
        rtl_image_directory_entry_to_data(
            Some(&empty_directory_image),
            ImageMapping::MappedImage,
            0,
            &mut size,
        ),
        None,
        "a directory with a zero RVA should not resolve",
    );
    assert_eq!(
        size, 0xDEAD_BEEF,
        "a zero-RVA directory should not modify size"
    );
}

#[test]
fn truncated_optional_header_and_directory_fields_return_none() {
    let mut image_bytes = image_with_directory(PeFormat::Pe32, 0, 1, 0x1000, 0x40, 0x200, &[]);
    let optional_header_base = optional_header_offset();
    let mut size = 0xDEAD_BEEF;

    image_bytes.truncate(optional_header_base);
    assert_eq!(
        rtl_image_directory_entry_to_data(
            Some(&image_bytes),
            ImageMapping::MappedImage,
            0,
            &mut size,
        ),
        None,
        "a truncated optional-header magic should return no directory",
    );
    assert_eq!(size, 0xDEAD_BEEF, "a missing magic should not modify size");

    let complete_image = image_with_directory(PeFormat::Pe32, 0, 1, 0x1000, 0x40, 0x200, &[]);
    let number_of_directories_end =
        optional_header_base + PeFormat::Pe32.number_of_rva_and_sizes_offset() + 4;
    let truncated_count = complete_image[..number_of_directories_end - 1].to_vec();
    assert_eq!(
        rtl_image_directory_entry_to_data(
            Some(&truncated_count),
            ImageMapping::MappedImage,
            0,
            &mut size,
        ),
        None,
        "a truncated NumberOfRvaAndSizes field should return no directory",
    );
    assert_eq!(
        size, 0xDEAD_BEEF,
        "a missing directory count should not modify size"
    );

    let directory_address = optional_header_base + PeFormat::Pe32.data_directory_offset();
    let truncated_rva = complete_image[..directory_address].to_vec();
    assert_eq!(
        rtl_image_directory_entry_to_data(
            Some(&truncated_rva),
            ImageMapping::MappedImage,
            0,
            &mut size,
        ),
        None,
        "a truncated directory RVA should return no directory",
    );
    assert_eq!(
        size, 0xDEAD_BEEF,
        "a missing directory RVA should not modify size"
    );

    let truncated_size =
        complete_image[..directory_address + IMAGE_DATA_DIRECTORY_SIZE_OFFSET].to_vec();
    assert_eq!(
        rtl_image_directory_entry_to_data(
            Some(&truncated_size),
            ImageMapping::MappedImage,
            0,
            &mut size,
        ),
        None,
        "a truncated directory size should return no directory",
    );
    assert_eq!(
        size, 0xDEAD_BEEF,
        "a missing directory size should not modify size"
    );
}

#[test]
fn failed_section_translation_preserves_wines_size_write_order() {
    let section = SectionFixture {
        virtual_address: 0x1000,
        raw_data_size: 0x100,
        raw_data_pointer: 0x9000,
    };
    let complete_image =
        image_with_directory(PeFormat::Pe32, 0, 1, 0x1020, 0x70, 0x200, &[section]);
    let section_offset = section_header_offset(PeFormat::Pe32, 0);
    let truncated_section = complete_image[..section_offset + 20].to_vec();
    let mut size = 0xDEAD_BEEF;

    assert_eq!(
        rtl_image_directory_entry_to_data(
            Some(&truncated_section),
            ImageMapping::MappedFile,
            0,
            &mut size,
        ),
        None,
        "a truncated PointerToRawData field should prevent file-offset translation",
    );
    assert_eq!(
        size, 0x70,
        "the directory size should remain written after section translation fails",
    );
}
