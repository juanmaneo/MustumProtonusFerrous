# mpf-win32u

A partial, safe Rust implementation of deterministic Wine `win32u` helpers:
affine and rounded point transforms, gamma-ramp validation, and rectangular-region geometry.
This is not a complete `win32u` DLL port.

## Rectangular-region API

`Rect` stores raw signed 32-bit edges. `RectRegion` represents either an empty
region or one normalized rectangle, without allocation or a GDI handle.

- `RectRegion::new` and `set_rect` reorder reversed edges independently on each
  axis. Zero width or height becomes an empty region with all-zero bounds.
- `bounds`, `is_empty`, and equality expose the geometry of `GetRgnBox`,
  `NULLREGION` / `SIMPLEREGION`, and `EqualRgn` for this subset.
- `contains_point` includes left/top and excludes right/bottom edges.
- `intersects_rect` normalizes query edges and tests partial overlap. Wine does
  **not** reject degenerate query rectangles up front: zero-width/height queries
  strictly inside a nonempty region can match, while a query lying only on an
  outer boundary does not. Constructing a region from such a query still makes
  an empty region.
- `intersection` implements the single-rectangle subset of `CombineRgn(AND)`.
  Disjoint and touching-only intersections become canonical empty regions.
- `try_offset` moves all four edges atomically. Any unrepresentable edge returns
  `RegionError::CoordinateOverflow` without mutation. Empty regions accept any
  offsets and keep zero bounds.

All `i32` input edges are supported; no 27-bit restriction is imposed by this
source subset. Translation agrees with Wine only when all resulting edges fit
in `i32`; Wine's unchecked signed-overflow behavior is deliberately not emulated.
The typed arithmetic error implements `std::error::Error` directly, keeping this
crate dependency-free.

## Complex-region API

`Region` stores canonical y/x-banded rectangles and provides union, intersection,
difference, XOR, bounds, point and rectangle queries, and atomic checked offsets.
`Region::new` normalizes its rectangle like `SetRectRgn`; `Region::from_rects`
discards reversed or empty rectangles like the untransformed `ExtCreateRegion`
path and does not parse `RGNDATA`. Allocation uses normal `Vec` behavior.

There is no handle validation/allocation, last-error state, syscall ABI, device
context, clipping state, polygon, ellipse, rounded-rectangle rasterization, or
serialized `RGNDATA` support here.

## Window-to-viewport transform

`WindowViewport::to_xform` ports `construct_window_to_viewport()` from
`dlls/win32u/dc.c` at Wine 11.22 (page-to-device mapping, `GetTransform` 0x304).
It applies the `LAYOUT_RTL` X mirror (in `f32`, as Wine mirrors the stored
`eDx`) and returns `None` for a zero window extent, where Wine would divide by
zero. Coefficients are computed in `f64` and stored as `f32`. This is not
`DC_UpdateXforms`: world transform, DC state, and syscalls are not implemented.

## Point transformation

`Xform::transform_point` and `Xform::transform_points` transform integer
`Point` values in either `TransformMode::LpToDp` or `TransformMode::DpToLp`.
These operate directly on an `Xform`, including one produced by
`WindowViewport::to_xform()`. Wine 11.22's `NtGdiTransformPoints` applies the
forward matrix for LP-to-DP and the stored inverse for DP-to-LP. It evaluates
the affine coordinates in `double` and rounds each with
`GDI_ROUND(value) = floor(value + 0.5)`, including negative half values rounding
toward positive infinity. A singular inverse, non-finite result, or result that
cannot be represented as `i32` returns `None`; the last two are deliberate safe
Rust handling for cases where Wine's C float-to-integer conversion is undefined.

## Source evidence

Oracle: [`wine-11.22/dlls/win32u/region.c`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/win32u/region.c),
discovered through the GitHub directory API at the pinned tag. The API reports
Git blob SHA `35ef4a22256596b13213b81b3283a7fbd547d256`.

| Rust behavior | Wine source evidence (1-based lines) |
| --- | --- |
| Strict rectangle overlap | `overlapping`, 119-123 |
| Canonical empty bounds; half-open points | `empty_region`, 161-165; `is_in_rect`, 167-170 |
| Translation; no movement of empty bounds | `REGION_OffsetRegion`, 492-517; `NtGdiOffsetRgn`, 537 onward |
| Bounds retrieval | `NtGdiGetRgnBox`, immediately following `NtGdiOffsetRgn` |
| Rectangle construction and normalization | `NtGdiCreateRectRgn`, immediately before `NtGdiSetRectRgn`; `NtGdiSetRectRgn`, 643-667 |
| Normalized and degenerate rectangle queries | `NtGdiRectInRegion`, 997-1033 |
| Equality, including all empty regions | `NtGdiEqualRgn`, 1047-1083 |
| Rectangle intersection | `REGION_IntersectO`, 1806-1849; `REGION_IntersectRegion`, 1854-1873 |
| Complex bands and Boolean operations | `REGION_Coalesce`, `REGION_RegionOp`, `REGION_UnionRegion`, `REGION_SubtractRegion`, `REGION_XorRegion` |
| Raw rectangle filtering | `NtGdiExtCreateRegion`, untransformed path |
| Forward and inverse point transforms | [`NtGdiTransformPoints`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/win32u/mapping.c) |
| Point rounding by `floor(value + 0.5)` | [`GDI_ROUND`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/win32u/ntgdi_private.h) |

`tests/rect_regions.rs` contains public integration tests derived from these
source branches, including positive cases, every translation overflow exit,
atomicity, reversed/degenerate edges, edge contact, and signed-coordinate limits.
`tests/regions.rs` exercises `Region` through the public API.
`tests/window_viewport.rs` covers the mapping transform above, and
`tests/transform_points.rs` covers affine point transformation, both modes,
rounding, and safe-range behavior. These are source-derived expectations, not
results from executing a Wine DLL.

## Narrow validation

Run from the workspace root:

```sh
cargo test -p mpf-win32u --test rect_regions --test regions --test window_viewport
```

The focused test target uses the workspace's existing target directory.
