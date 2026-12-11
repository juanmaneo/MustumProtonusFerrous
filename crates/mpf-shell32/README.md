# mpf-shell32

Safe, host-independent helpers for the shell32 PIDL byte-layout subset.

## Cached ANSI FINDDATA

`sh_get_data_from_id_list_a` extracts cached `SHGDFIL_FINDDATA` fields from the
first PIDL item, returning owned `PidlFindDataA` data or a `PidlDataError`. It
follows Wine 11.22 for filesystem types `PT_FOLDER1` (0x30), `PT_FOLDER` (0x31),
`PT_VALUE` (0x32), `PT_IESPECIAL1` (0x61), and `PT_IESPECIAL2` (0xb1), plus
network types `PT_WORKGRP` (0x41), `PT_COMP` (0x42), `PT_NETPROVIDER` (0x46),
`PT_NETWORK` (0x47), and `PT_SHARE` (0xc3). Network names use the `szNames`
offset, and only `PT_WORKGRP` has an alternate-name pointer. Wine rejects drive
and special-folder types. The byte-array names remain raw ANSI bytes; no code-page
conversion, COM, filesystem access, or ABI-layout guarantee is provided. The
entire PIDL structure is validated, while only the first item's contents are
interpreted. Cached DOS timestamps are converted to FILETIME ticks; invalid DOS
dates and times leave the timestamp zero, matching Wine's ignored conversion
failure over its zero-initialized output structure.

`tests/pidl_data.rs` exercises the exported API, Wine field offsets and type
behavior (including network PIDLs and drive/special-folder rejection), name
truncation, timestamp conversion and invalid-date behavior, and malformed-input
errors.

## Cached file attributes

`il_get_file_attributes` follows Wine 11.22's `_ILGetFileAttributes`
([`pidl.c`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/shell32/pidl.c)).
It returns the cached attribute WORD (item offset 12) widened to `u32`, plus
letters `R`, `H`, `S`, `A`, `C` (0x1, 0x2, 0x4, 0x20, 0x800) in that order.
Only `PT_FOLDER` (0x31) and `PT_VALUE` (0x32) carry attributes; all other item
types and the desktop PIDL give zero and no letters, not an error, as in Wine.

Known differences: Wine writes the letters only when the caller's buffer is at
least six bytes; this API always returns them. Wine reads past the item's
declared size for a short `PT_FOLDER`/`PT_VALUE`; this API returns
`PidlDataError::TruncatedFileItem`. The whole PIDL is validated with
`il_get_size` (`PidlDataError::InvalidPidl`), which Wine's attribute reader does
not do. `PT_FOLDER1` (0x30) yields zero here, as it does for Wine's FINDDATA.
For desktop, Wine returns before writing the output buffer; this API returns an
empty flag string. `tests/pidl_attributes.rs` covers these cases.

## Bounded ANSI filesystem path extraction

`sh_get_path_from_id_list_a` builds a NUL-terminated raw ANSI path from the
Wine 11.22 filesystem PIDL layout used by `SHGetPathFromIDListA` and
`SHGetPathFromIDListEx` in
[`dlls/shell32/pidl.c`](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/shell32/pidl.c).
Its supported subset is deliberately limited to one leading drive item
(`PT_DRIVE`/`PT_DRIVE1`/`PT_DRIVE2`/`PT_DRIVE3`, tags `0x23`/`0x2f`/`0x25`/`0x29`)
whose `DriveStruct` contains an ASCII drive letter, colon, backslash, and NUL, followed by zero or more
`PT_FOLDER1`/`PT_FOLDER`/`PT_VALUE` (`0x30`/`0x31`/`0x32`) items with a NUL-
terminated long name at item offset 14. Components are joined with backslashes;
no trailing separator is added. Names are preserved as bytes with no active-code-
page conversion, shell binding, filesystem access, or existence check.

The output limit is exactly 260 bytes **including** the NUL terminator: at most
259 path bytes. `SH_GET_PATH_FROM_ID_LIST_A_MAX_PATH` exposes that fixed capacity.
The complete PIDL layout is validated, and input bytes following its first
terminator are ignored. Desktop paths (which Wine resolves using shell state),
relative PIDLs, Unicode/virtual/network items, and all non-listed item types are
rejected. Empty, `.`/`..`, and components containing a slash, backslash, or
colon are also rejected to keep each item a single path component. Failures are reported as
`PidlPathError`; this is a bounded byte-layout helper, not an ABI-compatible
wrapper or a substitute for shell path resolution.

`tests/pidl_path.rs` covers drive roots, path composition, raw ANSI bytes, the
260-byte boundary, trailing input, and malformed or unsupported layouts through
the exported API.

## PIDL stream records

`il_save_to_stream` and `il_load_from_stream` implement the record format used by
Wine 11.22's `ILSaveToStream` and `ILLoadFromStream`, using standard Rust `Write`
and `Read` streams rather than COM `IStream` objects:

- A little-endian `u16` is the payload byte count, excluding the record header.
- A zero count denotes a null PIDL (`None`) and has no payload.
- A nonzero count includes the PIDL's two-byte terminator. The desktop PIDL is
  therefore `[2, 0, 0, 0]` on the wire, not the null record `[0, 0]`.
- Saving stops at the first PIDL terminator, like `ILGetSize`.
- Loading consumes exactly the declared payload and preserves any bytes after
  its terminator within that payload. Subsequent stream bytes remain unread.
- Loading allocates at most 65,535 payload bytes per call. Saving rejects a
  terminated PIDL larger than that before writing anything.

Both operations validate the existing byte-layout model: each nonzero item
length is at least two and all items lead to an in-bounds two-byte terminator.
Item contents are opaque; these operations do not validate Wine's shell item
types or resolve names, paths, filesystem objects, or COM objects.

### Errors and deliberate safety differences

`PidlStreamError` distinguishes invalid PIDL layouts, oversized save inputs, and
underlying I/O errors. I/O errors retain their original `source()`, `kind()`, and
`raw_os_error()`. Validation errors while saving do not change the stream;
I/O failures may consume or write a partial record, with no rollback or flush.

Unlike Wine's unchecked narrowing to `WORD`, saving never truncates an oversized
length. Loading requires all header and payload bytes instead of relying solely
on a successful COM HRESULT after a short read. A fully read but structurally
invalid payload is an error rather than a successful HRESULT with a discarded
PIDL. These are safe Rust format helpers, not ABI-compatible COM wrappers.

### Oracle and public regression tests

The format, null handling, and write size follow
[Wine 11.22 `dlls/shell32/pidl.c`, lines 275–351](https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/shell32/pidl.c)
(`ILLoadFromStream` and `ILSaveToStream`). Payload sizing and termination follow
`ILGetSize` in the same file.

`tests/pidl_stream.rs` exercises the exported APIs, wire bytes, concatenated
records, trailing data, size boundaries, malformed and truncated records, partial
I/O, write failures, trait-object streams, and typed error causes. It requires no
OS shell services or external dependencies.
