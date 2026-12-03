//! Deterministic part of Wine's `dlls/appwiz.cpl`: the `CPL_STARTWPARMSW` parameter check in
//! `appwiz.c`, and the addon installer helpers in `addons.c`.
//!
//! Ported:
//! - `start_params`: maps `install_gecko` and `install_mono` to an addon. A NULL or unknown
//!   parameter installs nothing.
//! - `append_url_params`, `get_url`: the `?arch=&v=&winev=` query and the registry or default URL.
//! - `digest_matches`: the lowercase hex comparison in `sha_check`.
//! - `build_install_path`, `install_target`: path composition and the `\\?\` strip of
//!   `install_from_file`.
//! - `install_file_result`, `install_file`, `install_from_file`: MSI retry properties and the
//!   canonicalize/open/final-path/install sequence through host callbacks.
//! - `registered_dir_result`: missing, invalid, and valid registry results of
//!   `install_from_registered_dir`.
//! - `default_dir_candidates`, `search_dirs`, `first_settled`: the directory order of
//!   `install_from_default_dir` and the source order of `install_addon`.
//! - `cache_file_path`, `cache_file_path_ensured`: cache location and directory creation order.
//! - `install_from_cache`: checksum gating, invalid-copy deletion, and MSI installation.
//! - `registered_package_dir`: Wine's prefix buffer, including its embedded NUL.
//! - `Addon`: addon metadata, registry value names, and dialog resource IDs.
//! - `stop_outcome`, `complete_download`, `keep_first_file_name`: completion decisions,
//!   install-then-cache ordering (even on MSI failure), and first-filename retention.
//! - `DownloadProgress`: nonzero-only range and position updates.
//! - `AddonMessage`, `winebrowser_command_line`: English resources and browser arguments.
//! - `cpl_getcount`, `cpl_inquire`: applet count and resource replies.
//! - `uninstall_roots`, `RegKey`, `RegValue`: the registry roots and value model that
//!   `ReadApplicationsFromRegistry` reads.
//! - `AppList`, `AppInfo`: `ResetApplicationList` and `ReadApplicationsFromRegistry`, including
//!   id assignment, skipped entries, `NoModify` and `DisplayIcon` parsing, and MSI commands.
//! - `button_state`: the Add/Remove, Support, and Modify states of `UpdateButtons`.
//! - `run_uninstaller`, `format_first_string`: uninstall dispatch and the failure prompt.
//! - `support_info`, `info_field_text`: the support dialog text of `SetInfoDialogText`.
//! - `install_program_filter`, `AppWizMessage`: the file-dialog filter and the English strings.
//!
//! Not a complete DLL port: no Win32 ABI entry point, applet initialization or double-click
//! handling, property sheets, list view columns and image lists, message boxes and dialog
//! windows, or window messages. Registry enumeration, key deletion, process creation, file
//! dialogs, and shell execution remain host work. Browser system-directory buffer limits and
//! native allocation-failure paths are not modeled. There is no `install_addon` driver: hosts
//! compose source callbacks with `first_settled` in Wine's order. Its empty-architecture branch is
//! unreachable for the x86_64 metadata used here.
//!
//! Targets the x86_64 host, as the `__x86_64__` branches of `addons.c`.

mod addon;
mod applet;
mod apps;
mod dialogs;
mod digest;
mod download;
mod install;
mod paths;
mod registry;
mod url;

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;

pub use addon::Addon;
pub use applet::{cpl_getcount, cpl_inquire, CplInfo};
pub use apps::{AppInfo, AppList};
pub use dialogs::{
    button_state, format_first_string, info_field_text, install_program_filter, run_uninstaller,
    support_info, AppWizMessage, ButtonState, SupportInfo, UninstallButton, UninstallOutcome,
};
pub use digest::digest_matches;
pub use download::{
    complete_download, keep_first_file_name, stop_outcome, winebrowser_command_line, AddonMessage,
    DownloadProgress, StopOutcome, E_ABORT, E_FAIL,
};
pub use install::{
    first_settled, install_file, install_file_result, install_from_cache, install_from_file,
    install_target, registered_dir_result, search_dirs, InstallRes, ERROR_FILE_NOT_FOUND,
    REG_EXPAND_SZ, REINSTALL_PROPERTIES,
};
pub use paths::{
    build_install_path, cache_file_path, cache_file_path_ensured, default_dir_candidates,
    registered_package_dir, CacheError,
};
pub use registry::{uninstall_roots, RegKey, RegRoot, RegValue, REG_DWORD};
pub use url::{append_url_params, get_url, INTERNET_MAX_URL_LENGTH, REG_SZ};

/// `start_params`. `Some(addon)` means the call returns TRUE and installs `addon`. `None` means
/// FALSE, for a NULL parameter or an unknown one. Text after a NUL is ignored, as `wcscmp` does.
pub fn start_params(params: Option<&[u16]>) -> Option<Addon> {
    let params = c_str(params?);
    if eq_str(params, "install_gecko") {
        Some(Addon::Gecko)
    } else if eq_str(params, "install_mono") {
        Some(Addon::Mono)
    } else {
        None
    }
}

fn eq_str(units: &[u16], text: &str) -> bool {
    units.iter().copied().eq(text.encode_utf16())
}

/// The units of a NUL-terminated string: up to the first NUL, or the whole slice without one.
pub(crate) fn c_str(units: &[u16]) -> &[u16] {
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    &units[..end]
}
