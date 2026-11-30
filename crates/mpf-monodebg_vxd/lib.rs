//! Bounded port of the deterministic control-code behavior in Wine's
//! `dlls/monodebg.vxd/monodebg.c` and its `monodebg.vxd.spec` export.
//!
//! Wine writes the `WC SecretOps` version (`0x20004`) for control code 1.
//! Every control code, including debug output code 9 and unhandled codes,
//! returns `TRUE`. [`dispatch`] models that return value and, for code 1,
//! provides the version value that Wine writes.
//!
//! The native pointer write and its buffer validity requirements, code 9's
//! `ERR` logging / `debugstr_a` interpretation, the default `FIXME` log,
//! Win32 calling convention, and overlapped-I/O behavior are not modeled.

/// The named export in `monodebg.vxd.spec`.
pub const EXPORTS: [&str; 1] = ["DeviceIoControl"];

/// Control code 1 returns the WC SecretOps version from Wine's source.
pub const IOCTL_VERSION: u32 = 1;
/// Control code 9 emits a debug string in Wine.
pub const IOCTL_DEBUG_OUTPUT: u32 = 9;
/// Version value written to the output DWORD for [`IOCTL_VERSION`].
pub const WC_SECRETOPS_VERSION: u32 = 0x0002_0004;

/// Deterministic outcome for one MONODEBG `DeviceIoControl` call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlResult {
    /// Wine's implementation returns `TRUE` for every control code.
    pub success: bool,
    /// Control-code path reached in Wine's switch.
    pub path: ControlPath,
    /// Value written to the output buffer by control code 1; absent otherwise.
    pub version: Option<u32>,
}

/// The three source-level `switch` branches in `MONODEBG_DeviceIoControl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlPath {
    Version,
    DebugOutput,
    Unhandled,
}

/// Models the return and version metadata of `MONODEBG_DeviceIoControl`.
///
/// The `input` and `output` buffer lengths and pointers are deliberately absent:
/// the C source ignores all such parameters except its unchecked version write.
#[must_use]
pub const fn dispatch(control_code: u32) -> ControlResult {
    let (path, version) = match control_code {
        IOCTL_VERSION => (ControlPath::Version, Some(WC_SECRETOPS_VERSION)),
        IOCTL_DEBUG_OUTPUT => (ControlPath::DebugOutput, None),
        _ => (ControlPath::Unhandled, None),
    };
    ControlResult {
        success: true,
        path,
        version,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_export_is_device_io_control() {
        assert_eq!(EXPORTS, ["DeviceIoControl"]);
    }

    #[test]
    fn version_control_returns_source_version_and_success() {
        assert_eq!(
            dispatch(IOCTL_VERSION),
            ControlResult {
                success: true,
                path: ControlPath::Version,
                version: Some(0x0002_0004),
            }
        );
        assert_eq!(WC_SECRETOPS_VERSION, 0x0002_0004);
    }

    #[test]
    fn debug_output_control_succeeds_without_version_write() {
        assert_eq!(
            dispatch(IOCTL_DEBUG_OUTPUT),
            ControlResult {
                success: true,
                path: ControlPath::DebugOutput,
                version: None,
            }
        );
    }

    #[test]
    fn unhandled_control_succeeds_without_version_write() {
        for code in [0, 2, 8, 10, u32::MAX] {
            assert_eq!(
                dispatch(code),
                ControlResult {
                    success: true,
                    path: ControlPath::Unhandled,
                    version: None,
                },
                "control code {code}"
            );
        }
    }
}
