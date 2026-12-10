# mpf-comctl32

Portable comctl32 array and string helpers, export metadata, stub exception records,
and a resource-free image-list metadata model. The existing array/string APIs use
allocation callbacks; `ImageListMetadata` performs no allocation.

## Image-list count and rectangle metadata

`ImageListMetadata::new(width, height, initial)` creates an empty positive-size DIB
image list with `min(initial, 65535) + 1` reserved slots. Initial reservation never
creates live images. `icon_size()`, `image_count()`, and `capacity()` expose the
logical state.

`set_image_count(count)` updates the live count and **replaces** capacity with
`count + 1`, including when shrinking, clearing, or setting the same live count.
It does not round to a grow increment or retain previous reservation.

`image_rect(index)` only accepts live images. It computes half-open signed 32-bit
rectangles in Wine's four-column bitmap layout:

- `left = (index % 4) * width`, `top = (index / 4) * height`;
- `right = left + width`, `bottom = top + height`.

Failures use `ImageListMetadataError`, implementing `std::error::Error`:
nonpositive dimensions, a count whose extra slot exceeds `INT_MAX`, an invalid
live index, or coordinate overflow. Rejected resizing leaves all metadata intact.

### Exact Wine 11.22 evidence

Only targeted files were read from the `wine-11.22` tag; no Wine checkout is required.

Production oracle:
[`dlls/comctl32/imagelist.c`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/comctl32/imagelist.c)

- Lines 144 and 156-160: `TILE_COUNT` is four and
  `imagelist_point_from_index` uses modulo/division for the tile origin.
- Lines 1815-1833: `ImageList_GetImageInfo` rejects negative/non-live indices and
  builds the image rectangle from that origin plus the image dimensions.
- Lines 2807-2870: `ImageList_SetImageCount` computes `nNewCount = iImageCount + 1`
  and assigns both `cMaxImage` and `cCurImage` after the resource operations.
- Lines 3654-3655: `ImageListImpl_Initialize` rejects negative dimensions and,
  except for DDB lists, zero dimensions.
- Lines 3666-3676: initial reservation is capped at `USHRT_MAX`, then `cMaxImage`
  is set to `initial + 1`. This constructor models the fresh, empty instance.

Upstream test evidence:
[`dlls/comctl32/tests/imagelist.c`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/comctl32/tests/imagelist.c)

- `test_imagecount`, lines 570-593: the live-count sequence `3 -> 1 -> 0`.
- `test_imagelist_storage`, lines 1286-1288: initial reservation four produces
  zero live images and five reserved slots. Lines 1399-1404 assert live/capacity
  pairs `(22, 23)`, `(0, 1)`, `(42, 43)` after explicit count changes.
- `test_create_destroy`, lines 2213-2227: zero/negative DIB dimensions fail.
  Lines 2269-2279 exercise a very large initial reservation (`0xc0c0c0`).

The public integration tests in `tests/imagelist_metadata.rs` reproduce these
metadata cases. Exact four-column rectangles, reservation truncation boundaries,
unchanged-count resizing, and arithmetic-limit cases are derived from the cited
production code; they are not claimed as upstream test vectors. Overflow errors
are deliberate safe-Rust boundaries, not claims about Wine's overflow behavior.

### Limitations

This is a metadata component, not an implementation of the OS-backed `ImageList_*`
exports. It has no bitmap pixels, handles, GDI operations/failures, masks, flags,
overlays, per-image flags, automatic growth, add/remove operations, or serialization.
It does not validate whether a backing bitmap could actually be allocated. Wine's
resource-copying and allocation-failure behavior is not simulated, and no allocator
callback or testing hook is added.

Only positive-size DIB geometry is modeled; Wine also supports zero-size DDB lists.
The unsigned initial reservation excludes Wine's negative initial-count inputs.
Explicit counts must be below `INT_MAX` to keep `count + 1` representable in Wine's
signed capacity field; rectangle arithmetic is checked rather than wrapped.

## Focused validation

Run from the workspace root:

```text
cargo test -p mpf-comctl32 --test imagelist_metadata
cargo test -p mpf-comctl32
cargo clippy -p mpf-comctl32 --all-targets -- -D warnings
```

Format only the changed Rust files with `rustfmt --edition 2021`; use
`--config skip_children=true` on `src/lib.rs` to avoid formatting existing modules.
