//! Seek and read vectors captured from Wine 11.22 (`wine seq.exe`, built with `winegcc` under
//! `target/oracle/`). The program opened the Wine test sample with `LZOpenFileA(OF_READ)` and
//! ran the calls below one at a time. Wine reports `LZSeek` errors as `LZERROR_BADVALUE` (-7);
//! this crate reports them as `io::Error`.

use mpf_lz32::LzReader;
use std::io::{Cursor, Read, Seek, SeekFrom};

mod common;
use common::COMPRESSED as SAMPLE;

// Wine's `LZSeek(fd, 3, SEEK_END)` returned 5234 (it subtracts the offset); the Rust equivalent
// is `SeekFrom::End(-3)`.
fn open() -> LzReader<Cursor<&'static [u8]>> {
    LzReader::new(Cursor::new(SAMPLE)).expect("sample should open")
}

#[test]
fn seek_positions_match_wine() {
    let mut reader = open();
    assert_eq!(
        reader.seek(SeekFrom::End(0)).expect("end 0"),
        5237,
        "SEEK_END 0 is the declared length"
    );
    assert_eq!(
        reader.seek(SeekFrom::End(-3)).expect("end -3"),
        5234,
        "SEEK_END -3"
    );
    assert_eq!(
        reader.seek(SeekFrom::Start(21)).expect("set 21"),
        21,
        "SEEK_SET 21 is below the length"
    );
    assert_eq!(
        reader.seek(SeekFrom::Start(0)).expect("set 0"),
        0,
        "SEEK_SET 0"
    );
    assert!(
        reader.seek(SeekFrom::Current(-1)).is_err(),
        "SEEK_CUR -1 from 0 must fail like Wine's LZERROR_BADVALUE"
    );
    assert_eq!(
        reader.seek(SeekFrom::Start(5)).expect("set 5"),
        5,
        "SEEK_SET 5"
    );
    assert_eq!(
        reader.seek(SeekFrom::Current(2)).expect("cur +2"),
        7,
        "SEEK_CUR +2"
    );
    assert_eq!(
        reader.seek(SeekFrom::Start(20)).expect("set 20"),
        20,
        "SEEK_SET 20"
    );
    assert_eq!(
        reader.seek(SeekFrom::Current(1)).expect("cur +1"),
        21,
        "SEEK_CUR +1"
    );
    assert_eq!(
        reader.seek(SeekFrom::Current(-20)).expect("cur -20"),
        1,
        "SEEK_CUR -20"
    );
}

#[test]
fn reads_after_seeks_match_wine() {
    let mut reader = open();
    reader.seek(SeekFrom::Start(0)).expect("set 0");
    let mut first = [0u8; 30];
    let count = reader.read(&mut first).expect("read 30");
    assert_eq!(
        &first[..count],
        b"This is a test file.",
        "read 30 returns the 20 expanded bytes"
    );

    let mut past_data = [0u8; 5];
    assert_eq!(
        reader.read(&mut past_data).expect("read at end"),
        0,
        "read at the end returns 0"
    );

    reader.seek(SeekFrom::Start(4)).expect("set 4");
    let mut part = [0u8; 3];
    let count = reader.read(&mut part).expect("read 3");
    assert_eq!(&part[..count], b" is", "read 3 after SEEK_SET 4");
}
