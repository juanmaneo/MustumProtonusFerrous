//! Conformance checks for the mfasfsrcsnk alias of the shared `mfsrcsnk` rate checks in
//! `media_source.c`. Each test goes through `mpf_mfasfsrcsnk::rate`, so a pass shows the alias
//! reaches the parent implementation.

use mpf_mfasfsrcsnk::rate::{
    fastest_rate, is_rate_supported, set_rate, slowest_rate, RateDirection,
};

/// `MF_E_UNSUPPORTED_RATE` from `mferror.h`.
const MF_E_UNSUPPORTED_RATE: u32 = 0xC00D_36D0;
/// `MF_E_REVERSE_UNSUPPORTED` from `mferror.h`.
const MF_E_REVERSE_UNSUPPORTED: u32 = 0xC00D_36D2;

#[test]
fn slowest_rate_is_zero() {
    assert_eq!(
        slowest_rate().to_bits(),
        0x0000_0000,
        "GetSlowestRate reports 0.0"
    );
}

#[test]
fn fastest_rate_is_the_maximum_in_each_direction() {
    assert_eq!(
        fastest_rate(RateDirection::Forward).to_bits(),
        0x4974_2400,
        "the forward maximum is 1e6"
    );
    assert_eq!(
        fastest_rate(RateDirection::Reverse).to_bits(),
        0xC974_2400,
        "the reverse maximum is -1e6"
    );
}

#[test]
fn is_rate_supported_accepts_a_rate_in_range() {
    assert_eq!(
        is_rate_supported(-1.0),
        (0, -1.0),
        "a rate in range returns S_OK"
    );
}

#[test]
fn is_rate_supported_rejects_a_rate_past_the_maximum() {
    let (hr, nearest) = is_rate_supported(1_000_001.0);
    assert_eq!(hr, MF_E_UNSUPPORTED_RATE, "a rate above 1e6 is unsupported");
    assert_eq!(
        nearest, 1_000_001.0,
        "the nearest rate is the requested one, as in the C"
    );
}

#[test]
fn set_rate_refuses_reverse_playback() {
    assert_eq!(set_rate(-1.0), Err(MF_E_REVERSE_UNSUPPORTED));
}

#[test]
fn set_rate_accepts_a_forward_rate() {
    assert_eq!(set_rate(2.0), Ok(()));
}
