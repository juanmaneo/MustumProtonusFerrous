//! Decisions and string handling from the addon download callbacks.

use crate::c_str;

pub const E_ABORT: i32 = 0x8000_4004_u32 as i32;
pub const E_FAIL: i32 = 0x8000_4005_u32 as i32;

/// Branch selected by `InstallCallback_OnStopBinding`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopOutcome {
    Aborted,
    DownloadFailed,
    MissingFile,
    InvalidChecksum,
    Install,
}

impl StopOutcome {
    /// Callback result, not the download's or MSI installer's result.
    pub fn hresult(self) -> i32 {
        match self {
            Self::MissingFile => E_FAIL,
            _ => 0,
        }
    }

    /// Error message displayed by the callback, if any.
    pub fn message(self) -> Option<AddonMessage> {
        match self {
            Self::DownloadFailed | Self::MissingFile => Some(AddonMessage::DownloadFailed),
            Self::InvalidChecksum => Some(AddonMessage::InvalidChecksum),
            Self::Aborted | Self::Install => None,
        }
    }
}

/// Classifies the binding result before checking the downloaded file.
/// `Install` asks the host to install and then cache the file, even if MSI fails.
/// This helper does not perform those operations or update the dialog.
pub fn stop_outcome(
    hresult: i32,
    msi_file: Option<&[u16]>,
    sha_check: impl FnOnce(&[u16]) -> bool,
) -> StopOutcome {
    if hresult < 0 {
        return if hresult == E_ABORT {
            StopOutcome::Aborted
        } else {
            StopOutcome::DownloadFailed
        };
    }
    let Some(file) = msi_file else {
        return StopOutcome::MissingFile;
    };
    if sha_check(c_str(file)) {
        StopOutcome::Install
    } else {
        StopOutcome::InvalidChecksum
    }
}

/// Installation and caching portion of `OnStopBinding`, using host operations.
/// `cache_file` obtains the ensured cache path; `copy` must allow overwriting it.
/// Wine ignores both MSI and copy errors here. UI updates and binding release
/// are deliberately separate from this helper.
pub fn complete_download(
    hresult: i32,
    msi_file: Option<&[u16]>,
    sha_check: impl FnOnce(&[u16]) -> bool,
    msi: impl FnMut(&[u16], Option<&str>) -> u32,
    cache_file: impl FnOnce() -> Option<Vec<u16>>,
    copy: impl FnOnce(&[u16], &[u16]),
) -> StopOutcome {
    let outcome = stop_outcome(hresult, msi_file, sha_check);
    if outcome == StopOutcome::Install {
        if let Some(file) = msi_file.map(c_str) {
            crate::install_file(file, msi);
            if let Some(cache) = cache_file() {
                copy(file, c_str(&cache));
            }
        }
    }
    outcome
}

/// Nonzero range/position updates requested by `OnProgress`.
/// These are the values sent to the control, not its clamped display position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DownloadProgress {
    pub position: u32,
    pub maximum: u32,
}

impl DownloadProgress {
    pub fn update(&mut self, progress: u32, maximum: u32) {
        if maximum != 0 {
            self.maximum = maximum;
        }
        if progress != 0 {
            self.position = progress;
        }
    }
}

/// English resources used by addon download status and error reporting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddonMessage {
    Downloading,
    Installing,
    InvalidChecksum,
    DownloadFailed,
}

impl AddonMessage {
    pub fn resource_id(self) -> u32 {
        match self {
            Self::Downloading => 14,
            Self::Installing => 15,
            Self::InvalidChecksum => 16,
            Self::DownloadFailed => 18,
        }
    }

    /// Default English text; localized resource loading remains a host operation.
    pub fn text(self) -> &'static str {
        match self {
            Self::Downloading => "Downloading...",
            Self::Installing => "Installing...",
            Self::InvalidChecksum => {
                "Unexpected checksum of downloaded file. Aborting installation of corrupted file."
            }
            Self::DownloadFailed => "Download failed.",
        }
    }
}

/// `OnDataAvailable` keeps only the first filename, even when it is empty.
pub fn keep_first_file_name(msi_file: &mut Option<Vec<u16>>, file_name: &[u16]) {
    if msi_file.is_none() {
        *msi_file = Some(c_str(file_name).to_vec());
    }
}

/// Command-line composition in `run_winebrowser`, with no quoting or escaping.
/// The system-directory lookup, its fixed buffer, and process creation are host operations.
pub fn winebrowser_command_line(system_dir: &[u16], url: &[u16]) -> Vec<u16> {
    let mut args = c_str(system_dir).to_vec();
    args.extend("\\winebrowser.exe ".encode_utf16());
    args.extend_from_slice(c_str(url));
    args
}
