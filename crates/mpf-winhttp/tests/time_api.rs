use mpf_winhttp::time::{
    successful_time_status, time_from_system_time_status, time_to_system_time,
    time_to_system_time_status, SystemTimeFields, WINHTTP_TIME_FORMAT_BUFSIZE,
};
use mpf_winhttp::{ERROR_INVALID_PARAMETER, ERROR_SUCCESS};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn seed() -> SystemTimeFields {
    SystemTimeFields {
        year: 2000,
        month: 1,
        day_of_week: 6,
        day: 1,
        hour: 1,
        minute: 2,
        second: 3,
        milliseconds: 4,
    }
}

fn parse(text: &str) -> SystemTimeFields {
    time_to_system_time(&wide(text), seed()).expect("lenient parse succeeds")
}

#[test]
fn truncated_month_keeps_seed_month_and_later_fields() {
    let time = parse("Sun, 06 No");
    assert_eq!(
        (time.day, time.month, time.year),
        (6, 1, 2000),
        "stops at the short month"
    );
}

#[test]
fn text_ending_after_month_keeps_seed_year() {
    let time = parse("Sun, 06 Nov");
    assert_eq!((time.month, time.year), (11, 2000), "no year digits");
}

#[test]
fn text_ending_after_hour_keeps_seed_minute() {
    let time = parse("Sun, 06 Nov 1994 08");
    assert_eq!((time.hour, time.minute), (8, 2), "no minute digits");
}

#[test]
fn text_ending_after_minute_keeps_seed_second_and_ms() {
    let time = parse("Sun, 06 Nov 1994 08:49");
    assert_eq!(
        (time.minute, time.second, time.milliseconds),
        (49, 3, 4),
        "no second digits"
    );
}

#[test]
fn full_text_sets_second_and_clears_milliseconds() {
    let time = parse("Sun, 06 Nov 1994 08:49:37 GMT");
    assert_eq!((time.second, time.milliseconds), (37, 0), "full parse");
}

#[test]
fn nullable_from_rejects_null() {
    assert_eq!(
        time_from_system_time_status(None),
        Err(ERROR_INVALID_PARAMETER)
    );
}

#[test]
fn nullable_from_formats_within_buffer_size() {
    let text = time_from_system_time_status(Some(&seed())).expect("valid time");
    assert_eq!(
        text,
        wide("Sat, 01 Jan 2000 01:02:03 GMT"),
        "formats every SYSTEMTIME field using the WinHTTP layout"
    );
    assert!(
        text.len() < WINHTTP_TIME_FORMAT_BUFSIZE,
        "fits the documented buffer"
    );
}

#[test]
fn nullable_to_rejects_null_and_parses_text() {
    assert_eq!(
        time_to_system_time_status(None, seed()),
        Err(ERROR_INVALID_PARAMETER)
    );
    let text = wide("Sun, 06 Nov 1994 08:49:37 GMT");
    let time = time_to_system_time_status(Some(&text), seed()).expect("parses");
    assert_eq!(time.year, 1994, "year parsed");
}

#[test]
fn successful_status_is_error_success() {
    assert_eq!(successful_time_status(), ERROR_SUCCESS);
}
