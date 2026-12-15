//! Version resource lookup from PE and 16-bit NE images, from Wine's
//! `dlls/kernelbase/version.c` `find_version_resource` helpers.
//!
//! PE resource trees are walked with `mpf-ntdll::image`; NE resource tables
//! are parsed as their packed 16-bit structures. Payloads are returned raw.

use mpf_ntdll::image::{
    ldr_access_resource, ldr_find_resource_entry, ImageMapping, ResourceIdentifier,
};
use mpf_pe::PeImage;

/// `RT_VERSION`, the resource type holding version information.
pub const VS_FILE_INFO: u16 = 16;
/// The resource name inside the `RT_VERSION` type.
pub const VS_VERSION_INFO: u16 = 1;
/// `FILE_VER_GET_LOCALISED`: prefer the neutral/current language over English.
pub const FILE_VER_GET_LOCALISED: u32 = 0x1;

/// Builds Wine's ordered localized-language candidates after the neutral
/// language and before its final English fallback.
///
/// `current_language` is `LANGIDFROMLCID(CurrentLocale)`. Duplicate language
/// IDs are removed while preserving Wine's current, user, then system order.
pub fn localized_language_candidates(
    current_language: u16,
    user_default_language: u16,
    system_default_language: u16,
) -> Vec<u16> {
    fn push_unique(candidates: &mut Vec<u16>, language: u16) {
        if !candidates.contains(&language) {
            candidates.push(language);
        }
    }

    fn push_primary_variants(candidates: &mut Vec<u16>, language: u16) {
        let primary = language & 0x03ff;
        push_unique(candidates, primary);
        push_unique(candidates, primary | 0x0400);
    }

    let mut candidates = Vec::with_capacity(7);
    push_unique(&mut candidates, current_language);
    push_unique(&mut candidates, user_default_language);
    push_primary_variants(&mut candidates, user_default_language);
    push_unique(&mut candidates, system_default_language);
    push_primary_variants(&mut candidates, system_default_language);
    candidates
}

/// Wine's `VersionInfoIs16`: the byte at offset 4 is the NE key's first
/// character, or the high byte of the PE32 `wType` (zero for 0/1).
pub fn is_16bit(block: &[u8]) -> bool {
    block.get(4).is_some_and(|&byte| byte >= b' ')
}

/// Reads the `VS_VERSION_INFO` resource from a PE image using the default
/// English language preference.
pub fn read_version_resource_pe(data: &[u8], localised: bool) -> Option<Vec<u8>> {
    read_version_resource_pe_with_language_candidates(data, localised, &[0x0409])
}

/// Reads the `VS_VERSION_INFO` resource from a PE image.
///
/// For localized lookup, `preferred_languages` are tried in order after the
/// neutral language, followed by English as Wine's final fallback. The default
/// wrapper uses English because this pure helper has no process locale.
/// Nonlocalized lookup always prefers English, then the default-resource path.
pub fn read_version_resource_pe_with_language_candidates(
    data: &[u8],
    localised: bool,
    preferred_languages: &[u16],
) -> Option<Vec<u8>> {
    let pe = PeImage::parse(data).ok()?;
    let resource = pe.directory(2)?; // IMAGE_DIRECTORY_ENTRY_RESOURCE
    if resource.size == 0 {
        return None;
    }
    let find_entry = |language, language_candidates| {
        ldr_find_resource_entry(
            data,
            ImageMapping::DataFile,
            ResourceIdentifier::Id(VS_FILE_INFO),
            ResourceIdentifier::Id(VS_VERSION_INFO),
            language,
            language_candidates,
        )
        .ok()
    };
    let entry = if localised {
        let mut candidates = Vec::with_capacity(preferred_languages.len() + 2);
        candidates.push(0);
        for &language in preferred_languages {
            if !candidates.contains(&language) {
                candidates.push(language);
            }
        }
        if !candidates.contains(&0x0409) {
            candidates.push(0x0409);
        }
        find_entry(0, &candidates)?
    } else {
        find_entry(0x0409, &[0x0409]).or_else(|| find_entry(0, &[0, 0x0409]))?
    };
    let block = ldr_access_resource(data, ImageMapping::DataFile, entry).ok()?;
    Some(block.to_vec())
}

/// Reads the `VS_VERSION_INFO` resource from a PE or NE image using the default
/// English language preference.
pub fn read_version_resource(data: &[u8], localised: bool) -> Option<Vec<u8>> {
    read_version_resource_with_language_candidates(data, localised, &[0x0409])
}

/// Reads a version resource while using explicit ordered language preferences
/// for localized PE resources. NE resources do not carry PE language IDs.
pub fn read_version_resource_with_language_candidates(
    data: &[u8],
    localised: bool,
    preferred_languages: &[u16],
) -> Option<Vec<u8>> {
    read_version_resource_pe_with_language_candidates(data, localised, preferred_languages)
        .or_else(|| read_version_resource_ne(data))
}

/// Reads the `VS_VERSION_INFO` resource from a 16-bit NE image.
pub fn read_version_resource_ne(data: &[u8]) -> Option<Vec<u8>> {
    const DOS_E_LFANEW: usize = 0x3c;
    const NE_HEADER_LEN: usize = 0x40;
    const NE_RSRCTAB_OFFSET: usize = 0x24;
    const NE_RESTAB_OFFSET: usize = 0x26;
    const NE_TYPEINFO_LEN: usize = 8;
    const NE_NAMEINFO_LEN: usize = 12;

    fn word(data: &[u8], at: usize) -> Option<u16> {
        Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
    }

    let ne_offset = usize::try_from(u32::from_le_bytes(
        data.get(DOS_E_LFANEW..DOS_E_LFANEW + 4)?.try_into().ok()?,
    ))
    .ok()?;
    if data.get(..2)? != b"MZ" || data.get(ne_offset..ne_offset + 2)? != b"NE" {
        return None;
    }
    let ne_header = data.get(ne_offset..ne_offset.checked_add(NE_HEADER_LEN)?)?;
    let resource_offset = usize::from(word(ne_header, NE_RSRCTAB_OFFSET)?);
    let resident_offset = usize::from(word(ne_header, NE_RESTAB_OFFSET)?);
    let table_start = ne_offset.checked_add(resource_offset)?;
    let table_end = ne_offset.checked_add(resident_offset)?;
    let table = data.get(table_start..table_end)?;
    let alignment = word(table, 0)?;
    let mut at = 2usize;
    let wanted_type = VS_FILE_INFO | 0x8000;
    let wanted_name = VS_VERSION_INFO | 0x8000;

    loop {
        let type_id = word(table, at)?;
        if type_id == 0 {
            return None;
        }
        let count = usize::from(word(table, at + 2)?);
        if type_id == wanted_type {
            // Wine stops at the matching name without reading later entries.
            let mut entry = at + NE_TYPEINFO_LEN;
            for _ in 0..count {
                let name = table.get(entry..entry.checked_add(NE_NAMEINFO_LEN)?)?;
                let name_id = word(name, 6)?;
                if name_id == wanted_name {
                    let offset_units = u32::from(word(name, 0)?);
                    let length_units = u32::from(word(name, 2)?);
                    let offset = offset_units.checked_shl(u32::from(alignment))? as usize;
                    let length = length_units.checked_shl(u32::from(alignment))? as usize;
                    return Some(data.get(offset..offset.checked_add(length)?)?.to_vec());
                }
                entry += NE_NAMEINFO_LEN;
            }
            return None;
        }
        let type_end = at
            .checked_add(NE_TYPEINFO_LEN)?
            .checked_add(count.checked_mul(NE_NAMEINFO_LEN)?)?;
        if type_end > table.len() {
            return None;
        }
        at = type_end;
    }
}

/// The value `GetFileVersionInfoSizeEx` returns for a resource block.
///
/// PE32: `len * 2 + 4`; 16-bit: `(len - sizeof(VS_FIXEDFILEINFO)) * 4`.
pub fn version_info_size(block: &[u8]) -> Option<u32> {
    if is_16bit(block) {
        u32::try_from(block.len().checked_sub(52)?)
            .ok()?
            .checked_mul(4)
    } else {
        u32::try_from(block.len())
            .ok()?
            .checked_mul(2)?
            .checked_add(4)
    }
}

/// The `"FE2X"` signature `GetFileVersionInfoExW` appends to a 32-bit block.
pub const VERSION_SIGNATURE: [u8; 4] = *b"FE2X";

/// `GetFileVersionInfoExW`: copies the version resource into the caller's buffer.
///
/// `data` is the caller's buffer and its length is `datasize`. The resource is
/// copied with `min(block.len(), datasize)` bytes. For a 32-bit block, the
/// four-byte `"FE2X"` signature is written at `data[wLength]` when
/// `datasize >= wLength + 4`, where `wLength` is the block's first WORD; this is
/// the scratch area the A-calls convert into. Bytes past the copy are left
/// untouched. Returns `false` when `block` is neither a PE nor an NE version
/// block, matching `ERROR_RESOURCE_DATA_NOT_FOUND`.
pub fn get_file_version_info_ex_w(block: &[u8], data: &mut [u8]) -> bool {
    if block.len() < 2 {
        return false;
    }
    let datasize = data.len();
    let len = block.len().min(datasize);
    data[..len].copy_from_slice(&block[..len]);
    if is_16bit(block) || datasize < 2 {
        return true;
    }
    let w_length = usize::from(u16::from_le_bytes([data[0], data[1]]));
    if datasize >= w_length + 4 {
        data[w_length..w_length + 4].copy_from_slice(&VERSION_SIGNATURE);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localized_candidates_match_wine_priority_and_deduplicate() {
        assert_eq!(
            localized_language_candidates(0x080c, 0x0409, 0x0411),
            [0x080c, 0x0409, 0x0009, 0x0411, 0x0011]
        );
    }

    fn word(bytes: &mut [u8], at: usize, value: u16) {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn ne_image(payload: &[u8]) -> Vec<u8> {
        const NE_AT: usize = 0x40;
        const TABLE_AT: usize = NE_AT + 0x40;
        const RESOURCE_AT: usize = 0x100;
        let mut image = vec![0u8; RESOURCE_AT + payload.len()];
        image[..2].copy_from_slice(b"MZ");
        image[0x3c..0x40].copy_from_slice(&(NE_AT as u32).to_le_bytes());
        image[NE_AT..NE_AT + 2].copy_from_slice(b"NE");
        word(&mut image[NE_AT..], 0x24, 0x40);
        word(&mut image[NE_AT..], 0x26, 0x58);

        word(&mut image[TABLE_AT..], 0, 0); // resource offset alignment shift
        word(&mut image[TABLE_AT..], 2, VS_FILE_INFO | 0x8000);
        word(&mut image[TABLE_AT..], 4, 1); // one resource name
        image[TABLE_AT + 6..TABLE_AT + 10].fill(0); // reserved DWORD
        word(&mut image[TABLE_AT..], 10, RESOURCE_AT as u16);
        word(&mut image[TABLE_AT..], 12, payload.len() as u16);
        word(&mut image[TABLE_AT..], 14, 0); // flags
        word(&mut image[TABLE_AT..], 16, VS_VERSION_INFO | 0x8000);
        word(&mut image[TABLE_AT..], 18, 0); // handle
        word(&mut image[TABLE_AT..], 20, 0); // usage
        word(&mut image[TABLE_AT..], 22, 0); // type-table terminator
        image[RESOURCE_AT..].copy_from_slice(payload);
        image
    }

    #[test]
    fn finds_ne_version_resource_from_the_packed_resource_table() {
        let payload = b"VS_VERSION_INFO\0resource-bytes";
        let image = ne_image(payload);
        assert_eq!(read_version_resource_ne(&image), Some(payload.to_vec()));
        assert_eq!(read_version_resource(&image, true), Some(payload.to_vec()));
    }

    #[test]
    fn rejects_ne_images_with_missing_or_out_of_bounds_entries() {
        let image = ne_image(b"payload");
        assert_eq!(read_version_resource_ne(&image[..0x90]), None);
        let mut invalid = image;
        word(&mut invalid[0x80..], 16, 0x8002);
        assert_eq!(read_version_resource_ne(&invalid), None);
    }

    /// A 32-bit block whose declared `wLength` is `len` and whose byte at offset
    /// 4 is zero, so `is_16bit` reports a PE block.
    fn pe_block(len: usize) -> Vec<u8> {
        let mut block = vec![0u8; len];
        word(&mut block, 0, len as u16);
        block
    }

    #[test]
    fn pe_copy_appends_the_fe2x_signature_at_wlength() {
        let block = pe_block(20);
        let mut data = vec![0xaau8; 40];
        assert!(get_file_version_info_ex_w(&block, &mut data));
        assert_eq!(&data[..20], &block[..]);
        assert_eq!(&data[20..24], b"FE2X");
        assert_eq!(
            &data[24..],
            &[0xaa; 16],
            "bytes past the signature are untouched"
        );
    }

    #[test]
    fn pe_copy_skips_the_signature_when_it_does_not_fit() {
        let block = pe_block(20);
        let mut data = vec![0xaau8; 23];
        assert!(get_file_version_info_ex_w(&block, &mut data));
        assert_eq!(&data[..20], &block[..]);
        assert_eq!(&data[20..], &[0xaa; 3]);
    }

    #[test]
    fn pe_copy_truncates_to_datasize() {
        let block = pe_block(20);
        let mut data = vec![0xaau8; 8];
        assert!(get_file_version_info_ex_w(&block, &mut data));
        assert_eq!(data, block[..8]);
    }

    #[test]
    fn pe_copy_handles_buffers_too_small_to_read_wlength() {
        let block = pe_block(20);
        let mut empty = [];
        assert!(get_file_version_info_ex_w(&block, &mut empty));

        let mut one_byte = [0xaau8];
        assert!(get_file_version_info_ex_w(&block, &mut one_byte));
        assert_eq!(one_byte, [block[0]]);
    }

    #[test]
    fn ne_copy_never_appends_the_signature() {
        let mut block = pe_block(20);
        block[4] = b'V'; // first key byte: VersionInfoIs16
        let mut data = vec![0xaau8; 40];
        assert!(get_file_version_info_ex_w(&block, &mut data));
        assert_eq!(&data[..20], &block[..]);
        assert_eq!(&data[20..], &[0xaa; 20]);
    }

    #[test]
    fn empty_block_reports_resource_data_not_found() {
        let mut data = vec![0u8; 8];
        assert!(!get_file_version_info_ex_w(&[], &mut data));
        assert!(!get_file_version_info_ex_w(&[0], &mut data));
    }
}
