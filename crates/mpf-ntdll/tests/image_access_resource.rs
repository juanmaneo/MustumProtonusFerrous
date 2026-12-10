//! Public byte-slice tests for Wine 11.22 `LdrAccessResource`.
//!
//! Oracle: `dlls/ntdll/resource.c:257-324` and the directory/RVA helpers in
//! `dlls/ntdll/loader.c:4593-4690`. Bounds errors intentionally strengthen Wine's pointer contract.

use mpf_ntdll::image::{ldr_access_resource, ImageMapping, ResourceAccessError};

const NT_OFFSET: usize = 0x80;
const OPTIONAL_OFFSET: usize = NT_OFFSET + 24;
const ENTRY_OFFSET: usize = 0x440;
const PAYLOAD_RVA: u32 = 0x2020;
const PAYLOAD_RAW_OFFSET: usize = 0x620;
const PAYLOAD: &[u8] = b"resource data";

#[derive(Clone, Copy)]
enum PeFormat {
    Pe32,
    Pe32Plus,
}

impl PeFormat {
    fn header_fields(self) -> (u16, u16, usize, usize) {
        match self {
            Self::Pe32 => (0x010B, 0xE0, 92, 96),
            Self::Pe32Plus => (0x020B, 0xF0, 108, 112),
        }
    }

    fn directory_offset(self) -> usize {
        let (_, _, _, directories_offset) = self.header_fields();
        OPTIONAL_OFFSET + directories_offset + 2 * 8
    }

    fn section_offset(self, index: usize) -> usize {
        let (_, optional_size, _, _) = self.header_fields();
        OPTIONAL_OFFSET + usize::from(optional_size) + index * 40
    }
}

fn write_u16(image: &mut [u8], offset: usize, value: u16) {
    image[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(image: &mut [u8], offset: usize, value: u32) {
    image[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_entry(image: &mut [u8], offset: usize, rva: u32, size: u32) {
    write_u32(image, offset, rva);
    write_u32(image, offset + 4, size);
}

fn resource_image(format: PeFormat) -> Vec<u8> {
    let mut image = vec![0; 0x2100];
    let (magic, optional_size, count_offset, _) = format.header_fields();
    write_u16(&mut image, 0, 0x5A4D);
    write_u32(
        &mut image,
        0x3C,
        u32::try_from(NT_OFFSET).expect("fixture NT offset fits a DWORD"),
    );
    write_u32(&mut image, NT_OFFSET, 0x0000_4550);
    write_u16(&mut image, NT_OFFSET + 6, 2);
    write_u16(&mut image, NT_OFFSET + 20, optional_size);
    write_u16(&mut image, OPTIONAL_OFFSET, magic);
    write_u32(&mut image, OPTIONAL_OFFSET + 60, 0x200);
    write_u32(&mut image, OPTIONAL_OFFSET + count_offset, 3);
    write_entry(&mut image, format.directory_offset(), 0x1000, 0x80);

    for (section_index, virtual_address, raw_pointer) in [(0, 0x1000, 0x400), (1, 0x2000, 0x600)] {
        let section_offset = format.section_offset(section_index);
        write_u32(&mut image, section_offset + 12, virtual_address);
        write_u32(&mut image, section_offset + 16, 0x100);
        write_u32(&mut image, section_offset + 20, raw_pointer);
    }

    write_entry(
        &mut image,
        ENTRY_OFFSET,
        PAYLOAD_RVA,
        u32::try_from(PAYLOAD.len()).expect("fixture payload size fits a DWORD"),
    );
    let mapped_offset = usize::try_from(PAYLOAD_RVA).expect("fixture RVA fits usize");
    image[mapped_offset..mapped_offset + PAYLOAD.len()].copy_from_slice(PAYLOAD);
    image[PAYLOAD_RAW_OFFSET..PAYLOAD_RAW_OFFSET + PAYLOAD.len()].copy_from_slice(PAYLOAD);
    image
}

#[test]
fn mapped_pe32_and_pe32_plus_resources_borrow_exact_payloads() {
    for format in [PeFormat::Pe32, PeFormat::Pe32Plus] {
        let image = resource_image(format);
        let data = ldr_access_resource(&image, ImageMapping::MappedImage, ENTRY_OFFSET)
            .expect("a mapped image resource should resolve");
        assert_eq!(
            data, PAYLOAD,
            "the declared payload should be returned in full"
        );
        let mapped_offset = usize::try_from(PAYLOAD_RVA).expect("fixture RVA fits usize");
        assert_eq!(
            data.as_ptr(),
            image[mapped_offset..].as_ptr(),
            "the result should borrow the mapped bytes, not copy or translate them",
        );
    }
}

#[test]
fn datafile_payload_uses_its_own_section_not_the_resource_directory_section() {
    for format in [PeFormat::Pe32, PeFormat::Pe32Plus] {
        let mut image = resource_image(format);
        image.truncate(0x700);
        let data = ldr_access_resource(&image, ImageMapping::DataFile, ENTRY_OFFSET)
            .expect("a tagged data file should translate the payload RVA independently");
        assert_eq!(
            data, PAYLOAD,
            "raw-file data should match the resource payload"
        );
        assert_eq!(
            data.as_ptr(),
            image[PAYLOAD_RAW_OFFSET..].as_ptr(),
            "a tagged data file should borrow the translated raw offset",
        );
    }
}

#[test]
fn an_untagged_file_handle_is_treated_as_an_image() {
    let image = resource_image(PeFormat::Pe32Plus);
    let data = ldr_access_resource(&image, ImageMapping::MappedFile, ENTRY_OFFSET)
        .expect("Wine forces image semantics for an untagged resource handle");
    let mapped_offset = usize::try_from(PAYLOAD_RVA).expect("fixture RVA fits usize");
    assert_eq!(
        data.as_ptr(),
        image[mapped_offset..].as_ptr(),
        "only the low-bit DataFile tag should enable section translation",
    );
}

#[test]
fn malformed_or_absent_resource_metadata_is_rejected_before_the_entry_is_read() {
    let format = PeFormat::Pe32;
    let (_, _, count_offset, _) = format.header_fields();
    let mut malformed_images = vec![Vec::new()];
    for (offset, value) in [
        (0, 0),
        (0x3C, u32::MAX),
        (NT_OFFSET, 0),
        (OPTIONAL_OFFSET, 0),
        (OPTIONAL_OFFSET + count_offset, 2),
        (format.directory_offset(), 0),
    ] {
        let mut mutated_image = resource_image(format);
        write_u32(&mut mutated_image, offset, value);
        malformed_images.push(mutated_image);
    }
    let complete_image = resource_image(format);
    malformed_images.push(complete_image[..format.directory_offset() + 7].to_vec());

    for malformed_image in malformed_images {
        let error = ldr_access_resource(&malformed_image, ImageMapping::MappedImage, usize::MAX)
            .expect_err("unresolvable resource metadata should take precedence over a bad entry");
        assert_eq!(
            error,
            ResourceAccessError::ResourceDirectoryNotFound,
            "metadata failures should be reported as a missing resource directory",
        );
        assert_eq!(
            error.to_string(),
            "image has no resolvable resource directory",
            "the directory error should explain the failed lookup",
        );
    }
}

#[test]
fn datafile_resource_directory_must_itself_resolve() {
    let mut image = resource_image(PeFormat::Pe32Plus);
    write_u32(&mut image, PeFormat::Pe32Plus.directory_offset(), 0x3000);
    assert_eq!(
        ldr_access_resource(&image, ImageMapping::DataFile, ENTRY_OFFSET),
        Err(ResourceAccessError::ResourceDirectoryNotFound),
        "a tagged file should translate the resource directory before accessing its entry",
    );
}

#[test]
fn truncated_and_overflowing_entry_offsets_are_typed_errors() {
    let image = resource_image(PeFormat::Pe32);
    for entry_offset in (image.len() - 7..=image.len()).chain([usize::MAX]) {
        let error = ldr_access_resource(&image, ImageMapping::MappedImage, entry_offset)
            .expect_err("all eight accessed entry bytes must be backed");
        assert_eq!(
            error,
            ResourceAccessError::DataEntryOutOfBounds {
                offset: entry_offset
            },
            "entry bounds failures should preserve the caller's offset",
        );
        assert_eq!(
            error.to_string(),
            format!("resource data entry at {entry_offset:#x} is not fully backed"),
            "entry diagnostics should identify the bad offset",
        );
    }
}

#[test]
fn only_the_first_eight_entry_bytes_are_required() {
    let mut image = resource_image(PeFormat::Pe32Plus);
    image.truncate(0x700);
    let final_entry_offset = image.len() - 8;
    write_entry(
        &mut image,
        final_entry_offset,
        PAYLOAD_RVA,
        u32::try_from(PAYLOAD.len()).expect("fixture payload size fits a DWORD"),
    );
    assert_eq!(
        ldr_access_resource(&image, ImageMapping::DataFile, final_entry_offset)
            .expect("CodePage and Reserved should not be read"),
        PAYLOAD,
        "an entry outside the resource directory's declared range should still be accepted",
    );
}

#[test]
fn resource_directory_contents_size_and_payload_membership_are_not_validated() {
    let mut image = resource_image(PeFormat::Pe32);
    write_entry(&mut image, PeFormat::Pe32.directory_offset(), u32::MAX, 0);
    assert_eq!(
        ldr_access_resource(&image, ImageMapping::MappedImage, ENTRY_OFFSET)
            .expect("Wine only requires a non-null directory lookup, not readable directory data"),
        PAYLOAD,
        "an unbacked directory pointer and zero directory size should not constrain the payload",
    );
}

#[test]
fn datafile_payloads_require_a_section_even_for_header_rvas_and_empty_payloads() {
    for data_rva in [0, 0x40, 0x2100, u32::MAX] {
        let mut image = resource_image(PeFormat::Pe32Plus);
        write_entry(&mut image, ENTRY_OFFSET, data_rva, 0);
        let error = ldr_access_resource(&image, ImageMapping::DataFile, ENTRY_OFFSET).expect_err(
            "payload translation should use the section table without a header shortcut",
        );
        assert_eq!(
            error,
            ResourceAccessError::UnmappedDataRva { rva: data_rva },
            "section ranges should be half-open and should not include header RVAs",
        );
        assert_eq!(
            error.to_string(),
            format!("resource data RVA {data_rva:#x} has no readable section mapping"),
            "translation diagnostics should include the unmapped RVA",
        );
    }
}

#[test]
fn truncated_payload_section_metadata_is_rejected() {
    let format = PeFormat::Pe32;
    let mut image = resource_image(format);
    write_entry(&mut image, 0x40, PAYLOAD_RVA, 1);
    image.truncate(format.section_offset(1) + 15);
    assert_eq!(
        ldr_access_resource(&image, ImageMapping::DataFile, 0x40),
        Err(ResourceAccessError::UnmappedDataRva { rva: PAYLOAD_RVA }),
        "a readable resource section should not hide a truncated payload section",
    );
}

#[test]
fn a_translated_but_unbacked_payload_is_a_bounds_error() {
    let mut image = resource_image(PeFormat::Pe32Plus);
    write_u32(
        &mut image,
        PeFormat::Pe32Plus.section_offset(1) + 20,
        0x2200,
    );
    assert_eq!(
        ldr_access_resource(&image, ImageMapping::DataFile, ENTRY_OFFSET),
        Err(ResourceAccessError::DataOutOfBounds {
            rva: PAYLOAD_RVA,
            size: u32::try_from(PAYLOAD.len()).expect("fixture payload size fits a DWORD"),
        }),
        "successful RVA translation must not expose bytes beyond the backing slice",
    );
}

#[test]
fn the_last_backed_byte_is_valid_but_one_byte_past_it_is_not() {
    for mapping in [ImageMapping::MappedImage, ImageMapping::DataFile] {
        let mut image = resource_image(PeFormat::Pe32);
        let last_offset = match mapping {
            ImageMapping::DataFile => {
                image.truncate(0x700);
                0x6FF
            }
            _ => 0x20FF,
        };
        image[last_offset] = 0xA5;
        write_entry(&mut image, ENTRY_OFFSET, 0x20FF, 1);
        assert_eq!(
            ldr_access_resource(&image, mapping, ENTRY_OFFSET)
                .expect("a payload may end exactly at the backing boundary"),
            &[0xA5],
            "the final backed byte should be accessible",
        );
        write_entry(&mut image, ENTRY_OFFSET, 0x20FF, 2);
        assert_eq!(
            ldr_access_resource(&image, mapping, ENTRY_OFFSET),
            Err(ResourceAccessError::DataOutOfBounds {
                rva: 0x20FF,
                size: 2
            }),
            "a payload extending one byte past the backing should fail",
        );
    }
}

#[test]
fn empty_payloads_can_start_at_eof_but_not_beyond() {
    let mut image = resource_image(PeFormat::Pe32Plus);
    let eof_rva = u32::try_from(image.len()).expect("fixture length fits a DWORD");
    write_entry(&mut image, ENTRY_OFFSET, eof_rva, 0);
    assert_eq!(
        ldr_access_resource(&image, ImageMapping::MappedImage, ENTRY_OFFSET)
            .expect("an empty mapped payload may point one past the final byte"),
        &[],
        "a zero-size payload at EOF should return an empty borrow",
    );
    write_entry(&mut image, ENTRY_OFFSET, eof_rva + 1, 0);
    assert_eq!(
        ldr_access_resource(&image, ImageMapping::MappedImage, ENTRY_OFFSET),
        Err(ResourceAccessError::DataOutOfBounds {
            rva: eof_rva + 1,
            size: 0
        }),
        "an empty payload must not make an out-of-bounds start valid",
    );
}

#[test]
fn translated_empty_payloads_can_start_at_eof_if_the_section_covers_the_rva() {
    let mut image = resource_image(PeFormat::Pe32);
    image.truncate(0x700);
    write_u32(&mut image, PeFormat::Pe32.section_offset(1) + 16, 0x101);
    write_entry(&mut image, ENTRY_OFFSET, 0x2100, 0);
    assert_eq!(
        ldr_access_resource(&image, ImageMapping::DataFile, ENTRY_OFFSET)
            .expect("a mapped empty raw payload may start at the backing boundary"),
        &[],
        "a zero-size raw-file payload should not require a backed data byte",
    );
}

#[test]
fn maximum_rvas_and_sizes_do_not_wrap_or_truncate() {
    for (data_rva, data_size) in [(u32::MAX, 1), (PAYLOAD_RVA, u32::MAX), (u32::MAX, u32::MAX)] {
        let mut image = resource_image(PeFormat::Pe32);
        write_entry(&mut image, ENTRY_OFFSET, data_rva, data_size);
        let error = ldr_access_resource(&image, ImageMapping::MappedImage, ENTRY_OFFSET)
            .expect_err("maximum DWORD fields must not wrap into a valid payload");
        assert_eq!(
            error,
            ResourceAccessError::DataOutOfBounds {
                rva: data_rva,
                size: data_size
            },
            "bounds errors should retain the complete declared RVA and size",
        );
        assert_eq!(
            error.to_string(),
            format!("resource data at RVA {data_rva:#x} with size {data_size} is not fully backed"),
            "payload diagnostics should identify the full unbacked range",
        );
    }
}

#[test]
fn a_zero_payload_rva_is_not_a_missing_resource_for_mapped_images() {
    let mut image = resource_image(PeFormat::Pe32);
    write_entry(&mut image, ENTRY_OFFSET, 0, 2);
    assert_eq!(
        ldr_access_resource(&image, ImageMapping::MappedImage, ENTRY_OFFSET)
            .expect("Wine adds OffsetToData to the image base even when the RVA is zero"),
        b"MZ",
        "a zero payload RVA should resolve to the image base, unlike a zero directory RVA",
    );
}
