# mpf-wined3d

Bounded, CPU-only WineD3D configuration helpers and texture layout arithmetic.
This crate does not create adapters, allocate graphics resources, render, or
advertise graphics capabilities.

## Checked texture layouts

`calculate_texture_layout(format, alignment, width, height, depth)` returns
`Result<TextureLayout, LayoutError>` with 32-bit byte `row_pitch`, `slice_pitch`
and `size` for **one mip level**. This is an additive API; the existing renderer
and configuration helpers are unchanged. No dependencies are required.

Supported formats:

| `TextureFormat` | Texel/block dimensions | Bytes per texel/block |
| --- | --- | --- |
| `R8Unorm` | 1 x 1 | 1 |
| `B5G6R5Unorm` | 1 x 1 | 2 |
| `B8G8R8Unorm` | 1 x 1 | 3 |
| `B8G8R8A8Unorm`, `D24UnormS8Uint` | 1 x 1 | 4 |
| `R16G16B16A16Float` | 1 x 1 | 8 |
| `R32G32B32A32Float` | 1 x 1 | 16 |
| `Bc1Unorm`, `Bc4Unorm` | 4 x 4 | 8 |
| `Bc2Unorm`, `Bc3Unorm`, `Bc5Unorm` | 4 x 4 | 16 |
| `Yuy2`, `Uyvy` | 2 x 1 | 4 |
| `Nv12`, `Yv12`, `Nv12Planar` | 1 x 1 luma | 1 |

The algorithm rounds width/height up to whole blocks, aligns the row byte count
to a nonzero power of two, multiplies by block rows for the slice pitch, then by
depth for the size. For example, BC1 at 5 x 5 x 3 with alignment 32 has row pitch
32, slice pitch 64 and size 192 bytes. Small nonempty BC levels still occupy at
least one whole block. Packed YUV also rounds an odd width up to a pixel pair;
this is a storage calculation, not permission to create odd-width YUV textures.

`Nv12` and `Yv12` model Wine's conditional OpenGL 3/2 height-scale fixup:
with `L = row_pitch * height`, slice pitch is `L + L / 2` and size is
slice pitch times depth. `Nv12Planar` models the separate two-plane format:
slice pitch is luma `L`, while size is `L + L / 2` regardless of depth,
including zero. The planar slice pitch is not a whole-image depth stride.
Odd dimensions truncate bytes as in Wine's formulas rather than rounding up
chroma extents; these results must not be assumed sufficient for independently
rounded planes. These variants select formulas, not backend capabilities.

Zero dimensions are accepted without clamping them to one. Zero width gives
zero pitches/size, zero height preserves the row pitch but gives zero slice
pitch/size, and zero depth preserves both pitches but gives zero size except for
`Nv12Planar`. Validation is ordered: alignment, row pitch, slice pitch, total
size. Thus zero depth does not hide a row/slice overflow, nor does zero height
hide a row overflow.

### Wine source evidence

Targeted source, retrieved directly without a Wine checkout:

<https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/wined3d/utils.c>

SHA-256 of that file:
`1098d85ddcd9a6fc04a50816971304c5152212e50d2c36a7c339a54af70ed246`.

- `formats` and `typed_formats` supply linear byte counts, including inherited
  byte counts for typed formats. `init_format_base_info()` (lines 1943 onward)
  initializes their block dimensions to 1 x 1.
- `format_block_info` (lines 641-663) supplies BC1/BC4_UNORM's 4 x 4 /
  8-byte blocks, BC2/BC3/BC5_UNORM's 4 x 4 / 16-byte blocks and YUY2/UYVY's
  2 x 1 / 4-byte blocks. In particular, its BC4_UNORM and BC5_UNORM entries
  confirm the block layouts modeled by `Bc4Unorm` and `Bc5Unorm`.
- `format_plane_info` identifies NV12's two planes with 2 x 2 UV subsampling;
  `apply_format_fixups()` conditionally applies 3/2 height scaling to legacy
  NV12 and YV12 on OpenGL.
- `wined3d_format_calculate_pitch()` (lines 4424-4452) independently rounds up
  width and height to blocks, aligns each row with the power-of-two mask, then
  multiplies the aligned row pitch by the block-row count.
- `wined3d_format_calculate_size()` (lines 4454-4471) multiplies slice pitch by
  depth for ordinary and height-scaled formats; its planar branch instead adds
  luma and chroma bytes and ignores depth.

`tests/texture_layout.rs` exercises only the public API, using literal results
from these rules: every supported format (including BC4_UNORM and BC5_UNORM),
partial/full/tiny blocks, row padding,
multiple slices, zero dimensions, the 32-bit boundaries, every overflow stage,
invalid alignments, error precedence and typed error diagnostics. These are
source-derived regressions, not a claim that a Wine binary was executed.

### Limits and intentional safety differences

No arbitrary Wine/DXGI numeric IDs or unsupported-format fallback are exposed.
Unknown formats, ATI1N/ATI2N broken-pitch special cases and all unlisted
formats are outside this API. There is no per-plane
layout, mip-chain, array-layer, sample-count, GPU tiling, format conversion,
resource-creation validation or backend capability detection.

Wine's C functions assume valid alignment and use wrapping unsigned arithmetic.
This API rejects zero/non-power-of-two alignment and returns distinct typed
errors when the mathematical row pitch, slice pitch or size exceeds `u32::MAX`.
Checked row multiplication/alignment and overflow-free block division prevent
Wine's intermediate rounding additions from wrapping. Height scaling and
planar size calculations also avoid intermediate multiplication overflow, so
representable results can differ from Wine's wrapping arithmetic. The function
performs constant work and no allocation, regardless of dimensions.
Errors implement `std::error::Error` directly to keep the crate dependency-free.

## Focused validation

Run from the workspace root:

```sh
cargo test -p mpf-wined3d --test texture_layout
```

The focused target validates storage arithmetic without requiring a graphics driver.
