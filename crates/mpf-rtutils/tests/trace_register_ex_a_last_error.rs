//! Last-error contract of `TraceRegisterExA`.
//!
//! Oracle: real Wine 11.22 (rtutils.dll from `/usr/lib/wine/x86_64-windows`) running a MinGW
//! program that calls `TraceRegisterExA` after `SetLastError(0)`:
//!
//! ```text
//! null   ret=ffffffff err=87
//! ""     ret=ffffffff err=0
//! "Trace" ret=ffffffff err=0
//! ```

use mpf_rtutils::{
    trace_register_ex_a, TraceRegistration, ERROR_INVALID_PARAMETER, ERROR_OUTOFMEMORY,
    INVALID_TRACEID,
};

#[test]
fn null_name_with_successful_allocation_sets_invalid_parameter() {
    let reg = trace_register_ex_a(None, 0, |_| true);
    assert_eq!(
        reg,
        TraceRegistration {
            id: INVALID_TRACEID,
            last_error: Some(ERROR_INVALID_PARAMETER),
        },
        "a NULL name must leave ERROR_INVALID_PARAMETER as the last error, as real Wine does"
    );
}

#[test]
fn null_name_with_refused_allocation_sets_outofmemory() {
    let reg = trace_register_ex_a(None, 0, |_| false);
    assert_eq!(
        reg,
        TraceRegistration {
            id: INVALID_TRACEID,
            last_error: Some(ERROR_OUTOFMEMORY),
        },
        "a refused allocation is the last failure, so it replaces ERROR_INVALID_PARAMETER"
    );
}

#[test]
fn empty_name_sets_no_last_error() {
    let reg = trace_register_ex_a(Some(b""), 0, |_| true);
    assert_eq!(
        reg,
        TraceRegistration {
            id: INVALID_TRACEID,
            last_error: None,
        },
        "an empty name converts fine, so no last error should be set"
    );
}
