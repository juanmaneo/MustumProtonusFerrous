//! Integration tests for `mpf_ntdll::exception`.
//!
//! Tests named `test_nt_exception_*` port one case from Wine's
//! `dlls/ntdll/tests/exception.c`. Tests named `ours_*` check behaviour of
//! `dlls/ntdll/exception.c` and of the port that no Wine case reaches.
//!
//! The port takes the XSTATE configuration as an input, so the expected values
//! below are fixed and do not depend on the host CPU. The synthetic
//! configuration has 256 bytes of AVX state at standard offset 576. Buffers
//! start on a 64-byte boundary, so a buffer offset stands in for the address
//! that C aligns.
//!
//! # Skipped Wine cases
//!
//! - 10922-11039: host XSTATE detection (`RtlGetEnabledExtendedFeatures`,
//!   `user_shared_data`) and the CPU probing around it.
//! - 10971-10995 and 11049-11055: the newer `CONTEXT_EX` table and the choice
//!   between the two tables. Only the old layout is ported.
//! - 11090-11118: the `pInitializeContext` wrapper and its `GetLastError`
//!   values.
//! - 11162-11195: the Win32 `GetXStateFeaturesMask` and
//!   `SetXStateFeaturesMask` wrappers.
//! - 11231-11248 and 11281-11294: initialisation at an address two bytes past a
//!   64-byte boundary. This is a deviation, not a port: buffers are aligned.
//! - 11251-11268 and 11297-11352: `pLocateXStateFeature` and the Win32 XState
//!   wrappers.
//! - 11270-11279: the gating of `RtlInitializeExtendedContext2`.
//! - 11306-11341: XSTATE initialisation through `InitializeContext`, which
//!   strips `CONTEXT_XSTATE`.
//! - 11443-11548 and 11540-11555: sections that only test the wrappers.
//! - 12047-12388 `test_copy_context`: not ported. The `ours_copy_*` tests cover
//!   the same paths with the model.
//! - 12808 (the handler count check), 12823-12825, 12831-12842 and 12845: the
//!   `VECTORED_HANDLER` layout, `DecodePointer`, and `RaiseException`.
//!
//! # Deviations from Wine
//!
//! - Only the old `CONTEXT_EX` layout is ported.
//! - Wine marks some flags `broken` in its table, which lets the test accept
//!   either an error or success. The port asserts success for every flag that
//!   the table accepts.
//! - Results replace the out-parameters. A test checks the returned value where
//!   C checks that `length` was left unchanged.
//! - `InvalidParameter` is returned where C may return `NotSupported`. The Wine
//!   test accepts either.
//! - The synthetic configuration replaces host values, so C's `>=` checks
//!   become `==`.
//! - No buffer length is passed in. A short buffer fails with `OutOfBounds` at
//!   the first access past its end, and earlier writes are kept.

use std::cell::RefCell;
use std::ops::Range;
use std::panic::{set_hook, take_hook};
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use mpf_ntdll::exception::{
    copy_context, extended_context_length, extended_features_mask, guard,
    initialize_extended_context, locate_extended_feature, locate_legacy_context, read_context_ex,
    set_extended_features_mask, ContextChunk, ContextError, ContextEx, Exception,
    ExceptionDispatcher, HandlerOrder, HandlerResult, UnhandledOutcome, XStateConfig,
    XStateFeature, XStateLayout, EXCEPTION_ACCESS_VIOLATION, EXCEPTION_ILLEGAL_INSTRUCTION,
    EXCEPTION_RUST_PANIC,
};
use mpf_ntdll::ntstatus::{
    STATUS_ACCESS_VIOLATION, STATUS_BUFFER_OVERFLOW, STATUS_INTEGER_OVERFLOW,
    STATUS_INVALID_PARAMETER, STATUS_NOT_SUPPORTED,
};

/// Size of the test buffers. It holds the largest context these tests build.
const BUF_LEN: usize = 0x800;
/// Marks bytes that a call did not write.
const FILL: u8 = 0xcc;
/// `CONTEXT_XSTATE`.
const XSTATE_FLAG: u32 = 0x40;
/// Bit 6 is `CONTEXT_XSTATE`, which the Wine length loop skips.
const XSTATE_BIT: u32 = 6;
/// `CONTEXT_EXTENDED_REGISTERS`.
const EXTENDED_REGISTERS_FLAG: u32 = 0x20;
/// The `All` chunk adds this many bytes to the context. The Wine test uses the
/// I386 `context_ex_length` for every architecture.
const EX_CHUNKS: usize = 24;
/// The XSAVE area starts on a 64-byte boundary inside the `CONTEXT_EX` block.
const XSAVE_ALIGN: usize = 64;
/// C adds `sizeof(XSTATE) + 63` to the context length.
const ALIGN_SLACK: usize = 63;
/// `sizeof(XSTATE)` for the synthetic configuration.
const SAVE_AREA: usize = 320;
/// The XSAVE header, which holds the feature mask and the compaction mask.
const XSAVE_HEADER: usize = 64;
/// `sizeof(YMMCONTEXT)`: the AVX feature, which is feature 2.
const YMM: usize = 256;
/// The AVX state starts this far into the XSAVE area. The standard offset is 576,
/// and the legacy 512-byte area is not part of the XSAVE area here.
const AVX_OFFSET: usize = 64;
const AVX_ID: u32 = 2;
/// The `XState.Offset` that C writes when the context has no XSTATE.
const NO_XSTATE_OFFSET: i32 = 25;

/// The per-architecture values of the old `context_arch` table in the Wine test.
struct Arch {
    /// `CONTEXT_AMD64` or `CONTEXT_i386`.
    flag: u32,
    /// The flags the architecture accepts, without its own flag bit.
    supported: u32,
    /// Size of the context. The `CONTEXT_EX` block follows it.
    context_length: usize,
    /// `Legacy.Length` when `CONTEXT_EXTENDED_REGISTERS` is not set.
    legacy_length: u32,
    /// Bytes reserved after the context for the `CONTEXT_EX` block.
    ex_length: usize,
    /// Offset of the flags word in the context.
    flags_offset: usize,
    /// `RtlGetExtendedContextLength` without `CONTEXT_XSTATE`.
    plain_length: u32,
}

const AMD64: Arch = Arch {
    flag: 0x0010_0000,
    supported: 0xd800_005f,
    context_length: 0x4d0,
    legacy_length: 0x4d0,
    ex_length: 0x20,
    flags_offset: 0x30,
    plain_length: 1271,
};

const I386: Arch = Arch {
    flag: 0x0001_0000,
    supported: 0xd800_007f,
    context_length: 0x2cc,
    legacy_length: 0xcc,
    ex_length: 0x18,
    flags_offset: 0,
    plain_length: 743,
};

static ARCHES: [Arch; 2] = [AMD64, I386];

/// The log of the handlers that ran, in order.
type Log = Rc<RefCell<Vec<&'static str>>>;

/// Serialises `quietly`, because the panic hook is process-wide.
static HOOK_LOCK: Mutex<()> = Mutex::new(());

fn to_u32(value: usize) -> u32 {
    u32::try_from(value).expect("a size that fits in 32 bits")
}

fn to_i32(value: usize) -> i32 {
    i32::try_from(value).expect("an offset that fits in i32")
}

fn len_of(value: u32) -> usize {
    usize::try_from(value).expect("a length that fits in usize")
}

fn word(buf: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(buf[at..at + 4].try_into().expect("four bytes"))
}

fn qword(buf: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(buf[at..at + 8].try_into().expect("eight bytes"))
}

fn put(buf: &mut [u8], at: usize, bytes: &[u8]) {
    buf[at..at + bytes.len()].copy_from_slice(bytes);
}

fn put_u32(buf: &mut [u8], at: usize, value: u32) {
    put(buf, at, &value.to_le_bytes());
}

/// Writes a `{offset, length}` chunk at `at`.
fn put_chunk(buf: &mut [u8], at: usize, offset: i32, length: u32) {
    put(buf, at, &offset.to_le_bytes());
    put(buf, at + 4, &length.to_le_bytes());
}

fn all_are(bytes: &[u8], value: u8) -> bool {
    bytes.iter().all(|&byte| byte == value)
}

/// The `supported_flags` test of the Wine loop: a flag is valid when it sets a
/// bit the architecture supports, or when it is the architecture flag alone.
fn accepted(arch: &Arch, flags: u32) -> bool {
    (arch.supported & flags) != 0 || flags == arch.flag
}

/// `Legacy.Length` for `flags`, as the Wine test computes it.
fn legacy_len(arch: &Arch, flags: u32) -> u32 {
    if (flags & EXTENDED_REGISTERS_FLAG) != 0 {
        to_u32(arch.context_length)
    } else {
        arch.legacy_length
    }
}

/// `Legacy.Offset` and `All.Offset`: the context start, relative to the
/// `CONTEXT_EX` block.
fn ctx_offset(arch: &Arch) -> i32 {
    -to_i32(arch.context_length)
}

/// The offset of the XSAVE area from the start of the context. C rounds the end
/// of the `CONTEXT_EX` block up to 64 bytes.
fn xstate_offset(arch: &Arch) -> usize {
    (arch.context_length + arch.ex_length).next_multiple_of(XSAVE_ALIGN) - arch.context_length
}

/// The start of the XSAVE area in the buffer.
fn xstate_start(arch: &Arch) -> usize {
    arch.context_length + xstate_offset(arch)
}

/// The `RtlGetExtendedContextLength2` value for an XSAVE area of `save_area` bytes.
fn xstate_length(arch: &Arch, save_area: usize) -> u32 {
    to_u32(arch.context_length + arch.ex_length + ALIGN_SLACK + save_area)
}

/// The AVX feature's bytes in a buffer that holds an XSTATE context.
fn avx_range(arch: &Arch) -> Range<usize> {
    let start = xstate_start(arch) + AVX_OFFSET;
    start..start + YMM
}

fn feat(offset: u32, size: u32) -> XStateFeature {
    XStateFeature { offset, size }
}

/// A feature table with the given `(index, feature)` entries and zeros elsewhere.
fn table(entries: &[(usize, XStateFeature)]) -> [XStateFeature; 64] {
    let mut features = [XStateFeature::default(); 64];
    for &(index, feature) in entries {
        features[index] = feature;
    }
    features
}

fn config_from(
    enabled: u64,
    layout: XStateLayout,
    aligned: u64,
    entries: &[(usize, XStateFeature)],
) -> XStateConfig {
    XStateConfig::new(enabled, layout, aligned, table(entries))
        .expect("a configuration that the test expects to be valid")
}

/// Features 2 (AVX, 256 bytes at 576) and 3 (disabled, 64 bytes at 832). Enabled
/// bits 0-2 match the Wine test's host.
fn synthetic_config() -> XStateConfig {
    config_from(
        0x7,
        XStateLayout::Standard,
        0,
        &[(2, feat(576, 256)), (3, feat(832, 64))],
    )
}

/// Compacted layout with features 2 and 3 enabled, and feature 3 aligned.
fn compact_config() -> XStateConfig {
    config_from(
        0xC,
        XStateLayout::Compacted,
        0x8,
        &[(2, feat(576, 100)), (3, feat(832, 64))],
    )
}

fn empty_config() -> XStateConfig {
    config_from(0, XStateLayout::Standard, 0, &[])
}

/// A buffer of `len` bytes that holds an initialised context.
fn initialized(flags: u32, compaction: u64, cfg: &XStateConfig, len: usize) -> Vec<u8> {
    let mut buf = vec![FILL; len];
    initialize_extended_context(&mut buf, flags, compaction, cfg)
        .expect("initialisation that the test expects to succeed");
    buf
}

fn new_log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}

/// A vectored handler that records `name` in `shared` and returns `result`.
fn recorder(
    shared: &Log,
    name: &'static str,
    result: HandlerResult,
) -> impl FnMut(&Exception) -> HandlerResult + 'static {
    let log = Rc::clone(shared);
    move |_: &Exception| {
        log.borrow_mut().push(name);
        result
    }
}

/// Runs `guard` with the panic message suppressed, so a test that panics on
/// purpose does not print to the test output.
fn quietly<F, R>(f: F) -> Result<R, Exception>
where
    F: FnOnce() -> R,
{
    let _lock = HOOK_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let previous = take_hook();
    set_hook(Box::new(|_| {}));
    let result = guard(f);
    set_hook(previous);
    result
}

#[test]
fn test_nt_exception_extended_context_length() {
    let cfg = empty_config();
    assert_eq!(
        extended_context_length(0, 0, &cfg),
        Err(ContextError::InvalidParameter),
        "flags 0 name no architecture"
    );
    for arch in &ARCHES {
        assert_eq!(
            extended_context_length(arch.flag, 0, &cfg),
            Ok(arch.plain_length),
            "plain length for {:#x}",
            arch.flag
        );
        for bit in 0..32_u32 {
            if bit == XSTATE_BIT {
                continue;
            }
            let flags = arch.flag | (1_u32 << bit);
            let expected = if accepted(arch, flags) {
                Ok(arch.plain_length)
            } else {
                Err(ContextError::InvalidParameter)
            };
            assert_eq!(
                extended_context_length(flags, 0, &cfg),
                expected,
                "length for flags {flags:#x}"
            );
        }
    }
}

#[test]
fn test_nt_exception_extended_context_init() {
    let cfg = synthetic_config();
    for arch in &ARCHES {
        for bit in 0..32_u32 {
            if bit == XSTATE_BIT {
                continue;
            }
            let flags = arch.flag | (1_u32 << bit);
            let mut buf = vec![FILL; BUF_LEN];
            let result = initialize_extended_context(&mut buf, flags, 0, &cfg);
            if !accepted(arch, flags) {
                assert_eq!(
                    result,
                    Err(ContextError::InvalidParameter),
                    "init of flags {flags:#x}"
                );
                assert!(
                    all_are(&buf, FILL),
                    "rejected flags {flags:#x} must not write"
                );
                continue;
            }
            assert_eq!(result, Ok(()), "init of flags {flags:#x}");
            assert_eq!(
                word(&buf, arch.flags_offset),
                flags,
                "ContextFlags for {flags:#x}"
            );

            let legacy = ContextChunk {
                offset: ctx_offset(arch),
                length: legacy_len(arch, flags),
            };
            let expected = ContextEx {
                all: ContextChunk {
                    offset: ctx_offset(arch),
                    length: to_u32(arch.context_length + EX_CHUNKS),
                },
                legacy,
                xstate: ContextChunk {
                    offset: NO_XSTATE_OFFSET,
                    length: 0,
                },
            };
            assert_eq!(
                read_context_ex(&buf, flags),
                Ok(expected),
                "CONTEXT_EX for {flags:#x}"
            );
            assert_eq!(
                locate_legacy_context(&buf, flags),
                Ok(0..len_of(legacy.length)),
                "legacy range for {flags:#x}"
            );

            assert!(
                all_are(&buf[..arch.flags_offset], FILL),
                "bytes before the flags word must stay untouched for {flags:#x}"
            );
            assert!(
                all_are(&buf[arch.flags_offset + 4..arch.context_length], FILL),
                "bytes between the flags word and the CONTEXT_EX block must stay untouched for {flags:#x}"
            );
            assert!(
                all_are(&buf[arch.context_length + arch.ex_length..], FILL),
                "bytes after CONTEXT_EX must stay untouched for {flags:#x}"
            );

            let mut again = vec![FILL; BUF_LEN];
            assert_eq!(
                initialize_extended_context(&mut again, flags, 0, &cfg),
                Ok(()),
                "re-init of flags {flags:#x}"
            );
            assert_eq!(
                again, buf,
                "re-initialising {flags:#x} must give the same bytes"
            );
        }
    }
}

#[test]
fn test_nt_exception_extended_context_length2() {
    let cfg = synthetic_config();
    for arch in &ARCHES {
        let flags = arch.flag | XSTATE_FLAG;
        let full = xstate_length(arch, SAVE_AREA);
        let header_only = xstate_length(arch, XSAVE_HEADER);
        assert_eq!(
            extended_context_length(flags, u64::MAX, &cfg),
            Ok(full),
            "full length for {:#x}",
            arch.flag
        );
        assert_eq!(extended_context_length(flags, 7, &cfg), Ok(full));
        assert_eq!(extended_context_length(flags, 4, &cfg), Ok(full));
        assert_eq!(extended_context_length(flags, 0, &cfg), Ok(header_only));
        assert_eq!(extended_context_length(flags, 3, &cfg), Ok(header_only));
    }
}

#[test]
fn ours_standard_xstate_size_uses_highest_selected_feature() {
    let cfg = config_from(
        0xC,
        XStateLayout::Standard,
        0,
        &[(2, feat(1000, 400)), (3, feat(576, 64))],
    );
    for arch in &ARCHES {
        let flags = arch.flag | XSTATE_FLAG;
        let expected_length = xstate_length(arch, 128);
        assert_eq!(
            extended_context_length(flags, 0xC, &cfg),
            Ok(expected_length),
            "standard XSTATE size should use the highest selected feature for {:#x}",
            arch.flag
        );
        let buf = initialized(flags, 0xC, &cfg, BUF_LEN);
        assert_eq!(
            read_context_ex(&buf, flags).map(|context| context.xstate.length),
            Ok(128),
            "initialized XState.Length should use the highest selected feature for {:#x}",
            arch.flag
        );
    }
}

#[test]
fn test_nt_exception_extended_context_xstate() {
    let cfg = synthetic_config();
    for arch in &ARCHES {
        let flags = arch.flag | XSTATE_FLAG;
        let mut buf = initialized(flags, 7, &cfg, BUF_LEN);
        assert_eq!(
            word(&buf, arch.flags_offset),
            flags,
            "ContextFlags for {:#x}",
            arch.flag
        );

        let expected = ContextEx {
            all: ContextChunk {
                offset: ctx_offset(arch),
                length: to_u32(xstate_start(arch) + SAVE_AREA),
            },
            legacy: ContextChunk {
                offset: ctx_offset(arch),
                length: arch.legacy_length,
            },
            xstate: ContextChunk {
                offset: to_i32(xstate_offset(arch)),
                length: to_u32(SAVE_AREA),
            },
        };
        assert_eq!(
            read_context_ex(&buf, flags),
            Ok(expected),
            "CONTEXT_EX for {:#x}",
            arch.flag
        );
        assert_eq!(
            locate_legacy_context(&buf, flags),
            Ok(0..len_of(arch.legacy_length))
        );
        assert_eq!(extended_features_mask(&buf, flags), Ok(0));

        assert_eq!(
            locate_extended_feature(&buf, flags, 0, &cfg),
            Ok(None),
            "feature 0 is never located"
        );
        assert_eq!(
            locate_extended_feature(&buf, flags, 1, &cfg),
            Ok(None),
            "feature 1 is never located"
        );
        assert_eq!(
            locate_extended_feature(&buf, flags, AVX_ID, &cfg),
            Ok(Some(avx_range(arch))),
            "AVX range for {:#x}",
            arch.flag
        );
        assert!(
            all_are(&buf[avx_range(arch)], 0),
            "a new XSAVE area is zeroed"
        );

        assert_eq!(
            set_extended_features_mask(&mut buf, flags, 0xff, &cfg),
            Ok(()),
            "set mask for {:#x}",
            arch.flag
        );
        assert_eq!(
            extended_features_mask(&buf, flags),
            Ok(4),
            "only the enabled AVX bit is stored"
        );
    }
}

#[test]
fn test_nt_exception_locate_feature_without_xstate() {
    let cfg = synthetic_config();
    for arch in &ARCHES {
        let buf = initialized(arch.flag, 0, &cfg, BUF_LEN);
        assert_eq!(
            locate_extended_feature(&buf, arch.flag, AVX_ID, &cfg),
            Ok(None),
            "AVX without XSTATE for {:#x}",
            arch.flag
        );
    }
}

#[test]
fn test_nt_exception_vectored_continue_handler() {
    let mut dispatcher = ExceptionDispatcher::new();
    let first = dispatcher.add_vectored_continue_handler(|_: &Exception| {});
    let second = dispatcher.add_vectored_continue_handler(|_: &Exception| {});
    assert_ne!(first, second, "each registration gets its own handle");
    assert!(
        !dispatcher.remove_vectored_handler(first),
        "a continue handle is not in the vectored list"
    );
    assert!(dispatcher.remove_vectored_continue_handler(first));
    assert!(dispatcher.remove_vectored_continue_handler(second));
    assert!(
        !dispatcher.remove_vectored_continue_handler(first),
        "a removed handle must not be removed twice"
    );
}

#[test]
fn test_nt_exception_add_vectored_handler() {
    let log = new_log();
    let mut dispatcher = ExceptionDispatcher::new();
    let exception = Exception {
        code: 0x0ead_beef,
        address: 0,
    };
    let handler1 = dispatcher.add_vectored_handler(
        HandlerOrder::First,
        recorder(&log, "handler1", HandlerResult::ContinueSearch),
    );
    let handler2 = dispatcher.add_vectored_handler(
        HandlerOrder::First,
        recorder(&log, "handler2", HandlerResult::ContinueExecution),
    );
    assert_eq!(
        dispatcher.call_vectored_handlers(&exception),
        HandlerResult::ContinueExecution,
        "the newest handler stops the chain"
    );
    assert_eq!(*log.borrow(), ["handler2"]);
    assert!(dispatcher.remove_vectored_handler(handler1));
    assert!(dispatcher.remove_vectored_handler(handler2));
    assert!(!dispatcher.remove_vectored_handler(handler1));
}

#[test]
fn ours_context_error_status() {
    assert_eq!(
        ContextError::InvalidParameter.status(),
        STATUS_INVALID_PARAMETER
    );
    assert_eq!(
        ContextError::InvalidXState { feature: 2 }.status(),
        STATUS_INVALID_PARAMETER
    );
    assert_eq!(ContextError::NotSupported.status(), STATUS_NOT_SUPPORTED);
    assert_eq!(
        ContextError::BufferOverflow.status(),
        STATUS_BUFFER_OVERFLOW
    );
    assert_eq!(
        ContextError::IntegerOverflow.status(),
        STATUS_INTEGER_OVERFLOW
    );
    assert_eq!(ContextError::OutOfBounds.status(), STATUS_ACCESS_VIOLATION);
}

#[test]
fn ours_context_error_display() {
    assert_eq!(
        ContextError::InvalidParameter.to_string(),
        "invalid context flags"
    );
    assert_eq!(
        ContextError::NotSupported.to_string(),
        "extended features are not enabled"
    );
    assert_eq!(
        ContextError::BufferOverflow.to_string(),
        "destination XState area is too small"
    );
    assert_eq!(
        ContextError::IntegerOverflow.to_string(),
        "context size does not fit in 32 bits"
    );
    assert_eq!(
        ContextError::OutOfBounds.to_string(),
        "context access is outside the buffer"
    );
    assert_eq!(
        ContextError::InvalidXState { feature: 3 }.to_string(),
        "enabled XState feature 3 starts below offset 576"
    );
}

#[test]
fn ours_exception_codes() {
    assert_eq!(EXCEPTION_ACCESS_VIOLATION, 0xC000_0005);
    assert_eq!(EXCEPTION_ILLEGAL_INSTRUCTION, 0xC000_001D);
    assert_eq!(EXCEPTION_RUST_PANIC, 0xE000_0001);
}

#[test]
fn ours_xstate_config_rejects_low_enabled_feature() {
    assert_eq!(
        XStateConfig::new(
            0x4,
            XStateLayout::Standard,
            0,
            table(&[(2, feat(511, 256))])
        ),
        Err(ContextError::InvalidXState { feature: 2 })
    );
    assert_eq!(
        XStateConfig::new(0x8, XStateLayout::Standard, 0, table(&[(3, feat(575, 64))])),
        Err(ContextError::InvalidXState { feature: 3 })
    );
}

#[test]
fn ours_xstate_config_reports_lowest_feature_first() {
    assert_eq!(
        XStateConfig::new(
            0xC,
            XStateLayout::Standard,
            0,
            table(&[(2, feat(511, 256)), (3, feat(575, 64))])
        ),
        Err(ContextError::InvalidXState { feature: 2 })
    );
    assert_eq!(
        XStateConfig::new(
            0xC,
            XStateLayout::Standard,
            0,
            table(&[(2, feat(576, 256)), (3, feat(575, 64))])
        ),
        Err(ContextError::InvalidXState { feature: 3 })
    );
}

#[test]
fn ours_xstate_config_accepts_legacy_disabled_and_minimum_offsets() {
    XStateConfig::new(
        0x3,
        XStateLayout::Standard,
        0,
        table(&[(0, feat(0, 0)), (1, feat(0, 0)), (2, feat(0, 0))]),
    )
    .expect("features 0 and 1 and disabled features are not checked");
    XStateConfig::new(
        0x4,
        XStateLayout::Standard,
        0,
        table(&[(2, feat(576, 256)), (3, feat(0, 64))]),
    )
    .expect("an enabled feature at offset 576 is valid");
}

#[test]
fn ours_length_rejects_mixed_architectures() {
    let cfg = empty_config();
    assert_eq!(
        extended_context_length(AMD64.flag | I386.flag, 0, &cfg),
        Err(ContextError::InvalidParameter)
    );
    assert_eq!(
        extended_context_length(AMD64.flag | I386.flag | XSTATE_FLAG, 0, &cfg),
        Err(ContextError::InvalidParameter)
    );
}

#[test]
fn ours_length_xstate_needs_enabled_features() {
    let cfg = empty_config();
    assert_eq!(
        extended_context_length(AMD64.flag | XSTATE_FLAG, 7, &cfg),
        Err(ContextError::NotSupported)
    );
    assert_eq!(
        extended_context_length(I386.flag | XSTATE_FLAG, 7, &cfg),
        Err(ContextError::NotSupported)
    );
}

#[test]
fn ours_length_overflow_is_reported() {
    let cfg = config_from(
        0x4,
        XStateLayout::Standard,
        0,
        &[(2, feat(576, 0xFFFF_FC00))],
    );
    assert_eq!(
        extended_context_length(AMD64.flag | XSTATE_FLAG, 0x4, &cfg),
        Err(ContextError::IntegerOverflow)
    );
}

#[test]
fn ours_length_without_xstate_ignores_mask_and_features() {
    let cfg = empty_config();
    assert_eq!(
        extended_context_length(AMD64.flag, u64::MAX, &cfg),
        Ok(AMD64.plain_length)
    );
    assert_eq!(
        extended_context_length(I386.flag, u64::MAX, &cfg),
        Ok(I386.plain_length)
    );
}

#[test]
fn ours_init_bad_flags_write_nothing() {
    let cfg = synthetic_config();
    let mut buf = vec![FILL; BUF_LEN];
    assert_eq!(
        initialize_extended_context(&mut buf, 0, 0, &cfg),
        Err(ContextError::InvalidParameter)
    );
    assert!(all_are(&buf, FILL));
}

#[test]
fn ours_init_xstate_without_features_writes_nothing() {
    let mut buf = vec![FILL; BUF_LEN];
    assert_eq!(
        initialize_extended_context(&mut buf, AMD64.flag | XSTATE_FLAG, 7, &empty_config()),
        Err(ContextError::NotSupported)
    );
    assert!(all_are(&buf, FILL));
}

#[test]
fn ours_init_overflow_writes_nothing() {
    let flags = AMD64.flag | XSTATE_FLAG;
    let huge_save = config_from(
        0x4,
        XStateLayout::Standard,
        0,
        &[(2, feat(576, 0xFFFF_FC00))],
    );
    let mut buf = vec![FILL; BUF_LEN];
    assert_eq!(
        initialize_extended_context(&mut buf, flags, 0x4, &huge_save),
        Err(ContextError::IntegerOverflow),
        "the total length does not fit in 32 bits"
    );
    assert!(all_are(&buf, FILL));

    let huger_save = config_from(
        0x4,
        XStateLayout::Standard,
        0,
        &[(2, feat(576, 0xFFFF_FFFF))],
    );
    assert_eq!(
        initialize_extended_context(&mut buf, flags, 0x4, &huger_save),
        Err(ContextError::IntegerOverflow),
        "the XSAVE area does not fit in 32 bits"
    );
    assert!(all_are(&buf, FILL));
}

#[test]
fn ours_init_plain_needs_the_whole_block() {
    let cfg = synthetic_config();
    let mut short = vec![FILL; AMD64.context_length + EX_CHUNKS - 1];
    assert_eq!(
        initialize_extended_context(&mut short, AMD64.flag, 0, &cfg),
        Err(ContextError::OutOfBounds)
    );
    let mut exact = vec![FILL; AMD64.context_length + EX_CHUNKS];
    assert_eq!(
        initialize_extended_context(&mut exact, AMD64.flag, 0, &cfg),
        Ok(())
    );
}

#[test]
fn ours_init_xstate_short_buffer_keeps_the_chunks() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | XSTATE_FLAG;
    let mut buf = vec![FILL; AMD64.context_length + EX_CHUNKS];
    assert_eq!(
        initialize_extended_context(&mut buf, flags, 7, &cfg),
        Err(ContextError::OutOfBounds)
    );
    assert_eq!(word(&buf, AMD64.flags_offset), flags);
    let expected = ContextEx {
        all: ContextChunk {
            offset: -1232,
            length: 1600,
        },
        legacy: ContextChunk {
            offset: -1232,
            length: 1232,
        },
        xstate: ContextChunk {
            offset: 48,
            length: 320,
        },
    };
    assert_eq!(read_context_ex(&buf, flags), Ok(expected));
}

#[test]
fn ours_read_rejects_bad_flags() {
    let cfg = synthetic_config();
    let buf = initialized(AMD64.flag, 0, &cfg, BUF_LEN);
    assert_eq!(
        read_context_ex(&buf, 0),
        Err(ContextError::InvalidParameter)
    );
    assert_eq!(
        locate_legacy_context(&buf, 0),
        Err(ContextError::InvalidParameter)
    );
    assert_eq!(
        locate_extended_feature(&buf, 0, AVX_ID, &cfg),
        Err(ContextError::InvalidParameter)
    );
}

#[test]
fn ours_read_short_buffer_fails_at_every_chunk_field() {
    let cfg = synthetic_config();
    let buf = initialized(AMD64.flag, 0, &cfg, 1256);
    for len in [1235, 1239, 1243, 1247, 1251, 1255] {
        assert_eq!(
            read_context_ex(&buf[..len], AMD64.flag),
            Err(ContextError::OutOfBounds),
            "a {len}-byte buffer ends inside the CONTEXT_EX block"
        );
    }
    assert_eq!(
        locate_legacy_context(&buf[..1255], AMD64.flag),
        Err(ContextError::OutOfBounds)
    );
    assert!(read_context_ex(&buf, AMD64.flag).is_ok());
}

#[test]
fn ours_locate_legacy_rejects_bad_ranges() {
    let cfg = synthetic_config();
    let mut buf = initialized(AMD64.flag, 0, &cfg, BUF_LEN);
    put_chunk(&mut buf, AMD64.context_length + 8, i32::MIN, 0x4d0);
    assert_eq!(
        locate_legacy_context(&buf, AMD64.flag),
        Err(ContextError::OutOfBounds),
        "an offset before the buffer start"
    );
    put_chunk(&mut buf, AMD64.context_length + 8, -1232, 0xFFFF);
    assert_eq!(
        locate_legacy_context(&buf, AMD64.flag),
        Err(ContextError::OutOfBounds),
        "a legacy length past the buffer end"
    );
}

#[test]
fn ours_locate_extended_feature_ids_without_range() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | XSTATE_FLAG;
    let buf = initialized(flags, 7, &cfg, BUF_LEN);
    for id in [0, 1, 64, u32::MAX] {
        assert_eq!(
            locate_extended_feature(&buf, flags, id, &cfg),
            Ok(None),
            "feature {id} has no range"
        );
    }
}

#[test]
fn ours_locate_extended_feature_out_of_bounds() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | XSTATE_FLAG;
    let mut buf = initialized(flags, 7, &cfg, BUF_LEN);
    put_chunk(&mut buf, AMD64.context_length + 16, i32::MIN, 320);
    assert_eq!(
        locate_extended_feature(&buf, flags, AVX_ID, &cfg),
        Err(ContextError::OutOfBounds),
        "an XSAVE offset before the buffer start"
    );

    let mut truncated = initialized(flags, 7, &cfg, BUF_LEN);
    truncated.truncate(1400);
    assert_eq!(
        locate_extended_feature(&truncated, flags, AVX_ID, &cfg),
        Err(ContextError::OutOfBounds),
        "the AVX range ends at 1600"
    );
}

#[test]
fn ours_locate_compacted_needs_the_compaction_word() {
    let cfg = compact_config();
    let flags = AMD64.flag | XSTATE_FLAG;
    let mut buf = initialized(flags, 0xC, &cfg, BUF_LEN);
    buf.truncate(1288);
    assert_eq!(
        locate_extended_feature(&buf, flags, AVX_ID, &cfg),
        Err(ContextError::OutOfBounds),
        "the compaction word at 1288 is past the end"
    );
}

#[test]
fn ours_compacted_layout_places_features_by_compaction_mask() {
    let flags = AMD64.flag | XSTATE_FLAG;
    let cfg = compact_config();
    assert_eq!(extended_context_length(flags, 0xC, &cfg), Ok(1583));

    let buf = initialized(flags, 0xC, &cfg, BUF_LEN);
    assert_eq!(qword(&buf, 1280 + 8), (1_u64 << 63) | 0xC);
    assert_eq!(
        read_context_ex(&buf, flags).map(|ex| ex.xstate),
        Ok(ContextChunk {
            offset: 48,
            length: 256,
        })
    );
    assert_eq!(
        locate_extended_feature(&buf, flags, AVX_ID, &cfg),
        Ok(Some(1344..1444))
    );
    assert_eq!(
        locate_extended_feature(&buf, flags, 3, &cfg),
        Ok(Some(1472..1536)),
        "feature 3 is aligned to 64 bytes"
    );

    let only_3 = initialized(flags, 0x8, &cfg, BUF_LEN);
    assert_eq!(extended_context_length(flags, 0x8, &cfg), Ok(1455));
    assert_eq!(
        locate_extended_feature(&only_3, flags, AVX_ID, &cfg),
        Ok(None),
        "feature 2 is not in the compaction mask"
    );
    assert_eq!(
        locate_extended_feature(&only_3, flags, 3, &cfg),
        Ok(Some(1344..1408))
    );

    let unaligned = config_from(
        0xC,
        XStateLayout::Compacted,
        0,
        &[(2, feat(576, 100)), (3, feat(832, 64))],
    );
    assert_eq!(extended_context_length(flags, 0xC, &unaligned), Ok(1555));
    let packed = initialized(flags, 0xC, &unaligned, BUF_LEN);
    assert_eq!(
        locate_extended_feature(&packed, flags, 3, &unaligned),
        Ok(Some(1444..1508)),
        "without alignment feature 3 follows feature 2 directly"
    );

    let only_2 = initialized(flags, 0x4, &cfg, BUF_LEN);
    assert_eq!(extended_context_length(flags, 0x4, &cfg), Ok(1491));
    assert_eq!(
        locate_extended_feature(&only_2, flags, AVX_ID, &cfg),
        Ok(Some(1344..1444))
    );
    assert_eq!(
        locate_extended_feature(&only_2, flags, 3, &cfg),
        Ok(None),
        "feature 3 is not in the compaction mask"
    );
}

#[test]
fn ours_mask_keeps_enabled_feature_bits_only() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | XSTATE_FLAG;
    let xs = xstate_start(&AMD64);
    let mut buf = initialized(flags, 0, &cfg, BUF_LEN);
    assert_eq!(
        set_extended_features_mask(&mut buf, flags, u64::MAX, &cfg),
        Ok(())
    );
    assert_eq!(extended_features_mask(&buf, flags), Ok(4));
    assert_eq!(set_extended_features_mask(&mut buf, flags, 3, &cfg), Ok(()));
    assert_eq!(extended_features_mask(&buf, flags), Ok(0));

    put(&mut buf, xs, &0xff_u64.to_le_bytes());
    assert_eq!(
        extended_features_mask(&buf, flags),
        Ok(0xfc),
        "get clears the legacy bits only"
    );
}

#[test]
fn ours_mask_rejects_bad_flags() {
    let cfg = synthetic_config();
    let mut buf = initialized(AMD64.flag | XSTATE_FLAG, 0, &cfg, BUF_LEN);
    assert_eq!(
        set_extended_features_mask(&mut buf, 0, 4, &cfg),
        Err(ContextError::InvalidParameter)
    );
    assert_eq!(
        extended_features_mask(&buf, 0),
        Err(ContextError::InvalidParameter)
    );
}

#[test]
fn ours_mask_out_of_bounds() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | XSTATE_FLAG;
    let mut truncated = initialized(flags, 0, &cfg, BUF_LEN);
    truncated.truncate(1284);
    assert_eq!(
        set_extended_features_mask(&mut truncated, flags, 4, &cfg),
        Err(ContextError::OutOfBounds)
    );
    assert_eq!(
        extended_features_mask(&truncated, flags),
        Err(ContextError::OutOfBounds)
    );

    let mut no_chunks = initialized(flags, 0, &cfg, BUF_LEN);
    no_chunks.truncate(1255);
    assert_eq!(
        set_extended_features_mask(&mut no_chunks, flags, 4, &cfg),
        Err(ContextError::OutOfBounds)
    );

    let mut bad_offset = initialized(flags, 0, &cfg, BUF_LEN);
    put_chunk(&mut bad_offset, AMD64.context_length + 16, i32::MIN, 320);
    assert_eq!(
        set_extended_features_mask(&mut bad_offset, flags, 4, &cfg),
        Err(ContextError::OutOfBounds)
    );
    assert_eq!(
        extended_features_mask(&bad_offset, flags),
        Err(ContextError::OutOfBounds)
    );
}

#[test]
fn ours_copy_rejects_bad_flags() {
    let cfg = synthetic_config();
    let mut dst = initialized(AMD64.flag, 0, &cfg, BUF_LEN);
    let src = initialized(AMD64.flag, 0, &cfg, BUF_LEN);
    assert_eq!(
        copy_context(&mut dst, 0, &src, &cfg),
        Err(ContextError::InvalidParameter)
    );
    assert_eq!(
        copy_context(&mut dst, AMD64.flag | I386.flag, &src, &cfg),
        Err(ContextError::InvalidParameter),
        "two architectures"
    );
}

#[test]
fn ours_copy_rejects_mismatched_architecture_words() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | 0x1f;
    let mut dst = initialized(AMD64.flag, 0, &cfg, BUF_LEN);
    let src = initialized(AMD64.flag, 0, &cfg, BUF_LEN);
    put_u32(&mut dst, AMD64.flags_offset, I386.flag);
    assert_eq!(
        copy_context(&mut dst, flags, &src, &cfg),
        Err(ContextError::InvalidParameter),
        "the destination is an i386 context"
    );

    let mut dst = initialized(AMD64.flag, 0, &cfg, BUF_LEN);
    let mut src = initialized(AMD64.flag, 0, &cfg, BUF_LEN);
    put_u32(&mut src, AMD64.flags_offset, I386.flag);
    assert_eq!(
        copy_context(&mut dst, flags, &src, &cfg),
        Err(ContextError::InvalidParameter),
        "the source is an i386 context"
    );
}

#[test]
fn ours_copy_rejects_unsupported_flags() {
    let cfg = synthetic_config();
    let mut dst = initialized(AMD64.flag, 0, &cfg, BUF_LEN);
    let mut src = initialized(AMD64.flag | 0x1f, 0, &cfg, BUF_LEN);
    put_u32(&mut src, AMD64.flags_offset, AMD64.flag | 0x3f);
    assert_eq!(
        copy_context(&mut dst, AMD64.flag | 0x20, &src, &cfg),
        Err(ContextError::InvalidParameter),
        "bit 5 is not an AMD64 flag"
    );

    let mut dst_x = initialized(AMD64.flag | XSTATE_FLAG, 7, &cfg, BUF_LEN);
    let mut src_x = initialized(AMD64.flag | XSTATE_FLAG, 7, &cfg, BUF_LEN);
    put_u32(
        &mut src_x,
        AMD64.flags_offset,
        AMD64.flag | XSTATE_FLAG | 0x20,
    );
    assert_eq!(
        copy_context(&mut dst_x, AMD64.flag | XSTATE_FLAG | 0x20, &src_x, &cfg),
        Err(ContextError::InvalidParameter),
        "the XSTATE copy also rejects bit 5"
    );
}

#[test]
fn ours_copy_xstate_into_plain_destination_overflows() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | 0x1f | XSTATE_FLAG;
    let mut dst = initialized(AMD64.flag, 0, &cfg, BUF_LEN);
    let src = initialized(flags, 7, &cfg, BUF_LEN);
    assert_eq!(
        copy_context(&mut dst, flags, &src, &cfg),
        Err(ContextError::BufferOverflow)
    );
}

#[test]
fn ours_copy_xstate_without_features_is_not_supported() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | 0x1f | XSTATE_FLAG;
    let mut dst = initialized(flags, 7, &cfg, BUF_LEN);
    let src = initialized(flags, 7, &cfg, BUF_LEN);
    assert_eq!(
        copy_context(&mut dst, flags, &src, &empty_config()),
        Err(ContextError::NotSupported)
    );
}

#[test]
fn ours_copy_short_destination_xstate_overflows() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | 0x1f | XSTATE_FLAG;
    let mut dst = initialized(flags, 7, &cfg, BUF_LEN);
    put_u32(&mut dst, AMD64.context_length + 16 + 4, 16);
    let src = initialized(flags, 7, &cfg, BUF_LEN);
    assert_eq!(
        copy_context(&mut dst, flags, &src, &cfg),
        Err(ContextError::BufferOverflow)
    );
}

#[test]
fn ours_copy_short_destination_and_source_fail() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | 0x1f;
    let src = initialized(flags, 0, &cfg, BUF_LEN);
    let mut dst_34 = [0_u8; 0x34];
    put_u32(&mut dst_34, AMD64.flags_offset, AMD64.flag);
    assert_eq!(
        copy_context(&mut dst_34, flags, &src, &cfg),
        Err(ContextError::OutOfBounds),
        "the legacy copy writes past a 0x34-byte destination"
    );

    let mut dst = initialized(flags, 0, &cfg, BUF_LEN);
    let mut src_34 = [0_u8; 0x34];
    put_u32(&mut src_34, AMD64.flags_offset, AMD64.flag | 0x1f);
    assert_eq!(
        copy_context(&mut dst, flags, &src_34, &cfg),
        Err(ContextError::OutOfBounds),
        "the legacy copy reads past a 0x34-byte source"
    );

    let mut dst_20 = [0_u8; 0x20];
    assert_eq!(
        copy_context(&mut dst_20, flags, &src, &cfg),
        Err(ContextError::OutOfBounds),
        "the flags word is past a 0x20-byte destination"
    );

    let mut src_20 = [0_u8; 0x20];
    put_u32(&mut src_20, 0, 0);
    assert_eq!(
        copy_context(&mut dst, flags, &src_20, &cfg),
        Err(ContextError::OutOfBounds),
        "the flags word is past a 0x20-byte source"
    );
}

#[test]
fn ours_copy_xstate_short_buffers_fail() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | XSTATE_FLAG;
    let src = initialized(flags, 7, &cfg, BUF_LEN);
    let mut dst_1200 = vec![FILL; 1200];
    put_u32(&mut dst_1200, AMD64.flags_offset, flags);
    assert_eq!(
        copy_context(&mut dst_1200, flags, &src, &cfg),
        Err(ContextError::OutOfBounds),
        "the destination has no CONTEXT_EX block"
    );

    let mut dst = initialized(flags, 7, &cfg, BUF_LEN);
    let mut src_1200 = vec![FILL; 1200];
    put_u32(&mut src_1200, AMD64.flags_offset, flags);
    assert_eq!(
        copy_context(&mut dst, flags, &src_1200, &cfg),
        Err(ContextError::OutOfBounds),
        "the source has no CONTEXT_EX block"
    );
}

#[test]
fn ours_copy_bad_chunk_offsets_fail() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | 0x1f | XSTATE_FLAG;
    let ctx = AMD64.context_length;
    let cases = [
        ("destination legacy", true, ctx + 8),
        ("source legacy", false, ctx + 8),
        ("destination XState", true, ctx + 16),
        ("source XState", false, ctx + 16),
    ];
    for (label, in_dst, at) in cases {
        let mut dst = initialized(flags, 7, &cfg, BUF_LEN);
        let mut src = initialized(flags, 7, &cfg, BUF_LEN);
        if in_dst {
            put(&mut dst, at, &i32::MIN.to_le_bytes());
        } else {
            put(&mut src, at, &i32::MIN.to_le_bytes());
        }
        assert_eq!(
            copy_context(&mut dst, flags, &src, &cfg),
            Err(ContextError::OutOfBounds),
            "{label} offset before the buffer start"
        );
    }
}

#[test]
fn ours_copy_short_xstate_header_and_features_fail() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | 0x1f | XSTATE_FLAG;

    let src = initialized(flags, 7, &cfg, BUF_LEN);
    let mut short_dst = initialized(flags, 7, &cfg, BUF_LEN);
    short_dst.truncate(1300);
    assert_eq!(
        copy_context(&mut short_dst, flags, &src, &cfg),
        Err(ContextError::OutOfBounds),
        "the destination header ends at 1344"
    );

    let mut dst = initialized(flags, 7, &cfg, BUF_LEN);
    let mut short_src = initialized(flags, 7, &cfg, BUF_LEN);
    set_extended_features_mask(&mut short_src, flags, 4, &cfg)
        .expect("the source header is in the buffer");
    short_src.truncate(1300);
    assert_eq!(
        copy_context(&mut dst, flags, &short_src, &cfg),
        Err(ContextError::OutOfBounds),
        "the source AVX range ends at 1600"
    );

    let mut dst = initialized(flags, 7, &cfg, BUF_LEN);
    let mut compacted_src = initialized(flags, 0xC, &compact_config(), BUF_LEN);
    compacted_src.truncate(1288);
    assert_eq!(
        copy_context(&mut dst, flags, &compacted_src, &compact_config()),
        Err(ContextError::OutOfBounds),
        "the compaction word of the source is past the end"
    );
}

#[test]
fn ours_copy_selects_legacy_ranges_by_flag() {
    let cfg = synthetic_config();
    let mut dst = initialized(AMD64.flag, 0, &cfg, BUF_LEN);
    let mut src = vec![0xab; BUF_LEN];
    put_u32(&mut src, AMD64.flags_offset, AMD64.flag | 0x1f);
    copy_context(&mut dst, AMD64.flag | 0x1, &src, &cfg)
        .expect("a legacy copy into a plain context");

    assert_eq!(word(&dst, AMD64.flags_offset), AMD64.flag | 0x1);
    assert!(all_are(&dst[0x38..0x3a], 0xab), "flag 1 copies 0x38..0x3a");
    assert_eq!(dst[0x3a], FILL, "0x3a starts a range that is not selected");
    assert!(all_are(&dst[0x42..0x48], 0xab), "flag 1 copies 0x42..0x48");
    assert_eq!(dst[0x48], FILL, "0x48 starts a range that is not selected");
}

#[test]
fn ours_copy_i386_legacy_range() {
    let cfg = synthetic_config();
    let mut dst = initialized(I386.flag, 0, &cfg, BUF_LEN);
    let mut src = vec![0xab; BUF_LEN];
    put_u32(&mut src, I386.flags_offset, I386.flag | 0x1f);
    copy_context(&mut dst, I386.flag | 0x10, &src, &cfg).expect("a legacy copy of an i386 context");

    assert_eq!(word(&dst, I386.flags_offset), I386.flag | 0x10);
    assert!(all_are(&dst[0x4..0x1c], 0xab), "flag 0x10 copies 0x4..0x1c");
    assert_eq!(dst[0x1c], FILL, "0x1c starts a range that is not selected");
}

#[test]
fn ours_copy_xstate_round_trip_copies_avx() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | 0x1f | XSTATE_FLAG;
    let mut src = initialized(flags, 7, &cfg, BUF_LEN);
    set_extended_features_mask(&mut src, flags, 0xff, &cfg).expect("the header is in the buffer");
    src[avx_range(&AMD64)].fill(0x5a);

    let mut dst = initialized(flags, 7, &cfg, BUF_LEN);
    copy_context(&mut dst, flags, &src, &cfg).expect("the XSTATE copy succeeds");
    assert_eq!(extended_features_mask(&dst, flags), Ok(4));
    assert!(
        all_are(&dst[avx_range(&AMD64)], 0x5a),
        "the AVX bytes are copied"
    );
}

#[test]
fn ours_copy_source_mask_zero_copies_no_features() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | 0x1f | XSTATE_FLAG;
    let mut src = initialized(flags, 7, &cfg, BUF_LEN);
    src[avx_range(&AMD64)].fill(0x5a);

    let mut dst = initialized(flags, 7, &cfg, BUF_LEN);
    copy_context(&mut dst, flags, &src, &cfg).expect("a copy with an empty source mask succeeds");
    assert_eq!(extended_features_mask(&dst, flags), Ok(0));
    assert!(
        all_are(&dst[avx_range(&AMD64)], 0),
        "nothing is copied when the source mask is 0"
    );
    assert_eq!(
        locate_extended_feature(&dst, flags, AVX_ID, &cfg),
        Ok(Some(avx_range(&AMD64))),
        "the destination still locates AVX"
    );
}

#[test]
fn ours_dispatcher_runs_first_newest_then_last_oldest() {
    let log = new_log();
    let mut dispatcher = ExceptionDispatcher::new();
    let exception = Exception {
        code: EXCEPTION_ACCESS_VIOLATION,
        address: 0,
    };
    let first_a = dispatcher.add_vectored_handler(
        HandlerOrder::First,
        recorder(&log, "first-a", HandlerResult::ContinueSearch),
    );
    let first_b = dispatcher.add_vectored_handler(
        HandlerOrder::First,
        recorder(&log, "first-b", HandlerResult::ContinueSearch),
    );
    let last_c = dispatcher.add_vectored_handler(
        HandlerOrder::Last,
        recorder(&log, "last-c", HandlerResult::ContinueSearch),
    );
    let last_d = dispatcher.add_vectored_handler(
        HandlerOrder::Last,
        recorder(&log, "last-d", HandlerResult::ContinueSearch),
    );
    assert_eq!(
        dispatcher.call_vectored_handlers(&exception),
        HandlerResult::ContinueSearch
    );
    assert_eq!(
        *log.borrow(),
        ["first-b", "first-a", "last-c", "last-d"],
        "First runs newest first, then Last runs oldest first"
    );
    for handle in [first_a, first_b, last_c, last_d] {
        assert!(dispatcher.remove_vectored_handler(handle));
    }
}

#[test]
fn ours_dispatcher_stops_only_at_continue_execution() {
    let log = new_log();
    let mut dispatcher = ExceptionDispatcher::new();
    let exception = Exception {
        code: EXCEPTION_ACCESS_VIOLATION,
        address: 0,
    };
    let a = dispatcher.add_vectored_handler(
        HandlerOrder::Last,
        recorder(&log, "a", HandlerResult::ExecuteHandler),
    );
    let b = dispatcher.add_vectored_handler(
        HandlerOrder::Last,
        recorder(&log, "b", HandlerResult::ContinueExecution),
    );
    let c = dispatcher.add_vectored_handler(
        HandlerOrder::Last,
        recorder(&log, "c", HandlerResult::ContinueSearch),
    );
    assert_eq!(
        dispatcher.call_vectored_handlers(&exception),
        HandlerResult::ContinueExecution
    );
    assert_eq!(
        *log.borrow(),
        ["a", "b"],
        "ExecuteHandler does not stop the chain, and c is never reached"
    );
    for handle in [a, b, c] {
        assert!(dispatcher.remove_vectored_handler(handle));
    }
}

#[test]
fn ours_dispatcher_removed_handler_is_not_called() {
    let log = new_log();
    let mut dispatcher = ExceptionDispatcher::new();
    let exception = Exception {
        code: EXCEPTION_ACCESS_VIOLATION,
        address: 0,
    };
    let removed = dispatcher.add_vectored_handler(
        HandlerOrder::Last,
        recorder(&log, "removed", HandlerResult::ContinueSearch),
    );
    let kept = dispatcher.add_vectored_handler(
        HandlerOrder::Last,
        recorder(&log, "kept", HandlerResult::ContinueSearch),
    );
    assert!(dispatcher.remove_vectored_handler(removed));
    assert_eq!(
        dispatcher.call_vectored_handlers(&exception),
        HandlerResult::ContinueSearch
    );
    assert_eq!(*log.borrow(), ["kept"]);
    assert!(!dispatcher.remove_vectored_handler(removed));
    assert!(dispatcher.remove_vectored_handler(kept));
}

#[test]
fn ours_dispatcher_rejects_continue_handle_in_vectored_list() {
    let mut dispatcher = ExceptionDispatcher::new();
    let first =
        dispatcher.add_vectored_handler(HandlerOrder::First, |_| HandlerResult::ContinueSearch);
    let continue_handle = dispatcher.add_vectored_continue_handler(|_: &Exception| {});
    assert_ne!(first, continue_handle);
    assert!(!dispatcher.remove_vectored_handler(continue_handle));
    assert!(dispatcher.remove_vectored_handler(first));
    assert!(dispatcher.remove_vectored_continue_handler(continue_handle));
}

#[test]
fn ours_dispatcher_never_calls_continue_handlers() {
    let log = new_log();
    let mut dispatcher = ExceptionDispatcher::new();
    let exception = Exception {
        code: EXCEPTION_ACCESS_VIOLATION,
        address: 0,
    };
    let shared = Rc::clone(&log);
    let continue_handle = dispatcher.add_vectored_continue_handler(move |_: &Exception| {
        shared.borrow_mut().push("continue");
    });
    assert_eq!(
        dispatcher.call_vectored_handlers(&exception),
        HandlerResult::ContinueSearch
    );
    assert_eq!(
        dispatcher.handle_unhandled(&exception),
        UnhandledOutcome::ContinueSearch
    );
    assert!(log.borrow().is_empty(), "continue handlers are not called");
    assert!(dispatcher.remove_vectored_continue_handler(continue_handle));
}

#[test]
fn ours_dispatcher_rejects_foreign_handles() {
    let mut other = ExceptionDispatcher::new();
    let foreign =
        other.add_vectored_handler(HandlerOrder::First, |_| HandlerResult::ContinueSearch);
    let mut dispatcher = ExceptionDispatcher::new();
    assert!(!dispatcher.remove_vectored_handler(foreign));
    assert!(!dispatcher.remove_vectored_continue_handler(foreign));
}

#[test]
fn ours_dispatcher_unhandled_outcomes() {
    let exception = Exception {
        code: EXCEPTION_ACCESS_VIOLATION,
        address: 0x1234,
    };
    let mut dispatcher = ExceptionDispatcher::new();
    assert_eq!(
        dispatcher.handle_unhandled(&exception),
        UnhandledOutcome::ContinueSearch,
        "no filter passes the exception on"
    );

    dispatcher.set_unhandled_filter(|_| HandlerResult::ContinueSearch);
    assert_eq!(
        dispatcher.handle_unhandled(&exception),
        UnhandledOutcome::ContinueSearch
    );

    dispatcher.set_unhandled_filter(|_| HandlerResult::ContinueExecution);
    assert_eq!(
        dispatcher.handle_unhandled(&exception),
        UnhandledOutcome::ContinueExecution
    );

    dispatcher.set_unhandled_filter(|_| HandlerResult::ExecuteHandler);
    assert_eq!(
        dispatcher.handle_unhandled(&exception),
        UnhandledOutcome::Terminate {
            code: EXCEPTION_ACCESS_VIOLATION
        },
        "ExecuteHandler terminates with the exception code"
    );

    dispatcher.clear_unhandled_filter();
    assert_eq!(
        dispatcher.handle_unhandled(&exception),
        UnhandledOutcome::ContinueSearch,
        "clearing the filter restores the default"
    );
}

#[test]
fn ours_dispatcher_default_and_debug() {
    let fresh = format!("{:?}", ExceptionDispatcher::new());
    assert_eq!(format!("{:?}", ExceptionDispatcher::default()), fresh);
    assert!(fresh.contains("unhandled_filter: false"));

    let mut dispatcher = ExceptionDispatcher::new();
    let handle =
        dispatcher.add_vectored_handler(HandlerOrder::First, |_| HandlerResult::ContinueSearch);
    dispatcher.set_unhandled_filter(|_| HandlerResult::ContinueSearch);
    let shown = format!("{dispatcher:?}");
    assert!(shown.contains("first: 1"), "Debug shows the handler count");
    assert!(shown.contains("unhandled_filter: true"));
    assert!(dispatcher.remove_vectored_handler(handle));
}

#[test]
fn ours_guard_passes_value_through() {
    assert_eq!(guard(|| 42_u32), Ok(42));
}

#[test]
fn ours_guard_converts_panic_to_exception() {
    let result = quietly(|| -> u32 { panic!("boom") });
    assert_eq!(
        result,
        Err(Exception {
            code: EXCEPTION_RUST_PANIC,
            address: 0,
        })
    );
}

#[test]
fn ours_guard_converts_index_panic_to_exception() {
    let values: Vec<u32> = (1..=3).collect();
    let result = quietly(|| values[values.len() + 3]);
    assert_eq!(
        result,
        Err(Exception {
            code: EXCEPTION_RUST_PANIC,
            address: 0,
        })
    );
}

#[test]
fn ours_locate_standard_disabled_feature_has_no_range() {
    let cfg = config_from(3, XStateLayout::Standard, 0, &[(2, feat(576, 256))]);
    let buf = initialized(AMD64.flag, 0, &cfg, BUF_LEN);
    assert_eq!(
        locate_extended_feature(&buf, AMD64.flag, AVX_ID, &cfg),
        Ok(None),
        "a feature present in the table but disabled by the CPU has no range"
    );
}

#[test]
fn ours_compacted_copy_copies_each_selected_feature() {
    let cfg = compact_config();
    let flags = AMD64.flag | 0x1f | XSTATE_FLAG;
    let mut src = initialized(flags, 0xC, &cfg, BUF_LEN);
    set_extended_features_mask(&mut src, flags, 0xC, &cfg)
        .expect("the source XSAVE header is available");
    let avx = locate_extended_feature(&src, flags, AVX_ID, &cfg)
        .expect("the AVX range is readable")
        .expect("AVX is present in the compacted source");
    let feature_three = locate_extended_feature(&src, flags, 3, &cfg)
        .expect("feature 3 range is readable")
        .expect("feature 3 is present in the compacted source");
    src[avx.clone()].fill(0x5a);
    src[feature_three.clone()].fill(0x6b);

    let mut dst = initialized(flags, 0xC, &cfg, BUF_LEN);
    copy_context(&mut dst, flags, &src, &cfg).expect("the compacted XSTATE features are copied");
    assert_eq!(
        &dst[avx.clone()],
        &src[avx.clone()],
        "the selected AVX bytes are copied to the compacted destination"
    );
    assert_eq!(
        &dst[feature_three.clone()],
        &src[feature_three.clone()],
        "the following compacted feature is copied as well"
    );
}

#[test]
fn ours_compacted_copy_stops_when_source_feature_is_short() {
    let cfg = compact_config();
    let flags = AMD64.flag | 0x1f | XSTATE_FLAG;
    let mut src = initialized(flags, 0xC, &cfg, BUF_LEN);
    set_extended_features_mask(&mut src, flags, 0xC, &cfg)
        .expect("the source XSAVE header is available");
    put_u32(&mut src, AMD64.context_length + 16 + 4, 64);
    let mut dst = initialized(flags, 0xC, &cfg, BUF_LEN);
    assert_eq!(
        copy_context(&mut dst, flags, &src, &cfg),
        Ok(()),
        "a compacted feature beyond the source XSTATE length is skipped"
    );
}

#[test]
fn ours_compacted_copy_stops_when_destination_feature_is_short() {
    let cfg = compact_config();
    let flags = AMD64.flag | 0x1f | XSTATE_FLAG;
    let mut src = initialized(flags, 0xC, &cfg, BUF_LEN);
    set_extended_features_mask(&mut src, flags, 0xC, &cfg)
        .expect("the source XSAVE header is available");
    let mut dst = initialized(flags, 0xC, &cfg, BUF_LEN);
    put_u32(&mut dst, AMD64.context_length + 16 + 4, 64);
    assert_eq!(
        copy_context(&mut dst, flags, &src, &cfg),
        Ok(()),
        "a compacted feature beyond the destination XSTATE length is skipped"
    );
}

#[test]
fn ours_init_short_buffer_before_flags_does_not_write() {
    let cfg = synthetic_config();
    let mut short = vec![FILL; AMD64.flags_offset];
    assert_eq!(
        initialize_extended_context(&mut short, AMD64.flag, 0, &cfg),
        Err(ContextError::OutOfBounds),
        "the flags word must fit before context initialization can proceed"
    );
    assert!(
        all_are(&short, FILL),
        "a failed flags-word write must leave the short buffer untouched"
    );
}

#[test]
fn ours_locate_extended_feature_returns_none_for_short_xstate_ranges() {
    let standard_cfg = synthetic_config();
    let standard_flags = AMD64.flag | XSTATE_FLAG;
    let mut standard_buf = initialized(standard_flags, 4, &standard_cfg, BUF_LEN);
    put_u32(&mut standard_buf, AMD64.context_length + 16 + 4, 319);
    assert_eq!(
        locate_extended_feature(&standard_buf, standard_flags, AVX_ID, &standard_cfg),
        Ok(None),
        "a standard-layout feature is absent when XSTATE length ends before it"
    );

    let compacted_cfg = compact_config();
    let compacted_flags = AMD64.flag | XSTATE_FLAG;
    let mut compacted_buf = initialized(compacted_flags, 0xC, &compacted_cfg, BUF_LEN);
    put_u32(&mut compacted_buf, AMD64.context_length + 16 + 4, 163);
    assert_eq!(
        locate_extended_feature(&compacted_buf, compacted_flags, AVX_ID, &compacted_cfg),
        Ok(None),
        "a compacted feature is absent when XSTATE length ends before it"
    );
}

#[test]
fn ours_copy_context_rejects_truncated_source_xstate_header() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | XSTATE_FLAG;
    let mut src = initialized(flags, 4, &cfg, BUF_LEN);
    src.truncate(xstate_start(&AMD64) + 7);
    let mut dst = initialized(flags, 4, &cfg, BUF_LEN);
    assert_eq!(
        copy_context(&mut dst, flags, &src, &cfg),
        Err(ContextError::OutOfBounds),
        "copying requires the full source feature-mask word even when its chunk claims enough space"
    );
}

#[test]
fn ours_copy_context_rejects_truncated_destination_feature_range() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | XSTATE_FLAG;
    let mut src = initialized(flags, 4, &cfg, BUF_LEN);
    set_extended_features_mask(&mut src, flags, 4, &cfg)
        .expect("the source XSAVE header is available");
    let mut dst = initialized(flags, 4, &cfg, BUF_LEN);
    dst.truncate(avx_range(&AMD64).start + YMM / 2);
    assert_eq!(
        copy_context(&mut dst, flags, &src, &cfg),
        Err(ContextError::OutOfBounds),
        "copying an enabled feature must fail if its destination bytes are truncated"
    );
}

#[test]
fn ours_copy_context_rejects_legacy_base_outside_destination() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | 0x1f | XSTATE_FLAG;
    let mut dst = initialized(flags, 7, &cfg, BUF_LEN);
    put(
        &mut dst,
        AMD64.context_length + 8,
        &to_i32(BUF_LEN).to_le_bytes(),
    );
    let src = initialized(flags, 7, &cfg, BUF_LEN);
    assert_eq!(
        copy_context(&mut dst, flags, &src, &cfg),
        Err(ContextError::OutOfBounds),
        "copying must fail when the destination legacy base places its flags word outside the buffer"
    );
}

#[test]
fn ours_init_xstate_rejects_a_truncated_context_ex_block() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | XSTATE_FLAG;
    let mut short = vec![FILL; AMD64.context_length + EX_CHUNKS - 1];

    assert_eq!(
        initialize_extended_context(&mut short, flags, 7, &cfg),
        Err(ContextError::OutOfBounds),
        "XState initialization must write the full CONTEXT_EX block before its save area"
    );
    assert_eq!(
        word(&short, AMD64.flags_offset),
        flags,
        "the flags word is written before the truncated CONTEXT_EX block is detected"
    );
    assert_eq!(
        read_context_ex(&short, flags),
        Err(ContextError::OutOfBounds),
        "the missing final CONTEXT_EX byte makes the block unreadable"
    );
}

#[test]
fn ours_xstate_queries_reject_a_truncated_context_ex_block() {
    let cfg = synthetic_config();
    let flags = AMD64.flag | XSTATE_FLAG;
    let mut short = initialized(flags, 4, &cfg, BUF_LEN);
    short.truncate(AMD64.context_length + EX_CHUNKS - 1);

    assert_eq!(
        locate_extended_feature(&short, flags, AVX_ID, &cfg),
        Err(ContextError::OutOfBounds),
        "locating an enabled feature requires all three CONTEXT_EX chunks"
    );
    assert_eq!(
        extended_features_mask(&short, flags),
        Err(ContextError::OutOfBounds),
        "reading the feature mask requires all three CONTEXT_EX chunks"
    );
}
