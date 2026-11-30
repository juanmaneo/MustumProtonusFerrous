//! Edge cases around the source-derived `gdi.exe16` behavior.

use super::*;

#[test]
fn mul_div16_rounding_and_sentinel_boundaries() {
    assert_eq!(mul_div16(1, 1, 2), 1);
    assert_eq!(mul_div16(-1, 1, 2), -1);
    assert_eq!(mul_div16(i16::MAX, 1, 1), i16::MAX);
    assert_eq!(mul_div16(-i16::MAX, 1, 1), -i16::MAX);
    assert_eq!(mul_div16(i16::MIN, 1, 1), i16::MIN);
    assert_eq!(mul_div16(1, 1, i16::MIN), 0);
}

#[test]
fn packed_words_preserve_signed_word_bits() {
    assert_eq!(pack_words(0x1234, -2), 0xfffe_1234);
    assert_eq!(
        unpack_words(0x8000_7fff),
        Pair16 {
            x: i16::MAX,
            y: i16::MIN
        }
    );
    assert_eq!(
        unpack_words(pack_words(i16::MIN, i16::MAX)),
        Pair16 {
            x: i16::MIN,
            y: i16::MAX
        }
    );
}

#[test]
fn win16_and_win32_geometry_conversions_keep_source_width_semantics() {
    let pair = Pair16 {
        x: i16::MIN,
        y: i16::MAX,
    };
    assert_eq!(
        Pair32::from(pair),
        Pair32 {
            x: -32768,
            y: 32767
        }
    );
    assert_eq!(
        Pair16::from(Pair32 {
            x: 65_535,
            y: -65_537
        }),
        Pair16 { x: -1, y: -1 }
    );

    let rect = Rect16 {
        left: -1,
        top: 2,
        right: 3,
        bottom: i16::MIN,
    };
    assert_eq!(
        Rect32::from(rect),
        Rect32 {
            left: -1,
            top: 2,
            right: 3,
            bottom: -32768
        }
    );
    assert_eq!(
        Rect16::from(Rect32 {
            left: 65_535,
            top: -65_537,
            right: 4,
            bottom: -5
        }),
        Rect16 {
            left: -1,
            top: -1,
            right: 4,
            bottom: -5
        }
    );
    assert_eq!(
        Rect16::from(Rect32 {
            left: i32::MIN,
            top: i32::MAX,
            right: -32_769,
            bottom: 32_768,
        }),
        Rect16 {
            left: 0,
            top: -1,
            right: i16::MAX,
            bottom: i16::MIN,
        }
    );
}

#[test]
fn text_metric_character_values_saturate_at_byte_max() {
    assert_eq!(narrow_metric_char(0), 0);
    assert_eq!(narrow_metric_char(255), 255);
    assert_eq!(narrow_metric_char(256), 255);
    assert_eq!(narrow_metric_char(u16::MAX), 255);
}

#[test]
fn fixed_compatibility_exports_keep_their_source_results() {
    assert_eq!(set_dc_org16(), 0);
    assert_eq!(gdi_free_resources16(), 90);
    assert_eq!(gdi_signal_proc(), 0);
    assert!(!set_solid_brush16());
    death16(u16::MAX);
    resurrection16(u16::MAX, [u16::MAX; 6]);
}

#[test]
fn stub_helper_preserves_names_and_header_constants() {
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
    assert_eq!(EXCEPTION_NONCONTINUABLE, 1);
    assert_eq!(
        wine_spec_unimplemented_stub("module", "function"),
        StubException {
            code: EXCEPTION_WINE_STUB,
            flags: EXCEPTION_NONCONTINUABLE,
            number_parameters: 2,
            module: "module",
            function: "function",
        }
    );
    assert_eq!(MODULE_FILE_NAME, "gdi.exe16");
}
