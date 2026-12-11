//! Safe model of the pure parts of Wine `dlls/ntdll/unix/system.c`:
//! `NtQuerySystemInformation` for the information classes whose answer
//! depends only on the buffer size and on values the host passes in.
//!
//! Port notes:
//! - The C call takes a raw `info` pointer and a `ULONG size`. Here that pair
//!   is [`QueryBuffer`]: a NULL pointer with a size, or a caller slice.
//! - The returned length is the `Ok` value or the `return_length` carried by
//!   [`InfoError::InfoLengthMismatch`], [`InfoError::InvalidParameter`], and
//!   [`InfoError::AccessViolationWithReturnLength`]. C writes `*ret_size` on
//!   paths that reach the common epilogue and skips it on early returns.
//! - Records are little-endian bytes with the x64 layout. Pointer-sized fields
//!   take 8 bytes, so the basic handle header is 8 bytes and the extended one
//!   is 16. Reserved and unfilled fields are zero when Wine zero-initializes a
//!   record; the leap-second query preserves its three unwritten alignment bytes.
//! - Host values are parameters: the clock, per-CPU counters, CPU information
//!   and brand, basic memory and processor limits, recommended shared-data
//!   alignment, feature bits, interrupt-information rows, handle lists and
//!   logical-processor rows. Nothing is read from the kernel or the wineserver.
//! - [`module_information`] and [`module_information_ex`] return Wine's fixed
//!   fake module list rather than enumerating modules from the host.
//! - [`logical_processor_information`] serializes caller-supplied x64 rows for
//!   `SystemLogicalProcessorInformation`; it does not discover host topology.
//! - [`logical_processor_information_ex`] filters caller-supplied x64 records for
//!   `SystemLogicalProcessorInformationEx`; it does not discover host topology.
//! - The size rules are the C ones. `Exact` is `size == sizeof`, `AtLeast` is
//!   `size >= sizeof`. Time of day copies `min(size, sizeof)` bytes, and the
//!   handle tables fit as many entries as the buffer holds.
//! - [`time_of_day`] writes zero for `TimeZoneId`, as in Wine's zero-initialized
//!   record.
//!
//! # Deviations
//!
//! - [`InfoError::AccessViolation`] has no return length. The
//!   [`InfoError::AccessViolationWithReturnLength`] variant carries the 64-byte
//!   length for `SystemBasicInformation`, the requested prefix length for
//!   `SystemTimeOfDayInformation`, and the full row-array length for
//!   `SystemInterruptInformation`; Wine writes them through `ret_size` at the
//!   common epilogue. Other NULL-buffer errors in this model use the bare variant.
//! - [`InfoError::TooManyEntries`] is not in Wine. The C `Count` fields are
//!   `ULONG` (basic) or `ULONG_PTR` (extended), and a list longer than that
//!   cannot be described. It maps to `STATUS_NO_MEMORY`, the status Wine returns
//!   when its handle table cannot be allocated.
//! - Processor performance takes one record per CPU from the host. C reads
//!   `/proc/stat` and, with no CPU data, fakes values that change on every call.
//!   The fake values are not reproduced.
//! - On x86 and x86_64, a NULL brand-string buffer is reported as
//!   `AccessViolation`; C would crash while copying. Other architectures return
//!   `NotSupported` before inspecting the query.
//!
//! # Out of scope
//!
//! - Live host state: process and thread lists, the handle table contents,
//!   CPUID data, the time zone, the server start time, the CPU count, interrupt
//!   counts, firmware tables, live logical-processor topology, CPU sets, NUMA
//!   maps and battery data.
//! - Host-state discovery for `SystemBasicInformation`, `SystemCpuInformation`,
//!   `SystemPerformanceInformation`, `SystemInterruptInformation` and the
//!   logical-processor and CPU-set classes.
//! - `NtSetSystemInformation`, `NtQueryInformationProcess`,
//!   `NtQueryInformationThread`, `NtPowerInformation` and the
//!   `NtQuerySystemInformationEx` classes other than
//!   `SystemLogicalProcessorInformationEx`.
//! - Locks, threads and debug objects.

use std::fmt;

use crate::ntstatus::{
    NtStatus, STATUS_ACCESS_VIOLATION, STATUS_DATATYPE_MISALIGNMENT, STATUS_INFO_LENGTH_MISMATCH,
    STATUS_INVALID_INFO_CLASS, STATUS_INVALID_PARAMETER, STATUS_NOT_SUPPORTED, STATUS_NO_MEMORY,
};

/// `sizeof(SYSTEM_TIMEOFDAY_INFORMATION)`.
const TIME_OF_DAY_LEN: usize = 48;
/// `sizeof(SYSTEM_BASIC_INFORMATION)` for the x64 layout.
const BASIC_INFORMATION_LEN: usize = 64;
/// `LowestUserAddress` as Wine reports it.
const LOWEST_USER_ADDRESS: u64 = 0x1_0000;
/// `MmLowestPhysicalPage` as Wine reports it.
const LOWEST_PHYSICAL_PAGE: u32 = 1;
/// `sizeof(SYSTEM_CPU_INFORMATION)`.
const SYSTEM_CPU_INFORMATION_LEN: usize = 12;
/// x64 `sizeof(SYSTEM_LOGICAL_PROCESSOR_INFORMATION)`, including union alignment.
const LOGICAL_PROCESSOR_INFORMATION_LEN: usize = 32;
/// The common header size of `SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX` records.
const LOGICAL_PROCESSOR_INFORMATION_EX_HEADER_LEN: usize = 2 * std::mem::size_of::<u32>();
/// `RelationAll`, the selector for every logical-processor relationship.
const LOGICAL_PROCESSOR_RELATIONSHIP_ALL: u32 = 0xffff;
/// `PROCESSOR_ARCHITECTURE_INTEL`.
const PROCESSOR_ARCHITECTURE_INTEL: u16 = 0;
/// `PROCESSOR_ARCHITECTURE_ARM`.
const PROCESSOR_ARCHITECTURE_ARM: u16 = 5;
/// `PROCESSOR_ARCHITECTURE_AMD64`.
const PROCESSOR_ARCHITECTURE_AMD64: u16 = 9;
/// `PROCESSOR_ARCHITECTURE_ARM64`.
const PROCESSOR_ARCHITECTURE_ARM64: u16 = 12;
/// `sizeof(SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION)`.
const PROCESSOR_PERFORMANCE_LEN: usize = 48;
/// x64 `sizeof(SYSTEM_PERFORMANCE_INFORMATION)` in Wine's `winternl.h`.
const SYSTEM_PERFORMANCE_INFORMATION_LEN: usize = 312;
/// `sizeof(SYSTEM_INTERRUPT_INFORMATION)`: six `ULONG` fields.
const INTERRUPT_INFORMATION_LEN: usize = 6 * std::mem::size_of::<u32>();
/// `sizeof(SYSTEM_PROCESSOR_FEATURES_INFORMATION)`.
const PROCESSOR_FEATURES_LEN: usize = 32;
/// `sizeof(SYSTEM_TIME_ADJUSTMENT_QUERY)`.
const TIME_ADJUSTMENT_LEN: usize = 12;
/// `sizeof(SYSTEM_CACHE_INFORMATION)`.
const FILE_CACHE_LEN: usize = 64;
/// `FIELD_OFFSET(SYSTEM_HANDLE_INFORMATION, Handle)`.
const HANDLE_HEADER_LEN: usize = 8;
/// `sizeof(SYSTEM_HANDLE_ENTRY)`.
const HANDLE_ENTRY_LEN: usize = 24;
/// `FIELD_OFFSET(SYSTEM_HANDLE_INFORMATION_EX, Handles)`.
const EXTENDED_HANDLE_HEADER_LEN: usize = 16;
/// `sizeof(SYSTEM_HANDLE_TABLE_ENTRY_INFO_EX)`.
const EXTENDED_HANDLE_ENTRY_LEN: usize = 40;

/// `RegistryQuotaAllowed` as Wine reports it, 32 MB.
const REGISTRY_QUOTA_ALLOWED: u32 = 0x200_0000;
/// `RegistryQuotaUsed` as Wine reports it, 2 MB.
const REGISTRY_QUOTA_USED: u32 = 0x20_0000;
/// `TimeAdjustment` and `TimeIncrement` as Wine reports them, in 100 ns units.
const TIME_ADJUSTMENT: u32 = 156_250;
/// `sizeof(SYSTEM_CODEINTEGRITY_INFORMATION)`: two `ULONG` fields.
const CODE_INTEGRITY_INFORMATION_LEN: usize = std::mem::size_of::<[u32; 2]>();
/// Offset of `CodeIntegrityOptions` after the leading `Length` field.
const CODE_INTEGRITY_OPTIONS_OFFSET: usize = std::mem::size_of::<u32>();
/// `CODEINTEGRITY_OPTION_ENABLED`, the bit Wine's stub writes.
const CODE_INTEGRITY_OPTION_ENABLED: u32 = 0x0001;
/// `MAXIMUM_FILENAME_LENGTH` in Wine's `winternl.h`.
const MODULE_INFORMATION_NAME_LEN: usize = 256;

struct FakeModule {
    image_base_address: u64,
    load_order_index: u16,
    name_offset: u16,
    path: &'static str,
}

const FAKE_MODULES: [FakeModule; 3] = [
    FakeModule {
        image_base_address: 0x1000_0000,
        load_order_index: 0,
        name_offset: 21,
        path: r"\SystemRoot\system32\ntoskrnl.exe",
    },
    FakeModule {
        image_base_address: 0x1020_0000,
        load_order_index: 1,
        name_offset: 21,
        path: r"\SystemRoot\system32\hal.dll",
    },
    FakeModule {
        image_base_address: 0x1040_0000,
        load_order_index: 2,
        name_offset: 29,
        path: r"\SystemRoot\system32\drivers\mountmgr.sys",
    },
];
/// `FIELD_OFFSET(RTL_PROCESS_MODULES, Modules)` for the x64 layout.
const MODULE_INFORMATION_HEADER_LEN: usize = std::mem::size_of::<u64>();
/// `sizeof(RTL_PROCESS_MODULE_INFORMATION)` for the x64 layout.
const MODULE_INFORMATION_ENTRY_LEN: usize = 3 * std::mem::size_of::<u64>()
    + 2 * std::mem::size_of::<u32>()
    + 4 * std::mem::size_of::<u16>()
    + MODULE_INFORMATION_NAME_LEN;
/// `offsetof(RTL_PROCESS_MODULES, Modules[3])` for Wine's fixed fake list.
const MODULE_INFORMATION_LEN: usize =
    MODULE_INFORMATION_HEADER_LEN + FAKE_MODULES.len() * MODULE_INFORMATION_ENTRY_LEN;
/// `BaseInfo` offset in an x64 `RTL_PROCESS_MODULE_INFORMATION_EX`.
const MODULE_INFORMATION_EX_BASE_INFO_OFFSET: usize = std::mem::size_of::<u64>();
/// `sizeof(RTL_PROCESS_MODULE_INFORMATION_EX)` for the x64 layout.
const MODULE_INFORMATION_EX_ENTRY_LEN: usize = MODULE_INFORMATION_EX_BASE_INFO_OFFSET
    + MODULE_INFORMATION_ENTRY_LEN
    + 2 * std::mem::size_of::<u32>()
    + std::mem::size_of::<u64>();
/// `NextOffset` written to each extended module record.
const MODULE_INFORMATION_EX_NEXT_OFFSET: u16 = 320;
/// Required size for three extended records and the final zero `NextOffset`.
const MODULE_INFORMATION_EX_LEN: usize =
    FAKE_MODULES.len() * MODULE_INFORMATION_EX_ENTRY_LEN + std::mem::size_of::<u16>();
/// Image size Wine assigns to every fake module.
const FAKE_MODULE_IMAGE_SIZE: u32 = 0x0020_0000;

/// The length of the CPU brand string buffer, `char cpu_name[49]` in C.
pub const CPU_NAME_LEN: usize = 49;

/// The `info` and `size` pair of a query.
///
/// `Null` is a NULL `info` pointer with the `size` the caller passed. `Bytes` is
/// a caller buffer, and its length is the `size`.
#[derive(Debug)]
pub enum QueryBuffer<'a> {
    /// A NULL `info` pointer.
    Null {
        /// The `size` argument of the query.
        size: usize,
    },
    /// A caller buffer. Its length is the `size` argument.
    Bytes(&'a mut [u8]),
}

impl QueryBuffer<'_> {
    /// Returns the `size` argument of the query.
    pub fn size(&self) -> usize {
        match self {
            Self::Null { size } => *size,
            Self::Bytes(bytes) => bytes.len(),
        }
    }

    /// Returns the address of the buffer, or `0` for a NULL pointer.
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    fn address(&self) -> usize {
        match self {
            Self::Null { .. } => 0,
            Self::Bytes(bytes) => bytes.as_ptr().addr(),
        }
    }
}

/// Failure of a system information query. [`InfoError::status`] gives the
/// NTSTATUS that Wine returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum InfoError {
    /// `STATUS_INFO_LENGTH_MISMATCH`: the buffer is too small. `return_length`
    /// is the length the caller needs, or `0` when Wine reports none.
    InfoLengthMismatch {
        /// The length the caller needs, or `0`.
        return_length: usize,
    },
    /// `STATUS_INVALID_PARAMETER`: a query is missing/short or a supplied
    /// logical-processor record sequence is malformed.
    InvalidParameter {
        /// The length Wine reports. Invalid extended-query parameters report 0.
        return_length: usize,
    },
    /// `STATUS_INVALID_INFO_CLASS`: the requested class is unavailable for the
    /// modeled Wine runtime width. Wine returns before writing `ReturnLength`.
    InvalidInfoClass,
    /// `STATUS_ACCESS_VIOLATION`: the buffer is NULL and the size is valid.
    AccessViolation,
    /// `STATUS_ACCESS_VIOLATION` with a return length written by Wine.
    AccessViolationWithReturnLength {
        /// The length Wine writes to `ReturnLength`.
        return_length: usize,
    },
    /// `STATUS_DATATYPE_MISALIGNMENT`: the buffer address is not 4-byte aligned.
    DatatypeMisalignment,
    /// `STATUS_NOT_SUPPORTED`: the host has no value for this class.
    NotSupported,
    /// The entry count does not fit the `Count` field of the C struct. Not a
    /// Wine status. See the deviations in the module doc.
    TooManyEntries,
}

impl InfoError {
    /// Returns the NTSTATUS code for this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::InfoLengthMismatch { .. } => STATUS_INFO_LENGTH_MISMATCH,
            Self::InvalidParameter { .. } => STATUS_INVALID_PARAMETER,
            Self::InvalidInfoClass => STATUS_INVALID_INFO_CLASS,
            Self::AccessViolation | Self::AccessViolationWithReturnLength { .. } => {
                STATUS_ACCESS_VIOLATION
            }
            Self::DatatypeMisalignment => STATUS_DATATYPE_MISALIGNMENT,
            Self::NotSupported => STATUS_NOT_SUPPORTED,
            Self::TooManyEntries => STATUS_NO_MEMORY,
        }
    }
}

impl fmt::Display for InfoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InfoLengthMismatch { return_length } => {
                write!(
                    f,
                    "information length mismatch, return length {return_length}"
                )
            }
            Self::InvalidParameter { return_length } => {
                write!(
                    f,
                    "invalid information parameter, return length {return_length}"
                )
            }
            Self::InvalidInfoClass => {
                f.write_str("information class is not valid for this runtime")
            }
            Self::AccessViolation => f.write_str("information buffer is NULL"),
            Self::AccessViolationWithReturnLength { return_length } => {
                write!(
                    f,
                    "information buffer is NULL, return length {return_length}"
                )
            }
            Self::DatatypeMisalignment => f.write_str("information buffer is not 4-byte aligned"),
            Self::NotSupported => f.write_str("information class is not supported"),
            Self::TooManyEntries => f.write_str("too many entries for the count field"),
        }
    }
}

impl std::error::Error for InfoError {}

/// The host time fields Wine writes to `SYSTEM_TIMEOFDAY_INFORMATION`. Times
/// are in 100-nanosecond units, as `LARGE_INTEGER` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeOfDay {
    /// `BootTime`.
    pub boot_time: i64,
    /// `SystemTime`.
    pub system_time: i64,
    /// `TimeZoneBias`.
    pub time_zone_bias: i64,
}

/// The host values that Wine's `virtual_get_system_info` reads for
/// `SYSTEM_BASIC_INFORMATION`. Each limit is exclusive, so the highest user
/// address is the limit minus one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BasicInformation {
    /// `PageSize`.
    pub page_size: u32,
    /// `MmHighestPhysicalPage`. Wine's host query reports at least 1.
    pub highest_physical_page: u32,
    /// `AllocationGranularity`.
    pub allocation_granularity: u64,
    /// The exclusive end of the user address space of a native process.
    pub user_space_limit: u64,
    /// The exclusive end of the user address space of a WOW64 process.
    pub wow64_user_space_limit: u64,
    /// `ActiveProcessorsAffinityMask`.
    pub active_processors_affinity_mask: u64,
    /// `NumberOfProcessors`.
    pub number_of_processors: u8,
}

/// The `SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION` fields for one CPU. Times are
/// in 100-nanosecond units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessorPerformance {
    /// `IdleTime`.
    pub idle_time: i64,
    /// `KernelTime`.
    pub kernel_time: i64,
    /// `UserTime`.
    pub user_time: i64,
}

/// The nonzero host-dependent fields that Wine fills in
/// `SYSTEM_PERFORMANCE_INFORMATION`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerformanceInformation {
    /// `IdleTime` in 100-nanosecond units.
    pub idle_time: i64,
    /// `AvailablePages`.
    pub available_pages: u32,
    /// `TotalCommittedPages`.
    pub total_committed_pages: u32,
    /// `TotalCommitLimit`.
    pub total_commit_limit: u32,
}

/// One `SYSTEM_INTERRUPT_INFORMATION` row. Wine fills these six `ULONG`
/// fields with random bytes; callers provide the values for deterministic output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InterruptInformation {
    /// `ContextSwitches`.
    pub context_switches: u32,
    /// `DpcCount`.
    pub dpc_count: u32,
    /// `DpcRate`.
    pub dpc_rate: u32,
    /// `TimeIncrement`.
    pub time_increment: u32,
    /// `DpcBypassCount`.
    pub dpc_bypass_count: u32,
    /// `ApcBypassCount`.
    pub apc_bypass_count: u32,
}

/// The CPU fields Wine returns in `SYSTEM_CPU_INFORMATION`. Host detection is
/// separate; callers provide values for the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessorInformation {
    /// `ProcessorArchitecture`.
    pub processor_architecture: u16,
    /// `ProcessorLevel`.
    pub processor_level: u16,
    /// `ProcessorRevision`.
    pub processor_revision: u16,
    /// `MaximumProcessors`.
    pub maximum_processors: u16,
    /// `ProcessorFeatureBits`.
    pub processor_feature_bits: u32,
}

/// One x64 `SYSTEM_LOGICAL_PROCESSOR_INFORMATION` row.
///
/// The relationship and union values are supplied as-is so callers can model
/// explicit topology without querying the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogicalProcessorInformation {
    /// `ProcessorMask` (`ULONG_PTR` in the x64 layout).
    pub processor_mask: u64,
    /// `Relationship` as its `LOGICAL_PROCESSOR_RELATIONSHIP` value.
    pub relationship: u32,
    /// The row's 16-byte union, represented by its two x64 `Reserved` words.
    /// Interpret the words according to `relationship`; they are written in
    /// little-endian order.
    pub union_words: [u64; 2],
}

/// One `SYSTEM_HANDLE_ENTRY`, the basic handle table record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandleEntry {
    /// `OwnerPid`.
    pub owner_pid: u32,
    /// `ObjectType`.
    pub object_type: u8,
    /// `HandleFlags`, the object attributes.
    pub handle_flags: u8,
    /// `HandleValue`, truncated to 16 bits as in the C struct.
    pub handle_value: u16,
    /// `AccessMask`.
    pub access_mask: u32,
}

/// One `SYSTEM_HANDLE_TABLE_ENTRY_INFO_EX`, the extended handle table record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtendedHandleEntry {
    /// `UniqueProcessId`.
    pub unique_process_id: u64,
    /// `HandleValue`.
    pub handle_value: u64,
    /// `GrantedAccess`.
    pub granted_access: u32,
    /// `ObjectTypeIndex`.
    pub object_type_index: u16,
    /// `HandleAttributes`.
    pub handle_attributes: u32,
}

/// Size rule of a fixed-size record.
enum SizeRule {
    /// `size == sizeof`.
    Exact,
    /// `size >= sizeof`.
    AtLeast,
}

/// Returns the buffer for writing, or `AccessViolation` for a NULL pointer.
fn dest(buf: QueryBuffer<'_>) -> Result<&mut [u8], InfoError> {
    match buf {
        QueryBuffer::Null { .. } => Err(InfoError::AccessViolation),
        QueryBuffer::Bytes(bytes) => Ok(bytes),
    }
}

/// Copies `record` to the front of `dst`. Stops at the shorter of the two, so
/// a short buffer gets a prefix of the record.
fn copy_into(dst: &mut [u8], record: &[u8]) {
    for (d, s) in dst.iter_mut().zip(record) {
        *d = *s;
    }
}

fn copy_out(buf: QueryBuffer<'_>, record: &[u8]) -> Result<(), InfoError> {
    copy_into(dest(buf)?, record);
    Ok(())
}

/// The rule shared by the fixed-size classes: check the size, then copy the
/// record. A size mismatch wins over a NULL pointer, as in the C code.
fn fixed(buf: QueryBuffer<'_>, rule: SizeRule, record: &[u8]) -> Result<usize, InfoError> {
    let len = record.len();
    let fits = match rule {
        SizeRule::Exact => buf.size() == len,
        SizeRule::AtLeast => buf.size() >= len,
    };
    if !fits {
        return Err(InfoError::InfoLengthMismatch { return_length: len });
    }
    copy_out(buf, record)?;
    Ok(len)
}

/// The rule shared by the handle table classes. `header` and `entry` are the
/// C header and entry sizes. The buffer must hold one entry past the header,
/// which is `sizeof` of the C struct. A list that does not fit reports the
/// length the whole list needs.
fn table<T>(
    buf: QueryBuffer<'_>,
    header: usize,
    entry: usize,
    entries: &[T],
    encode: fn(&[T]) -> Result<Vec<u8>, InfoError>,
) -> Result<usize, InfoError> {
    let size = buf.size();
    if size < header + entry {
        return Err(InfoError::InfoLengthMismatch { return_length: 0 });
    }
    let dst = dest(buf)?;
    let len = header + entry * entries.len();
    let capacity = (size - header) / entry;
    if entries.len() > capacity {
        return Err(InfoError::InfoLengthMismatch { return_length: len });
    }
    copy_into(dst, &encode(entries)?);
    Ok(len)
}

/// Encodes `SYSTEM_TIMEOFDAY_INFORMATION`.
fn encode_time_of_day(time: TimeOfDay) -> Vec<u8> {
    let mut out = Vec::with_capacity(TIME_OF_DAY_LEN);
    out.extend_from_slice(&time.boot_time.to_le_bytes());
    out.extend_from_slice(&time.system_time.to_le_bytes());
    out.extend_from_slice(&time.time_zone_bias.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes());
    out.resize(TIME_OF_DAY_LEN, 0);
    out
}

/// Encodes one `SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION`.
fn encode_processor_performance(cpu: ProcessorPerformance) -> Vec<u8> {
    let mut out = Vec::with_capacity(PROCESSOR_PERFORMANCE_LEN);
    out.extend_from_slice(&cpu.idle_time.to_le_bytes());
    out.extend_from_slice(&cpu.kernel_time.to_le_bytes());
    out.extend_from_slice(&cpu.user_time.to_le_bytes());
    out.resize(PROCESSOR_PERFORMANCE_LEN, 0);
    out
}

/// Encodes one `SYSTEM_INTERRUPT_INFORMATION` row.
fn encode_interrupt_information(record: InterruptInformation) -> [u8; INTERRUPT_INFORMATION_LEN] {
    let mut out = [0; INTERRUPT_INFORMATION_LEN];
    let fields = [
        record.context_switches,
        record.dpc_count,
        record.dpc_rate,
        record.time_increment,
        record.dpc_bypass_count,
        record.apc_bypass_count,
    ];
    let (chunks, _) = out.as_chunks_mut::<{ std::mem::size_of::<u32>() }>();
    for (chunk, value) in chunks.iter_mut().zip(fields) {
        chunk.copy_from_slice(&value.to_le_bytes());
    }
    out
}

/// Encodes one x64 `SYSTEM_LOGICAL_PROCESSOR_INFORMATION` row.
fn encode_logical_processor_record(record: LogicalProcessorInformation, out: &mut [u8]) {
    out[..8].copy_from_slice(&record.processor_mask.to_le_bytes());
    out[8..12].copy_from_slice(&record.relationship.to_le_bytes());
    out[12..16].fill(0);
    out[16..24].copy_from_slice(&record.union_words[0].to_le_bytes());
    out[24..32].copy_from_slice(&record.union_words[1].to_le_bytes());
}

/// Encodes `SYSTEM_HANDLE_INFORMATION`: the `Count` field, then the entries.
fn encode_handle_information(handles: &[HandleEntry]) -> Result<Vec<u8>, InfoError> {
    let count = u32::try_from(handles.len()).map_err(|_| InfoError::TooManyEntries)?;
    let mut out = count.to_le_bytes().to_vec();
    out.resize(HANDLE_HEADER_LEN, 0);
    for handle in handles {
        out.extend_from_slice(&handle.owner_pid.to_le_bytes());
        out.push(handle.object_type);
        out.push(handle.handle_flags);
        out.extend_from_slice(&handle.handle_value.to_le_bytes());
        out.extend_from_slice(&[0; 8]);
        out.extend_from_slice(&handle.access_mask.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
    }
    Ok(out)
}

/// Encodes `SYSTEM_HANDLE_INFORMATION_EX`: `NumberOfHandles`, `Reserved`, then
/// the entries.
fn encode_extended_handle_information(
    handles: &[ExtendedHandleEntry],
) -> Result<Vec<u8>, InfoError> {
    let count = u64::try_from(handles.len()).map_err(|_| InfoError::TooManyEntries)?;
    let mut out = count.to_le_bytes().to_vec();
    out.extend_from_slice(&[0; 8]);
    for handle in handles {
        out.extend_from_slice(&[0; 8]);
        out.extend_from_slice(&handle.unique_process_id.to_le_bytes());
        out.extend_from_slice(&handle.handle_value.to_le_bytes());
        out.extend_from_slice(&handle.granted_access.to_le_bytes());
        out.extend_from_slice(&[0; 2]);
        out.extend_from_slice(&handle.object_type_index.to_le_bytes());
        out.extend_from_slice(&handle.handle_attributes.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
    }
    Ok(out)
}

/// Encodes one Wine fake `RTL_PROCESS_MODULE_INFORMATION` record.
fn encode_fake_module_record(module: &FakeModule) -> [u8; MODULE_INFORMATION_ENTRY_LEN] {
    let mut out = [0; MODULE_INFORMATION_ENTRY_LEN];
    let image_base_start = 2 * std::mem::size_of::<u64>();
    out[image_base_start..image_base_start + std::mem::size_of::<u64>()]
        .copy_from_slice(&module.image_base_address.to_le_bytes());

    let image_size_start = 3 * std::mem::size_of::<u64>();
    out[image_size_start..image_size_start + std::mem::size_of::<u32>()]
        .copy_from_slice(&FAKE_MODULE_IMAGE_SIZE.to_le_bytes());

    let load_order_start = image_size_start + 2 * std::mem::size_of::<u32>();
    out[load_order_start..load_order_start + std::mem::size_of::<u16>()]
        .copy_from_slice(&module.load_order_index.to_le_bytes());
    let load_count_start = load_order_start + 2 * std::mem::size_of::<u16>();
    out[load_count_start..load_count_start + std::mem::size_of::<u16>()]
        .copy_from_slice(&1_u16.to_le_bytes());
    let name_offset_start = load_count_start + std::mem::size_of::<u16>();
    out[name_offset_start..name_offset_start + std::mem::size_of::<u16>()]
        .copy_from_slice(&module.name_offset.to_le_bytes());

    let name_start = name_offset_start + std::mem::size_of::<u16>();
    copy_into(
        &mut out[name_start..name_start + MODULE_INFORMATION_NAME_LEN],
        module.path.as_bytes(),
    );
    out
}

/// Encodes Wine's basic fixed fake module list.
fn encode_module_information() -> Vec<u8> {
    let mut out = vec![0; MODULE_INFORMATION_LEN];
    out[..std::mem::size_of::<u32>()].copy_from_slice(&3_u32.to_le_bytes());

    for (index, module) in FAKE_MODULES.iter().enumerate() {
        let entry_start = MODULE_INFORMATION_HEADER_LEN + index * MODULE_INFORMATION_ENTRY_LEN;
        out[entry_start..entry_start + MODULE_INFORMATION_ENTRY_LEN]
            .copy_from_slice(&encode_fake_module_record(module));
    }

    out
}

/// Encodes Wine's extended linked list, including its final zero `NextOffset`.
fn encode_module_information_ex() -> Vec<u8> {
    let mut out = vec![0; MODULE_INFORMATION_EX_LEN];

    for (index, module) in FAKE_MODULES.iter().enumerate() {
        let entry_start = index * MODULE_INFORMATION_EX_ENTRY_LEN;
        out[entry_start..entry_start + std::mem::size_of::<u16>()]
            .copy_from_slice(&MODULE_INFORMATION_EX_NEXT_OFFSET.to_le_bytes());

        let base_info_start = entry_start + MODULE_INFORMATION_EX_BASE_INFO_OFFSET;
        out[base_info_start..base_info_start + MODULE_INFORMATION_ENTRY_LEN]
            .copy_from_slice(&encode_fake_module_record(module));
    }

    out
}

/// `SystemTimeOfDayInformation` (class 3). The record is 48 bytes. A buffer
/// smaller than that gets a prefix of the record, and the length is the buffer
/// size. A larger buffer is a mismatch with no return length.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] with `return_length` 0 when the
/// size is over 48, and [`InfoError::AccessViolationWithReturnLength`] with the
/// requested size for a NULL buffer.
pub fn time_of_day(buf: QueryBuffer<'_>, time: TimeOfDay) -> Result<usize, InfoError> {
    let size = buf.size();
    if size > TIME_OF_DAY_LEN {
        return Err(InfoError::InfoLengthMismatch { return_length: 0 });
    }
    if matches!(&buf, QueryBuffer::Null { .. }) {
        return Err(InfoError::AccessViolationWithReturnLength {
            return_length: size,
        });
    }
    copy_out(buf, &encode_time_of_day(time))?;
    Ok(size)
}

/// `SystemBasicInformation` (class 0). `SystemEmulationBasicInformation`
/// (class 62) uses the same record, with the process's WOW64 state as `wow64`.
/// Wine chooses the user-space limit with that flag, so class 0 passes `false`.
///
/// `MmNumberOfPhysicalPages` is `highest_physical_page - 1` in unsigned
/// arithmetic, as in C. `KeMaximumIncrement` is zero, which is Wine's FIXME.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] with `return_length` 64 unless the
/// size is exactly 64, and [`InfoError::AccessViolationWithReturnLength`] for a
/// NULL buffer of that size.
pub fn basic_information(
    buf: QueryBuffer<'_>,
    host: BasicInformation,
    wow64: bool,
) -> Result<usize, InfoError> {
    let user_space_limit = if wow64 {
        host.wow64_user_space_limit
    } else {
        host.user_space_limit
    };
    let mut record = Vec::with_capacity(BASIC_INFORMATION_LEN);
    record.extend_from_slice(&[0; 8]);
    record.extend_from_slice(&host.page_size.to_le_bytes());
    record.extend_from_slice(
        &host
            .highest_physical_page
            .wrapping_sub(LOWEST_PHYSICAL_PAGE)
            .to_le_bytes(),
    );
    record.extend_from_slice(&LOWEST_PHYSICAL_PAGE.to_le_bytes());
    record.extend_from_slice(&host.highest_physical_page.to_le_bytes());
    record.extend_from_slice(&host.allocation_granularity.to_le_bytes());
    record.extend_from_slice(&LOWEST_USER_ADDRESS.to_le_bytes());
    record.extend_from_slice(&user_space_limit.wrapping_sub(1).to_le_bytes());
    record.extend_from_slice(&host.active_processors_affinity_mask.to_le_bytes());
    record.push(host.number_of_processors);
    record.resize(BASIC_INFORMATION_LEN, 0);
    let return_length = record.len();
    if matches!(&buf, QueryBuffer::Null { size } if *size == return_length) {
        return Err(InfoError::AccessViolationWithReturnLength { return_length });
    }
    fixed(buf, SizeRule::Exact, &record)
}

/// `SystemNativeBasicInformation` (class 114). Wine returns
/// `STATUS_INVALID_INFO_CLASS` when Wine's ntdll Unix runtime is not 64-bit;
/// otherwise the class falls through to `SystemBasicInformation` and serializes
/// the native values from `host`. This depends on the runtime width, not the
/// Windows caller's bitness: a WOW64 caller under 64-bit Wine can query it. No
/// host information is discovered here.
///
/// # Errors
///
/// Returns [`InfoError::InvalidInfoClass`] when Wine's ntdll Unix runtime is
/// not 64-bit (`is_win64` is false). When it is true, returns the same size and
/// NULL-buffer errors as [`basic_information`].
pub fn native_basic_information(
    buf: QueryBuffer<'_>,
    host: BasicInformation,
    is_win64: bool,
) -> Result<usize, InfoError> {
    if !is_win64 {
        return Err(InfoError::InvalidInfoClass);
    }
    basic_information(buf, host, false)
}

/// `SystemCpuInformation` (class 1). The caller supplies Wine's host-derived
/// CPU fields. The 12-byte record contains four `USHORT`s and one `ULONG`.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] with `return_length` 12 when the
/// buffer is shorter than 12, and [`InfoError::AccessViolation`] for a NULL
/// buffer of sufficient length.
pub fn processor_information(
    buf: QueryBuffer<'_>,
    info: ProcessorInformation,
) -> Result<usize, InfoError> {
    let mut record = Vec::with_capacity(SYSTEM_CPU_INFORMATION_LEN);
    record.extend_from_slice(&info.processor_architecture.to_le_bytes());
    record.extend_from_slice(&info.processor_level.to_le_bytes());
    record.extend_from_slice(&info.processor_revision.to_le_bytes());
    record.extend_from_slice(&info.maximum_processors.to_le_bytes());
    record.extend_from_slice(&info.processor_feature_bits.to_le_bytes());
    fixed(buf, SizeRule::AtLeast, &record)
}

/// `SystemEmulationProcessorInformation` (class 63). Wine maps the native
/// architecture to its 32-bit emulation architecture in a 64-bit process:
/// AMD64 to Intel and ARM64 to ARM. `is_win64` is supplied by the caller using
/// Wine's process-width check; it is not inferred from the host target.
///
/// # Errors
///
/// Returns the same size and NULL-buffer errors as [`processor_information`].
pub fn emulation_processor_information(
    buf: QueryBuffer<'_>,
    cpu: ProcessorInformation,
    is_win64: bool,
) -> Result<usize, InfoError> {
    let mut emulated_cpu = cpu;
    if is_win64 {
        emulated_cpu.processor_architecture = match cpu.processor_architecture {
            PROCESSOR_ARCHITECTURE_AMD64 => PROCESSOR_ARCHITECTURE_INTEL,
            PROCESSOR_ARCHITECTURE_ARM64 => PROCESSOR_ARCHITECTURE_ARM,
            architecture => architecture,
        };
    }
    processor_information(buf, emulated_cpu)
}

/// `SystemPerformanceInformation` (class 2). Wine zero-initializes the whole
/// record, then fills `IdleTime`, `AvailablePages`, `TotalCommittedPages`, and
/// `TotalCommitLimit` from host state. Those fields are supplied explicitly;
/// the rest of Wine's 312-byte x64 record remains zero.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] with return length 312 when the
/// buffer is shorter than the record, and [`InfoError::AccessViolation`] for a
/// NULL buffer of sufficient length.
pub fn performance_information(
    buf: QueryBuffer<'_>,
    info: PerformanceInformation,
) -> Result<usize, InfoError> {
    let mut record = Vec::with_capacity(SYSTEM_PERFORMANCE_INFORMATION_LEN);
    record.extend_from_slice(&info.idle_time.to_le_bytes());
    // IdleTime is followed by three zeroed LARGE_INTEGER transfer counts.
    record.resize(4 * std::mem::size_of::<u64>(), 0);
    // The three operation counts before AvailablePages are zero as well.
    record.extend_from_slice(&[0; 3 * std::mem::size_of::<u32>()]);
    record.extend_from_slice(&info.available_pages.to_le_bytes());
    record.extend_from_slice(&info.total_committed_pages.to_le_bytes());
    record.extend_from_slice(&info.total_commit_limit.to_le_bytes());
    record.resize(SYSTEM_PERFORMANCE_INFORMATION_LEN, 0);
    fixed(buf, SizeRule::AtLeast, &record)
}

/// `SystemProcessorPerformanceInformation` (class 8). The buffer holds
/// `size / 48` CPU records. The result is the first `min(size / 48, cpus)`
/// records.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] with `return_length` 0 when the
/// buffer holds no record, and [`InfoError::AccessViolation`] for a NULL buffer
/// that holds at least one record.
pub fn processor_performance(
    buf: QueryBuffer<'_>,
    cpus: &[ProcessorPerformance],
) -> Result<usize, InfoError> {
    let out_cpus = buf.size() / PROCESSOR_PERFORMANCE_LEN;
    if out_cpus == 0 {
        return Err(InfoError::InfoLengthMismatch { return_length: 0 });
    }
    let count = out_cpus.min(cpus.len());
    let len = count * PROCESSOR_PERFORMANCE_LEN;
    let mut bytes = Vec::with_capacity(len);
    for cpu in cpus.iter().take(count) {
        bytes.extend(encode_processor_performance(*cpu));
    }
    copy_out(buf, &bytes)?;
    Ok(len)
}

/// `SystemInterruptInformation` (class 23). Writes one supplied 24-byte row
/// per CPU. Wine fills these rows using `get_random`; `cpus` supplies those
/// host-dependent bytes explicitly so callers can produce deterministic output.
/// A larger buffer is accepted and its trailing bytes are left untouched.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] with the full row-array length
/// when the buffer is too small, and [`InfoError::AccessViolationWithReturnLength`]
/// with that length when a NULL buffer is large enough.
pub fn interrupt_information(
    buf: QueryBuffer<'_>,
    cpus: &[InterruptInformation],
) -> Result<usize, InfoError> {
    let len = cpus.len() * INTERRUPT_INFORMATION_LEN;
    if buf.size() < len {
        return Err(InfoError::InfoLengthMismatch { return_length: len });
    }

    let output = match buf {
        QueryBuffer::Null { .. } => {
            return Err(InfoError::AccessViolationWithReturnLength { return_length: len });
        }
        QueryBuffer::Bytes(output) => output,
    };
    let (rows, _) = output[..len].as_chunks_mut::<INTERRUPT_INFORMATION_LEN>();
    for (cpu, row) in cpus.iter().zip(rows) {
        row.copy_from_slice(&encode_interrupt_information(*cpu));
    }
    Ok(len)
}

/// `SystemLogicalProcessorInformation` (class 73). Writes the supplied x64
/// rows in order. Each row is 32 bytes: `ProcessorMask`, `Relationship`, four
/// alignment bytes, then the 16-byte union. No host topology is queried.
///
/// Wine requires enough space for every row, accepts larger buffers, and
/// reports the complete required length when the buffer is too small. On
/// success, the return value is that required length. As with the other query
/// APIs here, [`InfoError::AccessViolation`] does not carry the return length
/// that Wine writes on a NULL-buffer error.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] with the full row-array length
/// when the buffer is too small, and [`InfoError::AccessViolation`] when a
/// NULL buffer is large enough.
pub fn logical_processor_information(
    buf: QueryBuffer<'_>,
    records: &[LogicalProcessorInformation],
) -> Result<usize, InfoError> {
    let len = records.len() * LOGICAL_PROCESSOR_INFORMATION_LEN;
    if buf.size() < len {
        return Err(InfoError::InfoLengthMismatch { return_length: len });
    }

    let output = dest(buf)?;
    let (output_rows, _remainder) = output.as_chunks_mut::<LOGICAL_PROCESSOR_INFORMATION_LEN>();
    for (record, row_bytes) in records.iter().zip(output_rows) {
        encode_logical_processor_record(*record, row_bytes);
    }
    Ok(len)
}

fn logical_processor_information_ex_record_at(
    records: &[u8],
    record_start: usize,
) -> Result<(u32, usize, usize), InfoError> {
    let invalid_parameter = InfoError::InvalidParameter { return_length: 0 };
    let header_end = match record_start.checked_add(LOGICAL_PROCESSOR_INFORMATION_EX_HEADER_LEN) {
        Some(end) => end,
        None => return Err(invalid_parameter),
    };
    let header = match records.get(record_start..header_end) {
        Some(bytes) => bytes,
        None => return Err(invalid_parameter),
    };
    let relationship = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let record_size_u32 = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
    let record_size = match usize::try_from(record_size_u32) {
        Ok(size) => size,
        Err(_) => return Err(invalid_parameter),
    };
    if record_size < LOGICAL_PROCESSOR_INFORMATION_EX_HEADER_LEN {
        return Err(invalid_parameter);
    }
    let record_end = match record_start.checked_add(record_size) {
        Some(end) => end,
        None => return Err(invalid_parameter),
    };
    if records.get(record_start..record_end).is_none() {
        return Err(invalid_parameter);
    }
    Ok((relationship, record_size, record_end))
}

/// `SystemLogicalProcessorInformationEx` (class 107). `query` is the native
/// relationship selector as bytes; its first DWORD is read little-endian and
/// any trailing query bytes are ignored. `records` is a contiguous sequence of
/// x64 records whose common header is `Relationship`, `Size`, followed by opaque
/// relationship-specific bytes. The record payloads are copied without change.
///
/// Wine returns the sum of selected record sizes. When the output is too small,
/// it copies only complete records that fit, then returns
/// [`InfoError::InfoLengthMismatch`] with the full required size. A missing or
/// short selector returns [`InfoError::InvalidParameter`] with return length 0.
/// Malformed supplied records are also rejected before writing so the safe
/// model cannot read outside the caller's record slice. No host topology is
/// discovered.
///
/// # Errors
///
/// Returns [`InfoError::InvalidParameter`] for a missing/short query or malformed
/// record sequence, [`InfoError::InfoLengthMismatch`] when the output is too
/// small, and [`InfoError::AccessViolation`] when a NULL output would receive a
/// complete record.
pub fn logical_processor_information_ex(
    buf: QueryBuffer<'_>,
    query: Option<&[u8]>,
    records: &[u8],
) -> Result<usize, InfoError> {
    let query_bytes = match query {
        Some(bytes) if bytes.len() >= std::mem::size_of::<u32>() => bytes,
        _ => {
            return Err(InfoError::InvalidParameter { return_length: 0 });
        }
    };
    let relationship = u32::from_le_bytes([
        query_bytes[0],
        query_bytes[1],
        query_bytes[2],
        query_bytes[3],
    ]);

    let invalid_parameter = InfoError::InvalidParameter { return_length: 0 };
    let mut required_length = 0_usize;
    let mut record_start = 0_usize;
    while record_start < records.len() {
        let (record_relationship, record_size, record_end) =
            logical_processor_information_ex_record_at(records, record_start)?;
        if relationship == LOGICAL_PROCESSOR_RELATIONSHIP_ALL || relationship == record_relationship
        {
            required_length = match required_length.checked_add(record_size) {
                Some(length) => length,
                None => return Err(invalid_parameter),
            };
        }
        record_start = record_end;
    }

    let buffer_size = buf.size();
    let mut output = match buf {
        QueryBuffer::Null { .. } => None,
        QueryBuffer::Bytes(bytes) => Some(bytes),
    };
    let mut source_offset = 0_usize;
    let mut destination_offset = 0_usize;
    while source_offset < records.len() {
        let (record_relationship, record_size, record_end) =
            logical_processor_information_ex_record_at(records, source_offset)?;
        if relationship == LOGICAL_PROCESSOR_RELATIONSHIP_ALL || relationship == record_relationship
        {
            let destination_end = match destination_offset.checked_add(record_size) {
                Some(end) => end,
                None => return Err(invalid_parameter),
            };
            if destination_end <= buffer_size {
                let output_buffer = match output.as_deref_mut() {
                    Some(bytes) => bytes,
                    None => return Err(InfoError::AccessViolation),
                };
                let destination = match output_buffer.get_mut(destination_offset..destination_end) {
                    Some(bytes) => bytes,
                    None => return Err(InfoError::AccessViolation),
                };
                let record = match records.get(source_offset..record_end) {
                    Some(bytes) => bytes,
                    None => return Err(invalid_parameter),
                };
                copy_into(destination, record);
            }
            destination_offset = destination_end;
        }
        source_offset = record_end;
    }

    if buffer_size < required_length {
        return Err(InfoError::InfoLengthMismatch {
            return_length: required_length,
        });
    }
    Ok(required_length)
}

/// `SystemRecommendedSharedDataAlignment` (class 58). Wine reports 32 on ARM,
/// 128 on AArch64, and 64 otherwise; `alignment` supplies that host value. A
/// buffer of at least four bytes receives one `DWORD` in its first four bytes.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] with `return_length` 4 when the
/// buffer is shorter than four bytes, and [`InfoError::AccessViolation`] for a
/// NULL buffer of sufficient length.
pub fn recommended_shared_data_alignment(
    buf: QueryBuffer<'_>,
    alignment: u32,
) -> Result<usize, InfoError> {
    fixed(buf, SizeRule::AtLeast, &alignment.to_le_bytes())
}

/// `SystemCodeIntegrityInformation` (class 103). Wine's current FIXME stub
/// writes `CODEINTEGRITY_OPTION_ENABLED` to `CodeIntegrityOptions`. It neither
/// validates nor overwrites the caller's `Length` field, and leaves bytes after
/// the structure untouched.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] with `return_length` 8 when the
/// buffer is shorter than the structure, and [`InfoError::AccessViolation`] for
/// a NULL buffer of sufficient length.
pub fn code_integrity_information(buf: QueryBuffer<'_>) -> Result<usize, InfoError> {
    if buf.size() < CODE_INTEGRITY_INFORMATION_LEN {
        return Err(InfoError::InfoLengthMismatch {
            return_length: CODE_INTEGRITY_INFORMATION_LEN,
        });
    }

    let output = match buf {
        QueryBuffer::Null { .. } => return Err(InfoError::AccessViolation),
        QueryBuffer::Bytes(output) => output,
    };
    output[CODE_INTEGRITY_OPTIONS_OFFSET..CODE_INTEGRITY_INFORMATION_LEN]
        .copy_from_slice(&CODE_INTEGRITY_OPTION_ENABLED.to_le_bytes());
    Ok(CODE_INTEGRITY_INFORMATION_LEN)
}

/// `SystemModuleInformation` (class 11). Returns Wine's fixed three-module
/// list in the x64 `RTL_PROCESS_MODULES` layout; it does not enumerate host
/// modules.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] with the full list length when the
/// buffer is too small, and [`InfoError::AccessViolation`] for a NULL buffer of
/// sufficient length.
pub fn module_information(buf: QueryBuffer<'_>) -> Result<usize, InfoError> {
    fixed(buf, SizeRule::AtLeast, &encode_module_information())
}

/// `SystemModuleInformationEx` (class 77). Returns the same fixed fake module
/// list as [`module_information`], linked by each record's `NextOffset` and
/// terminated by a final zero `NextOffset` in the x64 layout.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] with `return_length` 962 when the
/// buffer is too small, and [`InfoError::AccessViolation`] for a NULL buffer of
/// sufficient length.
pub fn module_information_ex(buf: QueryBuffer<'_>) -> Result<usize, InfoError> {
    fixed(buf, SizeRule::AtLeast, &encode_module_information_ex())
}

/// `SystemKernelDebuggerInformation` (class 35). The record is 2 bytes:
/// `DebuggerEnabled` is `FALSE` and `DebuggerNotPresent` is `TRUE`.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] when the size is under 2, and
/// [`InfoError::AccessViolation`] for a NULL buffer.
pub fn kernel_debugger_information(buf: QueryBuffer<'_>) -> Result<usize, InfoError> {
    fixed(buf, SizeRule::AtLeast, &[0, 1])
}

/// `SystemKernelDebuggerInformationEx` (class 149). The record is 3 bytes, all
/// `FALSE`.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] when the size is under 3, and
/// [`InfoError::AccessViolation`] for a NULL buffer.
pub fn kernel_debugger_information_ex(buf: QueryBuffer<'_>) -> Result<usize, InfoError> {
    fixed(buf, SizeRule::AtLeast, &[0, 0, 0])
}

/// `SystemTimeAdjustmentInformation` (class 28). The record is 12 bytes:
/// `TimeAdjustment` and `TimeIncrement` are 156250, and the adjustment is
/// enabled.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] unless the size is exactly 12, and
/// [`InfoError::AccessViolation`] for a NULL buffer.
pub fn time_adjustment_query(buf: QueryBuffer<'_>) -> Result<usize, InfoError> {
    let mut record = Vec::with_capacity(TIME_ADJUSTMENT_LEN);
    record.extend_from_slice(&TIME_ADJUSTMENT.to_le_bytes());
    record.extend_from_slice(&TIME_ADJUSTMENT.to_le_bytes());
    record.push(1);
    record.resize(TIME_ADJUSTMENT_LEN, 0);
    fixed(buf, SizeRule::Exact, &record)
}

/// `SystemLeapSecondInformation` (class 206). The record is 8 bytes:
/// `Enabled` is `TRUE` at offset 0, and `Flags` is `0` at offset 4. Wine writes
/// these fields individually, leaving the alignment bytes at offsets 1 through
/// 3 unchanged.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] with return length 8 when the size
/// is under 8, and [`InfoError::AccessViolation`] for a NULL buffer of sufficient
/// size.
pub fn leap_second_information(buf: QueryBuffer<'_>) -> Result<usize, InfoError> {
    if buf.size() < 8 {
        return Err(InfoError::InfoLengthMismatch { return_length: 8 });
    }

    let output = dest(buf)?;
    output[0] = 1;
    output[4..8].copy_from_slice(&0_u32.to_le_bytes());
    Ok(8)
}

/// `SystemRegistryQuotaInformation` (class 37). The record is 16 bytes: the
/// allowed and used quota as 32-bit values, then a 64-bit `Reserved1` field.
/// Wine fakes these values.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] when the size is under 16, and
/// [`InfoError::AccessViolation`] for a NULL buffer.
pub fn registry_quota_information(buf: QueryBuffer<'_>) -> Result<usize, InfoError> {
    let mut record = Vec::with_capacity(16);
    record.extend_from_slice(&REGISTRY_QUOTA_ALLOWED.to_le_bytes());
    record.extend_from_slice(&REGISTRY_QUOTA_USED.to_le_bytes());
    record.extend_from_slice(&0x20_0000_u64.to_le_bytes());
    fixed(buf, SizeRule::AtLeast, &record)
}

/// `SystemProcessorFeaturesInformation` (class 154). The record is 32 bytes:
/// `ProcessorFeatureBits`, then three reserved words that are zero.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] when the size is under 32, and
/// [`InfoError::AccessViolation`] for a NULL buffer.
pub fn processor_features(buf: QueryBuffer<'_>, feature_bits: u64) -> Result<usize, InfoError> {
    let mut record = feature_bits.to_le_bytes().to_vec();
    record.resize(PROCESSOR_FEATURES_LEN, 0);
    fixed(buf, SizeRule::AtLeast, &record)
}

/// `SystemProcessorFeaturesBitMapInformation` (class 250). The record is two
/// 64-bit words, and feature `i` is bit `i % 64` of word `i / 64`.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] unless the size is exactly 16, and
/// [`InfoError::AccessViolation`] for a NULL buffer.
pub fn processor_features_bitmap(buf: QueryBuffer<'_>, bits: [u64; 2]) -> Result<usize, InfoError> {
    let record: Vec<u8> = bits.iter().flat_map(|word| word.to_le_bytes()).collect();
    fixed(buf, SizeRule::Exact, &record)
}

/// `SystemProcessorBrandString` (class 105). `cpu_name` is the NUL-terminated
/// brand string, as Wine's 49-byte buffer holds it.
///
/// On x86 and x86_64, checks run in the order of the C code: an empty brand,
/// then the 4-byte alignment of the buffer, then the size. Other architectures
/// return `NotSupported` before inspecting either input or writing the buffer.
///
/// # Errors
///
/// Returns [`InfoError::NotSupported`] when `cpu_name` is empty,
/// [`InfoError::DatatypeMisalignment`] when the buffer address is not 4-byte
/// aligned, [`InfoError::InfoLengthMismatch`] when the size is under 49, and
/// [`InfoError::AccessViolation`] for a NULL buffer.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub fn processor_brand_string(
    buf: QueryBuffer<'_>,
    cpu_name: &[u8; CPU_NAME_LEN],
) -> Result<usize, InfoError> {
    if cpu_name[0] == 0 {
        return Err(InfoError::NotSupported);
    }
    if buf.address() & 3 != 0 {
        return Err(InfoError::DatatypeMisalignment);
    }
    fixed(buf, SizeRule::AtLeast, cpu_name)
}

/// `SystemProcessorBrandString` (class 105) is not supported on architectures
/// other than x86 and x86_64. This mirrors Wine's early return without
/// inspecting the query or modifying its buffer.
///
/// # Errors
///
/// Always returns [`InfoError::NotSupported`].
#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
pub fn processor_brand_string(
    _: QueryBuffer<'_>,
    _: &[u8; CPU_NAME_LEN],
) -> Result<usize, InfoError> {
    Err(InfoError::NotSupported)
}

/// `SystemFileCacheInformation` (class 21). Wine returns an all-zero
/// `SYSTEM_CACHE_INFORMATION`, which is 64 bytes.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] when the size is under 64, and
/// [`InfoError::AccessViolation`] for a NULL buffer.
pub fn file_cache_information(buf: QueryBuffer<'_>) -> Result<usize, InfoError> {
    fixed(buf, SizeRule::AtLeast, &[0; FILE_CACHE_LEN])
}

/// `SystemHandleInformation` (class 16). The header is `Count`, followed by
/// 24-byte entries. The buffer must hold at least one entry past the header,
/// which is `sizeof(SYSTEM_HANDLE_INFORMATION)` and 32 bytes. A list that does
/// not fit reports the length the whole list needs.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] when the size is under 32, or when
/// the list does not fit. [`InfoError::AccessViolation`] is returned for a NULL
/// buffer, and [`InfoError::TooManyEntries`] when the list is too long for the
/// `Count` field.
pub fn handle_information(
    buf: QueryBuffer<'_>,
    handles: &[HandleEntry],
) -> Result<usize, InfoError> {
    table(
        buf,
        HANDLE_HEADER_LEN,
        HANDLE_ENTRY_LEN,
        handles,
        encode_handle_information,
    )
}

/// `SystemExtendedHandleInformation` (class 64). The header is
/// `NumberOfHandles` and `Reserved`, followed by 40-byte entries. The buffer
/// must hold at least one entry past the header, which is 56 bytes. A list
/// that does not fit reports the length the whole list needs.
///
/// # Errors
///
/// Returns [`InfoError::InfoLengthMismatch`] when the size is under 56, or when
/// the list does not fit. [`InfoError::AccessViolation`] is returned for a NULL
/// buffer, and [`InfoError::TooManyEntries`] when the list is too long for the
/// count field.
pub fn extended_handle_information(
    buf: QueryBuffer<'_>,
    handles: &[ExtendedHandleEntry],
) -> Result<usize, InfoError> {
    table(
        buf,
        EXTENDED_HANDLE_HEADER_LEN,
        EXTENDED_HANDLE_ENTRY_LEN,
        handles,
        encode_extended_handle_information,
    )
}
