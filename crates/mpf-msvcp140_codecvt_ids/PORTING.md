# Wine `msvcp140_codecvt_ids.dll` port status

Reference: Wine 11.22 (`target/wine/VERSION`, source revision `9f8c4ae`):
`dlls/msvcp140_codecvt_ids/{main.c,msvcp140_codecvt_ids.spec,Makefile.in}`.

The separate [native DLL](../mpf-msvcp140_codecvt_ids-runtime/PORTING.md) now
supplies loadable x86/x64 artifacts with an independent paired Wine oracle. It
does not use this model as implementation input or expected output.

## Coverage

- The complete four-entry spec/PE data-export table, including exact MSVC-mangled
  public names, ordinals, C symbols, and data-export flags.
- All four exported `locale_id` objects and their zero-initialized `size_t` storage.
- The four-architecture `winebuild --def` output and module/source build metadata.
- Runtime resolution by name and ordinal, equal addresses for aliases, distinct
  storage across exports, exact four-byte size, and initial zero values in live
  i386 Wine.

This DLL exports storage only. The later runtime assignment/counting behavior
belongs to consumers such as `msvcp90/locale.c` and is outside this DLL's
implementation.

## Oracle and tests

`cargo test -p mpf-msvcp140_codecvt_ids` validates the pinned source/spec/build
model, `winebuild` output for i386, x86_64, ARM, and AArch64, and a bounded live
i386 data-export probe against Wine 11.22. Generated headers, executable, logs,
and Wine state remain under `target/msvcp140_codecvt_ids-live-oracle/`.
