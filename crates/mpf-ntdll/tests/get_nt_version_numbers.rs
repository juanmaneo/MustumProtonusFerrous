//! Source-derived cases for Wine 11.22 `RtlGetNtVersionNumbers`.

use mpf_ntdll::version::rtl_get_nt_version_numbers;

#[test]
fn reports_version_and_marks_build() {
    let (mut major, mut minor, mut build) = (0, 0, 0);
    rtl_get_nt_version_numbers(
        10,
        2,
        19045,
        Some(&mut major),
        Some(&mut minor),
        Some(&mut build),
    );
    assert_eq!(
        (major, minor, build),
        (10, 2, 0xf000_4a65),
        "outputs should contain the supplied version and marked build"
    );
}

#[test]
fn optional_outputs_and_high_build_bits_are_preserved() {
    let mut build = 0;
    rtl_get_nt_version_numbers(4, 10, 0x040a_08ae, None, None, Some(&mut build));
    assert_eq!(
        build, 0xf40a_08ae,
        "the marker should be ORed with the full build number"
    );
    rtl_get_nt_version_numbers(4, 10, 0, None, None, None);
}
