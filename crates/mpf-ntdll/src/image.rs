//! Safe models of PE image helpers exported by ntdll.

use std::cmp::Ordering;
use std::ffi::CStr;
use std::fmt;

use crate::unwind::Memory;

const IMAGE_DOS_SIGNATURE: u16 = 0x5A4D;
const IMAGE_NT_SIGNATURE: u32 = 0x0000_4550;
const DOS_NT_HEADER_OFFSET_FIELD: u64 = 0x3C;
const NT_FILE_HEADER_OFFSET: u64 = 4;
const NT_FILE_HEADER_SIZE: u64 = 20;
const FILE_HEADER_NUMBER_OF_SECTIONS_OFFSET: u64 = 2;
const FILE_HEADER_OPTIONAL_HEADER_SIZE_OFFSET: u64 = 16;
const SECTION_HEADER_SIZE: u64 = 40;
const SECTION_VIRTUAL_ADDRESS_OFFSET: u64 = 12;
const SECTION_RAW_DATA_SIZE_OFFSET: u64 = 16;
const SECTION_RAW_DATA_POINTER_OFFSET: u64 = 20;
const NT_OPTIONAL_HEADER_OFFSET: u64 = NT_FILE_HEADER_OFFSET + NT_FILE_HEADER_SIZE;
const IMAGE_OPTIONAL_HEADER32_MAGIC: u16 = 0x010B;
const IMAGE_OPTIONAL_HEADER64_MAGIC: u16 = 0x020B;
const OPTIONAL_HEADER_SIZE_OF_HEADERS_OFFSET: u64 = 60;
const OPTIONAL_HEADER32_NUMBER_OF_RVA_AND_SIZES_OFFSET: u64 = 92;
const OPTIONAL_HEADER64_NUMBER_OF_RVA_AND_SIZES_OFFSET: u64 = 108;
const OPTIONAL_HEADER32_DATA_DIRECTORY_OFFSET: u64 = 96;
const OPTIONAL_HEADER64_DATA_DIRECTORY_OFFSET: u64 = 112;
const IMAGE_DATA_DIRECTORY_ENTRY_SIZE: u64 = 8;
const IMAGE_DATA_DIRECTORY_SIZE_OFFSET: u64 = 4;
const IMAGE_DIRECTORY_ENTRY_EXPORT: u16 = 0;
const IMAGE_DIRECTORY_ENTRY_RESOURCE: u16 = 2;
const IMAGE_EXPORT_DIRECTORY_SIZE: u32 = 40;
const IMAGE_EXPORT_DIRECTORY_NUMBER_OF_FUNCTIONS_OFFSET: u64 = 20;
const IMAGE_EXPORT_DIRECTORY_NUMBER_OF_NAMES_OFFSET: u64 = 24;
const IMAGE_EXPORT_DIRECTORY_ADDRESS_OF_FUNCTIONS_OFFSET: u64 = 28;
const IMAGE_EXPORT_DIRECTORY_ADDRESS_OF_NAMES_OFFSET: u64 = 32;
const IMAGE_EXPORT_DIRECTORY_ADDRESS_OF_NAME_ORDINALS_OFFSET: u64 = 36;
const IMAGE_EXPORT_ADDRESS_ENTRY_SIZE: u64 = 4;
const IMAGE_EXPORT_NAME_ORDINAL_ENTRY_SIZE: u64 = 2;
const IMAGE_REL_BASED_ABSOLUTE: u16 = 0;
const IMAGE_REL_BASED_HIGH: u16 = 1;
const IMAGE_REL_BASED_LOW: u16 = 2;
const IMAGE_REL_BASED_HIGHLOW: u16 = 3;
const IMAGE_REL_BASED_DIR64: u16 = 10;
const RELOCATION_OFFSET_MASK: u16 = 0x0FFF;
const RELOCATION_TYPE_SHIFT: u32 = 12;

/// Describes how Wine interprets a module when resolving an image data directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImageMapping {
    /// The module is loaded as an image and its handle is not tagged as a data file.
    MappedImage,
    /// The module uses file layout and its handle is not tagged as a data file.
    MappedFile,
    /// The module handle's low bit is set, forcing file-layout behavior even if `image` is true.
    DataFile,
}

/// Returns the NT-header offset if an image has the signatures Wine checks.
///
/// Matches Wine `RtlImageNtHeader`: the DOS signature must be `MZ`, the 32-bit `e_lfanew` value at
/// offset `0x3c` is interpreted as an unsigned offset, and the NT signature at that offset must be
/// `PE\0\0`. The safe model returns an offset instead of a raw pointer and maps missing, truncated,
/// or out-of-range backing to `None`, as Wine's page-fault handler maps unreadable images to a null
/// pointer. It does not validate the file header, optional header, or the rest of `IMAGE_NT_HEADERS`.
#[must_use]
pub fn rtl_image_nt_header(image: Option<&[u8]>) -> Option<usize> {
    let image_bytes = image?;
    let image_memory = Memory::new(0, image_bytes);

    let dos_signature = match image_memory.read_u16(0) {
        Ok(signature) => signature,
        Err(_) => return None,
    };
    if dos_signature != IMAGE_DOS_SIGNATURE {
        return None;
    }

    let nt_header_offset = match image_memory.read_u32(DOS_NT_HEADER_OFFSET_FIELD) {
        Ok(offset) => u64::from(offset),
        Err(_) => return None,
    };
    let nt_signature = match image_memory.read_u32(nt_header_offset) {
        Ok(signature) => signature,
        Err(_) => return None,
    };
    if nt_signature != IMAGE_NT_SIGNATURE {
        return None;
    }

    usize::try_from(nt_header_offset).ok()
}

/// Returns the first section-header offset whose raw-data range contains `rva`.
///
/// `nt_header_offset` is normally returned by [`rtl_image_nt_header`]. Like Wine's
/// `RtlImageRvaToSection`, this routine does not recheck the NT signature. It locates the section
/// table using `SizeOfOptionalHeader`, then searches in table order using the half-open range
/// `[VirtualAddress, VirtualAddress + SizeOfRawData)`. The end addition wraps as a 32-bit `DWORD`,
/// and `VirtualSize` is ignored. The safe model returns a byte offset rather than a raw pointer and
/// maps missing or truncated backing, absent sections, and no match to `None`; it validates only
/// fields read by Wine, not every byte of the returned section header.
#[must_use]
pub fn rtl_image_rva_to_section(
    image: Option<&[u8]>,
    nt_header_offset: Option<usize>,
    rva: u32,
) -> Option<usize> {
    let image_bytes = image?;
    let nt_header_address = u64::try_from(nt_header_offset?).ok()?;
    let image_memory = Memory::new(0, image_bytes);
    let (section_header_address, _) = image_find_section(&image_memory, nt_header_address, rva)?;
    usize::try_from(section_header_address).ok()
}

/// Returns the image-relative raw-data offset corresponding to `rva`.
///
/// `nt_header_offset` is used when a cached section is absent or does not contain the RVA. A
/// supplied `section_cache` is tried first, matching Wine's in/out section pointer; a readable but
/// nonmatching cached section falls back to `RtlImageRvaToSection`, while an unreadable offset
/// returns `None`. On success the cache is set to the selected section-header offset. A valid
/// cached section can be used without an NT header offset. The result is the value of
/// `PointerToRawData + (rva - VirtualAddress)` relative to the image base. Like Wine, this routine
/// does not dereference or bounds-check that resulting offset against `image`; callers must validate
/// it before reading bytes. Missing or truncated section data, arithmetic that cannot be
/// represented by this safe model, or no matching section returns `None`, leaving the cache
/// unchanged.
#[must_use]
pub fn rtl_image_rva_to_va(
    image: Option<&[u8]>,
    nt_header_offset: Option<usize>,
    rva: u32,
    section_cache: Option<&mut Option<usize>>,
) -> Option<usize> {
    let image_bytes = image?;
    let image_memory = Memory::new(0, image_bytes);
    let cached_section_offset = match section_cache.as_deref() {
        Some(cache_value) => *cache_value,
        None => None,
    };
    let matching_cached_section = match cached_section_offset {
        Some(cached_offset) => {
            let cached_address = u64::try_from(cached_offset).ok()?;
            let cached_range = read_image_section_range(&image_memory, cached_address)?;
            if cached_range.contains_rva(rva) {
                Some((cached_address, cached_range))
            } else {
                None
            }
        }
        None => None,
    };
    let (selected_section_address, selected_section_range) = match matching_cached_section {
        Some(cached_section) => cached_section,
        None => image_find_section(&image_memory, u64::try_from(nt_header_offset?).ok()?, rva)?,
    };
    let raw_data_pointer = image_memory
        .read_u32(selected_section_address.checked_add(SECTION_RAW_DATA_POINTER_OFFSET)?)
        .ok()?;
    let relative_file_offset = rva.checked_sub(selected_section_range.virtual_address)?;
    let file_offset = u64::from(raw_data_pointer).checked_add(u64::from(relative_file_offset))?;
    let file_offset = usize::try_from(file_offset).ok()?;
    let selected_section_offset = usize::try_from(selected_section_address).ok()?;

    if let Some(section_output) = section_cache {
        *section_output = Some(selected_section_offset);
    }
    Some(file_offset)
}

/// Returns the file-layout offset of an RVA through the section table.
///
/// This is Wine's `RtlAddressInSectionTable`: it delegates to
/// [`rtl_image_rva_to_va`] without a cached section. `nt_header_offset` is an offset into `image`
/// supplied by the caller; as in Wine, this helper does not validate the NT-header signature. The
/// returned offset is not checked against the image length, so callers must bounds-check it before
/// reading. Missing or truncated section metadata, a missing NT-header offset, or an RVA outside all
/// sections returns `None`.
#[must_use]
pub fn rtl_address_in_section_table(
    image: Option<&[u8]>,
    nt_header_offset: Option<usize>,
    rva: u32,
) -> Option<usize> {
    rtl_image_rva_to_va(image, nt_header_offset, rva, None)
}

/// Returns the image-relative offset of a PE data directory and writes its declared size.
///
/// PE32 and PE32+ optional headers are supported. `MappedImage` returns the directory RVA as an
/// offset from the image base. `MappedFile` and `DataFile` return an RVA directly when it lies in
/// `SizeOfHeaders`, otherwise they translate it through the containing section's raw-data offset.
/// `DataFile` models Wine's low-bit module-handle tag, which forces file-layout behavior; the
/// supplied slice is already the untagged module backing.
///
/// `size` is updated once a nonzero directory RVA and its size have been read, even if subsequent
/// file-layout translation fails. It remains unchanged for an absent or invalid image, an
/// unsupported optional-header magic, an out-of-range directory, or a zero directory RVA. The
/// returned offset is not checked against the slice length; callers must validate it before reading
/// bytes. Missing or truncated fields and untranslatable file-layout RVAs return `None`.
#[must_use]
pub fn rtl_image_directory_entry_to_data(
    image: Option<&[u8]>,
    mapping: ImageMapping,
    directory_index: u16,
    size: &mut u32,
) -> Option<usize> {
    let image_bytes = image?;
    let nt_header_offset = rtl_image_nt_header(Some(image_bytes))?;
    let Ok(nt_header_offset_u32) = u32::try_from(nt_header_offset) else {
        return None;
    };
    let nt_header_address = u64::from(nt_header_offset_u32);
    let image_memory = Memory::new(0, image_bytes);
    let optional_header_address = nt_header_address + NT_OPTIONAL_HEADER_OFFSET;
    let optional_header_magic = match image_memory.read_u16(optional_header_address) {
        Ok(magic) => magic,
        Err(_) => return None,
    };
    let (number_of_rva_and_sizes_offset, data_directory_offset) = match optional_header_magic {
        IMAGE_OPTIONAL_HEADER32_MAGIC => (
            OPTIONAL_HEADER32_NUMBER_OF_RVA_AND_SIZES_OFFSET,
            OPTIONAL_HEADER32_DATA_DIRECTORY_OFFSET,
        ),
        IMAGE_OPTIONAL_HEADER64_MAGIC => (
            OPTIONAL_HEADER64_NUMBER_OF_RVA_AND_SIZES_OFFSET,
            OPTIONAL_HEADER64_DATA_DIRECTORY_OFFSET,
        ),
        _ => return None,
    };
    let number_of_rva_and_sizes_address = optional_header_address + number_of_rva_and_sizes_offset;
    let number_of_rva_and_sizes = match image_memory.read_u32(number_of_rva_and_sizes_address) {
        Ok(number) => number,
        Err(_) => return None,
    };
    if u32::from(directory_index) >= number_of_rva_and_sizes {
        return None;
    }

    let directory_index_offset = u64::from(directory_index) * IMAGE_DATA_DIRECTORY_ENTRY_SIZE;
    let directory_address =
        optional_header_address + data_directory_offset + directory_index_offset;
    let directory_rva = match image_memory.read_u32(directory_address) {
        Ok(rva) => rva,
        Err(_) => return None,
    };
    if directory_rva == 0 {
        return None;
    }
    let directory_size_address = directory_address + IMAGE_DATA_DIRECTORY_SIZE_OFFSET;
    let directory_size = match image_memory.read_u32(directory_size_address) {
        Ok(read_directory_size) => read_directory_size,
        Err(_) => return None,
    };
    *size = directory_size;

    if matches!(mapping, ImageMapping::MappedImage) {
        let Ok(directory_offset) = usize::try_from(directory_rva) else {
            return None;
        };
        return Some(directory_offset);
    }

    let size_of_headers_address = optional_header_address + OPTIONAL_HEADER_SIZE_OF_HEADERS_OFFSET;
    let size_of_headers = match image_memory.read_u32(size_of_headers_address) {
        Ok(read_headers_size) => read_headers_size,
        Err(_) => return None,
    };
    if directory_rva < size_of_headers {
        let Ok(directory_offset) = usize::try_from(directory_rva) else {
            return None;
        };
        return Some(directory_offset);
    }

    rtl_image_rva_to_va(
        Some(image_bytes),
        Some(nt_header_offset),
        directory_rva,
        None,
    )
}

/// Errors from [`ldr_access_resource`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ResourceAccessError {
    /// The image metadata does not resolve a resource data directory.
    ResourceDirectoryNotFound,
    /// The data entry's `OffsetToData` and `Size` fields are not fully backed.
    DataEntryOutOfBounds {
        /// Image-relative offset of the requested data entry.
        offset: usize,
    },
    /// A data-file resource RVA is not covered by a readable section mapping.
    UnmappedDataRva {
        /// The resource data entry's `OffsetToData` field.
        rva: u32,
    },
    /// The resource payload cannot be borrowed in full from the image slice.
    DataOutOfBounds {
        /// The resource data entry's `OffsetToData` field, before section translation.
        rva: u32,
        /// The resource data entry's declared byte count.
        size: u32,
    },
}

impl fmt::Display for ResourceAccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ResourceDirectoryNotFound => {
                write!(f, "image has no resolvable resource directory")
            }
            Self::DataEntryOutOfBounds { offset } => {
                write!(f, "resource data entry at {offset:#x} is not fully backed")
            }
            Self::UnmappedDataRva { rva } => {
                write!(
                    f,
                    "resource data RVA {rva:#x} has no readable section mapping"
                )
            }
            Self::DataOutOfBounds { rva, size } => {
                write!(
                    f,
                    "resource data at RVA {rva:#x} with size {size} is not fully backed"
                )
            }
        }
    }
}

impl std::error::Error for ResourceAccessError {}

/// Borrows a PE resource payload, modeling Wine's `LdrAccessResource` with both outputs requested.
///
/// `data_entry_offset` locates an `IMAGE_RESOURCE_DATA_ENTRY` in the supplied image backing, not
/// relative to the resource directory. Only its little-endian `OffsetToData` and `Size` fields are
/// read; `CodePage` and `Reserved` are ignored. Like Wine, the helper requires a resolvable resource
/// directory, but does not walk its tree, inspect its contents or require the entry or payload to
/// lie within the directory's declared range.
///
/// `DataFile` models a low-bit-tagged module handle and translates the payload RVA through the
/// section table. Both untagged mappings (`MappedImage` and `MappedFile`) use the RVA directly:
/// Wine calls `RtlImageDirectoryEntryToData` with `image = TRUE` here, irrespective of the actual
/// backing layout. Use `DataFile` for raw-file resource access.
///
/// Unlike Wine's pointer result, the returned slice is bounded by the declared payload size and
/// the supplied backing. An empty payload may start exactly at the end of the backing, but not
/// beyond it. Missing sections and out-of-bounds payloads are errors even where Wine would return
/// success with a null or unbacked pointer. No allocation or resource-tree lookup is performed.
///
/// Oracle: Wine 11.22 `dlls/ntdll/resource.c`, `access_resource` / `LdrAccessResource`.
///
/// # Errors
///
/// Returns [`ResourceAccessError::ResourceDirectoryNotFound`] for missing, malformed or truncated
/// metadata that does not resolve a resource directory; [`ResourceAccessError::DataEntryOutOfBounds`]
/// for unreadable entry fields; [`ResourceAccessError::UnmappedDataRva`] for a data-file RVA without
/// a readable section mapping; or [`ResourceAccessError::DataOutOfBounds`] when the full payload
/// cannot be represented or borrowed from `image`.
pub fn ldr_access_resource(
    image: &[u8],
    mapping: ImageMapping,
    data_entry_offset: usize,
) -> Result<&[u8], ResourceAccessError> {
    let directory_mapping = match mapping {
        ImageMapping::DataFile => ImageMapping::DataFile,
        _ => ImageMapping::MappedImage,
    };
    let mut directory_size = 0;
    if rtl_image_directory_entry_to_data(
        Some(image),
        directory_mapping,
        IMAGE_DIRECTORY_ENTRY_RESOURCE,
        &mut directory_size,
    )
    .is_none()
    {
        return Err(ResourceAccessError::ResourceDirectoryNotFound);
    }

    let [rva0, rva1, rva2, rva3, size0, size1, size2, size3] = *image
        .get(data_entry_offset..)
        .and_then(<[u8]>::first_chunk::<8>)
        .ok_or(ResourceAccessError::DataEntryOutOfBounds {
            offset: data_entry_offset,
        })?;
    let data_rva = u32::from_le_bytes([rva0, rva1, rva2, rva3]);
    let data_size = u32::from_le_bytes([size0, size1, size2, size3]);
    let data_bounds_error = ResourceAccessError::DataOutOfBounds {
        rva: data_rva,
        size: data_size,
    };
    let data_offset = match mapping {
        ImageMapping::DataFile => rtl_image_rva_to_va(
            Some(image),
            rtl_image_nt_header(Some(image)),
            data_rva,
            None,
        )
        .ok_or(ResourceAccessError::UnmappedDataRva { rva: data_rva })?,
        _ => usize::try_from(data_rva).map_err(|_| data_bounds_error)?,
    };
    let data_len = usize::try_from(data_size).map_err(|_| data_bounds_error)?;
    image
        .get(data_offset..)
        .and_then(|remaining| remaining.get(..data_len))
        .ok_or(data_bounds_error)
}

/// Finds a named export in an image mapped in memory and returns its image-relative RVA.
///
/// Mirrors Wine's `RtlFindExportedRoutineByName`: it performs a case-sensitive byte comparison
/// using binary search over the PE export-name table, then indexes the function table using the
/// matching name ordinal. A zero function RVA, an out-of-range ordinal, or a function RVA inside
/// the export-directory range (a forwarded export) returns `None`. The export name table is expected
/// to be sorted, as required by the PE format and assumed by Wine's search.
///
/// `name` is a NUL-terminated byte string represented by [`CStr`], so names need not be UTF-8. The
/// returned offset is not checked against the image slice length; callers must validate it before
/// reading the routine's bytes. Missing, malformed, or truncated export metadata returns `None`.
#[must_use]
pub fn rtl_find_exported_routine_by_name(image: Option<&[u8]>, name: &CStr) -> Option<usize> {
    let image_bytes = image?;
    let mut export_size = 0;
    let export_directory_offset = rtl_image_directory_entry_to_data(
        Some(image_bytes),
        ImageMapping::MappedImage,
        IMAGE_DIRECTORY_ENTRY_EXPORT,
        &mut export_size,
    )?;
    if export_size < IMAGE_EXPORT_DIRECTORY_SIZE {
        return None;
    }
    let Ok(export_directory_rva) = u32::try_from(export_directory_offset) else {
        return None;
    };
    let image_memory = Memory::new(0, image_bytes);
    let export_directory_address = u64::from(export_directory_rva);
    let name_ordinals_rva = match image_memory
        .read_u32(export_directory_address + IMAGE_EXPORT_DIRECTORY_ADDRESS_OF_NAME_ORDINALS_OFFSET)
    {
        Ok(name_ordinals_address_rva) => name_ordinals_address_rva,
        Err(_) => return None,
    };
    let names_rva = match image_memory
        .read_u32(export_directory_address + IMAGE_EXPORT_DIRECTORY_ADDRESS_OF_NAMES_OFFSET)
    {
        Ok(names_address_rva) => names_address_rva,
        Err(_) => return None,
    };
    let number_of_names = match image_memory
        .read_u32(export_directory_address + IMAGE_EXPORT_DIRECTORY_NUMBER_OF_NAMES_OFFSET)
    {
        Ok(export_name_count) => export_name_count,
        Err(_) => return None,
    };
    let matching_ordinal = find_image_export_ordinal(
        &image_memory,
        image_bytes,
        names_rva,
        name_ordinals_rva,
        number_of_names,
        name.to_bytes(),
    )?;

    let number_of_functions = match image_memory
        .read_u32(export_directory_address + IMAGE_EXPORT_DIRECTORY_NUMBER_OF_FUNCTIONS_OFFSET)
    {
        Ok(export_function_count) => export_function_count,
        Err(_) => return None,
    };
    if u32::from(matching_ordinal) >= number_of_functions {
        return None;
    }
    let functions_rva = match image_memory
        .read_u32(export_directory_address + IMAGE_EXPORT_DIRECTORY_ADDRESS_OF_FUNCTIONS_OFFSET)
    {
        Ok(functions_address_rva) => functions_address_rva,
        Err(_) => return None,
    };
    let function_address =
        u64::from(functions_rva) + u64::from(matching_ordinal) * IMAGE_EXPORT_ADDRESS_ENTRY_SIZE;
    let function_rva = match image_memory.read_u32(function_address) {
        Ok(function_address_rva) => function_address_rva,
        Err(_) => return None,
    };
    if function_rva == 0 {
        return None;
    }

    let function_rva_address = u64::from(function_rva);
    let export_directory_end = export_directory_address + u64::from(export_size);
    if function_rva_address >= export_directory_address
        && function_rva_address < export_directory_end
    {
        return None;
    }
    let Ok(routine_offset) = usize::try_from(function_rva) else {
        return None;
    };
    Some(routine_offset)
}

/// Errors from [`ldr_process_relocation_block`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RelocationError {
    /// `count` is larger than the number of entries supplied.
    CountExceedsEntries {
        /// The entry count that was requested.
        count: usize,
        /// The number of entries in the slice.
        entries: usize,
    },
    /// An entry has a relocation type that this model does not apply.
    UnsupportedType {
        /// Position of the entry within the consumed block.
        entry_index: usize,
        /// The 4-bit type field of the entry.
        kind: u16,
    },
    /// An entry would write past the end of the page.
    OffsetOutOfPage {
        /// Position of the entry within the consumed block.
        entry_index: usize,
        /// The page offset named by the entry.
        offset: usize,
        /// The number of bytes the entry's type writes.
        width: usize,
        /// The length of the page slice.
        page_len: usize,
    },
}

impl fmt::Display for RelocationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CountExceedsEntries { count, entries } => {
                write!(
                    f,
                    "relocation count {count} exceeds the {entries} entries supplied"
                )
            }
            Self::UnsupportedType { entry_index, kind } => {
                write!(
                    f,
                    "relocation entry {entry_index} has unsupported type {kind}"
                )
            }
            Self::OffsetOutOfPage {
                entry_index,
                offset,
                width,
                page_len,
            } => write!(
                f,
                "relocation entry {entry_index} writes {width} bytes at page offset {offset:#x}, \
                 past the {page_len}-byte page"
            ),
        }
    }
}

impl std::error::Error for RelocationError {}

/// Applies one block of base relocations to `page`, mirroring Wine's `LdrProcessRelocationBlock`.
///
/// `relocs` is the relocation table from the first entry of the block onward, and `count` is the
/// number of entries in that block. Each 16-bit entry holds a 4-bit type above a 12-bit offset into
/// `page`. `delta` is the new image base minus the preferred base, and words are little-endian.
///
/// The model applies the types that Wine's 64-bit build applies. `ABSOLUTE` is padding and changes
/// nothing. `HIGH` adds bits 16 to 31 of `delta` to a 16-bit word, `LOW` adds bits 0 to 15 to a
/// 16-bit word, `HIGHLOW` adds bits 0 to 31 to a 32-bit word, and `DIR64` adds all 64 bits to a
/// 64-bit word. Each addition wraps inside its own word, so no carry reaches the bytes after it.
///
/// Returns the entries after the `count` consumed ones. Wine returns the same position as a pointer
/// to the next block header, which is the first word of the returned slice when `relocs` is the rest
/// of the table.
///
/// # Errors
///
/// Returns [`RelocationError::CountExceedsEntries`] when `count` is larger than `relocs`, before any
/// entry is applied. Returns [`RelocationError::UnsupportedType`] for any other type, including
/// `THUMB_MOV32`, which Wine applies only in its 32-bit ARM build. Returns
/// [`RelocationError::OffsetOutOfPage`] when an entry's bytes do not fit in `page`, where Wine would
/// write past the page. Entries before the failing one stay applied, as in Wine, so an error can
/// leave `page` partly patched.
pub fn ldr_process_relocation_block<'a>(
    page: &mut [u8],
    count: usize,
    relocs: &'a [u16],
    delta: i64,
) -> Result<&'a [u16], RelocationError> {
    let Some((block, next_block)) = relocs.split_at_checked(count) else {
        return Err(RelocationError::CountExceedsEntries {
            count,
            entries: relocs.len(),
        });
    };
    let [b0, b1, b2, b3, ..] = delta.to_le_bytes();
    let low_word = u16::from_le_bytes([b0, b1]);
    let high_word = u16::from_le_bytes([b2, b3]);
    let low_dword = u32::from_le_bytes([b0, b1, b2, b3]);

    for (entry_index, &entry) in block.iter().enumerate() {
        let offset = usize::from(entry & RELOCATION_OFFSET_MASK);
        match entry >> RELOCATION_TYPE_SHIFT {
            IMAGE_REL_BASED_ABSOLUTE => {}
            IMAGE_REL_BASED_HIGH => {
                let word = patch_window::<2>(page, entry_index, offset)?;
                *word = u16::from_le_bytes(*word)
                    .wrapping_add(high_word)
                    .to_le_bytes();
            }
            IMAGE_REL_BASED_LOW => {
                let word = patch_window::<2>(page, entry_index, offset)?;
                *word = u16::from_le_bytes(*word)
                    .wrapping_add(low_word)
                    .to_le_bytes();
            }
            IMAGE_REL_BASED_HIGHLOW => {
                let dword = patch_window::<4>(page, entry_index, offset)?;
                *dword = u32::from_le_bytes(*dword)
                    .wrapping_add(low_dword)
                    .to_le_bytes();
            }
            IMAGE_REL_BASED_DIR64 => {
                let qword = patch_window::<8>(page, entry_index, offset)?;
                *qword = u64::from_le_bytes(*qword)
                    .wrapping_add_signed(delta)
                    .to_le_bytes();
            }
            kind => return Err(RelocationError::UnsupportedType { entry_index, kind }),
        }
    }
    Ok(next_block)
}

/// Borrows the `N` bytes that an entry at `offset` patches, or reports the entry as past the page.
fn patch_window<const N: usize>(
    page: &mut [u8],
    entry_index: usize,
    offset: usize,
) -> Result<&mut [u8; N], RelocationError> {
    let page_len = page.len();
    page.get_mut(offset..)
        .and_then(<[u8]>::first_chunk_mut::<N>)
        .ok_or(RelocationError::OffsetOutOfPage {
            entry_index,
            offset,
            width: N,
            page_len,
        })
}

fn find_image_export_ordinal(
    image_memory: &Memory<'_>,
    image_bytes: &[u8],
    names_rva: u32,
    name_ordinals_rva: u32,
    number_of_names: u32,
    requested_name: &[u8],
) -> Option<u16> {
    let mut high_name_index = number_of_names.checked_sub(1)?;
    let mut low_name_index = 0;

    while low_name_index <= high_name_index {
        let middle_name_index = low_name_index + (high_name_index - low_name_index) / 2;
        let name_address =
            u64::from(names_rva) + u64::from(middle_name_index) * IMAGE_EXPORT_ADDRESS_ENTRY_SIZE;
        let name_rva = match image_memory.read_u32(name_address) {
            Ok(name_address_rva) => name_address_rva,
            Err(_) => return None,
        };
        let exported_name = read_image_export_name(image_bytes, name_rva)?;
        match exported_name.cmp(requested_name) {
            Ordering::Equal => {
                let ordinal_address = u64::from(name_ordinals_rva)
                    + u64::from(middle_name_index) * IMAGE_EXPORT_NAME_ORDINAL_ENTRY_SIZE;
                let Ok(name_ordinal) = image_memory.read_u16(ordinal_address) else {
                    return None;
                };
                return Some(name_ordinal);
            }
            Ordering::Less => low_name_index = middle_name_index + 1,
            Ordering::Greater => {
                if middle_name_index == 0 {
                    return None;
                }
                high_name_index = middle_name_index - 1;
            }
        }
    }
    None
}

fn read_image_export_name(image_bytes: &[u8], name_rva: u32) -> Option<&[u8]> {
    let Ok(name_offset) = usize::try_from(name_rva) else {
        return None;
    };
    let remaining_name_bytes = image_bytes.get(name_offset..)?;
    let name_length = remaining_name_bytes.iter().position(|byte| *byte == 0)?;
    Some(&remaining_name_bytes[..name_length])
}

#[derive(Debug, Clone, Copy)]
struct ImageSectionRange {
    virtual_address: u32,
    raw_data_size: u32,
}

impl ImageSectionRange {
    fn contains_rva(self, rva: u32) -> bool {
        self.virtual_address <= rva && self.virtual_address.wrapping_add(self.raw_data_size) > rva
    }
}

fn read_image_section_range(
    image_memory: &Memory<'_>,
    section_header_address: u64,
) -> Option<ImageSectionRange> {
    let virtual_address = image_memory
        .read_u32(section_header_address.checked_add(SECTION_VIRTUAL_ADDRESS_OFFSET)?)
        .ok()?;
    let raw_data_size = image_memory
        .read_u32(section_header_address.checked_add(SECTION_RAW_DATA_SIZE_OFFSET)?)
        .ok()?;
    Some(ImageSectionRange {
        virtual_address,
        raw_data_size,
    })
}

fn image_find_section(
    image_memory: &Memory<'_>,
    nt_header_address: u64,
    rva: u32,
) -> Option<(u64, ImageSectionRange)> {
    let file_header_address = nt_header_address.checked_add(NT_FILE_HEADER_OFFSET)?;
    let number_of_sections = image_memory
        .read_u16(file_header_address.checked_add(FILE_HEADER_NUMBER_OF_SECTIONS_OFFSET)?)
        .ok()?;
    let optional_header_size = image_memory
        .read_u16(file_header_address.checked_add(FILE_HEADER_OPTIONAL_HEADER_SIZE_OFFSET)?)
        .ok()?;
    let first_section_header_address = file_header_address
        .checked_add(NT_FILE_HEADER_SIZE)?
        .checked_add(u64::from(optional_header_size))?;

    for section_index in 0..number_of_sections {
        let section_header_address = first_section_header_address
            .checked_add(u64::from(section_index).checked_mul(SECTION_HEADER_SIZE)?)?;
        let section_range = read_image_section_range(image_memory, section_header_address)?;
        if section_range.contains_rva(rva) {
            return Some((section_header_address, section_range));
        }
    }
    None
}
