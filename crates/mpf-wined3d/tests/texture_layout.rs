//! Public regressions derived from Wine 11.22 `dlls/wined3d/utils.c`.
//! Literal fixtures cover `formats`, `typed_formats`, `format_block_info`, and
//! the ordinary branches of `wined3d_format_calculate_pitch/size` (4424-4471).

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
