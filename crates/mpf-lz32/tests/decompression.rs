use mpf_lz32::{expanded_name, LzError, LzReader};
use std::io::{Cursor, Read, Seek, SeekFrom};

mod common;
use common::COMPRESSED;

const DECLARED_LENGTH: u64 = 5237;
const EXPANDED: &[u8] = b"This is a test file.";

#[test]
fn decompresses_wine_fixture_and_rewinds() {
    let mut reader = LzReader::new(Cursor::new(COMPRESSED)).expect("compressed input should open");
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .expect("compressed input should read");
    assert_eq!(bytes, EXPANDED, "fixture should expand");
    reader
        .seek(SeekFrom::Start(5))
        .expect("backward seek should succeed");
    let mut part = [0; 7];
    reader
        .read_exact(&mut part)
        .expect("seeked bytes should read");
    assert_eq!(&part, b"is a te", "seek should restart decompression");
}

#[test]
fn plain_input_is_passed_through() {
    let mut reader =
        LzReader::new(Cursor::new(b"plain".as_slice())).expect("plain input should open");
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .expect("plain input should read");
    assert_eq!(bytes, b"plain", "plain data should be unchanged");
}

#[test]
fn rejects_unknown_algorithm() {
    let mut input = COMPRESSED.to_vec();
    input[8] = b'B';
    assert!(
        matches!(
            LzReader::new(Cursor::new(input)),
            Err(LzError::UnknownAlgorithm(b'B'))
        ),
        "unknown algorithm should be reported"
    );
}

#[test]
fn compressed_seek_validates_bounds() {
    let mut reader = LzReader::new(Cursor::new(COMPRESSED)).expect("fixture should open");
    reader
        .seek(SeekFrom::Start(DECLARED_LENGTH))
        .expect("seek to the declared length should succeed");
    assert!(
        reader.seek(SeekFrom::Start(DECLARED_LENGTH + 1)).is_err(),
        "seek beyond declared size should fail"
    );
    reader
        .seek(SeekFrom::Start(0))
        .expect("seek to zero should succeed");
    assert!(
        reader.seek(SeekFrom::Current(-1)).is_err(),
        "negative seek should fail"
    );
}

#[test]
fn compressed_name_uses_header_and_case() {
    assert_eq!(
        expanded_name("DIR/FILE.TX_", Cursor::new(COMPRESSED)).expect("header should read"),
        "DIR/FILE.TXT",
        "uppercase filename should use uppercase suffix"
    );
    assert_eq!(
        expanded_name("file.", Cursor::new(COMPRESSED)).expect("header should read"),
        "file",
        "trailing dot should be removed"
    );
    assert_eq!(
        expanded_name("file.tx_", Cursor::new(b"plain".as_slice()))
            .expect("plain input should read"),
        "file.tx_",
        "plain names should not change"
    );
}

#[test]
fn unknown_algorithm_leaves_expanded_name_unchanged() {
    let mut input = COMPRESSED.to_vec();
    input[8] = b'B';
    assert_eq!(
        expanded_name("file.tx_", Cursor::new(input))
            .expect("unknown algorithm should not prevent name lookup"),
        "file.tx_"
    );
}

#[test]
fn copy_expands_wine_fixture() {
    let mut source = LzReader::new(Cursor::new(COMPRESSED)).expect("source should initialize");
    let mut dest = Vec::new();
    assert_eq!(
        std::io::copy(&mut source, &mut dest).expect("copy should succeed"),
        EXPANDED.len() as u64
    );
    assert_eq!(dest, EXPANDED);
}

#[test]
fn read_open_falls_back_to_compressed_name() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let dir = root.join(format!("lz32-open-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("fixture directory should exist");
    std::fs::write(dir.join("file.tx_"), COMPRESSED).expect("fixture should be written");
    let mut reader =
        LzReader::open(dir.join("file.txt")).expect("fallback should open compressed sibling");
    let mut data = Vec::new();
    reader
        .read_to_end(&mut data)
        .expect("fallback should decode");
    assert_eq!(data, EXPANDED);
}

#[test]
fn read_open_preserves_unsupported_input() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("lz32-unsupported-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("fixture directory should exist");
    let path = dir.join("unknown.tx_");
    let mut input = COMPRESSED.to_vec();
    input[8] = b'B';
    std::fs::write(&path, &input).expect("fixture should be written");
    let mut reader = LzReader::open(path).expect("read-open should keep the raw stream");
    let mut actual = Vec::new();
    reader
        .read_to_end(&mut actual)
        .expect("raw stream should read");
    assert_eq!(actual, input, "read-open should rewind unsupported input");
}

#[test]
fn read_open_twin_with_unknown_algorithm_stays_raw() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("lz32-twin-unknown-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("fixture directory should exist");
    let mut input = COMPRESSED.to_vec();
    input[8] = b'B';
    std::fs::write(dir.join("a.tx_"), &input).expect("fixture should be written");
    let mut reader = LzReader::open(dir.join("a.txt")).expect("twin should open raw");
    let mut actual = Vec::new();
    reader
        .read_to_end(&mut actual)
        .expect("raw stream should read");
    assert_eq!(actual, input, "twin should be read unexpanded");
}

#[test]
fn read_open_reports_both_failures() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("lz32-missing-{}", std::process::id()))
        .join("none.txt");
    match LzReader::open(&path) {
        Err(LzError::OpenFallback { original, fallback }) => {
            assert_eq!(
                original.kind(),
                std::io::ErrorKind::NotFound,
                "original error kept"
            );
            assert_eq!(
                fallback.kind(),
                std::io::ErrorKind::NotFound,
                "twin error kept"
            );
        }
        other => panic!("expected OpenFallback, got {other:?}"),
    }
}

#[test]
fn expanded_name_rejects_non_ascii_header_byte() {
    let mut input = COMPRESSED.to_vec();
    input[9] = 0xe9;
    assert!(
        matches!(
            expanded_name("file.tx_", Cursor::new(input)),
            Err(LzError::NonAsciiLastChar(0xe9))
        ),
        "an ANSI byte cannot be interpreted as Unicode without a code page"
    );
}

#[test]
fn expanded_name_ignores_unused_non_ascii_header_byte() {
    let mut input = COMPRESSED.to_vec();
    input[9] = 0xe9;
    assert_eq!(
        expanded_name("file.", Cursor::new(input))
            .expect("unused header byte should not prevent dot removal"),
        "file",
        "a trailing dot should be removed even if the header byte is non-ASCII"
    );
}

#[test]
fn expanded_name_preserves_non_ascii_stem() {
    assert_eq!(
        expanded_name("CAFé.TX_", Cursor::new(COMPRESSED)).expect("header should read"),
        "CAFé.TXT",
        "non-ASCII stem should remain intact"
    );
}

#[cfg(unix)]
fn open_twin_of(original: &[u8], twin: &[u8], tag: &str) {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("lz32-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("fixture directory should exist");
    std::fs::write(dir.join(OsStr::from_bytes(twin)), COMPRESSED).expect("twin should be written");
    let mut reader = LzReader::open(dir.join(OsStr::from_bytes(original)))
        .expect("Wine byte-wise twin name should be opened");
    let mut data = Vec::new();
    reader.read_to_end(&mut data).expect("twin should decode");
    assert_eq!(data, EXPANDED, "twin should be expanded");
}

#[cfg(unix)]
#[test]
fn read_open_mangles_last_byte_of_multibyte_extension() {
    // Wine replaces the last byte, not the last character: "a.a\u{e9}" -> "a.a\xC3_".
    open_twin_of(b"a.a\xC3\xA9", b"a.a\xC3_", "mb-ext");
}

#[cfg(unix)]
#[test]
fn read_open_mangles_non_utf8_name() {
    open_twin_of(b"a.t\xFFx", b"a.t\xFF_", "raw-ext");
}
