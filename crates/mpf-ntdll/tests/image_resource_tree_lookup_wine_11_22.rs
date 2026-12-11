//! Safe resource-tree lookup tests against Wine 11.22 `LdrFindResource_U` behavior.

use mpf_ntdll::image::{
    ldr_access_resource, ldr_find_resource_entry, ImageMapping, ResourceIdentifier,
    ResourceLookupError,
};

const NT_HEADER_OFFSET: usize = 0x80;
const OPTIONAL_HEADER_OFFSET: usize = NT_HEADER_OFFSET + 24;
const PE32_OPTIONAL_HEADER_SIZE: u16 = 0xE0;
const RESOURCE_DIRECTORY_OFFSET: usize = OPTIONAL_HEADER_OFFSET + 96 + 2 * 8;
const RESOURCE_DIRECTORY_SIZE_OFFSET: usize = RESOURCE_DIRECTORY_OFFSET + 4;
const FIRST_SECTION_OFFSET: usize = NT_HEADER_OFFSET + 24 + 0xE0;
const SECOND_SECTION_OFFSET: usize = FIRST_SECTION_OFFSET + 40;
const MAPPED_RESOURCE_ROOT: usize = 0x1000;
const FILE_RESOURCE_ROOT: usize = 0x400;
const MAPPED_ENGLISH_DATA: usize = 0x2040;
const MAPPED_JAPANESE_DATA: usize = 0x2050;
const FILE_ENGLISH_DATA: usize = 0x840;
const FILE_JAPANESE_DATA: usize = 0x850;
const RESOURCE_DIRECTORY_SIZE: u32 = 0xD0;
const RESOURCE_ENTRY_DATA_OFFSET: u32 = 0x2040;
const RESOURCE_ENTRY_DATA_SIZE: u32 = 8;
const WIDGET_NAME: [u16; 6] = [0x0057, 0x0069, 0x0064, 0x0067, 0x0065, 0x0074];

fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_resource_tree(bytes: &mut [u8], root: usize) {
    write_u16(bytes, root + 14, 1);
    write_u32(bytes, root + 16, 10);
    write_u32(bytes, root + 20, 0x8000_0040);

    write_u16(bytes, root + 0x40 + 12, 1);
    write_u32(bytes, root + 0x40 + 16, 0x8000_00C0);
    write_u32(bytes, root + 0x40 + 20, 0x8000_0060);

    write_u16(bytes, root + 0x60 + 14, 2);
    write_u32(bytes, root + 0x60 + 16, 0x0409);
    write_u32(bytes, root + 0x60 + 20, 0x0000_00A0);
    write_u32(bytes, root + 0x60 + 24, 0x0411);
    write_u32(bytes, root + 0x60 + 28, 0x0000_00B0);

    write_u32(bytes, root + 0xA0, RESOURCE_ENTRY_DATA_OFFSET);
    write_u32(bytes, root + 0xA0 + 4, RESOURCE_ENTRY_DATA_SIZE);
    write_u32(bytes, root + 0xB0, 0x2050);
    write_u32(bytes, root + 0xB0 + 4, RESOURCE_ENTRY_DATA_SIZE);

    write_u16(bytes, root + 0xC0, 6);
    for (index, unit) in WIDGET_NAME.iter().copied().enumerate() {
        write_u16(bytes, root + 0xC2 + index * 2, unit);
    }
}

fn resource_image() -> Vec<u8> {
    let mut bytes = vec![0; 0x2100];
    write_u16(&mut bytes, 0, 0x5A4D);
    write_u32(&mut bytes, 0x3C, 0x80);
    write_u32(&mut bytes, NT_HEADER_OFFSET, 0x0000_4550);
    write_u16(&mut bytes, NT_HEADER_OFFSET + 6, 2);
    write_u16(&mut bytes, NT_HEADER_OFFSET + 20, PE32_OPTIONAL_HEADER_SIZE);
    write_u16(&mut bytes, OPTIONAL_HEADER_OFFSET, 0x010B);
    write_u32(&mut bytes, OPTIONAL_HEADER_OFFSET + 60, 0x400);
    write_u32(&mut bytes, OPTIONAL_HEADER_OFFSET + 92, 3);
    write_u32(&mut bytes, RESOURCE_DIRECTORY_OFFSET, 0x1000);
    write_u32(
        &mut bytes,
        RESOURCE_DIRECTORY_SIZE_OFFSET,
        RESOURCE_DIRECTORY_SIZE,
    );

    write_u32(&mut bytes, FIRST_SECTION_OFFSET + 12, 0x1000);
    write_u32(&mut bytes, FIRST_SECTION_OFFSET + 16, 0x200);
    write_u32(&mut bytes, FIRST_SECTION_OFFSET + 20, 0x400);
    write_u32(&mut bytes, SECOND_SECTION_OFFSET + 12, 0x2000);
    write_u32(&mut bytes, SECOND_SECTION_OFFSET + 16, 0x100);
    write_u32(&mut bytes, SECOND_SECTION_OFFSET + 20, 0x800);

    write_resource_tree(&mut bytes, MAPPED_RESOURCE_ROOT);
    write_resource_tree(&mut bytes, FILE_RESOURCE_ROOT);
    bytes[MAPPED_ENGLISH_DATA..MAPPED_ENGLISH_DATA + 8].copy_from_slice(b"english!");
    bytes[MAPPED_JAPANESE_DATA..MAPPED_JAPANESE_DATA + 8].copy_from_slice(b"japan!!!");
    bytes[FILE_ENGLISH_DATA..FILE_ENGLISH_DATA + 8].copy_from_slice(b"english!");
    bytes[FILE_JAPANESE_DATA..FILE_JAPANESE_DATA + 8].copy_from_slice(b"japan!!!");
    bytes
}

#[test]
fn mapped_image_lookup_walks_type_name_and_language_then_accesses_the_payload() {
    let bytes = resource_image();
    let language_candidates = [0x0411, 0x0409];
    let data_entry_offset = ldr_find_resource_entry(
        &bytes,
        ImageMapping::MappedImage,
        ResourceIdentifier::Id(10),
        ResourceIdentifier::Name(&WIDGET_NAME),
        0x0411,
        &language_candidates,
    )
    .expect("the matching type, name, and language should resolve");

    assert_eq!(data_entry_offset, MAPPED_RESOURCE_ROOT + 0xB0);
    assert_eq!(
        ldr_access_resource(&bytes, ImageMapping::MappedImage, data_entry_offset),
        Ok(&b"japan!!!"[..]),
        "the returned data-entry offset should work with the existing payload accessor",
    );

    let second_choice_candidates = [0x040C, 0x0409];
    assert_eq!(
        ldr_find_resource_entry(
            &bytes,
            ImageMapping::MappedImage,
            ResourceIdentifier::Id(10),
            ResourceIdentifier::Name(&WIDGET_NAME),
            0,
            &second_choice_candidates,
        ),
        Ok(MAPPED_RESOURCE_ROOT + 0xA0),
        "a missed preferred language should continue through the caller's candidate list",
    );
}

#[test]
fn datafile_lookup_translates_the_root_and_payload_through_their_sections() {
    let mut bytes = resource_image();
    bytes.truncate(0x900);
    let language_candidates = [0x0411, 0x0409];
    let data_entry_offset = ldr_find_resource_entry(
        &bytes,
        ImageMapping::DataFile,
        ResourceIdentifier::Id(10),
        ResourceIdentifier::Name(&WIDGET_NAME),
        0x0411,
        &language_candidates,
    )
    .expect("a data-file resource root should translate through its containing section");

    assert_eq!(data_entry_offset, FILE_RESOURCE_ROOT + 0xB0);
    assert_eq!(
        ldr_access_resource(&bytes, ImageMapping::DataFile, data_entry_offset),
        Ok(&b"japan!!!"[..]),
        "the resource payload RVA should be mapped independently of the resource directory",
    );
}

#[test]
fn neutral_language_falls_back_to_the_first_data_entry_and_explicit_misses_fail() {
    let bytes = resource_image();
    let language_candidates = [0x040C];
    assert_eq!(
        ldr_find_resource_entry(
            &bytes,
            ImageMapping::MappedImage,
            ResourceIdentifier::Id(10),
            ResourceIdentifier::Name(&WIDGET_NAME),
            0,
            &language_candidates,
        ),
        Ok(MAPPED_RESOURCE_ROOT + 0xA0),
        "a neutral language request should choose the first data entry if preferences miss",
    );
    assert_eq!(
        ldr_find_resource_entry(
            &bytes,
            ImageMapping::MappedImage,
            ResourceIdentifier::Id(10),
            ResourceIdentifier::Name(&WIDGET_NAME),
            0x040C,
            &language_candidates,
        ),
        Err(ResourceLookupError::ResourceLanguageNotFound),
        "an explicit language request should not use neutral first-entry fallback",
    );
    assert_eq!(
        ldr_find_resource_entry(
            &bytes,
            ImageMapping::MappedImage,
            ResourceIdentifier::Id(11),
            ResourceIdentifier::Name(&WIDGET_NAME),
            0x0411,
            &[0x0411],
        ),
        Err(ResourceLookupError::ResourceTypeNotFound),
    );
    assert_eq!(
        ldr_find_resource_entry(
            &bytes,
            ImageMapping::MappedImage,
            ResourceIdentifier::Id(10),
            ResourceIdentifier::Name(&[0x0057]),
            0x0411,
            &[0x0411],
        ),
        Err(ResourceLookupError::ResourceNameNotFound),
    );
}

#[test]
fn missing_or_truncated_resource_metadata_returns_typed_errors() {
    assert_eq!(
        ldr_find_resource_entry(
            &[],
            ImageMapping::MappedImage,
            ResourceIdentifier::Id(10),
            ResourceIdentifier::Name(&WIDGET_NAME),
            0x0411,
            &[0x0411],
        ),
        Err(ResourceLookupError::ResourceDirectoryNotFound),
    );

    let mut too_small = resource_image();
    write_u32(&mut too_small, RESOURCE_DIRECTORY_SIZE_OFFSET, 15);
    assert_eq!(
        ldr_find_resource_entry(
            &too_small,
            ImageMapping::MappedImage,
            ResourceIdentifier::Id(10),
            ResourceIdentifier::Name(&WIDGET_NAME),
            0x0411,
            &[0x0411],
        ),
        Err(ResourceLookupError::ResourceDirectoryTooSmall { size: 15 }),
    );

    let mut truncated_root = resource_image();
    truncated_root.truncate(MAPPED_RESOURCE_ROOT + 15);
    assert_eq!(
        ldr_find_resource_entry(
            &truncated_root,
            ImageMapping::MappedImage,
            ResourceIdentifier::Id(10),
            ResourceIdentifier::Name(&WIDGET_NAME),
            0x0411,
            &[0x0411],
        ),
        Err(ResourceLookupError::DirectoryHeaderOutOfBounds {
            offset: MAPPED_RESOURCE_ROOT,
        }),
    );

    let mut truncated_name = resource_image();
    write_u32(
        &mut truncated_name,
        MAPPED_RESOURCE_ROOT + 0x50,
        0x8000_01FF,
    );
    write_u16(&mut truncated_name, MAPPED_RESOURCE_ROOT + 0x1FF, 2);
    truncated_name.truncate(MAPPED_RESOURCE_ROOT + 0x203);
    assert_eq!(
        ldr_find_resource_entry(
            &truncated_name,
            ImageMapping::MappedImage,
            ResourceIdentifier::Id(10),
            ResourceIdentifier::Name(&WIDGET_NAME),
            0x0411,
            &[0x0411],
        ),
        Err(ResourceLookupError::ResourceNameOutOfBounds {
            offset: MAPPED_RESOURCE_ROOT + 0x1FF,
        }),
    );
}
