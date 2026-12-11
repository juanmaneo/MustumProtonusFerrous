# mpf-comctl32

Portable comctl32 array and string helpers, export metadata, stub exception records,
and a resource-free image-list metadata model. The existing array/string APIs use
allocation callbacks; `ImageListMetadata` performs no allocation.

## Image-list count, growth, removal, rectangle, and overlay metadata

`ImageListMetadata::new(width, height, initial)` creates an empty positive-size DIB
image list with `min(initial, 65535) + 1` reserved slots. Initial reservation never
creates live images. `icon_size()`, `image_count()`, and `capacity()` expose the
logical state.

`set_image_count(count)` updates the live count and **replaces** capacity with
`count + 1`, including when shrinking, clearing, or setting the same live count.
It does not round to a grow increment or retain previous reservation.

`ImageListMetadata::with_growth(width, height, initial, grow)` also normalizes
`grow` as `ImageListImpl_Initialize` does: `max(grow, 1) + 3`, rounded down to a
multiple of four, truncated to a `WORD`, then limited to 256. The order is observable:
`65533` becomes `0`, not `256`. `new` uses grow four. `grow_increment()` exposes the
result; rounding that overflows `INT` is rejected rather than wrapped.

`set_icon_size(width, height)` follows `ImageList_SetIconSize`: it stores the new size,
removes every live image, and restores `cMaxImage = cInitial + 1` from construction,
so a previously grown or count-changed capacity is discarded. The grow increment is kept.
Nonpositive dimensions are rejected, which Wine's function does not check; the rejection
leaves the list unchanged. Tests are in `tests/imagelist_icon_size.rs`.

`add_images(count)` models the metadata of `ImageList_Add` (the caller supplies the
whole-image count) and of an appending `ImageList_ReplaceIcon`. Following
`IMAGELIST_InternalExpandBitmaps`, when `image_count + count >= capacity`, capacity
becomes `capacity + max(count, grow) + 1`. It returns the previous live count; a
rejected growth beyond `INT_MAX` leaves metadata unchanged.

`remove(index)` follows `ImageList_Remove`: a live index drops one image and keeps
capacity; `-1` calls `clear()`, which does nothing to an empty list and otherwise
resets the count to zero and capacity to `grow_increment()`; any other index fails.

`image_rect(index)` only accepts live images. It computes half-open signed 32-bit
rectangles in Wine's four-column bitmap layout:

- `left = (index % 4) * width`, `top = (index / 4) * height`;
- `right = left + width`, `bottom = top + height`.

`set_overlay_image(image_index, overlay_index)` models `ImageList_SetOverlayImage`'s
metadata: slots are one-based `1..=15`, and image index `-1` clears a slot. Wine accepts
image indices `0..=image_count` inclusive, even though the boundary index is not a live
image. `overlay_index(image_index)` models the IImageList2 `GetOverlayImage` query: it
returns the lowest one-based slot assigned to that image, or an error if none is assigned.
The query accepts image indices `0..=image_count` too. Count resizing and single-image
removal keep slot assignments; `set_icon_size` and removing all images from a nonempty
list reset them. Clearing an already-empty list leaves them unchanged.

Failures use `ImageListMetadataError`, implementing `std::error::Error`:
nonpositive dimensions, a count whose extra slot exceeds `INT_MAX`, grow rounding or
automatic growth exceeding `INT_MAX`, an invalid operation-specific image index or overlay
slot, a query for an unassigned overlay image, or coordinate overflow. Rejected changes
leave all metadata intact.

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
- `ImageList_SetOverlayImage`: only overlay slots 1 through `MAX_OVERLAYIMAGE` are
  accepted; target `-1` clears the slot, and the `iImage > cCurImage` check makes the
  live-count boundary inclusive. `ImageListImpl_GetOverlayImage` accepts that same
  boundary, scans all 15 slots in order, and returns the first match as a one-based slot.
- `ImageListImpl_Initialize`, `ImageList_SetIconSize`, and `ImageList_Remove(-1)` initialize
  or reset all 15 overlay mappings to `-1`. Explicit image-count changes and single-image
  removal do not update those mappings.

Upstream test evidence:
[`dlls/comctl32/tests/imagelist.c`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/comctl32/tests/imagelist.c)

- `test_imagecount`, lines 570-593: the live-count sequence `3 -> 1 -> 0`.
- `test_imagelist_storage`, lines 1286-1288: initial reservation four produces
  zero live images and five reserved slots. Lines 1399-1404 assert live/capacity
  pairs `(22, 23)`, `(0, 1)`, `(42, 43)` after explicit count changes.
- `test_imagelist_storage`: bulk additions reach `(9, 15)` and `(18, 25)`;
  appending three icons with grow 99 reaches capacity 104, then clearing resets it to 100.
- `test_create_destroy`, lines 2213-2227: zero/negative DIB dimensions fail.
  Lines 2269-2279 exercise a very large initial reservation (`0xc0c0c0`).

Growth, removal, and clearing follow `ImageListImpl_Initialize`,
`IMAGELIST_InternalExpandBitmaps`, `ImageList_Add`, `ImageList_ReplaceIcon`, and
`ImageList_Remove` in the same file.

The public integration tests in `tests/imagelist_metadata.rs` reproduce the upstream
metadata cases. Exact four-column rectangles, reservation truncation boundaries,
unchanged-count resizing, grow normalization, append growth, removal, arithmetic limits,
and overlay-index boundaries are derived from the cited production code; they are not
claimed as upstream test vectors. Overflow errors are deliberate safe-Rust boundaries,
not claims about Wine's overflow behavior.

### Limitations

This is a metadata component, not an implementation of the OS-backed `ImageList_*`
exports. Overlay slot-to-image-index mappings are modeled, but they do not establish that
an image has backing pixels: Wine accepts the current live-count boundary, and count
changes can leave mappings temporarily out of query range. There are no bitmap pixels,
handles, GDI operations/failures, masks, flags, overlay compositing, per-image flags, or
serialization.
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
cargo test -p mpf-comctl32 --test imagelist_icon_size
cargo test -p mpf-comctl32
cargo clippy -p mpf-comctl32 --all-targets -- -D warnings
```

Format only the changed Rust files with `rustfmt --edition 2021`; use
`--config skip_children=true` on `src/lib.rs` to avoid formatting existing modules.
