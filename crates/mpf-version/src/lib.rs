//! Rust port of the logic exported by Wine's `dlls/version/version.c` and the
//! forwarded APIs in `dlls/kernelbase/version.c`.
//!
//! `VerInstallFileA/W` run over the `VersionFileSystem` abstraction; the
//! [`StdFs`] adapter and path convenience functions exercise the same flow on
//! real host files. The kernelbase crate supplies the version-resource,
//! `VerQueryValue`, `VerFindFile`, and `VerLanguageName` safe interfaces. This
//! is not yet a raw Windows ABI DLL: callers provide process-dependent system
//! directories and ANSI code-page behavior.
//!
//! Ported (verified against the reference by table tests):
//! - `error_to_vif` (`_error2vif`): maps a Win32 error to a `VIF_*` bit.
//! - `validate_ver_install_file_source`: checks the required source pointers at the
//!   start of `VerInstallFileA` and returns `VIF_CANNOTREADSRC` when either is null.
//! - `ver_install_file_names`: builds the source/destination paths and applies the
//!   `destdir` null-or-empty fallback used by `VerInstallFileA`.
//! - `lz_copy_error_to_vif`: the `LZCopy` error switch in `VerInstallFileA`.
//! - `fetch_version_block` (`_fetch_versioninfo`, retry loop): reads a version block
//!   through `VersionFileSystem`, growing the buffer to the block's declared length.
//! - `fixed_file_info` (`_fetch_versioninfo`, locate step): reads the
//!   `VS_FIXEDFILEINFO` from a version block, including the UTF-16 marker check.
//! - `fetch_fixed_file_info`: `fetch_version_block` followed by `fixed_file_info`.
//! - `compare_file_versions`: the version and type mismatch bits of `VerInstallFileA`.
//! - `ver_install_file_version_status`: the non-force version-info lookup and
//!   comparison branch of `VerInstallFileA`, including a missing source resource.
//! - `temp_file_tail` (the `strrchr` step): the tail of a temp path, from its last backslash.
//! - `temp_file_outcome` (the `tmpfilelen` check): the buffer-size result for the temp name.
//! - `ver_install_file_a` (`VerInstallFileA`): the full decision flow, including the
//!   `VIFF_FORCEINSTALL` temp-file reuse, the `VIFF_DONTDELETEOLD` stale-copy rule,
//!   and the delete, move, and cleanup error bits.
//! - `ver_install_file_w` (`VerInstallFileW`): wide-input conversion through a
//!   caller-provided `VersionAnsiCodec`, followed by the A-export flow and its
//!   `VIF_BUFFTOOSMALL` length update.
//! - Filesystem-backed `ver_find_file_a_fs` / `ver_find_file_w_fs` and
//!   `StdFs`-backed `ver_install_file_a_paths` / `ver_install_file_w_paths`.
//! - PE version-resource reading, explicit language-candidate selection, size
//!   and data APIs, `VerQueryValueA/W` safe projections, and the `VerLanguageNameA/W`
//!   language table captured from the Wine 11.22 runtime.
//! - The 16 public `version.spec` names, checked against Wine's live export table.
//!
//! Still incomplete for full behavioral equivalence:
//! - PE key matching folds only ASCII. The live Wine 11.22 probe confirms the
//!   tested non-ASCII pairs remain case-sensitive, but does not establish every
//!   Unicode case-mapping edge.
//! - A API helpers require caller-supplied code-page conversion; they do not
//!   obtain the process's actual `CP_ACP` themselves.
//! - `VerFindFile` lookup does not reproduce the host process SearchPath, Windows
//!   directory discovery, or sharing locks. Callers supply those system paths.
//! - Export wrappers model values and errors with safe Rust buffers, not the raw
//!   pointer/heap-failure behavior of the Windows ABI.
//! - `StdFs::lz_copy` uses the portable `mpf-lz32` reader; it does not reproduce
//!   every Win32 handle, sharing, and error condition of Wine's LZCopy API.

mod exports;
mod find_fs;
mod ne;
mod query;
mod resource;
mod std_fs;

pub use exports::{export_kind, ExportKind, EXPORTS};
pub use find_fs::{ver_find_file_a_fs, ver_find_file_w_fs, VerFindFileFsResult};
pub use ne::query_ne_block;
pub use query::{
    query_value_a, query_value_w, query_value_w_ne, NeValueW, VersionQueryAnsiCodec, VersionValue,
    VersionValueA,
};
pub use resource::{
    get_file_version_info_ex_w, is_16bit, localized_language_candidates, read_version_resource,
    read_version_resource_ne, read_version_resource_pe,
    read_version_resource_pe_with_language_candidates,
    read_version_resource_with_language_candidates, version_info_size, FILE_VER_GET_LOCALISED,
    VERSION_SIGNATURE, VS_FILE_INFO, VS_VERSION_INFO,
};
pub use std_fs::{fixture_size, StdFs};

/// ANSI codec that maps UTF-16 to UTF-8. The `StdFs` convenience entry points
/// use it so wide paths reach the byte-oriented filesystem layer losslessly
/// for valid text.
#[derive(Debug, Clone, Copy, Default)]
pub struct Utf8Codec;

impl VersionAnsiCodec for Utf8Codec {
    fn wide_to_ansi(&self, text: &[u16]) -> Vec<u8> {
        let text = &text[..text
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(text.len())];
        let mut out = String::new();
        for unit in char::decode_utf16(text.iter().copied()) {
            match unit {
                Ok(ch) => out.push(ch),
                Err(_) => out.push('\u{fffd}'),
            }
        }
        out.into_bytes()
    }
}

/// `VIF_TEMPFILE`: the temp file name was returned to the caller.
pub const VIF_TEMPFILE: u32 = 0x0000_0001;
/// `VIF_MISMATCH`: the source and destination differ.
pub const VIF_MISMATCH: u32 = 0x0000_0002;
/// `VIF_SRCOLD`: the source is older than the destination.
pub const VIF_SRCOLD: u32 = 0x0000_0004;
/// `VIF_DIFFTYPE`: the file type or subtype differs.
pub const VIF_DIFFTYPE: u32 = 0x0000_0020;
/// `VIF_OUTOFSPACE`: writing the temp file failed for lack of space.
pub const VIF_OUTOFSPACE: u32 = 0x0000_0100;
/// `VIF_ACCESSVIOLATION`: access to the destination was denied.
pub const VIF_ACCESSVIOLATION: u32 = 0x0000_0200;
/// `VIF_SHARINGVIOLATION`: the destination is in use by another process.
pub const VIF_SHARINGVIOLATION: u32 = 0x0000_0400;
/// `VIF_OUTOFMEMORY`: an LZ buffer could not be allocated.
pub const VIF_OUTOFMEMORY: u32 = 0x0000_8000;
/// `VIF_CANNOTREADSRC`: the source file could not be read.
pub const VIF_CANNOTREADSRC: u32 = 0x0001_0000;
/// `VIF_BUFFTOOSMALL`: the caller's temp-name buffer is too small.
pub const VIF_BUFFTOOSMALL: u32 = 0x0004_0000;
/// `VIF_WRITEPROT`: the destination is read-only.
pub const VIF_WRITEPROT: u32 = 0x0000_0040;
/// `VIF_CANNOTCREATE`: the temp file could not be created.
pub const VIF_CANNOTCREATE: u32 = 0x0000_0800;
/// `VIF_CANNOTDELETE`: the destination could not be deleted.
pub const VIF_CANNOTDELETE: u32 = 0x0000_1000;
/// `VIF_CANNOTRENAME`: the temp file could not be moved to the destination.
pub const VIF_CANNOTRENAME: u32 = 0x0000_2000;
/// `VIF_CANNOTDELETECUR`: the stale copy in the current directory could not be deleted.
pub const VIF_CANNOTDELETECUR: u32 = 0x0000_4000;

/// `VIFF_FORCEINSTALL`: install without version checks, reusing a named temp file if it exists.
pub const VIFF_FORCEINSTALL: u32 = 0x0000_0001;
/// `VIFF_DONTDELETEOLD`: keep the stale copy in the current directory.
pub const VIFF_DONTDELETEOLD: u32 = 0x0000_0002;

/// `VFFF_ISSHAREDFILE`: install a shared file under the system directory.
pub const VFFF_ISSHAREDFILE: u32 = 0x0001;
/// `VFF_CURNEDEST`: the current file is not in its destination directory.
pub const VFF_CURNEDEST: u32 = 0x0001;
/// `VFF_FILEINUSE`: the current file could not be opened with the exclusive access requested by Wine.
pub const VFF_FILEINUSE: u32 = 0x0002;
/// `VFF_BUFFTOOSMALL`: an output buffer is smaller than the required path.
pub const VFF_BUFFTOOSMALL: u32 = 0x0004;

/// `VS_FFI_SIGNATURE`, the magic value of a `VS_FIXEDFILEINFO`.
pub const VS_FFI_SIGNATURE: u32 = 0xfeef_04bd;

const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_SHARING_VIOLATION: u32 = 32;

const FILE_ATTRIBUTE_READONLY: u32 = 0x0000_0001;

const LZERROR_BADINHANDLE: i32 = -1;
const LZERROR_BADOUTHANDLE: i32 = -2;
const LZERROR_READ: i32 = -3;
const LZERROR_WRITE: i32 = -4;
const LZERROR_GLOBALLOC: i32 = -5;
const LZERROR_GLOBLOCK: i32 = -6;
const LZERROR_BADVALUE: i32 = -7;
const LZERROR_UNKNOWNALG: i32 = -8;

/// Offset of `VS_FIXEDFILEINFO` in a version block (`buf + 0x14`).
const FFI_OFFSET: usize = 0x14;
/// Offset used when the block's marker word is `UNICODE_MARKER` (`buf + 0x28`).
const UNICODE_FFI_OFFSET: usize = 0x28;
/// The value the reference reads at `FFI_OFFSET` to detect a UTF-16 block.
const UNICODE_MARKER: u32 = 0x004f_0049;
/// Size of `VS_FIXEDFILEINFO`: thirteen DWORDs.
const FFI_LEN: usize = 13 * 4;

/// `_error2vif`: the `VIF_*` bit for a Win32 error, or 0 when there is none.
pub fn error_to_vif(error: u32) -> u32 {
    match error {
        ERROR_ACCESS_DENIED => VIF_ACCESSVIOLATION,
        ERROR_SHARING_VIOLATION => VIF_SHARINGVIOLATION,
        _ => 0,
    }
}

/// Validates the required source pointers at the start of `VerInstallFileA`.
/// Wine returns `VIF_CANNOTREADSRC` when either `srcdir` or `srcfilename` is null.
pub fn validate_ver_install_file_source(
    srcdir: Option<&[u8]>,
    srcfilename: Option<&[u8]>,
) -> Result<(), u32> {
    if srcdir.is_none() || srcfilename.is_none() {
        Err(VIF_CANNOTREADSRC)
    } else {
        Ok(())
    }
}

/// Source and destination names prepared at the start of `VerInstallFileA`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerInstallFileNames<'a> {
    /// `"%s\\%s"` built from `srcdir` and `srcfilename`.
    pub source: Vec<u8>,
    /// `"%s\\%s"` built from the selected destination directory and `destfilename`.
    pub destination: Vec<u8>,
    /// The directory used for the destination path. `VerInstallFileA` falls back to
    /// `srcdir` when `destdir` is null or empty.
    pub destination_dir: &'a [u8],
}

/// Builds the source and destination paths from the first `VerInstallFileA` setup
/// block. The source directory and source filename are the only null-checked
/// inputs in that block; if either is missing, the reference returns
/// `VIF_CANNOTREADSRC`. A null or empty destination directory means "use srcdir".
pub fn ver_install_file_names<'a>(
    srcdir: Option<&'a [u8]>,
    srcfilename: Option<&[u8]>,
    destdir: Option<&'a [u8]>,
    destfilename: &[u8],
) -> Result<VerInstallFileNames<'a>, u32> {
    let (srcdir, srcfilename) = match (srcdir, srcfilename) {
        (Some(srcdir), Some(srcfilename)) => (srcdir, srcfilename),
        _ => return Err(VIF_CANNOTREADSRC),
    };
    let destination_dir = match destdir {
        Some(dir) if !dir.is_empty() => dir,
        _ => srcdir,
    };

    Ok(VerInstallFileNames {
        source: join_with_backslash(srcdir, srcfilename),
        destination: join_with_backslash(destination_dir, destfilename),
        destination_dir,
    })
}

fn join_with_backslash(dir: &[u8], filename: &[u8]) -> Vec<u8> {
    let mut path = Vec::with_capacity(dir.len() + 1 + filename.len());
    path.extend_from_slice(dir);
    path.push(b'\\');
    path.extend_from_slice(filename);
    path
}

/// The `LZCopy` error switch in `VerInstallFileA`. Non-error and unknown values
/// map to 0, which the reference also ignores.
pub fn lz_copy_error_to_vif(ret: i32) -> u32 {
    match ret {
        LZERROR_BADINHANDLE | LZERROR_READ | LZERROR_BADVALUE | LZERROR_UNKNOWNALG => {
            VIF_CANNOTREADSRC
        }
        LZERROR_BADOUTHANDLE | LZERROR_WRITE => VIF_OUTOFSPACE,
        LZERROR_GLOBALLOC | LZERROR_GLOBLOCK => VIF_OUTOFMEMORY,
        _ => 0,
    }
}

/// `VS_FIXEDFILEINFO`: thirteen little-endian DWORDs, in file order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FixedFileInfo {
    pub signature: u32,
    pub struc_version: u32,
    pub file_version_ms: u32,
    pub file_version_ls: u32,
    pub product_version_ms: u32,
    pub product_version_ls: u32,
    pub file_flags_mask: u32,
    pub file_flags: u32,
    pub file_os: u32,
    pub file_type: u32,
    pub file_subtype: u32,
    pub file_date_ms: u32,
    pub file_date_ls: u32,
}

impl FixedFileInfo {
    fn from_words(words: [u32; 13]) -> Self {
        let [signature, struc_version, file_version_ms, file_version_ls, product_version_ms, product_version_ls, file_flags_mask, file_flags, file_os, file_type, file_subtype, file_date_ms, file_date_ls] =
            words;
        Self {
            signature,
            struc_version,
            file_version_ms,
            file_version_ls,
            product_version_ms,
            product_version_ls,
            file_flags_mask,
            file_flags,
            file_os,
            file_type,
            file_subtype,
            file_date_ms,
            file_date_ls,
        }
    }
}

/// The locate step of `_fetch_versioninfo`: reads the `VS_FIXEDFILEINFO` from a
/// version block. The block holds a UTF-16 marker word at `0x14` (`0x004f0049`
/// in the reference's check); when it is set, the structure is at `0x28`. The
/// signature is not checked, because the reference only logs a warning when it
/// is wrong. Returns `None` when the block is too short to hold the structure.
pub fn fixed_file_info(block: &[u8]) -> Option<FixedFileInfo> {
    let marker = block.get(FFI_OFFSET..FFI_OFFSET + 4)?;
    let at = if le_u32(marker) == UNICODE_MARKER {
        UNICODE_FFI_OFFSET
    } else {
        FFI_OFFSET
    };
    let bytes = block.get(at..at + FFI_LEN)?;
    let words = std::array::from_fn(|i| le_u32(&bytes[4 * i..]));
    Some(FixedFileInfo::from_words(words))
}

/// The version and type comparison in `VerInstallFileA`. A destination newer than
/// the source sets `VIF_MISMATCH | VIF_SRCOLD`. Differing file type or subtype
/// sets `VIF_MISMATCH | VIF_DIFFTYPE`.
pub fn compare_file_versions(dest: &FixedFileInfo, src: &FixedFileInfo) -> u32 {
    let mut xret = 0;
    if (dest.file_version_ms, dest.file_version_ls) > (src.file_version_ms, src.file_version_ls) {
        xret |= VIF_MISMATCH | VIF_SRCOLD;
    }
    if dest.file_type != src.file_type || dest.file_subtype != src.file_subtype {
        xret |= VIF_MISMATCH | VIF_DIFFTYPE;
    }
    xret
}

/// Applies the version-info branch of `VerInstallFileA` after its file lookups.
///
/// With `force_install`, Wine skips version lookup and comparison. Otherwise,
/// it compares versions only when destination info was fetched; if destination
/// info exists but source info could not be fetched, Wine marks the source old
/// (`VIF_MISMATCH | VIF_SRCOLD`). If destination info is unavailable, this
/// branch leaves the result unchanged at zero.
pub fn ver_install_file_version_status(
    force_install: bool,
    destination: Option<&FixedFileInfo>,
    source: Option<&FixedFileInfo>,
) -> u32 {
    if force_install {
        return 0;
    }

    match (destination, source) {
        (Some(destination), Some(source)) => compare_file_versions(destination, source),
        (Some(_), None) => VIF_MISMATCH | VIF_SRCOLD,
        (None, _) => 0,
    }
}

/// The temp-name tail from `strrchr(tmpfn, '\\')`, as `VerInstallFileA` uses
/// it. The tail includes the backslash. A path with no backslash is returned
/// whole.
pub fn temp_file_tail(path: &[u8]) -> &[u8] {
    let last = path.iter().rposition(|&c| c == b'\\').unwrap_or(0);
    &path[last..]
}

/// Result of the `tmpfilelen` check in `VerInstallFileA`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempFile<'a> {
    /// The buffer is smaller than the name: the caller deletes the temp file.
    BufferTooSmall,
    /// `name` is copied to the caller's buffer, and `len` (with the NUL) is returned.
    Copied { name: &'a [u8], len: u32 },
}

impl TempFile<'_> {
    /// The `VIF_*` bit that the reference ORs into the install result.
    pub fn flag(&self) -> u32 {
        match self {
            TempFile::BufferTooSmall => VIF_BUFFTOOSMALL,
            TempFile::Copied { .. } => VIF_TEMPFILE,
        }
    }
}

/// The `tmpfilelen` check in `VerInstallFileA`, for a non-zero `xret`. The
/// reference tests `tmpfilelen < strlen(tail)`, so a buffer exactly as long as
/// the tail passes. Its `strcpy` then writes one byte past that buffer. This port
/// keeps the same rule and reports `tail.len() + 1` as the length, but it cannot
/// write into the caller's buffer.
pub fn temp_file_outcome(tail: &[u8], tmpfilelen: u32) -> TempFile<'_> {
    if (tmpfilelen as usize) < tail.len() {
        TempFile::BufferTooSmall
    } else {
        TempFile::Copied {
            name: tail,
            len: (tail.len() + 1) as u32,
        }
    }
}

/// Inputs to the pure directory-selection logic in `VerFindFileA/W`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerFindFileInput<'a> {
    pub flags: u32,
    pub filename_present: bool,
    pub app_dir: Option<&'a [u8]>,
    pub windows_dir: &'a [u8],
    pub system_dir: &'a [u8],
    pub file_in_app_dir: bool,
    pub file_in_windows_dir: bool,
    pub file_in_system_dir: bool,
    /// Whether `SearchPathA(NULL, filename, ...)` finds the file.
    pub file_on_search_path: bool,
    pub current_file_exists: bool,
    pub current_file_exclusive_open_succeeds: bool,
}

/// Directory choices and status flags returned by `VerFindFileA/W`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerFindFileOutcome<'a> {
    pub current_dir: &'a [u8],
    pub destination_dir: &'a [u8],
    pub flags: u32,
}

/// Computes the A export's directory choices using precomputed filesystem facts.
pub fn ver_find_file_a(input: VerFindFileInput<'_>) -> VerFindFileOutcome<'_> {
    let shared = input.flags & VFFF_ISSHAREDFILE != 0;
    let app_dir = input.app_dir.unwrap_or(b"");
    let mut current_dir = b"".as_slice();
    let destination_dir;
    let mut flags = 0;

    if shared {
        destination_dir = input.system_dir;
        if input.filename_present {
            if input.file_in_system_dir {
                current_dir = input.system_dir;
            } else if input.app_dir.is_some() && input.file_in_app_dir {
                current_dir = app_dir;
            }
            if !input.file_in_system_dir {
                flags |= VFF_CURNEDEST;
            }
        }
    } else {
        destination_dir = app_dir;
        if input.filename_present {
            if input.file_in_app_dir {
                current_dir = app_dir;
            } else if input.file_in_windows_dir {
                current_dir = input.windows_dir;
            } else if input.file_in_system_dir {
                current_dir = input.system_dir;
            }
            if !app_dir.is_empty() {
                if !input.file_in_app_dir {
                    flags |= VFF_CURNEDEST;
                }
            } else if input.file_on_search_path {
                flags |= VFF_CURNEDEST;
            }
        }
    }

    if input.filename_present
        && input.current_file_exists
        && !input.current_file_exclusive_open_succeeds
    {
        flags |= VFF_FILEINUSE;
    }

    VerFindFileOutcome {
        current_dir,
        destination_dir,
        flags,
    }
}

/// Computes the W export's directory choices using precomputed filesystem facts.
pub fn ver_find_file_w(input: VerFindFileInput<'_>) -> VerFindFileOutcome<'_> {
    let shared = input.flags & VFFF_ISSHAREDFILE != 0;
    let app_dir = input.app_dir.unwrap_or(b"");
    let mut current_dir = b"".as_slice();
    let destination_dir;
    let mut flags = 0;

    if shared {
        destination_dir = input.system_dir;
        if input.filename_present {
            if input.file_in_system_dir {
                current_dir = input.system_dir;
            } else if input.app_dir.is_some() && input.file_in_app_dir {
                current_dir = app_dir;
                flags |= VFF_CURNEDEST;
            }
        }
    } else {
        destination_dir = app_dir;
        if input.filename_present {
            if input.file_in_app_dir {
                current_dir = app_dir;
            } else if input.file_in_windows_dir {
                current_dir = input.windows_dir;
                flags |= VFF_CURNEDEST;
            } else if input.file_in_system_dir {
                current_dir = input.system_dir;
                flags |= VFF_CURNEDEST;
            }
        }
    }

    if input.filename_present && !input.current_file_exclusive_open_succeeds {
        flags |= VFF_FILEINUSE;
    }

    VerFindFileOutcome {
        current_dir,
        destination_dir,
        flags,
    }
}

/// Applies Wine's required-size and buffer-too-small behavior for one output path.
/// The function reports required capacity including the NUL, but does not emulate
/// `lstrcpyn`'s partial write into caller-owned memory.
pub fn ver_find_file_output_size(path: &[u8], capacity: u32) -> (u32, bool) {
    let required = path.len().saturating_add(1).min(u32::MAX as usize) as u32;
    (required, capacity < required)
}

/// The file-system and version-resource operations `VerInstallFileA` performs.
/// Paths are ANSI byte slices without a trailing NUL.
pub trait VersionFileSystem {
    /// `LZOpenFileA(OF_READ)` on the source: whether it can be opened for reading.
    fn can_open_source(&mut self, path: &[u8]) -> bool;
    /// `GetFileAttributesA`: `None` when the path does not exist.
    fn file_attributes(&mut self, path: &[u8]) -> Option<u32>;
    /// `GetTempFileNameA(dir, "ver", 0, ...)`: a fresh name in `dir`, with the file created.
    fn temp_file_name(&mut self, dir: &[u8]) -> Vec<u8>;
    /// `OpenFile(OF_CREATE)`: creates or truncates the file, and reports success.
    fn create_file(&mut self, path: &[u8]) -> bool;
    /// `LZCopy`: copies the source into the open destination. Negative values are `LZERROR_*`.
    fn lz_copy(&mut self, source: &[u8], dest: &[u8]) -> i32;
    /// `GetFileVersionInfoA` with `capacity` bytes: the block, truncated to `capacity`,
    /// or `None` when the file has no version resource.
    fn version_info_block(&mut self, path: &[u8], capacity: u32) -> Option<Vec<u8>>;
    /// `DeleteFileA`: the Win32 error code on failure.
    fn delete_file(&mut self, path: &[u8]) -> Result<(), u32>;
    /// `MoveFileA`: the Win32 error code on failure. `VerInstallFileA` deletes the
    /// destination before it calls this, so the destination is absent.
    fn move_file(&mut self, from: &[u8], to: &[u8]) -> Result<(), u32>;
}

/// `alloclen` in `_fetch_versioninfo`.
const VERSION_BLOCK_INITIAL_LEN: u32 = 1000;

/// The retry loop of `_fetch_versioninfo`: reads the block with a buffer of
/// `alloclen` bytes, and grows the buffer to the block's declared length (its first
/// WORD) when the buffer is smaller. Returns `None` when the file has no version
/// resource or the block has no length word.
pub fn fetch_version_block<F: VersionFileSystem>(fs: &mut F, path: &[u8]) -> Option<Vec<u8>> {
    let mut capacity = VERSION_BLOCK_INITIAL_LEN;
    loop {
        let block = fs.version_info_block(path, capacity)?;
        let declared = match block.get(..2) {
            Some(&[lo, hi]) => u32::from(u16::from_le_bytes([lo, hi])),
            _ => return None,
        };
        if capacity >= declared {
            return Some(block);
        }
        capacity = declared;
    }
}

/// `_fetch_versioninfo`: the version block of `path` and its `VS_FIXEDFILEINFO`.
pub fn fetch_fixed_file_info<F: VersionFileSystem>(
    fs: &mut F,
    path: &[u8],
) -> Option<FixedFileInfo> {
    let block = fetch_version_block(fs, path)?;
    fixed_file_info(&block)
}

/// Inputs of `VerInstallFileA`. Null C pointers are `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerInstallFileArgs<'a> {
    pub flags: u32,
    pub srcfilename: Option<&'a [u8]>,
    pub destfilename: &'a [u8],
    pub srcdir: Option<&'a [u8]>,
    pub destdir: Option<&'a [u8]>,
    pub curdir: Option<&'a [u8]>,
    /// The caller's `tmpfile` buffer contents: a file name to reuse under `VIFF_FORCEINSTALL`.
    pub tmpfile: &'a [u8],
    /// The caller's `tmpfilelen`: the capacity of `tmpfile`, including the NUL.
    pub tmpfilelen: u32,
}

/// The result of `VerInstallFileA`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerInstallFileOutcome {
    /// The return value: `0`, or a `VIF_*` combination.
    pub xret: u32,
    /// The bytes the reference copies into `tmpfile` when `VIF_TEMPFILE` is set.
    pub temp_name: Option<Vec<u8>>,
    /// The value of `*tmpfilelen` after the call.
    pub tmpfilelen: u32,
}

/// The process ANSI code-page conversion used by `VerInstallFileW`.
///
/// Wine delegates this to `WideCharToMultiByte(CP_ACP, ...)`. The caller supplies
/// the active code page so this crate does not silently assume the host locale.
pub trait VersionAnsiCodec {
    /// Converts a UTF-16 string (without its terminating NUL) to the active ANSI code page.
    fn wide_to_ansi(&self, text: &[u16]) -> Vec<u8>;
}

/// Inputs to `VerInstallFileW`, represented as UTF-16 strings without terminating NULs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerInstallFileWArgs<'a> {
    pub flags: u32,
    pub srcfilename: Option<&'a [u16]>,
    pub destfilename: &'a [u16],
    pub srcdir: Option<&'a [u16]>,
    pub destdir: Option<&'a [u16]>,
    pub curdir: Option<&'a [u16]>,
    pub tmpfile: &'a [u16],
    /// Capacity of the caller's wide temp-file buffer, in UTF-16 code units.
    pub tmpfilelen: u32,
}

/// The scalar result of `VerInstallFileW`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerInstallFileWOutcome {
    pub xret: u32,
    /// Wine only updates the wide length on `VIF_BUFFTOOSMALL`; it passes the
    /// intermediate A-export byte count through unchanged.
    pub tmpfilelen: u32,
}

impl VerInstallFileOutcome {
    fn without_temp(xret: u32, tmpfilelen: u32) -> Self {
        Self {
            xret,
            temp_name: None,
            tmpfilelen,
        }
    }
}

/// `VerInstallFileA`: copies the source to a temp file, checks its version against
/// the destination, and moves it over the destination when the install proceeds.
///
/// When the result has `VIF_TEMPFILE`, the temp file is kept for the caller, and
/// `temp_name` carries its tail. The `VIFF_FORCEINSTALL` reuse path never reaches
/// that tail, because force leaves the version result at zero.
pub fn ver_install_file_a<F: VersionFileSystem>(
    fs: &mut F,
    args: VerInstallFileArgs<'_>,
) -> VerInstallFileOutcome {
    let names = match ver_install_file_names(
        args.srcdir,
        args.srcfilename,
        args.destdir,
        args.destfilename,
    ) {
        Ok(names) => names,
        Err(xret) => return VerInstallFileOutcome::without_temp(xret, args.tmpfilelen),
    };
    let VerInstallFileNames {
        source,
        destination,
        destination_dir: pdest,
    } = names;

    if !fs.can_open_source(&source) {
        return VerInstallFileOutcome::without_temp(VIF_CANNOTREADSRC, args.tmpfilelen);
    }
    if matches!(fs.file_attributes(&destination), Some(attr) if attr & FILE_ATTRIBUTE_READONLY != 0)
    {
        return VerInstallFileOutcome::without_temp(VIF_WRITEPROT, args.tmpfilelen);
    }

    let force = args.flags & VIFF_FORCEINSTALL != 0;
    let tmpfn = match existing_temp_file(fs, pdest, args.tmpfile, force) {
        Some(path) => path,
        None => match copy_to_temp_file(fs, pdest, &source) {
            Ok(path) => path,
            Err(xret) => return VerInstallFileOutcome::without_temp(xret, args.tmpfilelen),
        },
    };

    let dest_info = if force {
        None
    } else {
        fetch_fixed_file_info(fs, &destination)
    };
    let src_info = match dest_info {
        Some(_) => fetch_fixed_file_info(fs, &tmpfn),
        None => None,
    };
    let mut xret = ver_install_file_version_status(force, dest_info.as_ref(), src_info.as_ref());

    if xret != 0 {
        let outcome = temp_file_outcome(temp_file_tail(&tmpfn), args.tmpfilelen);
        xret |= outcome.flag();
        return match outcome {
            TempFile::BufferTooSmall => {
                let _ = fs.delete_file(&tmpfn);
                VerInstallFileOutcome::without_temp(xret, args.tmpfilelen)
            }
            TempFile::Copied { name, len } => VerInstallFileOutcome {
                xret,
                temp_name: Some(name.to_vec()),
                tmpfilelen: len,
            },
        };
    }

    if let Err(error) = delete_if_present(fs, &destination) {
        let _ = fs.delete_file(&tmpfn);
        return VerInstallFileOutcome::without_temp(
            error_to_vif(error) | VIF_CANNOTDELETE,
            args.tmpfilelen,
        );
    }
    if let Err(error) = delete_stale_copy(fs, &args, pdest) {
        xret |= error_to_vif(error) | VIF_CANNOTDELETECUR;
    }
    if let Err(error) = fs.move_file(&tmpfn, &destination) {
        xret |= error_to_vif(error) | VIF_CANNOTRENAME;
        let _ = fs.delete_file(&tmpfn);
    }
    VerInstallFileOutcome::without_temp(xret, args.tmpfilelen)
}

/// `VerInstallFileW` converts its string inputs using the process ANSI code page
/// before following the A-export implementation. Wine's output-buffer conversion
/// on a successful return reads the A-call's uninitialized temp buffer; this safe
/// model omits that undefined output and preserves only the deterministic result.
pub fn ver_install_file_w<F: VersionFileSystem, C: VersionAnsiCodec>(
    fs: &mut F,
    codec: &C,
    args: VerInstallFileWArgs<'_>,
) -> VerInstallFileWOutcome {
    let srcfilename = args.srcfilename.map(|text| codec.wide_to_ansi(text));
    let destfilename = codec.wide_to_ansi(args.destfilename);
    let srcdir = args.srcdir.map(|text| codec.wide_to_ansi(text));
    let destdir = args.destdir.map(|text| codec.wide_to_ansi(text));
    let curdir = args.curdir.map(|text| codec.wide_to_ansi(text));
    let tmpfile = codec.wide_to_ansi(args.tmpfile);
    let byte_capacity = args
        .tmpfilelen
        .wrapping_mul(std::mem::size_of::<u16>() as u32);

    let outcome = ver_install_file_a(
        fs,
        VerInstallFileArgs {
            flags: args.flags,
            srcfilename: srcfilename.as_deref(),
            destfilename: &destfilename,
            srcdir: srcdir.as_deref(),
            destdir: destdir.as_deref(),
            curdir: curdir.as_deref(),
            tmpfile: &tmpfile,
            tmpfilelen: byte_capacity,
        },
    );

    VerInstallFileWOutcome {
        xret: outcome.xret,
        tmpfilelen: if outcome.xret & VIF_BUFFTOOSMALL != 0 {
            outcome.tmpfilelen
        } else {
            args.tmpfilelen
        },
    }
}

/// `VerInstallFileA` over [`StdFs`] with real paths.
#[allow(clippy::too_many_arguments)]
pub fn ver_install_file_a_paths(
    fs: &mut StdFs,
    flags: u32,
    srcdir: Option<&[u8]>,
    srcfilename: Option<&[u8]>,
    destfilename: &[u8],
    destdir: Option<&[u8]>,
    curdir: Option<&[u8]>,
    tmpfile: &[u8],
    tmpfilelen: u32,
) -> VerInstallFileOutcome {
    ver_install_file_a(
        fs,
        VerInstallFileArgs {
            flags,
            srcfilename,
            destfilename,
            srcdir,
            destdir,
            curdir,
            tmpfile,
            tmpfilelen,
        },
    )
}

/// `VerInstallFileW` over [`StdFs`] with real paths, converting through
/// [`Utf8Codec`].
#[allow(clippy::too_many_arguments)]
pub fn ver_install_file_w_paths(
    fs: &mut StdFs,
    flags: u32,
    srcdir: Option<&[u16]>,
    srcfilename: Option<&[u16]>,
    destfilename: &[u16],
    destdir: Option<&[u16]>,
    curdir: Option<&[u16]>,
    tmpfile: &[u16],
    tmpfilelen: u32,
) -> VerInstallFileWOutcome {
    ver_install_file_w(
        fs,
        &Utf8Codec,
        VerInstallFileWArgs {
            flags,
            srcfilename,
            destfilename,
            srcdir,
            destdir,
            curdir,
            tmpfile,
            tmpfilelen,
        },
    )
}

/// The `VIFF_FORCEINSTALL` shortcut: a non-empty `tmpfile` that already exists in
/// `pdest` is used as the temp file, and the copy step is skipped.
fn existing_temp_file<F: VersionFileSystem>(
    fs: &mut F,
    pdest: &[u8],
    tmpfile: &[u8],
    force: bool,
) -> Option<Vec<u8>> {
    if !force || tmpfile.is_empty() {
        return None;
    }
    let path = join_with_backslash(pdest, tmpfile);
    fs.file_attributes(&path).map(|_| path)
}

/// The temp-file copy of `VerInstallFileA`: creates a temp file in `pdest`, then
/// copies the source into it. An LZ error that maps to a `VIF_*` bit is returned,
/// and the temp file is left in place, as the reference does.
fn copy_to_temp_file<F: VersionFileSystem>(
    fs: &mut F,
    pdest: &[u8],
    source: &[u8],
) -> Result<Vec<u8>, u32> {
    let tmpfn = fs.temp_file_name(pdest);
    if !fs.create_file(&tmpfn) {
        return Err(VIF_CANNOTCREATE);
    }
    match lz_copy_error_to_vif(fs.lz_copy(source, &tmpfn)) {
        0 => Ok(tmpfn),
        xret => Err(xret),
    }
}

/// `DeleteFileA` on `path` when it exists. A missing path is not an error.
fn delete_if_present<F: VersionFileSystem>(fs: &mut F, path: &[u8]) -> Result<(), u32> {
    if fs.file_attributes(path).is_some() {
        fs.delete_file(path)
    } else {
        Ok(())
    }
}

/// The stale copy of the destination in `curdir`, which `VerInstallFileA` removes
/// unless `VIFF_DONTDELETEOLD` is set, `curdir` is empty, or `curdir` is the
/// destination directory (`lstrcmpiA` equal).
fn delete_stale_copy<F: VersionFileSystem>(
    fs: &mut F,
    args: &VerInstallFileArgs<'_>,
    pdest: &[u8],
) -> Result<(), u32> {
    let curdir = match args.curdir {
        Some(curdir)
            if args.flags & VIFF_DONTDELETEOLD == 0
                && !curdir.is_empty()
                && !curdir.eq_ignore_ascii_case(pdest) =>
        {
            curdir
        }
        _ => return Ok(()),
    };
    delete_if_present(fs, &join_with_backslash(curdir, args.destfilename))
}

/// Reads a little-endian DWORD from the first four bytes of `bytes`.
fn le_u32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

#[cfg(test)]
mod tests {
    // Table rows are vectors printed by the Wine reference oracle: verbatim
    // extracts of dlls/version/version.c, built with ASan and UBSan.
    use super::*;

    fn ver(words: [u32; 4]) -> FixedFileInfo {
        FixedFileInfo {
            file_version_ms: words[0],
            file_version_ls: words[1],
            file_type: words[2],
            file_subtype: words[3],
            ..Default::default()
        }
    }

    /// Builds a version block the way the oracle driver does: fields at `at`,
    /// with the UTF-16 marker at `0x14` when `at` is `0x28`.
    fn version_block(at: usize, words: [u32; 13]) -> Vec<u8> {
        let mut block = vec![0u8; 0x80];
        if at == UNICODE_FFI_OFFSET {
            block[FFI_OFFSET..FFI_OFFSET + 4].copy_from_slice(&UNICODE_MARKER.to_le_bytes());
        }
        for (i, word) in words.iter().enumerate() {
            block[at + 4 * i..at + 4 * i + 4].copy_from_slice(&word.to_le_bytes());
        }
        block
    }

    #[test]
    fn ver_find_file_a_and_w_directory_selection_matches_reference_branches() {
        let base = VerFindFileInput {
            flags: 0,
            filename_present: true,
            app_dir: Some(b"app"),
            windows_dir: b"windows",
            system_dir: b"system",
            file_in_app_dir: false,
            file_in_windows_dir: true,
            file_in_system_dir: true,
            file_on_search_path: false,
            current_file_exists: true,
            current_file_exclusive_open_succeeds: false,
        };
        let ansi = ver_find_file_a(base);
        assert_eq!(ansi.current_dir, b"windows");
        assert_eq!(ansi.destination_dir, b"app");
        assert_eq!(ansi.flags, VFF_CURNEDEST | VFF_FILEINUSE);

        let wide = ver_find_file_w(base);
        assert_eq!(wide.current_dir, b"windows");
        assert_eq!(wide.destination_dir, b"app");
        assert_eq!(wide.flags, VFF_CURNEDEST | VFF_FILEINUSE);

        let shared = VerFindFileInput {
            flags: VFFF_ISSHAREDFILE,
            file_in_system_dir: false,
            current_file_exists: false,
            current_file_exclusive_open_succeeds: true,
            ..base
        };
        assert_eq!(ver_find_file_a(shared).flags, VFF_CURNEDEST);
        assert_eq!(ver_find_file_w(shared).flags, 0);
    }

    #[test]
    fn ver_find_file_a_and_w_output_size_includes_nul() {
        assert_eq!(ver_find_file_output_size(b"system", 7), (7, false));
        assert_eq!(ver_find_file_output_size(b"system", 6), (7, true));
        assert_eq!(ver_find_file_output_size(b"", 0), (1, true));
    }

    #[test]
    fn error_to_vif_matches_oracle() {
        const ROWS: [(u32, u32); 4] = [(0, 0x0), (5, 0x200), (32, 0x400), (33, 0x0)];
        for (error, flags) in ROWS {
            assert_eq!(error_to_vif(error), flags, "error {error}");
        }
    }

    #[test]
    fn ver_install_file_source_validation_matches_wine() {
        assert_eq!(
            validate_ver_install_file_source(None, Some(b"source.dll")),
            Err(VIF_CANNOTREADSRC)
        );
        assert_eq!(
            validate_ver_install_file_source(Some(b"source-dir"), None),
            Err(VIF_CANNOTREADSRC)
        );
        assert_eq!(
            validate_ver_install_file_source(None, None),
            Err(VIF_CANNOTREADSRC)
        );
        assert_eq!(
            validate_ver_install_file_source(Some(b""), Some(b"")),
            Ok(())
        );
        assert_eq!(
            validate_ver_install_file_source(Some(b"source-dir"), Some(b"source.dll")),
            Ok(())
        );
    }

    #[test]
    fn lz_copy_error_to_vif_matches_oracle() {
        const ROWS: [(i32, u32); 4] = [(-1, 0x1_0000), (-2, 0x100), (-5, 0x8000), (-9, 0x0)];
        for (ret, flags) in ROWS {
            assert_eq!(lz_copy_error_to_vif(ret), flags, "ret {ret}");
        }
    }

    #[test]
    fn ver_install_file_names_match_reference_path_setup() {
        /// (srcdir, destdir, source, destination, destination_dir, destfilename)
        type Row<'a> = (
            &'a [u8],
            Option<&'a [u8]>,
            &'a [u8],
            &'a [u8],
            &'a [u8],
            &'a [u8],
        );
        let rows: [Row; 5] = [
            (b"S", None, b"S\\src.dll", b"S\\dst.dll", b"S", b"dst.dll"),
            (
                b"S",
                Some(b""),
                b"S\\src.dll",
                b"S\\dst.dll",
                b"S",
                b"dst.dll",
            ),
            (
                b"S",
                Some(b"D"),
                b"S\\src.dll",
                b"D\\dst.dll",
                b"D",
                b"dst.dll",
            ),
            (b"", None, b"\\src.dll", b"\\dst.dll", b"", b"dst.dll"),
            (b"S", Some(b"D"), b"S\\src.dll", b"D\\", b"D", b""),
        ];

        for (srcdir, destdir, source, destination, destination_dir, destfilename) in rows {
            let names =
                ver_install_file_names(Some(srcdir), Some(b"src.dll"), destdir, destfilename)
                    .expect("valid source inputs");
            assert_eq!(
                names.source, source,
                "srcdir {srcdir:?} destdir {destdir:?}"
            );
            assert_eq!(
                names.destination, destination,
                "srcdir {srcdir:?} destdir {destdir:?}"
            );
            assert_eq!(
                names.destination_dir, destination_dir,
                "srcdir {srcdir:?} destdir {destdir:?}"
            );
        }
    }

    #[test]
    fn ver_install_file_names_reuses_source_validation() {
        assert_eq!(
            ver_install_file_names(None, Some(b"src.dll"), Some(b"D"), b"dst.dll"),
            Err(VIF_CANNOTREADSRC)
        );
        assert_eq!(
            ver_install_file_names(Some(b"S"), None, Some(b"D"), b"dst.dll"),
            Err(VIF_CANNOTREADSRC)
        );
    }

    #[test]
    fn fixed_file_info_matches_oracle() {
        const ROWS: [(usize, [u32; 13]); 4] = [
            (
                0x14,
                [
                    0xfeef_04bd,
                    0x0001_0000,
                    0x0001_0002,
                    0x0000_0003,
                    0x0001_0002,
                    0x0000_0003,
                    0x0000_003f,
                    0x0000_0000,
                    0x0004_0004,
                    0x0000_0001,
                    0x0000_0000,
                    0x01d0_a000,
                    0x1234_5678,
                ],
            ),
            (
                0x28,
                [
                    0xfeef_04bd,
                    0x0001_0000,
                    0x0002_0000,
                    0x0000_0004,
                    0x0002_0000,
                    0x0000_0004,
                    0x0000_003f,
                    0x0000_0002,
                    0x0004_0004,
                    0x0000_0002,
                    0x0000_0007,
                    0x0000_0000,
                    0xffff_ffff,
                ],
            ),
            (
                0x14,
                [
                    0x1234_5678,
                    0x0000_0000,
                    0x0000_0001,
                    0x0000_0002,
                    0x0000_0003,
                    0x0000_0004,
                    0x0000_0000,
                    0x0000_0000,
                    0x0000_0000,
                    0x0000_0000,
                    0x0000_0000,
                    0x0000_0000,
                    0x0000_0000,
                ],
            ),
            (
                0x28,
                [
                    0xfeef_04bd,
                    0x0001_0000,
                    0x0000_0005,
                    0x0000_0000,
                    0x0000_0005,
                    0x0000_0000,
                    0x0000_0000,
                    0x0000_0000,
                    0x0000_0000,
                    0x0000_0003,
                    0x0000_0001,
                    0x0000_0000,
                    0x0000_0000,
                ],
            ),
        ];
        for (at, words) in ROWS {
            let block = version_block(at, words);
            assert_eq!(
                fixed_file_info(&block),
                Some(FixedFileInfo::from_words(words)),
                "at {at:#x}"
            );
        }
    }

    #[test]
    fn fixed_file_info_rejects_short_blocks() {
        let words = [VS_FFI_SIGNATURE; 13];
        assert_eq!(fixed_file_info(&[]), None);
        let normal = version_block(FFI_OFFSET, words);
        assert_eq!(fixed_file_info(&normal[..0x17]), None);
        assert_eq!(fixed_file_info(&normal[..0x47]), None);
        assert!(fixed_file_info(&normal[..0x48]).is_some());
        let unicode = version_block(UNICODE_FFI_OFFSET, words);
        assert_eq!(fixed_file_info(&unicode[..0x5b]), None);
        assert!(fixed_file_info(&unicode[..0x5c]).is_some());
    }

    #[test]
    fn compare_file_versions_matches_oracle() {
        const ROWS: [([u32; 4], [u32; 4], u32); 6] = [
            ([1, 2, 1, 0], [1, 2, 1, 0], 0x0),
            ([2, 0, 1, 0], [1, 9, 1, 0], 0x6),
            ([1, 5, 1, 0], [1, 4, 1, 0], 0x6),
            ([1, 4, 1, 0], [1, 5, 1, 0], 0x0),
            ([1, 2, 1, 0], [1, 2, 3, 0], 0x22),
            ([1, 2, 1, 4], [1, 2, 1, 0], 0x22),
        ];
        for (dest, src, flags) in ROWS {
            assert_eq!(
                compare_file_versions(&ver(dest), &ver(src)),
                flags,
                "dest {dest:?} src {src:?}"
            );
        }
    }

    #[test]
    fn temp_file_tail_matches_oracle() {
        const ROWS: [(&[u8], usize); 3] = [
            (b"C:\\WINDOWS\\ver1.tmp", 10),
            (b"ver1.tmp", 0),
            (b"a\\b\\c", 3),
        ];
        for (path, tmplast) in ROWS {
            assert_eq!(temp_file_tail(path), &path[tmplast..]);
        }
    }

    #[test]
    fn temp_file_outcome_matches_oracle() {
        const ROWS: [(&[u8], u32, TempFile<'static>, u32); 4] = [
            (
                b"\\ver1.tmp",
                64,
                TempFile::Copied {
                    name: b"\\ver1.tmp",
                    len: 10,
                },
                0x7,
            ),
            (
                b"\\ver1.tmp",
                9,
                TempFile::Copied {
                    name: b"\\ver1.tmp",
                    len: 10,
                },
                0x7,
            ),
            (b"\\ver1.tmp", 8, TempFile::BufferTooSmall, 0x4_0006),
            (b"ver", 2, TempFile::BufferTooSmall, 0x4_0006),
        ];
        for (tail, tmpfilelen, expected, xret) in ROWS {
            let got = temp_file_outcome(tail, tmpfilelen);
            assert_eq!(got, expected, "tmpfilelen {tmpfilelen}");
            assert_eq!(VIF_MISMATCH | VIF_SRCOLD | got.flag(), xret);
        }
    }
}
