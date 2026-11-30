//! Checks `stream_time_from_position` against rows recorded from the verbatim Wine expression in
//! `audiostream.c`, compiled with ASan and UBSan with no reports. `DWORD` is `unsigned int` in
//! Wine's LP64 build, so `position * 10000000` and the rounding sum wrap at 32 bits; the rows
//! include the wrapped results. Each row is `(start_time, position, avg_bytes_per_sec, expected)`.

use std::num::NonZeroU32;

use crate::audio_stream::stream_time_from_position;

#[rustfmt::skip]
const ROWS: &[(i64, u32, u32, i64)] = &[
    (0, 0, 176_400, 0),
    (0, 1, 176_400, 57),
    (0, 100, 176_400, 5_669),
    (0, 176_400, 176_400, 17_366),
    (5_000_000, 3, 2, 20_000_000),
    (0, 1, 3, 3_333_333),
    (-7, 10, 4, 24_999_993),
    (0, 429, 4_294_967_295, 0),
    (0, 429, 176_400, 24_320),
    (123, 4_000_000_000, 1000, 3_204_833),
    (0, 430, 176_400, 29),
    (0, 1000, 176_400, 7994),
    (7, 4_294_967_295, 4_294_967_295, 7),
    (-1, 2_147_483_648, 1, -1),
];

#[test]
fn stream_time_matches_wine_oracle() {
    for &(start_time, position, avg_bytes_per_sec, expected) in ROWS {
        let avg = NonZeroU32::new(avg_bytes_per_sec).unwrap();
        assert_eq!(
            stream_time_from_position(start_time, position, avg),
            expected,
            "start {start_time} position {position} avg {avg_bytes_per_sec}"
        );
    }
}

#[test]
fn position_below_the_wrap_point_rounds_to_the_nearest_hundred_nanoseconds() {
    let avg = NonZeroU32::new(176_400).unwrap();
    assert_eq!(
        stream_time_from_position(0, 100, avg),
        // 100 bytes at 176400 bytes/s is 5668.9 units of 100 ns, rounded to 5669.
        5_669,
        "a position below the wrap point should convert to the rounded 100 ns count"
    );
}

#[test]
fn position_product_wraps_at_32_bits_as_in_wine() {
    let avg = NonZeroU32::new(176_400).unwrap();
    assert_eq!(
        stream_time_from_position(0, 176_400, avg),
        17_366,
        "Wine computes position * 10000000 in unsigned int, so one second of bytes does not give 10000000"
    );
}
