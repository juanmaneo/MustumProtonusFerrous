//! `WinHttpTimeFromSystemTime` and `WinHttpTimeToSystemTime`: formatting and lenient parsing of
//! HTTP-date text as Wine's `session.c` does.

use crate::{at, c_str, ERROR_INVALID_PARAMETER, ERROR_SUCCESS};

const WKDAY: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTH: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Number of WCHARs in the WinHTTP time format buffer, including the terminator.
pub const WINHTTP_TIME_FORMAT_BUFSIZE: usize = 62;

/// The fields of a Win32 `SYSTEMTIME`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemTimeFields {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

/// `WinHttpTimeFromSystemTime`: formats a `SYSTEMTIME` as an RFC1123 GMT time.
///
/// The string terminator is not included in the returned UTF-16 text. Invalid weekday and month
/// fields fail with `ERROR_INVALID_PARAMETER`, as Wine does before it writes anything.
pub fn time_from_system_time(time: &SystemTimeFields) -> Result<Vec<u16>, u32> {
    let Some(day_name) = WKDAY.get(usize::from(time.day_of_week)) else {
        return Err(ERROR_INVALID_PARAMETER);
    };
    let Some(month_name) = time
        .month
        .checked_sub(1)
        .and_then(|month| MONTH.get(usize::from(month)))
    else {
        return Err(ERROR_INVALID_PARAMETER);
    };

    Ok(format!(
        "{}, {:02} {} {:4} {:02}:{:02}:{:02} GMT",
        day_name, time.day, month_name, time.year, time.hour, time.minute, time.second
    )
    .encode_utf16()
    .collect())
}

/// `WinHttpTimeToSystemTime`: leniently parses an RFC1123-like time into `SYSTEMTIME` fields.
///
/// Wine calls `GetSystemTime(time)` before parsing, then returns success even if it only recognizes
/// a prefix. The `current_time` parameter is that initial value, making this port deterministic.
pub fn time_to_system_time(
    string: &[u16],
    current_time: SystemTimeFields,
) -> Result<SystemTimeFields, u32> {
    let mut time = current_time;
    let mut s = c_str(string);

    s = skip_until_alpha(s);
    if at(s, 0) == 0 || at(s, 1) == 0 || at(s, 2) == 0 {
        return Ok(time);
    }

    time.day_of_week = 7;
    for (i, name) in WKDAY.iter().enumerate() {
        if ascii_three_eq_ignore_case(s, name.as_bytes()) {
            time.day_of_week = i as u16;
            break;
        }
    }
    if time.day_of_week > 6 {
        return Ok(time);
    }

    s = skip_until_digit(s);
    let (day, rest) = parse_decimal(s);
    time.day = day;
    s = rest;

    s = skip_until_alpha(s);
    if at(s, 0) == 0 || at(s, 1) == 0 || at(s, 2) == 0 {
        return Ok(time);
    }

    time.month = 0;
    for (i, name) in MONTH.iter().enumerate() {
        if ascii_three_eq_ignore_case(s, name.as_bytes()) {
            time.month = (i + 1) as u16;
            break;
        }
    }
    if time.month == 0 {
        return Ok(time);
    }

    s = skip_until_digit(s);
    if at(s, 0) == 0 {
        return Ok(time);
    }
    let (year, rest) = parse_decimal(s);
    time.year = year;
    s = rest;

    s = skip_until_digit(s);
    if at(s, 0) == 0 {
        return Ok(time);
    }
    let (hour, rest) = parse_decimal(s);
    time.hour = hour;
    s = rest;

    s = skip_until_digit(s);
    if at(s, 0) == 0 {
        return Ok(time);
    }
    let (minute, rest) = parse_decimal(s);
    time.minute = minute;
    s = rest;

    s = skip_until_digit(s);
    if at(s, 0) == 0 {
        return Ok(time);
    }
    let (second, _) = parse_decimal(s);
    time.second = second;
    time.milliseconds = 0;

    Ok(time)
}

/// Result code for a nullable `WinHttpTimeFromSystemTime` call.
pub fn time_from_system_time_status(time: Option<&SystemTimeFields>) -> Result<Vec<u16>, u32> {
    time.ok_or(ERROR_INVALID_PARAMETER)
        .and_then(time_from_system_time)
}

/// Result code for a nullable `WinHttpTimeToSystemTime` call.
pub fn time_to_system_time_status(
    string: Option<&[u16]>,
    current_time: SystemTimeFields,
) -> Result<SystemTimeFields, u32> {
    string
        .ok_or(ERROR_INVALID_PARAMETER)
        .and_then(|string| time_to_system_time(string, current_time))
}

/// Win32 last-error value a successful time helper reports.
pub fn successful_time_status() -> u32 {
    ERROR_SUCCESS
}

fn skip_until_alpha(mut text: &[u16]) -> &[u16] {
    while let Some((&unit, rest)) = text.split_first() {
        if is_ascii_alpha(unit) {
            break;
        }
        text = rest;
    }
    text
}

fn skip_until_digit(mut text: &[u16]) -> &[u16] {
    while let Some((&unit, rest)) = text.split_first() {
        if is_ascii_digit(unit) {
            break;
        }
        text = rest;
    }
    text
}

fn parse_decimal(text: &[u16]) -> (u16, &[u16]) {
    let mut value = 0u16;
    let mut consumed = 0;
    for &unit in text {
        if !is_ascii_digit(unit) {
            break;
        }
        value = value.wrapping_mul(10).wrapping_add(unit - u16::from(b'0'));
        consumed += 1;
    }
    (value, &text[consumed..])
}

fn ascii_three_eq_ignore_case(text: &[u16], word: &[u8]) -> bool {
    text.iter()
        .take(3)
        .zip(word.iter().take(3))
        .all(|(&unit, &letter)| ascii_upper(unit) == u16::from(letter.to_ascii_uppercase()))
}

fn ascii_upper(unit: u16) -> u16 {
    match unit {
        0x61..=0x7a => unit - 0x20,
        _ => unit,
    }
}

fn is_ascii_alpha(unit: u16) -> bool {
    matches!(unit, 0x41..=0x5a | 0x61..=0x7a)
}

fn is_ascii_digit(unit: u16) -> bool {
    matches!(unit, 0x30..=0x39)
}
