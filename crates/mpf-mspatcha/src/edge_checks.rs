//! Boundary and cursor-consumption checks for the PA19 VLI readers.

use crate::{posix_time_to_file_time, read_svli, read_uvli, VliError};

#[test]
fn the_first_terminator_controls_consumption() {
    assert_eq!(read_uvli(&[0x82, 0x01, 0x80]), Ok((2, 1)));
    assert_eq!(read_svli(&[0xc2, 0x01, 0x80]), Ok((-2, 1)));
}

#[test]
fn unix_epoch_maps_to_the_filetime_of_1970() {
    // Not oracle-derived: 11644473600 seconds from 1601-01-01 to 1970-01-01, at 10^7 ticks each.
    assert_eq!(posix_time_to_file_time(0), 116_444_736_000_000_000);
}

#[test]
fn one_second_is_ten_million_ticks() {
    // Not oracle-derived: FILETIME counts 100 ns ticks.
    assert_eq!(
        posix_time_to_file_time(1) - posix_time_to_file_time(0),
        10_000_000
    );
}

#[test]
fn largest_timestamp_does_not_overflow() {
    // Not oracle-derived: (2^32 - 1 + 11644473600) * 10^7.
    assert_eq!(posix_time_to_file_time(u32::MAX), 159_394_408_950_000_000);
}

#[test]
fn a_terminator_after_the_nine_byte_limit_is_not_read() {
    assert_eq!(
        read_uvli(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0x80]),
        Err(VliError::Unterminated)
    );
    assert_eq!(
        read_svli(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0x80]),
        Err(VliError::Unterminated)
    );
}
