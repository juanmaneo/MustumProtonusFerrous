//! Exception handling: the SEH <-> Rust panic bridge, and the pure parts of
//! `dlls/ntdll/exception.c`.
//!
//! Design (mirrors how `dlls/ntdll/exception.c` and `signal_x86_64.c` frame
//! Windows exceptions): on the Win32 side every thread has an
//! EXCEPTION_REGISTRATION_RECORD chain; on the MPF side the equivalent is a
//! `catch_unwind` boundary. `guard` runs a closure and converts a Rust panic
//! into an EXCEPTION_RECORD-shaped error code, so a panicking "DLL entry
//! point" can never unwind across the FFI edge into the loader.
//!
//! The rest of the module ports the logic of `exception.c` that depends only
//! on bytes and tables:
//!
//! - the extended context (`CONTEXT_EX` chunks and the XSAVE area): length,
//!   initialisation, locating features, the feature mask and copying between
//!   contexts ([`extended_context_length`], [`initialize_extended_context`],
//!   [`copy_context`] and the functions around them);
//! - exception-code labels from Wine's `debugstr_exception_code`, through
//!   [`exception_code_name`];
//! - the vectored exception handler lists and the unhandled-exception filter,
//!   through [`ExceptionDispatcher`].
//!
//! # Deviations from Wine
//!
//! - Buffers are assumed to be 64-byte aligned, so a buffer offset stands in
//!   for the address that C aligns. C aligns to 16 bytes on x86-64 and to 8
//!   bytes on i386; `true_alignment` is not modelled.
//! - A size that does not fit in 32 bits returns
//!   [`ContextError::IntegerOverflow`]. C wraps.
//! - Writes are not atomic. An initialise or copy that runs past the end of
//!   the buffer can leave it partly written.
//! - [`ContextError::OutOfBounds`] maps to `STATUS_ACCESS_VIOLATION`. Wine does
//!   not check bounds, so a read past the end faults; the status is an
//!   inference, not something the C code returns.
//! - [`locate_legacy_context`] returns a byte range, so the length is part of
//!   the range and not a separate output.
//! - The flags are passed to the locate and mask functions. C reads them from
//!   the context.
//! - Continue handlers are stored and can be removed, but they are never
//!   called. Locking and removal from inside a handler are not modelled.
//! - The XSTATE layout comes from an explicit [`XStateConfig`]. It replaces the
//!   CPU detection behind `RtlGetEnabledExtendedFeatures`.
//! - The standard-format size is the largest feature end. C takes the feature
//!   with the highest number. The two agree when feature offsets increase with
//!   the feature number, as they do on real CPUs.
//! - Handles are numbered per dispatcher, from 1. C returns pointers, so its
//!   handles are unique across the process.
//!
//! # Out of scope
//!
//! - Native SEH: `RaiseException`, `RtlRaiseException`,
//!   `KiUserExceptionDispatcher` and `NtContinue`. They need the kernel and the
//!   thread's stack.
//! - Calling continue handlers, and their locking.
//! - The debugger and the debug registers.
//! - `RtlCaptureStackBackTrace`, `RtlGetCallersAddress`, `IsBadStringPtr` and
//!   the TEB.
//! - CPU XState detection (`user_shared_data`, `RtlGetEnabledExtendedFeatures`).
//! - `RtlEncodePointer` and the assembly trampolines.
//! - The Win32 wrappers and `GetLastError` (`InitializeContext`,
//!   `GetXStateFeaturesMask`).
//! - `TRACE` logging, `_assert` and `__wine_spec_unimplemented_stub`.

use std::fmt;
use std::ops::Range;
use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::ntstatus::{
    NtStatus, STATUS_ACCESS_VIOLATION, STATUS_BUFFER_OVERFLOW, STATUS_INTEGER_OVERFLOW,
    STATUS_INVALID_PARAMETER, STATUS_NOT_SUPPORTED,
};

/// `EXCEPTION_ACCESS_VIOLATION`, the code of `STATUS_ACCESS_VIOLATION`.
pub const EXCEPTION_ACCESS_VIOLATION: u32 = 0xC000_0005;
/// `EXCEPTION_ILLEGAL_INSTRUCTION`, the code of `STATUS_ILLEGAL_INSTRUCTION`.
pub const EXCEPTION_ILLEGAL_INSTRUCTION: u32 = 0xC000_001D;
/// Marker code for a Rust panic crossing the boundary
/// (STATUS_FAIL_FAST_EXCEPTION territory; we keep it distinct).
pub const EXCEPTION_RUST_PANIC: u32 = 0xE000_0001;

/// Returns Wine's diagnostic name for a recognised exception code, or
/// `"unknown"` when Wine's `debugstr_exception_code()` has no label for it.
///
/// This is a diagnostic-only Rust helper, exposed for internal use and
/// integration testing. It mirrors the names and fallback in Wine 11.22's
/// `dlls/ntdll/exception.c`; it is not an ntdll entry point or a Windows ABI.
pub const fn exception_code_name(code: u32) -> &'static str {
    match code {
        0xC000_013A => "CONTROL_C_EXIT",
        0x4001_0005 => "DBG_CONTROL_C",
        0x4001_0006 => "DBG_PRINTEXCEPTION_C",
        0x4001_000A => "DBG_PRINTEXCEPTION_WIDE_C",
        EXCEPTION_ACCESS_VIOLATION => "EXCEPTION_ACCESS_VIOLATION",
        0xC000_008C => "EXCEPTION_ARRAY_BOUNDS_EXCEEDED",
        0x8000_0003 => "EXCEPTION_BREAKPOINT",
        0x8000_0002 => "EXCEPTION_DATATYPE_MISALIGNMENT",
        0xC000_008D => "EXCEPTION_FLT_DENORMAL_OPERAND",
        0xC000_008E => "EXCEPTION_FLT_DIVIDE_BY_ZERO",
        0xC000_008F => "EXCEPTION_FLT_INEXACT_RESULT",
        0xC000_0090 => "EXCEPTION_FLT_INVALID_OPERATION",
        0xC000_0091 => "EXCEPTION_FLT_OVERFLOW",
        0xC000_0092 => "EXCEPTION_FLT_STACK_CHECK",
        0xC000_0093 => "EXCEPTION_FLT_UNDERFLOW",
        0x8000_0001 => "EXCEPTION_GUARD_PAGE",
        EXCEPTION_ILLEGAL_INSTRUCTION => "EXCEPTION_ILLEGAL_INSTRUCTION",
        0xC000_0006 => "EXCEPTION_IN_PAGE_ERROR",
        0xC000_0094 => "EXCEPTION_INT_DIVIDE_BY_ZERO",
        0xC000_0095 => "EXCEPTION_INT_OVERFLOW",
        0xC000_0026 => "EXCEPTION_INVALID_DISPOSITION",
        0xC000_0008 => "EXCEPTION_INVALID_HANDLE",
        0xC000_0025 => "EXCEPTION_NONCONTINUABLE_EXCEPTION",
        0xC000_0096 => "EXCEPTION_PRIV_INSTRUCTION",
        0x8000_0004 => "EXCEPTION_SINGLE_STEP",
        0xC000_00FD => "EXCEPTION_STACK_OVERFLOW",
        0x8000_0101 => "EXCEPTION_WINE_ASSERTION",
        0xE06D_7363 => "EXCEPTION_WINE_CXX_EXCEPTION",
        0x406D_1388 => "EXCEPTION_WINE_NAME_THREAD",
        0x8000_0100 => "EXCEPTION_WINE_STUB",
        0x0000_06BA => "RPC_S_SERVER_UNAVAILABLE",
        _ => "unknown",
    }
}

// `u32 -> usize` and `i32 -> isize` must be lossless for the `as` casts in
// `widen` and `resolve`. Both hold on every target this crate builds for.
const _: () = assert!(usize::BITS >= 32);
const _: () = assert!(isize::BITS >= 32);

/// `CONTEXT_AMD64`: the architecture bit of `ContextFlags`.
const CONTEXT_AMD64: u32 = 0x0010_0000;
/// `CONTEXT_i386`: the architecture bit of `ContextFlags`.
const CONTEXT_I386: u32 = 0x0001_0000;
const ARCH_MASK: u32 = CONTEXT_AMD64 | CONTEXT_I386;
/// `CONTEXT_XSTATE`: the context carries an XSAVE area.
const CONTEXT_XSTATE: u32 = 0x40;
/// `CONTEXT_EXTENDED_REGISTERS`: the legacy part is the whole i386 context.
const CONTEXT_EXTENDED_REGISTERS: u32 = 0x20;
const CONTEXT_AMD64_ALL: u32 = CONTEXT_AMD64 | 0x1f;
const CONTEXT_I386_ALL: u32 = CONTEXT_I386 | 0x3f;
/// Bits 27, 28, 30 and 31, which C sets in every architecture's supported mask.
const CONTEXT_RESERVED_SUPPORTED: u32 = 0xd800_0000;

/// Three `{i32 offset, u32 length}` chunks: `All`, `Legacy` and `XState`.
const CONTEXT_EX_CHUNKS_SIZE: u16 = 24;
const XSAVE_HEADER_SIZE: u16 = 64;
/// `sizeof(XSAVE_FORMAT)`: the legacy FP/SSE save area before feature 2.
const XSAVE_FORMAT_SIZE: u32 = 512;
const XSTATE_ALIGN: u16 = 64;
/// Lowest standard-format offset of an extended feature: the legacy save area
/// plus the XSAVE header.
const XSTATE_MIN_FEATURE_OFFSET: u32 = XSAVE_FORMAT_SIZE + 64;
/// Features 0 and 1 are the legacy x87 and SSE state, which the legacy context
/// already holds.
const FIRST_EXTENDED_FEATURE: usize = 2;
/// Bit 63 of the XSAVE compaction mask marks the compacted format.
const COMPACTED_BIT: u64 = 1 << 63;
/// C writes this `XState.Offset` when `CONTEXT_XSTATE` is absent.
const NO_XSTATE_OFFSET: i32 = 25;

/// Failure of an extended-context call. [`ContextError::status`] gives the
/// NTSTATUS that Wine returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ContextError {
    /// `STATUS_INVALID_PARAMETER`: the flags name no architecture, set a bit
    /// that the architecture does not support, or name two architectures.
    InvalidParameter,
    /// `STATUS_NOT_SUPPORTED`: an XSTATE context was asked for, but the
    /// configuration enables no features.
    NotSupported,
    /// `STATUS_BUFFER_OVERFLOW`: the destination's XState area is shorter than
    /// the XSAVE header, or the copy would add XState to a destination that has
    /// none.
    BufferOverflow,
    /// `STATUS_INTEGER_OVERFLOW`: a computed size does not fit in 32 bits.
    IntegerOverflow,
    /// `STATUS_ACCESS_VIOLATION`: a read or write falls outside the buffer, or
    /// an offset points before its start.
    OutOfBounds,
    /// `STATUS_INVALID_PARAMETER`: an enabled feature starts below offset 576,
    /// inside the legacy save area and the XSAVE header.
    InvalidXState {
        /// The index of the feature in the configuration.
        feature: usize,
    },
}

impl ContextError {
    /// Returns the NTSTATUS code for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidParameter | Self::InvalidXState { .. } => STATUS_INVALID_PARAMETER,
            Self::NotSupported => STATUS_NOT_SUPPORTED,
            Self::BufferOverflow => STATUS_BUFFER_OVERFLOW,
            Self::IntegerOverflow => STATUS_INTEGER_OVERFLOW,
            Self::OutOfBounds => STATUS_ACCESS_VIOLATION,
        }
    }
}

impl fmt::Display for ContextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter => f.write_str("invalid context flags"),
            Self::NotSupported => f.write_str("extended features are not enabled"),
            Self::BufferOverflow => f.write_str("destination XState area is too small"),
            Self::IntegerOverflow => f.write_str("context size does not fit in 32 bits"),
            Self::OutOfBounds => f.write_str("context access is outside the buffer"),
            Self::InvalidXState { feature } => {
                write!(
                    f,
                    "enabled XState feature {feature} starts below offset 576"
                )
            }
        }
    }
}

impl std::error::Error for ContextError {}

/// A `{offset, length}` pair of a `CONTEXT_EX` block. The offset is relative
/// to the start of the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextChunk {
    /// Offset of the chunk from the start of the `CONTEXT_EX` block.
    pub offset: i32,
    /// Length of the chunk in bytes.
    pub length: u32,
}

/// The three chunks of a `CONTEXT_EX` block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextEx {
    /// The whole context, as `CONTEXT_EX.All`.
    pub all: ContextChunk,
    /// The legacy context, as `CONTEXT_EX.Legacy`.
    pub legacy: ContextChunk,
    /// The XSAVE area, as `CONTEXT_EX.XState`.
    pub xstate: ContextChunk,
}

/// How XSAVE stores the extended features.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XStateLayout {
    /// Each feature sits at its fixed standard-format offset.
    Standard,
    /// Features are packed in order, and the compaction mask is recorded.
    Compacted,
}

/// Offset and size of one XSAVE feature in the standard format.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct XStateFeature {
    /// Offset from the start of the XSAVE area, as C's `XSTATE` gives it.
    pub offset: u32,
    /// Size of the feature in bytes.
    pub size: u32,
}

/// The XSTATE configuration that `RtlGetEnabledExtendedFeatures` and
/// `user_shared_data` provide in Wine. A caller builds it instead of reading
/// the CPU.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XStateConfig {
    enabled: u64,
    layout: XStateLayout,
    aligned: u64,
    features: [XStateFeature; 64],
}

impl XStateConfig {
    /// Builds a configuration. `enabled` is the bit mask of features the CPU
    /// supports, `aligned` is the mask of features that start on a 64-byte
    /// boundary in the compacted layout, and `features` holds the offset and
    /// size of each feature.
    ///
    /// # Errors
    ///
    /// Returns [`ContextError::InvalidXState`] for the first enabled feature
    /// (index 2 or higher) whose offset is below 576.
    pub fn new(
        enabled: u64,
        layout: XStateLayout,
        aligned: u64,
        features: [XStateFeature; 64],
    ) -> Result<Self, ContextError> {
        for (index, feature) in features.iter().enumerate().skip(FIRST_EXTENDED_FEATURE) {
            if (enabled & bit(index)) != 0 && feature.offset < XSTATE_MIN_FEATURE_OFFSET {
                return Err(ContextError::InvalidXState { feature: index });
            }
        }
        Ok(Self {
            enabled,
            layout,
            aligned,
            features,
        })
    }
}

/// The per-architecture constants of `arch_context_parameters` in `exception.c`.
struct Arch {
    flag: u32,
    supported: u32,
    context_size: u16,
    legacy_size: u16,
    ex_size: u16,
    alignment: u16,
    flags_offset: u16,
    copy_ranges: &'static [CopyRange],
}

impl Arch {
    /// Offset of the XSAVE area from the start of the `CONTEXT_EX` block. C
    /// computes `xs = (c_ex + ex_size + 63) & ~63`.
    fn xstate_offset(&self) -> u16 {
        ((self.context_size + self.ex_size + (XSTATE_ALIGN - 1)) & !(XSTATE_ALIGN - 1))
            - self.context_size
    }
}

/// A `{start, flag}` row of `copy_ranges_*` in `exception.c`. A range is copied
/// when `flag` is set in the copied flags. The last row starts at the end of
/// the context and has no flag.
struct CopyRange {
    start: u16,
    flag: u32,
}

const AMD64_COPY_RANGES: &[CopyRange] = &[
    CopyRange {
        start: 0x38,
        flag: 0x1,
    },
    CopyRange {
        start: 0x3a,
        flag: 0x4,
    },
    CopyRange {
        start: 0x42,
        flag: 0x1,
    },
    CopyRange {
        start: 0x48,
        flag: 0x10,
    },
    CopyRange {
        start: 0x78,
        flag: 0x2,
    },
    CopyRange {
        start: 0x98,
        flag: 0x1,
    },
    CopyRange {
        start: 0xa0,
        flag: 0x2,
    },
    CopyRange {
        start: 0xf8,
        flag: 0x1,
    },
    CopyRange {
        start: 0x100,
        flag: 0x8,
    },
    CopyRange {
        start: 0x2a0,
        flag: 0,
    },
    CopyRange {
        start: 0x4b0,
        flag: 0x10,
    },
    CopyRange {
        start: 0x4d0,
        flag: 0,
    },
];

const I386_COPY_RANGES: &[CopyRange] = &[
    CopyRange {
        start: 0x4,
        flag: 0x10,
    },
    CopyRange {
        start: 0x1c,
        flag: 0x8,
    },
    CopyRange {
        start: 0x8c,
        flag: 0x4,
    },
    CopyRange {
        start: 0x9c,
        flag: 0x2,
    },
    CopyRange {
        start: 0xb4,
        flag: 0x1,
    },
    CopyRange {
        start: 0xcc,
        flag: 0x20,
    },
    CopyRange {
        start: 0x1ec,
        flag: 0,
    },
    CopyRange {
        start: 0x2cc,
        flag: 0,
    },
];

static ARCHES: [Arch; 2] = [
    Arch {
        flag: CONTEXT_AMD64,
        supported: CONTEXT_RESERVED_SUPPORTED
            | CONTEXT_AMD64_ALL
            | (CONTEXT_AMD64 | CONTEXT_XSTATE),
        context_size: 0x4d0,
        legacy_size: 0x4d0,
        ex_size: 0x20,
        alignment: 7,
        flags_offset: 0x30,
        copy_ranges: AMD64_COPY_RANGES,
    },
    Arch {
        flag: CONTEXT_I386,
        supported: CONTEXT_RESERVED_SUPPORTED | CONTEXT_I386_ALL | (CONTEXT_I386 | CONTEXT_XSTATE),
        context_size: 0x2cc,
        legacy_size: 0xcc,
        ex_size: 0x18,
        alignment: 3,
        flags_offset: 0,
        copy_ranges: I386_COPY_RANGES,
    },
];

/// `context_get_parameters` for the length, init and locate paths: the first
/// architecture whose bit is set, which must support every bit of `flags`.
fn arch_for_flags(flags: u32) -> Result<&'static Arch, ContextError> {
    let arch = ARCHES
        .iter()
        .find(|arch| (flags & arch.flag) != 0)
        .ok_or(ContextError::InvalidParameter)?;
    if (flags & !arch.supported) != 0 {
        return Err(ContextError::InvalidParameter);
    }
    Ok(arch)
}

/// The copy path's architecture check: exactly one architecture bit must be
/// set. `RtlCopyContext` does not accept both at once.
fn arch_for_copy(flags: u32) -> Result<&'static Arch, ContextError> {
    ARCHES
        .iter()
        .find(|arch| (flags & ARCH_MASK) == arch.flag)
        .ok_or(ContextError::InvalidParameter)
}

// Widens a `u32` size or offset. The const assertions above make this lossless.
fn widen(value: u32) -> usize {
    value as usize
}

fn bit(index: usize) -> u64 {
    1_u64 << index
}

/// Resolves an offset from `base`, which is how C adds a signed chunk offset to
/// a pointer.
fn resolve(base: usize, offset: i32) -> Result<usize, ContextError> {
    base.checked_add_signed(offset as isize)
        .ok_or(ContextError::OutOfBounds)
}

/// The range `start..start + len`, or [`ContextError::OutOfBounds`] if it does
/// not lie inside `buf`. A sum that overflows saturates and then fails the same
/// check.
fn checked_range(buf: &[u8], start: usize, len: usize) -> Result<Range<usize>, ContextError> {
    let end = start.saturating_add(len);
    if end > buf.len() {
        return Err(ContextError::OutOfBounds);
    }
    Ok(start..end)
}

fn window(buf: &[u8], start: usize, len: usize) -> Result<&[u8], ContextError> {
    Ok(&buf[checked_range(buf, start, len)?])
}

fn window_mut(buf: &mut [u8], start: usize, len: usize) -> Result<&mut [u8], ContextError> {
    let range = checked_range(buf, start, len)?;
    Ok(&mut buf[range])
}

/// Copies `src` into the front of `dst` up to the shorter length. Callers pass
/// a window they have already sized, so nothing is truncated.
fn copy_prefix(dst: &mut [u8], src: &[u8]) {
    for (slot, byte) in dst.iter_mut().zip(src) {
        *slot = *byte;
    }
}

fn read_array<const N: usize>(buf: &[u8], at: usize) -> Result<[u8; N], ContextError> {
    let mut out = [0_u8; N];
    copy_prefix(&mut out, window(buf, at, N)?);
    Ok(out)
}

fn read_u32(buf: &[u8], at: usize) -> Result<u32, ContextError> {
    Ok(u32::from_le_bytes(read_array(buf, at)?))
}

fn read_i32(buf: &[u8], at: usize) -> Result<i32, ContextError> {
    Ok(i32::from_le_bytes(read_array(buf, at)?))
}

fn read_u64(buf: &[u8], at: usize) -> Result<u64, ContextError> {
    Ok(u64::from_le_bytes(read_array(buf, at)?))
}

fn write_bytes(buf: &mut [u8], at: usize, bytes: &[u8]) -> Result<(), ContextError> {
    copy_prefix(window_mut(buf, at, bytes.len())?, bytes);
    Ok(())
}

fn copy_span(
    dst: &mut [u8],
    dst_at: usize,
    src: &[u8],
    src_at: usize,
    len: usize,
) -> Result<(), ContextError> {
    write_bytes(dst, dst_at, window(src, src_at, len)?)
}

fn to_u32(value: usize) -> Result<u32, ContextError> {
    u32::try_from(value).map_err(|_| ContextError::IntegerOverflow)
}

fn read_chunk(buf: &[u8], at: usize) -> Result<ContextChunk, ContextError> {
    Ok(ContextChunk {
        offset: read_i32(buf, at)?,
        length: read_u32(buf, at + 4)?,
    })
}

fn read_ex(buf: &[u8], arch: &Arch) -> Result<ContextEx, ContextError> {
    let base = usize::from(arch.context_size);
    Ok(ContextEx {
        all: read_chunk(buf, base)?,
        legacy: read_chunk(buf, base + 8)?,
        xstate: read_chunk(buf, base + 16)?,
    })
}

fn ex_bytes(chunks: [ContextChunk; 3]) -> Vec<u8> {
    chunks
        .iter()
        .flat_map(|chunk| {
            chunk
                .offset
                .to_le_bytes()
                .into_iter()
                .chain(chunk.length.to_le_bytes())
        })
        .collect()
}

/// The two words of an XSAVE header: the feature mask and the compaction mask.
fn header_words(mask: u64, compaction: u64) -> Vec<u8> {
    mask.to_le_bytes()
        .into_iter()
        .chain(compaction.to_le_bytes())
        .collect()
}

/// Writes the flags word and the three chunks of the `CONTEXT_EX` block.
fn write_context(
    buf: &mut [u8],
    arch: &Arch,
    flags: u32,
    chunks: [ContextChunk; 3],
) -> Result<(), ContextError> {
    write_bytes(buf, usize::from(arch.flags_offset), &flags.to_le_bytes())?;
    write_bytes(buf, usize::from(arch.context_size), &ex_bytes(chunks))
}

/// The standard-format offset of a feature, relative to the XSAVE area.
fn standard_offset(feature: &XStateFeature) -> usize {
    // `XStateConfig::new` rejects enabled features below the minimum offset, and
    // callers only reach this for enabled features, so the saturation never
    // changes a valid value.
    widen(feature.offset.saturating_sub(XSAVE_FORMAT_SIZE))
}

/// `next_compacted_xstate_offset`: moves past feature `index` if the compaction
/// mask has it, then rounds up to 64 if the feature is marked aligned.
fn next_compacted(
    off: usize,
    compaction: u64,
    index: usize,
    feature: &XStateFeature,
    aligned: u64,
) -> usize {
    let grown = if (compaction & bit(index)) != 0 {
        off + widen(feature.size)
    } else {
        off
    };
    if (aligned & (bit(index) << 1)) != 0 {
        grown.next_multiple_of(usize::from(XSTATE_ALIGN))
    } else {
        grown
    }
}

/// The offset of feature `feature_index` in the compacted layout.
fn compacted_offset(compaction: u64, config: &XStateConfig, feature_index: usize) -> usize {
    config
        .features
        .iter()
        .enumerate()
        .skip(FIRST_EXTENDED_FEATURE)
        .take_while(|(index, _)| *index < feature_index)
        .fold(usize::from(XSAVE_HEADER_SIZE), |off, (index, feature)| {
            next_compacted(off, compaction, index, feature, config.aligned)
        })
}

/// `xstate_get_size`: the standard-format size needed for `mask`. An empty mask
/// needs only the XSAVE header.
fn standard_size(mask: u64, config: &XStateConfig) -> usize {
    match config
        .features
        .iter()
        .enumerate()
        .skip(FIRST_EXTENDED_FEATURE)
        .rev()
        .find(|(index, _)| (mask & bit(*index)) != 0)
    {
        Some((_, feature)) => standard_offset(feature) + widen(feature.size),
        None => usize::from(XSAVE_HEADER_SIZE),
    }
}

/// `xstate_get_compacted_size`: the compacted size needed for `mask`. The
/// largest end of the enabled features is the size, as C's last feature gives.
fn compacted_size(mask: u64, config: &XStateConfig) -> usize {
    let compaction = COMPACTED_BIT | mask;
    config
        .features
        .iter()
        .enumerate()
        .skip(FIRST_EXTENDED_FEATURE)
        .filter(|(index, _)| (mask & bit(*index)) != 0)
        .fold(usize::from(XSAVE_HEADER_SIZE), |end, (index, feature)| {
            end.max(compacted_offset(compaction, config, index) + widen(feature.size))
        })
}

/// The XSAVE area size for `mask`, in the layout that `config` selects. The
/// caller passes a mask that is already limited to the enabled features.
fn save_area_len(mask: u64, config: &XStateConfig) -> usize {
    if config.layout == XStateLayout::Compacted {
        compacted_size(mask, config)
    } else {
        standard_size(mask, config)
    }
}

/// `RtlGetExtendedContextLength2`. Without `CONTEXT_XSTATE` the length is fixed.
/// With it, the length also covers the features in `compaction_mask` that the
/// configuration enables.
///
/// # Errors
///
/// - [`ContextError::InvalidParameter`] if the flags name no architecture or
///   set an unsupported bit.
/// - [`ContextError::NotSupported`] if `CONTEXT_XSTATE` is set and no feature is
///   enabled.
/// - [`ContextError::IntegerOverflow`] if the length does not fit in 32 bits.
pub fn extended_context_length(
    flags: u32,
    compaction_mask: u64,
    config: &XStateConfig,
) -> Result<u32, ContextError> {
    let arch = arch_for_flags(flags)?;
    if (flags & CONTEXT_XSTATE) == 0 {
        return Ok(u32::from(arch.context_size)
            + u32::from(arch.ex_size)
            + u32::from(arch.alignment));
    }
    if config.enabled == 0 {
        return Err(ContextError::NotSupported);
    }
    // Bits 0 and 1 are the legacy features, which the legacy context already holds.
    let mask = compaction_mask & config.enabled & !3;
    let total = usize::from(arch.context_size)
        + usize::from(arch.ex_size)
        + (usize::from(XSTATE_ALIGN) - 1)
        + save_area_len(mask, config);
    to_u32(total)
}

/// `RtlInitializeExtendedContext2`. Writes the flags word and the `CONTEXT_EX`
/// block at the start of `buf`. With `CONTEXT_XSTATE`, it also zeroes the XSAVE
/// area and writes its header.
///
/// `buf` must be 64-byte aligned for the offsets to match C. See the module
/// documentation.
///
/// # Errors
///
/// - [`ContextError::InvalidParameter`] for bad flags.
/// - [`ContextError::NotSupported`] if `CONTEXT_XSTATE` is set and no feature is
///   enabled. Nothing is written.
/// - [`ContextError::IntegerOverflow`] if a size does not fit in 32 bits.
///   Nothing is written.
/// - [`ContextError::OutOfBounds`] if `buf` is too short. Parts before the
///   failing write may already be written.
pub fn initialize_extended_context(
    buf: &mut [u8],
    flags: u32,
    compaction_mask: u64,
    config: &XStateConfig,
) -> Result<(), ContextError> {
    let arch = arch_for_flags(flags)?;
    let ctx = usize::from(arch.context_size);
    let legacy_size = if (flags & CONTEXT_EXTENDED_REGISTERS) != 0 {
        arch.context_size
    } else {
        arch.legacy_size
    };
    let legacy = ContextChunk {
        offset: -i32::from(arch.context_size),
        length: u32::from(legacy_size),
    };
    if (flags & CONTEXT_XSTATE) == 0 {
        let plain_all = ContextChunk {
            offset: legacy.offset,
            length: u32::from(arch.context_size) + u32::from(CONTEXT_EX_CHUNKS_SIZE),
        };
        let no_xstate = ContextChunk {
            offset: NO_XSTATE_OFFSET,
            length: 0,
        };
        return write_context(buf, arch, flags, [plain_all, legacy, no_xstate]);
    }
    if config.enabled == 0 {
        return Err(ContextError::NotSupported);
    }
    let mask = compaction_mask & config.enabled;
    let compacted = config.layout == XStateLayout::Compacted;
    let save_len = save_area_len(mask, config);
    let xs = arch.xstate_offset();
    let xstate_len = to_u32(save_len)?;
    let all = ContextChunk {
        offset: legacy.offset,
        length: to_u32(ctx + usize::from(xs) + save_len)?,
    };
    let xstate = ContextChunk {
        offset: i32::from(xs),
        length: xstate_len,
    };
    write_context(buf, arch, flags, [all, legacy, xstate])?;
    let save = window_mut(buf, ctx + usize::from(xs), save_len)?;
    save.fill(0);
    let compaction = if compacted { COMPACTED_BIT | mask } else { 0 };
    copy_prefix(save, &header_words(0, compaction));
    Ok(())
}

/// Reads the `CONTEXT_EX` block that follows the context in `buf`.
///
/// # Errors
///
/// - [`ContextError::InvalidParameter`] for bad flags.
/// - [`ContextError::OutOfBounds`] if the block does not fit in `buf`.
pub fn read_context_ex(buf: &[u8], flags: u32) -> Result<ContextEx, ContextError> {
    read_ex(buf, arch_for_flags(flags)?)
}

/// `RtlLocateLegacyContext`. Returns the byte range of the legacy context in
/// `buf`.
///
/// # Errors
///
/// - [`ContextError::InvalidParameter`] for bad flags.
/// - [`ContextError::OutOfBounds`] if the block or the legacy range falls
///   outside `buf`.
pub fn locate_legacy_context(buf: &[u8], flags: u32) -> Result<Range<usize>, ContextError> {
    let arch = arch_for_flags(flags)?;
    let ex = read_ex(buf, arch)?;
    let start = resolve(usize::from(arch.context_size), ex.legacy.offset)?;
    checked_range(buf, start, widen(ex.legacy.length))
}

/// `RtlLocateExtendedFeature2`. Returns the byte range of feature `id` in `buf`,
/// or `None` if the feature is not present in this context.
///
/// Features 0 and 1 are never located, and neither is any feature the
/// configuration does not know. A feature is absent when the context's
/// feature mask (standard layout) or compaction mask (compacted layout) does not
/// have it, or when the XState length does not cover it.
///
/// # Errors
///
/// - [`ContextError::InvalidParameter`] for bad flags.
/// - [`ContextError::OutOfBounds`] if the block, the XSAVE header or the
///   feature falls outside `buf`.
pub fn locate_extended_feature(
    buf: &[u8],
    flags: u32,
    id: u32,
    config: &XStateConfig,
) -> Result<Option<Range<usize>>, ContextError> {
    let arch = arch_for_flags(flags)?;
    let index = widen(id);
    if index < FIRST_EXTENDED_FEATURE {
        return Ok(None);
    }
    let Some(feature) = config.features.get(index) else {
        return Ok(None);
    };
    let ex = read_ex(buf, arch)?;
    let xs = resolve(usize::from(arch.context_size), ex.xstate.offset)?;
    let offset = if config.layout == XStateLayout::Compacted {
        let compaction = read_u64(buf, xs + 8)?;
        if (compaction & bit(index)) == 0 {
            return Ok(None);
        }
        compacted_offset(compaction, config, index)
    } else {
        if (config.enabled & bit(index)) == 0 {
            return Ok(None);
        }
        standard_offset(feature)
    };
    let size = widen(feature.size);
    if widen(ex.xstate.length) < offset + size {
        return Ok(None);
    }
    checked_range(buf, xs + offset, size).map(Some)
}

/// `RtlSetExtendedFeaturesMask`. Stores `mask`, limited to the enabled features
/// and with the two legacy bits cleared, in the XSAVE header of `buf`.
///
/// # Errors
///
/// - [`ContextError::InvalidParameter`] for bad flags.
/// - [`ContextError::OutOfBounds`] if the header falls outside `buf`.
pub fn set_extended_features_mask(
    buf: &mut [u8],
    flags: u32,
    mask: u64,
    config: &XStateConfig,
) -> Result<(), ContextError> {
    let arch = arch_for_flags(flags)?;
    let ex = read_ex(buf, arch)?;
    let xs = resolve(usize::from(arch.context_size), ex.xstate.offset)?;
    write_bytes(buf, xs, &(mask & config.enabled & !3).to_le_bytes())
}

/// `RtlGetExtendedFeaturesMask`. Returns the feature mask in the XSAVE header of
/// `buf`, with the two legacy bits cleared.
///
/// # Errors
///
/// - [`ContextError::InvalidParameter`] for bad flags.
/// - [`ContextError::OutOfBounds`] if the header falls outside `buf`.
pub fn extended_features_mask(buf: &[u8], flags: u32) -> Result<u64, ContextError> {
    let arch = arch_for_flags(flags)?;
    let ex = read_ex(buf, arch)?;
    let xs = resolve(usize::from(arch.context_size), ex.xstate.offset)?;
    Ok(read_u64(buf, xs)? & !3)
}

/// `context_copy_ranges`. Copies the legacy bytes of each range whose flag is in
/// `flags`, and ORs `flags` into the flags word of the destination. The
/// destination and source bases are the starts of their legacy contexts.
fn copy_ranges(
    dst: &mut [u8],
    dst_base: usize,
    src: &[u8],
    src_base: usize,
    flags: u32,
    arch: &Arch,
) -> Result<(), ContextError> {
    let flags_at = dst_base + usize::from(arch.flags_offset);
    let old = read_u32(dst, flags_at)?;
    write_bytes(dst, flags_at, &(old | flags).to_le_bytes())?;
    let mut open: Option<usize> = None;
    for range in arch.copy_ranges {
        let start = usize::from(range.start);
        if (range.flag & flags) != 0 {
            if open.is_none() {
                open = Some(start);
            }
        } else if let Some(section) = open.take() {
            copy_span(
                dst,
                dst_base + section,
                src,
                src_base + section,
                start - section,
            )?;
        }
    }
    Ok(())
}

/// `RtlCopyExtendedContext`, for `flags` that include `CONTEXT_XSTATE`. The
/// caller has checked that the configuration enables features.
fn copy_extended_context(
    dst: &mut [u8],
    flags: u32,
    src: &[u8],
    config: &XStateConfig,
) -> Result<(), ContextError> {
    let arch = arch_for_flags(flags)?;
    let ctx = usize::from(arch.context_size);
    let dst_ex = read_ex(dst, arch)?;
    let src_ex = read_ex(src, arch)?;
    let dst_legacy = resolve(ctx, dst_ex.legacy.offset)?;
    let src_legacy = resolve(ctx, src_ex.legacy.offset)?;
    copy_ranges(dst, dst_legacy, src, src_legacy, flags, arch)?;
    if dst_ex.xstate.length < u32::from(XSAVE_HEADER_SIZE) {
        return Err(ContextError::BufferOverflow);
    }
    let dst_xs = resolve(ctx, dst_ex.xstate.offset)?;
    let src_xs = resolve(ctx, src_ex.xstate.offset)?;
    let feature_mask = read_u64(src, src_xs)? & !3 & config.enabled;
    let compacted = config.layout == XStateLayout::Compacted;
    let compaction = if compacted {
        COMPACTED_BIT | (read_u64(src, src_xs + 8)? & config.enabled)
    } else {
        0
    };
    let header = window_mut(dst, dst_xs, usize::from(XSAVE_HEADER_SIZE))?;
    header.fill(0);
    copy_prefix(header, &header_words(feature_mask, compaction));
    let mut off = usize::from(XSAVE_HEADER_SIZE);
    for (index, feature) in config
        .features
        .iter()
        .enumerate()
        .skip(FIRST_EXTENDED_FEATURE)
    {
        if (feature_mask & bit(index)) != 0 {
            let at = if compacted {
                off
            } else {
                standard_offset(feature)
            };
            let size = widen(feature.size);
            let end = at + size;
            if widen(src_ex.xstate.length) < end || widen(dst_ex.xstate.length) < end {
                return Ok(());
            }
            copy_span(dst, dst_xs + at, src, src_xs + at, size)?;
        }
        if compacted {
            off = next_compacted(off, compaction, index, feature, config.aligned);
        }
    }
    Ok(())
}

/// `RtlCopyContext`. Copies the parts of `src` that `flags` selects into `dst`.
/// Both must be the same architecture, and `dst` must already have room for the
/// XSAVE area if `flags` selects it.
///
/// # Errors
///
/// - [`ContextError::NotSupported`] if `CONTEXT_XSTATE` is set and no feature is
///   enabled.
/// - [`ContextError::InvalidParameter`] if the flags name no single architecture,
///   if either buffer's architecture bits disagree with `flags`, or if a copied
///   flag is unsupported.
/// - [`ContextError::BufferOverflow`] if the copy adds XState to a destination
///   without it, or the destination's XState area is shorter than the header.
/// - [`ContextError::OutOfBounds`] if a read or write falls outside a buffer.
pub fn copy_context(
    dst: &mut [u8],
    flags: u32,
    src: &[u8],
    config: &XStateConfig,
) -> Result<(), ContextError> {
    if (flags & CONTEXT_XSTATE) != 0 && config.enabled == 0 {
        return Err(ContextError::NotSupported);
    }
    let arch = arch_for_copy(flags)?;
    let flags_at = usize::from(arch.flags_offset);
    let dst_flags = read_u32(dst, flags_at)?;
    let src_flags = read_u32(src, flags_at)?;
    if (dst_flags & ARCH_MASK) != arch.flag || (src_flags & ARCH_MASK) != arch.flag {
        return Err(ContextError::InvalidParameter);
    }
    let copied = flags & src_flags;
    if (copied & !dst_flags & CONTEXT_XSTATE) != 0 {
        return Err(ContextError::BufferOverflow);
    }
    if (copied & CONTEXT_XSTATE) != 0 {
        return copy_extended_context(dst, copied, src, config);
    }
    let copied_arch = arch_for_flags(copied)?;
    copy_ranges(dst, 0, src, 0, copied, copied_arch)
}

/// The handler that a vectored exception handler returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerResult {
    /// `EXCEPTION_CONTINUE_SEARCH`: pass the exception to the next handler.
    ContinueSearch,
    /// `EXCEPTION_CONTINUE_EXECUTION`: resume the faulting code. The chain stops.
    ContinueExecution,
    /// `EXCEPTION_EXECUTE_HANDLER`: this handler handles the exception.
    ExecuteHandler,
}

/// Where a vectored handler is inserted in its list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerOrder {
    /// At the head of the list, so it runs before the handlers already there.
    First,
    /// At the tail of the list, so it runs after the handlers already there.
    Last,
}

/// An opaque handle to a vectored handler, returned by
/// [`ExceptionDispatcher::add_vectored_handler`] and its continue variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VectoredHandle(u64);

/// What happens to an exception that no vectored handler handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnhandledOutcome {
    /// No filter is set, or the filter returned `ContinueSearch`. The exception
    /// goes to the next level.
    ContinueSearch,
    /// The filter returned `ContinueExecution`. The faulting code resumes.
    ContinueExecution,
    /// The filter returned `ExecuteHandler`. The process terminates with `code`.
    Terminate {
        /// The exception code that caused the termination.
        code: u32,
    },
}

type Handler = Box<dyn FnMut(&Exception) -> HandlerResult>;

type ContinueHandler = Box<dyn FnMut(&Exception)>;

/// The vectored exception handler lists, the continue handler list and the
/// unhandled-exception filter of one process. This is the model of the
/// `RtlAddVectoredExceptionHandler` family.
///
/// Handlers run in the order that [`HandlerOrder`] and insertion give: `First`
/// handlers newest first, then `Last` handlers oldest first.
pub struct ExceptionDispatcher {
    /// Newest last. Iterating in reverse gives the chain order.
    first: Vec<(VectoredHandle, Handler)>,
    /// Oldest first.
    last: Vec<(VectoredHandle, Handler)>,
    continue_handlers: Vec<(VectoredHandle, ContinueHandler)>,
    next_handle: u64,
    unhandled_filter: Option<Handler>,
}

impl ExceptionDispatcher {
    /// Creates a dispatcher with no handlers and no filter.
    pub fn new() -> Self {
        Self {
            first: Vec::new(),
            last: Vec::new(),
            continue_handlers: Vec::new(),
            next_handle: 0,
            unhandled_filter: None,
        }
    }

    fn allocate(&mut self) -> VectoredHandle {
        self.next_handle = self.next_handle.wrapping_add(1);
        VectoredHandle(self.next_handle)
    }

    /// `RtlAddVectoredExceptionHandler`. Adds `handler` at `order` and returns
    /// its handle.
    #[must_use]
    pub fn add_vectored_handler<F>(&mut self, order: HandlerOrder, handler: F) -> VectoredHandle
    where
        F: FnMut(&Exception) -> HandlerResult + 'static,
    {
        let handle = self.allocate();
        let entry: (VectoredHandle, Handler) = (handle, Box::new(handler));
        match order {
            HandlerOrder::First => self.first.push(entry),
            HandlerOrder::Last => self.last.push(entry),
        }
        handle
    }

    /// `RtlAddVectoredContinueHandler`. Adds `handler` to the continue list and
    /// returns its handle. The handler is stored but never called.
    #[must_use]
    pub fn add_vectored_continue_handler<F>(&mut self, handler: F) -> VectoredHandle
    where
        F: FnMut(&Exception) + 'static,
    {
        let handle = self.allocate();
        self.continue_handlers.push((handle, Box::new(handler)));
        handle
    }

    /// `RtlRemoveVectoredExceptionHandler`. Removes a handler from the `First`
    /// or `Last` list. Returns `false` if `handle` is not in either list.
    pub fn remove_vectored_handler(&mut self, handle: VectoredHandle) -> bool {
        remove_from(&mut self.first, handle) || remove_from(&mut self.last, handle)
    }

    /// `RtlRemoveVectoredContinueHandler`. Removes a handler from the continue
    /// list. Returns `false` if `handle` is not in that list.
    pub fn remove_vectored_continue_handler(&mut self, handle: VectoredHandle) -> bool {
        remove_from(&mut self.continue_handlers, handle)
    }

    /// `RtlCallVectoredExceptionHandlers`. Calls the handlers in chain order and
    /// stops at the first `ContinueExecution`. Returns the last result, or
    /// `ContinueSearch` when no handler is registered.
    pub fn call_vectored_handlers(&mut self, exception: &Exception) -> HandlerResult {
        let mut result = HandlerResult::ContinueSearch;
        for (_, handler) in self.first.iter_mut().rev().chain(self.last.iter_mut()) {
            result = handler(exception);
            if result == HandlerResult::ContinueExecution {
                break;
            }
        }
        result
    }

    /// `SetUnhandledExceptionFilter`. Replaces the filter that
    /// [`ExceptionDispatcher::handle_unhandled`] calls.
    pub fn set_unhandled_filter<F>(&mut self, filter: F)
    where
        F: FnMut(&Exception) -> HandlerResult + 'static,
    {
        self.unhandled_filter = Some(Box::new(filter));
    }

    /// Removes the unhandled-exception filter.
    pub fn clear_unhandled_filter(&mut self) {
        self.unhandled_filter = None;
    }

    /// Decides what happens to an exception that no vectored handler handled.
    /// With no filter the exception goes to the next level. Otherwise the
    /// filter's result decides, and `ExecuteHandler` terminates the process with
    /// the exception code.
    pub fn handle_unhandled(&mut self, exception: &Exception) -> UnhandledOutcome {
        let disposition = match self.unhandled_filter.as_mut() {
            None => HandlerResult::ContinueSearch,
            Some(filter) => filter(exception),
        };
        match disposition {
            HandlerResult::ContinueSearch => UnhandledOutcome::ContinueSearch,
            HandlerResult::ContinueExecution => UnhandledOutcome::ContinueExecution,
            HandlerResult::ExecuteHandler => UnhandledOutcome::Terminate {
                code: exception.code,
            },
        }
    }
}

fn remove_from<T>(list: &mut Vec<(VectoredHandle, T)>, handle: VectoredHandle) -> bool {
    match list.iter().position(|(entry, _)| *entry == handle) {
        Some(index) => {
            list.remove(index);
            true
        }
        None => false,
    }
}

impl Default for ExceptionDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for ExceptionDispatcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExceptionDispatcher")
            .field("first", &self.first.len())
            .field("last", &self.last.len())
            .field("continue_handlers", &self.continue_handlers.len())
            .field("unhandled_filter", &self.unhandled_filter.is_some())
            .finish_non_exhaustive()
    }
}

/// Runs `f`, converting a panic into `Err(EXCEPTION_RUST_PANIC)` instead of
/// unwinding. This is the MPF equivalent of a top-level SEH handler
/// (`__try/__except` around the whole module call in ntdll).
pub fn guard<F, R>(f: F) -> Result<R, Exception>
where
    F: FnOnce() -> R,
{
    catch_unwind(AssertUnwindSafe(f)).map_err(|_| Exception {
        code: EXCEPTION_RUST_PANIC,
        address: 0,
    })
}

/// An exception record reduced to the fields that the dispatcher and `guard`
/// use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exception {
    /// The exception code, such as [`EXCEPTION_ACCESS_VIOLATION`].
    pub code: u32,
    /// The faulting address, or 0 when the exception has none.
    pub address: usize,
}
