# mpf-user32

Headless user32 subset: window classes and live window records, desktop and
client rectangles, coordinate mapping, rectangle operations, and basic metrics.

## Coordinate mapping

`map_window_points(source, destination, &mut points)` translates between the
stored client origins of live windows. NULL (`0`) and the desktop handle denote
screen coordinates. Mapping does not clip points or normalize two-point
rectangles. An empty slice still validates handles and computes the offset.

The result is `Result<i32, CoordinateError>`. Success contains the Win32 packed
displacement (low 16 bits of x, then low 16 bits of y), while points receive the
full wrapping 32-bit displacement. `Ok(0)` therefore does not imply failure or
even an unchanged point. Invalid or destroyed nonzero handles return
`InvalidWindowHandle`, source first, without changing any points;
`raw_os_error()` gives `ERROR_INVALID_WINDOW_HANDLE` (1400). This typed Rust
interface does not maintain a Win32 last-error slot.

The implementation uses the existing top-level headless geometry: client and
window origins coincide. Parent hierarchies, non-client frames, mirrored layouts,
and DPI scaling are not currently represented by the creation API and are not
emulated by this mapping function.

### Wine 11.22 oracle

Only targeted raw upstream files were consulted; no local Wine tree is needed.

- [`dlls/user32/win.c:730-737`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/user32/win.c):
  `MapWindowPoints` delegates to win32u.
- [`dlls/win32u/window.c:3475-3582`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/win32u/window.c):
  `get_windows_offset` validates source before destination, treats NULL/desktop
  as screen space, and subtracts the destination client origin.
- [`dlls/win32u/window.c:3659-3680`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/win32u/window.c):
  `map_window_points` validates before touching points, applies the displacement
  to every point, and returns `MAKELONG(LOWORD(x), LOWORD(y))` even for zero points.
  Swapping two x coordinates is restricted to mirrored mappings, which the
  current headless API cannot create.
- [`dlls/user32/tests/win.c:10776-10918`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/user32/tests/win.c):
  `test_map_points` covers zero-count displacement queries, destroyed handles,
  unchanged points on error, successful zero offsets, identity mappings, and
  forward/reverse client-screen translation.

### Validation

Public integration cases live in `tests/coordinates.rs`. Run from the workspace
root:

```sh
cargo test -p mpf-user32 --test coordinates
cargo test -p mpf-user32
```

For formatting without building or touching other crates:

```sh
rustfmt --edition 2021 --config skip_children=true --check crates/mpf-user32/src/lib.rs crates/mpf-user32/src/coordinates.rs crates/mpf-user32/tests/coordinates.rs
```
