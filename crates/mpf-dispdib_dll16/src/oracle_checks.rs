//! Source-derived vectors for `DisplayDib` in Wine 11.22's
//! `dlls/dispdib.dll16/dispdib.c`.

use super::*;
use std::ptr;

#[test]
fn display_dib_returns_noerror_for_each_observed_argument_shape() {
    // `dispdib.c` returns DISPLAYDIB_NOERROR without examining these inputs.
    let cases = [
        (ptr::null(), ptr::null(), DISPLAYDIB_MODE_DEFAULT),
        (
            ptr::dangling::<c_void>(),
            ptr::dangling::<c_char>(),
            DISPLAYDIB_BEGIN | DISPLAYDIB_MODE_320X200X8,
        ),
        (
            usize::MAX as *const c_void,
            usize::MAX as *const c_char,
            u16::MAX,
        ),
    ];

    for (lpbi, lp_bits, flags) in cases {
        assert_eq!(
            display_dib(lpbi, lp_bits, flags),
            DISPLAYDIB_NOERROR,
            "Wine's stub should return NOERROR for every argument shape"
        );
    }
}

#[test]
fn spec_export_is_the_single_pascal_ret16_displaydib_entry() {
    assert_eq!(
        EXPORTS,
        [Export {
            ordinal: 1,
            name: "DisplayDib",
            calling_convention: CallingConvention::Pascal,
            ret16: true,
        }]
    );
}
