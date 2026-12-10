//! Safe models of PE image helpers exported by ntdll.

use crate::unwind::Memory;

const IMAGE_DOS_SIGNATURE: u16 = 0x5A4D;
const IMAGE_NT_SIGNATURE: u32 = 0x0000_4550;
const DOS_NT_HEADER_OFFSET_FIELD: u64 = 0x3C;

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
