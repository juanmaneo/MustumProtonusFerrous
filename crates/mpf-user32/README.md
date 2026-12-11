# mpf-user32

Headless user32 subset: window classes and live window records, desktop, window,
and client rectangles, coordinate mapping, rectangle operations, and basic metrics.

## Window classes

`register_class`, `get_class_info`, `get_class_atom`, `unregister_class`, and
`create_window` model a single headless class namespace. Names match
ASCII-insensitively and contain at most 255 UTF-16 units with no NUL. Decimal
`#1` through `#49151` are integer atoms; other names receive the lowest free
atom from `0xc001`. Live windows keep their class registered: `unregister_class`
fails with `HasWindows` until every window of that class is destroyed.

`ClassError` carries `kind()` and `raw_os_error()` (Win32 `ERROR_CLASS_*`
codes). The legacy `register_class_w` and `create_window_ex_w` wrappers return
0 on failure and keep no last-error slot.

Oracle: Wine 11.22 `dlls/user32/tests/class.c`, `dlls/win32u/class.c`, and
`server/atom.c` (`add_atom_entry`, `get_int_atom_value`). Lifecycle cases live in
`tests/class.rs` and `tests/class_atom_exhaustion.rs`. `oracle/class_probe.c`
was built with mingw and run under `wine-11.22`; it confirmed duplicate
registration (1410, case-insensitive, also `#001234` vs. atom 1234), unregister
with a live window (1412), missing class on unregister and on `CreateWindow`
(1411), 255 units accepted, 256 rejected (87), empty name (123), and
lowest-free string atom reuse. Wine's absolute atom values differ (its user
atom table is pre-populated, so the first class gets `0xc035`). The Rust tests
themselves are not run against Wine. The isolated registry does not include
Wine's shared user atoms, module instances, built-in classes, Unicode case
mapping, `WNDCLASSEX` fields, or window procedures.

```sh
x86_64-w64-mingw32-gcc -o class_probe.exe crates/mpf-user32/oracle/class_probe.c
WINEDEBUG=-all wine class_probe.exe
```

## Window geometry

`get_window_rect(hwnd)` returns the stored window bounds in screen coordinates.
The desktop handle returns the model's fixed `(0, 0)-(1920, 1080)` bounds; live
windows return the coordinates and dimensions supplied at creation. NULL,
invalid, and destroyed handles return `None`. This Rust API does not provide
Win32's last-error slot.

The headless model does not query real monitor bounds or account for non-client
frames, parent hierarchies, or DPI scaling. Its window bounds are simply the
geometry stored by the in-memory window record.

### Wine 11.22 oracle

- [`dlls/user32/win.c`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/user32/win.c): `GetWindowRect` forwards to `NtUserGetWindowRect`.
- [`dlls/win32u/window.c`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/win32u/window.c): `get_window_rects` rejects invalid handles, returns desktop bounds for the desktop HWND, and returns normal window bounds in screen coordinates. The native invalid-handle path sets `ERROR_INVALID_WINDOW_HANDLE`; this model exposes failure as `None` instead.
- [`dlls/user32/tests/win.c`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/user32/tests/win.c): `GetWindowRect(NULL, ...)` is tested as failure. The Rust return-value API does not have a caller-owned output rectangle to preserve on failure.

Public integration cases live in `tests/window_geometry.rs` and cover desktop, live-window, NULL, invalid, and destroyed handles.

## Window text

`get_window_text_w(hwnd, buffer)` uses the mutable UTF-16 slice length as the
maximum count, including room for the terminator. A nonempty buffer is
NUL-terminated and receives at most `buffer.len() - 1` UTF-16 code units; a
zero-length slice returns zero without writing. Invalid or destroyed handles
return zero and clear the first unit of a nonempty buffer. The desktop title is
empty. The return type is `usize`, and this API does not expose Win32's
last-error slot.

`set_window_text_w(hwnd, text)` stores the UTF-16 units up to the first NUL and
returns `false` for invalid or destroyed handles without changing window state.
Wine 11.22 reports success when setting the desktop title, but the desktop
continues to report empty text; the model mirrors that behavior. For ordinary
headless windows, setting text updates the in-memory title directly. There is
no window-procedure/message-dispatch model, so this does not send `WM_SETTEXT`
or invoke a custom procedure. Invalid/destroyed-handle failure is reported by
the Rust return value rather than a last-error code.

### Wine 11.22 oracle

- [`dlls/user32/win.c`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/user32/win.c): `GetWindowTextW` clears the first unit of a positive-length output buffer before querying the title; `SetWindowTextW` rejects invalid handles through its `WM_SETTEXT` path.
- [`dlls/win32u/window.c`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/win32u/window.c): `NtUserInternalGetWindowText` returns empty text for the desktop and zero for invalid handles.
- [`dlls/user32/tests/win.c`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/user32/tests/win.c): public window text behavior is covered by Wine's user32 tests. A local Wine 11.22 probe confirmed desktop `SetWindowTextW` succeeds without changing its text; invalid and destroyed setters fail, and their getters return zero with a cleared first unit.

Public integration cases live in `tests/window_text.rs` and cover live-window UTF-16 round trips, code-unit truncation, terminator and empty-buffer behavior, desktop text, and invalid/destroyed handles.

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
cargo test -p mpf-user32 --test class
cargo test -p mpf-user32 --test class_atom_exhaustion
cargo test -p mpf-user32 --test coordinates
cargo test -p mpf-user32
```

For formatting without building or touching other crates:

```sh
rustfmt --edition 2021 --config skip_children=true --check crates/mpf-user32/src/lib.rs crates/mpf-user32/src/class.rs crates/mpf-user32/src/coordinates.rs crates/mpf-user32/tests/class.rs crates/mpf-user32/tests/class_atom_exhaustion.rs crates/mpf-user32/tests/coordinates.rs
```
