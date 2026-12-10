//! Integration tests for `mpf_ntdll::info`.
//!
//! Tests named `test_nt_info_*` cover deterministic behavior from Wine's
//! `dlls/ntdll/tests/info.c`, using supplied inputs where host values are not
//! portable. Tests named `ours_*` check behaviour of `dlls/ntdll/unix/system.c`
//! that the Wine test does not reach.
//!
//! # Ported Wine cases
//!
//! - `test_query_data_alignment` (lines 3750-3774) is covered by
//!   `test_nt_info_recommended_shared_data_alignment`; the architecture-specific
//!   value is supplied by the test.
//! - The `SystemModuleInformation` and `SystemModuleInformationEx` queries in
//!   `test_query_module` are covered by their matching integration tests; Wine
//!   returns the same fixed fake module list for both.
//! - The x64 row layout and buffer sizing for `SystemLogicalProcessorInformation`
//!   (class 73) are tested with a synthetic, caller-supplied core row; this does
//!   not assert what topology Wine reports on a host.
//! - Relationship filtering, required sizes and whole-record copying for
//!   `SystemLogicalProcessorInformationEx` (class 107) are tested with synthetic
//!   records; host topology contents are not asserted.
//!
//! # Source-backed Wine behavior without a Wine test
//!
//! - `SystemCodeIntegrityInformation` (class 103) has no case in `info.c`;
//!   `ours_code_integrity_information_*` checks the current Unix FIXME stub.
//!
//! # Skipped Wine cases
//!
//! - The host values in `test_query_basic` (lines 138-328). `basic_information`
//!   takes the page size, CPU count and memory limits as input. The layout, the
//!   size rules and the WOW64 limit choice are ported.
//! - The host CPU checks in `test_query_cpu` (lines 330-401 and 468-470) depend
//!   on Wine's host CPU detection. The fixed `SYSTEM_CPU_INFORMATION` layout and
//!   emulation architecture mapping are tested with supplied fields; the feature,
//!   bitmap and brand-string cases in lines 402-467 are ported. Wine supports
//!   brand strings only on x86 and x86_64.
//! - `test_query_performance` (lines 471-497). The counters are host values.
//! - `test_query_process_info` (lines 544-754). It lists live process and
//!   thread records.
//! - `test_query_interrupt` (lines 1100-1124). The counts are random host
//!   data.
//! - The host-topology assertion in `test_query_logicalproc` (lines 1237-1277).
//!   Wine checks the required length's record-size divisibility and compares
//!   the core-mask bit count with `GetSystemInfo` for at most 32 CPUs; it has no
//!   fixed row or mask oracle, so that assertion is not portable.
//! - The host-specific records in `test_query_logicalprocex` depend on the live
//!   topology; its selector, filtering and buffer-size behavior is tested with
//!   synthetic records.
//! - `test_query_cpusetinfo`, `test_query_firmware`, `test_query_battery` and
//!   `test_query_processor_power_info` (lines 1501-1763) depend on host topology,
//!   firmware tables or power state.
//!
//! # Remaining tests requiring live state
//!
//! - The other process, thread, debug and VM tests in lines 1765-4761 use live
//!   kernel or server state. This includes `NumaProcessorMap` at line 3777.
//!
//! # Deviations from Wine
//!
//! - `basic_information` returns `AccessViolationWithReturnLength { return_length: 64 }`
//!   for a NULL buffer of exactly 64 bytes, matching Wine's `*ReturnLength` write.
//!   Other NULL-buffer helpers return bare `AccessViolation`.
//! - `processor_performance` takes the per-CPU records as input. Wine's fake
//!   values for a host without CPU data are not reproduced.
//! - The registry quota tests check the three values Wine fakes. They do not
//!   check the host.

use mpf_ntdll::info::{
    basic_information, code_integrity_information, emulation_processor_information,
    extended_handle_information, file_cache_information, handle_information,
    kernel_debugger_information, kernel_debugger_information_ex, leap_second_information,
    logical_processor_information, logical_processor_information_ex, module_information,
    module_information_ex, processor_brand_string, processor_features, processor_features_bitmap,
    processor_information, processor_performance, recommended_shared_data_alignment,
    registry_quota_information, time_adjustment_query, time_of_day, BasicInformation,
    ExtendedHandleEntry, HandleEntry, InfoError, LogicalProcessorInformation, ProcessorInformation,
    ProcessorPerformance, QueryBuffer, TimeOfDay, CPU_NAME_LEN,
};
use mpf_ntdll::ntstatus::{
    STATUS_ACCESS_VIOLATION, STATUS_DATATYPE_MISALIGNMENT, STATUS_INFO_LENGTH_MISMATCH,
    STATUS_INVALID_PARAMETER, STATUS_NOT_SUPPORTED, STATUS_NO_MEMORY,
};

const SAMPLE_TIME: TimeOfDay = TimeOfDay {
    boot_time: 0x0123_4567_89AB,
    system_time: 0x0FED_CBA9_8765,
    time_zone_bias: -36_000_000_000,
};

const CPUS: [ProcessorPerformance; 2] = [
    ProcessorPerformance {
        idle_time: 0x10,
        kernel_time: 0x20,
        user_time: 0x30,
    },
    ProcessorPerformance {
        idle_time: 0x40,
        kernel_time: 0x50,
        user_time: 0x60,
    },
];

const BASIC: BasicInformation = BasicInformation {
    page_size: 0x1000,
    highest_physical_page: 0x0008_0000,
    allocation_granularity: 0x1_0000,
    user_space_limit: 0x0000_7FFF_FFFF_0000,
    wow64_user_space_limit: 0x0000_0000_8000_0000,
    active_processors_affinity_mask: 0xF,
    number_of_processors: 4,
};

const PROCESSOR_INFO: ProcessorInformation = ProcessorInformation {
    processor_architecture: 0x1234,
    processor_level: 0x5678,
    processor_revision: 0x9ABC,
    maximum_processors: 0xDEF0,
    processor_feature_bits: 0x89AB_CDEF,
};

const PROCESSOR_ARCHITECTURE_INTEL: u16 = 0;
const PROCESSOR_ARCHITECTURE_MIPS: u16 = 1;
const PROCESSOR_ARCHITECTURE_ARM: u16 = 5;
const PROCESSOR_ARCHITECTURE_AMD64: u16 = 9;
const PROCESSOR_ARCHITECTURE_ARM64: u16 = 12;

const RELATION_PROCESSOR_CORE: u32 = 0;
const RELATION_PROCESSOR_CACHE: u32 = 2;
const RELATION_ALL: u32 = 0xffff;
const LOGICAL_PROCESSOR_ROWS: [LogicalProcessorInformation; 1] = [LogicalProcessorInformation {
    processor_mask: 0b1010,
    relationship: RELATION_PROCESSOR_CORE,
    union_words: [0, 0x42],
}];
const EXPECTED_LOGICAL_PROCESSOR_ROW: [u8; 32] = [
    0x0A, 0, 0, 0, 0, 0, 0, 0, // ProcessorMask
    0, 0, 0, 0, // Relationship
    0, 0, 0, 0, // Alignment before the union
    0, 0, 0, 0, 0, 0, 0, 0, // Union word 0
    0x42, 0, 0, 0, 0, 0, 0, 0, // Union word 1
];

const FEATURES: u64 = 0x0123_4567_89AB_CDEF;
const BITMAP: [u64; 2] = [0x5, 0x8000_0000_0000_0000];

/// `offsetof(RTL_PROCESS_MODULES, Modules[3])` for Wine's x64 layout.
const MODULE_INFORMATION_LEN: usize = 896;
const MODULE_INFORMATION_HEADER_LEN: usize = 8;
const MODULE_INFORMATION_ENTRY_LEN: usize = 296;
const MODULE_INFORMATION_NAME_LEN: usize = 256;
/// x64 `sizeof(RTL_PROCESS_MODULE_INFORMATION_EX)`, including the 2-byte terminator.
const MODULE_INFORMATION_EX_LEN: usize = 962;
const MODULE_INFORMATION_EX_ENTRY_LEN: usize = 320;
const MODULE_INFORMATION_EX_BASE_INFO_OFFSET: usize = 8;
const MODULE_INFORMATION_EX_NEXT_OFFSET_LEN: usize = 2;

const HANDLES: [HandleEntry; 2] = [
    HandleEntry {
        owner_pid: 0x1111_1111,
        object_type: 0x22,
        handle_flags: 0x33,
        handle_value: 0x4444,
        access_mask: 0x5555_5555,
    },
    HandleEntry {
        owner_pid: 0x6666_6666,
        object_type: 0x77,
        handle_flags: 0x88,
        handle_value: 0x9999,
        access_mask: 0xAAAA_AAAA,
    },
];

const EXTENDED: [ExtendedHandleEntry; 2] = [
    ExtendedHandleEntry {
        unique_process_id: 0x1122,
        handle_value: 0x3344,
        granted_access: 0x0012_3456,
        object_type_index: 0x99,
        handle_attributes: 0x0000_0002,
    },
    ExtendedHandleEntry {
        unique_process_id: 0x7788,
        handle_value: 0x99AA,
        granted_access: 0x00BC_DEF0,
        object_type_index: 0x0BB,
        handle_attributes: 0x0000_0040,
    },
];

/// Wraps `store` as a caller buffer.
fn buf(store: &mut [u8]) -> QueryBuffer<'_> {
    QueryBuffer::Bytes(store)
}

/// A NULL buffer with `size`.
fn null(size: usize) -> QueryBuffer<'static> {
    QueryBuffer::Null { size }
}

/// The `InfoLengthMismatch` result with `return_length`.
fn mismatch(return_length: usize) -> Result<usize, InfoError> {
    Err(InfoError::InfoLengthMismatch { return_length })
}

/// A buffer of `len` bytes, all set to `fill`.
fn filled(len: usize, fill: u8) -> Vec<u8> {
    vec![fill; len]
}

/// The `N` bytes at `at`, for reading little-endian fields.
fn bytes_at<const N: usize>(store: &[u8], at: usize) -> [u8; N] {
    store[at..at + N].try_into().expect("the slice has N bytes")
}

/// The number of bytes to skip so that `store[n..]` starts on a 4-byte boundary.
fn align_offset(store: &[u8]) -> usize {
    (4 - store.as_ptr().addr() % 4) % 4
}

fn processor_information_ex_record(relationship: u32, payload: &[u8]) -> Vec<u8> {
    let record_length = 8_usize
        .checked_add(payload.len())
        .expect("the synthetic record length should be representable");
    let record_size = u32::try_from(record_length)
        .expect("the synthetic record size should fit its native DWORD field");
    let mut record = Vec::with_capacity(record_length);
    record.extend_from_slice(&relationship.to_le_bytes());
    record.extend_from_slice(&record_size.to_le_bytes());
    record.extend_from_slice(payload);
    record
}

/// A `cpu_name` buffer holding `text` and a NUL terminator.
fn cpu_name(text: &str) -> [u8; CPU_NAME_LEN] {
    let mut name = [0u8; CPU_NAME_LEN];
    name[..text.len()].copy_from_slice(text.as_bytes());
    name
}

/// Checks the `SYSTEM_HANDLE_ENTRY` fields of `entry` at offset `at`.
fn assert_handle_at(store: &[u8], at: usize, entry: HandleEntry) {
    assert_eq!(u32::from_le_bytes(bytes_at(store, at)), entry.owner_pid);
    assert_eq!(store[at + 4], entry.object_type);
    assert_eq!(store[at + 5], entry.handle_flags);
    assert_eq!(
        u16::from_le_bytes(bytes_at(store, at + 6)),
        entry.handle_value
    );
    assert_eq!(&store[at + 8..at + 16], &[0u8; 8]);
    assert_eq!(
        u32::from_le_bytes(bytes_at(store, at + 16)),
        entry.access_mask
    );
    assert_eq!(&store[at + 20..at + 24], &[0u8; 4]);
}

/// Checks the `SYSTEM_HANDLE_TABLE_ENTRY_INFO_EX` fields of `entry` at `at`.
fn assert_extended_at(store: &[u8], at: usize, entry: ExtendedHandleEntry) {
    assert_eq!(&store[at..at + 8], &[0u8; 8]);
    assert_eq!(
        u64::from_le_bytes(bytes_at(store, at + 8)),
        entry.unique_process_id
    );
    assert_eq!(
        u64::from_le_bytes(bytes_at(store, at + 16)),
        entry.handle_value
    );
    assert_eq!(
        u32::from_le_bytes(bytes_at(store, at + 24)),
        entry.granted_access
    );
    assert_eq!(&store[at + 28..at + 30], &[0u8; 2]);
    assert_eq!(
        u16::from_le_bytes(bytes_at(store, at + 30)),
        entry.object_type_index
    );
    assert_eq!(
        u32::from_le_bytes(bytes_at(store, at + 32)),
        entry.handle_attributes
    );
    assert_eq!(&store[at + 36..at + 40], &[0u8; 4]);
}

/// Port of Wine's time of day query, lines 499-542. The model copies a prefix
/// for sizes up to 48; Wine's zero-initialized `TimeZoneId` is untouched at 24
/// bytes and zeroed at 32 bytes. A 49-byte request is a mismatch with length 0.
#[test]
fn test_nt_info_time_of_day() {
    assert_eq!(time_of_day(buf(&mut []), SAMPLE_TIME), Ok(0));

    let mut store = filled(49, 0xAA);
    assert_eq!(time_of_day(buf(&mut store[..24]), SAMPLE_TIME), Ok(24));
    assert_eq!(&store[24..28], &[0xAA; 4]);

    assert_eq!(time_of_day(buf(&mut store[..32]), SAMPLE_TIME), Ok(32));
    assert_eq!(u32::from_le_bytes(bytes_at(&store, 24)), 0);

    assert_eq!(time_of_day(buf(&mut store), SAMPLE_TIME), mismatch(0));
    assert_eq!(time_of_day(buf(&mut store[..48]), SAMPLE_TIME), Ok(48));
}

/// Port of Wine's basic information query, lines 138-208 and 226-245. The host
/// values are supplied, so the test checks the layout, the size rules and the
/// WOW64 limit choice rather than the host.
#[test]
fn test_nt_info_basic_information() {
    let mut store = filled(65, 0xAA);
    assert_eq!(basic_information(buf(&mut []), BASIC, false), mismatch(64));
    assert_eq!(
        basic_information(buf(&mut store[..63]), BASIC, false),
        mismatch(64)
    );
    assert_eq!(&store[..63], &[0xAA; 63]);

    assert_eq!(
        basic_information(buf(&mut store[..64]), BASIC, false),
        Ok(64)
    );
    assert_eq!(&store[..8], &[0u8; 8]);
    assert_eq!(u32::from_le_bytes(bytes_at(&store, 8)), BASIC.page_size);
    assert_eq!(u32::from_le_bytes(bytes_at(&store, 12)), 0x0007_FFFF);
    assert_eq!(u32::from_le_bytes(bytes_at(&store, 16)), 1);
    assert_eq!(
        u32::from_le_bytes(bytes_at(&store, 20)),
        BASIC.highest_physical_page
    );
    assert_eq!(
        u64::from_le_bytes(bytes_at(&store, 24)),
        BASIC.allocation_granularity
    );
    assert_eq!(u64::from_le_bytes(bytes_at(&store, 32)), 0x1_0000);
    assert_eq!(
        u64::from_le_bytes(bytes_at(&store, 40)),
        0x0000_7FFF_FFFE_FFFF
    );
    assert_eq!(
        u64::from_le_bytes(bytes_at(&store, 48)),
        BASIC.active_processors_affinity_mask
    );
    assert_eq!(store[56], 4);
    assert_eq!(&store[57..64], &[0u8; 7]);
    assert_eq!(&store[64..], &[0xAA]);

    assert_eq!(
        basic_information(buf(&mut store), BASIC, false),
        mismatch(64)
    );
    assert_eq!(&store[64..], &[0xAA]);

    assert_eq!(
        basic_information(buf(&mut store[..64]), BASIC, true),
        Ok(64)
    );
    assert_eq!(
        u64::from_le_bytes(bytes_at(&store, 40)),
        0x0000_0000_7FFF_FFFF
    );
}

/// A valid-size NULL buffer reports the access violation and Wine's return length.
#[test]
fn ours_basic_information_null_buffer() {
    assert_eq!(
        basic_information(null(64), BASIC, false),
        Err(InfoError::AccessViolationWithReturnLength { return_length: 64 })
    );
    assert_eq!(
        basic_information(null(64), BASIC, true),
        Err(InfoError::AccessViolationWithReturnLength { return_length: 64 })
    );
    assert_eq!(basic_information(null(63), BASIC, false), mismatch(64));
    assert_eq!(basic_information(null(65), BASIC, false), mismatch(64));
}

/// Port of Wine's `SystemCpuInformation` query using deterministic CPU fields.
#[test]
fn test_nt_info_processor_information() {
    let mut store = filled(14, 0xAA);
    assert_eq!(
        processor_information(buf(&mut store[..11]), PROCESSOR_INFO),
        mismatch(12)
    );
    assert_eq!(&store, &[0xAA; 14]);

    assert_eq!(
        processor_information(buf(&mut store[..12]), PROCESSOR_INFO),
        Ok(12)
    );
    assert_eq!(
        &store[0..2],
        &PROCESSOR_INFO.processor_architecture.to_le_bytes()
    );
    assert_eq!(&store[2..4], &PROCESSOR_INFO.processor_level.to_le_bytes());
    assert_eq!(
        &store[4..6],
        &PROCESSOR_INFO.processor_revision.to_le_bytes()
    );
    assert_eq!(
        &store[6..8],
        &PROCESSOR_INFO.maximum_processors.to_le_bytes()
    );
    assert_eq!(
        &store[8..12],
        &PROCESSOR_INFO.processor_feature_bits.to_le_bytes()
    );
    assert_eq!(&store[12..], &[0xAA; 2]);

    assert_eq!(
        processor_information(buf(&mut store), PROCESSOR_INFO),
        Ok(12)
    );
    assert_eq!(&store[12..], &[0xAA; 2]);
    assert_eq!(
        processor_information(null(12), PROCESSOR_INFO),
        Err(InfoError::AccessViolation)
    );
    assert_eq!(
        processor_information(null(11), PROCESSOR_INFO),
        mismatch(12)
    );
}

/// Port of Wine's class-63 architecture mapping from `test_query_cpu`.
#[test]
fn test_nt_info_emulation_processor_information() {
    let mut short = filled(11, 0xAA);
    let amd64 = ProcessorInformation {
        processor_architecture: PROCESSOR_ARCHITECTURE_AMD64,
        ..PROCESSOR_INFO
    };
    assert_eq!(
        emulation_processor_information(buf(&mut short), amd64, true),
        mismatch(12)
    );
    assert_eq!(&short, &[0xAA; 11]);

    for (architecture, is_win64, expected_architecture) in [
        (
            PROCESSOR_ARCHITECTURE_AMD64,
            true,
            PROCESSOR_ARCHITECTURE_INTEL,
        ),
        (
            PROCESSOR_ARCHITECTURE_ARM64,
            true,
            PROCESSOR_ARCHITECTURE_ARM,
        ),
        (
            PROCESSOR_ARCHITECTURE_AMD64,
            false,
            PROCESSOR_ARCHITECTURE_AMD64,
        ),
        (
            PROCESSOR_ARCHITECTURE_MIPS,
            true,
            PROCESSOR_ARCHITECTURE_MIPS,
        ),
    ] {
        let cpu = ProcessorInformation {
            processor_architecture: architecture,
            ..PROCESSOR_INFO
        };
        let mut store = filled(14, 0xAA);
        assert_eq!(
            emulation_processor_information(buf(&mut store), cpu, is_win64),
            Ok(12)
        );
        assert_eq!(
            &store[0..2],
            &expected_architecture.to_le_bytes(),
            "architecture {architecture} with is_win64={is_win64}"
        );
        assert_eq!(&store[2..4], &PROCESSOR_INFO.processor_level.to_le_bytes());
        assert_eq!(
            &store[4..6],
            &PROCESSOR_INFO.processor_revision.to_le_bytes()
        );
        assert_eq!(
            &store[6..8],
            &PROCESSOR_INFO.maximum_processors.to_le_bytes()
        );
        assert_eq!(
            &store[8..12],
            &PROCESSOR_INFO.processor_feature_bits.to_le_bytes()
        );
        assert_eq!(&store[12..], &[0xAA; 2]);
    }
}

/// Port of Wine's processor performance query, lines 755-820.
#[test]
fn test_nt_info_processor_performance() {
    let mut store = filled(98, 0xAA);
    assert_eq!(processor_performance(buf(&mut []), &CPUS), mismatch(0));

    assert_eq!(processor_performance(buf(&mut store[..48]), &CPUS), Ok(48));
    assert_eq!(i64::from_le_bytes(bytes_at(&store, 0)), CPUS[0].idle_time);
    assert_eq!(&store[48..], &[0xAA; 50]);

    assert_eq!(processor_performance(buf(&mut store[..96]), &CPUS), Ok(96));
    assert_eq!(i64::from_le_bytes(bytes_at(&store, 48)), CPUS[1].idle_time);

    assert_eq!(processor_performance(buf(&mut store), &CPUS), Ok(96));
    assert_eq!(&store[96..], &[0xAA; 2]);
}

/// Checks class 73's x64 row layout using a caller-supplied core mask.
#[test]
fn test_nt_info_logical_processor_information() {
    let mut store = filled(34, 0xAA);

    assert_eq!(
        logical_processor_information(null(0), &LOGICAL_PROCESSOR_ROWS),
        mismatch(32)
    );
    assert_eq!(
        logical_processor_information(buf(&mut store[..31]), &LOGICAL_PROCESSOR_ROWS),
        mismatch(32)
    );
    assert_eq!(&store, &[0xAA; 34]);
    assert_eq!(
        logical_processor_information(null(32), &LOGICAL_PROCESSOR_ROWS),
        Err(InfoError::AccessViolation)
    );

    assert_eq!(
        logical_processor_information(buf(&mut store[..32]), &LOGICAL_PROCESSOR_ROWS),
        Ok(32)
    );
    assert_eq!(&store[..32], &EXPECTED_LOGICAL_PROCESSOR_ROW);
    assert_eq!(&store[32..], &[0xAA; 2]);

    assert_eq!(
        logical_processor_information(buf(&mut store), &LOGICAL_PROCESSOR_ROWS),
        Ok(32)
    );
    assert_eq!(&store[32..], &[0xAA; 2]);
}

#[test]
fn test_nt_info_logical_processor_information_ex() {
    let mut core_payload = [0_u8; 40];
    // The Core payload has a 24-byte fixed prefix before its first GroupMask.
    core_payload[22..24].copy_from_slice(&1_u16.to_le_bytes());
    core_payload[24..32].copy_from_slice(&0b1010_u64.to_le_bytes());
    let core_record = processor_information_ex_record(RELATION_PROCESSOR_CORE, &core_payload);

    let mut cache_payload = [0_u8; 48];
    // The Cache payload places its first GroupMask after the 32-byte prefix.
    cache_payload[0] = 2;
    cache_payload[1] = 0xff;
    cache_payload[2..4].copy_from_slice(&64_u16.to_le_bytes());
    cache_payload[4..8].copy_from_slice(&0x1_0000_u32.to_le_bytes());
    cache_payload[30..32].copy_from_slice(&1_u16.to_le_bytes());
    cache_payload[32..40].copy_from_slice(&0b1111_u64.to_le_bytes());
    let cache_record = processor_information_ex_record(RELATION_PROCESSOR_CACHE, &cache_payload);

    let mut second_core_payload = core_payload;
    second_core_payload[24..32].copy_from_slice(&0b0101_u64.to_le_bytes());
    let second_core_record =
        processor_information_ex_record(RELATION_PROCESSOR_CORE, &second_core_payload);
    let mut records = core_record.clone();
    records.extend_from_slice(&cache_record);
    records.extend_from_slice(&second_core_record);
    let mut core_records = core_record.clone();
    core_records.extend_from_slice(&second_core_record);

    let all_query = RELATION_ALL.to_le_bytes();
    assert_eq!(
        logical_processor_information_ex(null(0), Some(&all_query), &records),
        mismatch(records.len()),
        "a NULL size query should report the complete selected record length"
    );

    let short_capacity = core_record.len() + 4;
    let mut short_store = filled(short_capacity + 1, 0xaa);
    assert_eq!(
        logical_processor_information_ex(
            buf(&mut short_store[..short_capacity]),
            Some(&all_query),
            &records,
        ),
        mismatch(records.len()),
        "an undersized buffer should report the full length"
    );
    assert_eq!(
        &short_store[..core_record.len()],
        core_record.as_slice(),
        "a complete first record should be copied when it fits"
    );
    assert!(
        short_store[core_record.len()..]
            .iter()
            .all(|byte| *byte == 0xaa),
        "the next record should not be partially copied"
    );

    let mut all_store = filled(records.len() + 1, 0xaa);
    assert_eq!(
        logical_processor_information_ex(
            buf(&mut all_store[..records.len()]),
            Some(&all_query),
            &records,
        ),
        Ok(records.len())
    );
    assert_eq!(&all_store[..records.len()], records.as_slice());
    assert_eq!(all_store[records.len()], 0xaa);

    let mut core_query_with_tail = RELATION_PROCESSOR_CORE.to_le_bytes().to_vec();
    core_query_with_tail.push(0xff);
    let mut core_store = filled(core_records.len() + 1, 0xaa);
    assert_eq!(
        logical_processor_information_ex(
            buf(&mut core_store[..core_records.len()]),
            Some(&core_query_with_tail),
            &records,
        ),
        Ok(core_records.len()),
        "the selector should use its first DWORD and ignore trailing query bytes"
    );
    assert_eq!(&core_store[..core_records.len()], core_records.as_slice());
    assert_eq!(core_store[core_records.len()], 0xaa);

    let cache_query = RELATION_PROCESSOR_CACHE.to_le_bytes();
    let mut cache_store = filled(cache_record.len(), 0xaa);
    assert_eq!(
        logical_processor_information_ex(buf(&mut cache_store), Some(&cache_query), &records,),
        Ok(cache_record.len())
    );
    assert_eq!(cache_store, cache_record);

    let unknown_query = 0x1234_u32.to_le_bytes();
    let mut empty_store = filled(4, 0xaa);
    assert_eq!(
        logical_processor_information_ex(buf(&mut empty_store), Some(&unknown_query), &records,),
        Ok(0),
        "a valid selector with no matching records should succeed with length 0"
    );
    assert_eq!(empty_store, [0xaa; 4]);
}

#[test]
fn ours_logical_processor_information_ex_rejects_invalid_input_without_writing() {
    let core_record =
        processor_information_ex_record(RELATION_PROCESSOR_CORE, &[0x10, 0x11, 0x12, 0x13]);
    let mut output = filled(core_record.len(), 0xaa);

    assert_eq!(
        logical_processor_information_ex(buf(&mut output), None, &core_record),
        Err(InfoError::InvalidParameter { return_length: 0 })
    );
    assert_eq!(output, filled(core_record.len(), 0xaa));

    let short_query = [0, 0, 0];
    assert_eq!(
        logical_processor_information_ex(buf(&mut output), Some(&short_query), &core_record),
        Err(InfoError::InvalidParameter { return_length: 0 })
    );
    assert_eq!(output, filled(core_record.len(), 0xaa));

    let all_query = RELATION_ALL.to_le_bytes();
    let malformed_records = [0, 0, 0, 0, 4, 0, 0, 0];
    assert_eq!(
        logical_processor_information_ex(buf(&mut output), Some(&all_query), &malformed_records,),
        Err(InfoError::InvalidParameter { return_length: 0 })
    );
    assert_eq!(output, filled(core_record.len(), 0xaa));
}

/// Port of Wine's kernel debugger query, lines 1176-1217.
#[test]
fn test_nt_info_kernel_debugger() {
    let mut store = filled(4, 0xAA);
    assert_eq!(kernel_debugger_information(buf(&mut [])), mismatch(2));

    assert_eq!(kernel_debugger_information(buf(&mut store[..2])), Ok(2));
    assert_eq!(&store[..2], &[0, 1]);

    assert_eq!(kernel_debugger_information(buf(&mut store)), Ok(2));
    assert_eq!(&store[2..], &[0xAA; 2]);
}

/// Port of Wine's kernel debugger Ex query, lines 1176-1217.
#[test]
fn test_nt_info_kernel_debugger_ex() {
    let mut store = filled(5, 0xAA);
    assert_eq!(kernel_debugger_information_ex(buf(&mut [])), mismatch(3));

    assert_eq!(kernel_debugger_information_ex(buf(&mut store[..3])), Ok(3));
    assert_eq!(&store[..3], &[0, 0, 0]);

    assert_eq!(kernel_debugger_information_ex(buf(&mut store)), Ok(3));
    assert_eq!(&store[3..], &[0xAA; 2]);
}

/// Port of Wine's time adjustment query, lines 1126-1147. Wine accepts either
/// value for the enabled flag. The model returns `TRUE`.
#[test]
fn test_nt_info_time_adjustment() {
    let mut store = filled(13, 0xAA);
    assert_eq!(time_adjustment_query(buf(&mut store[..11])), mismatch(12));

    assert_eq!(time_adjustment_query(buf(&mut store[..12])), Ok(12));
    assert_eq!(u32::from_le_bytes(bytes_at(&store, 0)), 156_250);
    assert_eq!(u32::from_le_bytes(bytes_at(&store, 4)), 156_250);
    assert_eq!(store[8], 1);
    assert_eq!(&store[12..], &[0xAA]);

    assert_eq!(time_adjustment_query(buf(&mut store)), mismatch(12));
}

/// Port of Wine's leap second query, lines 1160-1172. Wine initializes its
/// struct with 0xcc, then writes only `Enabled` and `Flags`; alignment padding
/// between them is left unchanged.
#[test]
fn test_nt_info_leap_second() {
    let mut short = filled(8, 0xAA);
    assert_eq!(leap_second_information(buf(&mut short[..7])), mismatch(8));
    assert_eq!(short, [0xAA; 8]);

    let mut exact = filled(8, 0xAA);
    assert_eq!(leap_second_information(buf(&mut exact)), Ok(8));
    assert_eq!(exact, [1, 0xAA, 0xAA, 0xAA, 0, 0, 0, 0]);

    let mut oversized = filled(12, 0xAA);
    assert_eq!(leap_second_information(buf(&mut oversized)), Ok(8));
    assert_eq!(&oversized[..8], &[1, 0xAA, 0xAA, 0xAA, 0, 0, 0, 0]);
    assert_eq!(&oversized[8..], &[0xAA; 4]);
}

/// Port of Wine's registry quota query, lines 1219-1234. The values are the
/// fake ones Wine returns, and the 16-byte record is `size >= 16`.
#[test]
fn test_nt_info_registry_quota() {
    let mut store = filled(18, 0xAA);
    assert_eq!(registry_quota_information(buf(&mut [])), mismatch(16));

    assert_eq!(registry_quota_information(buf(&mut store[..16])), Ok(16));
    assert_eq!(u32::from_le_bytes(bytes_at(&store, 0)), 0x0200_0000);
    assert_eq!(u32::from_le_bytes(bytes_at(&store, 4)), 0x0020_0000);
    assert_eq!(u64::from_le_bytes(bytes_at(&store, 8)), 0x0020_0000);

    assert_eq!(registry_quota_information(buf(&mut store)), Ok(16));
    assert_eq!(&store[16..], &[0xAA; 2]);
}

/// Port of Wine's processor features query, lines 402-412.
#[test]
fn test_nt_info_processor_features() {
    let mut store = filled(33, 0xAA);
    assert_eq!(processor_features(buf(&mut store[..32]), FEATURES), Ok(32));
    assert_eq!(u64::from_le_bytes(bytes_at(&store, 0)), FEATURES);
    assert_eq!(&store[8..32], &[0u8; 24]);
    assert_eq!(&store[32..], &[0xAA]);
}

/// Port of Wine's processor feature bitmap query, lines 416-441.
#[test]
fn test_nt_info_processor_features_bitmap() {
    let mut store = filled(17, 0xAA);
    assert_eq!(
        processor_features_bitmap(buf(&mut []), BITMAP),
        mismatch(16)
    );
    assert_eq!(
        processor_features_bitmap(buf(&mut store[..15]), BITMAP),
        mismatch(16)
    );

    assert_eq!(
        processor_features_bitmap(buf(&mut store[..16]), BITMAP),
        Ok(16)
    );
    assert_eq!(&store[..8], &BITMAP[0].to_le_bytes());
    assert_eq!(&store[8..16], &BITMAP[1].to_le_bytes());

    assert_eq!(
        processor_features_bitmap(buf(&mut store), BITMAP),
        mismatch(16)
    );
    assert_eq!(&store[16..], &[0xAA]);
}

/// Port of Wine's processor brand string query, lines 446-467. The buffer
/// must be 4-byte aligned. The test builds an aligned and a misaligned slice
/// from one allocation. Wine supports this query only on x86 and x86_64.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[test]
fn test_nt_info_processor_brand_string() {
    let name = cpu_name("Test CPU");
    let mut store = filled(64, 0xAA);
    let off = align_offset(&store);
    let mis = off + 1;
    assert_eq!(store[off..].as_ptr().addr() % 4, 0);
    assert_ne!(store[mis..].as_ptr().addr() % 4, 0);

    assert_eq!(
        processor_brand_string(buf(&mut store[off..off + 48]), &name),
        mismatch(49)
    );

    assert_eq!(
        processor_brand_string(buf(&mut store[off..off + 49]), &name),
        Ok(49)
    );
    assert_eq!(&store[off..off + 49], &name);

    assert_eq!(
        processor_brand_string(buf(&mut store[mis..mis + 49]), &name),
        Err(InfoError::DatatypeMisalignment)
    );
}

/// Wine returns `STATUS_NOT_SUPPORTED` before inspecting inputs on unsupported architectures.
#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
#[test]
fn test_nt_info_processor_brand_string() {
    let name = cpu_name("Test CPU");
    let mut store = filled(64, 0xAA);

    assert_eq!(
        processor_brand_string(buf(&mut store), &name),
        Err(InfoError::NotSupported)
    );
    assert_eq!(&store, &[0xAA; 64]);
}

/// Port of Wine's file cache query, lines 1050-1088.
#[test]
fn test_nt_info_file_cache() {
    let mut store = filled(128, 0xAA);
    assert_eq!(file_cache_information(buf(&mut store[..63])), mismatch(64));

    assert_eq!(file_cache_information(buf(&mut store[..64])), Ok(64));
    assert_eq!(&store[..64], &[0u8; 64]);

    assert_eq!(file_cache_information(buf(&mut store)), Ok(64));
    assert_eq!(&store[64..], &[0xAA; 64]);
}

/// Port of Wine's `SystemModuleInformation` query in `test_query_module`.
#[test]
fn test_nt_info_module_information() {
    let mut store = filled(MODULE_INFORMATION_LEN, 0xaa);

    assert_eq!(
        module_information(null(0)),
        mismatch(MODULE_INFORMATION_LEN),
        "Wine should report the required size for a NULL size-query buffer"
    );
    let mut short = filled(MODULE_INFORMATION_LEN - 1, 0xaa);
    assert_eq!(
        module_information(buf(&mut short)),
        mismatch(MODULE_INFORMATION_LEN),
        "a short module-information buffer should report the complete list size"
    );
    assert!(
        short.iter().all(|&byte| byte == 0xaa),
        "a short module-information buffer should remain untouched"
    );

    assert_eq!(
        module_information(buf(&mut store)),
        Ok(MODULE_INFORMATION_LEN),
        "Wine should return its fixed module list when the buffer is large enough"
    );
    assert_eq!(
        u32::from_le_bytes(bytes_at(&store, 0)),
        3,
        "Wine's fake module list should contain three entries"
    );
    assert_eq!(
        &store[4..MODULE_INFORMATION_HEADER_LEN],
        &[0; 4],
        "the x64 module-array alignment padding should be zero"
    );

    for (index, (load_order, name_offset, image_base, path)) in [
        (
            0_u16,
            21_u16,
            0x1000_0000_u64,
            r"\SystemRoot\system32\ntoskrnl.exe",
        ),
        (
            1_u16,
            21_u16,
            0x1020_0000_u64,
            r"\SystemRoot\system32\hal.dll",
        ),
        (
            2_u16,
            29_u16,
            0x1040_0000_u64,
            r"\SystemRoot\system32\drivers\mountmgr.sys",
        ),
    ]
    .iter()
    .enumerate()
    {
        let entry_start = MODULE_INFORMATION_HEADER_LEN + index * MODULE_INFORMATION_ENTRY_LEN;
        assert_eq!(
            u64::from_le_bytes(bytes_at(&store, entry_start)),
            0,
            "module {index} Section should be zero"
        );
        assert_eq!(
            u64::from_le_bytes(bytes_at(&store, entry_start + 8)),
            0,
            "module {index} MappedBaseAddress should be zero"
        );
        assert_eq!(
            u64::from_le_bytes(bytes_at(&store, entry_start + 16)),
            *image_base,
            "module {index} should have Wine's fixed image base"
        );
        assert_eq!(
            u32::from_le_bytes(bytes_at(&store, entry_start + 24)),
            0x0020_0000,
            "module {index} should have Wine's fixed image size"
        );
        assert_eq!(
            u32::from_le_bytes(bytes_at(&store, entry_start + 28)),
            0,
            "module {index} Flags should be zero"
        );
        assert_eq!(
            u16::from_le_bytes(bytes_at(&store, entry_start + 32)),
            *load_order,
            "module {index} LoadOrderIndex should be sequential"
        );
        assert_eq!(
            u16::from_le_bytes(bytes_at(&store, entry_start + 34)),
            0,
            "module {index} InitOrderIndex should be zero"
        );
        assert_eq!(
            u16::from_le_bytes(bytes_at(&store, entry_start + 36)),
            1,
            "module {index} should have a nonzero LoadCount"
        );
        assert_eq!(
            u16::from_le_bytes(bytes_at(&store, entry_start + 38)),
            *name_offset,
            "module {index} NameOffset should point to its file name"
        );

        let name_start = entry_start + 40;
        assert_eq!(
            &store[name_start..name_start + path.len()],
            path.as_bytes(),
            "module {index} should contain Wine's fixed full path"
        );
        assert!(
            store[name_start + path.len()..name_start + MODULE_INFORMATION_NAME_LEN]
                .iter()
                .all(|&byte| byte == 0),
            "module {index} should have a NUL-terminated, zero-filled name field"
        );
    }
}

/// Port of Wine's `SystemModuleInformationEx` query in `test_query_module`.
#[test]
fn test_nt_info_module_information_ex() {
    let mut store = filled(MODULE_INFORMATION_EX_LEN, 0xaa);

    assert_eq!(
        module_information_ex(null(0)),
        mismatch(MODULE_INFORMATION_EX_LEN),
        "Wine should report the required Ex-list size for a NULL size-query buffer"
    );
    let mut short = filled(MODULE_INFORMATION_EX_LEN - 1, 0xaa);
    assert_eq!(
        module_information_ex(buf(&mut short)),
        mismatch(MODULE_INFORMATION_EX_LEN),
        "a short Ex-list buffer should report the complete linked-list size"
    );
    assert!(
        short.iter().all(|&byte| byte == 0xaa),
        "a short Ex-list buffer should remain untouched"
    );

    assert_eq!(
        module_information_ex(buf(&mut store)),
        Ok(MODULE_INFORMATION_EX_LEN),
        "Wine should return its linked fake module list when the buffer is large enough"
    );

    for (index, (load_order, name_offset, image_base, path)) in [
        (
            0_u16,
            21_u16,
            0x1000_0000_u64,
            r"\SystemRoot\system32\ntoskrnl.exe",
        ),
        (
            1_u16,
            21_u16,
            0x1020_0000_u64,
            r"\SystemRoot\system32\hal.dll",
        ),
        (
            2_u16,
            29_u16,
            0x1040_0000_u64,
            r"\SystemRoot\system32\drivers\mountmgr.sys",
        ),
    ]
    .iter()
    .enumerate()
    {
        let entry_start = index * MODULE_INFORMATION_EX_ENTRY_LEN;
        assert_eq!(
            u16::from_le_bytes(bytes_at(&store, entry_start)),
            320,
            "module {index} NextOffset should skip one extended record"
        );
        assert_eq!(
            &store[entry_start + 2..entry_start + MODULE_INFORMATION_EX_BASE_INFO_OFFSET],
            &[0; 6],
            "module {index} alignment padding should be zero"
        );

        let base_info_start = entry_start + MODULE_INFORMATION_EX_BASE_INFO_OFFSET;
        assert_eq!(
            u64::from_le_bytes(bytes_at(&store, base_info_start + 16)),
            *image_base,
            "module {index} should have Wine's fixed image base"
        );
        assert_eq!(
            u32::from_le_bytes(bytes_at(&store, base_info_start + 24)),
            0x0020_0000,
            "module {index} should have Wine's fixed image size"
        );
        assert_eq!(
            u16::from_le_bytes(bytes_at(&store, base_info_start + 32)),
            *load_order,
            "module {index} LoadOrderIndex should be sequential"
        );
        assert_eq!(
            u16::from_le_bytes(bytes_at(&store, base_info_start + 36)),
            1,
            "module {index} should have a nonzero LoadCount"
        );
        assert_eq!(
            u16::from_le_bytes(bytes_at(&store, base_info_start + 38)),
            *name_offset,
            "module {index} NameOffset should point to its file name"
        );
        let name_start = base_info_start + 40;
        assert_eq!(
            &store[name_start..name_start + path.len()],
            path.as_bytes(),
            "module {index} should contain Wine's fixed full path"
        );
        assert!(
            store[name_start + path.len()..name_start + MODULE_INFORMATION_NAME_LEN]
                .iter()
                .all(|&byte| byte == 0),
            "module {index} should have a NUL-terminated, zero-filled name field"
        );

        let extended_fields_start = base_info_start + MODULE_INFORMATION_ENTRY_LEN;
        assert_eq!(
            u32::from_le_bytes(bytes_at(&store, extended_fields_start)),
            0,
            "module {index} ImageCheckSum should be zero"
        );
        assert_eq!(
            u32::from_le_bytes(bytes_at(&store, extended_fields_start + 4)),
            0,
            "module {index} TimeDateStamp should be zero"
        );
        assert_eq!(
            u64::from_le_bytes(bytes_at(&store, extended_fields_start + 8)),
            0,
            "module {index} DefaultBase should be zero"
        );
    }

    let terminator_start = MODULE_INFORMATION_EX_LEN - MODULE_INFORMATION_EX_NEXT_OFFSET_LEN;
    assert_eq!(
        u16::from_le_bytes(bytes_at(&store, terminator_start)),
        0,
        "the final NextOffset should terminate the linked module list"
    );
}

#[test]
fn ours_module_information_ex_accepts_oversized_buffers_without_touching_tail() {
    let mut store = filled(MODULE_INFORMATION_EX_LEN + 8, 0xaa);
    assert_eq!(
        module_information_ex(buf(&mut store)),
        Ok(MODULE_INFORMATION_EX_LEN),
        "Wine should accept buffers larger than the extended module list"
    );
    assert_eq!(
        &store[MODULE_INFORMATION_EX_LEN..],
        &[0xaa; 8],
        "an oversized Ex query should not write after the terminator"
    );
}

#[test]
fn ours_module_information_ex_null_buffer_at_required_size_is_access_violation() {
    let result = module_information_ex(null(MODULE_INFORMATION_EX_LEN));
    assert_eq!(
        result,
        Err(InfoError::AccessViolation),
        "Wine's memset of a valid-size NULL Ex buffer should fault"
    );
    assert_eq!(
        result
            .expect_err("a valid-size NULL Ex buffer should fault")
            .status(),
        STATUS_ACCESS_VIOLATION,
        "a valid-size NULL Ex buffer should map to STATUS_ACCESS_VIOLATION"
    );
}

#[test]
fn ours_module_information_accepts_oversized_buffers_without_touching_tail() {
    let mut store = filled(MODULE_INFORMATION_LEN + 8, 0xaa);
    assert_eq!(
        module_information(buf(&mut store)),
        Ok(MODULE_INFORMATION_LEN),
        "Wine should accept buffers larger than the module list"
    );
    assert_eq!(
        &store[MODULE_INFORMATION_LEN..],
        &[0xaa; 8],
        "an oversized module query should not write after the final entry"
    );
}

#[test]
fn ours_module_information_null_buffer_at_required_size_is_access_violation() {
    let result = module_information(null(MODULE_INFORMATION_LEN));
    assert_eq!(
        result,
        Err(InfoError::AccessViolation),
        "Wine's memset of a valid-size NULL module buffer should fault"
    );
    assert_eq!(
        result
            .expect_err("a valid-size NULL module buffer should fault")
            .status(),
        STATUS_ACCESS_VIOLATION,
        "a valid-size NULL module buffer should map to STATUS_ACCESS_VIOLATION"
    );
}

/// Port of Wine's `SystemRecommendedSharedDataAlignment` query, lines 3750-3774.
#[test]
fn test_nt_info_recommended_shared_data_alignment() {
    for alignment in [32_u32, 64, 128] {
        let mut exact = filled(4, 0xaa);
        assert_eq!(
            recommended_shared_data_alignment(buf(&mut exact), alignment),
            Ok(4),
            "alignment {alignment} should fit exactly in a DWORD"
        );
        assert_eq!(
            exact,
            alignment.to_le_bytes(),
            "alignment {alignment} should be written as one little-endian DWORD"
        );

        let mut oversized = filled(8, 0xaa);
        assert_eq!(
            recommended_shared_data_alignment(buf(&mut oversized), alignment),
            Ok(4),
            "alignment {alignment} should accept an oversized buffer"
        );
        assert_eq!(
            &oversized[4..],
            &[0xaa; 4],
            "an oversized query should leave bytes after the DWORD untouched"
        );
    }
}

#[test]
fn ours_code_integrity_information_preserves_length_and_trailing_bytes() {
    let mut store = filled(12, 0xaa);
    store[..4].copy_from_slice(&0xdead_beef_u32.to_le_bytes());

    assert_eq!(
        code_integrity_information(buf(&mut store)),
        Ok(8),
        "Wine's code-integrity stub should accept a full structure"
    );
    assert_eq!(
        u32::from_le_bytes(bytes_at(&store, 0)),
        0xdead_beef,
        "Wine's stub should leave the caller's Length field unchanged"
    );
    assert_eq!(
        u32::from_le_bytes(bytes_at(&store, 4)),
        1,
        "Wine's stub should set CODEINTEGRITY_OPTION_ENABLED"
    );
    assert_eq!(
        &store[8..],
        &[0xaa; 4],
        "Wine's stub should leave bytes after the structure untouched"
    );
}

#[test]
fn ours_code_integrity_information_checks_size_before_access() {
    let mut store = filled(7, 0xaa);
    assert_eq!(
        code_integrity_information(buf(&mut store)),
        mismatch(8),
        "a short code-integrity buffer should report the eight-byte structure size"
    );
    assert_eq!(
        store, [0xaa; 7],
        "a rejected code-integrity buffer should remain untouched"
    );
    assert_eq!(
        code_integrity_information(null(7)),
        mismatch(8),
        "Wine should reject a short size before dereferencing NULL"
    );
    assert_eq!(
        code_integrity_information(null(8)),
        Err(InfoError::AccessViolation),
        "a full-size NULL code-integrity buffer should fault in Wine's write"
    );
}

#[test]
fn ours_recommended_shared_data_alignment_reports_required_size() {
    let mut store = filled(3, 0xaa);
    assert_eq!(
        recommended_shared_data_alignment(buf(&mut store), 64),
        mismatch(4),
        "a three-byte buffer should report the four-byte DWORD size"
    );
    assert_eq!(
        store, [0xaa; 3],
        "a short alignment buffer should remain untouched"
    );
    assert_eq!(
        recommended_shared_data_alignment(null(3), 64),
        mismatch(4),
        "Wine should check the short size before the NULL pointer"
    );
}

#[test]
fn ours_recommended_shared_data_alignment_null_buffer_is_access_violation() {
    assert_eq!(
        recommended_shared_data_alignment(null(4), 64),
        Err(InfoError::AccessViolation),
        "a correctly sized NULL alignment buffer should fault"
    );
}

/// Port of Wine's handle table query, lines 884-970.
#[test]
fn test_nt_info_handle_information() {
    let mut store = filled(56, 0xAA);
    assert_eq!(
        handle_information(buf(&mut store[..31]), &HANDLES),
        mismatch(0)
    );
    assert_eq!(
        handle_information(buf(&mut store[..32]), &HANDLES),
        mismatch(56)
    );

    assert_eq!(handle_information(buf(&mut store), &HANDLES), Ok(56));
    assert_eq!(u32::from_le_bytes(bytes_at(&store, 0)), 2);

    assert_eq!(
        handle_information(null(56), &HANDLES),
        Err(InfoError::AccessViolation)
    );
}

/// Port of Wine's extended handle table query, lines 972-1048.
#[test]
fn test_nt_info_extended_handle_information() {
    let mut store = filled(96, 0xAA);
    assert_eq!(
        extended_handle_information(buf(&mut store[..55]), &EXTENDED),
        mismatch(0)
    );
    assert_eq!(
        extended_handle_information(buf(&mut store[..56]), &EXTENDED),
        mismatch(96)
    );

    assert_eq!(
        extended_handle_information(buf(&mut store), &EXTENDED),
        Ok(96)
    );
    assert_eq!(u64::from_le_bytes(bytes_at(&store, 0)), 2);

    assert_eq!(
        extended_handle_information(null(56), &EXTENDED),
        Err(InfoError::AccessViolation)
    );
}

#[test]
fn ours_query_buffer_size() {
    assert_eq!(null(7).size(), 7);
    let mut store = filled(5, 0);
    assert_eq!(buf(&mut store).size(), 5);
}

#[test]
fn ours_info_error_status() {
    assert_eq!(
        InfoError::InfoLengthMismatch { return_length: 0 }.status(),
        STATUS_INFO_LENGTH_MISMATCH
    );
    assert_eq!(
        InfoError::InvalidParameter { return_length: 0 }.status(),
        STATUS_INVALID_PARAMETER
    );
    assert_eq!(InfoError::AccessViolation.status(), STATUS_ACCESS_VIOLATION);
    assert_eq!(
        InfoError::AccessViolationWithReturnLength { return_length: 64 }.status(),
        STATUS_ACCESS_VIOLATION
    );
    assert_eq!(
        InfoError::DatatypeMisalignment.status(),
        STATUS_DATATYPE_MISALIGNMENT
    );
    assert_eq!(InfoError::NotSupported.status(), STATUS_NOT_SUPPORTED);
    assert_eq!(InfoError::TooManyEntries.status(), STATUS_NO_MEMORY);
}

#[test]
fn ours_info_error_display() {
    assert_eq!(
        InfoError::InfoLengthMismatch { return_length: 16 }.to_string(),
        "information length mismatch, return length 16"
    );
    assert_eq!(
        InfoError::InvalidParameter { return_length: 0 }.to_string(),
        "invalid information parameter, return length 0"
    );
    assert_eq!(
        InfoError::AccessViolation.to_string(),
        "information buffer is NULL"
    );
    assert_eq!(
        InfoError::AccessViolationWithReturnLength { return_length: 64 }.to_string(),
        "information buffer is NULL, return length 64"
    );
    assert_eq!(
        InfoError::DatatypeMisalignment.to_string(),
        "information buffer is not 4-byte aligned"
    );
    assert_eq!(
        InfoError::NotSupported.to_string(),
        "information class is not supported"
    );
    assert_eq!(
        InfoError::TooManyEntries.to_string(),
        "too many entries for the count field"
    );

    let err: &dyn std::error::Error = &InfoError::NotSupported;
    assert_eq!(err.to_string(), "information class is not supported");
}

/// A NULL buffer with a valid size gives `AccessViolation` in the fixed-size
/// classes asserted here. A NULL buffer with a bad size gives the mismatch,
/// because the size is checked first.
#[test]
fn ours_null_buffer_access_violation() {
    assert_eq!(
        kernel_debugger_information(null(2)),
        Err(InfoError::AccessViolation)
    );
    assert_eq!(
        kernel_debugger_information_ex(null(3)),
        Err(InfoError::AccessViolation)
    );
    assert_eq!(
        time_adjustment_query(null(12)),
        Err(InfoError::AccessViolation)
    );
    assert_eq!(
        leap_second_information(null(8)),
        Err(InfoError::AccessViolation)
    );
    assert_eq!(
        registry_quota_information(null(16)),
        Err(InfoError::AccessViolation)
    );
    assert_eq!(
        processor_features(null(32), FEATURES),
        Err(InfoError::AccessViolation)
    );
    assert_eq!(
        processor_features_bitmap(null(16), BITMAP),
        Err(InfoError::AccessViolation)
    );
    assert_eq!(
        file_cache_information(null(64)),
        Err(InfoError::AccessViolation)
    );

    assert_eq!(kernel_debugger_information(null(0)), mismatch(2));
    assert_eq!(time_adjustment_query(null(11)), mismatch(12));
    assert_eq!(leap_second_information(null(7)), mismatch(8));
    assert_eq!(processor_features_bitmap(null(15), BITMAP), mismatch(16));
}

#[test]
fn ours_time_of_day_layout() {
    let mut store = filled(48, 0xAA);
    assert_eq!(time_of_day(buf(&mut store), SAMPLE_TIME), Ok(48));
    assert_eq!(
        i64::from_le_bytes(bytes_at(&store, 0)),
        SAMPLE_TIME.boot_time
    );
    assert_eq!(
        i64::from_le_bytes(bytes_at(&store, 8)),
        SAMPLE_TIME.system_time
    );
    assert_eq!(
        i64::from_le_bytes(bytes_at(&store, 16)),
        SAMPLE_TIME.time_zone_bias
    );
    assert_eq!(u32::from_le_bytes(bytes_at(&store, 24)), 0);
    assert_eq!(&store[28..], &[0u8; 20]);
}

#[test]
fn ours_time_of_day_null() {
    let prefix_error = time_of_day(null(24), SAMPLE_TIME).expect_err("NULL output should fault");
    assert_eq!(prefix_error.status(), STATUS_ACCESS_VIOLATION);
    assert_eq!(
        prefix_error,
        InfoError::AccessViolationWithReturnLength { return_length: 24 }
    );

    let zero_size_error = time_of_day(null(0), SAMPLE_TIME).expect_err("NULL output should fault");
    assert_eq!(zero_size_error.status(), STATUS_ACCESS_VIOLATION);
    assert_eq!(
        zero_size_error,
        InfoError::AccessViolationWithReturnLength { return_length: 0 }
    );

    assert_eq!(time_of_day(null(49), SAMPLE_TIME), mismatch(0));
}

#[test]
fn ours_processor_performance_layout() {
    let mut store = filled(48, 0xAA);
    assert_eq!(processor_performance(buf(&mut store), &CPUS[..1]), Ok(48));
    assert_eq!(i64::from_le_bytes(bytes_at(&store, 0)), CPUS[0].idle_time);
    assert_eq!(i64::from_le_bytes(bytes_at(&store, 8)), CPUS[0].kernel_time);
    assert_eq!(i64::from_le_bytes(bytes_at(&store, 16)), CPUS[0].user_time);
    assert_eq!(&store[24..], &[0u8; 24]);
}

/// The result is capped by the host CPU count. The extra slots stay untouched.
#[test]
fn ours_processor_performance_caps_at_host_cpus() {
    let mut store = filled(240, 0xAA);
    assert_eq!(processor_performance(buf(&mut store), &CPUS), Ok(96));
    assert_eq!(&store[96..], &[0xAA; 144]);
}

#[test]
fn ours_processor_performance_no_cpus() {
    let mut store = filled(48, 0xAA);
    assert_eq!(processor_performance(buf(&mut store), &[]), Ok(0));
    assert_eq!(&store, &[0xAA; 48]);
}

#[test]
fn ours_processor_performance_null() {
    assert_eq!(processor_performance(null(0), &CPUS), mismatch(0));
    assert_eq!(
        processor_performance(null(48), &CPUS),
        Err(InfoError::AccessViolation)
    );
}

#[test]
fn ours_leap_second_size() {
    let mut store = filled(16, 0xAA);
    assert_eq!(leap_second_information(buf(&mut store[..7])), mismatch(8));
    assert_eq!(leap_second_information(buf(&mut store)), Ok(8));
    assert_eq!(&store[8..], &[0xAA; 8]);
}

#[test]
fn ours_processor_features_short() {
    let mut store = filled(31, 0xAA);
    assert_eq!(processor_features(buf(&mut store), FEATURES), mismatch(32));
    assert_eq!(&store, &[0xAA; 31]);
}

/// Feature `i` is bit `i % 64` of word `i / 64`, stored little-endian. Word 0
/// holds bit 3, and word 1 holds bit 63.
#[test]
fn ours_processor_features_bitmap_layout() {
    let mut store = filled(16, 0xAA);
    assert_eq!(
        processor_features_bitmap(buf(&mut store), [1 << 3, 1 << 63]),
        Ok(16)
    );
    assert_eq!(store[0], 0x08);
    assert_eq!(store[15], 0x80);
    assert_eq!(&store[1..15], &[0u8; 14]);
}

/// The brand is checked before the alignment, and the alignment before the
/// size, as in the C code.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[test]
fn ours_processor_brand_string_order() {
    let empty = cpu_name("");
    let name = cpu_name("Test CPU");
    let mut store = filled(64, 0xAA);
    let off = align_offset(&store);
    let mis = off + 1;

    assert_eq!(
        processor_brand_string(buf(&mut store[mis..mis + 49]), &empty),
        Err(InfoError::NotSupported)
    );
    assert_eq!(
        processor_brand_string(buf(&mut store[off..off + 48]), &empty),
        Err(InfoError::NotSupported)
    );
    assert_eq!(
        processor_brand_string(buf(&mut store[mis..mis + 48]), &name),
        Err(InfoError::DatatypeMisalignment)
    );
    assert_eq!(
        processor_brand_string(null(49), &empty),
        Err(InfoError::NotSupported)
    );
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[test]
fn ours_processor_brand_string_null() {
    let name = cpu_name("Test CPU");
    assert_eq!(
        processor_brand_string(null(49), &name),
        Err(InfoError::AccessViolation)
    );
    assert_eq!(processor_brand_string(null(48), &name), mismatch(49));
}

/// Unsupported architectures return `NotSupported` before checking the brand,
/// alignment, size or NULL pointer, and leave caller buffers untouched.
#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
#[test]
fn ours_processor_brand_string_unsupported_architecture() {
    let name = cpu_name("Test CPU");
    let empty = cpu_name("");
    let mut store = filled(64, 0xAA);
    let off = align_offset(&store);
    let mis = off + 1;

    assert_eq!(
        processor_brand_string(buf(&mut store[mis..mis + 48]), &name),
        Err(InfoError::NotSupported)
    );
    assert_eq!(
        processor_brand_string(buf(&mut store[off..off + 48]), &name),
        Err(InfoError::NotSupported)
    );
    assert_eq!(
        processor_brand_string(buf(&mut store[mis..mis + 48]), &empty),
        Err(InfoError::NotSupported)
    );
    assert_eq!(
        processor_brand_string(null(49), &name),
        Err(InfoError::NotSupported)
    );
    assert_eq!(
        processor_brand_string(null(0), &name),
        Err(InfoError::NotSupported)
    );
    assert_eq!(&store, &[0xAA; 64]);
}

#[test]
fn ours_handle_information_layout() {
    let mut store = filled(96, 0xAA);
    assert_eq!(handle_information(buf(&mut store), &HANDLES), Ok(56));
    assert_eq!(u32::from_le_bytes(bytes_at(&store, 0)), 2);
    assert_eq!(&store[4..8], &[0u8; 4]);
    assert_handle_at(&store, 8, HANDLES[0]);
    assert_handle_at(&store, 32, HANDLES[1]);
    assert_eq!(&store[56..], &[0xAA; 40]);
}

#[test]
fn ours_handle_information_capacity() {
    let mut store = filled(32, 0xAA);
    assert_eq!(handle_information(buf(&mut store), &HANDLES), mismatch(56));
    assert_eq!(&store, &[0xAA; 32]);

    assert_eq!(handle_information(buf(&mut store), &[]), Ok(8));
    assert_eq!(&store[..8], &[0u8; 8]);
    assert_eq!(&store[8..], &[0xAA; 24]);

    assert_eq!(handle_information(buf(&mut store), &HANDLES[..1]), Ok(32));
}

/// The size is checked first, then NULL, then the entry count. A size of 32 is
/// enough for the header and one entry, so a NULL buffer of that size reports
/// `AccessViolation` rather than a mismatch.
#[test]
fn ours_handle_information_null_checks_size_first() {
    assert_eq!(handle_information(null(31), &HANDLES), mismatch(0));
    assert_eq!(
        handle_information(null(32), &HANDLES),
        Err(InfoError::AccessViolation)
    );
}

#[test]
fn ours_extended_handle_information_layout() {
    let mut store = filled(96, 0xAA);
    assert_eq!(
        extended_handle_information(buf(&mut store), &EXTENDED),
        Ok(96)
    );
    assert_eq!(u64::from_le_bytes(bytes_at(&store, 0)), 2);
    assert_eq!(&store[8..16], &[0u8; 8]);
    assert_extended_at(&store, 16, EXTENDED[0]);
    assert_extended_at(&store, 56, EXTENDED[1]);
}

#[test]
fn ours_extended_handle_information_capacity() {
    let mut store = filled(56, 0xAA);
    assert_eq!(
        extended_handle_information(buf(&mut store), &EXTENDED),
        mismatch(96)
    );
    assert_eq!(&store, &[0xAA; 56]);

    assert_eq!(
        extended_handle_information(buf(&mut store), &EXTENDED[..1]),
        Ok(56)
    );
    assert_extended_at(&store, 16, EXTENDED[0]);

    assert_eq!(extended_handle_information(buf(&mut store), &[]), Ok(16));
    assert_eq!(&store[..16], &[0u8; 16]);
    assert_extended_at(&store, 16, EXTENDED[0]);
}

/// The size is checked first, then NULL, then the entry count. Here 56 bytes
/// is enough for the header and one entry, so a NULL buffer of that size gives
/// `AccessViolation`.
#[test]
fn ours_extended_handle_information_null_checks_size_first() {
    assert_eq!(
        extended_handle_information(null(55), &EXTENDED),
        mismatch(0)
    );
    assert_eq!(
        extended_handle_information(null(56), &EXTENDED),
        Err(InfoError::AccessViolation)
    );
}
