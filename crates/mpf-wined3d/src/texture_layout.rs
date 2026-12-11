//! Checked, CPU-only subset of Wine 11.22's format pitch and size arithmetic.
//!
//! The oracle is `dlls/wined3d/utils.c`: `formats`, `typed_formats`,
//! `format_block_info`, `format_plane_info`, `apply_format_fixups()`,
//! `wined3d_format_calculate_pitch()` and `wined3d_format_calculate_size()`.
//! See the crate README for source evidence and intentional differences on
//! invalid or overflowing input.
// Copyright 2002-2004 Jason Edmeades
// Copyright 2003-2004 Raphael Junqueira
// Copyright 2004 Christian Costa
// Copyright 2005 Oliver Stieber
// Copyright 2006-2008 Henri Verbeet
// Copyright 2007-2008 Stefan Dösinger for CodeWeavers
// Copyright 2009-2010 Henri Verbeet for CodeWeavers

use std::fmt;

/// Formats supported by [`calculate_texture_layout`], not a GPU capability list.
///
/// These names correspond to Wine's `WINED3DFMT_*` names, without exposing its
/// numeric format IDs. Legacy height-scaled NV12/YV12 and two-plane NV12 are
/// distinct storage models, not a runtime adapter/backend selection. Unknown
/// and vendor-specific broken-pitch formats are deliberately not represented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextureFormat {
    /// `WINED3DFMT_R8_UNORM`: one byte per texel.
    R8Unorm,
    /// `WINED3DFMT_B5G6R5_UNORM`: two bytes per texel.
    B5G6R5Unorm,
    /// `WINED3DFMT_B8G8R8_UNORM`: three bytes per texel.
    B8G8R8Unorm,
    /// `WINED3DFMT_B8G8R8A8_UNORM`: four bytes per texel.
    B8G8R8A8Unorm,
    /// `WINED3DFMT_R16G16B16A16_FLOAT`: eight bytes per texel.
    R16G16B16A16Float,
    /// `WINED3DFMT_R32G32B32A32_FLOAT`: sixteen bytes per texel.
    R32G32B32A32Float,
    /// `WINED3DFMT_D24_UNORM_S8_UINT`: four bytes per texel.
    D24UnormS8Uint,
    /// `WINED3DFMT_BC1_UNORM`: eight bytes per 4-by-4 block.
    Bc1Unorm,
    /// `WINED3DFMT_BC2_UNORM`: sixteen bytes per 4-by-4 block.
    Bc2Unorm,
    /// `WINED3DFMT_BC3_UNORM`: sixteen bytes per 4-by-4 block.
    Bc3Unorm,
    /// `WINED3DFMT_BC4_UNORM`: eight bytes per 4-by-4 block.
    Bc4Unorm,
    /// `WINED3DFMT_BC5_UNORM`: sixteen bytes per 4-by-4 block.
    Bc5Unorm,
    /// `WINED3DFMT_YUY2`: four bytes per 2-by-1 packed pixel pair.
    Yuy2,
    /// `WINED3DFMT_UYVY`: four bytes per 2-by-1 packed pixel pair.
    Uyvy,
    /// `WINED3DFMT_NV12` with Wine's GL height-scale fixup: byte rows, 3/2 slice scaling.
    Nv12,
    /// `WINED3DFMT_YV12` with Wine's GL height-scale fixup: byte rows, 3/2 slice scaling.
    Yv12,
    /// `WINED3DFMT_NV12_PLANAR`: byte luma rows and 2-by-2 subsampled interleaved UV.
    ///
    /// Slice pitch covers luma only; size includes UV and ignores depth, as in Wine.
    Nv12Planar,
}

impl TextureFormat {
    fn block_layout(self) -> (u32, u32, u32) {
        match self {
            Self::R8Unorm | Self::Nv12 | Self::Yv12 | Self::Nv12Planar => (1, 1, 1),
            Self::B5G6R5Unorm => (1, 1, 2),
            Self::B8G8R8Unorm => (1, 1, 3),
            Self::B8G8R8A8Unorm | Self::D24UnormS8Uint => (1, 1, 4),
            Self::R16G16B16A16Float => (1, 1, 8),
            Self::R32G32B32A32Float => (1, 1, 16),
            Self::Bc1Unorm | Self::Bc4Unorm => (4, 4, 8),
            Self::Bc2Unorm | Self::Bc3Unorm | Self::Bc5Unorm => (4, 4, 16),
            Self::Yuy2 | Self::Uyvy => (2, 1, 4),
        }
    }
}

/// Byte pitches and total byte size of one mip level, without allocating it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureLayout {
    /// Aligned bytes per block row, texel row, or YUV luma row.
    pub row_pitch: u32,
    /// Wine's slice pitch, including row padding and any legacy height scaling.
    ///
    /// For [`TextureFormat::Nv12Planar`] this covers only luma, not a whole
    /// plane set, and must not be used as a whole-image depth stride.
    pub slice_pitch: u32,
    /// Wine's byte size; excludes other mip levels, layers and samples.
    ///
    /// Usually `slice_pitch * depth`. For [`TextureFormat::Nv12Planar`] this
    /// is luma plus chroma bytes, independent of depth (including zero depth).
    pub size: u32,
}

/// Invalid alignment or a layout quantity outside Wine's 32-bit byte range.
///
/// Errors are reported in alignment, row, slice, then total-size order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LayoutError {
    /// Row alignment must be a nonzero power of two, in bytes.
    InvalidAlignment {
        /// Rejected alignment supplied by the caller.
        alignment: u32,
    },
    /// The row's data bytes or aligned row pitch exceed `u32::MAX`.
    RowPitchOverflow,
    /// The row pitch times block rows, or its height-scaled result, exceeds `u32::MAX`.
    SlicePitchOverflow,
    /// The depth-multiplied size or planar luma-plus-chroma size exceeds `u32::MAX`.
    SizeOverflow,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAlignment { alignment } => write!(
                formatter,
                "row alignment {alignment} is not a nonzero power of two"
            ),
            Self::RowPitchOverflow => formatter.write_str("texture row pitch exceeds u32::MAX"),
            Self::SlicePitchOverflow => formatter.write_str("texture slice pitch exceeds u32::MAX"),
            Self::SizeOverflow => formatter.write_str("texture size exceeds u32::MAX"),
        }
    }
}

impl std::error::Error for LayoutError {}

/// Calculates Wine-style aligned row/slice pitches and size for one mip level.
///
/// Width and height are in texels; depth is the number of slices. Partial blocks
/// are rounded up independently in both dimensions, then each block row is
/// padded to `alignment` bytes. Linear formats use 1-by-1 blocks.
///
/// [`TextureFormat::Nv12`] and [`TextureFormat::Yv12`] select Wine's legacy
/// height-scaled model: `slice_pitch = floor(row_pitch * height * 3 / 2)`, then
/// `size = slice_pitch * depth`. [`TextureFormat::Nv12Planar`] instead reports
/// `slice_pitch = row_pitch * height` (luma only) and `size = slice_pitch +
/// floor(slice_pitch / 2)` for both planes. Its size ignores depth, even zero.
/// These are the source functions' storage formulas, not independently rounded
/// chroma-plane extents; odd dimensions truncate the byte counts as in Wine.
///
/// No minimum of one block is imposed on a zero dimension: zero width gives
/// zero pitches, zero height gives zero slice pitch, and zero depth gives zero
/// size except for planar NV12. Earlier quantities are still calculated and
/// checked even when a later dimension is zero.
///
/// This is storage arithmetic only: it does not validate resource creation,
/// format availability, legal YUV dimensions, or device limits, and does not
/// implement rendering, allocation, tiling, mip chains, arrays or multisampling.
///
/// # Errors
///
/// Returns [`LayoutError::InvalidAlignment`] for zero or non-power-of-two byte
/// alignment. Returns the corresponding overflow error if the mathematical row
/// pitch, slice pitch or total size cannot fit in `u32`, checked in that order
/// after alignment. Unlike Wine's unsigned C arithmetic, operations do not wrap.
/// The fixed 3/2 height scale and 2-by-2 planar subsampling use `L + L / 2`
/// rather than overflowing intermediate products: representable results are
/// accepted even when Wine's multiply-before-divide or rounding would wrap.
pub fn calculate_texture_layout(
    format: TextureFormat,
    alignment: u32,
    width: u32,
    height: u32,
    depth: u32,
) -> Result<TextureLayout, LayoutError> {
    if !alignment.is_power_of_two() {
        return Err(LayoutError::InvalidAlignment { alignment });
    }

    let (block_width, block_height, block_byte_count) = format.block_layout();
    let block_columns = width.div_ceil(block_width);
    let block_rows = height.div_ceil(block_height);
    let row_bytes = block_columns
        .checked_mul(block_byte_count)
        .ok_or(LayoutError::RowPitchOverflow)?;
    let alignment_mask = alignment - 1;
    // Check before masking so Wine's unsigned rounding addition cannot wrap
    // a large row into an apparently valid small allocation.
    let padded_row_bytes = row_bytes
        .checked_add(alignment_mask)
        .ok_or(LayoutError::RowPitchOverflow)?;
    let row_pitch = padded_row_bytes & !alignment_mask;
    let base_slice_pitch = row_pitch
        .checked_mul(block_rows)
        .ok_or(LayoutError::SlicePitchOverflow)?;
    let slice_pitch = if matches!(format, TextureFormat::Nv12 | TextureFormat::Yv12) {
        // The verified height scale is 3/2. Preserve byte-level truncation
        // without requiring Wine's intermediate 3 * L to fit in u32.
        base_slice_pitch
            .checked_add(base_slice_pitch / 2)
            .ok_or(LayoutError::SlicePitchOverflow)?
    } else {
        base_slice_pitch
    };
    let size = if format == TextureFormat::Nv12Planar {
        // format_plane_info has uv_width = uv_height = 2, so Wine's
        // row * h + row * 2 / 2 * h / 2 is L + L / 2 without wrapping.
        // Its planar branch deliberately does not multiply by depth.
        slice_pitch
            .checked_add(slice_pitch / 2)
            .ok_or(LayoutError::SizeOverflow)?
    } else {
        slice_pitch
            .checked_mul(depth)
            .ok_or(LayoutError::SizeOverflow)?
    };

    Ok(TextureLayout {
        row_pitch,
        slice_pitch,
        size,
    })
}
