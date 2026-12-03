//! Device discovery and description wrappers from v4l.c and avicap32_main.c.

use crate::{
    convert_device_description, copy_wide_c_string, device_node_path, format_driver_version,
    is_capture_device, CAP_DESC_MAX,
};

/// A Unix file descriptor returned by `open`.
pub type Fd = i32;

/// A POSIX errno value reported by a failed backend call.
pub type Errno = i32;

/// Linux `EINTR`. `xioctl` in v4l.c retries VIDIOC_QUERYCAP only for this errno.
pub const EINTR: Errno = 4;

/// Result of the `stat` and `S_ISCHR` checks in `get_device_desc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// Any stat failure, not just ENOENT, maps to this case in Wine.
    Missing,
    CharacterDevice,
    Other,
}

/// Fields of Linux's `v4l2_capability` consumed by avicap32 (not an ABI struct).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct V4l2Capability {
    pub driver: [u8; 16],
    pub card: [u8; 32],
    pub version: u32,
    pub capabilities: u32,
    pub device_caps: u32,
}

/// Host boundary for the Unix-side device operations; no native backend is bundled.
///
/// The crate drives the sequence of `get_device_desc`: `node_kind` (stat), then `open`
/// with `O_RDWR | O_NONBLOCK`, then `query_capabilities` (one `VIDIOC_QUERYCAP` ioctl),
/// then `close`. `query_capabilities` reports a failed ioctl as its errno; the crate retries
/// it only on `EINTR` and closes the descriptor on every path after a successful open.
/// Only a zero ioctl return is success in Wine.
pub trait V4l2Backend {
    fn node_kind(&self, path: &str) -> NodeKind;
    fn open(&self, path: &str) -> Result<Fd, Errno>;
    fn query_capabilities(&self, fd: Fd) -> Result<V4l2Capability, Errno>;
    fn close(&self, fd: Fd);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceDescription {
    pub name: [u16; CAP_DESC_MAX],
    pub version: [u16; CAP_DESC_MAX],
}

/// Typed failures instead of Wine's NTSTATUS / BOOL result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceError {
    /// Wine returns STATUS_OBJECT_NAME_NOT_FOUND (0xc0000034).
    NotFound,
    /// Wine returns STATUS_OBJECT_TYPE_MISMATCH (0xc0000024).
    NotCharacterDevice,
    /// Wine returns STATUS_UNSUCCESSFUL (0xc0000001).
    OpenFailed,
    /// Wine returns STATUS_UNSUCCESSFUL (0xc0000001).
    QueryFailed,
    /// Wine returns STATUS_UNSUCCESSFUL (0xc0000001).
    NotCaptureDevice,
    /// Wine's build without linux/videodev2.h returns STATUS_NOT_IMPLEMENTED (0xc0000002).
    NotImplemented,
    /// Model limitation, not a Wine status: Unix-locale conversion is unsupported.
    NonAsciiText,
}

fn ascii_units(source: &[u8]) -> Result<[u16; CAP_DESC_MAX], DeviceError> {
    let converted = convert_device_description(source, CAP_DESC_MAX);
    if converted.iter().any(|&unit| unit > 0x7f) {
        return Err(DeviceError::NonAsciiText);
    }
    let mut result = [0; CAP_DESC_MAX];
    result[..converted.len()].copy_from_slice(&converted);
    Ok(result)
}

fn query_capabilities_retrying(
    backend: &impl V4l2Backend,
    fd: Fd,
) -> Result<V4l2Capability, Errno> {
    loop {
        match backend.query_capabilities(fd) {
            Err(EINTR) => {}
            result => return result,
        }
    }
}

/// The V4L2-enabled `get_device_desc` path, restricted to ASCII descriptions.
///
/// Malformed unterminated kernel strings are bounded to their arrays rather than
/// reproducing C out-of-bounds reads. Only the converted prefix is inspected.
pub fn get_device_desc(
    backend: &impl V4l2Backend,
    index: u16,
) -> Result<DeviceDescription, DeviceError> {
    let path = device_node_path(index);
    match backend.node_kind(&path) {
        NodeKind::Missing => return Err(DeviceError::NotFound),
        NodeKind::Other => return Err(DeviceError::NotCharacterDevice),
        NodeKind::CharacterDevice => {}
    }
    let fd = backend.open(&path).map_err(|_| DeviceError::OpenFailed)?;
    let caps = query_capabilities_retrying(backend, fd);
    backend.close(fd);
    let caps = caps.map_err(|_| DeviceError::QueryFailed)?;
    if !is_capture_device(caps.capabilities, caps.device_caps) {
        return Err(DeviceError::NotCaptureDevice);
    }
    Ok(DeviceDescription {
        name: ascii_units(&caps.card)?,
        version: ascii_units(&format_driver_version(&caps.driver, caps.version))?,
    })
}

/// The `get_device_desc` of a build without `linux/videodev2.h`: it does no device access.
pub fn get_device_desc_without_v4l2() -> Result<DeviceDescription, DeviceError> {
    Err(DeviceError::NotImplemented)
}

/// `capGetDriverDescriptionW`: query first, then independently copy both outputs.
/// Errors leave both caller buffers untouched. Counts have `lstrcpynW` semantics,
/// with additional slice bounds for memory safety.
pub fn cap_get_driver_description_w(
    backend: &impl V4l2Backend,
    index: u16,
    name: &mut [u16],
    name_len: i32,
    version: &mut [u16],
    version_len: i32,
) -> Result<(), DeviceError> {
    let description = get_device_desc(backend, index)?;
    copy_wide_c_string(&description.name, name, name_len);
    copy_wide_c_string(&description.version, version, version_len);
    Ok(())
}

/// `capGetDriverDescriptionA` for an ASCII-compatible single-byte ACP.
/// As in Wine, conversion errors (including short buffers) do not change success.
pub fn cap_get_driver_description_a(
    backend: &impl V4l2Backend,
    index: u16,
    name: &mut [u8],
    name_len: i32,
    version: &mut [u8],
    version_len: i32,
) -> Result<(), DeviceError> {
    let mut wide_name = [0; CAP_DESC_MAX];
    let mut wide_version = [0; CAP_DESC_MAX];
    cap_get_driver_description_w(
        backend,
        index,
        &mut wide_name,
        CAP_DESC_MAX as i32,
        &mut wide_version,
        CAP_DESC_MAX as i32,
    )?;
    // Input is ASCII by construction; Wine ignores both conversion return values.
    let _ = wide_to_ansi(&wide_name, name, name_len);
    let _ = wide_to_ansi(&wide_version, version, version_len);
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WideToAnsiError {
    InvalidParameter,
    InsufficientBuffer,
    /// Model limitation, not a Windows conversion failure.
    NonAscii,
}

/// ASCII subset of `WideCharToMultiByte(CP_ACP, 0, source, -1, ...)` on the
/// single-byte fast path used by Wine. A zero count queries size without writing;
/// short buffers receive a prefix, possibly without NUL, then report failure.
///
/// Slices bound reads/writes even for unterminated input or oversized counts.
/// Size queries assume ASCII; non-ASCII units in a copied prefix are rejected
/// before writing, since locale-dependent conversion is not modeled.
pub fn wide_to_ansi(
    source: &[u16],
    destination: &mut [u8],
    destination_len: i32,
) -> Result<usize, WideToAnsiError> {
    if source.is_empty() || destination_len < 0 {
        return Err(WideToAnsiError::InvalidParameter);
    }
    let source_len = source
        .iter()
        .position(|&unit| unit == 0)
        .map_or(source.len(), |index| index + 1);
    if destination_len == 0 {
        return Ok(source_len);
    }
    let copied = source_len
        .min(destination_len as usize)
        .min(destination.len());
    if source[..copied].iter().any(|&unit| unit > 0x7f) {
        return Err(WideToAnsiError::NonAscii);
    }
    for (dst, &src) in destination[..copied].iter_mut().zip(&source[..copied]) {
        *dst = src as u8;
    }
    if copied < source_len {
        Err(WideToAnsiError::InsufficientBuffer)
    } else {
        Ok(source_len)
    }
}
