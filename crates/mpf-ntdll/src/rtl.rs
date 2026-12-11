//! Safe model of the pure-logic parts of `dlls/ntdll/rtl.c`: CRC-32, byte
//! swapping, the linear congruential generators `RtlUniform` and `RtlRandom`,
//! pointer encoding, the LZNT1 codec, the device family helpers, and a generic
//! splay-tree table. The caller-positioned splay and red-black operations live
//! in [`crate::splay`] and [`crate::rbtree`], respectively.
//!
//! Port notes:
//! - `RtlRandom` keeps its 128-entry history table in a static. The port moves
//!   that table into a caller-owned [`RandomState`] that starts with Wine's
//!   initial contents.
//! - `RtlGenericTable` is an intrusive splay tree in Wine, where the caller
//!   owns the element memory. The port stores the elements in an arena owned by
//!   [`GenericTable`]. The splay steps follow the C code. An [`ElementId`]
//!   names an element and is rejected once that element is deleted.
//! - `RtlSubtreePredecessor`, `RtlSubtreeSuccessor`, `RtlRealPredecessor`,
//!   `RtlRealSuccessor`, `RtlSplay`, `RtlDeleteNoSplay`, and `RtlDelete` have
//!   safe arena-backed equivalents in [`crate::splay::SplayTree`]. The root is
//!   represented with a missing parent link rather than Wine's self-parent
//!   pointer.
//! - `RtlRbInsertNodeEx` and `RtlRbRemoveNode` are implemented by the safe,
//!   arena-backed [`crate::rbtree::RbTree`] API, which replaces embedded raw
//!   pointer links with tree-bound handles.
//! - NTSTATUS results use [`crate::ntstatus::NtStatus`].
//! - `ULONG_PTR` is modelled as `u64`. The pointer encoding functions take the
//!   pointer value and the process cookie as explicit parameters.
//! - Wine's `RtlGetCurrentTransaction` stub returns NULL and
//!   `RtlSetCurrentTransaction` returns FALSE; the safe models preserve both.
//!
//! # Deviations
//! - `RtlCompressBuffer` ignores its `chunk_size` and `workspace` arguments.
//!   The LZNT1 compressor in this port stores chunks uncompressed and needs
//!   neither.
//! - `RtlDecompressFragment` checks the workspace size only when a compressed
//!   chunk needs it. Wine assumes a 4 KiB workspace without checking it.
//! - `RtlConvertDeviceFamilyInfoToString` takes slice lengths in UTF-16 units
//!   where C takes byte sizes. The error reports the byte sizes Wine returns.
//! - The generic table's `enumerate` and `lookup` return an [`ElementId`]
//!   instead of a raw pointer.
//!
//! # Out of scope
//! - `DbgPrint`, `vDbgPrintEx`, `RtlAssert`: printf-style formatting and the
//!   debugger channel.
//! - `RtlInitializeNtUserPfn`, `RtlRetrieveNtUserPfn`, `RtlResetNtUserPfn`:
//!   they manage a process-global win32k function table.
//! - `RtlGetCurrentProcessorNumberEx`: reads the OS processor number.
//! - `RtlQueryPackageIdentity`: needs the caller's security token and package
//!   state.
//! - `get_process_cookie` and the `RtlEncodePointer` / `RtlDecodePointer`
//!   wrappers: they fetch the cookie from the OS. The cookie is a parameter
//!   here.

//! - `RtlInsertAs*`: raw-pointer insertion helpers. [`crate::splay::SplayTree`]
//!   provides equivalent caller-positioned insertion through node handles.
//! - AVL routines: Wine stubs them out with FIXMEs.
//! - The 32-bit `ULONG_PTR` model: the port uses `u64` only.
//! - `RtlCompareMemory*`, `RtlFillMemory*`, `RtlMoveMemory`, `RtlZeroMemory`:
//!   these live in other Wine source files.

use std::cmp::Ordering;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

use crate::ntstatus::{
    NtStatus, STATUS_ACCESS_VIOLATION, STATUS_BAD_COMPRESSION_BUFFER, STATUS_BUFFER_TOO_SMALL,
    STATUS_INTEGER_OVERFLOW, STATUS_INVALID_PARAMETER, STATUS_SUCCESS,
    STATUS_UNSUPPORTED_COMPRESSION,
};

const COMPRESSION_FORMAT_MASK: u16 = 0x00ff;
const COMPRESSION_FORMAT_NONE: u16 = 0;
const COMPRESSION_FORMAT_DEFAULT: u16 = 1;
const COMPRESSION_FORMAT_LZNT1: u16 = 2;

const LZNT1_CHUNK_SIZE: usize = 0x1000;
const LZNT1_CHUNK_COMPRESSED: u16 = 0x8000;
const LZNT1_CHUNK_SIGNATURE: u16 = 0x3000;
const LZNT1_CHUNK_SIZE_MASK: u16 = 0x0fff;
const LZNT1_COMPRESS_WORKSPACE_SIZE: u32 = 16;
const LZNT1_DECOMPRESS_WORKSPACE_SIZE: u32 = 0x1000;

const DEVICE_FAMILY_DESKTOP: u32 = 0x03;
const DEVICE_FORM_UNKNOWN: u32 = 0x00;
const WINDOWS_DESKTOP: &str = "Windows.Desktop";
const UNKNOWN_FORM: &str = "Unknown";
const FAMILY_UNITS: usize = WINDOWS_DESKTOP.len() + 1;
const FORM_UNITS: usize = UNKNOWN_FORM.len() + 1;
const FAMILY_BUFFER_SIZE_BYTES: u16 = 32;
const FORM_BUFFER_SIZE_BYTES: u16 = 16;

/// `PHCM_APPLICATION_DEFAULT` from `target/wine/include/ddk/ntifs.h`.
const PHCM_APPLICATION_DEFAULT: u8 = 0;

const CRC32_POLYNOMIAL: u32 = 0xEDB8_8320;

/// Initial contents of the `RtlRandom` history table, from `rtl.c`.
const RANDOM_INITIAL: [u32; 128] = [
    0x4c8bc0aa, 0x4c022957, 0x2232827a, 0x2f1e7626, 0x7f8bdafb, 0x5c37d02a, 0x0ab48f72, 0x2f0c4ffa,
    0x290e1954, 0x6b635f23, 0x5d3885c0, 0x74b49ff8, 0x5155fa54, 0x6214ad3f, 0x111e9c29, 0x242a3a09,
    0x75932ae1, 0x40ac432e, 0x54f7ba7a, 0x585ccbd5, 0x6df5c727, 0x0374dad1, 0x7112b3f1, 0x735fc311,
    0x404331a9, 0x74d97781, 0x64495118, 0x323e04be, 0x5974b425, 0x4862e393, 0x62389c1d, 0x28a68b82,
    0x0f95da37, 0x7a50bbc6, 0x09b0091c, 0x22cdb7b4, 0x4faaed26, 0x66417ccd, 0x189e4bfa, 0x1ce4e8dd,
    0x5274c742, 0x3bdcf4dc, 0x2d94e907, 0x32eac016, 0x26d33ca3, 0x60415a8a, 0x31f57880, 0x68c8aa52,
    0x23eb16da, 0x6204f4a1, 0x373927c1, 0x0d24eb7c, 0x06dd7379, 0x2b3be507, 0x0f9c55b1, 0x2c7925eb,
    0x36d67c9a, 0x42f831d9, 0x5e3961cb, 0x65d637a8, 0x24bb3820, 0x4d08e33d, 0x2188754f, 0x147e409e,
    0x6a9620a0, 0x62e26657, 0x7bd8ce81, 0x11da0abb, 0x5f9e7b50, 0x23e444b6, 0x25920c78, 0x5fc894f0,
    0x5e338cbb, 0x404237fd, 0x1d60f80f, 0x320a1743, 0x76013d2b, 0x070294ee, 0x695e243b, 0x56b177fd,
    0x752492e1, 0x6decd52f, 0x125f5219, 0x139d2e78, 0x1898d11e, 0x2f7ee785, 0x4db405d8, 0x1a028a35,
    0x63f6f323, 0x1f6d0078, 0x307cfd67, 0x3f32a78a, 0x6980796c, 0x462b3d83, 0x34b639f2, 0x53fce379,
    0x74ba50f4, 0x1abc2c4b, 0x5eeaeb8d, 0x335a7a0d, 0x3973dd20, 0x0462d66b, 0x159813ff, 0x1e4643fd,
    0x06bc5c62, 0x3115e3fc, 0x09101613, 0x47af2515, 0x4f11ec54, 0x78b99911, 0x3db8dd44, 0x1ec10b9b,
    0x5b5506ca, 0x773ce092, 0x567be81a, 0x5475b975, 0x7a2cde1a, 0x494536f5, 0x34737bb4, 0x76d9750b,
    0x2a1f6232, 0x2e49644d, 0x7dddcbe7, 0x500cebdb, 0x619dab9e, 0x48c626fe, 0x1cda3193, 0x52dabe9d,
];

/// Failure of a compression call, mapped to the NTSTATUS that Wine returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionError {
    /// The format is `COMPRESSION_FORMAT_NONE` or `COMPRESSION_FORMAT_DEFAULT`,
    /// which cannot be used here.
    InvalidParameter,
    /// The format code is not implemented.
    UnsupportedCompression,
    /// The compressed input is malformed.
    BadCompressionBuffer,
    /// The output buffer cannot hold the result.
    BufferTooSmall,
    /// A compressed chunk needs a workspace, and none was given.
    AccessViolation,
}

impl CompressionError {
    /// Returns the NTSTATUS code that Wine returns for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidParameter => STATUS_INVALID_PARAMETER,
            Self::UnsupportedCompression => STATUS_UNSUPPORTED_COMPRESSION,
            Self::BadCompressionBuffer => STATUS_BAD_COMPRESSION_BUFFER,
            Self::BufferTooSmall => STATUS_BUFFER_TOO_SMALL,
            Self::AccessViolation => STATUS_ACCESS_VIOLATION,
        }
    }
}

impl fmt::Display for CompressionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter => f.write_str("invalid compression format"),
            Self::UnsupportedCompression => f.write_str("compression format not implemented"),
            Self::BadCompressionBuffer => f.write_str("malformed compressed data"),
            Self::BufferTooSmall => f.write_str("output buffer too small"),
            Self::AccessViolation => f.write_str("compressed chunk needs a workspace"),
        }
    }
}

impl std::error::Error for CompressionError {}

/// Failure of `RtlConvertDeviceFamilyInfoToString`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceFamilyError {
    /// One of the output buffers is smaller than the string it must hold.
    BufferTooSmall {
        /// Bytes the family buffer must hold, including the NUL.
        family_bytes: usize,
        /// Bytes the form buffer must hold, including the NUL.
        form_bytes: usize,
    },
}

impl DeviceFamilyError {
    /// Returns the NTSTATUS code that Wine returns for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::BufferTooSmall { .. } => STATUS_BUFFER_TOO_SMALL,
        }
    }
}

impl fmt::Display for DeviceFamilyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooSmall {
                family_bytes,
                form_bytes,
            } => write!(
                f,
                "device family buffer needs {family_bytes} bytes, form buffer needs {form_bytes} bytes"
            ),
        }
    }
}

impl std::error::Error for DeviceFamilyError {}

/// Device family information returned by [`get_device_family_info_enum`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceFamilyInfo {
    /// Version of the device family information. Wine reports `0`.
    pub version: u64,
    /// `DEVICEFAMILYINFOENUM_*` value. Wine reports the desktop family.
    pub family: u32,
    /// `DEVICEFAMILYDEVICEFORM_*` value. Wine reports `UNKNOWN`.
    pub form: u32,
}

/// Computes the CRC-32 of `data`, continuing from `initial`.
///
/// This matches zlib `crc32(initial, data, len)`. Passing `None` models a NULL
/// buffer, which zlib reports as `0`. Passing an empty slice returns `initial`.
pub fn rtl_compute_crc32(initial: u32, data: Option<&[u8]>) -> u32 {
    let Some(bytes) = data else {
        return 0;
    };
    let mut crc = !initial;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (CRC32_POLYNOMIAL & mask);
        }
    }
    !crc
}

/// Reverses the byte order of a 64-bit value.
pub fn rtl_ulonglong_byte_swap(value: u64) -> u64 {
    value.swap_bytes()
}

/// Reverses the byte order of a 32-bit value.
pub fn rtl_ulong_byte_swap(value: u32) -> u32 {
    value.swap_bytes()
}

/// Reverses the byte order of a 16-bit value.
pub fn rtl_ushort_byte_swap(value: u16) -> u16 {
    value.swap_bytes()
}

/// Advances the linear congruential generator `RtlUniform` in place and
/// returns the new seed, which lies in `0..0x7fff_ffff`.
pub fn rtl_uniform(seed: &mut u32) -> u32 {
    let next = (u64::from(*seed) * 0x7fff_ffed + 0x7fff_ffc3) % 0x7fff_ffff;
    // The remainder is below 2^31, so its low four bytes hold all of it.
    let [b0, b1, b2, b3, ..] = next.to_le_bytes();
    *seed = u32::from_le_bytes([b0, b1, b2, b3]);
    *seed
}

/// The 128-entry history table that `RtlRandom` reads and replaces.
#[derive(Debug, Clone)]
pub struct RandomState {
    saved: [u32; 128],
}

impl Default for RandomState {
    fn default() -> Self {
        Self {
            saved: RANDOM_INITIAL,
        }
    }
}

/// Returns a pseudo-random value and advances `seed` and `state`.
///
/// Arithmetic wraps at 32 bits, as Wine's `ULONG` arithmetic does.
pub fn rtl_random(seed: &mut u32, state: &mut RandomState) -> u32 {
    let rand = seed.wrapping_mul(0x7fff_ffed).wrapping_add(0x7fff_ffc3) % 0x7fff_ffff;
    *seed = rand.wrapping_mul(0x7fff_ffed).wrapping_add(0x7fff_ffc3) % 0x7fff_ffff;
    let [low, ..] = seed.to_le_bytes();
    // The mask keeps the slot below 128, the length of the table.
    let slot = usize::from(low & 0x7f);
    let result = state.saved[slot];
    state.saved[slot] = rand;
    result
}

/// Same as [`rtl_random`]. Wine's `RtlRandomEx` also calls `RtlRandom`.
pub fn rtl_random_ex(seed: &mut u32, state: &mut RandomState) -> u32 {
    rtl_random(seed, state)
}

/// Encodes a pointer with a process cookie, as `RtlEncodePointer` does.
///
/// The cookie is passed in because Wine fetches it from the OS.
pub fn rtl_encode_pointer(ptr: u64, cookie: u32) -> u64 {
    (ptr ^ u64::from(cookie)).rotate_right(cookie % 64)
}

/// Decodes a pointer that [`rtl_encode_pointer`] produced with the same cookie.
pub fn rtl_decode_pointer(ptr: u64, cookie: u32) -> u64 {
    ptr.rotate_left(cookie % 64) ^ u64::from(cookie)
}

/// Returns the `PHCM_*` placeholder compatibility mode. Wine always reports
/// `PHCM_APPLICATION_DEFAULT`.
pub fn rtl_query_process_placeholder_compatibility_mode() -> u8 {
    PHCM_APPLICATION_DEFAULT
}

/// Returns the current transaction handle (`RtlGetCurrentTransaction`).
///
/// Wine's implementation is a stub that always returns NULL.
#[must_use = "the result indicates whether Wine provided a current transaction"]
pub fn rtl_get_current_transaction() -> Option<u64> {
    None
}

/// Sets the current transaction handle (`RtlSetCurrentTransaction`).
///
/// Wine's implementation is a stub that ignores the handle and always returns FALSE.
#[must_use = "the result indicates whether Wine accepted the transaction handle"]
pub fn rtl_set_current_transaction(_transaction: Option<u64>) -> bool {
    false
}

/// Returns the workspace sizes for `format` as `(compress, decompress)`.
///
/// # Errors
///
/// Returns [`CompressionError::InvalidParameter`] for `COMPRESSION_FORMAT_NONE`
/// and `COMPRESSION_FORMAT_DEFAULT`, and [`CompressionError::UnsupportedCompression`]
/// for any other format. Only the low byte of `format` selects the algorithm,
/// so the engine flags are ignored.
pub fn get_compression_workspace_size(format: u16) -> Result<(u32, u32), CompressionError> {
    match format & COMPRESSION_FORMAT_MASK {
        COMPRESSION_FORMAT_LZNT1 => Ok((
            LZNT1_COMPRESS_WORKSPACE_SIZE,
            LZNT1_DECOMPRESS_WORKSPACE_SIZE,
        )),
        COMPRESSION_FORMAT_NONE | COMPRESSION_FORMAT_DEFAULT => {
            Err(CompressionError::InvalidParameter)
        }
        _ => Err(CompressionError::UnsupportedCompression),
    }
}

/// Implements Wine's `RtlGetCompressionWorkSpaceSize` behavior.
///
/// `None` represents a null output pointer. For LZNT1, each provided output is
/// set to its required workspace size; the engine bits in `format` are ignored.
/// `COMPRESSION_FORMAT_NONE` and `COMPRESSION_FORMAT_DEFAULT` return
/// [`crate::ntstatus::STATUS_INVALID_PARAMETER`], while unsupported formats
/// return [`crate::ntstatus::STATUS_UNSUPPORTED_COMPRESSION`]. Errors leave
/// outputs unchanged.
#[must_use]
pub fn rtl_get_compression_workspace_size(
    format: u16,
    compress_workspace: Option<&mut u32>,
    decompress_workspace: Option<&mut u32>,
) -> NtStatus {
    let (compress_size, decompress_size) = match get_compression_workspace_size(format) {
        Ok(workspace_size) => workspace_size,
        Err(error) => return error.status(),
    };
    if let Some(output) = compress_workspace {
        *output = compress_size;
    }
    if let Some(output) = decompress_workspace {
        *output = decompress_size;
    }
    STATUS_SUCCESS
}

/// Compresses `uncompressed` into `compressed` and returns the number of bytes
/// written.
///
/// Only LZNT1 is implemented. The output is made of uncompressed chunks, which
/// is valid LZNT1 and matches Wine's stub.
///
/// # Errors
///
/// Returns [`CompressionError::BufferTooSmall`] if `compressed` cannot hold the
/// output. Chunks written before the failure stay in place, as in Wine.
/// Returns the errors of [`get_compression_workspace_size`] for other formats.
pub fn compress_buffer(
    format: u16,
    uncompressed: &[u8],
    compressed: &mut [u8],
) -> Result<usize, CompressionError> {
    match format & COMPRESSION_FORMAT_MASK {
        COMPRESSION_FORMAT_LZNT1 => lznt1_compress(uncompressed, compressed),
        COMPRESSION_FORMAT_NONE | COMPRESSION_FORMAT_DEFAULT => {
            Err(CompressionError::InvalidParameter)
        }
        _ => Err(CompressionError::UnsupportedCompression),
    }
}

/// Implements Wine's `RtlCompressBuffer` contract with safe slices.
///
/// Wine 11.22 ignores `chunk_size` and `workspace`. `None` represents a null
/// final-size or workspace pointer. LZNT1 emits complete uncompressed chunks;
/// if a later chunk does not fit, earlier complete chunks remain written and
/// `final_size` is unchanged. `COMPRESSION_FORMAT_NONE` and
/// `COMPRESSION_FORMAT_DEFAULT` return [`crate::ntstatus::STATUS_INVALID_PARAMETER`];
/// unsupported formats return [`crate::ntstatus::STATUS_UNSUPPORTED_COMPRESSION`].
/// If `final_size` is present but the successful compressed size does not fit
/// in `u32`, the function returns
/// [`crate::ntstatus::STATUS_INTEGER_OVERFLOW`] without changing `final_size`.
#[must_use]
pub fn rtl_compress_buffer(
    format: u16,
    uncompressed: &[u8],
    compressed: &mut [u8],
    _chunk_size: u32,
    final_size: Option<&mut u32>,
    _workspace: Option<&mut [u8]>,
) -> NtStatus {
    match compress_buffer(format, uncompressed, compressed) {
        Ok(compressed_length) => {
            if let Some(output) = final_size {
                let Ok(final_size_value) = u32::try_from(compressed_length) else {
                    return STATUS_INTEGER_OVERFLOW;
                };
                *output = final_size_value;
            }
            STATUS_SUCCESS
        }
        Err(error) => error.status(),
    }
}

/// Decompresses `input` into `out`, skipping the first `offset` bytes of the
/// decompressed stream, and returns the number of bytes written.
///
/// `workspace` must be at least 4 KiB when a compressed chunk needs it.
///
/// # Errors
///
/// Returns [`CompressionError::BadCompressionBuffer`] for malformed input, and
/// [`CompressionError::AccessViolation`] if a compressed chunk needs a workspace
/// that was not given. Returns [`CompressionError::InvalidParameter`] if the
/// workspace is smaller than 4 KiB. Running out of output space is not an
/// error: the function returns the count written so far.
pub fn decompress_fragment(
    format: u16,
    out: &mut [u8],
    input: &[u8],
    offset: usize,
    workspace: Option<&mut [u8]>,
) -> Result<usize, CompressionError> {
    match format & COMPRESSION_FORMAT_MASK {
        COMPRESSION_FORMAT_LZNT1 => lznt1_decompress(out, input, offset, workspace),
        COMPRESSION_FORMAT_NONE | COMPRESSION_FORMAT_DEFAULT => {
            Err(CompressionError::InvalidParameter)
        }
        _ => Err(CompressionError::UnsupportedCompression),
    }
}

/// Decompresses `input` into `out` from the start, as `RtlDecompressBuffer`
/// does. Returns the number of bytes written.
///
/// # Errors
///
/// Returns the errors of [`decompress_fragment`].
pub fn decompress_buffer(
    format: u16,
    out: &mut [u8],
    input: &[u8],
) -> Result<usize, CompressionError> {
    decompress_fragment(format, out, input, 0, None)
}

/// Implements Wine's `RtlDecompressBuffer` contract with safe slices.
///
/// `None` represents a null final-size pointer. Engine flags are ignored. A
/// valid stream may fill only part of `uncompressed`; this is successful and
/// reports the number of bytes written. `COMPRESSION_FORMAT_NONE` and
/// `COMPRESSION_FORMAT_DEFAULT` return
/// [`crate::ntstatus::STATUS_INVALID_PARAMETER`], unsupported formats return
/// [`crate::ntstatus::STATUS_UNSUPPORTED_COMPRESSION`], and malformed streams
/// return [`crate::ntstatus::STATUS_BAD_COMPRESSION_BUFFER`]. Errors leave
/// `final_size` unchanged; malformed input may leave already-decoded bytes in
/// `uncompressed`. If a reported size does not fit in `u32`, the function
/// returns [`crate::ntstatus::STATUS_INTEGER_OVERFLOW`].
#[must_use]
pub fn rtl_decompress_buffer(
    format: u16,
    uncompressed: &mut [u8],
    compressed: &[u8],
    final_size: Option<&mut u32>,
) -> NtStatus {
    match decompress_buffer(format, uncompressed, compressed) {
        Ok(uncompressed_length) => {
            if let Some(output) = final_size {
                let Ok(final_size_value) = u32::try_from(uncompressed_length) else {
                    return STATUS_INTEGER_OVERFLOW;
                };
                *output = final_size_value;
            }
            STATUS_SUCCESS
        }
        Err(error) => error.status(),
    }
}

/// Implements Wine's `RtlDecompressFragment` behavior with safe slices.
///
/// `offset` is measured in decompressed bytes. `None` represents a null
/// final-size or workspace pointer. Engine flags are ignored. A short output
/// is successful and stores the bytes written in `final_size` when present.
/// When decoding a compressed
/// chunk intersected by a nonzero offset, the safe implementation requires a
/// 4 KiB workspace: a missing workspace returns
/// [`crate::ntstatus::STATUS_ACCESS_VIOLATION`] and a short workspace returns
/// [`crate::ntstatus::STATUS_INVALID_PARAMETER`]. Wine 11.22 does not validate
/// workspace length. `COMPRESSION_FORMAT_NONE` and
/// `COMPRESSION_FORMAT_DEFAULT` also return
/// [`crate::ntstatus::STATUS_INVALID_PARAMETER`]; unsupported formats return
/// [`crate::ntstatus::STATUS_UNSUPPORTED_COMPRESSION`], and malformed input
/// returns [`crate::ntstatus::STATUS_BAD_COMPRESSION_BUFFER`]. Errors leave
/// `final_size` unchanged, though already-written bytes may remain. Offsets or
/// final sizes that do not fit the target integer types return
/// [`crate::ntstatus::STATUS_INTEGER_OVERFLOW`].
#[must_use]
pub fn rtl_decompress_fragment(
    format: u16,
    uncompressed: &mut [u8],
    compressed: &[u8],
    offset: u32,
    final_size: Option<&mut u32>,
    workspace: Option<&mut [u8]>,
) -> NtStatus {
    let Ok(output_offset) = usize::try_from(offset) else {
        return STATUS_INTEGER_OVERFLOW;
    };
    match decompress_fragment(format, uncompressed, compressed, output_offset, workspace) {
        Ok(uncompressed_length) => {
            if let Some(output) = final_size {
                let Ok(final_size_value) = u32::try_from(uncompressed_length) else {
                    return STATUS_INTEGER_OVERFLOW;
                };
                *output = final_size_value;
            }
            STATUS_SUCCESS
        }
        Err(error) => error.status(),
    }
}

/// Returns the device family and form that Wine reports: the desktop family
/// with an unknown form.
pub fn get_device_family_info_enum() -> DeviceFamilyInfo {
    DeviceFamilyInfo {
        version: 0,
        family: DEVICE_FAMILY_DESKTOP,
        form: DEVICE_FORM_UNKNOWN,
    }
}

/// Writes Wine's device family information to each provided output.
///
/// `None` models a null pointer and is ignored. Wine 11.22
/// reports version `0`, desktop family `3`, and unknown form `0`; Windows may
/// report host-specific values instead.
pub fn rtl_get_device_family_info_enum(
    version: Option<&mut u64>,
    family: Option<&mut u32>,
    form: Option<&mut u32>,
) {
    let info = get_device_family_info_enum();
    if let Some(version_output) = version {
        *version_output = info.version;
    }
    if let Some(family_output) = family {
        *family_output = info.family;
    }
    if let Some(form_output) = form {
        *form_output = info.form;
    }
}

/// Writes the NUL-terminated names `"Windows.Desktop"` and `"Unknown"` into
/// `family` and `form`.
///
/// Each slice length is counted in UTF-16 units and includes the NUL. Wine
/// takes byte sizes instead.
///
/// # Errors
///
/// Returns [`DeviceFamilyError::BufferTooSmall`] if `family` has fewer than 16
/// units or `form` has fewer than 8. Neither buffer is written in that case.
pub fn convert_device_family_info_to_string(
    family: &mut [u16],
    form: &mut [u16],
) -> Result<(), DeviceFamilyError> {
    if family.len() < FAMILY_UNITS || form.len() < FORM_UNITS {
        return Err(DeviceFamilyError::BufferTooSmall {
            family_bytes: usize::from(FAMILY_BUFFER_SIZE_BYTES),
            form_bytes: usize::from(FORM_BUFFER_SIZE_BYTES),
        });
    }
    write_nul_terminated(family, WINDOWS_DESKTOP);
    write_nul_terminated(form, UNKNOWN_FORM);
    Ok(())
}

/// Implements Wine's `RtlConvertDeviceFamilyInfoToString` behavior with safe
/// UTF-16 slices.
///
/// `family_size` and `form_size` are in/out byte capacities. On success, the
/// strings are written and the size values are unchanged. If either byte
/// capacity is too small, returns [`crate::ntstatus::STATUS_BUFFER_TOO_SMALL`]
/// before inspecting the optional buffers and sets both sizes to the required
/// byte counts (32 and 16). With sufficient capacities, missing buffers return
/// [`crate::ntstatus::STATUS_ACCESS_VIOLATION`] instead of being dereferenced.
/// Present but undersized slices return `STATUS_BUFFER_TOO_SMALL`; all failures
/// leave both strings untouched.
#[must_use]
pub fn rtl_convert_device_family_info_to_string(
    family_size: &mut u32,
    form_size: &mut u32,
    family: Option<&mut [u16]>,
    form: Option<&mut [u16]>,
) -> NtStatus {
    let required_family_bytes = u32::from(FAMILY_BUFFER_SIZE_BYTES);
    let required_form_bytes = u32::from(FORM_BUFFER_SIZE_BYTES);
    if *family_size < required_family_bytes || *form_size < required_form_bytes {
        *family_size = required_family_bytes;
        *form_size = required_form_bytes;
        return STATUS_BUFFER_TOO_SMALL;
    }
    let (Some(family_buffer), Some(form_buffer)) = (family, form) else {
        return STATUS_ACCESS_VIOLATION;
    };
    match convert_device_family_info_to_string(family_buffer, form_buffer) {
        Ok(()) => STATUS_SUCCESS,
        Err(error) => {
            *family_size = required_family_bytes;
            *form_size = required_form_bytes;
            error.status()
        }
    }
}

/// Writes `text` as UTF-16 followed by a NUL. The caller has checked that
/// `dst` is long enough, so the terminator always fits.
fn write_nul_terminated(dst: &mut [u16], text: &str) {
    for (slot, unit) in dst
        .iter_mut()
        .zip(text.encode_utf16().chain(std::iter::once(0)))
    {
        *slot = unit;
    }
}

/// Returns the little-endian header at `pos`, or `None` if fewer than two
/// bytes remain from `pos`.
fn header_at(src: &[u8], pos: usize) -> Option<u16> {
    src.get(pos..)?
        .first_chunk::<2>()
        .map(|bytes| u16::from_le_bytes(*bytes))
}

/// Returns the body length that an LZNT1 chunk header declares.
fn chunk_len(header: u16) -> usize {
    usize::from(header & LZNT1_CHUNK_SIZE_MASK) + 1
}

/// Returns the `size` bytes at `pos`, or `BadCompressionBuffer` if the input
/// ends first.
fn chunk_body(src: &[u8], pos: usize, size: usize) -> Result<&[u8], CompressionError> {
    src.get(pos..)
        .and_then(|rest| rest.get(..size))
        .ok_or(CompressionError::BadCompressionBuffer)
}

/// Copies as much of `src` as fits into `dst` at `pos`, and returns the
/// position after the copy.
fn copy_into(dst: &mut [u8], pos: usize, src: &[u8]) -> usize {
    let mut written = 0;
    for (slot, &byte) in tail_mut(dst, pos).iter_mut().zip(src) {
        *slot = byte;
        written += 1;
    }
    pos + written
}

/// Returns the part of `buf` from `pos` to its end, or an empty slice if `pos`
/// is past the end.
fn tail_mut(buf: &mut [u8], pos: usize) -> &mut [u8] {
    buf.get_mut(pos..).unwrap_or(&mut [])
}

/// Encodes `uncompressed` as LZNT1 uncompressed chunks.
fn lznt1_compress(uncompressed: &[u8], compressed: &mut [u8]) -> Result<usize, CompressionError> {
    let mut dst_pos = 0;
    for block in uncompressed.chunks(LZNT1_CHUNK_SIZE) {
        // `chunks` yields 1..=4096 bytes, so the size fits in 12 bits. The
        // fallback is never taken.
        let size_bits = u16::try_from(block.len().saturating_sub(1)).unwrap_or(0x0fff);
        let header = (LZNT1_CHUNK_SIGNATURE | size_bits).to_le_bytes();
        let end = dst_pos + header.len() + block.len();
        let window = compressed
            .get_mut(dst_pos..end)
            .ok_or(CompressionError::BufferTooSmall)?;
        for (slot, &byte) in window.iter_mut().zip(header.iter().chain(block)) {
            *slot = byte;
        }
        dst_pos = end;
    }
    Ok(dst_pos)
}

/// Decodes one LZNT1 chunk body into `dst`. Returns the number of bytes
/// produced, or `None` for malformed input.
///
/// Back-references are relative to the start of `dst`, so each chunk is decoded
/// from its own base.
fn decompress_chunk(dst: &mut [u8], src: &[u8]) -> Option<usize> {
    let mut src_pos = 0;
    let mut dst_pos = 0;
    while dst_pos < dst.len() {
        let Some(&flag_byte) = src.get(src_pos) else {
            break;
        };
        src_pos += 1;
        let mut flags = 0x8000 | u16::from(flag_byte);
        while (flags & 0xff00) != 0 && src_pos < src.len() {
            if (flags & 1) != 0 {
                let code = header_at(src, src_pos)?;
                src_pos += 2;

                let mut displacement_bits: u32 = 12;
                while displacement_bits > 4 && (1usize << (displacement_bits - 1)) >= dst_pos {
                    displacement_bits -= 1;
                }
                let length_bits = 16 - displacement_bits;
                let code_length = usize::from(code & ((1u16 << length_bits) - 1)) + 3;
                let code_displacement = usize::from(code >> length_bits) + 1;
                if dst_pos < code_displacement {
                    return None;
                }

                // Copy one byte at a time. The source may overlap the output,
                // so a short displacement repeats the bytes just written.
                for _ in 0..code_length {
                    if dst_pos >= dst.len() {
                        return Some(dst_pos);
                    }
                    let byte = *dst.get(dst_pos - code_displacement)?;
                    *dst.get_mut(dst_pos)? = byte;
                    dst_pos += 1;
                }
            } else {
                if dst_pos >= dst.len() {
                    return Some(dst_pos);
                }
                let byte = *src.get(src_pos)?;
                *dst.get_mut(dst_pos)? = byte;
                dst_pos += 1;
                src_pos += 1;
            }
            flags >>= 1;
        }
    }
    Some(dst_pos)
}

/// Decodes an LZNT1 stream into `out`, skipping `offset` decompressed bytes.
///
/// Returns the count written. The C `goto out` paths return `Ok` here, and
/// input that ends early also returns `Ok`.
fn lznt1_decompress(
    out: &mut [u8],
    src: &[u8],
    mut offset: usize,
    mut workspace: Option<&mut [u8]>,
) -> Result<usize, CompressionError> {
    if src.len() < 2 {
        return Err(CompressionError::BadCompressionBuffer);
    }
    let mut src_pos = 0;
    let mut dst_pos = 0;

    // Skip whole chunks that lie before the requested offset.
    while offset >= LZNT1_CHUNK_SIZE {
        let Some(header) = header_at(src, src_pos) else {
            break;
        };
        src_pos += 2;
        if header == 0 {
            return Ok(dst_pos);
        }
        let size = chunk_len(header);
        chunk_body(src, src_pos, size)?;
        src_pos += size;
        offset -= LZNT1_CHUNK_SIZE;
    }

    // Decode the chunk that contains the offset and keep its tail.
    if offset != 0 {
        if let Some(header) = header_at(src, src_pos) {
            src_pos += 2;
            if header == 0 {
                return Ok(dst_pos);
            }
            let size = chunk_len(header);
            let body = chunk_body(src, src_pos, size)?;
            if dst_pos >= out.len() {
                return Ok(dst_pos);
            }
            if (header & LZNT1_CHUNK_COMPRESSED) != 0 {
                let window = workspace
                    .as_mut()
                    .ok_or(CompressionError::AccessViolation)?
                    .get_mut(..LZNT1_CHUNK_SIZE)
                    .ok_or(CompressionError::InvalidParameter)?;
                let decoded =
                    decompress_chunk(window, body).ok_or(CompressionError::BadCompressionBuffer)?;
                dst_pos = copy_into(out, dst_pos, window.get(offset..decoded).unwrap_or(&[]));
            } else {
                dst_pos = copy_into(out, dst_pos, body.get(offset..).unwrap_or(&[]));
            }
            src_pos += size;
        }
    }

    // Decode the remaining chunks, padding each to a 4 KiB boundary.
    while let Some(header) = header_at(src, src_pos) {
        src_pos += 2;
        if header == 0 {
            return Ok(dst_pos);
        }
        let size = chunk_len(header);
        let body = chunk_body(src, src_pos, size)?;

        // Pad when the previous chunk decoded to less than 4 KiB. The last chunk
        // and a truncated next chunk get no padding.
        let used = dst_pos.wrapping_add(offset) & 0x0fff;
        if used != 0 {
            let end = dst_pos + (LZNT1_CHUNK_SIZE - used);
            if end >= out.len() {
                return Ok(dst_pos);
            }
            out.get_mut(dst_pos..end)
                .ok_or(CompressionError::BufferTooSmall)?
                .fill(0);
            dst_pos = end;
        }

        if dst_pos >= out.len() {
            return Ok(dst_pos);
        }
        if (header & LZNT1_CHUNK_COMPRESSED) != 0 {
            let produced = decompress_chunk(tail_mut(out, dst_pos), body)
                .ok_or(CompressionError::BadCompressionBuffer)?;
            dst_pos += produced;
        } else {
            dst_pos = copy_into(out, dst_pos, body);
        }
        src_pos += size;
    }
    Ok(dst_pos)
}

/// One element slot of the arena. The links are indices into
/// `GenericTable::nodes`.
struct Node {
    generation: u64,
    data: Vec<u8>,
    parent: Option<usize>,
    left: Option<usize>,
    right: Option<usize>,
}

impl Node {
    fn new(generation: u64, data: &[u8]) -> Self {
        Self {
            generation,
            data: data.to_vec(),
            parent: None,
            left: None,
            right: None,
        }
    }
}

/// Handle to an element of a [`GenericTable`].
///
/// An id is valid only for the table that issued it. It stops resolving once
/// its element is deleted, even if the slot is later reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ElementId {
    table_id: usize,
    index: usize,
    generation: u64,
}

/// Assigns identities so handles from different tables cannot alias merely
/// because their arena slots and generations match. A pointer-sized counter is
/// used so this module also builds on targets without 64-bit atomics.
static NEXT_GENERIC_TABLE_ID: AtomicUsize = AtomicUsize::new(1);

/// A splay tree of byte-string elements, ordered by a caller-supplied
/// comparison. It ports `RtlInitializeGenericTable` and the functions around it.
///
/// The comparison `compare(existing, query)` returns `Less` when the query goes
/// to the right of `existing`, `Greater` when it goes to the left, and `Equal`
/// when they match.
///
/// Elements are stored in an arena. Node indices are internal, and the public
/// API uses [`ElementId`] values.
///
/// # Panics
///
/// Never. Internal links always refer to live arena slots.
pub struct GenericTable<F> {
    compare: F,
    table_id: usize,
    nodes: Vec<Node>,
    free: Vec<usize>,
    root: Option<usize>,
    insertion_order: Vec<usize>,
}

impl<F> GenericTable<F> {
    /// Creates an empty table that orders elements with `compare`.
    pub fn new(compare: F) -> Self {
        Self {
            compare,
            table_id: NEXT_GENERIC_TABLE_ID.fetch_add(1, AtomicOrdering::Relaxed),
            nodes: Vec::new(),
            free: Vec::new(),
            root: None,
            insertion_order: Vec::new(),
        }
    }

    /// Returns `true` if the table has no elements.
    pub fn is_empty(&self) -> bool {
        self.insertion_order.is_empty()
    }

    /// Returns the number of elements in the table.
    pub fn number_elements(&self) -> usize {
        self.insertion_order.len()
    }

    /// Returns the element at `index` in insertion order, or `None` if the
    /// index is out of range.
    pub fn get_element(&self, index: usize) -> Option<ElementId> {
        let &node = self.insertion_order.get(index)?;
        Some(self.id(node))
    }

    /// Returns the bytes of the element named by `id`, or `None` if `id` is
    /// stale or belongs to another table.
    pub fn element(&self, id: ElementId) -> Option<&[u8]> {
        self.live(id).map(|node| node.data.as_slice())
    }

    /// Returns the enumeration successor of `previous` without changing the
    /// tree. `None` starts the enumeration at the smallest element.
    ///
    /// Returns `None` at the end of the enumeration, for an empty table, or for
    /// a stale `previous`.
    pub fn enumerate_without_splaying(&self, previous: Option<ElementId>) -> Option<ElementId> {
        let root = self.root?;
        let next = match previous {
            None => self.leftmost(root),
            Some(id) => self.real_successor(self.live_index(id)?)?,
        };
        Some(self.id(next))
    }

    fn id(&self, index: usize) -> ElementId {
        ElementId {
            table_id: self.table_id,
            index,
            generation: self.nodes[index].generation,
        }
    }

    fn live(&self, id: ElementId) -> Option<&Node> {
        if id.table_id != self.table_id {
            return None;
        }
        self.nodes
            .get(id.index)
            .filter(|node| node.generation == id.generation)
    }

    fn live_index(&self, id: ElementId) -> Option<usize> {
        self.live(id).map(|_| id.index)
    }

    fn allocate(&mut self, data: &[u8]) -> usize {
        if let Some(index) = self.free.pop() {
            let generation = self.nodes[index].generation;
            self.nodes[index] = Node::new(generation, data);
            index
        } else {
            self.nodes.push(Node::new(0, data));
            self.nodes.len() - 1
        }
    }

    fn release(&mut self, index: usize) {
        let node = &mut self.nodes[index];
        // Wrapping after 2^64 frees of one slot is unreachable, so an old id
        // never matches a reused slot.
        node.generation = node.generation.wrapping_add(1);
        node.data = Vec::new();
        node.parent = None;
        node.left = None;
        node.right = None;
        self.free.push(index);
    }

    fn set_left(&mut self, parent: usize, child: Option<usize>) {
        self.nodes[parent].left = child;
        if let Some(child) = child {
            self.nodes[child].parent = Some(parent);
        }
    }

    fn set_right(&mut self, parent: usize, child: Option<usize>) {
        self.nodes[parent].right = child;
        if let Some(child) = child {
            self.nodes[child].parent = Some(parent);
        }
    }

    /// Puts `replacement` in the place of `node` under its parent, or at the
    /// root when `node` is the root. The links of `node` are left unchanged.
    fn replace(&mut self, node: usize, replacement: Option<usize>) {
        let parent = self.nodes[node].parent;
        match parent {
            None => self.root = replacement,
            Some(p) if self.nodes[p].left == Some(node) => self.set_left(p, replacement),
            Some(p) => self.set_right(p, replacement),
        }
        if let Some(child) = replacement {
            self.nodes[child].parent = parent;
        }
    }

    /// Rotates `x` above its parent. Rotations never change `self.root`, since
    /// `splay` sets it at the end.
    fn rotate_up(&mut self, x: usize) {
        let Some(p) = self.nodes[x].parent else {
            return;
        };
        let grandparent = self.nodes[p].parent;
        if self.nodes[p].left == Some(x) {
            let moved = self.nodes[x].right;
            self.set_left(p, moved);
            self.set_right(x, Some(p));
        } else {
            let moved = self.nodes[x].left;
            self.set_right(p, moved);
            self.set_left(x, Some(p));
        }
        self.nodes[p].parent = Some(x);
        self.nodes[x].parent = grandparent;
        if let Some(gp) = grandparent {
            if self.nodes[gp].left == Some(p) {
                self.nodes[gp].left = Some(x);
            } else {
                self.nodes[gp].right = Some(x);
            }
        }
    }

    /// Moves `x` to the root with zig, zig-zig and zig-zag rotations.
    fn splay(&mut self, x: usize) {
        while let Some(p) = self.nodes[x].parent {
            match self.nodes[p].parent {
                None => self.rotate_up(x),
                Some(_) if self.is_left_child(x) == self.is_left_child(p) => {
                    self.rotate_up(p);
                    self.rotate_up(x);
                }
                Some(_) => {
                    self.rotate_up(x);
                    self.rotate_up(x);
                }
            }
        }
        self.root = Some(x);
    }

    fn is_left_child(&self, x: usize) -> bool {
        self.nodes[x]
            .parent
            .is_some_and(|p| self.nodes[p].left == Some(x))
    }

    fn leftmost(&self, mut x: usize) -> usize {
        while let Some(left) = self.nodes[x].left {
            x = left;
        }
        x
    }

    fn rightmost(&self, mut x: usize) -> usize {
        while let Some(right) = self.nodes[x].right {
            x = right;
        }
        x
    }

    /// Returns the in-order successor of `x`, or `None` if `x` is the largest.
    fn real_successor(&self, x: usize) -> Option<usize> {
        if let Some(right) = self.nodes[x].right {
            return Some(self.leftmost(right));
        }
        let mut child = x;
        while let Some(p) = self.nodes[child]
            .parent
            .filter(|&p| self.nodes[p].right == Some(child))
        {
            child = p;
        }
        self.nodes[child]
            .parent
            .filter(|&p| self.nodes[p].left == Some(child))
    }
}

impl<F: Fn(&[u8], &[u8]) -> Ordering> GenericTable<F> {
    /// Inserts `data` and returns its id and whether it was new.
    ///
    /// If an equal element exists, its id is returned with `false` and the
    /// tree is not changed. A new element is splayed to the root.
    pub fn insert_element(&mut self, data: &[u8]) -> (ElementId, bool) {
        let mut attach: Option<(usize, bool)> = None;
        let mut cursor = self.root;
        while let Some(current) = cursor {
            let ordering = (self.compare)(&self.nodes[current].data, data);
            if ordering == Ordering::Equal {
                return (self.id(current), false);
            }
            let go_left = ordering == Ordering::Greater;
            attach = Some((current, go_left));
            cursor = if go_left {
                self.nodes[current].left
            } else {
                self.nodes[current].right
            };
        }

        let node = self.allocate(data);
        match attach {
            None => self.root = Some(node),
            Some((parent, true)) => self.set_left(parent, Some(node)),
            Some((parent, false)) => self.set_right(parent, Some(node)),
        }
        self.insertion_order.push(node);
        self.splay(node);
        (self.id(node), true)
    }

    /// Deletes the element equal to `data`. Returns `false` if there is none.
    pub fn delete_element(&mut self, data: &[u8]) -> bool {
        let Some(node) = self.find(data) else {
            return false;
        };
        self.unlink(node);
        self.insertion_order.retain(|&index| index != node);
        self.release(node);
        true
    }

    /// Looks up the element equal to `data` and splays it to the root.
    pub fn lookup_element(&mut self, data: &[u8]) -> Option<ElementId> {
        let node = self.find(data)?;
        self.splay(node);
        Some(self.id(node))
    }

    /// Advances the enumeration, splaying the new element to the root.
    ///
    /// `restart` starts from the smallest element. Otherwise the enumeration
    /// continues from the root, as in Wine. Returns `None` at the end.
    pub fn enumerate(&mut self, restart: bool) -> Option<ElementId> {
        let root = self.root?;
        let next = if restart {
            self.leftmost(root)
        } else {
            self.real_successor(root)?
        };
        self.splay(next);
        Some(self.id(next))
    }

    /// Finds the node equal to `data` without splaying.
    fn find(&self, data: &[u8]) -> Option<usize> {
        let mut cursor = self.root;
        while let Some(node) = cursor {
            cursor = match (self.compare)(&self.nodes[node].data, data) {
                Ordering::Equal => return Some(node),
                Ordering::Less => self.nodes[node].right,
                Ordering::Greater => self.nodes[node].left,
            };
        }
        None
    }

    /// Removes `x` from the tree. Its links are left in place for `release`.
    fn unlink(&mut self, x: usize) {
        let left = self.nodes[x].left;
        let right = self.nodes[x].right;
        let parent = self.nodes[x].parent;
        match (left, right) {
            (None, _) | (_, None) => {
                self.replace(x, left.or(right));
                if let Some(p) = parent {
                    self.splay(p);
                }
            }
            (Some(left_child), Some(right_child)) => {
                let pred = self.rightmost(left_child);
                let to_splay = match self.nodes[pred].parent {
                    Some(pred_parent) if pred_parent != x => {
                        let pred_left = self.nodes[pred].left;
                        self.replace(pred, pred_left);
                        self.set_left(pred, Some(left_child));
                        pred_parent
                    }
                    _ => pred,
                };
                self.replace(x, Some(pred));
                self.set_right(pred, Some(right_child));
                self.splay(to_splay);
            }
        }
    }
}
