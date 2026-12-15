//! Version resource reading and querying, from Wine's
//! `dlls/kernelbase/version.c`.
//!
//! PE resource walking and version-block queries are provided by `mpf-version`.
//! Callers can pass ordered thread/user/system language candidates to the
//! localized file APIs. 16-bit NE/OS2 resources are recognized and sized, but
//! not read from files yet.

use std::path::Path;

use mpf_version::{query_ne_block, query_value_a, query_value_w, VersionQueryAnsiCodec};

/// `RT_VERSION`, the resource type holding version information.
pub const VS_FILE_INFO: u16 = 16;
/// The resource name inside the `RT_VERSION` type.
pub const VS_VERSION_INFO: u16 = 1;
/// `FILE_VER_GET_LOCALISED`: prefer the neutral/current language over English.
pub const FILE_VER_GET_LOCALISED: u32 = 0x1;

/// The signature `GetFileVersionInfoEx` appends after a PE32 block.
const FE2X: [u8; 4] = *b"FE2X";
/// `sizeof(VS_FIXEDFILEINFO)`.
const VS_FIXEDFILEINFO_LEN: usize = 52;

const ERROR_INVALID_DATA: u32 = 13;
const ERROR_RESOURCE_TYPE_NOT_FOUND: u32 = 1813;
const ERROR_RESOURCE_DATA_NOT_FOUND: u32 = 1814;

/// A version resource block and whether it uses the 16-bit NE layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionBlock {
    /// The raw resource payload, without any appended `FE2X` signature.
    pub data: Vec<u8>,
    /// True for the 16-bit NE/OS2 layout.
    pub is_16bit: bool,
}

/// Wine's `VersionInfoIs16`: the byte at offset 4 is the NE key's first
/// character, or the high byte of the PE32 `wType` (zero for 0/1).
pub fn is_16bit(block: &[u8]) -> bool {
    block.get(4).is_some_and(|&byte| byte >= b' ')
}

/// Reads the `VS_VERSION_INFO` resource from a PE image using the default
/// English language preference.
pub fn read_version_resource_pe(data: &[u8], localised: bool) -> Option<VersionBlock> {
    read_version_resource_pe_with_language_candidates(data, localised, &[0x0409])
}

/// Reads the `VS_VERSION_INFO` resource from a PE image with explicit ordered
/// language preferences for localized lookup.
pub fn read_version_resource_pe_with_language_candidates(
    data: &[u8],
    localised: bool,
    preferred_languages: &[u16],
) -> Option<VersionBlock> {
    let block = mpf_version::read_version_resource_pe_with_language_candidates(
        data,
        localised,
        preferred_languages,
    )?;
    let is_16bit = is_16bit(&block);
    Some(VersionBlock {
        data: block,
        is_16bit,
    })
}

/// The value `GetFileVersionInfoSizeEx` returns for a resource block.
///
/// PE32: `len * 2 + 4`; 16-bit: `(len - sizeof(VS_FIXEDFILEINFO)) * 4`.
pub fn version_info_size(block: &[u8]) -> Option<u32> {
    if is_16bit(block) {
        u32::try_from(block.len().checked_sub(VS_FIXEDFILEINFO_LEN)?)
            .ok()?
            .checked_mul(4)
    } else {
        u32::try_from(block.len())
            .ok()?
            .checked_mul(2)?
            .checked_add(4)
    }
}

/// Copies a resource block into `data`, appending the `FE2X` signature for a
/// PE32 block when the caller's buffer is large enough.
///
/// `None` stands for a null `data` pointer and returns
/// `ERROR_INVALID_DATA`; an empty but non-null slice is valid and copies
/// nothing. Returns `Ok(true)` on success.
pub fn get_file_version_info_ex(
    block: &[u8],
    datasize: usize,
    data: Option<&mut [u8]>,
) -> Result<bool, u32> {
    let Some(data) = data else {
        return Err(ERROR_INVALID_DATA);
    };
    let len = block.len().min(datasize).min(data.len());
    data[..len].copy_from_slice(&block[..len]);
    if !is_16bit(block) {
        if let Some(length) = block.get(..2) {
            let w_length = usize::from(u16::from_le_bytes([length[0], length[1]]));
            let end = w_length.saturating_add(FE2X.len());
            if end <= datasize && end <= data.len() {
                data[w_length..end].copy_from_slice(&FE2X);
            }
        }
    }
    Ok(true)
}

/// The result of a successful `VerQueryValueW` lookup: the value's offset in
/// the block, its `wValueLength`, and whether the node is text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueryValue {
    /// Offset of the value within the block.
    pub offset: usize,
    /// `wValueLength`: characters for text, bytes for binary.
    pub len: u16,
    /// Whether the node is text (`wType != 0`).
    pub is_text: bool,
}

/// `VerQueryValueW` over an already-read block. Returns
/// `ERROR_RESOURCE_TYPE_NOT_FOUND` when a path component is missing.
pub fn ver_query_value_w(block: &[u8], sub_block: &[u16]) -> Result<QueryValue, u32> {
    query_value_w(block, sub_block)
        .map(|value| QueryValue {
            offset: value.offset,
            len: value.len,
            is_text: value.is_text,
        })
        .ok_or(ERROR_RESOURCE_TYPE_NOT_FOUND)
}

/// `VerQueryValueA` over an already-read block, converting the path and text
/// values through `codec`. Returns the owned ANSI value bytes; the export
/// places them in Wine's scratch area after the block.
pub fn ver_query_value_a(
    block: &[u8],
    sub_block: &[u8],
    codec: &impl VersionQueryAnsiCodec,
) -> Result<(Vec<u8>, u32, bool), u32> {
    query_value_a(block, sub_block, codec)
        .map(|value| (value.bytes, value.len as u32, value.is_text))
        .ok_or(ERROR_RESOURCE_TYPE_NOT_FOUND)
}

/// Reads the version resource from `path` using the default English language preference.
pub fn read_version_resource_file(path: &Path, localised: bool) -> Result<VersionBlock, u32> {
    read_version_resource_file_with_language_candidates(path, localised, &[0x0409])
}

/// Reads the version resource from `path` with explicit ordered language preferences.
pub fn read_version_resource_file_with_language_candidates(
    path: &Path,
    localised: bool,
    preferred_languages: &[u16],
) -> Result<VersionBlock, u32> {
    let data = std::fs::read(path).map_err(|_| ERROR_RESOURCE_DATA_NOT_FOUND)?;
    let resource = mpf_version::read_version_resource_with_language_candidates(
        &data,
        localised,
        preferred_languages,
    )
    .ok_or(ERROR_RESOURCE_DATA_NOT_FOUND)?;
    let is_16bit = is_16bit(&resource);
    Ok(VersionBlock {
        data: resource,
        is_16bit,
    })
}

/// `GetFileVersionInfoSizeEx` for a file path.
pub fn get_file_version_info_size_file(path: &Path, localised: bool) -> Result<u32, u32> {
    get_file_version_info_size_file_with_language_candidates(path, localised, &[0x0409])
}

/// `GetFileVersionInfoSizeEx` for a file path with explicit language preferences.
pub fn get_file_version_info_size_file_with_language_candidates(
    path: &Path,
    localised: bool,
    preferred_languages: &[u16],
) -> Result<u32, u32> {
    let block =
        read_version_resource_file_with_language_candidates(path, localised, preferred_languages)?;
    version_info_size(&block.data).ok_or(ERROR_RESOURCE_DATA_NOT_FOUND)
}

/// `GetFileVersionInfoEx` for a file path.
pub fn get_file_version_info_ex_file(
    path: &Path,
    localised: bool,
    datasize: usize,
    data: Option<&mut [u8]>,
) -> Result<bool, u32> {
    get_file_version_info_ex_file_with_language_candidates(
        path,
        localised,
        datasize,
        data,
        &[0x0409],
    )
}

/// `GetFileVersionInfoEx` for a file path with explicit language preferences.
pub fn get_file_version_info_ex_file_with_language_candidates(
    path: &Path,
    localised: bool,
    datasize: usize,
    data: Option<&mut [u8]>,
    preferred_languages: &[u16],
) -> Result<bool, u32> {
    let block =
        read_version_resource_file_with_language_candidates(path, localised, preferred_languages)?;
    get_file_version_info_ex(&block.data, datasize, data)
}

// Export-facing wrappers around the resource/query helpers above.
//
// These take safe buffers (or `&Path`) instead of raw pointers and return
// `Result<_, u32>` with the Win32 error the reference would report. The FFI
// layer maps `Err` to the reference's zero/FALSE return and `SetLastError`.

use mpf_version::{ver_find_file_a_fs, ver_find_file_w_fs, StdFs, VerFindFileFsResult};

const ERROR_INVALID_PARAMETER: u32 = 87;
const ERROR_BAD_PATHNAME: u32 = 161;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;

/// The Windows-1252 decoding table used by this host-side safe API. Native
/// Windows FFI should use the process's actual active code page.
const CP1252_EXTENDED: [u16; 32] = [
    0x20ac, 0x0081, 0x201a, 0x0192, 0x201e, 0x2026, 0x2020, 0x2021, 0x02c6, 0x2030, 0x0160, 0x2039,
    0x0152, 0x008d, 0x017d, 0x008f, 0x0090, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014,
    0x02dc, 0x2122, 0x0161, 0x203a, 0x0153, 0x009d, 0x017e, 0x0178,
];

fn ansi_to_wide(text: &[u8]) -> Vec<u16> {
    text.iter()
        .map(|&byte| match byte {
            0x80..=0x9f => CP1252_EXTENDED[(byte - 0x80) as usize],
            _ => byte as u16,
        })
        .collect()
}

fn wide_to_ansi(text: &[u16]) -> Vec<u8> {
    text.iter()
        .map(|&unit| {
            if unit <= 0x7f || (0xa0..=0xff).contains(&unit) {
                unit as u8
            } else if let Some(index) = CP1252_EXTENDED.iter().position(|&value| value == unit) {
                index as u8 + 0x80
            } else {
                b'?'
            }
        })
        .collect()
}

fn wide_path_units(text: &[u16]) -> &[u16] {
    &text[..text
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(text.len())]
}

#[cfg(unix)]
fn wide_to_path(text: &[u16]) -> std::path::PathBuf {
    std::path::PathBuf::from(String::from_utf16_lossy(wide_path_units(text)))
}

#[cfg(windows)]
fn wide_to_path(text: &[u16]) -> std::path::PathBuf {
    use std::os::windows::ffi::OsStringExt;
    std::path::PathBuf::from(std::ffi::OsString::from_wide(wide_path_units(text)))
}

/// `GetFileVersionInfoSizeExW`, including the null/empty filename checks.
pub fn get_file_version_info_size_ex_w(
    flags: u32,
    filename: Option<&[u16]>,
    ret_handle: Option<&mut u32>,
) -> Result<u32, u32> {
    get_file_version_info_size_ex_w_with_language_candidates(flags, filename, ret_handle, &[0x0409])
}

/// `GetFileVersionInfoSizeExW` with explicit ordered language preferences.
pub fn get_file_version_info_size_ex_w_with_language_candidates(
    flags: u32,
    filename: Option<&[u16]>,
    ret_handle: Option<&mut u32>,
    preferred_languages: &[u16],
) -> Result<u32, u32> {
    if let Some(handle) = ret_handle {
        *handle = 0;
    }
    let Some(filename) = filename else {
        return Err(ERROR_INVALID_PARAMETER);
    };
    if filename.is_empty() {
        return Err(ERROR_BAD_PATHNAME);
    }
    let localised = flags & FILE_VER_GET_LOCALISED != 0;
    let block = read_version_resource_file_with_language_candidates(
        &wide_to_path(filename),
        localised,
        preferred_languages,
    )
    .map_err(|_| ERROR_RESOURCE_DATA_NOT_FOUND)?;
    version_info_size(&block.data).ok_or(ERROR_RESOURCE_DATA_NOT_FOUND)
}

/// `GetFileVersionInfoSizeW` (always localised).
pub fn get_file_version_info_size_w(
    filename: Option<&[u16]>,
    ret_handle: Option<&mut u32>,
) -> Result<u32, u32> {
    get_file_version_info_size_ex_w(FILE_VER_GET_LOCALISED, filename, ret_handle)
}

/// `GetFileVersionInfoSizeA` (always localised).
pub fn get_file_version_info_size_a(
    filename: Option<&[u8]>,
    ret_handle: Option<&mut u32>,
) -> Result<u32, u32> {
    get_file_version_info_size_ex_a(FILE_VER_GET_LOCALISED, filename, ret_handle)
}

/// `GetFileVersionInfoSizeExA`.
pub fn get_file_version_info_size_ex_a(
    flags: u32,
    filename: Option<&[u8]>,
    ret_handle: Option<&mut u32>,
) -> Result<u32, u32> {
    get_file_version_info_size_ex_a_with_language_candidates(flags, filename, ret_handle, &[0x0409])
}

/// `GetFileVersionInfoSizeExA` with explicit ordered language preferences.
pub fn get_file_version_info_size_ex_a_with_language_candidates(
    flags: u32,
    filename: Option<&[u8]>,
    mut ret_handle: Option<&mut u32>,
    preferred_languages: &[u16],
) -> Result<u32, u32> {
    if let Some(handle) = ret_handle.as_deref_mut() {
        *handle = 0;
    }
    let Some(filename) = filename else {
        return Err(ERROR_INVALID_PARAMETER);
    };
    if filename.is_empty() {
        return Err(ERROR_BAD_PATHNAME);
    }
    let wide = ansi_to_wide(filename);
    get_file_version_info_size_ex_w_with_language_candidates(
        flags,
        Some(&wide),
        ret_handle,
        preferred_languages,
    )
}

/// `GetFileVersionInfoExW`, including the null-buffer check and the `FE2X`
/// append performed by the shared helper.
pub fn get_file_version_info_ex_w(
    flags: u32,
    filename: Option<&[u16]>,
    ignored: u32,
    datasize: usize,
    data: Option<&mut [u8]>,
) -> Result<bool, u32> {
    get_file_version_info_ex_w_with_language_candidates(
        flags,
        filename,
        ignored,
        datasize,
        data,
        &[0x0409],
    )
}

/// `GetFileVersionInfoExW` with explicit ordered language preferences.
pub fn get_file_version_info_ex_w_with_language_candidates(
    flags: u32,
    filename: Option<&[u16]>,
    _ignored: u32,
    datasize: usize,
    data: Option<&mut [u8]>,
    preferred_languages: &[u16],
) -> Result<bool, u32> {
    if data.is_none() {
        return Err(ERROR_INVALID_DATA);
    }
    let Some(filename) = filename else {
        return Err(ERROR_INVALID_PARAMETER);
    };
    if filename.is_empty() {
        return Err(ERROR_BAD_PATHNAME);
    }
    let localised = flags & FILE_VER_GET_LOCALISED != 0;
    let block = read_version_resource_file_with_language_candidates(
        &wide_to_path(filename),
        localised,
        preferred_languages,
    )
    .map_err(|_| ERROR_RESOURCE_DATA_NOT_FOUND)?;
    get_file_version_info_ex(&block.data, datasize, data)
}

/// `GetFileVersionInfoExA`.
pub fn get_file_version_info_ex_a(
    flags: u32,
    filename: Option<&[u8]>,
    ignored: u32,
    datasize: usize,
    data: Option<&mut [u8]>,
) -> Result<bool, u32> {
    get_file_version_info_ex_a_with_language_candidates(
        flags,
        filename,
        ignored,
        datasize,
        data,
        &[0x0409],
    )
}

/// `GetFileVersionInfoExA` with explicit ordered language preferences.
pub fn get_file_version_info_ex_a_with_language_candidates(
    flags: u32,
    filename: Option<&[u8]>,
    ignored: u32,
    datasize: usize,
    data: Option<&mut [u8]>,
    preferred_languages: &[u16],
) -> Result<bool, u32> {
    if data.is_none() {
        return Err(ERROR_INVALID_DATA);
    }
    let Some(filename) = filename else {
        return Err(ERROR_INVALID_PARAMETER);
    };
    if filename.is_empty() {
        return Err(ERROR_BAD_PATHNAME);
    }
    let wide = ansi_to_wide(filename);
    get_file_version_info_ex_w_with_language_candidates(
        flags,
        Some(&wide),
        ignored,
        datasize,
        data,
        preferred_languages,
    )
}

/// `GetFileVersionInfoW` (always localised).
pub fn get_file_version_info_w(
    filename: Option<&[u16]>,
    _ignored: u32,
    datasize: usize,
    data: Option<&mut [u8]>,
) -> Result<bool, u32> {
    get_file_version_info_ex_w(FILE_VER_GET_LOCALISED, filename, _ignored, datasize, data)
}

/// `GetFileVersionInfoA` (always localised).
pub fn get_file_version_info_a(
    filename: Option<&[u8]>,
    _ignored: u32,
    datasize: usize,
    data: Option<&mut [u8]>,
) -> Result<bool, u32> {
    get_file_version_info_ex_a(FILE_VER_GET_LOCALISED, filename, _ignored, datasize, data)
}

/// `VerQueryValueW` with the null block and empty-sub-block rules.
pub fn ver_query_value_w_export(
    block: Option<&[u8]>,
    sub_block: Option<&[u16]>,
) -> Result<VersionQueryValueW, u32> {
    ver_query_value_w_owned(block, sub_block)
}

/// Owned safe result of `VerQueryValueW`. `offset` is present when Wine returns
/// a pointer into the original block; it is absent for NE values converted into
/// the scratch area after the block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionQueryValueW {
    pub value: Vec<u8>,
    pub len: u32,
    pub is_text: bool,
    pub offset: Option<usize>,
}

/// `VerQueryValueW` projection covering PE values and NE CP_ACP conversions.
pub fn ver_query_value_w_owned(
    block: Option<&[u8]>,
    sub_block: Option<&[u16]>,
) -> Result<VersionQueryValueW, u32> {
    let block = block.ok_or(ERROR_INVALID_PARAMETER)?;
    let root: Vec<u16> = b"\\".iter().map(|&byte| byte as u16).collect();
    let path = sub_block.filter(|text| !text.is_empty()).unwrap_or(&root);
    let path = &path[..path
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(path.len())];

    if !is_16bit(block) {
        let value = ver_query_value_w(block, path)?;
        let byte_len = usize::from(value.len) * if value.is_text { 2 } else { 1 };
        return Ok(VersionQueryValueW {
            value: block
                .get(
                    value.offset
                        ..value
                            .offset
                            .checked_add(byte_len)
                            .ok_or(ERROR_INVALID_DATA)?,
                )
                .ok_or(ERROR_INVALID_DATA)?
                .to_vec(),
            len: u32::from(value.len),
            is_text: value.is_text,
            offset: Some(value.offset),
        });
    }

    let ansi_path = wide_to_ansi(path);
    let value = query_ne_block(block, &ansi_path).ok_or(ERROR_RESOURCE_TYPE_NOT_FOUND)?;
    let bytes = block
        .get(
            value.offset
                ..value
                    .offset
                    .checked_add(usize::from(value.len))
                    .ok_or(ERROR_INVALID_DATA)?,
        )
        .ok_or(ERROR_INVALID_DATA)?;
    let root_path = ansi_path.is_empty() || ansi_path.as_slice() == b"\\";
    let translation_path = ansi_path.eq_ignore_ascii_case(b"\\VarFileInfo\\Translation");
    if root_path || translation_path {
        return Ok(VersionQueryValueW {
            value: bytes.to_vec(),
            len: u32::from(value.len),
            is_text: false,
            offset: Some(value.offset),
        });
    }

    let Some(mpf_version::NeValueW::Wide(wide_value)) =
        mpf_version::query_value_w_ne(block, path, &LossyAnsiCodec)
    else {
        return Err(ERROR_INVALID_DATA);
    };
    let wide_bytes = wide_value
        .iter()
        .flat_map(|unit| unit.to_le_bytes())
        .collect();
    Ok(VersionQueryValueW {
        value: wide_bytes,
        len: wide_value.len() as u32,
        is_text: true,
        offset: None,
    })
}

/// `VerQueryValueA` with the null block and empty-sub-block rules. Returns the
/// owned ANSI value; the reference writes it into the block's scratch area.
pub fn ver_query_value_a_export(
    block: Option<&[u8]>,
    sub_block: Option<&[u8]>,
) -> Result<(Vec<u8>, u32, bool), u32> {
    let block = block.ok_or(ERROR_INVALID_PARAMETER)?;
    let sub_block = sub_block.filter(|text| !text.is_empty()).unwrap_or(b"\\");
    ver_query_value_a(block, sub_block, &LossyAnsiCodec)
}

#[derive(Debug, Clone, Copy)]
struct LossyAnsiCodec;

impl mpf_version::VersionQueryAnsiCodec for LossyAnsiCodec {
    fn ansi_to_wide(&self, text: &[u8]) -> Option<Vec<u16>> {
        Some(ansi_to_wide(text))
    }
    fn wide_to_ansi(&self, text: &[u16]) -> Option<Vec<u8>> {
        Some(wide_to_ansi(text))
    }
}

/// `VerFindFileA` with real lookups and caller buffers.
#[allow(clippy::too_many_arguments)]
pub fn ver_find_file_a(
    fs: &mut StdFs,
    flags: u32,
    filename: Option<&[u8]>,
    windows_dir: &[u8],
    system_dir: &[u8],
    app_dir: Option<&[u8]>,
    cur_dir: Option<&mut [u8]>,
    curdir_len: &mut u32,
    dest: Option<&mut [u8]>,
    dest_len: &mut u32,
) -> VerFindFileFsResult {
    ver_find_file_a_fs(
        fs,
        flags,
        filename,
        windows_dir,
        system_dir,
        app_dir,
        cur_dir,
        curdir_len,
        dest,
        dest_len,
    )
}

/// `VerFindFileW` with real lookups and caller wide buffers.
#[allow(clippy::too_many_arguments)]
pub fn ver_find_file_w(
    fs: &mut StdFs,
    flags: u32,
    filename: Option<&[u16]>,
    windows_dir: &[u16],
    system_dir: &[u16],
    app_dir: Option<&[u16]>,
    cur_dir: Option<&mut [u16]>,
    curdir_len: &mut u32,
    dest: Option<&mut [u16]>,
    dest_len: &mut u32,
) -> VerFindFileFsResult {
    ver_find_file_w_fs(
        fs,
        flags,
        filename,
        windows_dir,
        system_dir,
        app_dir,
        cur_dir,
        curdir_len,
        dest,
        dest_len,
    )
}

/// The English name of a primary language ID, for `LOCALE_SENGLANGUAGE`.
/// Exact primary-language names observed from Wine 11.22 `VerLanguageNameW`.
const LANGUAGE_NAMES: &[(u16, &str)] = &[
    (0x000, "English"),
    (0x001, "Arabic"),
    (0x002, "Bulgarian"),
    (0x003, "Catalan"),
    (0x004, "Chinese (Simplified)"),
    (0x005, "Czech"),
    (0x006, "Danish"),
    (0x007, "German"),
    (0x008, "Greek"),
    (0x009, "English"),
    (0x00a, "Spanish"),
    (0x00b, "Finnish"),
    (0x00c, "French"),
    (0x00d, "Hebrew"),
    (0x00e, "Hungarian"),
    (0x00f, "Icelandic"),
    (0x010, "Italian"),
    (0x011, "Japanese"),
    (0x012, "Korean"),
    (0x013, "Dutch"),
    (0x014, "Norwegian Bokmål"),
    (0x015, "Polish"),
    (0x016, "Portuguese"),
    (0x017, "Romansh"),
    (0x018, "Romanian"),
    (0x019, "Russian"),
    (0x01a, "Croatian"),
    (0x01b, "Slovak"),
    (0x01c, "Albanian"),
    (0x01d, "Swedish"),
    (0x01e, "Thai"),
    (0x01f, "Turkish"),
    (0x020, "Urdu"),
    (0x021, "Indonesian"),
    (0x022, "Ukrainian"),
    (0x023, "Belarusian"),
    (0x024, "Slovenian"),
    (0x025, "Estonian"),
    (0x026, "Latvian"),
    (0x027, "Lithuanian"),
    (0x028, "Tajik (Cyrillic)"),
    (0x029, "Persian"),
    (0x02a, "Vietnamese"),
    (0x02b, "Armenian"),
    (0x02c, "Azerbaijani (Latin)"),
    (0x02d, "Basque"),
    (0x02e, "Upper Sorbian"),
    (0x02f, "Macedonian"),
    (0x030, "Southern Sotho"),
    (0x031, "Tsonga"),
    (0x032, "Tswana"),
    (0x033, "Venda"),
    (0x034, "Xhosa"),
    (0x035, "Zulu"),
    (0x036, "Afrikaans"),
    (0x037, "Georgian"),
    (0x038, "Faroese"),
    (0x039, "Hindi"),
    (0x03a, "Maltese"),
    (0x03b, "Northern Sami"),
    (0x03c, "Irish"),
    (0x03d, "Yiddish"),
    (0x03e, "Malay"),
    (0x03f, "Kazakh"),
    (0x040, "Kyrgyz"),
    (0x041, "Swahili"),
    (0x042, "Turkmen"),
    (0x043, "Uzbek (Latin)"),
    (0x044, "Tatar"),
    (0x045, "Bangla"),
    (0x046, "Punjabi (Gurmukhi)"),
    (0x047, "Gujarati"),
    (0x048, "Odia"),
    (0x049, "Tamil"),
    (0x04a, "Telugu"),
    (0x04b, "Kannada"),
    (0x04c, "Malayalam"),
    (0x04d, "Assamese"),
    (0x04e, "Marathi"),
    (0x04f, "Sanskrit"),
    (0x050, "Mongolian"),
    (0x051, "Tibetan"),
    (0x052, "Welsh"),
    (0x053, "Khmer"),
    (0x054, "Lao"),
    (0x055, "Burmese"),
    (0x056, "Galician"),
    (0x057, "Konkani (Devanagari)"),
    (0x058, "Manipuri (Bangla)"),
    (0x059, "Sindhi (Arabic)"),
    (0x05a, "Syriac"),
    (0x05b, "Sinhala"),
    (0x05c, "Cherokee (Cherokee)"),
    (0x05d, "Inuktitut (Latin)"),
    (0x05e, "Amharic"),
    (0x05f, "Central Atlas Tamazight (Latin)"),
    (0x060, "Kashmiri (Arabic)"),
    (0x061, "Nepali"),
    (0x062, "Western Frisian"),
    (0x063, "Pashto"),
    (0x064, "Filipino"),
    (0x065, "Divehi"),
    (0x066, "Bini"),
    (0x067, "Fula (Latin)"),
    (0x068, "Hausa (Latin)"),
    (0x06a, "Yoruba"),
    (0x06b, "Quechua"),
    (0x06c, "Northern Sotho"),
    (0x06d, "Bashkir"),
    (0x06e, "Luxembourgish"),
    (0x06f, "Kalaallisut"),
    (0x070, "Igbo"),
    (0x071, "Kanuri (Latin)"),
    (0x072, "Oromo"),
    (0x073, "Tigrinya"),
    (0x074, "Guarani"),
    (0x075, "Hawaiian"),
    (0x076, "Latin"),
    (0x077, "Somali"),
    (0x078, "Sichuan Yi"),
    (0x079, "Papiamento"),
    (0x07a, "Mapuche"),
    (0x07c, "Mohawk"),
    (0x07e, "Breton"),
    (0x07f, "Invariant Language"),
    (0x080, "Uyghur"),
    (0x081, "Māori"),
    (0x082, "Occitan"),
    (0x083, "Corsican"),
    (0x084, "Swiss German"),
    (0x085, "Yakut"),
    (0x086, "Kʼicheʼ (Latin)"),
    (0x087, "Kinyarwanda"),
    (0x088, "Wolof"),
    (0x08c, "Persian"),
    (0x091, "Scottish Gaelic"),
    (0x092, "Central Kurdish (Arabic)"),
];

fn english_language_name(langid: u32) -> Option<&'static str> {
    let primary = (langid & 0x03ff) as u16;
    LANGUAGE_NAMES
        .iter()
        .find_map(|&(lang, name)| (lang == primary).then_some(name))
}

/// `VerLanguageNameA` (`LOCALE_SENGLANGUAGE`), with buffer-size semantics.
pub fn ver_language_name_a(lang: u32, buffer: Option<&mut [u8]>, size: u32) -> Result<u32, u32> {
    let name = english_language_name(lang).ok_or(ERROR_INVALID_PARAMETER)?;
    let encoded = wide_to_ansi(&name.encode_utf16().collect::<Vec<_>>());
    let required = encoded.len() + 1;
    if size == 0 {
        return Ok(required as u32);
    }
    let Some(buffer) = buffer else {
        return Err(ERROR_INVALID_PARAMETER);
    };
    if (size as usize).min(buffer.len()) < required {
        return Err(ERROR_INSUFFICIENT_BUFFER);
    }
    buffer[..encoded.len()].copy_from_slice(&encoded);
    buffer[encoded.len()] = 0;
    Ok(required as u32)
}

/// `VerLanguageNameW`.
pub fn ver_language_name_w(lang: u32, buffer: Option<&mut [u16]>, size: u32) -> Result<u32, u32> {
    let name = english_language_name(lang).ok_or(ERROR_INVALID_PARAMETER)?;
    let units: Vec<u16> = name.encode_utf16().collect();
    let required = units.len() + 1;
    if size == 0 {
        return Ok(required as u32);
    }
    let Some(buffer) = buffer else {
        return Err(ERROR_INVALID_PARAMETER);
    };
    if (size as usize).min(buffer.len()) < required {
        return Err(ERROR_INSUFFICIENT_BUFFER);
    }
    buffer[..units.len()].copy_from_slice(&units);
    buffer[units.len()] = 0;
    Ok(required as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    /// Builds one PE32 node. `children` are already-serialized nodes.
    fn node(key: &[u16], value: &[u16], w_type: u16, children: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&0u16.to_le_bytes()); // wLength, patched below
        out.extend_from_slice(&(value.len() as u16).to_le_bytes());
        out.extend_from_slice(&w_type.to_le_bytes());
        out.extend_from_slice(&key.iter().flat_map(|u| u.to_le_bytes()).collect::<Vec<_>>());
        out.push(0);
        out.push(0);
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out.extend_from_slice(
            &value
                .iter()
                .flat_map(|u| u.to_le_bytes())
                .collect::<Vec<_>>(),
        );
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out.extend_from_slice(children);
        let length = out.len();
        out[0..2].copy_from_slice(&(length as u16).to_le_bytes());
        out
    }

    fn file_description(text: &str) -> Vec<u8> {
        let mut value = w(text);
        value.push(0);
        node(&w("FileDescription"), &value, 1, &[])
    }

    fn string_file_info(child: &[u8]) -> Vec<u8> {
        node(&w("StringFileInfo"), &[], 0, child)
    }

    fn pe32_block(text: &str) -> Vec<u8> {
        let child = string_file_info(&file_description(text));
        node(&w("VS_VERSION_INFO"), &[], 0, &child)
    }

    /// Builds one NE16 node. Values are byte strings; NE16 has no `wType`.
    fn ne_node(key: &[u8], value: &[u8], children: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&0u16.to_le_bytes()); // wLength, patched below
        out.extend_from_slice(&(value.len() as u16).to_le_bytes());
        out.extend_from_slice(key);
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out.extend_from_slice(value);
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out.extend_from_slice(children);
        let length = out.len();
        out[0..2].copy_from_slice(&(length as u16).to_le_bytes());
        out
    }

    fn ne_block() -> Vec<u8> {
        let file_description = ne_node(b"FileDescription\0", b"hello", &[]);
        let string_file_info = ne_node(b"StringFileInfo\0", b"", &file_description);
        ne_node(b"VS_VERSION_INFO\0", b"", &string_file_info)
    }

    struct AsciiCodec;

    impl VersionQueryAnsiCodec for AsciiCodec {
        fn ansi_to_wide(&self, text: &[u8]) -> Option<Vec<u16>> {
            Some(text.iter().map(|&byte| byte as u16).collect())
        }
        fn wide_to_ansi(&self, text: &[u16]) -> Option<Vec<u8>> {
            Some(text.iter().map(|&unit| unit as u8).collect())
        }
    }

    #[test]
    fn pe32_size_matches_reference() {
        let block = pe32_block("1.2.3.4");
        assert_eq!(version_info_size(&block), Some(block.len() as u32 * 2 + 4));
    }

    #[test]
    fn ne16_size_matches_reference() {
        let block = ne_block();
        assert!(is_16bit(&block));
        assert_eq!(
            version_info_size(&block),
            Some((block.len() - VS_FIXEDFILEINFO_LEN) as u32 * 4)
        );
    }

    #[test]
    fn pe32_query_w_and_a_find_string_file_info() {
        let block = pe32_block("hello");
        let path = w("\\StringFileInfo\\FileDescription");
        let value = ver_query_value_w(&block, &path).unwrap();
        assert!(value.is_text);
        assert_eq!(value.len, 6); // "hello\0" in characters
        let expected: Vec<u8> = "hello\0"
            .encode_utf16()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        assert_eq!(
            &block[value.offset..value.offset + value.len as usize * 2],
            &expected[..]
        );

        let (bytes, len, is_text) =
            ver_query_value_a(&block, b"\\StringFileInfo\\FileDescription\0", &AsciiCodec).unwrap();
        assert!(is_text);
        assert_eq!(len, 6);
        assert_eq!(&bytes, b"hello\0");
    }

    #[test]
    fn query_reports_missing_component() {
        let block = pe32_block("hello");
        assert_eq!(
            ver_query_value_w(&block, &w("\\No\\Such\\Component")),
            Err(ERROR_RESOURCE_TYPE_NOT_FOUND)
        );
    }

    #[test]
    fn wide_query_converts_ne_text_and_keeps_root_value_in_the_block() {
        let block = ne_block();
        let queried = ver_query_value_w_owned(
            Some(&block),
            Some(&w("\\StringFileInfo\\FileDescription\0")),
        )
        .unwrap();
        assert!(queried.is_text);
        assert_eq!(queried.offset, None);
        assert_eq!(queried.len, 6);
        let text: Vec<u16> = queried
            .value
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
            .collect();
        assert_eq!(text, w("hello\0"));

        let root = ver_query_value_w_owned(Some(&block), None).unwrap();
        assert!(!root.is_text);
        assert!(root.offset.is_some());
        assert_eq!(root.len, 0);
    }

    #[test]
    fn get_info_copies_and_appends_fe2x() {
        let block = pe32_block("hello");
        let w_length = u16::from_le_bytes([block[0], block[1]]) as usize;
        let mut buffer = vec![0u8; w_length + 4];
        assert!(get_file_version_info_ex(&block, buffer.len(), Some(&mut buffer)).unwrap());
        assert_eq!(&buffer[..block.len()], &block[..]);
        assert_eq!(&buffer[w_length..w_length + 4], b"FE2X");

        // Too small for the signature: no append, but the block is copied.
        let mut small = vec![0u8; block.len()];
        assert!(get_file_version_info_ex(&block, small.len(), Some(&mut small)).unwrap());
        assert_eq!(&small[..block.len()], &block[..]);
        assert_eq!(&small[block.len()..], &[][..]);
    }

    #[test]
    fn get_info_rejects_null_buffer() {
        let block = pe32_block("hello");
        assert_eq!(
            get_file_version_info_ex(&block, 0, None),
            Err(ERROR_INVALID_DATA)
        );
    }

    #[test]
    fn pe_resource_lookup_reads_the_fixture() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/version-fixture.dll");
        let block = read_version_resource_file(&path, true).expect("fixture version resource");
        let fallback = read_version_resource_file_with_language_candidates(&path, true, &[0x0411])
            .expect("English fallback resource");
        assert_eq!(fallback, block);
        assert!(!block.is_16bit);
        let size = version_info_size(&block.data).unwrap();
        assert!(size > 0);

        let value = ver_query_value_w(
            &block.data,
            &w("\\StringFileInfo\\040904E4\\FileDescription"),
        )
        .unwrap();
        let text: String = block.data[value.offset..value.offset + value.len as usize * 2]
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
            .map(|unit| char::from_u32(unit as u32).unwrap_or('?'))
            .collect();
        assert_eq!(text.trim_end_matches('\0'), "MPF Version Fixture");

        let (bytes, len, is_text) = ver_query_value_a(
            &block.data,
            b"\\StringFileInfo\\040904E4\\FileDescription\0",
            &AsciiCodec,
        )
        .unwrap();
        assert!(is_text);
        assert_eq!(len, "MPF Version Fixture\0".len() as u32);
        assert_eq!(&bytes, b"MPF Version Fixture\0");
    }
    #[test]
    fn export_wrappers_size_query_and_errors() {
        const ERROR_INVALID_PARAMETER: u32 = 87;
        const ERROR_BAD_PATHNAME: u32 = 161;
        const ERROR_INSUFFICIENT_BUFFER: u32 = 122;

        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/version-fixture.dll");
        let wide: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
        let size =
            get_file_version_info_size_ex_w(FILE_VER_GET_LOCALISED, Some(&wide), None).unwrap();
        let fallback_size = get_file_version_info_size_ex_w_with_language_candidates(
            FILE_VER_GET_LOCALISED,
            Some(&wide),
            None,
            &[0x0411],
        )
        .unwrap();
        assert_eq!(fallback_size, size);
        assert!(size > 0);

        let mut buffer = vec![0u8; size as usize];
        assert!(get_file_version_info_ex_w(
            FILE_VER_GET_LOCALISED,
            Some(&wide),
            0,
            buffer.len(),
            Some(&mut buffer)
        )
        .unwrap());
        let mut fallback_buffer = vec![0u8; size as usize];
        assert!(get_file_version_info_ex_w_with_language_candidates(
            FILE_VER_GET_LOCALISED,
            Some(&wide),
            0,
            fallback_buffer.len(),
            Some(&mut fallback_buffer),
            &[0x0411],
        )
        .unwrap());
        assert_eq!(fallback_buffer, buffer);
        let ansi_path = path.to_string_lossy().as_bytes().to_vec();
        let ansi_size = get_file_version_info_size_ex_a_with_language_candidates(
            FILE_VER_GET_LOCALISED,
            Some(&ansi_path),
            None,
            &[0x0411],
        )
        .unwrap();
        assert_eq!(ansi_size, size);
        let mut ansi_buffer = vec![0u8; size as usize];
        assert!(get_file_version_info_ex_a_with_language_candidates(
            FILE_VER_GET_LOCALISED,
            Some(&ansi_path),
            0,
            ansi_buffer.len(),
            Some(&mut ansi_buffer),
            &[0x0411],
        )
        .unwrap());
        assert_eq!(ansi_buffer, buffer);
        let w_length = u16::from_le_bytes([buffer[0], buffer[1]]) as usize;
        assert_eq!(&buffer[w_length..w_length + 4], b"FE2X");

        let value = ver_query_value_w_export(
            Some(&buffer),
            Some(&w("\\StringFileInfo\\040904E4\\FileDescription")),
        )
        .unwrap();
        assert!(value.is_text);
        assert!(value.offset.is_some());
        let text: String = value
            .value
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
            .map(|unit| char::from_u32(unit as u32).unwrap_or('?'))
            .collect();
        assert_eq!(text.trim_end_matches('\0'), "MPF Version Fixture");

        let (ansi, len, is_text) = ver_query_value_a_export(
            Some(&buffer),
            Some(b"\\StringFileInfo\\040904E4\\FileDescription\0"),
        )
        .unwrap();
        assert!(is_text);
        assert_eq!(len, "MPF Version Fixture\0".len() as u32);
        assert_eq!(&ansi, b"MPF Version Fixture\0");

        assert_eq!(
            ver_query_value_w_export(Some(&buffer), Some(&w("\\No\\Such\\Component"))),
            Err(ERROR_RESOURCE_TYPE_NOT_FOUND)
        );
        assert_eq!(
            ver_query_value_w_export(None, Some(&w("\\"))),
            Err(ERROR_INVALID_PARAMETER)
        );
        assert_eq!(
            get_file_version_info_size_ex_w(0, None, None),
            Err(ERROR_INVALID_PARAMETER)
        );
        assert_eq!(
            get_file_version_info_size_ex_w(0, Some(&[]), None),
            Err(ERROR_BAD_PATHNAME)
        );
        assert_eq!(
            get_file_version_info_ex_w(0, Some(&wide), 0, 0, None),
            Err(ERROR_INVALID_DATA)
        );

        let mut name = [0u8; 32];
        let name_capacity = name.len() as u32;
        assert_eq!(
            ver_language_name_a(0x0409, Some(&mut name), name_capacity).unwrap(),
            8
        );
        assert_eq!(&name[..7], b"English");
        assert_eq!(
            ver_language_name_a(0x0409, Some(&mut name[..3]), 3),
            Err(ERROR_INSUFFICIENT_BUFFER)
        );
        assert_eq!(
            ver_language_name_a(0x0409, None, 32),
            Err(ERROR_INVALID_PARAMETER)
        );
        assert_eq!(
            ver_language_name_a(0x0409, Some(&mut name), 7),
            Err(ERROR_INSUFFICIENT_BUFFER)
        );
        assert_eq!(ver_language_name_a(0x0409, None, 0), Ok(8));
        assert_eq!(
            ver_language_name_a(0xFFFF, Some(&mut name), 32),
            Err(ERROR_INVALID_PARAMETER)
        );
        let mut bokmal = [0u8; 32];
        assert_eq!(ver_language_name_a(0x0414, Some(&mut bokmal), 32), Ok(17));
        assert_eq!(&bokmal[..16], b"Norwegian Bokm\xe5l");
        assert_eq!(bokmal[16], 0);
        let mut wide_name = [0u16; 32];
        let wide_name_capacity = wide_name.len() as u32;
        assert_eq!(
            ver_language_name_w(0x0409, Some(&mut wide_name), wide_name_capacity).unwrap(),
            8
        );
        let english: Vec<u16> = "English".encode_utf16().collect();
        assert_eq!(&wide_name[..7], english.as_slice());
        assert_eq!(ver_language_name_w(0x0409, None, 0), Ok(8));
    }
}
