# mpf-shell32

Safe, host-independent helpers for the shell32 PIDL byte-layout subset.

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
