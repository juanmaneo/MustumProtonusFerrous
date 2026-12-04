//! Safe Rust port of the platform-independent behavior in Wine 11.22's
//! `dlls/xtajit64/cpu.c`, the x86-64 emulation on ARM64 support DLL.
//!
//! This crate ports processor-feature detection, process/thread initialization,
//! processor-information updates, and exports whose only effect is returning
//! success or tracing. Trace output itself is not reproduced. `DllMain`'s attach
//! branch is modeled through a caller-supplied safe callback, not by calling the
//! Windows loader. The process-terminating x64 emulation entrypoints are not
//! implemented.

/// NTSTATUS success code returned by Wine's initialization and map-view exports.
pub const STATUS_SUCCESS: i32 = 0;

/// Windows `DLL_PROCESS_ATTACH` reason value.
pub const DLL_PROCESS_ATTACH: u32 = 1;

/// Models Wine's `DllMain` control flow without making a Windows loader call.
///
/// Wine invokes `LdrDisableThreadCalloutsForDll(instance)` on process attach,
/// ignores its status, and returns `TRUE` for every reason. The callback models
/// that loader operation and is invoked only for process attach.
pub fn dll_main(instance: usize, reason: u32, disable_thread_callouts: impl FnOnce(usize)) -> bool {
    if reason == DLL_PROCESS_ATTACH {
        disable_thread_callouts(instance);
    }
    true
}

/// Initializes the process emulation state.
///
/// Wine's `ProcessInit` export currently performs no work and returns `STATUS_SUCCESS`.
pub const fn process_init() -> i32 {
    STATUS_SUCCESS
}

/// Initializes the thread emulation state.
///
/// Wine's `ThreadInit` export currently performs no work and returns `STATUS_SUCCESS`.
pub const fn thread_init() -> i32 {
    STATUS_SUCCESS
}

/// Windows `PROCESSOR_ARCHITECTURE_AMD64` value used by Wine's updater.
pub const PROCESSOR_ARCHITECTURE_AMD64: u16 = 9;

/// The fields of Wine's `SYSTEM_CPU_INFORMATION` structure.
///
/// `update_processor_information` intentionally changes only the first three
/// fields, matching `UpdateProcessorInformation` in Wine's `cpu.c`.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SystemCpuInformation {
    pub processor_architecture: u16,
    pub processor_level: u16,
    pub processor_revision: u16,
    pub maximum_processors: u16,
    pub processor_feature_bits: u32,
}

/// Applies Wine's fixed x64 processor identity to an information record.
pub fn update_processor_information(info: &mut SystemCpuInformation) {
    info.processor_architecture = PROCESSOR_ARCHITECTURE_AMD64;
    info.processor_level = 21;
    info.processor_revision = 1;
}

/// Wine only traces these cache notifications; it performs no cache operation.
pub fn btcpu64_flush_instruction_cache(_address: usize, _size: usize) {}

/// Wine only traces this memory notification.
pub fn btcpu64_notify_memory_dirty(_address: usize, _size: usize) {}

/// Wine only traces this file-read notification.
pub fn btcpu64_notify_read_file(
    _handle: usize,
    _address: usize,
    _size: usize,
    _is_post: i32,
    _status: i32,
) {
}

/// Wine only traces this cache notification; it performs no cache operation.
pub fn flush_instruction_cache_heavy(_address: usize, _size: usize) {}

/// Wine traces the notification and always returns `STATUS_SUCCESS`.
pub const fn notify_map_view_of_section(
    _unknown_1: usize,
    _address: usize,
    _unknown_2: usize,
    _size: usize,
    _allocation_type: u32,
    _protection: u32,
) -> i32 {
    STATUS_SUCCESS
}

/// Wine only traces this memory-allocation notification.
pub fn notify_memory_alloc(
    _address: usize,
    _size: usize,
    _allocation_type: u32,
    _protection: u32,
    _is_post: i32,
    _status: i32,
) {
}

/// Wine only traces this memory-free notification.
pub fn notify_memory_free(
    _address: usize,
    _size: usize,
    _allocation_type: u32,
    _is_post: i32,
    _status: i32,
) {
}

/// Wine only traces this memory-protection notification.
pub fn notify_memory_protect(
    _address: usize,
    _size: usize,
    _protection: u32,
    _is_post: i32,
    _status: i32,
) {
}

/// Wine only traces this view-unmap notification.
pub fn notify_unmap_view_of_section(_address: usize, _is_post: i32, _status: i32) {}

/// Wine only traces process termination notifications.
pub fn process_term(_handle: usize, _is_post: i32, _status: i32) {}

/// Wine only traces this exception-state notification.
pub fn reset_to_consistent_state(_exception_record: usize, _context: usize, _arm_context: usize) {}

/// Wine only traces thread termination notifications.
pub fn thread_term(_handle: usize, _exit_code: i32) {}

/// Processor feature constants matching Windows `PF_*` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ProcessorFeature {
    /// `PF_COMPARE_EXCHANGE_DOUBLE` (0)
    CompareExchangeDouble = 0,
    /// `PF_MMX_INSTRUCTIONS_AVAILABLE` (1)
    MmxInstructionsAvailable = 1,
    /// `PF_XMMI_INSTRUCTIONS_AVAILABLE` (2)
    XmmiInstructionsAvailable = 2,
    /// `PF_RDTSC_INSTRUCTION_AVAILABLE` (3)
    RdtscInstructionAvailable = 3,
    /// `PF_XMMI64_INSTRUCTIONS_AVAILABLE` (4)
    Xmmi64InstructionsAvailable = 4,
    /// `PF_NX_ENABLED` (5)
    NxEnabled = 5,
    /// `PF_SSE3_INSTRUCTIONS_AVAILABLE` (6)
    Sse3InstructionsAvailable = 6,
    /// `PF_COMPARE_EXCHANGE128` (7)
    CompareExchange128 = 7,
    /// `PF_FASTFAIL_AVAILABLE` (8)
    FastFailAvailable = 8,
    /// `PF_RDTSCP_INSTRUCTION_AVAILABLE` (9)
    RdtscpInstructionAvailable = 9,
    /// `PF_SSSE3_INSTRUCTIONS_AVAILABLE` (10)
    Ssse3InstructionsAvailable = 10,
    /// `PF_SSE4_1_INSTRUCTIONS_AVAILABLE` (11)
    Sse41InstructionsAvailable = 11,
    /// `PF_SSE4_2_INSTRUCTIONS_AVAILABLE` (12)
    Sse42InstructionsAvailable = 12,
}

impl ProcessorFeature {
    /// Returns the feature index as a `u32`.
    pub const fn index(self) -> u32 {
        self as u32
    }
}

/// The set of x86 processor features that are always present on ARM64EC.
/// Matches the `x86_features` bitmask in Wine's `BTCpu64IsProcessorFeaturePresent`.
const X86_FEATURES: u64 = (1u64 << ProcessorFeature::CompareExchangeDouble.index())
    | (1u64 << ProcessorFeature::MmxInstructionsAvailable.index())
    | (1u64 << ProcessorFeature::XmmiInstructionsAvailable.index())
    | (1u64 << ProcessorFeature::RdtscInstructionAvailable.index())
    | (1u64 << ProcessorFeature::Xmmi64InstructionsAvailable.index())
    | (1u64 << ProcessorFeature::NxEnabled.index())
    | (1u64 << ProcessorFeature::Sse3InstructionsAvailable.index())
    | (1u64 << ProcessorFeature::CompareExchange128.index())
    | (1u64 << ProcessorFeature::FastFailAvailable.index())
    | (1u64 << ProcessorFeature::RdtscpInstructionAvailable.index())
    | (1u64 << ProcessorFeature::Ssse3InstructionsAvailable.index())
    | (1u64 << ProcessorFeature::Sse41InstructionsAvailable.index())
    | (1u64 << ProcessorFeature::Sse42InstructionsAvailable.index());

/// Checks if an x86 processor feature is present on ARM64EC.
///
/// This is a direct port of `BTCpu64IsProcessorFeaturePresent` from Wine's `cpu.c`.
/// Returns `true` if `feature < 64` and the corresponding bit is set in the
/// `X86_FEATURES` bitmask.
pub fn is_processor_feature_present(feature: u32) -> bool {
    feature < 64 && (X86_FEATURES & (1u64 << feature)) != 0
}

#[cfg(test)]
mod init_checks;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod behavior_checks;
