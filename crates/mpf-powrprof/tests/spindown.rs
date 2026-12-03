use mpf_powrprof::*;

/// Encodes a `REG_SZ` value as the UTF-16LE bytes Wine's registry returns, with a NUL unit.
fn reg_sz(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

#[test]
fn unreadable_values_use_wine_defaults() {
    assert_eq!(disk_spindown_range(None, None), (3600, 3));
}

#[test]
fn plain_values_are_parsed() {
    let (max, min) = (reg_sz("120"), reg_sz("7"));
    assert_eq!(disk_spindown_range(Some(&max), Some(&min)), (120, 7));
}

#[test]
fn leading_spaces_and_trailing_garbage_are_ignored() {
    let (max, min) = (reg_sz("  -5x"), reg_sz("abc"));
    assert_eq!(
        disk_spindown_range(Some(&max), Some(&min)),
        (4_294_967_291, 0),
        "Wine stores -5 as a DWORD and a non-number parses as 0"
    );
}

#[test]
fn large_values_saturate_at_i32_max_and_plus_sign_is_accepted() {
    let (max, min) = (reg_sz("99999999999"), reg_sz("+42"));
    assert_eq!(
        disk_spindown_range(Some(&max), Some(&min)),
        (2_147_483_647, 42)
    );
}

#[test]
fn values_over_the_40_byte_buffer_fall_back_to_default() {
    let (max, min) = (
        reg_sz("0123456789012345678901234567890123456789"),
        reg_sz("-99999999999"),
    );
    assert_eq!(
        disk_spindown_range(Some(&max), Some(&min)),
        (3600, 2_147_483_648),
        "data over the 40-byte lpValue buffer gives ERROR_MORE_DATA, so the default is used"
    );
}

#[test]
fn spindown_writes_both_outputs() {
    let (mut max, mut min) = (0, 0);
    let (max_value, min_value) = (reg_sz("120"), reg_sz("7"));
    get_pwr_disk_spindown_range(
        Some(&max_value),
        Some(&min_value),
        Some(&mut max),
        Some(&mut min),
    )
    .expect("both outputs are present");
    assert_eq!((max, min), (120, 7), "outputs should hold the parsed range");
}
