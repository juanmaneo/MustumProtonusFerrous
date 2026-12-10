//! Safe models of PE image helpers exported by ntdll.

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
    let nt_header_offset = u64::try_from(nt_header_offset?).ok()?;
    let image_memory = Memory::new(0, image_bytes);
    let file_header_address = nt_header_offset.checked_add(NT_FILE_HEADER_OFFSET)?;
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
        let virtual_address = image_memory
            .read_u32(section_header_address.checked_add(SECTION_VIRTUAL_ADDRESS_OFFSET)?)
            .ok()?;
        let raw_data_size = image_memory
            .read_u32(section_header_address.checked_add(SECTION_RAW_DATA_SIZE_OFFSET)?)
            .ok()?;
        if virtual_address <= rva && virtual_address.wrapping_add(raw_data_size) > rva {
            return usize::try_from(section_header_address).ok();
        }
    }
    None
}
