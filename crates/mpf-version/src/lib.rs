//! version subset for MPF: the headless logic of `dlls/version/version.c`.
//!
//! Reference Wine's `dlls/version` implements only `VerInstallFileA/W`; the
//! other exports forward to `dlls/kernelbase`. This crate ports the pure
//! decision helpers that `VerInstallFileA` applies to its inputs. They work on
//! byte buffers and slices, with no file, registry, or heap access. Paths are
//! ANSI byte slices without a trailing NUL.
//!
//! Ported (pure logic, verified against the reference by table tests):
//! - `error_to_vif` (`_error2vif`): maps a Win32 error to a `VIF_*` bit.
//! - `validate_ver_install_file_source`: checks the required source pointers at the
//!   start of `VerInstallFileA` and returns `VIF_CANNOTREADSRC` when either is null.
//! - `ver_install_file_names`: builds the source/destination paths and applies the
//!   `destdir` null-or-empty fallback used by `VerInstallFileA`.
//! - `lz_copy_error_to_vif`: the `LZCopy` error switch in `VerInstallFileA`.
//! - `fixed_file_info` (`_fetch_versioninfo`, locate step): reads the
//!   `VS_FIXEDFILEINFO` from a version block, including the UTF-16 marker check.
//! - `compare_file_versions`: the version and type mismatch bits of `VerInstallFileA`.
//! - `ver_install_file_version_status`: the non-force version-info lookup and
//!   comparison branch of `VerInstallFileA`, including a missing source resource.
//! - `temp_file_tail` (the `strrchr` step): the tail of a temp path, from its last backslash.
//! - `temp_file_outcome` (the `tmpfilelen` check): the buffer-size result for the temp name.
//! - `ver_find_file_a` / `ver_find_file_w`: directory selection, status flags, and output-buffer sizing for `VerFindFileA/W`, with file existence and sharing facts supplied by the caller.
//!
//! Partial: `VerInstallFileA` and `VerInstallFileW` are not exported as functions
//! here. What remains of them is file orchestration. A caller would combine the
//! helpers above into the `xret` value.
//!
//! Skipped exports (none is fully ported; reason per line):
//! - `GetFileVersionInfoA`: reads version resources from a file; in `dlls/kernelbase`.
//! - `GetFileVersionInfoW`: reads version resources from a file; in `dlls/kernelbase`.
//! - `GetFileVersionInfoExA`: reads version resources from a file; in `dlls/kernelbase`.
//! - `GetFileVersionInfoExW`: reads version resources from a file; in `dlls/kernelbase`.
//! - `GetFileVersionInfoSizeA`: queries a file on disk; in `dlls/kernelbase`.
//! - `GetFileVersionInfoSizeW`: queries a file on disk; in `dlls/kernelbase`.
//! - `GetFileVersionInfoSizeExA`: queries a file on disk; in `dlls/kernelbase`.
//! - `GetFileVersionInfoSizeExW`: queries a file on disk; in `dlls/kernelbase`.
//! - The actual filesystem checks inside `VerFindFileA/W` are caller-supplied facts here; the wrappers and path lookup are not performed.
//! - `VerLanguageNameA`: needs locale data; in `dlls/kernelbase/locale.c`.
//! - `VerLanguageNameW`: needs locale data; in `dlls/kernelbase/locale.c`.
//! - `VerQueryValueA`: parses a version block; pure, but in `dlls/kernelbase/version.c`.
//! - `VerQueryValueW`: parses a version block; pure, but in `dlls/kernelbase/version.c`.
//! - `VerInstallFileA`: partial (helpers above); file I/O, temp files, and moves are skipped.
//! - `VerInstallFileW`: partial (helpers above); `WideCharToMultiByte` and file I/O are skipped.
//!
//! Also skipped, not exported: the `_fetch_versioninfo` retry loop (it calls
//! `GetFileVersionInfoA` and the process heap), the `VerQueryValue` translation
//! block (its body is a comment, so it has no effect), and the `TRACE`, `WARN`,
//! and `FIXME` logging.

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
            } else if input.file_in_app_dir {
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

/// Applies Wine's required-size and buffer-too-small behavior for one output path.
/// The function reports required capacity including the NUL, but does not emulate
/// `lstrcpyn`'s partial write into caller-owned memory.
pub fn ver_find_file_output_size(path: &[u8], capacity: u32) -> (u32, bool) {
    let required = path.len().saturating_add(1).min(u32::MAX as usize) as u32;
    (required, capacity < required)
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
