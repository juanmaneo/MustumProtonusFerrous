//! Header constants and argument-independence checks derived from Wine's
//! `include/dispdib.h` and `dlls/dispdib.dll16/dispdib.c`.

use super::*;
use std::ptr;

#[test]
fn status_codes_and_flags_match_the_wine_header() {
    assert_eq!(
        [
            DISPLAYDIB_NOERROR,
            DISPLAYDIB_NOTSUPPORTED,
            DISPLAYDIB_INVALIDDIB,
            DISPLAYDIB_INVALIDFORMAT,
            DISPLAYDIB_INVALIDTASK,
        ],
        [0x0000, 0x0001, 0x0002, 0x0003, 0x0004]
    );
    assert_eq!(
        [
            DISPLAYDIB_NOPALETTE,
            DISPLAYDIB_NOCENTER,
            DISPLAYDIB_NOWAIT,
            DISPLAYDIB_BEGIN,
            DISPLAYDIB_END,
            DISPLAYDIB_MODE,
            DISPLAYDIB_MODE_DEFAULT,
            DISPLAYDIB_MODE_320X200X8,
            DISPLAYDIB_MODE_320X240X8,
        ],
        [0x0010, 0x0020, 0x0040, 0x8000, 0x4000, 0x000f, 0x0000, 0x0001, 0x0005]
    );
}

#[test]
fn display_dib_ignores_null_pointers_and_every_flag_bit() {
    for flags in [
        0,
        u16::MAX,
        DISPLAYDIB_END,
        DISPLAYDIB_NOWAIT | DISPLAYDIB_NOPALETTE,
    ] {
        assert_eq!(
            display_dib(ptr::null(), ptr::null(), flags),
            DISPLAYDIB_NOERROR
        );
    }
}
