//! Safe port of the pure logic in `dlls/ntdll/time.c`.
//!
//! Modelled:
//! - `RtlTimeToTimeFields` / `RtlTimeFieldsToTime` as [`time_to_time_fields`] /
//!   [`time_fields_to_time`], over 100 ns ticks since 1601-01-01.
//! - `RtlTimeToElapsedTimeFields` as [`time_to_elapsed_time_fields`].
//! - `RtlTimeToSecondsSince1970/1980` and `RtlSecondsSince1970/1980ToTime`.
//! - `RtlLocalTimeToSystemTime` / `RtlSystemTimeToLocalTime`, with the time
//!   zone bias passed in explicitly.
//! - The final combination step of `RtlQueryUnbiasedInterruptTime`
//!   ([`interrupt_time_from_halves`]) and `RtlQueryPerformanceFrequency`.
//! - `RtlSetTimeZoneInformation`, which always fails without privilege.
//!
//! Not modelled, because each one reads or writes OS state:
//! - `RtlGetSystemTimePrecise`, `RtlQueryPerformanceCounter` and
//!   `NtGetTickCount` read the OS clock or `KUSER_SHARED_DATA`.
//! - The retry loop of `RtlQueryUnbiasedInterruptTime` reads shared memory
//!   that the kernel updates concurrently.
//! - `RtlQueryTimeZoneInformation` and `RtlQueryDynamicTimeZoneInformation`
//!   query the kernel with `NtQuerySystemInformation`. The bias that the
//!   local/system conversions use is therefore an explicit input.
//! - The NULL checks of the C API. Rust references cannot be null.
//!
//! Most C out-parameters are returned by value. C `BOOLEAN` results are
//! `Option`, and C `NTSTATUS` results are `Result<_, NtStatus>`. The elapsed-time
//! helper also has a mutable-output form to preserve Wine's untouched `Weekday`.
//!
//! Where the C code has undefined behaviour or always succeeds, this port
//! returns `None` or an error instead. These cases are noted on each function.

use crate::ntstatus::{NtStatus, STATUS_INTEGER_OVERFLOW, STATUS_PRIVILEGE_NOT_HELD};

/// Number of 100 ns ticks in one second. A `LARGE_INTEGER` time counts these.
pub const TICKS_PER_SECOND: i64 = 10_000_000;

const TICKS_PER_MILLISECOND: i64 = 10_000;
const MILLISECONDS_PER_SECOND: i64 = 1_000;
const SECONDS_PER_MINUTE: i64 = 60;
const MINUTES_PER_HOUR: i64 = 60;
const SECONDS_PER_HOUR: i64 = 3_600;
const HOURS_PER_DAY: i64 = 24;
const SECONDS_PER_DAY: i64 = 86_400;
const DAYS_PER_WEEK: i64 = 7;
/// 1601-01-01 was a Monday.
const EPOCH_WEEKDAY: i64 = 1;
const DAYS_PER_QUADRICENTENNIUM: i64 = 365 * 400 + 97;
const DAYS_PER_NORMAL_QUADRENNIUM: i64 = 365 * 4 + 1;
/// Day number of 1601-01-01 in the March-based day count used by `time_fields_to_time`.
const MARCH_BASED_DAYS_AT_1601: i64 = 584_817;

/// 1601 to 1970 is 369 years plus 89 leap days.
const SECONDS_1601_TO_1970: i64 = (369 * 365 + 89) * SECONDS_PER_DAY;
const TICKS_1601_TO_1970: i64 = SECONDS_1601_TO_1970 * TICKS_PER_SECOND;
/// 1601 to 1980 is 379 years plus 91 leap days.
const SECONDS_1601_TO_1980: i64 = (379 * 365 + 91) * SECONDS_PER_DAY;
const TICKS_1601_TO_1980: i64 = SECONDS_1601_TO_1980 * TICKS_PER_SECOND;

/// Rows of C's `MonthLengths`. Row 0 is used for non-leap years, and row 1 is
/// used for February or leap years.
const MONTH_LENGTHS_COMMON: [i16; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
const MONTH_LENGTHS_LEAP: [i16; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// Calendar fields of a time, mirroring `TIME_FIELDS` from `winternl.h`.
///
/// Each C field is a `CSHORT`, so each field is an `i16`. Times outside the
/// calendar range can produce fields outside the documented ranges, as the C
/// code does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeFields {
    /// Calendar year.
    pub year: i16,
    /// Month, from 1 to 12.
    pub month: i16,
    /// Day of the month, from 1 to 31.
    pub day: i16,
    /// Hour of the day, from 0 to 23.
    pub hour: i16,
    /// Minute of the hour, from 0 to 59.
    pub minute: i16,
    /// Second of the minute, from 0 to 59.
    pub second: i16,
    /// Millisecond of the second, from 0 to 999.
    pub milliseconds: i16,
    /// Day of the week, where 0 is Sunday and 6 is Saturday.
    pub weekday: i16,
}

/// Truncates to 16 bits, as C's implicit conversion to `CSHORT` does.
fn c_short(value: i64) -> i16 {
    let [low, high, ..] = value.to_le_bytes();
    i16::from_le_bytes([low, high])
}

fn is_leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Length of `month` in `year`, as C's `MonthLengths[row][month - 1]`.
///
/// The row is chosen by `month == 2 || is_leap_year(year)`. This means
/// February always has 29 days, in every year. Wine does this on purpose, so
/// the port keeps it.
fn days_in_month(year: i64, month: i16) -> Option<i16> {
    if !(1..=12).contains(&month) {
        return None;
    }
    let lengths = if month == 2 || is_leap_year(year) {
        &MONTH_LENGTHS_LEAP
    } else {
        &MONTH_LENGTHS_COMMON
    };
    lengths.get(usize::from(month.unsigned_abs() - 1)).copied()
}

/// Converts a time into calendar fields (`RtlTimeToTimeFields`).
///
/// Leap seconds are not taken into account, as in the native implementation.
/// Negative times use truncating division. They therefore give fields that
/// are outside the calendar ranges, such as a negative `second`, instead of
/// an error.
pub fn time_to_time_fields(time: i64) -> TimeFields {
    let total_seconds = time / TICKS_PER_SECOND;
    let days = total_seconds / SECONDS_PER_DAY;
    let seconds_in_day = total_seconds % SECONDS_PER_DAY;
    let hour = seconds_in_day / SECONDS_PER_HOUR;
    let minute = (seconds_in_day % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    let second = seconds_in_day % SECONDS_PER_MINUTE;
    let weekday = (EPOCH_WEEKDAY + days) % DAYS_PER_WEEK;

    let cleaps = (3 * ((4 * days + 1227) / DAYS_PER_QUADRICENTENNIUM) + 3) / 4;
    let shifted_days = days + 28_188 + cleaps;
    let years = (20 * shifted_days - 2_442) / (5 * DAYS_PER_NORMAL_QUADRENNIUM);
    let year_day = shifted_days - (years * DAYS_PER_NORMAL_QUADRENNIUM) / 4;
    let months = (64 * year_day) / 1959;
    // The year starts in March here. January and February belong to the previous year.
    let (month, year) = if months < 14 {
        (months - 1, years + 1524)
    } else {
        (months - 13, years + 1525)
    };
    let day = year_day - (1959 * months) / 64;

    TimeFields {
        year: c_short(year),
        month: c_short(month),
        day: c_short(day),
        hour: c_short(hour),
        minute: c_short(minute),
        second: c_short(second),
        milliseconds: c_short((time % TICKS_PER_SECOND) / TICKS_PER_MILLISECOND),
        weekday: c_short(weekday),
    }
}

/// Converts calendar fields into a time (`RtlTimeFieldsToTime`).
///
/// Returns `None` when a field is out of range. The valid ranges are
/// milliseconds 0..=999, seconds and minutes 0..=59, hour 0..=23, month
/// 1..=12, day 1 to the length of the month, and year 1601 or later. Fields
/// are not normalized, as in the native function.
///
/// February 29 is accepted in every year, as in Wine. The C code uses
/// `MonthLengths[month == 2 || IsLeapYear(year)]` to pick the row.
///
/// Returns `None` if the resulting tick count does not fit in an `i64`. The C
/// code overflows in that case, which is undefined behaviour.
pub fn time_fields_to_time(fields: &TimeFields) -> Option<i64> {
    let year = i64::from(fields.year);
    let month = i64::from(fields.month);
    let month_days = days_in_month(year, fields.month)?;
    let in_range = (0..=999).contains(&fields.milliseconds)
        && (0..=59).contains(&fields.second)
        && (0..=59).contains(&fields.minute)
        && (0..=23).contains(&fields.hour)
        && (1..=month_days).contains(&fields.day)
        && fields.year >= 1601;
    if !in_range {
        return None;
    }

    // Count from March so that the leap day falls at the end of the year.
    let (shifted_month, shifted_year) = if month < 3 {
        (month + 13, year - 1)
    } else {
        (month + 1, year)
    };
    let century_leaps = (3 * (shifted_year / 100) + 3) / 4;
    let day_count = (36_525 * shifted_year) / 100 - century_leaps
        + (1959 * shifted_month) / 64
        + i64::from(fields.day)
        - MARCH_BASED_DAYS_AT_1601;

    let total_seconds = ((day_count * HOURS_PER_DAY + i64::from(fields.hour)) * MINUTES_PER_HOUR
        + i64::from(fields.minute))
        * SECONDS_PER_MINUTE
        + i64::from(fields.second);
    let total_milliseconds =
        total_seconds * MILLISECONDS_PER_SECOND + i64::from(fields.milliseconds);
    total_milliseconds.checked_mul(TICKS_PER_MILLISECOND)
}

/// Converts a time into elapsed-time fields (`RtlTimeToElapsedTimeFields`).
///
/// `day` holds the whole number of days. It is a `CSHORT` in C, so it wraps
/// to 16 bits after 32767 days. `year` and `month` are 0. This return-by-value
/// form initializes `weekday` to 0; use [`time_to_elapsed_time_fields_into`]
/// to preserve a caller's existing `weekday` value, as Wine does.
pub fn time_to_elapsed_time_fields(time: i64) -> TimeFields {
    let mut fields = TimeFields {
        year: 0,
        month: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
        weekday: 0,
    };
    time_to_elapsed_time_fields_into(time, &mut fields);
    fields
}

/// Writes elapsed-time fields into `fields` (`RtlTimeToElapsedTimeFields`).
///
/// All fields are overwritten except `weekday`, which Wine leaves unchanged.
pub fn time_to_elapsed_time_fields_into(time: i64, fields: &mut TimeFields) {
    let total_seconds = time / TICKS_PER_SECOND;
    let seconds_in_day = total_seconds % SECONDS_PER_DAY;
    let minutes_in_day = seconds_in_day / SECONDS_PER_MINUTE;

    fields.year = 0;
    fields.month = 0;
    fields.day = c_short(total_seconds / SECONDS_PER_DAY);
    fields.hour = c_short(minutes_in_day / MINUTES_PER_HOUR);
    fields.minute = c_short(minutes_in_day % MINUTES_PER_HOUR);
    fields.second = c_short(seconds_in_day % SECONDS_PER_MINUTE);
    fields.milliseconds = c_short((time % TICKS_PER_SECOND) / TICKS_PER_MILLISECOND);
}

/// Converts a time to a count of seconds since 1970 (`RtlTimeToSecondsSince1970`).
///
/// Returns `None` when the time is before 1970 or when the count does not
/// fit in a `u32`. The C code reports the same cases as `FALSE`.
pub fn time_to_seconds_since_1970(time: i64) -> Option<u32> {
    seconds_from_offset(time, SECONDS_1601_TO_1970)
}

/// Converts a time to a count of seconds since 1980 (`RtlTimeToSecondsSince1980`).
///
/// Returns `None` when the time is before 1980 or when the count does not
/// fit in a `u32`. The C code reports the same cases as `FALSE`.
pub fn time_to_seconds_since_1980(time: i64) -> Option<u32> {
    seconds_from_offset(time, SECONDS_1601_TO_1980)
}

fn seconds_from_offset(time: i64, offset_seconds: i64) -> Option<u32> {
    let seconds = time / TICKS_PER_SECOND - offset_seconds;
    let Ok(value) = u32::try_from(seconds) else {
        return None;
    };
    Some(value)
}

/// Converts a count of seconds since 1970 to a time (`RtlSecondsSince1970ToTime`).
pub fn seconds_since_1970_to_time(seconds: u32) -> i64 {
    i64::from(seconds) * TICKS_PER_SECOND + TICKS_1601_TO_1970
}

/// Converts a count of seconds since 1980 to a time (`RtlSecondsSince1980ToTime`).
pub fn seconds_since_1980_to_time(seconds: u32) -> i64 {
    i64::from(seconds) * TICKS_PER_SECOND + TICKS_1601_TO_1980
}

/// Converts a local time to system time by adding the time zone bias (`RtlLocalTimeToSystemTime`).
///
/// `bias` is the `TimeZoneBias` that the C code reads from the kernel.
///
/// # Errors
///
/// Returns `STATUS_INTEGER_OVERFLOW` if the sum does not fit in an `i64`. The
/// C code always returns `STATUS_SUCCESS` and overflows, which is undefined
/// behaviour.
pub fn local_time_to_system_time(local_time: i64, bias: i64) -> Result<i64, NtStatus> {
    local_time.checked_add(bias).ok_or(STATUS_INTEGER_OVERFLOW)
}

/// Converts a system time to local time by subtracting the time zone bias (`RtlSystemTimeToLocalTime`).
///
/// `bias` is the `TimeZoneBias` that the C code reads from the kernel.
///
/// # Errors
///
/// Returns `STATUS_INTEGER_OVERFLOW` if the difference does not fit in an
/// `i64`. The C code always returns `STATUS_SUCCESS` and overflows, which is
/// undefined behaviour.
pub fn system_time_to_local_time(system_time: i64, bias: i64) -> Result<i64, NtStatus> {
    system_time.checked_sub(bias).ok_or(STATUS_INTEGER_OVERFLOW)
}

/// Combines the two halves of an interrupt time (`RtlQueryUnbiasedInterruptTime`).
///
/// The caller must have read a consistent pair of halves. The C code retries
/// until `High1Time` equals `High2Time`. The C FIXME about
/// `InterruptTimeBias` is kept, so the bias is not subtracted.
pub fn interrupt_time_from_halves(high: u32, low: u32) -> u64 {
    (u64::from(high) << 32) | u64::from(low)
}

/// Returns the performance counter frequency (`RtlQueryPerformanceFrequency`).
pub fn performance_frequency() -> i64 {
    TICKS_PER_SECOND
}

/// Sets the time zone information (`RtlSetTimeZoneInformation`).
///
/// # Errors
///
/// Always returns `STATUS_PRIVILEGE_NOT_HELD`, as the C code does. The C
/// argument is unused, so it is not modelled.
pub fn set_time_zone_information() -> Result<(), NtStatus> {
    Err(STATUS_PRIVILEGE_NOT_HELD)
}
