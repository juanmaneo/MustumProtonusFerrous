//! Integration tests for `mpf_ntdll::rtl`.
//!
//! Ported from Wine's `dlls/ntdll/tests/rtl.c`, one test per meaningful case,
//! named after the Wine case in snake case. The LZNT1 rows come from
//! `test_RtlDecompressBuffer`. The generic-table cases follow the Wine tests
//! that the arena-backed port can observe. The randomized table test compares
//! the port against a `BTreeSet` model.
//!
//! # Skipped Wine cases

//! - Cases that need the OS: `test_HandleTables`, `test_RtlThreadErrorMode`,
//!   `test_RtlDeleteTimer`, `test_LdrAddRefDll`, `test_LdrLockLoaderLock`,
//!   `test_LdrEnumerateLoadedModules`, `test_LdrRegisterDllNotification`,
//!   `test_LdrProcessRelocationBlock`, `test_RtlIsCriticalSectionLocked`,
//!   `test_RtlInitializeCriticalSectionEx`, `test_RtlLeaveCriticalSection`,
//!   `test_RtlDestroyHeap`, `test_RtlCreateHeap`,
//!   `test_RtlFindExportedRoutineByName`, `test_user_procs`, `test_DbgPrint`,
//!   `test_RtlQueryProcessDebugInformation`.
//! - Cases from other Wine files: `string.c` (memory compare, fill, move, and
//!   zero), `sec.c` (SIDs, ACLs, security descriptors, access masks), and
//!   `rtlstr.c` (IPv4 and IPv6).
//!
//! # Wine todo deviations
//! - Wine's todo expects padding at offsets 1 and 4095 for rows with empty
//!   text. The port writes no bytes there, and these tests assert that.
//! - Wine's todo expects `RtlCompressBuffer` on `"WineWineWine"` to write fewer
//!   than 13 bytes. The port stores the chunk uncompressed and writes 15 bytes.
//! - `test_pointer_encoding` uses fixed cookies. Wine reads the process cookie
//!   from the OS.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashSet};
use std::fmt::Debug;

use mpf_ntdll::ntstatus::{
    STATUS_ACCESS_VIOLATION, STATUS_BAD_COMPRESSION_BUFFER, STATUS_BUFFER_TOO_SMALL,
    STATUS_INVALID_PARAMETER, STATUS_SUCCESS, STATUS_UNSUPPORTED_COMPRESSION,
};
use mpf_ntdll::rtl::{
    compress_buffer, convert_device_family_info_to_string, decompress_buffer, decompress_fragment,
    get_compression_workspace_size, get_device_family_info_enum, rtl_compress_buffer,
    rtl_compute_crc32, rtl_convert_device_family_info_to_string, rtl_decode_pointer,
    rtl_decompress_buffer, rtl_decompress_fragment, rtl_encode_pointer,
    rtl_get_compression_workspace_size, rtl_get_current_transaction,
    rtl_get_device_family_info_enum, rtl_query_process_placeholder_compatibility_mode, rtl_random,
    rtl_random_ex, rtl_set_current_transaction, rtl_ulong_byte_swap, rtl_ulonglong_byte_swap,
    rtl_uniform, rtl_ushort_byte_swap, CompressionError, DeviceFamilyError, DeviceFamilyInfo,
    ElementId, GenericTable, RandomState,
};

const FORMAT_NONE: u16 = 0;
const FORMAT_DEFAULT: u16 = 1;
const FORMAT_LZNT1: u16 = 2;
const FORMAT_LZNT1_MAXIMUM: u16 = 0x0102;
const FORMAT_UNKNOWN: u16 = 0xff;

/// Fills the output buffers so that writes past the reported length show up.
const SENTINEL: u8 = 0x11;
const BUFFER_CAPACITY: usize = 0x2000;
const LZNT1_WORKSPACE_LEN: usize = 0x1000;

const VALUES: [u32; 9] = [1, 9, 5, 4, 7, 2, 3, 8, 6];
const ELEMENTS: [u32; 16] = [9, 1, 5, 4, 15, 11, 2, 3, 8, 6, 0, 10, 13, 14, 7, 12];

/// One row of Wine's `test_RtlDecompressBuffer` table. `expected` is the result
/// of decompressing the whole input into a large buffer.
struct LzntCase {
    compressed: &'static [u8],
    expected: Result<&'static [u8], CompressionError>,
}

const LZNT1_CASES: &[LzntCase] = &[
    LzntCase {
        compressed: &[0x03, 0x30, b'W', b'i', b'n', b'e'],
        expected: Ok(b"Wine"),
    },
    LzntCase {
        compressed: &[0x07, 0x30, b'W', b'i', b'n', b'e', b'W', b'i', b'n', b'e'],
        expected: Ok(b"WineWine"),
    },
    LzntCase {
        compressed: &[0x04, 0xB0, 0x00, b'W', b'i', b'n', b'e'],
        expected: Ok(b"Wine"),
    },
    LzntCase {
        compressed: &[
            0x08, 0xB0, 0x00, b'W', b'i', b'n', b'e', b'W', b'i', b'n', b'e',
        ],
        expected: Ok(b"WineWine"),
    },
    LzntCase {
        compressed: &[0x06, 0xB0, 0x10, b'W', b'i', b'n', b'e', 0x01, 0x30],
        expected: Ok(b"WineWine"),
    },
    LzntCase {
        compressed: &[0x06, 0xB0, 0x10, b'W', b'i', b'n', b'e', 0x05, 0x30],
        expected: Ok(b"WineWineWine"),
    },
    LzntCase {
        compressed: &[0x06, 0xB0, 0x30, b'W', b'i', b'n', b'e', 0x01, 0x30],
        expected: Ok(b"WineWine"),
    },
    LzntCase {
        compressed: &[0x01, 0xB0, 0x02, b'W'],
        expected: Ok(b"W"),
    },
    LzntCase {
        compressed: &[
            0x03, 0x30, b'W', b'i', b'n', b'e', 0x00, 0x00, 0x03, 0x30, b'W', b'i', b'n', b'e',
        ],
        expected: Ok(b"Wine"),
    },
    LzntCase {
        compressed: &[
            0x14, 0xB0, 0x00, b'A', b'B', b'C', b'D', b'E', b'F', b'G', b'H', 0x00, b'I', b'J',
            b'K', b'L', b'M', b'N', b'O', b'P', 0x01, 0x01, 0xF0,
        ],
        expected: Ok(b"ABCDEFGHIJKLMNOPABCD"),
    },
    LzntCase {
        compressed: &[
            0x15, 0xB0, 0x00, b'A', b'B', b'C', b'D', b'E', b'F', b'G', b'H', 0x00, b'I', b'J',
            b'K', b'L', b'M', b'N', b'O', b'P', 0x02, b'A', 0x00, 0x78,
        ],
        expected: Ok(b"ABCDEFGHIJKLMNOPABCD"),
    },
    LzntCase {
        compressed: &[0x03, 0x20, b'W', b'i', b'n', b'e'],
        expected: Ok(b"Wine"),
    },
    LzntCase {
        compressed: &[0x04, 0xA0, 0x00, b'W', b'i', b'n', b'e'],
        expected: Ok(b"Wine"),
    },
    LzntCase {
        compressed: &[0x00, 0xB0, 0x02, 0x01],
        expected: Ok(b""),
    },
    LzntCase {
        compressed: &[0x00, 0xB0, 0x00],
        expected: Ok(b""),
    },
    LzntCase {
        compressed: &[0x00, 0xB0, 0x01],
        expected: Ok(b""),
    },
    LzntCase {
        compressed: &[],
        expected: Err(CompressionError::BadCompressionBuffer),
    },
    LzntCase {
        compressed: &[0x01],
        expected: Err(CompressionError::BadCompressionBuffer),
    },
    LzntCase {
        compressed: &[0x00, 0x30],
        expected: Err(CompressionError::BadCompressionBuffer),
    },
    LzntCase {
        compressed: &[0x06, 0xB0, 0x10, b'W', b'i', b'n', b'e', 0x05, 0x40],
        expected: Err(CompressionError::BadCompressionBuffer),
    },
    LzntCase {
        compressed: &[0x05, 0xB0, 0x10, b'W', b'i', b'n', b'e', 0x05],
        expected: Err(CompressionError::BadCompressionBuffer),
    },
    LzntCase {
        compressed: &[0x07, 0x30, b'W', b'i', b'n', b'e'],
        expected: Err(CompressionError::BadCompressionBuffer),
    },
    LzntCase {
        compressed: &[0x08, 0xB0, 0x00, b'W', b'i', b'n', b'e'],
        expected: Err(CompressionError::BadCompressionBuffer),
    },
    LzntCase {
        compressed: &[0x00, 0xB0, 0x02, 0x00, 0xB0],
        expected: Err(CompressionError::BadCompressionBuffer),
    },
];

/// Runs `decode` on a buffer of `limit` bytes and returns the bytes it wrote.
/// Bytes past the reported length must still hold the sentinel.
fn decoded_prefix<E: Debug>(
    limit: usize,
    decode: impl FnOnce(&mut [u8]) -> Result<usize, E>,
) -> Result<Vec<u8>, E> {
    let mut buf = vec![SENTINEL; BUFFER_CAPACITY];
    let written = decode(&mut buf[..limit])?;
    assert!(
        written <= limit,
        "wrote {written} bytes into a {limit}-byte buffer"
    );
    assert!(
        buf[written..].iter().all(|&byte| byte == SENTINEL),
        "bytes past the reported length were written"
    );
    Ok(buf[..written].to_vec())
}

fn buffer_prefix(input: &[u8], limit: usize) -> Result<Vec<u8>, CompressionError> {
    decoded_prefix(limit, |out| decompress_buffer(FORMAT_LZNT1, out, input))
}

fn fragment_prefix(input: &[u8], offset: usize, limit: usize) -> Result<Vec<u8>, CompressionError> {
    let mut workspace = vec![0u8; LZNT1_WORKSPACE_LEN];
    decoded_prefix(limit, |out| {
        decompress_fragment(
            FORMAT_LZNT1,
            out,
            input,
            offset,
            Some(workspace.as_mut_slice()),
        )
    })
}

/// Checks the outputs that end exactly at the expected text, and one byte
/// before it.
fn check_short_outputs(index: usize, input: &[u8], text: &[u8]) {
    if !text.is_empty() {
        assert_eq!(
            buffer_prefix(input, text.len()),
            Ok(text.to_vec()),
            "row {index}: output that exactly fits"
        );
    }
    if text.len() > 1 {
        assert_eq!(
            buffer_prefix(input, text.len() - 1),
            Ok(text[..text.len() - 1].to_vec()),
            "row {index}: output one byte short"
        );
    }
}

/// Port of `is_incomplete_chunk` in `test_RtlDecompressBuffer`. It reports
/// whether the input is too short for a chunk header, or whether a chunk runs
/// past the end. With `check_all` it walks every chunk, otherwise only the
/// first.
fn is_incomplete_chunk(compressed: &[u8], check_all: bool) -> bool {
    if compressed.len() <= 2 {
        return true;
    }
    let mut rest = compressed;
    while rest.len() >= 2 {
        let header = u16::from_le_bytes([rest[0], rest[1]]);
        let chunk_len = usize::from(header & 0x0fff) + 1;
        if rest.len() < 2 + chunk_len {
            return true;
        }
        if !check_all {
            break;
        }
        rest = &rest[2 + chunk_len..];
    }
    false
}

/// Checks one row of the LZNT1 table with every probe that Wine's
/// `test_RtlDecompressBuffer` makes.
fn check_lznt1_row(index: usize, case: &LzntCase) {
    let input = case.compressed;
    let expected = case.expected.map(<[u8]>::to_vec);

    assert_eq!(
        buffer_prefix(input, BUFFER_CAPACITY),
        expected,
        "row {index}: full-size output"
    );
    assert_eq!(
        decoded_prefix(BUFFER_CAPACITY, |out| {
            decompress_buffer(FORMAT_LZNT1_MAXIMUM, out, input)
        }),
        expected,
        "row {index}: maximum engine format"
    );
    assert_eq!(
        fragment_prefix(input, 0, BUFFER_CAPACITY),
        expected,
        "row {index}: fragment at offset 0"
    );

    // Error rows have no text, so the loop body runs only for `Ok` rows.
    for text in case.expected.iter() {
        check_short_outputs(index, input, text);
    }

    let zero_expected: Result<Vec<u8>, CompressionError> = if is_incomplete_chunk(input, false) {
        Err(CompressionError::BadCompressionBuffer)
    } else {
        Ok(Vec::new())
    };
    assert_eq!(
        decoded_prefix(0, |out| decompress_buffer(FORMAT_LZNT1, out, input)),
        zero_expected,
        "row {index}: zero-size output"
    );

    // Wine's todo expects padding here for empty-text rows. The port writes
    // no bytes.
    let from_one = case
        .expected
        .map(|text| text.get(1..).map_or(Vec::new(), <[u8]>::to_vec));
    assert_eq!(
        fragment_prefix(input, 1, BUFFER_CAPACITY),
        from_one,
        "row {index}: fragment at offset 1"
    );

    // Wine's todo expects a single padding byte here for empty-text rows. The
    // port writes no bytes.
    let from_4095 = case.expected.map(|_| Vec::new());
    assert_eq!(
        fragment_prefix(input, 4095, BUFFER_CAPACITY),
        from_4095,
        "row {index}: fragment at offset 4095"
    );

    let from_4096: Result<Vec<u8>, CompressionError> = if is_incomplete_chunk(input, true) {
        case.expected.map(|_| Vec::new())
    } else {
        Ok(Vec::new())
    };
    assert_eq!(
        fragment_prefix(input, 4096, BUFFER_CAPACITY),
        from_4096,
        "row {index}: fragment at offset 4096"
    );
}

fn bytes_table() -> GenericTable<impl Fn(&[u8], &[u8]) -> Ordering> {
    GenericTable::new(|existing: &[u8], query: &[u8]| existing.cmp(query))
}

fn key(value: u32) -> [u8; 4] {
    value.to_be_bytes()
}

fn value_of(bytes: &[u8]) -> u32 {
    u32::from_be_bytes(bytes.try_into().expect("element is 4 bytes"))
}

fn value_at<F>(table: &GenericTable<F>, id: ElementId) -> u32 {
    value_of(table.element(id).expect("id names a live element"))
}

fn insert_all<F>(table: &mut GenericTable<F>, values: &[u32])
where
    F: Fn(&[u8], &[u8]) -> Ordering,
{
    for &value in values {
        table.insert_element(&key(value));
    }
}

fn collect_without_splaying<F>(table: &GenericTable<F>) -> Vec<u32> {
    let mut values = Vec::new();
    let mut cursor = table.enumerate_without_splaying(None);
    while let Some(id) = cursor {
        values.push(value_at(table, id));
        cursor = table.enumerate_without_splaying(Some(id));
    }
    values
}

#[test]
fn test_rtl_byte_swap() {
    assert_eq!(rtl_ushort_byte_swap(0x1234), 0x3412);
    assert_eq!(rtl_ulong_byte_swap(0x8765_4321), 0x2143_6587);
    assert_eq!(
        rtl_ulonglong_byte_swap(0x7654_3210_8765_4321),
        0x2143_6587_1032_5476
    );
}

#[test]
fn test_rtl_uniform() {
    let cases = [
        (0, 0x7fff_ffc3),
        (0x8000_0000, 0x7fff_ffb1),
        (0x7fff_ffff, 0x7fff_ffc3),
        (1, 0x7fff_ffb1),
    ];
    for (start, expected) in cases {
        let mut seed = start;
        assert_eq!(rtl_uniform(&mut seed), expected, "seed {start:#x}");
    }

    let mut walk = 0u32;
    for _ in 0..1000 {
        let before = walk;
        let next = rtl_uniform(&mut walk);
        let model = (u64::from(before) * 0x7fff_ffed + 0x7fff_ffc3) % 0x7fff_ffff;
        assert_eq!(u64::from(next), model, "step from {before:#x}");
        assert_eq!(walk, next);
    }
}

#[test]
fn test_rtl_random() {
    let mut seed = 0u32;
    let mut state = RandomState::default();
    let mut seen = HashSet::new();
    for _ in 0..512 {
        let value = rtl_random(&mut seed, &mut state);
        assert_ne!(seed, value, "seed must not equal the output");
        assert!(seen.insert(value), "RtlRandom repeated {value:#x}");
    }
}

#[test]
fn test_rtl_random_ex() {
    let mut plain_seed = 0u32;
    let mut plain_state = RandomState::default();
    let mut ex_seed = 0u32;
    let mut ex_state = RandomState::default();
    for step in 0..512 {
        assert_eq!(
            rtl_random(&mut plain_seed, &mut plain_state),
            rtl_random_ex(&mut ex_seed, &mut ex_state),
            "step {step}"
        );
    }
}

#[test]
fn test_rtl_compute_crc32() {
    assert_eq!(
        rtl_compute_crc32(0, Some(b"This is a test!\0")),
        0x4086_1dc2
    );
    assert_eq!(rtl_compute_crc32(0, Some(b"123456789")), 0xcbf4_3926);
    assert_eq!(rtl_compute_crc32(0, None), 0);
    assert_eq!(rtl_compute_crc32(0x1234, Some(&[])), 0x1234);

    let (head, tail) = b"123456789".split_at(4);
    let chained = rtl_compute_crc32(rtl_compute_crc32(0, Some(head)), Some(tail));
    assert_eq!(chained, rtl_compute_crc32(0, Some(b"123456789")));
}

#[test]
fn test_rtl_compress_buffer() {
    const INPUT: &[u8] = b"WineWineWine\0";
    let mut out = vec![SENTINEL; BUFFER_CAPACITY];

    assert_eq!(
        compress_buffer(FORMAT_NONE, INPUT, &mut out),
        Err(CompressionError::InvalidParameter)
    );
    assert_eq!(
        compress_buffer(FORMAT_DEFAULT, INPUT, &mut out),
        Err(CompressionError::InvalidParameter)
    );
    assert_eq!(
        compress_buffer(FORMAT_UNKNOWN, INPUT, &mut out),
        Err(CompressionError::UnsupportedCompression)
    );
    assert!(
        out.iter().all(|&byte| byte == SENTINEL),
        "rejected formats must not write"
    );

    assert_eq!(compress_buffer(FORMAT_LZNT1, INPUT, &mut out), Ok(15));
    let header = u16::from_le_bytes([out[0], out[1]]);
    assert_eq!(header & 0x7000, 0x3000, "chunk signature");
    assert_eq!(header & 0x0fff, 12, "chunk size minus one");

    let mut round = vec![SENTINEL; BUFFER_CAPACITY];
    assert_eq!(
        decompress_buffer(FORMAT_LZNT1, &mut round, &out[..15]),
        Ok(13)
    );
    assert_eq!(&round[..13], INPUT);
    assert_eq!(round[13], SENTINEL);
    assert!(
        out[15..].iter().all(|&byte| byte == SENTINEL),
        "bytes past the output must stay untouched"
    );

    let mut small = [0u8; 4];
    assert_eq!(
        compress_buffer(FORMAT_LZNT1, INPUT, &mut small),
        Err(CompressionError::BufferTooSmall)
    );

    assert_eq!(compress_buffer(FORMAT_LZNT1, &[], &mut out), Ok(0));

    let big = vec![0x5au8; 0x1001];
    let mut packed = vec![SENTINEL; BUFFER_CAPACITY];
    assert_eq!(compress_buffer(FORMAT_LZNT1, &big, &mut packed), Ok(4101));
    let mut unpacked = vec![SENTINEL; BUFFER_CAPACITY];
    assert_eq!(
        decompress_buffer(FORMAT_LZNT1, &mut unpacked, &packed[..4101]),
        Ok(0x1001)
    );
    assert_eq!(&unpacked[..0x1001], big.as_slice());
}

#[test]
fn test_rtl_compress_buffer_writes_lznt1_output() {
    const INPUT: &[u8] = b"WineWineWine\0";
    let mut compressed = vec![SENTINEL; BUFFER_CAPACITY];
    let mut final_size = u32::MAX;
    let mut workspace = [SENTINEL; 16];
    assert_eq!(
        rtl_compress_buffer(
            FORMAT_LZNT1_MAXIMUM,
            INPUT,
            &mut compressed,
            0,
            Some(&mut final_size),
            Some(&mut workspace),
        ),
        STATUS_SUCCESS,
        "LZNT1 compression should succeed with engine flags and ignored arguments"
    );
    assert_eq!(
        final_size, 15,
        "compressed size should include its chunk header"
    );
    let header = u16::from_le_bytes([compressed[0], compressed[1]]);
    assert_eq!(header & 0x7000, 0x3000, "chunk signature should be present");
    assert_eq!(
        header & 0x0fff,
        12,
        "header should encode the payload length"
    );
    assert_eq!(
        &compressed[2..15],
        INPUT,
        "chunk payload should be unchanged"
    );
    assert!(
        compressed[15..].iter().all(|&byte| byte == SENTINEL),
        "bytes after the compressed result should remain untouched"
    );

    let mut round_trip = vec![SENTINEL; BUFFER_CAPACITY];
    assert_eq!(
        decompress_buffer(FORMAT_LZNT1, &mut round_trip, &compressed[..15]),
        Ok(INPUT.len()),
        "compressed output should round-trip through the public decompressor"
    );
    assert_eq!(&round_trip[..INPUT.len()], INPUT);
    assert_eq!(round_trip[INPUT.len()], SENTINEL);
    assert!(
        workspace.iter().all(|&byte| byte == SENTINEL),
        "compression workspace should remain untouched"
    );
}

#[test]
fn test_rtl_compress_buffer_empty_input_sets_zero_final_size() {
    let mut compressed = [SENTINEL; 4];
    let mut final_size = u32::MAX;
    assert_eq!(
        rtl_compress_buffer(
            FORMAT_LZNT1,
            &[],
            &mut compressed,
            0,
            Some(&mut final_size),
            None,
        ),
        STATUS_SUCCESS,
        "empty input should compress successfully"
    );
    assert_eq!(
        final_size, 0,
        "empty input should report zero compressed bytes"
    );
    assert!(
        compressed.iter().all(|&byte| byte == SENTINEL),
        "empty input should not write a chunk"
    );
}

#[test]
fn test_rtl_compress_buffer_accepts_missing_final_size_and_workspace() {
    let mut compressed = [SENTINEL; 3];
    assert_eq!(
        rtl_compress_buffer(FORMAT_LZNT1, b"x", &mut compressed, u32::MAX, None, None),
        STATUS_SUCCESS,
        "final-size and workspace outputs may both be absent"
    );
    assert_eq!(u16::from_le_bytes([compressed[0], compressed[1]]), 0x3000);
    assert_eq!(compressed[2], b'x');
}

#[test]
fn test_rtl_compress_buffer_format_errors_preserve_outputs() {
    for (format, expected_status) in [
        (FORMAT_NONE, STATUS_INVALID_PARAMETER),
        (FORMAT_DEFAULT, STATUS_INVALID_PARAMETER),
        (FORMAT_UNKNOWN, STATUS_UNSUPPORTED_COMPRESSION),
    ] {
        let mut compressed = [SENTINEL; 16];
        let mut final_size = 0xdead_beef;
        assert_eq!(
            rtl_compress_buffer(
                format,
                b"Wine",
                &mut compressed,
                0,
                Some(&mut final_size),
                None,
            ),
            expected_status,
            "format {format:#06x} should return its matching NTSTATUS"
        );
        assert_eq!(final_size, 0xdead_beef, "failure must preserve final size");
        assert!(
            compressed.iter().all(|&byte| byte == SENTINEL),
            "unsupported formats must not write compressed bytes"
        );
    }
}

#[test]
fn test_rtl_compress_buffer_small_output_preserves_final_size() {
    let mut compressed = [SENTINEL; 4];
    let mut final_size = 0xdead_beef;
    assert_eq!(
        rtl_compress_buffer(
            FORMAT_LZNT1,
            b"WineWineWine\0",
            &mut compressed,
            4096,
            Some(&mut final_size),
            None,
        ),
        STATUS_BUFFER_TOO_SMALL,
        "output that cannot hold the first whole chunk should fail"
    );
    assert_eq!(final_size, 0xdead_beef, "failure must preserve final size");
    assert!(
        compressed.iter().all(|&byte| byte == SENTINEL),
        "an incomplete first chunk must not be written"
    );
}

#[test]
fn test_rtl_compress_buffer_keeps_complete_chunks_before_small_buffer_error() {
    let uncompressed = vec![0x5au8; 0x1001];
    let mut compressed = vec![SENTINEL; 0x1002];
    let mut final_size = 0xdead_beef;
    assert_eq!(
        rtl_compress_buffer(
            FORMAT_LZNT1,
            &uncompressed,
            &mut compressed,
            0,
            Some(&mut final_size),
            None,
        ),
        STATUS_BUFFER_TOO_SMALL,
        "a buffer missing room for the second chunk should fail"
    );
    assert_eq!(final_size, 0xdead_beef, "failure must preserve final size");
    assert_eq!(
        u16::from_le_bytes([compressed[0], compressed[1]]),
        0x3fff,
        "the complete first chunk should retain its LZNT1 header"
    );
    assert!(
        compressed[2..].iter().all(|&byte| byte == 0x5a),
        "the complete first chunk should remain written after failure"
    );
}

#[test]
fn test_rtl_get_compression_work_space_size() {
    assert_eq!(
        get_compression_workspace_size(FORMAT_NONE),
        Err(CompressionError::InvalidParameter)
    );
    assert_eq!(
        get_compression_workspace_size(FORMAT_DEFAULT),
        Err(CompressionError::InvalidParameter)
    );
    assert_eq!(
        get_compression_workspace_size(FORMAT_UNKNOWN),
        Err(CompressionError::UnsupportedCompression)
    );
    assert_eq!(
        get_compression_workspace_size(FORMAT_LZNT1),
        Ok((16, 0x1000))
    );
    assert_eq!(
        get_compression_workspace_size(FORMAT_LZNT1_MAXIMUM),
        Ok((16, 0x1000))
    );
}

#[test]
fn test_rtl_get_compression_workspace_size_writes_outputs() {
    let mut compress_workspace = u32::MAX;
    let mut decompress_workspace = u32::MAX;
    assert_eq!(
        rtl_get_compression_workspace_size(
            FORMAT_LZNT1_MAXIMUM,
            Some(&mut compress_workspace),
            Some(&mut decompress_workspace),
        ),
        STATUS_SUCCESS,
        "LZNT1 workspace query should succeed when engine flags are set"
    );
    assert_eq!(
        compress_workspace, 16,
        "compress workspace should be 16 bytes"
    );
    assert_eq!(
        decompress_workspace, 0x1000,
        "decompress workspace should be 4 KiB"
    );
}

#[test]
fn test_rtl_get_compression_workspace_size_accepts_missing_outputs() {
    let mut compress_workspace = u32::MAX;
    assert_eq!(
        rtl_get_compression_workspace_size(FORMAT_LZNT1, Some(&mut compress_workspace), None),
        STATUS_SUCCESS,
        "a missing decompress output should be allowed"
    );
    assert_eq!(
        compress_workspace, 16,
        "provided compress output should be written"
    );

    let mut decompress_workspace = u32::MAX;
    assert_eq!(
        rtl_get_compression_workspace_size(FORMAT_LZNT1, None, Some(&mut decompress_workspace)),
        STATUS_SUCCESS,
        "a missing compress output should be allowed"
    );
    assert_eq!(
        decompress_workspace, 0x1000,
        "provided decompress output should be written"
    );

    assert_eq!(
        rtl_get_compression_workspace_size(FORMAT_LZNT1, None, None),
        STATUS_SUCCESS,
        "both outputs may be absent"
    );
}

#[test]
fn test_rtl_get_compression_workspace_size_errors_preserve_outputs() {
    for (format, expected_status) in [
        (FORMAT_NONE, STATUS_INVALID_PARAMETER),
        (FORMAT_DEFAULT, STATUS_INVALID_PARAMETER),
        (FORMAT_UNKNOWN, STATUS_UNSUPPORTED_COMPRESSION),
    ] {
        let mut compress_workspace = 0xdead_beef;
        let mut decompress_workspace = 0xdead_beef;
        assert_eq!(
            rtl_get_compression_workspace_size(
                format,
                Some(&mut compress_workspace),
                Some(&mut decompress_workspace),
            ),
            expected_status,
            "format {format:#06x} should return its corresponding NTSTATUS"
        );
        assert_eq!(
            compress_workspace, 0xdead_beef,
            "invalid format must leave compress output unchanged"
        );
        assert_eq!(
            decompress_workspace, 0xdead_beef,
            "invalid format must leave decompress output unchanged"
        );
    }
}

#[test]
fn test_rtl_decompress_buffer() {
    let mut out = [0u8; 16];
    let input = [0x00, 0xb0, 0x00];
    assert_eq!(
        decompress_buffer(FORMAT_NONE, &mut out, &input),
        Err(CompressionError::InvalidParameter)
    );
    assert_eq!(
        decompress_buffer(FORMAT_DEFAULT, &mut out, &input),
        Err(CompressionError::InvalidParameter)
    );
    assert_eq!(
        decompress_buffer(FORMAT_UNKNOWN, &mut out, &input),
        Err(CompressionError::UnsupportedCompression)
    );

    for (index, case) in LZNT1_CASES.iter().enumerate() {
        check_lznt1_row(index, case);
    }
}

#[test]
fn test_rtl_decompress_buffer_lznt1_table_maps_status_and_size() {
    for (index, case) in LZNT1_CASES.iter().enumerate() {
        let mut uncompressed = vec![SENTINEL; BUFFER_CAPACITY];
        let mut final_size = 0xdead_beef;
        let status = rtl_decompress_buffer(
            FORMAT_LZNT1_MAXIMUM,
            &mut uncompressed,
            case.compressed,
            Some(&mut final_size),
        );
        match case.expected {
            Ok(expected) => {
                let expected_size =
                    u32::try_from(expected.len()).expect("Wine fixture output fits in ULONG");
                assert_eq!(status, STATUS_SUCCESS, "row {index}: decompression status");
                assert_eq!(final_size, expected_size, "row {index}: decompressed size");
                assert_eq!(
                    &uncompressed[..expected.len()],
                    expected,
                    "row {index}: decompressed bytes"
                );
                assert_eq!(
                    uncompressed[expected.len()],
                    SENTINEL,
                    "row {index}: output past decompressed bytes"
                );
            }
            Err(error) => {
                assert_eq!(
                    error,
                    CompressionError::BadCompressionBuffer,
                    "row {index}: malformed fixture should report the compression error"
                );
                assert_eq!(
                    status, STATUS_BAD_COMPRESSION_BUFFER,
                    "row {index}: malformed input status"
                );
                assert_eq!(
                    final_size, 0xdead_beef,
                    "row {index}: malformed input must preserve final size"
                );
            }
        }
    }
}

#[test]
fn test_rtl_decompress_buffer_format_errors_preserve_outputs() {
    for (format, expected_status) in [
        (FORMAT_NONE, STATUS_INVALID_PARAMETER),
        (FORMAT_DEFAULT, STATUS_INVALID_PARAMETER),
        (FORMAT_UNKNOWN, STATUS_UNSUPPORTED_COMPRESSION),
    ] {
        let mut uncompressed = [SENTINEL; 8];
        let mut final_size = 0xdead_beef;
        assert_eq!(
            rtl_decompress_buffer(
                format,
                &mut uncompressed,
                LZNT1_CASES[0].compressed,
                Some(&mut final_size),
            ),
            expected_status,
            "format {format:#06x} should return its matching NTSTATUS"
        );
        assert_eq!(
            final_size, 0xdead_beef,
            "format error must preserve final size"
        );
        assert!(
            uncompressed.iter().all(|&byte| byte == SENTINEL),
            "format errors must not write decompressed bytes"
        );
    }
}

#[test]
fn test_rtl_decompress_buffer_reports_partial_output_as_success() {
    const COMPRESSED: &[u8] = &[0x07, 0x30, b'W', b'i', b'n', b'e', b'W', b'i', b'n', b'e'];
    const EXPECTED: &[u8] = b"WineWine";

    let mut exact_output = [SENTINEL; 8];
    let mut exact_final_size = u32::MAX;
    assert_eq!(
        rtl_decompress_buffer(
            FORMAT_LZNT1,
            &mut exact_output,
            COMPRESSED,
            Some(&mut exact_final_size),
        ),
        STATUS_SUCCESS,
        "an exactly fitting output should succeed"
    );
    assert_eq!(exact_final_size, 8, "exact output should report all bytes");
    assert_eq!(&exact_output, EXPECTED);

    let mut short_output = [SENTINEL; 7];
    let mut short_final_size = u32::MAX;
    assert_eq!(
        rtl_decompress_buffer(
            FORMAT_LZNT1,
            &mut short_output,
            COMPRESSED,
            Some(&mut short_final_size),
        ),
        STATUS_SUCCESS,
        "a short output buffer should return the successfully written prefix"
    );
    assert_eq!(
        short_final_size, 7,
        "short output should report bytes written"
    );
    assert_eq!(&short_output, &EXPECTED[..7]);
}

#[test]
fn test_rtl_decompress_buffer_zero_capacity_reports_success() {
    let mut uncompressed: [u8; 0] = [];
    let mut final_size = u32::MAX;
    assert_eq!(
        rtl_decompress_buffer(
            FORMAT_LZNT1,
            &mut uncompressed,
            LZNT1_CASES[0].compressed,
            Some(&mut final_size),
        ),
        STATUS_SUCCESS,
        "a valid chunk with zero output capacity should succeed"
    );
    assert_eq!(
        final_size, 0,
        "zero capacity should report zero output bytes"
    );
}

#[test]
fn test_rtl_decompress_buffer_accepts_missing_final_size() {
    let mut uncompressed = [SENTINEL; 5];
    assert_eq!(
        rtl_decompress_buffer(
            FORMAT_LZNT1,
            &mut uncompressed,
            LZNT1_CASES[0].compressed,
            None,
        ),
        STATUS_SUCCESS,
        "the final-size output may be absent"
    );
    assert_eq!(&uncompressed[..4], b"Wine");
    assert_eq!(uncompressed[4], SENTINEL);
}

#[test]
fn test_rtl_decompress_fragment_workspace() {
    const COMPRESSED: &[u8] = &[0x04, 0xb0, 0x00, b'W', b'i', b'n', b'e'];
    const PLAIN: &[u8] = &[0x03, 0x30, b'W', b'i', b'n', b'e'];
    let mut out = vec![SENTINEL; BUFFER_CAPACITY];

    assert_eq!(
        decompress_fragment(FORMAT_LZNT1, &mut out, COMPRESSED, 1, None),
        Err(CompressionError::AccessViolation)
    );

    let mut small_workspace = vec![0u8; 0x800];
    assert_eq!(
        decompress_fragment(
            FORMAT_LZNT1,
            &mut out,
            COMPRESSED,
            1,
            Some(small_workspace.as_mut_slice())
        ),
        Err(CompressionError::InvalidParameter)
    );

    let mut full_workspace = vec![0u8; LZNT1_WORKSPACE_LEN];
    assert_eq!(
        decompress_fragment(
            FORMAT_LZNT1,
            &mut out,
            COMPRESSED,
            1,
            Some(full_workspace.as_mut_slice())
        ),
        Ok(3)
    );
    assert_eq!(&out[..3], b"ine");

    assert_eq!(
        decompress_fragment(FORMAT_LZNT1, &mut out, COMPRESSED, 0, None),
        Ok(4)
    );
    assert_eq!(&out[..4], b"Wine");

    assert_eq!(
        fragment_prefix(PLAIN, 1, BUFFER_CAPACITY),
        Ok(b"ine".to_vec())
    );
}

#[test]
fn test_rtl_decompress_fragment_lznt1_table_maps_status_and_size() {
    for (index, case) in LZNT1_CASES.iter().enumerate() {
        let mut uncompressed = vec![SENTINEL; BUFFER_CAPACITY];
        let mut final_size = 0xdead_beef;
        let status = rtl_decompress_fragment(
            FORMAT_LZNT1_MAXIMUM,
            &mut uncompressed,
            case.compressed,
            0,
            Some(&mut final_size),
            None,
        );
        match case.expected {
            Ok(expected) => {
                let expected_size =
                    u32::try_from(expected.len()).expect("Wine fixture output fits in ULONG");
                assert_eq!(status, STATUS_SUCCESS, "row {index}: fragment status");
                assert_eq!(final_size, expected_size, "row {index}: fragment size");
                assert_eq!(
                    &uncompressed[..expected.len()],
                    expected,
                    "row {index}: fragment bytes"
                );
                assert_eq!(
                    uncompressed[expected.len()],
                    SENTINEL,
                    "row {index}: output past fragment bytes"
                );
            }
            Err(error) => {
                assert_eq!(
                    error,
                    CompressionError::BadCompressionBuffer,
                    "row {index}: malformed fixture error"
                );
                assert_eq!(
                    status, STATUS_BAD_COMPRESSION_BUFFER,
                    "row {index}: malformed fragment status"
                );
                assert_eq!(
                    final_size, 0xdead_beef,
                    "row {index}: malformed input must preserve final size"
                );
            }
        }
    }
}

#[test]
fn test_rtl_decompress_fragment_format_errors_preserve_outputs() {
    for (format, expected_status) in [
        (FORMAT_NONE, STATUS_INVALID_PARAMETER),
        (FORMAT_DEFAULT, STATUS_INVALID_PARAMETER),
        (FORMAT_UNKNOWN, STATUS_UNSUPPORTED_COMPRESSION),
    ] {
        let mut uncompressed = [SENTINEL; 8];
        let mut final_size = 0xdead_beef;
        assert_eq!(
            rtl_decompress_fragment(
                format,
                &mut uncompressed,
                LZNT1_CASES[0].compressed,
                1,
                Some(&mut final_size),
                None,
            ),
            expected_status,
            "format {format:#06x} should return its matching NTSTATUS"
        );
        assert_eq!(
            final_size, 0xdead_beef,
            "format error must preserve final size"
        );
        assert!(
            uncompressed.iter().all(|&byte| byte == SENTINEL),
            "format errors must not write fragment bytes"
        );
    }
}

#[test]
fn test_rtl_decompress_fragment_workspace_statuses() {
    const COMPRESSED: &[u8] = &[0x04, 0xb0, 0x00, b'W', b'i', b'n', b'e'];

    let mut uncompressed = [SENTINEL; 8];
    let mut final_size = 0xdead_beef;
    assert_eq!(
        rtl_decompress_fragment(
            FORMAT_LZNT1,
            &mut uncompressed,
            COMPRESSED,
            1,
            Some(&mut final_size),
            None,
        ),
        STATUS_ACCESS_VIOLATION,
        "partial compressed chunks require a workspace"
    );
    assert_eq!(final_size, 0xdead_beef, "failure must preserve final size");
    assert!(
        uncompressed.iter().all(|&byte| byte == SENTINEL),
        "missing workspace must not write output"
    );

    let mut small_workspace = [0u8; 0x800];
    assert_eq!(
        rtl_decompress_fragment(
            FORMAT_LZNT1,
            &mut uncompressed,
            COMPRESSED,
            1,
            Some(&mut final_size),
            Some(&mut small_workspace),
        ),
        STATUS_INVALID_PARAMETER,
        "a workspace shorter than 4 KiB must be rejected safely"
    );
    assert_eq!(final_size, 0xdead_beef, "failure must preserve final size");

    let mut full_workspace = [0u8; LZNT1_WORKSPACE_LEN];
    assert_eq!(
        rtl_decompress_fragment(
            FORMAT_LZNT1,
            &mut uncompressed,
            COMPRESSED,
            1,
            Some(&mut final_size),
            Some(&mut full_workspace),
        ),
        STATUS_SUCCESS,
        "a 4 KiB workspace should allow partial decompression"
    );
    assert_eq!(
        final_size, 3,
        "fragment size should exclude the skipped byte"
    );
    assert_eq!(&uncompressed[..3], b"ine");
    assert_eq!(uncompressed[3], SENTINEL);
}

#[test]
fn test_rtl_decompress_fragment_offsets_and_chunk_boundaries() {
    const PLAIN: &[u8] = &[0x03, 0x30, b'W', b'i', b'n', b'e'];
    const TWO_PLAIN_CHUNKS: &[u8] = &[
        0x03, 0x30, b'W', b'i', b'n', b'e', 0x03, 0x30, b'W', b'i', b'n', b'e',
    ];
    let cases: [(u32, &[u8]); 5] = [
        (0, b"Wine"),
        (1, b"ine"),
        (4095, b""),
        (4096, b""),
        (u32::MAX, b""),
    ];
    for (offset, expected) in cases {
        let mut uncompressed = vec![SENTINEL; BUFFER_CAPACITY];
        let mut final_size = u32::MAX;
        assert_eq!(
            rtl_decompress_fragment(
                FORMAT_LZNT1,
                &mut uncompressed,
                PLAIN,
                offset,
                Some(&mut final_size),
                None,
            ),
            STATUS_SUCCESS,
            "offset {offset} should succeed for a complete plain chunk"
        );
        let expected_size = u32::try_from(expected.len()).expect("fixture output fits in ULONG");
        assert_eq!(final_size, expected_size, "offset {offset}: output size");
        assert_eq!(
            &uncompressed[..expected.len()],
            expected,
            "offset {offset}: output bytes"
        );
        assert_eq!(
            uncompressed[expected.len()],
            SENTINEL,
            "offset {offset}: output past reported size"
        );
    }

    let mut uncompressed = vec![SENTINEL; BUFFER_CAPACITY];
    let mut final_size = u32::MAX;
    assert_eq!(
        rtl_decompress_fragment(
            FORMAT_LZNT1,
            &mut uncompressed,
            TWO_PLAIN_CHUNKS,
            4096,
            Some(&mut final_size),
            None,
        ),
        STATUS_SUCCESS,
        "offset 4096 should begin at the second chunk"
    );
    assert_eq!(final_size, 4, "second chunk should report four bytes");
    assert_eq!(&uncompressed[..4], b"Wine");
    assert_eq!(uncompressed[4], SENTINEL);
}

#[test]
fn test_rtl_decompress_fragment_partial_output_is_successful() {
    const PLAIN: &[u8] = &[0x03, 0x30, b'W', b'i', b'n', b'e'];
    let mut uncompressed = [SENTINEL; 2];
    let mut final_size = u32::MAX;
    assert_eq!(
        rtl_decompress_fragment(
            FORMAT_LZNT1,
            &mut uncompressed,
            PLAIN,
            1,
            Some(&mut final_size),
            None,
        ),
        STATUS_SUCCESS,
        "partial output should not be reported as a buffer error"
    );
    assert_eq!(final_size, 2, "final size should report bytes written");
    assert_eq!(&uncompressed, b"in");
}

#[test]
fn test_rtl_decompress_fragment_accepts_missing_final_size() {
    const PLAIN: &[u8] = &[0x03, 0x30, b'W', b'i', b'n', b'e'];
    let mut uncompressed = [SENTINEL; 3];
    assert_eq!(
        rtl_decompress_fragment(FORMAT_LZNT1, &mut uncompressed, PLAIN, 1, None, None),
        STATUS_SUCCESS,
        "final-size and workspace pointers may be absent"
    );
    assert_eq!(&uncompressed, b"ine");
}

// Port-specific: the cases below exercise the fragment offset and padding paths
// of the LZNT1 decoder. They are not Wine test cases.
#[test]
fn port_fragment_offset_skips_chunks() {
    const PLAIN: &[u8] = &[0x03, 0x30, b'W', b'i', b'n', b'e'];
    const EMPTY_CHUNK: &[u8] = &[0x00, 0x00];

    assert_eq!(
        fragment_prefix(EMPTY_CHUNK, 4096, BUFFER_CAPACITY),
        Ok(vec![])
    );
    assert_eq!(fragment_prefix(EMPTY_CHUNK, 1, BUFFER_CAPACITY), Ok(vec![]));
    assert_eq!(fragment_prefix(PLAIN, 8192, BUFFER_CAPACITY), Ok(vec![]));
    assert_eq!(fragment_prefix(PLAIN, 4097, BUFFER_CAPACITY), Ok(vec![]));
    assert_eq!(fragment_prefix(PLAIN, 1, 0), Ok(vec![]));
}

// Port-specific: a short chunk is padded with zeros up to the next 4 KiB
// boundary (rtl.c, the block_size padding). This is not a Wine test case.
#[test]
fn port_lznt1_pads_short_chunks() {
    const TWO_PLAIN: &[u8] = &[
        0x03, 0x30, b'W', b'i', b'n', b'e', 0x03, 0x30, b'W', b'i', b'n', b'e',
    ];
    let mut padded = vec![0u8; 4100];
    padded[..4].copy_from_slice(b"Wine");
    padded[4096..].copy_from_slice(b"Wine");

    assert_eq!(buffer_prefix(TWO_PLAIN, BUFFER_CAPACITY), Ok(padded));
    assert_eq!(buffer_prefix(TWO_PLAIN, 0x1000), Ok(b"Wine".to_vec()));
}

#[test]
fn test_rtl_compression_error_status() {
    let cases = [
        (CompressionError::InvalidParameter, STATUS_INVALID_PARAMETER),
        (
            CompressionError::UnsupportedCompression,
            STATUS_UNSUPPORTED_COMPRESSION,
        ),
        (
            CompressionError::BadCompressionBuffer,
            STATUS_BAD_COMPRESSION_BUFFER,
        ),
        (CompressionError::BufferTooSmall, STATUS_BUFFER_TOO_SMALL),
        (CompressionError::AccessViolation, STATUS_ACCESS_VIOLATION),
    ];
    for (error, status) in cases {
        assert_eq!(error.status(), status, "{error}");
        assert!(!error.to_string().is_empty());
    }

    let family = DeviceFamilyError::BufferTooSmall {
        family_bytes: 32,
        form_bytes: 16,
    };
    assert_eq!(family.status(), STATUS_BUFFER_TOO_SMALL);
    assert!(!family.to_string().is_empty());
}

#[test]
fn test_rtl_get_device_family_info_enum() {
    assert_eq!(
        get_device_family_info_enum(),
        DeviceFamilyInfo {
            version: 0,
            family: 3,
            form: 0,
        }
    );
}

#[test]
fn test_rtl_get_device_family_info_enum_writes_export_outputs() {
    let mut version = u64::MAX;
    let mut family = u32::MAX;
    let mut form = u32::MAX;
    rtl_get_device_family_info_enum(Some(&mut version), Some(&mut family), Some(&mut form));
    assert_eq!(version, 0, "Wine should report version zero");
    assert_eq!(family, 3, "Wine should report the desktop family");
    assert_eq!(form, 0, "Wine should report unknown device form");
}

#[test]
fn test_rtl_get_device_family_info_enum_accepts_missing_outputs() {
    let mut version = u64::MAX;
    let mut family = u32::MAX;
    let mut form = u32::MAX;

    rtl_get_device_family_info_enum(None, Some(&mut family), Some(&mut form));
    assert_eq!(
        version,
        u64::MAX,
        "missing version output must be untouched"
    );
    assert_eq!(family, 3, "present family output should be written");
    assert_eq!(form, 0, "present form output should be written");

    version = u64::MAX;
    family = u32::MAX;
    form = u32::MAX;
    rtl_get_device_family_info_enum(Some(&mut version), None, Some(&mut form));
    assert_eq!(version, 0, "present version output should be written");
    assert_eq!(family, u32::MAX, "missing family output must be untouched");
    assert_eq!(form, 0, "present form output should be written");

    version = u64::MAX;
    family = u32::MAX;
    form = u32::MAX;
    rtl_get_device_family_info_enum(Some(&mut version), Some(&mut family), None);
    assert_eq!(version, 0, "present version output should be written");
    assert_eq!(family, 3, "present family output should be written");
    assert_eq!(form, u32::MAX, "missing form output must be untouched");

    rtl_get_device_family_info_enum(None, None, None);
}

#[test]
fn test_rtl_convert_device_family_info_to_string() {
    let too_small = DeviceFamilyError::BufferTooSmall {
        family_bytes: 32,
        form_bytes: 16,
    };

    let mut short_family = [0xffffu16; 15];
    let mut short_form = [0xffffu16; 7];
    assert_eq!(
        convert_device_family_info_to_string(&mut short_family, &mut short_form),
        Err(too_small)
    );
    assert!(short_family.iter().all(|&unit| unit == 0xffff));
    assert!(short_form.iter().all(|&unit| unit == 0xffff));

    let mut family_16 = [0xffffu16; 16];
    let mut form_7 = [0xffffu16; 7];
    assert_eq!(
        convert_device_family_info_to_string(&mut family_16, &mut form_7),
        Err(too_small)
    );
    assert!(family_16.iter().all(|&unit| unit == 0xffff));

    let mut family_full = [0xffffu16; 32];
    let mut form_full = [0xffffu16; 8];
    assert_eq!(
        convert_device_family_info_to_string(&mut family_full, &mut form_full),
        Ok(())
    );
    let windows: Vec<u16> = "Windows.Desktop"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    assert_eq!(&family_full[..16], windows.as_slice());
    assert!(family_full[16..].iter().all(|&unit| unit == 0xffff));
    let unknown: Vec<u16> = "Unknown".encode_utf16().chain(std::iter::once(0)).collect();
    assert_eq!(&form_full[..8], unknown.as_slice());
}

#[test]
fn test_rtl_convert_device_family_info_to_string_status_success() {
    let mut family = [0xffffu16; 18];
    let mut form = [0xffffu16; 10];
    let mut family_size = 32;
    let mut form_size = 16;
    assert_eq!(
        rtl_convert_device_family_info_to_string(
            &mut family_size,
            &mut form_size,
            Some(&mut family[..]),
            Some(&mut form[..]),
        ),
        STATUS_SUCCESS,
        "sufficient byte capacities and slices should succeed"
    );
    assert_eq!(family_size, 32, "success should preserve family capacity");
    assert_eq!(form_size, 16, "success should preserve form capacity");

    let expected_family: Vec<u16> = "Windows.Desktop"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let expected_form: Vec<u16> = "Unknown".encode_utf16().chain(std::iter::once(0)).collect();
    assert_eq!(&family[..16], expected_family.as_slice());
    assert_eq!(&form[..8], expected_form.as_slice());
    assert!(
        family[16..].iter().all(|&unit| unit == 0xffff),
        "family buffer tail should remain untouched"
    );
    assert!(
        form[8..].iter().all(|&unit| unit == 0xffff),
        "form buffer tail should remain untouched"
    );
}

#[test]
fn test_rtl_convert_device_family_info_to_string_small_byte_capacities() {
    for (family_capacity, form_capacity) in [(30, 16), (32, 14), (30, 14)] {
        let mut family = [0xffffu16; 18];
        let mut form = [0xffffu16; 10];
        let mut family_size = family_capacity;
        let mut form_size = form_capacity;
        assert_eq!(
            rtl_convert_device_family_info_to_string(
                &mut family_size,
                &mut form_size,
                Some(&mut family[..]),
                Some(&mut form[..]),
            ),
            STATUS_BUFFER_TOO_SMALL,
            "capacities {family_capacity}/{form_capacity} should be rejected in bytes"
        );
        assert_eq!(family_size, 32, "family size should report required bytes");
        assert_eq!(form_size, 16, "form size should report required bytes");
        assert!(
            family.iter().all(|&unit| unit == 0xffff),
            "short declared capacity must not write the family buffer"
        );
        assert!(
            form.iter().all(|&unit| unit == 0xffff),
            "short declared capacity must not write the form buffer"
        );
    }
}

#[test]
fn test_rtl_convert_device_family_info_to_string_short_slices() {
    for (family_units, form_units) in [(15, 8), (16, 7)] {
        let mut family = vec![0xffffu16; family_units];
        let mut form = vec![0xffffu16; form_units];
        let mut family_size = 32;
        let mut form_size = 16;
        assert_eq!(
            rtl_convert_device_family_info_to_string(
                &mut family_size,
                &mut form_size,
                Some(family.as_mut_slice()),
                Some(form.as_mut_slice()),
            ),
            STATUS_BUFFER_TOO_SMALL,
            "short safe slices must be rejected despite sufficient byte capacities"
        );
        assert_eq!(family_size, 32, "family size should report required bytes");
        assert_eq!(form_size, 16, "form size should report required bytes");
        assert!(
            family.iter().all(|&unit| unit == 0xffff),
            "short family slice must remain untouched"
        );
        assert!(
            form.iter().all(|&unit| unit == 0xffff),
            "short form slice must remain untouched"
        );
    }
}

#[test]
fn test_rtl_convert_device_family_info_to_string_null_buffers_with_short_capacities() {
    let mut family_size = 30;
    let mut form_size = 14;
    assert_eq!(
        rtl_convert_device_family_info_to_string(&mut family_size, &mut form_size, None, None),
        STATUS_BUFFER_TOO_SMALL,
        "short byte capacities should be reported before null buffers are inspected"
    );
    assert_eq!(family_size, 32, "family size should report required bytes");
    assert_eq!(form_size, 16, "form size should report required bytes");
}

#[test]
fn test_rtl_convert_device_family_info_to_string_null_buffers_with_sufficient_capacities() {
    let mut family_size = 32;
    let mut form_size = 16;
    assert_eq!(
        rtl_convert_device_family_info_to_string(&mut family_size, &mut form_size, None, None),
        STATUS_ACCESS_VIOLATION,
        "sufficient capacities with null output buffers must not dereference null"
    );
    assert_eq!(family_size, 32, "failure must preserve family size");
    assert_eq!(form_size, 16, "failure must preserve form size");
}

#[test]
fn test_pointer_encoding() {
    const COOKIES: [u32; 6] = [0, 1, 63, 64, 0xdead_beef, 0xfeed_cafe];
    const POINTERS: [u64; 3] = [0, 1, 0xdead_beef_feed_cafe];
    for &cookie in &COOKIES {
        for &ptr in &POINTERS {
            let encoded = rtl_encode_pointer(ptr, cookie);
            assert_eq!(
                encoded,
                (ptr ^ u64::from(cookie)).rotate_right(cookie % 64),
                "encode {ptr:#x} with cookie {cookie:#x}"
            );
            assert_eq!(rtl_decode_pointer(encoded, cookie), ptr);
        }
    }
    assert_eq!(rtl_query_process_placeholder_compatibility_mode(), 0);
}

/// Not from Wine.
#[test]
fn ours_rtl_get_current_transaction_matches_wine_stub() {
    assert_eq!(
        rtl_get_current_transaction(),
        None,
        "Wine's current-transaction stub should return a null handle"
    );
}

/// Not from Wine.
#[test]
fn ours_rtl_set_current_transaction_matches_wine_stub() {
    for transaction in [None, Some(0x1234_u64)] {
        assert!(
            !rtl_set_current_transaction(transaction),
            "Wine's current-transaction setter stub should reject every handle"
        );
    }
}

#[test]
fn test_rtl_initialize_generic_table() {
    let table = bytes_table();
    assert!(table.is_empty());
    assert_eq!(table.number_elements(), 0);
    assert_eq!(table.get_element(0), None);
}

#[test]
fn test_rtl_number_generic_table_elements() {
    let mut table = bytes_table();
    for (count, &value) in VALUES.iter().enumerate() {
        table.insert_element(&key(value));
        assert_eq!(table.number_elements(), count + 1);
    }
}

#[test]
fn test_rtl_is_generic_table_empty() {
    let mut table = bytes_table();
    assert!(table.is_empty());
    table.insert_element(&key(1));
    assert!(!table.is_empty());
    assert!(table.delete_element(&key(1)));
    assert!(table.is_empty());
}

#[test]
fn test_rtl_insert_element_generic_table() {
    let mut table = bytes_table();
    for (count, &value) in VALUES.iter().enumerate() {
        let (_, inserted) = table.insert_element(&key(value));
        assert!(inserted, "{value} is new");
        assert_eq!(table.number_elements(), count + 1);
    }

    let (duplicate, inserted_again) = table.insert_element(&key(5));
    assert!(!inserted_again);
    assert_eq!(duplicate, table.get_element(2).expect("5 is at index 2"));
    assert_eq!(table.number_elements(), VALUES.len());

    for (position, &value) in VALUES.iter().enumerate() {
        let id = table.get_element(position).expect("position is in range");
        assert_eq!(value_at(&table, id), value);
    }
}

#[test]
fn test_rtl_delete_element_generic_table() {
    let mut table = bytes_table();
    assert!(!table.delete_element(&key(1)));

    insert_all(&mut table, &VALUES);
    let stale = table.get_element(0).expect("first element");
    for (remaining, &value) in VALUES.iter().enumerate() {
        assert!(table.delete_element(&key(value)), "delete {value}");
        assert_eq!(table.number_elements(), VALUES.len() - remaining - 1);
    }
    assert!(table.is_empty());

    assert_eq!(table.element(stale), None);
    assert_eq!(table.enumerate_without_splaying(Some(stale)), None);
    assert!(!table.delete_element(&key(1)));

    for value in 100..200 {
        table.insert_element(&key(value));
    }
    assert_eq!(table.number_elements(), 100);
    assert_eq!(
        table.element(stale),
        None,
        "stale id stays dead after reuse"
    );
}

#[test]
fn test_rtl_lookup_element_generic_table() {
    let mut table = bytes_table();
    assert_eq!(table.lookup_element(&key(1)), None);

    insert_all(&mut table, &VALUES);
    for &value in &VALUES {
        let found = table.lookup_element(&key(value));
        assert_eq!(found.map(|id| value_at(&table, id)), Some(value));
    }
    assert_eq!(table.lookup_element(&key(10)), None);
}

#[test]
fn test_rtl_enumerate_generic_table_without_splaying() {
    let mut table = bytes_table();
    insert_all(&mut table, &VALUES);

    let sorted: Vec<u32> = (1..=9).collect();
    assert_eq!(collect_without_splaying(&table), sorted);
    assert_eq!(collect_without_splaying(&table), sorted);
}

#[test]
fn test_rtl_enumerate_generic_table() {
    let mut table = bytes_table();
    assert_eq!(table.enumerate(true), None);
    assert_eq!(table.enumerate(false), None);

    insert_all(&mut table, &VALUES);
    let first = table.enumerate(true);
    assert_eq!(first.map(|id| value_at(&table, id)), Some(1));
    for expected in 2..=9 {
        let next = table.enumerate(false);
        assert_eq!(next.map(|id| value_at(&table, id)), Some(expected));
    }
    assert_eq!(table.enumerate(false), None);
    let restarted = table.enumerate(true);
    assert_eq!(restarted.map(|id| value_at(&table, id)), Some(1));
}

#[test]
fn test_rtl_get_element_generic_table() {
    let mut table = bytes_table();
    insert_all(&mut table, &ELEMENTS);

    for (position, &value) in ELEMENTS.iter().enumerate() {
        let id = table.get_element(position).expect("position is in range");
        assert_eq!(value_at(&table, id), value);
    }
    assert_eq!(table.get_element(16), None);

    table.insert_element(&key(20));
    assert_eq!(
        table.get_element(16).map(|id| value_at(&table, id)),
        Some(20)
    );
    for (position, &value) in ELEMENTS.iter().enumerate() {
        let id = table.get_element(position).expect("position is in range");
        assert_eq!(value_at(&table, id), value);
    }

    assert!(table.delete_element(&key(20)));
    assert_eq!(table.get_element(16), None);

    for &index in &ELEMENTS {
        let position = usize::try_from(index).expect("index fits in usize");
        let id = table.get_element(position).expect("position is in range");
        assert_eq!(value_at(&table, id), ELEMENTS[position]);
    }
}

#[test]
fn test_rtl_generic_table_matches_btreeset() {
    let mut table = bytes_table();
    let mut model = BTreeSet::new();
    let mut state: u64 = 0x1234_5678;
    for _ in 0..5000 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let value = u32::try_from((state >> 33) % 64).expect("value is below 64");
        match (state >> 20) % 3 {
            0 => {
                let (_, inserted) = table.insert_element(&key(value));
                assert_eq!(inserted, model.insert(value), "insert {value}");
            }
            1 => assert_eq!(
                table.delete_element(&key(value)),
                model.remove(&value),
                "delete {value}"
            ),
            _ => assert_eq!(
                table.lookup_element(&key(value)).is_some(),
                model.contains(&value),
                "lookup {value}"
            ),
        }
        assert_eq!(table.number_elements(), model.len());
    }

    let expected: Vec<u32> = model.iter().copied().collect();
    assert_eq!(collect_without_splaying(&table), expected);
}

#[test]
fn ours_generic_table_exercises_small_splay_and_delete_shapes() {
    for first_value in 1_u32..=4 {
        for second_value in 1_u32..=4 {
            if first_value == second_value {
                continue;
            }
            for third_value in 1_u32..=4 {
                if third_value == first_value || third_value == second_value {
                    continue;
                }
                let fourth_value = 10 - first_value - second_value - third_value;
                let insertion_order = [first_value, second_value, third_value, fourth_value];
                let mut table = bytes_table();
                for &inserted_value in &insertion_order {
                    let (_, was_inserted) = table.insert_element(&key(inserted_value));
                    assert!(
                        was_inserted,
                        "{inserted_value} is new in this insertion order"
                    );
                }
                assert_eq!(
                    collect_without_splaying(&table),
                    [1, 2, 3, 4],
                    "every insertion order must preserve sorted enumeration"
                );

                for &lookup_value in insertion_order.iter().rev() {
                    let found = table.lookup_element(&key(lookup_value));
                    assert_eq!(
                        found.map(|id| value_at(&table, id)),
                        Some(lookup_value),
                        "splaying {lookup_value} must leave the value findable"
                    );
                }
                for &delete_value in &insertion_order {
                    assert!(
                        table.delete_element(&key(delete_value)),
                        "{delete_value} must be deleted"
                    );
                }
                assert!(
                    table.is_empty(),
                    "deleting every inserted value empties the table"
                );
            }
        }
    }
}

#[test]
fn ours_generic_table_enumerates_through_a_right_subtree() {
    let mut table = bytes_table();
    let (one_id, one_inserted) = table.insert_element(&key(1));
    let (three_id, three_inserted) = table.insert_element(&key(3));
    let (two_id, two_inserted) = table.insert_element(&key(2));

    assert!(
        one_inserted && two_inserted && three_inserted,
        "all keys are new"
    );
    assert_eq!(
        table.enumerate_without_splaying(None),
        Some(one_id),
        "enumeration without a previous id starts at the smallest key"
    );
    assert_eq!(
        table.enumerate_without_splaying(Some(one_id)),
        Some(two_id),
        "the successor of the smallest key is its in-order parent"
    );
    assert_eq!(
        table.enumerate_without_splaying(Some(two_id)),
        Some(three_id),
        "the successor follows the leftmost node in the key's right subtree"
    );
    assert_eq!(
        table.enumerate_without_splaying(Some(three_id)),
        None,
        "enumeration ends after the largest key"
    );
}

#[test]
fn ours_generic_table_reinitializes_reused_slots() {
    let mut table = bytes_table();
    let (stale_id, was_inserted) = table.insert_element(&key(8));
    assert!(was_inserted, "the first key is inserted into a new slot");
    assert!(
        table.delete_element(&key(8)),
        "the inserted key can be deleted"
    );
    assert_eq!(table.element(stale_id), None, "deletion invalidates its id");

    let (reused_id, was_reinserted) = table.insert_element(&key(13));
    assert!(was_reinserted, "a new key can reuse the released slot");
    assert_ne!(
        stale_id, reused_id,
        "reusing a slot advances its generation so old ids stay stale"
    );
    assert_eq!(value_at(&table, reused_id), 13);
    assert_eq!(table.element(stale_id), None, "the old id remains invalid");
}
