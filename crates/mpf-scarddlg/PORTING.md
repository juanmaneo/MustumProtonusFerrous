# Wine `scarddlg.dll` port status

Reference: Wine 11.22 (`target/wine/VERSION`, source revision `9f8c4ae`):
`dlls/scarddlg/{Makefile.in,scarddlg.spec}` and Wine's shared
`__wine_spec_unimplemented_stub` implementation.

## Coverage

- The complete five-export spec table and automatic ordinals:
  `GetOpenCardNameA` (1), `GetOpenCardNameW` (2), `SCardDlgExtendedError` (3),
  `SCardUIDlgSelectCardA` (4), and `SCardUIDlgSelectCardW` (5).
- The `MODULE = scarddlg.dll` and `EXTRADLLFLAGS = -Wb,--prefer-native` build
  metadata.
- Every export is an `@ stub`; all five produce Wine's noncontinuable
  `EXCEPTION_WINE_STUB` record with two parameters and the exact module/export
  names.

The DLL has no hand-written C, IDL, resource, or type-library source. The Rust
model returns the exception record instead of reproducing the native non-returning
`RtlRaiseException` loop.

## Oracle and tests

`cargo test -p mpf-scarddlg` validates the pinned Wine spec and Makefile metadata,
`winebuild --def` output, unit-level exception vectors, and a bounded live i386
probe against Wine 11.22. The probe resolves all exports by name and ordinal,
invokes each stub, and checks its raised exception. Probe artifacts and Wine state
remain under `target/scarddlg-live-oracle/`.
