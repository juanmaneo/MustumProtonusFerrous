//! Safe, host-driven subset of Wine 11.22's `dlls/avicap32`.
//!
//! Ported from `v4l.c`, `avicap32_main.c`, `unixlib.h`, and `avicap32.spec`:
//! - `get_device_desc`: device-node selection, the stat / open / VIDIOC_QUERYCAP / close
//!   sequence driven through [`V4l2Backend`] (EINTR-only retry, close after every
//!   successful open), capture-capability selection, and bounded ASCII descriptions.
//! - A/W description wrappers: independent buffer counts, UTF-16 termination, and
//!   the ANSI wrapper's ignored conversion failures (ASCII-compatible single-byte ACP).
//! - A/W window creation requests through [`WindowHost`], including NULL names,
//!   UTF-16 preservation, ASCII widening, instance/geometry forwarding, and ignored IDs.
//! - `avicap_wndproc` forwarding every message to `DefWindowProcW`, with the
//!   capture-range FIXME reported as a flag.
//! - Class settings, tolerated registration errors, DllMain attach/detach ordering
//!   through [`ModuleHost`], and export declaration metadata.
//!
//! Remaining host responsibilities / limitations (this is not a complete DLL):
//! - The host supplies the native operations behind [`V4l2Backend`]: stat, open with
//!   `O_RDWR | O_NONBLOCK`, the VIDIOC_QUERYCAP ioctl, and close.
//! - The host supplies the Win32 operations behind [`WindowHost`] and [`ModuleHost`]:
//!   CreateWindowW, RegisterClassExW, LoadCursorW, UnregisterClassW, DefWindowProcW,
//!   DisableThreadLibraryCalls, and the __wine_init_unix_call execution.
//! - Non-ASCII ntdll_umbstowcs, RtlCreateUnicodeStringFromAsciiz and CP_ACP behavior
//!   are not modeled; the new wrappers return explicit unsupported-text errors.
//! - C strings and output counts are additionally slice-bounded. Malformed input
//!   never reproduces C out-of-bounds reads, including snprintf's untruncated length.
//! - The non-V4L2 build's STATUS_NOT_IMPLEMENTED stub is modeled only as
//!   [`get_device_desc_without_v4l2`]. The legacy-header branch without
//!   V4L2_CAP_DEVICE_CAPS, native/WOW64 Unix dispatch tables, and tracing are not
//!   implemented. Dispatch has just one entry: get_device_desc.
//! - Initial class registration receives instance zero, as in Wine. The host must
//!   handle user32's substitution of the main executable instance for zero; this
//!   crate deliberately does not substitute the later DLL instance.
//!
//! Wine 11.22's avicap32 directory contains no `tests/` directory. Separate Rust
//! check modules exercise public APIs with source-derived cases and fake hosts.

#![forbid(unsafe_code)]

/// `V4L2_CAP_VIDEO_CAPTURE` from `linux/videodev2.h`.
pub const V4L2_CAP_VIDEO_CAPTURE: u32 = 0x0000_0001;
/// `V4L2_CAP_DEVICE_CAPS` from `linux/videodev2.h`.
pub const V4L2_CAP_DEVICE_CAPS: u32 = 0x8000_0000;

/// `CAP_DESC_MAX` from `dlls/avicap32/unixlib.h`.
pub const CAP_DESC_MAX: usize = 32;

/// `get_device_desc`'s device name, `snprintf(device, 16, "/dev/video%u", index)`.
/// The longest result, `/dev/video65535`, is 15 bytes plus NUL, so the 16-byte buffer never truncates.
pub fn device_node_path(index: u16) -> String {
    format!("/dev/video{index}")
}

/// The capture test in `get_device_desc`. When `V4L2_CAP_DEVICE_CAPS` is set in
/// `capabilities`, `device_caps` decides; otherwise `capabilities` does.
pub fn is_capture_device(capabilities: u32, device_caps: u32) -> bool {
    let caps = if capabilities & V4L2_CAP_DEVICE_CAPS != 0 {
        device_caps
    } else {
        capabilities
    };
    caps & V4L2_CAP_VIDEO_CAPTURE != 0
}

/// The ASCII subset of `v4l_umbstowcs` used to fill fixed-size description buffers.
///
/// ASCII bytes convert identically to UTF-16 code units. The output is bounded to
/// `destination_len - 1` units and NUL-terminated, matching Wine's explicit terminator after
/// `ntdll_umbstowcs`. Non-ASCII locale conversion is not modeled. A zero destination length
/// produces an empty buffer.
pub fn convert_device_description(source: &[u8], destination_len: usize) -> Vec<u16> {
    let source_len = source
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(source.len());
    let capacity = destination_len.min(source_len.saturating_add(1));
    let copied = capacity.saturating_sub(1);
    let mut output: Vec<u16> = source[..copied]
        .iter()
        .map(|&byte| u16::from(byte))
        .collect();
    if capacity > 0 {
        output.push(0);
    }
    output
}

/// The `lstrcpynW` copy used by `capGetDriverDescriptionW` for its name and version outputs.
///
/// `source` is treated as a NUL-terminated UTF-16 string (or the entire slice if it has no NUL).
/// Wine interprets the signed `INT` count as an unsigned value. The copy is additionally bounded
/// by `destination.len()` to keep this slice-based model memory-safe. A nonzero effective count
/// always leaves a terminating NUL; a zero count leaves the destination unchanged.
pub fn copy_wide_c_string(source: &[u16], destination: &mut [u16], count: i32) {
    let count = (count as u32) as usize;
    let capacity = count.min(destination.len());
    if capacity == 0 {
        return;
    }

    let source_len = source
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(source.len());
    let copied = source_len.min(capacity - 1);
    destination[..copied].copy_from_slice(&source[..copied]);
    destination[copied] = 0;
}

/// The `version` buffer that `get_device_desc` builds with
/// `snprintf(version, 32, "%s v%u.%u.%u", driver, ...)`.
///
/// `driver` is the C string: its bytes up to the first NUL, or all of `driver` if there is no NUL.
/// snprintf stores at most 31 bytes, so the result is cut to 31 bytes.
pub fn format_driver_version(driver: &[u8], version: u32) -> Vec<u8> {
    let driver = &driver[..driver.iter().position(|&b| b == 0).unwrap_or(driver.len())];
    let mut out = driver.to_vec();
    let suffix = format!(
        " v{}.{}.{}",
        (version >> 16) & 0xff,
        (version >> 8) & 0xff,
        version & 0xff
    );
    out.extend_from_slice(suffix.as_bytes());
    out.truncate(CAP_DESC_MAX - 1);
    out
}

mod device;
mod dllmain;
mod window;

pub use device::*;
pub use dllmain::*;
pub use window::*;

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod device_checks;

#[cfg(test)]
mod window_checks;

#[cfg(test)]
mod dllmain_checks;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod test_host;
