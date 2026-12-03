//! Port of the portable helpers in Wine's `dlls/advpack`.
//!
//! Ported (all pure over strings):
//! - `strip_quotes` (`advpack.c`): drops one pair of single quotes from a token.
//! - `get_parameter` (`install.c`): sequential tokenizer over a parameter list.
//! - `is_full_path` (`install.c`): recognizes drive-letter and UNC paths.
//! - `convert_file_list` (`files.c`): normalizes a colon-separated file list.
//! - `file_in_list` (`files.c`): membership test over a double-NUL-terminated list.
//! - `parse_launch_inf_section_ex` (`install.c`, `LaunchINFSectionExW`): splits the
//!   INF,section,CAB,flags command line and selects the source directory.
//! - `parse_del_node_rundll32` (`files.c`, `DelNodeRunDLL32W`): parses the filename and
//!   deletion flags without performing file-system operations.
//!
//! - `install`: INF path/section selection, RunSetupCommand/LaunchINFSection routing,
//!   ExecuteCab sequencing, CheckAdminRights, and adv_install stage order.
//! - `per_user`: SetPerUserSecValuesW write plan and UserInstStubWrapperW's decision.
//! - `files`: ExtractFiles selection/count check and argument checks, AdvInstallFile argument
//!   check, and DelNode dispatch plus recursive tree deletion over an abstract `DeleteTreeFs`.
//! - `translate`: `set_ldids` and `get_dest_dir` over an abstract `InfSource`, the argument
//!   checks of TranslateInfStringW/ExW, and the argument check of CloseINFEngine.
//! - `reg`: RegInstall `Strings` writes, RegisterOCX parsing, and OCX dispatch rules.
//!
//! Not ported (Wine FIXME stubs): NeedRebootInit/NeedReboot, RebootCheckOnInstall,
//! RegRestoreAll, RegSaveRestore(OnINF), FileSaveRestore(OnINF), UserUnInstStubWrapper.
//! Not ported (OS-bound): setupapi INF parsing/installation and the line lookup inside
//! TranslateInfString(ExW), registry access, cabinet decompression, process launch, actual
//! file deletion/copying, version resources, IsNTAdmin, OpenINFEngine, GetVersionFromFile,
//! DllInstall.
//! `AddDelBackupEntryW` with neither flag bit passes NULL to WritePrivateProfileStringW,
//! which deletes the key, so `backup_entry_operations` reports `Delete` for those flags.

mod files;
mod install;
mod per_user;
mod reg;
mod translate;

pub use files::{
    check_adv_install_file_args, check_extract_files_args, del_node_rundll32_with, del_node_with,
    delete_node_tree, select_cabinet_files, CabinetFile, DeleteTreeFs, NodeKind, ADN_DEL_IF_EMPTY,
};
pub use install::{
    check_admin_rights, execute_cab_with, plan_execute_cab, plan_inf_install,
    plan_launch_inf_section, plan_launch_inf_section_ex, plan_run_setup, run_advanced_install,
    AdvancedStage, CabExtraction, ExecuteCabPlan, InfInstallPlan, InstallEnvironment, InstallError,
    InstallStage, SetupPlan,
};
pub use per_user::{
    set_per_user_values, user_stub_command, PerUserSection, PerUserStore, PerUserWrite,
    RegistryValue, ACTIVE_SETUP_KEY,
};
pub use reg::{
    invoke_ocx_registration, parse_register_ocx, reg_install_strings, should_register_ocx,
};
pub use translate::{
    check_close_inf_engine, check_translate_inf_string, check_translate_inf_string_ex, set_ldids,
    DestinationError, DestinationFields, InfLine, InfSource, RegistryRoot,
};

/// Windows HRESULT, following the workspace convention of sibling crates.
pub type Hresult = i32;
pub const S_OK: Hresult = 0;
pub const E_FAIL: Hresult = 0x8000_4005u32 as i32;
pub const E_INVALIDARG: Hresult = 0x8007_0057u32 as i32;

/// Failure HRESULTs that Wine's advpack returns from the ported paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvpackError {
    /// `E_FAIL`.
    Failed,
    /// `E_INVALIDARG`.
    InvalidArgument,
}

impl AdvpackError {
    #[must_use]
    pub const fn hresult(self) -> Hresult {
        match self {
            Self::Failed => E_FAIL,
            Self::InvalidArgument => E_INVALIDARG,
        }
    }
}

/// A wide string up to its first NUL, like a C `LPCWSTR` read.
fn wide_prefix(units: &[u16]) -> &[u16] {
    let len = units.iter().take_while(|&&unit| unit != 0).count();
    &units[..len]
}

const QUOTE: u16 = b'\'' as u16;
const DOUBLE_QUOTE: u16 = b'"' as u16;
const COLON: u16 = b':' as u16;
const BACKSLASH: u16 = b'\\' as u16;

/// The operation Wine selects for one filename in `AddDelBackupEntryW`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupEntryOperation {
    /// Write the fixed backup metadata value.
    Add(&'static str),
    /// Remove the filename's backup entry (a NULL `WritePrivateProfileStringW` value).
    Delete,
}

/// Returns the INI operation Wine selects for each filename in a double-NUL-terminated list.
///
/// `None` represents a null file-list pointer. An empty slice represents an empty first filename;
/// either yields no operations, matching `AddDelBackupEntryW`'s early return. `files` contains
/// optional names to represent the NUL-terminated list; iteration ends at its first `None` or
/// empty name. Add-entry flag bit 0 selects `Add`; any other flags, including zero, leave
/// Wine's value pointer NULL, which `WritePrivateProfileStringW` treats as a deletion.
#[must_use]
pub fn backup_entry_operations<'a>(
    files: Option<&'a [Option<&'a str>]>,
    flags: u32,
) -> Option<Vec<(&'a str, BackupEntryOperation)>> {
    let Some(files) = files else {
        return Some(Vec::new());
    };
    if files
        .first()
        .is_none_or(|file| file.is_none_or(str::is_empty))
    {
        return Some(Vec::new());
    }

    let operation = if flags & 1 != 0 {
        BackupEntryOperation::Add("-1,0,0,0,0,0,-1")
    } else {
        BackupEntryOperation::Delete
    };

    Some(
        files
            .iter()
            .take_while(|file| file.is_some_and(|name| !name.is_empty()))
            .filter_map(|file| file.map(|name| (name, operation)))
            .collect(),
    )
}

/// Strips one pair of single quotes from a NUL-terminated token, as `strip_quotes` does.
///
/// `size` counts the terminating NUL, as the C callers pass it. `buffer` must hold at least
/// `max(*size, 1)` units.
pub fn strip_quotes(buffer: &mut [u16], size: &mut usize) {
    if buffer[0] == QUOTE && *size > 1 && buffer[*size - 2] == QUOTE {
        *size -= 2;
        buffer[*size] = 0;
        buffer.copy_within(1..=*size, 0);
    }
}

/// Returns the next parameter of the list at `params`, as `get_parameter` does.
///
/// `params` is the index of the next unread unit in `buf`, or `None` once the list is
/// exhausted. As in C, consumed quotes and separators are overwritten with NUL, so the
/// returned token is a sub-slice of `buf` up to its NUL. An empty parameter returns `None`.
/// `buf` must be NUL-terminated and `separator` must not be NUL.
pub fn get_parameter<'a>(
    buf: &'a mut [u16],
    params: &mut Option<usize>,
    separator: u16,
    quoted: bool,
) -> Option<&'a [u16]> {
    let start = (*params)?;
    let mut token = start;
    let mut next = start;
    if quoted && buf[start] == DOUBLE_QUOTE {
        if let Some(end) = find_unit(buf, start + 1, DOUBLE_QUOTE) {
            buf[end] = 0;
            token = start + 1;
            next = end + 1;
        }
    }
    *params = find_unit(buf, next, separator).map(|sep| {
        buf[sep] = 0;
        sep + 1
    });
    let len = buf[token..].iter().take_while(|&&unit| unit != 0).count();
    if len == 0 {
        None
    } else {
        Some(&buf[token..token + len])
    }
}

/// Arguments decoded from `LaunchINFSectionExW`'s comma-separated command line.
///
/// Empty parameters are represented as `None`, as returned by `get_parameter`. `flags` stays
/// `None` when the fourth parameter is absent; Wine only assigns the CAB flags in that case when
/// the parameter is present.
#[derive(Debug, PartialEq, Eq)]
pub struct LaunchInfSectionEx {
    pub inf: Option<Vec<u16>>,
    pub section: Option<Vec<u16>>,
    pub cab: Option<Vec<u16>>,
    pub flags: Option<u32>,
    /// Directory prefix ending in `\`, or `None` when the CAB parameter is empty.
    pub source_dir: Option<Vec<u16>>,
}

/// The command line had neither an absolute INF path nor an absolute CAB path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidLaunchInfSectionEx;

/// Parses the pure argument and path-selection logic in `LaunchINFSectionExW`.
///
/// Wine reads INF, section, CAB, and flags using `get_parameter(..., ',', TRUE)`. A command is
/// rejected only if both the CAB and INF are not full paths. When a CAB is present, its parent
/// directory is used if it is full; otherwise the INF's parent directory is used. This does not
/// perform cabinet extraction or INF installation.
pub fn parse_launch_inf_section_ex(
    command_line: &[u16],
) -> Result<LaunchInfSectionEx, InvalidLaunchInfSectionEx> {
    let mut buffer = command_line.to_vec();
    buffer.push(0);

    let mut params = Some(0);
    let inf =
        get_parameter(&mut buffer, &mut params, b',' as u16, true).map(|field| field.to_vec());
    let section =
        get_parameter(&mut buffer, &mut params, b',' as u16, true).map(|field| field.to_vec());
    let cab =
        get_parameter(&mut buffer, &mut params, b',' as u16, true).map(|field| field.to_vec());
    let flags =
        get_parameter(&mut buffer, &mut params, b',' as u16, true).map(parse_decimal_prefix);

    let full_inf = inf.as_deref().is_some_and(|path| is_full_path(Some(path)));
    let full_cab = cab.as_deref().is_some_and(|path| is_full_path(Some(path)));
    if !full_inf && !full_cab {
        return Err(InvalidLaunchInfSectionEx);
    }

    let source_dir = cab.as_deref().and_then(|cab| {
        let source = if full_cab {
            cab
        } else {
            inf.as_deref().unwrap_or_default()
        };
        source
            .iter()
            .rposition(|&unit| unit == BACKSLASH)
            .map(|separator| source[..=separator].to_vec())
    });

    Ok(LaunchInfSectionEx {
        inf,
        section,
        cab,
        flags,
        source_dir,
    })
}

/// Models `wcstol(text, NULL, 10)` for the decimal prefix and Wine's DWORD assignment.
fn parse_decimal_prefix(text: &[u16]) -> u32 {
    let mut index = 0;
    while text
        .get(index)
        .and_then(|&unit| char::from_u32(u32::from(unit)))
        .is_some_and(char::is_whitespace)
    {
        index += 1;
    }

    let negative = match text.get(index) {
        Some(&unit) if unit == b'+' as u16 => {
            index += 1;
            false
        }
        Some(&unit) if unit == b'-' as u16 => {
            index += 1;
            true
        }
        _ => false,
    };

    let limit = if negative {
        i32::MAX as u64 + 1
    } else {
        i32::MAX as u64
    };
    let mut value = 0u64;
    let mut found_digit = false;
    while let Some(&unit) = text.get(index) {
        if !(b'0' as u16..=b'9' as u16).contains(&unit) {
            break;
        }
        found_digit = true;
        value = value
            .saturating_mul(10)
            .saturating_add(u64::from(unit - b'0' as u16))
            .min(limit);
        index += 1;
    }

    if !found_digit {
        return 0;
    }
    if negative {
        (-(value as i64)) as i32 as u32
    } else {
        value as u32
    }
}

/// Parsed parameters for `DelNodeRunDLL32W`'s `filename,flags` command line.
#[derive(Debug, PartialEq, Eq)]
pub struct DelNodeRunDll32 {
    /// `None` for a missing or empty filename, as returned by `get_parameter`.
    pub filename: Option<Vec<u16>>,
    /// Decimal-prefix conversion of the second field; absent or malformed flags are zero.
    pub flags: u32,
}

/// Parses `DelNodeRunDLL32W`'s `filename,flags` command line without deleting files.
///
/// Quoted filenames are unwrapped by Wine's shared parameter parser. The second parameter uses
/// `wcstol(..., 10)` semantics and is assigned to a DWORD.
pub fn parse_del_node_rundll32(command_line: &[u16]) -> DelNodeRunDll32 {
    let mut buffer = command_line.to_vec();
    buffer.push(0);

    let mut params = Some(0);
    let filename = get_parameter(&mut buffer, &mut params, b',' as u16, true).map(<[u16]>::to_vec);
    let flags =
        get_parameter(&mut buffer, &mut params, b',' as u16, true).map_or(0, parse_decimal_prefix);

    DelNodeRunDll32 { filename, flags }
}

/// Reports whether `path` is a drive-letter (`X:\\\\...`) or UNC (`\\\\...`) path, as `is_full_path`
/// does.
///
/// `path` is a wide string up to its NUL, or `None` for a NULL pointer. Strings shorter than
/// three units are never full paths.
pub fn is_full_path(path: Option<&[u16]>) -> bool {
    let Some(path) = path else {
        return false;
    };
    let len = path.iter().take_while(|&&unit| unit != 0).count();
    if len < 3 {
        return false;
    }
    (path[1] == COLON && path[2] == BACKSLASH) || (path[0] == BACKSLASH && path[1] == BACKSLASH)
}

/// Converts a colon-separated file list, as `convert_file_list` does.
///
/// `file_list` is the C string without its NUL. Leading and trailing spaces, tabs and colons
/// are trimmed. The result has each remaining colon replaced by NUL, the file count (one more
/// than the number of colons), and two trailing NULs. Returns `None` for an empty list, and
/// also when the trimmed list is a single unit: Wine's `first == last` check rejects it.
pub fn convert_file_list(file_list: &[u8]) -> Option<(Vec<u8>, u32)> {
    if file_list.is_empty() {
        return None;
    }
    let mut first = 0;
    let mut last = file_list.len() - 1;
    while first < last && is_list_trim(file_list[first]) {
        first += 1;
    }
    while last > first && is_list_trim(file_list[last]) {
        last -= 1;
    }
    if first == last {
        return None;
    }
    let mut list = file_list[first..=last].to_vec();
    let mut files = 1;
    for byte in &mut list {
        if *byte == b':' {
            *byte = 0;
            files += 1;
        }
    }
    list.extend_from_slice(&[0, 0]);
    Some((list, files))
}

/// Reports whether `file` is one of the names in `file_list`, as `file_in_list` does.
///
/// `file_list` holds NUL-terminated names and ends at the first empty name. Names match when
/// they are equal ignoring ASCII case. Wine's `lstrcmpiA` also folds non-ASCII bytes per
/// locale, which this port does not reproduce.
pub fn file_in_list(file: &[u8], file_list: &[u8]) -> bool {
    file_list
        .split(|&byte| byte == 0)
        .take_while(|name| !name.is_empty())
        .any(|name| name.eq_ignore_ascii_case(file))
}

fn is_list_trim(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b':')
}

/// Index of the first `wanted` unit in `buf[from..]` before its NUL, like `wcschr`.
fn find_unit(buf: &[u16], from: usize, wanted: u16) -> Option<usize> {
    buf[from..]
        .iter()
        .take_while(|&&unit| unit != 0)
        .position(|&unit| unit == wanted)
        .map(|index| from + index)
}

#[cfg(test)]
pub mod edge_checks;
#[cfg(test)]
pub mod oracle_checks;
