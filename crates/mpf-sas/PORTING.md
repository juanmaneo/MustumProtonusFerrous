# Wine `sas.dll` port status

Reference: Wine 11.22 (`target/wine/VERSION`, source revision `9f8c4ae`):
`dlls/sas/{Makefile.in,sas.spec}` and `dlls/ntdll/exception.c`'s shared
`__wine_spec_unimplemented_stub` implementation.

## Coverage

- The `MODULE = sas.dll` build metadata.
- The complete one-entry export table: `SendSAS`, stub kind, automatic ordinal 1,
  name lookup, ordinal lookup, and `PRIVATE` import-library visibility.
- The exact Wine stub exception model: `EXCEPTION_WINE_STUB`,
  `EXCEPTION_NONCONTINUABLE`, two parameters, module name `sas.dll`, and function
  name `SendSAS`.
- No hand-written DLL C implementation exists; the only declared export is a
  generated non-returning stub. The Rust API returns its exception record as a
  testable model rather than raising a process exception or spinning forever.

## Oracle and tests

`cargo test -p mpf-sas` validates the Rust model, pinned Wine source/build metadata,
`winebuild --def` export output, and a bounded live i386 call against Wine 11.22.
The live probe resolves `SendSAS` by both name and ordinal, confirms both addresses
are identical, catches the actual stub exception, and compares its code, flags,
parameter count, module, and function. All generated files and Wine state are kept
under `target/sas-live-oracle/`.
