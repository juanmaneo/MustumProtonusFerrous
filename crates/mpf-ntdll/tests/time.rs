//! Integration tests for `mpf_ntdll::time`.
//!
//! The month sweep ports `test_pRtlTimeToTimeFields` from Wine's
//! `dlls/ntdll/tests/time.c`. The other tests cover the boundaries of the
//! remaining modelled functions.

use mpf_ntdll::ntstatus::{STATUS_INTEGER_OVERFLOW, STATUS_PRIVILEGE_NOT_HELD};
use mpf_ntdll::time::{
    interrupt_time_from_halves, local_time_to_system_time, performance_frequency,
    seconds_since_1970_to_time, seconds_since_1980_to_time, set_time_zone_information,
    system_time_to_local_time, time_fields_to_time, time_to_elapsed_time_fields,
    time_to_elapsed_time_fields_into, time_to_seconds_since_1970, time_to_seconds_since_1980,
    time_to_time_fields, TimeFields, TICKS_PER_SECOND,
};

const TICKS_PER_DAY: i64 = 864_000_000_000;
const TICKS_PER_MILLISECOND: i64 = 10_000;
const TICKS_1601_TO_1970: i64 = 116_444_736_000_000_000;
const TICKS_1601_TO_1980: i64 = 119_600_064_000_000_000;
/// 1889-12-31 23:59:59, the start value of Wine's test.
const WINE_START: i64 = 0x0144_017a_f0b0_a980;

fn calendar(
    year: i16,
    month: i16,
    day: i16,
    hour: i16,
    minute: i16,
    second: i16,
    milliseconds: i16,
) -> TimeFields {
    TimeFields {
        year,
        month,
        day,
        hour,
        minute,
        second,
        milliseconds,
        weekday: 0,
    }
}

fn without_weekday(fields: TimeFields) -> TimeFields {
    TimeFields {
        weekday: 0,
        ..fields
    }
}

fn is_leap(year: i16) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn gregorian_month_length(year: i16, month: i16) -> i16 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn following_month(year: i16, month: i16) -> (i16, i16) {
    if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}

struct MonthEnd {
    year: i16,
    month: i16,
    days: i16,
    last_second: i64,
}

/// Every month from 1889-12 through 2109-12, as Wine's test walks them.
fn month_ends() -> Vec<MonthEnd> {
    let mut ends = Vec::new();
    let mut year: i16 = 1889;
    let mut month: i16 = 12;
    let mut last_second = WINE_START;
    while year < 2110 {
        let days = gregorian_month_length(year, month);
        ends.push(MonthEnd {
            year,
            month,
            days,
            last_second,
        });
        (year, month) = following_month(year, month);
        last_second += i64::from(gregorian_month_length(year, month)) * TICKS_PER_DAY;
    }
    ends
}

#[test]
fn wine_sweep_covers_1889_12_through_2109_12() {
    let ends = month_ends();
    assert_eq!(ends.len(), 2641, "the sweep should cover 2641 months");
    assert_eq!(
        (ends[0].year, ends[0].month),
        (1889, 12),
        "the sweep should start at 1889-12"
    );
    let last = &ends[ends.len() - 1];
    assert_eq!(
        (last.year, last.month),
        (2109, 12),
        "the sweep should end at 2109-12"
    );
}

#[test]
fn wine_sweep_last_second_decodes_to_month_end() {
    for end in month_ends() {
        let fields = time_to_time_fields(end.last_second);
        assert_eq!(
            without_weekday(fields),
            calendar(end.year, end.month, end.days, 23, 59, 59, 0),
            "last second of {}-{:02} should decode to day {} at 23:59:59",
            end.year,
            end.month,
            end.days
        );
    }
}

#[test]
fn wine_sweep_last_second_round_trips() {
    for end in month_ends() {
        let fields = time_to_time_fields(end.last_second);
        assert_eq!(
            time_fields_to_time(&fields),
            Some(end.last_second),
            "last second of {}-{:02} should convert back to the same ticks",
            end.year,
            end.month
        );
    }
}

#[test]
fn wine_sweep_one_second_later_is_first_of_next_month() {
    for end in month_ends() {
        let (next_year, next_month) = following_month(end.year, end.month);
        let fields = time_to_time_fields(end.last_second + TICKS_PER_SECOND);
        assert_eq!(
            without_weekday(fields),
            calendar(next_year, next_month, 1, 0, 0, 0, 0),
            "one second after {}-{:02} 23:59:59 should be {}-{:02}-01 00:00:00",
            end.year,
            end.month,
            next_year,
            next_month
        );
    }
}

#[test]
fn wine_sweep_first_of_next_month_round_trips() {
    for end in month_ends() {
        let (next_year, next_month) = following_month(end.year, end.month);
        let first = end.last_second + TICKS_PER_SECOND;
        assert_eq!(
            time_fields_to_time(&calendar(next_year, next_month, 1, 0, 0, 0, 0)),
            Some(first),
            "{}-{:02}-01 00:00:00 should convert back to the first second of that month",
            next_year,
            next_month
        );
    }
}

#[test]
fn zero_time_is_1601_01_01_monday() {
    assert_eq!(
        time_to_time_fields(0),
        TimeFields {
            weekday: 1,
            ..calendar(1601, 1, 1, 0, 0, 0, 0)
        },
        "time 0 should be 1601-01-01 00:00:00 on a Monday"
    );
}

#[test]
fn unix_epoch_is_1970_01_01_thursday() {
    assert_eq!(
        time_to_time_fields(TICKS_1601_TO_1970),
        TimeFields {
            weekday: 4,
            ..calendar(1970, 1, 1, 0, 0, 0, 0)
        },
        "the Unix epoch should be 1970-01-01 on a Thursday"
    );
}

#[test]
fn year_1980_starts_on_tuesday() {
    assert_eq!(
        time_to_time_fields(TICKS_1601_TO_1980),
        TimeFields {
            weekday: 2,
            ..calendar(1980, 1, 1, 0, 0, 0, 0)
        },
        "1980-01-01 should be on a Tuesday"
    );
}

#[test]
fn year_2000_starts_on_saturday() {
    assert_eq!(
        time_to_time_fields(125_911_584_000_000_000),
        TimeFields {
            weekday: 6,
            ..calendar(2000, 1, 1, 0, 0, 0, 0)
        },
        "2000-01-01 should be on a Saturday"
    );
}

#[test]
fn sunday_has_weekday_zero() {
    assert_eq!(
        time_to_time_fields(6 * TICKS_PER_DAY),
        TimeFields {
            weekday: 0,
            ..calendar(1601, 1, 7, 0, 0, 0, 0)
        },
        "1601-01-07 should be a Sunday with weekday 0"
    );
}

#[test]
fn leap_day_2024_is_thursday() {
    assert_eq!(
        time_to_time_fields(133_536_384_000_000_000),
        TimeFields {
            weekday: 4,
            ..calendar(2024, 2, 29, 0, 0, 0, 0)
        },
        "2024-02-29 should be on a Thursday"
    );
}

#[test]
fn milliseconds_are_the_fraction_of_the_second() {
    assert_eq!(
        without_weekday(time_to_time_fields(12_340_000)),
        calendar(1601, 1, 1, 0, 0, 1, 234),
        "1.234 seconds after the epoch should have milliseconds 234 and second 1"
    );
}

#[test]
fn sub_millisecond_ticks_are_truncated() {
    assert_eq!(
        without_weekday(time_to_time_fields(9_999)),
        calendar(1601, 1, 1, 0, 0, 0, 0),
        "999.9 microseconds should truncate to 0 milliseconds"
    );
}

#[test]
fn hours_minutes_and_seconds_are_split() {
    assert_eq!(
        without_weekday(time_to_time_fields(3_723 * TICKS_PER_SECOND)),
        calendar(1601, 1, 1, 1, 2, 3, 0),
        "3723 seconds after the epoch should be 01:02:03"
    );
}

#[test]
fn minus_one_tick_truncates_to_epoch() {
    assert_eq!(
        time_to_time_fields(-1),
        TimeFields {
            weekday: 1,
            ..calendar(1601, 1, 1, 0, 0, 0, 0)
        },
        "-1 tick should truncate toward zero to 1601-01-01 00:00:00.000"
    );
}

#[test]
fn minus_one_second_gives_negative_second_field() {
    assert_eq!(
        time_to_time_fields(-TICKS_PER_SECOND),
        TimeFields {
            weekday: 1,
            second: -1,
            ..calendar(1601, 1, 1, 0, 0, 0, 0)
        },
        "-1 second should keep the C sign, giving second -1 with the rest of the date unchanged"
    );
}

#[test]
fn minus_one_day_is_sunday_1600_12_31() {
    assert_eq!(
        time_to_time_fields(-TICKS_PER_DAY),
        TimeFields {
            weekday: 0,
            ..calendar(1600, 12, 31, 0, 0, 0, 0)
        },
        "-1 day should be 1600-12-31 on a Sunday"
    );
}

#[test]
fn minus_two_days_gives_negative_weekday() {
    assert_eq!(
        time_to_time_fields(-2 * TICKS_PER_DAY),
        TimeFields {
            weekday: -1,
            ..calendar(1600, 12, 30, 0, 0, 0, 0)
        },
        "-2 days should give date 1600-12-30 with weekday -1, as C's % keeps the sign"
    );
}

#[test]
fn year_2100_is_not_a_leap_year_after_february() {
    assert_eq!(
        time_to_time_fields(157_520_160_000_000_000),
        TimeFields {
            weekday: 1,
            ..calendar(2100, 3, 1, 0, 0, 0, 0)
        },
        "2100-03-01 should follow 2100-02-28 directly, on a Monday"
    );
}

#[test]
fn year_2100_february_28_is_saturday() {
    assert_eq!(
        time_to_time_fields(157_519_296_000_000_000),
        TimeFields {
            weekday: 0,
            ..calendar(2100, 2, 28, 0, 0, 0, 0)
        },
        "2100-02-28 should be on a Sunday"
    );
}

#[test]
fn i64_max_decodes_to_year_30828() {
    assert_eq!(
        time_to_time_fields(i64::MAX),
        TimeFields {
            weekday: 4,
            ..calendar(30828, 9, 14, 2, 48, 5, 477)
        },
        "i64::MAX should decode to 30828-09-14 02:48:05.477 on a Thursday"
    );
}

#[test]
fn i64_min_decodes_with_truncated_fields() {
    assert_eq!(
        time_to_time_fields(i64::MIN),
        TimeFields {
            year: -27626,
            month: -7,
            day: -9,
            hour: -2,
            minute: -48,
            second: -5,
            milliseconds: -477,
            weekday: -2,
        },
        "i64::MIN should decode to the truncated C fields, with negative values"
    );
}

#[test]
fn wine_start_fields_convert_to_known_ticks() {
    assert_eq!(
        time_fields_to_time(&calendar(1889, 12, 31, 23, 59, 59, 0)),
        Some(WINE_START),
        "1889-12-31 23:59:59 should convert to Wine's start ticks"
    );
}

#[test]
fn epoch_fields_convert_to_zero() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, 0, 0, 0, 0)),
        Some(0),
        "1601-01-01 00:00:00.000 should convert to 0 ticks"
    );
}

#[test]
fn milliseconds_999_is_accepted() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, 0, 0, 0, 999)),
        Some(9_990_000),
        "milliseconds 999 is a valid value and should convert"
    );
}

#[test]
fn milliseconds_1000_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, 0, 0, 0, 1000)),
        None,
        "milliseconds 1000 is out of range and should be rejected"
    );
}

#[test]
fn negative_milliseconds_are_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, 0, 0, 0, -1)),
        None,
        "negative milliseconds should be rejected"
    );
}

#[test]
fn second_59_is_accepted() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, 0, 0, 59, 0)),
        Some(59 * TICKS_PER_SECOND),
        "second 59 is valid and should convert to 59 seconds after the epoch"
    );
}

#[test]
fn second_60_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, 0, 0, 60, 0)),
        None,
        "second 60 is out of range and should be rejected"
    );
}

#[test]
fn negative_second_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, 0, 0, -1, 0)),
        None,
        "negative seconds should be rejected"
    );
}

#[test]
fn minute_59_is_accepted() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, 0, 59, 0, 0)),
        Some(3540 * TICKS_PER_SECOND),
        "minute 59 is valid and should convert to 3540 seconds after the epoch"
    );
}

#[test]
fn minute_60_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, 0, 60, 0, 0)),
        None,
        "minute 60 is out of range and should be rejected"
    );
}

#[test]
fn negative_minute_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, 0, -1, 0, 0)),
        None,
        "negative minutes should be rejected"
    );
}

#[test]
fn hour_23_is_accepted() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, 23, 0, 0, 0)),
        Some(82_800 * TICKS_PER_SECOND),
        "hour 23 is valid and should convert to 82800 seconds after the epoch"
    );
}

#[test]
fn hour_24_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, 24, 0, 0, 0)),
        None,
        "hour 24 is out of range and should be rejected"
    );
}

#[test]
fn negative_hour_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, -1, 0, 0, 0)),
        None,
        "negative hours should be rejected"
    );
}

#[test]
fn month_zero_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 0, 1, 0, 0, 0, 0)),
        None,
        "month 0 is out of range and should be rejected"
    );
}

#[test]
fn month_13_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 13, 1, 0, 0, 0, 0)),
        None,
        "month 13 is out of range and should be rejected"
    );
}

#[test]
fn january_31_is_accepted() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 31, 0, 0, 0, 0)),
        Some(30 * TICKS_PER_DAY),
        "January 31 is valid and should convert to 30 days after the epoch"
    );
}

#[test]
fn day_zero_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 0, 0, 0, 0, 0)),
        None,
        "day 0 is out of range and should be rejected"
    );
}

#[test]
fn january_32_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 32, 0, 0, 0, 0)),
        None,
        "January 32 is out of range and should be rejected"
    );
}

#[test]
fn year_1600_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1600, 1, 1, 0, 0, 0, 0)),
        None,
        "year 1600 is before the epoch and should be rejected"
    );
}

#[test]
fn year_1601_is_accepted() {
    assert_eq!(
        time_fields_to_time(&calendar(1601, 1, 1, 0, 0, 0, 0)),
        Some(0),
        "year 1601 is the first valid year and should be accepted"
    );
}

#[test]
fn february_29_1900_is_accepted_as_march_1900() {
    // Wine uses the 29-day February row in every year, so 1900 is not
    // treated as a common year here. The date maps to 1900-03-01.
    assert_eq!(
        time_fields_to_time(&calendar(1900, 2, 29, 0, 0, 0, 0)),
        Some(94_405_824_000_000_000),
        "February 29 1900 should be accepted and map to 1900-03-01"
    );
}

#[test]
fn february_30_in_leap_year_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1996, 2, 30, 0, 0, 0, 0)),
        None,
        "February 30 is out of range in a leap year and should be rejected"
    );
}

#[test]
fn february_29_2000_is_accepted() {
    assert_eq!(
        time_fields_to_time(&calendar(2000, 2, 29, 0, 0, 0, 0)),
        Some(125_962_560_000_000_000),
        "February 29 2000 should be accepted and convert to its ticks"
    );
}

#[test]
fn april_31_in_leap_year_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(2000, 4, 31, 0, 0, 0, 0)),
        None,
        "April 31 is out of range in a leap year and should be rejected"
    );
}

#[test]
fn april_31_in_common_year_is_rejected() {
    assert_eq!(
        time_fields_to_time(&calendar(1997, 4, 31, 0, 0, 0, 0)),
        None,
        "April 31 is out of range in a common year and should be rejected"
    );
}

#[test]
fn january_31_is_accepted_in_every_year_type() {
    for year in [1996, 1900, 1997, 2000] {
        assert!(
            time_fields_to_time(&calendar(year, 1, 31, 0, 0, 0, 0)).is_some(),
            "January 31 {} is valid and should be accepted",
            year
        );
    }
}

#[test]
fn weekday_is_ignored_when_converting_fields() {
    assert_eq!(
        time_fields_to_time(&TimeFields {
            weekday: 99,
            ..calendar(1601, 1, 1, 0, 0, 0, 0)
        }),
        Some(0),
        "the weekday field is not an input and should not change the result"
    );
}

#[test]
fn latest_representable_second_converts() {
    assert_eq!(
        time_fields_to_time(&calendar(30827, 12, 31, 23, 59, 59, 999)),
        Some(9_223_149_887_999_990_000),
        "30827-12-31 23:59:59.999 fits in i64 and should convert"
    );
}

#[test]
fn tick_count_overflow_returns_none() {
    assert_eq!(
        time_fields_to_time(&calendar(30828, 12, 31, 23, 59, 59, 999)),
        None,
        "30828-12-31 23:59:59.999 is past i64::MAX ticks and should return None"
    );
}

#[test]
fn elapsed_zero_is_all_zero() {
    assert_eq!(
        time_to_elapsed_time_fields(0),
        calendar(0, 0, 0, 0, 0, 0, 0),
        "zero elapsed time should give all-zero fields"
    );
}

#[test]
fn elapsed_hours_minutes_and_seconds_are_split() {
    assert_eq!(
        time_to_elapsed_time_fields(3_723 * TICKS_PER_SECOND),
        calendar(0, 0, 0, 1, 2, 3, 0),
        "3723 seconds should be 0 days, 01:02:03"
    );
}

#[test]
fn elapsed_days_are_whole_days() {
    assert_eq!(
        time_to_elapsed_time_fields(2 * TICKS_PER_DAY + 3 * 3_600 * TICKS_PER_SECOND),
        calendar(0, 0, 2, 3, 0, 0, 0),
        "2 days and 3 hours should give day 2 and hour 3"
    );
}

#[test]
fn elapsed_milliseconds_are_the_fraction_of_the_second() {
    assert_eq!(
        time_to_elapsed_time_fields(12_340_000),
        calendar(0, 0, 0, 0, 0, 1, 234),
        "1.234 seconds should have milliseconds 234 and second 1"
    );
}

#[test]
fn elapsed_day_wraps_to_sixteen_bits() {
    assert_eq!(
        time_to_elapsed_time_fields(65_539 * TICKS_PER_DAY),
        calendar(0, 0, 3, 0, 0, 0, 0),
        "65539 days should wrap to 3 days, because the C field is a 16-bit CSHORT"
    );
}

#[test]
fn elapsed_negative_second_keeps_sign() {
    assert_eq!(
        time_to_elapsed_time_fields(-TICKS_PER_SECOND),
        calendar(0, 0, 0, 0, 0, -1, 0),
        "-1 second should give second -1 and zero for the other fields"
    );
}

#[test]
fn elapsed_negative_millisecond_keeps_sign() {
    assert_eq!(
        time_to_elapsed_time_fields(-TICKS_PER_MILLISECOND),
        calendar(0, 0, 0, 0, 0, 0, -1),
        "-1 millisecond should give milliseconds -1 and zero for the other fields"
    );
}

#[test]
fn elapsed_fields_have_zero_year_month_and_weekday() {
    let fields = time_to_elapsed_time_fields(3 * TICKS_PER_DAY);
    assert_eq!(
        (fields.year, fields.month, fields.weekday),
        (0, 0, 0),
        "elapsed time fields should have year, month and weekday all zero"
    );
}

#[test]
fn elapsed_into_preserves_weekday_and_overwrites_other_fields() {
    let mut output_fields = TimeFields {
        year: -1,
        month: -1,
        day: -1,
        hour: -1,
        minute: -1,
        second: -1,
        milliseconds: -1,
        weekday: 6,
    };
    time_to_elapsed_time_fields_into(
        3 * TICKS_PER_DAY + 3_723 * TICKS_PER_SECOND + 12_340_000,
        &mut output_fields,
    );
    assert_eq!(
        output_fields,
        TimeFields {
            year: 0,
            month: 0,
            day: 3,
            hour: 1,
            minute: 2,
            second: 4,
            milliseconds: 234,
            weekday: 6,
        },
        "elapsed-time conversion should overwrite every field except weekday"
    );
}

#[test]
fn seconds_since_1970_of_epoch_is_zero() {
    assert_eq!(
        time_to_seconds_since_1970(TICKS_1601_TO_1970),
        Some(0),
        "the Unix epoch should be 0 seconds since 1970"
    );
}

#[test]
fn seconds_since_1970_before_epoch_is_none() {
    assert_eq!(
        time_to_seconds_since_1970(TICKS_1601_TO_1970 - TICKS_PER_SECOND),
        None,
        "one second before the Unix epoch should return None"
    );
}

#[test]
fn seconds_since_1970_before_1601_is_none() {
    assert_eq!(
        time_to_seconds_since_1970(0),
        None,
        "time 0 is before 1970 and should return None"
    );
}

#[test]
fn seconds_since_1970_u32_max_is_some() {
    assert_eq!(
        time_to_seconds_since_1970(i64::from(u32::MAX) * TICKS_PER_SECOND + TICKS_1601_TO_1970),
        Some(u32::MAX),
        "u32::MAX seconds since 1970 is representable and should return Some"
    );
}

#[test]
fn seconds_since_1970_past_u32_max_is_none() {
    assert_eq!(
        time_to_seconds_since_1970(
            (i64::from(u32::MAX) + 1) * TICKS_PER_SECOND + TICKS_1601_TO_1970
        ),
        None,
        "u32::MAX + 1 seconds since 1970 does not fit in u32 and should return None"
    );
}

#[test]
fn seconds_since_1970_truncates_the_fraction() {
    assert_eq!(
        time_to_seconds_since_1970(TICKS_1601_TO_1970 + TICKS_PER_SECOND - 1),
        Some(0),
        "a fraction of a second should be truncated, giving 0 seconds"
    );
}

#[test]
fn seconds_since_1970_round_trips() {
    assert_eq!(
        time_to_seconds_since_1970(seconds_since_1970_to_time(12_345)),
        Some(12_345),
        "converting seconds since 1970 to time and back should give the same count"
    );
}

#[test]
fn seconds_since_1970_to_time_of_zero_is_epoch() {
    assert_eq!(
        seconds_since_1970_to_time(0),
        TICKS_1601_TO_1970,
        "0 seconds since 1970 should be the Unix epoch in ticks"
    );
}

#[test]
fn seconds_since_1970_to_time_of_u32_max() {
    assert_eq!(
        seconds_since_1970_to_time(u32::MAX),
        159_394_408_950_000_000,
        "u32::MAX seconds since 1970 should be 2106-02-07 06:28:15 in ticks"
    );
}

#[test]
fn seconds_since_1980_of_epoch_is_zero() {
    assert_eq!(
        time_to_seconds_since_1980(TICKS_1601_TO_1980),
        Some(0),
        "1980-01-01 should be 0 seconds since 1980"
    );
}

#[test]
fn seconds_since_1980_before_epoch_is_none() {
    assert_eq!(
        time_to_seconds_since_1980(TICKS_1601_TO_1980 - TICKS_PER_SECOND),
        None,
        "one second before 1980 should return None"
    );
}

#[test]
fn seconds_since_1980_u32_max_is_some() {
    assert_eq!(
        time_to_seconds_since_1980(i64::from(u32::MAX) * TICKS_PER_SECOND + TICKS_1601_TO_1980),
        Some(u32::MAX),
        "u32::MAX seconds since 1980 is representable and should return Some"
    );
}

#[test]
fn seconds_since_1980_past_u32_max_is_none() {
    assert_eq!(
        time_to_seconds_since_1980(
            (i64::from(u32::MAX) + 1) * TICKS_PER_SECOND + TICKS_1601_TO_1980
        ),
        None,
        "u32::MAX + 1 seconds since 1980 does not fit in u32 and should return None"
    );
}

#[test]
fn seconds_since_1980_round_trips() {
    assert_eq!(
        time_to_seconds_since_1980(seconds_since_1980_to_time(54_321)),
        Some(54_321),
        "converting seconds since 1980 to time and back should give the same count"
    );
}

#[test]
fn seconds_since_1980_to_time_of_zero_is_epoch() {
    assert_eq!(
        seconds_since_1980_to_time(0),
        TICKS_1601_TO_1980,
        "0 seconds since 1980 should be 1980-01-01 in ticks"
    );
}

#[test]
fn seconds_since_1980_to_time_of_u32_max() {
    assert_eq!(
        seconds_since_1980_to_time(u32::MAX),
        162_549_736_950_000_000,
        "u32::MAX seconds since 1980 should convert to its ticks"
    );
}

#[test]
fn local_time_to_system_time_adds_bias() {
    assert_eq!(
        local_time_to_system_time(1_000, -300),
        Ok(700),
        "system time should be local time plus the time zone bias"
    );
}

#[test]
fn system_time_to_local_time_subtracts_bias() {
    assert_eq!(
        system_time_to_local_time(700, -300),
        Ok(1_000),
        "local time should be system time minus the time zone bias"
    );
}

#[test]
fn local_time_to_system_time_overflow_is_error() {
    assert_eq!(
        local_time_to_system_time(i64::MAX, 1),
        Err(STATUS_INTEGER_OVERFLOW),
        "a sum past i64::MAX should return STATUS_INTEGER_OVERFLOW"
    );
}

#[test]
fn system_time_to_local_time_overflow_is_error() {
    assert_eq!(
        system_time_to_local_time(i64::MIN, 1),
        Err(STATUS_INTEGER_OVERFLOW),
        "a difference past i64::MIN should return STATUS_INTEGER_OVERFLOW"
    );
}

#[test]
fn set_time_zone_information_requires_privilege() {
    assert_eq!(
        set_time_zone_information(),
        Err(STATUS_PRIVILEGE_NOT_HELD),
        "setting the time zone should always return STATUS_PRIVILEGE_NOT_HELD"
    );
}

#[test]
fn performance_frequency_is_ten_million() {
    assert_eq!(
        performance_frequency(),
        10_000_000,
        "the performance counter frequency should be 10 MHz"
    );
}

#[test]
fn interrupt_time_combines_high_and_low_halves() {
    assert_eq!(
        interrupt_time_from_halves(1, 2),
        0x0000_0001_0000_0002,
        "the high half should be shifted into bits 32..64"
    );
}

#[test]
fn interrupt_time_of_all_ones_is_u64_max() {
    assert_eq!(
        interrupt_time_from_halves(u32::MAX, u32::MAX),
        u64::MAX,
        "both halves at u32::MAX should give u64::MAX"
    );
}
