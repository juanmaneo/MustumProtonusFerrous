//! Public regressions derived from Wine 11.22 `dlls/wined3d/utils.c`.
//! Literal fixtures cover `formats`, `typed_formats`, `format_block_info`,
//! `format_plane_info`, the legacy 3/2 height-scale fixups (3482-3492), and
//! `wined3d_format_calculate_pitch/size` (4424-4471). Boundary cases explicitly
//! exercise the checked API's documented differences from C wrapping.

use mpf_wined3d::{LayoutError, TextureFormat, TextureLayout, calculate_texture_layout};

fn assert_layout(format: TextureFormat, alignment: u32, extent: [u32; 3], expected: [u32; 3]) {
    let actual = calculate_texture_layout(format, alignment, extent[0], extent[1], extent[2]);
    assert_eq!(
        actual,
        Ok(TextureLayout {
            row_pitch: expected[0],
            slice_pitch: expected[1],
            size: expected[2],
        }),
        "{format:?}, alignment {alignment}, extent {extent:?} must have the source-derived layout"
    );
}

#[test]
fn wine_linear_byte_counts_include_typed_and_depth_formats() {
    for (format, expected) in [
        (TextureFormat::R8Unorm, [8, 24, 48]),
        (TextureFormat::B5G6R5Unorm, [12, 36, 72]),
        (TextureFormat::B8G8R8Unorm, [16, 48, 96]),
        (TextureFormat::B8G8R8A8Unorm, [20, 60, 120]),
        (TextureFormat::D24UnormS8Uint, [20, 60, 120]),
        (TextureFormat::R16G16B16A16Float, [40, 120, 240]),
        (TextureFormat::R32G32B32A32Float, [80, 240, 480]),
    ] {
        assert_layout(format, 4, [5, 3, 2], expected);
    }
}

#[test]
fn wine_bc_block_sizes_round_both_dimensions_up() {
    for (format, expected) in [
        (TextureFormat::Bc1Unorm, [16, 32, 96]),
        (TextureFormat::Bc2Unorm, [32, 64, 192]),
        (TextureFormat::Bc3Unorm, [32, 64, 192]),
    ] {
        assert_layout(format, 4, [5, 5, 3], expected);
    }
}

#[test]
fn wine_bc4_and_bc5_block_sizes_cover_partial_blocks_padding_and_depth() {
    for (format, expected) in [
        (TextureFormat::Bc4Unorm, [16, 32, 96]),
        (TextureFormat::Bc5Unorm, [32, 64, 192]),
    ] {
        assert_layout(format, 4, [5, 5, 3], expected);
    }

    for (extent, expected) in [
        ([1, 1, 1], [8, 8, 8]),
        ([4, 4, 1], [8, 8, 8]),
        ([5, 4, 1], [16, 16, 16]),
        ([4, 5, 1], [8, 16, 16]),
        ([9, 9, 2], [24, 72, 144]),
    ] {
        assert_layout(TextureFormat::Bc4Unorm, 1, extent, expected);
    }
    for (extent, expected) in [
        ([1, 1, 1], [16, 16, 16]),
        ([4, 4, 1], [16, 16, 16]),
        ([5, 4, 1], [32, 32, 32]),
        ([4, 5, 1], [16, 32, 32]),
        ([9, 9, 2], [48, 144, 288]),
    ] {
        assert_layout(TextureFormat::Bc5Unorm, 1, extent, expected);
    }

    assert_layout(TextureFormat::Bc4Unorm, 32, [5, 5, 3], [32, 64, 192]);
    assert_layout(TextureFormat::Bc5Unorm, 32, [5, 5, 3], [32, 64, 192]);
}

#[test]
fn bc4_and_bc5_layouts_retain_checked_u32_overflow_errors() {
    for (format, width) in [
        (TextureFormat::Bc4Unorm, 2_147_483_645),
        (TextureFormat::Bc5Unorm, 1_073_741_821),
    ] {
        assert_eq!(
            calculate_texture_layout(format, 1, width, 1, 1),
            Err(LayoutError::RowPitchOverflow),
            "{format:?} row payload overflow must not wrap"
        );
    }

    for format in [TextureFormat::Bc4Unorm, TextureFormat::Bc5Unorm] {
        assert_eq!(
            calculate_texture_layout(format, 1, 4, 2_147_483_645, 1),
            Err(LayoutError::SlicePitchOverflow),
            "{format:?} rounded block rows must be checked"
        );
    }

    assert_eq!(
        calculate_texture_layout(TextureFormat::Bc4Unorm, 1, 4, 4, 536_870_912),
        Err(LayoutError::SizeOverflow),
        "BC4 depth multiplication must be checked"
    );
    assert_eq!(
        calculate_texture_layout(TextureFormat::Bc5Unorm, 1, 4, 4, 268_435_456),
        Err(LayoutError::SizeOverflow),
        "BC5 depth multiplication must be checked"
    );
}

#[test]
fn bc_rows_count_blocks_instead_of_texels() {
    for (extent, expected) in [
        ([1, 1, 1], [8, 8, 8]),
        ([3, 3, 1], [8, 8, 8]),
        ([4, 4, 1], [8, 8, 8]),
        ([5, 4, 1], [16, 16, 16]),
        ([4, 5, 1], [8, 16, 16]),
        ([8, 8, 1], [16, 32, 32]),
        ([9, 9, 1], [24, 72, 72]),
        ([7, 2, 3], [16, 16, 48]),
        ([2, 7, 3], [8, 16, 48]),
    ] {
        assert_layout(TextureFormat::Bc1Unorm, 1, extent, expected);
    }
    assert_layout(TextureFormat::Bc2Unorm, 1, [1, 1, 1], [16, 16, 16]);
    assert_layout(TextureFormat::Bc3Unorm, 1, [1, 1, 1], [16, 16, 16]);
}

#[test]
fn packed_yuv_uses_pairs_not_compression_blocks_or_plain_two_byte_texels() {
    for format in [TextureFormat::Yuy2, TextureFormat::Uyvy] {
        assert_layout(format, 1, [1, 1, 1], [4, 4, 4]);
        assert_layout(format, 1, [2, 3, 1], [4, 12, 12]);
        assert_layout(format, 1, [3, 3, 1], [8, 24, 24]);
        assert_layout(format, 4, [5, 3, 2], [12, 36, 72]);
        assert_layout(format, 16, [5, 3, 2], [16, 48, 96]);
    }
}

#[test]
fn alignment_pads_each_row_before_slice_and_volume_multiplication() {
    assert_layout(TextureFormat::B8G8R8Unorm, 1, [3, 2, 3], [9, 18, 54]);
    assert_layout(TextureFormat::B8G8R8Unorm, 4, [3, 2, 3], [12, 24, 72]);
    assert_layout(TextureFormat::B8G8R8Unorm, 16, [3, 2, 3], [16, 32, 96]);
    assert_layout(TextureFormat::B8G8R8Unorm, 4, [4, 2, 3], [12, 24, 72]);
    assert_layout(TextureFormat::Bc1Unorm, 32, [5, 5, 3], [32, 64, 192]);
    assert_layout(TextureFormat::Bc3Unorm, 64, [5, 5, 3], [64, 128, 384]);
}

#[test]
fn zero_dimensions_preserve_earlier_pitches_without_a_minimum_block() {
    for (format, expected_row) in [
        (TextureFormat::R8Unorm, 8),
        (TextureFormat::Bc1Unorm, 16),
        (TextureFormat::Bc2Unorm, 32),
        (TextureFormat::Bc4Unorm, 16),
        (TextureFormat::Bc5Unorm, 32),
        (TextureFormat::Yuy2, 12),
    ] {
        assert_layout(format, 4, [0, 0, 0], [0, 0, 0]);
        assert_layout(format, 4, [0, 5, 2], [0, 0, 0]);
        assert_layout(format, 4, [5, 0, 2], [expected_row, 0, 0]);
    }
    assert_layout(TextureFormat::R8Unorm, 4, [5, 5, 0], [8, 40, 0]);
    assert_layout(TextureFormat::Bc1Unorm, 4, [5, 5, 0], [16, 32, 0]);
    assert_layout(TextureFormat::Bc3Unorm, 4, [5, 5, 0], [32, 64, 0]);
    assert_layout(TextureFormat::Uyvy, 4, [5, 5, 0], [12, 60, 0]);
}

#[test]
fn invalid_alignment_is_rejected_even_for_empty_or_overflowing_extents() {
    for alignment in [0, 3, 6, u32::MAX] {
        for extent in [[0, 0, 0], [1, 1, 1], [u32::MAX, u32::MAX, u32::MAX]] {
            assert_eq!(
                calculate_texture_layout(
                    TextureFormat::R32G32B32A32Float,
                    alignment,
                    extent[0],
                    extent[1],
                    extent[2],
                ),
                Err(LayoutError::InvalidAlignment { alignment }),
                "invalid alignment {alignment} must take precedence for extent {extent:?}"
            );
        }
    }
}

#[test]
fn every_power_of_two_alignment_is_accepted_without_a_gpu_specific_limit() {
    for shift in 0..32 {
        let alignment = 1_u32 << shift;
        assert_layout(
            TextureFormat::R8Unorm,
            alignment,
            [1, 1, 1],
            [alignment, alignment, alignment],
        );
    }
}

#[test]
fn row_data_and_alignment_overflows_are_reported_without_wrapping() {
    for (format, alignment, width) in [
        (TextureFormat::B8G8R8A8Unorm, 1, 1_073_741_824),
        (TextureFormat::Bc1Unorm, 1, 2_147_483_645),
        (TextureFormat::Bc2Unorm, 1, 1_073_741_821),
        (TextureFormat::Uyvy, 1, u32::MAX),
        (TextureFormat::R8Unorm, 2, u32::MAX),
        (TextureFormat::R8Unorm, 1_u32 << 31, 2_147_483_649),
    ] {
        assert_eq!(
            calculate_texture_layout(format, alignment, width, 1, 1),
            Err(LayoutError::RowPitchOverflow),
            "{format:?}, alignment {alignment}, width {width} must not wrap the row pitch"
        );
    }
}

#[test]
fn slice_overflow_includes_row_padding_and_rounded_block_rows() {
    for (format, alignment, extent) in [
        (TextureFormat::R8Unorm, 1, [65_536, 65_536, 1]),
        (TextureFormat::R8Unorm, 1_u32 << 31, [1, 2, 1]),
        (TextureFormat::Bc1Unorm, 1, [4, 2_147_483_645, 1]),
    ] {
        assert_eq!(
            calculate_texture_layout(format, alignment, extent[0], extent[1], extent[2]),
            Err(LayoutError::SlicePitchOverflow),
            "{format:?} with alignment {alignment} and extent {extent:?} must not wrap the slice pitch"
        );
    }
}

#[test]
fn volume_size_overflow_is_distinct_from_pitch_overflow() {
    assert_eq!(
        calculate_texture_layout(TextureFormat::R8Unorm, 1, 1, 2, 2_147_483_648),
        Err(LayoutError::SizeOverflow),
        "valid row and slice pitches must not permit an overflowing total size"
    );
    assert_eq!(
        calculate_texture_layout(TextureFormat::Bc1Unorm, 32, 5, 5, 67_108_864),
        Err(LayoutError::SizeOverflow),
        "total size must multiply the padded slice pitch, not just the block payload"
    );
}

#[test]
fn zero_later_dimensions_do_not_hide_earlier_pitch_overflow() {
    assert_eq!(
        calculate_texture_layout(TextureFormat::R8Unorm, 2, u32::MAX, 0, 0),
        Err(LayoutError::RowPitchOverflow),
        "zero height and depth must not hide an unrepresentable aligned row"
    );
    assert_eq!(
        calculate_texture_layout(TextureFormat::R8Unorm, 1, 65_536, 65_536, 0),
        Err(LayoutError::SlicePitchOverflow),
        "zero depth must not hide an unrepresentable slice"
    );
    assert_eq!(
        calculate_texture_layout(
            TextureFormat::B8G8R8A8Unorm,
            1,
            u32::MAX,
            u32::MAX,
            u32::MAX
        ),
        Err(LayoutError::RowPitchOverflow),
        "row overflow must take precedence over later overflows"
    );
}

#[test]
fn representable_u32_boundaries_do_not_fail_due_to_rounding_additions() {
    assert_layout(
        TextureFormat::R8Unorm,
        1,
        [u32::MAX, 1, 1],
        [u32::MAX, u32::MAX, u32::MAX],
    );
    assert_layout(
        TextureFormat::R8Unorm,
        4,
        [u32::MAX - 3, 1, 1],
        [u32::MAX - 3, u32::MAX - 3, u32::MAX - 3],
    );
    assert_layout(
        TextureFormat::R8Unorm,
        1,
        [1, u32::MAX, 1],
        [1, u32::MAX, u32::MAX],
    );
    assert_layout(
        TextureFormat::R8Unorm,
        1,
        [1, 1, u32::MAX],
        [1, 1, u32::MAX],
    );
    assert_layout(
        TextureFormat::Bc1Unorm,
        1,
        [2_147_483_644, 4, 1],
        [4_294_967_288, 4_294_967_288, 4_294_967_288],
    );
    assert_layout(TextureFormat::Bc1Unorm, 1, [0, u32::MAX, 1], [0, 0, 0]);
    assert_layout(
        TextureFormat::R8Unorm,
        1_u32 << 31,
        [1_u32 << 31, 1, 1],
        [1_u32 << 31, 1_u32 << 31, 1_u32 << 31],
    );
}

#[test]
fn wine_legacy_nv12_and_yv12_scale_slice_bytes_before_multiplying_depth() {
    for format in [TextureFormat::Nv12, TextureFormat::Yv12] {
        for (alignment, extent, expected) in [
            (1, [1, 1, 1], [1, 1, 1]),
            (1, [1, 2, 1], [1, 3, 3]),
            (1, [1, 3, 2], [1, 4, 8]),
            (1, [2, 2, 3], [2, 6, 18]),
            (1, [3, 2, 1], [3, 9, 9]),
            (1, [5, 3, 2], [5, 22, 44]),
            (1, [6, 4, 3], [6, 36, 108]),
            (4, [4, 4, 1], [4, 24, 24]),
            (4, [5, 3, 2], [8, 36, 72]),
            (16, [5, 3, 2], [16, 72, 144]),
            (1, [2, 2, 715_827_882], [2, 6, 4_294_967_292]),
        ] {
            assert_layout(format, alignment, extent, expected);
        }
    }
}

#[test]
fn wine_planar_nv12_has_luma_only_slice_pitch_and_byte_truncated_chroma_size() {
    // utils.c:4468 uses row * height + row * 2 / 2 * height / 2.
    // Odd widths/heights are not rounded to independent chroma extents.
    for (alignment, extent, expected) in [
        (1, [1, 1, 1], [1, 1, 1]),
        (1, [1, 2, 1], [1, 2, 3]),
        (1, [1, 3, 1], [1, 3, 4]),
        (1, [2, 2, 1], [2, 4, 6]),
        (1, [3, 2, 1], [3, 6, 9]),
        (1, [5, 3, 1], [5, 15, 22]),
        (1, [6, 4, 1], [6, 24, 36]),
        (4, [4, 4, 1], [4, 16, 24]),
        (4, [5, 3, 1], [8, 24, 36]),
        (16, [5, 3, 1], [16, 48, 72]),
    ] {
        assert_layout(TextureFormat::Nv12Planar, alignment, extent, expected);
    }
}

#[test]
fn wine_planar_size_ignores_depth_including_zero_and_maximum() {
    for depth in [0, 1, 2, u32::MAX] {
        assert_layout(TextureFormat::Nv12Planar, 4, [6, 4, depth], [8, 32, 48]);
        assert_layout(TextureFormat::Nv12Planar, 1, [5, 3, depth], [5, 15, 22]);
    }
}

#[test]
fn zero_yuv_dimensions_preserve_row_pitch_and_format_specific_depth_semantics() {
    for format in [
        TextureFormat::Nv12,
        TextureFormat::Yv12,
        TextureFormat::Nv12Planar,
    ] {
        assert_layout(format, 4, [0, 0, 0], [0, 0, 0]);
        assert_layout(format, 4, [0, 5, 2], [0, 0, 0]);
        assert_layout(format, 1, [0, u32::MAX, u32::MAX], [0, 0, 0]);
        assert_layout(format, 4, [5, 0, u32::MAX], [8, 0, 0]);
        assert_layout(format, 1, [u32::MAX, 0, 0], [u32::MAX, 0, 0]);
    }
    assert_layout(TextureFormat::Nv12, 4, [5, 5, 0], [8, 60, 0]);
    assert_layout(TextureFormat::Yv12, 4, [5, 5, 0], [8, 60, 0]);
    assert_layout(TextureFormat::Nv12Planar, 4, [5, 5, 0], [8, 40, 60]);
}

#[test]
fn yuv_alignment_and_base_pitch_errors_precede_scaling_or_planar_size_errors() {
    for format in [
        TextureFormat::Nv12,
        TextureFormat::Yv12,
        TextureFormat::Nv12Planar,
    ] {
        for alignment in [0, 3, 6, u32::MAX] {
            for extent in [[0, 0, 0], [u32::MAX, u32::MAX, u32::MAX]] {
                assert_eq!(
                    calculate_texture_layout(format, alignment, extent[0], extent[1], extent[2]),
                    Err(LayoutError::InvalidAlignment { alignment }),
                    "{format:?} must reject alignment {alignment} before processing {extent:?}"
                );
            }
        }
        assert_eq!(
            calculate_texture_layout(format, 2, u32::MAX, u32::MAX, 0),
            Err(LayoutError::RowPitchOverflow),
            "{format:?} row overflow must precede slice/size overflow even at zero depth"
        );
        assert_eq!(
            calculate_texture_layout(format, 2, u32::MAX, 0, 0),
            Err(LayoutError::RowPitchOverflow),
            "{format:?} zero height must not hide an overflowing aligned row"
        );
        assert_eq!(
            calculate_texture_layout(format, 1, 65_536, 65_536, 0),
            Err(LayoutError::SlicePitchOverflow),
            "{format:?} unscaled slice overflow must precede size overflow even at zero depth"
        );
    }
}

#[test]
fn height_scale_slice_overflow_is_distinct_from_legacy_volume_size_overflow() {
    for format in [TextureFormat::Nv12, TextureFormat::Yv12] {
        for depth in [0, 1, u32::MAX] {
            assert_eq!(
                calculate_texture_layout(format, 1, 1, 2_863_311_531, depth),
                Err(LayoutError::SlicePitchOverflow),
                "{format:?} scaled slice 4_294_967_296 must overflow before depth {depth}"
            );
        }
        assert_eq!(
            calculate_texture_layout(format, 1, 2, 2, 715_827_883),
            Err(LayoutError::SizeOverflow),
            "{format:?} valid slice pitch 6 must not permit total size 4_294_967_298"
        );
    }
}

#[test]
fn planar_luma_plus_chroma_overflow_is_a_size_error_even_at_zero_depth() {
    for depth in [0, 1, u32::MAX] {
        assert_eq!(
            calculate_texture_layout(TextureFormat::Nv12Planar, 1, 1, 2_863_311_531, depth),
            Err(LayoutError::SizeOverflow),
            "valid luma slice 2_863_311_531 plus chroma 1_431_655_765 must overflow size at depth {depth}"
        );
    }
}

#[test]
fn representable_yuv_results_do_not_require_wines_intermediate_products_to_fit() {
    // These are unwrapped results of the source formulas, not Wine C outputs.
    // With row = 2^31, Wine's legacy L * 3 / 2 wraps to 1_073_741_824;
    // its planar row * 2 wraps to zero, losing chroma from the final size.
    for format in [TextureFormat::Nv12, TextureFormat::Yv12] {
        assert_layout(
            format,
            1,
            [2_147_483_648, 1, 1],
            [2_147_483_648, 3_221_225_472, 3_221_225_472],
        );
        assert_layout(
            format,
            2_147_483_648,
            [1, 1, 1],
            [2_147_483_648, 3_221_225_472, 3_221_225_472],
        );
        assert_layout(
            format,
            1,
            [1, 2_863_311_530, 1],
            [1, 4_294_967_295, 4_294_967_295],
        );
        assert_layout(format, 1, [1, 2_863_311_530, 0], [1, 4_294_967_295, 0]);
    }
    assert_layout(
        TextureFormat::Nv12Planar,
        1,
        [2_147_483_648, 1, 1],
        [2_147_483_648, 2_147_483_648, 3_221_225_472],
    );
    assert_layout(
        TextureFormat::Nv12Planar,
        2_147_483_648,
        [1, 1, 1],
        [2_147_483_648, 2_147_483_648, 3_221_225_472],
    );
    assert_layout(
        TextureFormat::Nv12Planar,
        1,
        [1, 2_863_311_530, u32::MAX],
        [1, 2_863_311_530, 4_294_967_295],
    );
}

#[test]
fn layout_errors_have_public_diagnostics_and_no_underlying_io_error() {
    for (error, expected) in [
        (
            LayoutError::InvalidAlignment { alignment: 3 },
            "row alignment 3 is not a nonzero power of two",
        ),
        (
            LayoutError::RowPitchOverflow,
            "texture row pitch exceeds u32::MAX",
        ),
        (
            LayoutError::SlicePitchOverflow,
            "texture slice pitch exceeds u32::MAX",
        ),
        (LayoutError::SizeOverflow, "texture size exceeds u32::MAX"),
    ] {
        assert_eq!(
            error.to_string(),
            expected,
            "layout failures must expose a precise diagnostic"
        );
        assert!(
            std::error::Error::source(&error).is_none(),
            "arithmetic validation errors must not invent an underlying IO cause"
        );
    }
}
