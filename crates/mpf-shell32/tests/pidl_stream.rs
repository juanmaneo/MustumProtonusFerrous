use std::error::Error;
use std::io::{self, Cursor, Read, Write};

use mpf_shell32::{il_load_from_stream, il_save_to_stream, PidlStreamError};

const PIDL: &[u8] = &[3, 0, 0xaa, 4, 0, 0xbb, 0xcc, 0, 0];

#[test]
fn save_distinguishes_null_desktop_and_nonempty_records() {
    // Wine 11.22 dlls/shell32/pidl.c: ILSaveToStream writes ILGetSize as a WORD.
    let cases: &[(Option<&[u8]>, &[u8])] = &[
        (None, &[0, 0]),
        (Some(&[0, 0]), &[2, 0, 0, 0]),
        (Some(&[2, 0, 0, 0]), &[4, 0, 2, 0, 0, 0]),
        (Some(PIDL), &[9, 0, 3, 0, 0xaa, 4, 0, 0xbb, 0xcc, 0, 0]),
    ];

    for &(input, expected) in cases {
        let mut output = Vec::new();
        il_save_to_stream(&mut output, input).expect("a valid PIDL should serialize");
        assert_eq!(output, expected, "the record must match Wine's byte layout");
    }
}

#[test]
fn load_consumes_exactly_one_record_and_distinguishes_null_from_desktop() {
    // Wine's zero length denotes a null pointer, not a two-byte desktop PIDL.
    let mut input = Cursor::new([0, 0, 2, 0, 0, 0, 4, 0, 2, 0, 0, 0, 0xff]);
    assert_eq!(
        il_load_from_stream(&mut input).expect("the null record should load"),
        None,
        "a zero length must represent a null PIDL"
    );
    assert_eq!(
        il_load_from_stream(&mut input).expect("the desktop record should load"),
        Some(vec![0, 0]),
        "a desktop PIDL must remain distinct from null"
    );
    assert_eq!(
        il_load_from_stream(&mut input).expect("the minimal item record should load"),
        Some(vec![2, 0, 0, 0]),
        "opaque items with just a cb field must be structurally valid"
    );
    assert_eq!(input.position(), 12, "the next record must remain unread");
}

#[test]
fn save_ignores_bytes_after_the_first_terminator() {
    let mut output = Vec::new();
    il_save_to_stream(&mut output, Some(&[0, 0, 1, 0, 0xff]))
        .expect("trailing bytes are not part of the PIDL");
    assert_eq!(
        output,
        [2, 0, 0, 0],
        "ILGetSize bounds the serialized payload at the first terminator"
    );
}

#[test]
fn load_preserves_trailing_bytes_within_the_declared_payload() {
    let mut input = Cursor::new([4, 0, 0, 0, 0xaa, 0xbb, 0, 0]);
    assert_eq!(
        il_load_from_stream(&mut input).expect("the payload contains a valid terminated PIDL"),
        Some(vec![0, 0, 0xaa, 0xbb]),
        "the declared payload should be retained even after its terminator"
    );
    assert_eq!(
        il_load_from_stream(&mut input).expect("the following null record should load"),
        None,
        "bytes after the declared payload belong to the next record"
    );
}

#[test]
fn maximum_word_sized_payload_round_trips_without_narrowing() {
    let maximum_size = usize::from(u16::MAX);
    let mut maximum_pidl = vec![0xaa; maximum_size];
    maximum_pidl[..2].copy_from_slice(&(u16::MAX - 2).to_le_bytes());
    maximum_pidl[maximum_size - 2..].fill(0);

    let mut record = Vec::new();
    il_save_to_stream(&mut record, Some(&maximum_pidl))
        .expect("a 65,535-byte PIDL fits in the record length");
    assert_eq!(
        &record[..2],
        &[0xff, 0xff],
        "the full unsigned WORD range must be supported"
    );
    assert_eq!(
        record.len(),
        maximum_size + 2,
        "the length includes the terminator but excludes the header"
    );
    assert_eq!(
        il_load_from_stream(&mut record.as_slice()).expect("the maximum-sized record should load"),
        Some(maximum_pidl),
        "item sizes and payload lengths must remain lossless"
    );
}

#[test]
fn save_rejects_an_oversized_pidl_before_writing_any_bytes() {
    let oversized_size = usize::from(u16::MAX) + 1;
    let mut oversized_pidl = vec![0xaa; oversized_size];
    oversized_pidl[..2].copy_from_slice(&(u16::MAX - 1).to_le_bytes());
    oversized_pidl[oversized_size - 2..].fill(0);
    let mut output = vec![0xab];

    let failure = il_save_to_stream(&mut output, Some(&oversized_pidl))
        .expect_err("a 65,536-byte PIDL must not wrap to a null record");
    assert!(
        matches!(&failure, PidlStreamError::TooLarge { size, .. } if *size == oversized_size),
        "the error must retain the actual terminated PIDL size"
    );
    assert_eq!(
        failure.kind(),
        io::ErrorKind::InvalidInput,
        "the input exceeds the format limit"
    );
    assert_eq!(failure.raw_os_error(), None, "a size error has no OS code");
    let conversion_cause = failure
        .source()
        .expect("a size error must retain the failed integer conversion");
    assert!(
        conversion_cause.is::<std::num::TryFromIntError>(),
        "a size error must retain its typed conversion cause"
    );
    assert_eq!(
        failure.to_string(),
        "PIDL size 65536 exceeds the 16-bit stream length",
        "the diagnostic must explain the representability limit"
    );
    assert_eq!(output, [0xab], "validation must precede all stream writes");
}

#[test]
fn save_rejects_malformed_pidls_without_writing_a_header() {
    let malformed_inputs: &[&[u8]] = &[
        &[],
        &[0],
        &[1, 0, 0, 0],
        &[4, 0, 0xaa],
        &[3, 0, 0xaa],
        &[3, 0, 0xaa, 0],
    ];
    for input in malformed_inputs {
        let mut output = vec![0xab];
        let failure = il_save_to_stream(&mut output, Some(input))
            .expect_err("an invalid PIDL must not serialize");
        assert_invalid_pidl(&failure);
        assert_eq!(
            output,
            [0xab],
            "invalid inputs must leave the stream untouched"
        );
    }
}

#[test]
fn load_rejects_fully_read_but_malformed_payloads() {
    let malformed_payloads: &[&[u8]] = &[
        &[0],
        &[1, 0, 0, 0],
        &[4, 0, 0xaa],
        &[3, 0, 0xaa],
        &[3, 0, 0xaa, 0],
    ];
    for payload in malformed_payloads {
        let length = u16::try_from(payload.len()).expect("the fixture length fits in a WORD");
        let mut record = length.to_le_bytes().to_vec();
        record.extend_from_slice(payload);
        record.extend_from_slice(&[0xff, 0xff]);
        let mut input = Cursor::new(record);

        let failure = il_load_from_stream(&mut input)
            .expect_err("a fully read payload still needs structural validation");
        assert_invalid_pidl(&failure);
        assert_eq!(
            input.position(),
            u64::from(length) + 2,
            "a malformed payload must not consume the following record"
        );
    }
}

#[test]
fn load_reports_truncated_headers_as_io_errors() {
    let incomplete_headers: &[&[u8]] = &[&[], &[0], &[9]];
    for mut input in incomplete_headers.iter().copied() {
        let failure = il_load_from_stream(&mut input)
            .expect_err("EOF before a complete WORD is not a null record");
        assert_io_kind(&failure, io::ErrorKind::UnexpectedEof);
    }
}

#[test]
fn load_reports_truncated_payloads_as_io_errors() {
    let incomplete_records: &[&[u8]] = &[&[2, 0], &[2, 0, 0], &[5, 0, 3, 0, 0xaa, 0]];
    for mut input in incomplete_records.iter().copied() {
        let failure = il_load_from_stream(&mut input)
            .expect_err("all declared payload bytes are required, even after a zero byte");
        assert_io_kind(&failure, io::ErrorKind::UnexpectedEof);
    }
}

#[test]
fn save_propagates_a_header_write_failure() {
    let mut storage = [0; 1];
    let failure = il_save_to_stream(&mut storage.as_mut_slice(), Some(PIDL))
        .expect_err("a one-byte output cannot hold the record header");
    assert_io_kind(&failure, io::ErrorKind::WriteZero);
    assert_eq!(storage, [9], "a failed write is not rolled back");
}

#[test]
fn save_propagates_a_payload_write_failure() {
    let mut storage = [0; 3];
    let failure = il_save_to_stream(&mut storage.as_mut_slice(), Some(PIDL))
        .expect_err("space for a header does not guarantee space for the payload");
    assert_io_kind(&failure, io::ErrorKind::WriteZero);
    assert_eq!(
        storage,
        [9, 0, 3],
        "the written header and partial payload remain visible"
    );
}

#[test]
fn load_preserves_the_original_os_error_and_source() {
    let original_kind = io::Error::from_raw_os_error(13).kind();
    let failure = il_load_from_stream(&mut OsFailure)
        .expect_err("a non-EOF stream error must propagate through the public API");
    assert_eq!(
        failure.kind(),
        original_kind,
        "the I/O kind must be preserved"
    );
    assert_eq!(
        failure.raw_os_error(),
        Some(13),
        "the OS code must be preserved"
    );
    let cause = failure
        .source()
        .expect("I/O failures must expose their cause")
        .downcast_ref::<io::Error>()
        .expect("the original cause must remain a typed I/O error");
    assert_eq!(
        cause.raw_os_error(),
        Some(13),
        "the cause chain must retain the OS error"
    );
    assert_eq!(
        failure.to_string(),
        format!("PIDL stream I/O failed: {cause}"),
        "the diagnostic must retain the underlying I/O message"
    );
}

#[test]
fn stream_apis_accept_trait_objects_and_retry_partial_io() {
    let mut output = ByteAtATime(Cursor::new(Vec::new()));
    let writer: &mut dyn Write = &mut output;
    il_save_to_stream(writer, Some(PIDL)).expect("partial writes should finish the record");
    output.0.set_position(0);
    let reader: &mut dyn Read = &mut output;
    assert_eq!(
        il_load_from_stream(reader).expect("partial reads should finish the record"),
        Some(PIDL.to_vec()),
        "short successful I/O must not truncate the PIDL"
    );
}

fn assert_invalid_pidl(failure: &PidlStreamError) {
    assert!(
        matches!(failure, PidlStreamError::InvalidPidl),
        "malformed bytes must have a typed layout error"
    );
    assert_eq!(
        failure.kind(),
        io::ErrorKind::InvalidData,
        "malformed bytes are invalid data"
    );
    assert_eq!(
        failure.raw_os_error(),
        None,
        "a layout error has no OS code"
    );
    assert!(
        failure.source().is_none(),
        "a layout error has no I/O cause"
    );
    assert_eq!(
        failure.to_string(),
        "invalid or unterminated PIDL payload",
        "the diagnostic must identify the invalid layout"
    );
}

fn assert_io_kind(failure: &PidlStreamError, expected: io::ErrorKind) {
    assert!(
        matches!(failure, PidlStreamError::Io(_)),
        "stream failures must remain typed I/O errors"
    );
    assert_eq!(
        failure.kind(),
        expected,
        "the original I/O kind must be retained"
    );
    assert_eq!(
        failure.raw_os_error(),
        None,
        "synthetic stream errors have no OS code"
    );
    let cause = failure
        .source()
        .expect("I/O failures must expose their cause")
        .downcast_ref::<io::Error>()
        .expect("the source must remain an I/O error");
    assert_eq!(
        cause.kind(),
        expected,
        "the original cause must be preserved"
    );
}

struct OsFailure;

impl Read for OsFailure {
    fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::from_raw_os_error(13))
    }
}

struct ByteAtATime<T>(T);

impl<T: Read> Read for ByteAtATime<T> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let amount = buffer.len().min(1);
        self.0.read(&mut buffer[..amount])
    }
}

impl<T: Write> Write for ByteAtATime<T> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let amount = buffer.len().min(1);
        self.0.write(&buffer[..amount])
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
