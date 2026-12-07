//! Checks the `mpf-dinput8` re-exports of the `mpf-dinput` implementations, which
//! `dinput8/Makefile.in` compiles through `PARENTSRC = ../dinput`. The expected values are the
//! rows recorded from the Wine C code in `mpf-dinput`'s oracle checks.

use mpf_dinput8::{
    clamp_to_physical_value, convert_directions, device_type_for_version, map_dik_code,
    scale_to_logical_value, sign_extend, ObjectProperties, ValueRange, DIEFF_CARTESIAN,
    DIEFF_POLAR, DIEFF_SPHERICAL,
};

#[test]
fn map_dik_code_rows_match_the_dinput_oracle() {
    // (scan, sub_type, version, mapped, expected)
    const ROWS: &[(u32, u32, u32, u32, u8)] = &[
        (0, 0, 1792, 30, 30),
        (41, 10, 2048, 0, 148),
        (256, 0, 2048, 0, 128),
    ];
    for &(scan, sub_type, version, mapped, expected) in ROWS {
        assert_eq!(
            map_dik_code(scan, sub_type, version, mapped),
            expected,
            "map_dik_code({scan:#x}, {sub_type}, {version:#x}, {mapped}) should be {expected}"
        );
    }
}

#[test]
fn device_type_rows_match_the_dinput_oracle() {
    // (device_type, version, expected)
    const ROWS: &[(u32, u32, u32)] = &[
        (0x15, 0x0700, 66564),
        (0x041c, 0x0700, 67332),
        (0x11, 0x0700, 65537),
    ];
    for &(device_type, version, expected) in ROWS {
        assert_eq!(
            device_type_for_version(device_type, version),
            expected,
            "device_type_for_version({device_type:#x}, {version:#x}) should be {expected}"
        );
    }
}

#[test]
fn dieff_flags_have_the_directinput_values() {
    assert_eq!(DIEFF_CARTESIAN, 0x10, "DIEFF_CARTESIAN is 0x10");
    assert_eq!(DIEFF_POLAR, 0x20, "DIEFF_POLAR is 0x20");
    assert_eq!(DIEFF_SPHERICAL, 0x40, "DIEFF_SPHERICAL is 0x40");
}

#[test]
fn convert_directions_row_matches_the_dinput_oracle() {
    let converted = convert_directions(DIEFF_CARTESIAN, &[3000, 4000], DIEFF_SPHERICAL);
    assert_eq!(
        converted.as_deref(),
        Some(&[5313, 0][..]),
        "a Cartesian (3000, 4000) direction should convert to spherical (5313, 0)"
    );
}

#[test]
fn axis_scaling_rows_match_the_dinput_oracle() {
    let caps = ValueRange {
        logical_min: 0,
        logical_max: 200,
        physical_min: 0,
        physical_max: 100,
    };
    assert_eq!(
        scale_to_logical_value(50, Some(caps)),
        100,
        "physical 50 in 0..100 should scale to logical 100 in 0..200"
    );
    assert_eq!(
        clamp_to_physical_value(500, Some(caps)),
        100,
        "physical 500 should clamp to the physical maximum 100"
    );
}

#[test]
fn sign_extend_row_matches_the_dinput_oracle() {
    let props = ObjectProperties {
        bit_size: 8,
        logical_min: -128,
        ..ObjectProperties::default()
    };
    assert_eq!(
        sign_extend(0xff, &props),
        -1,
        "an 8-bit 0xff with a negative logical minimum should sign-extend to -1"
    );
}
