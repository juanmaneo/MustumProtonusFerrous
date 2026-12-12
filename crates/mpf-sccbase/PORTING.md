# `sccbase` Phase 5 port

Reference: pinned Wine 11.22 (`target/wine`, revision `9f8c4ae`). Wine's `dlls/sccbase` contains only `sccbase.spec` and `Makefile.in`; it has no C, IDL, resource, or type-library implementation files.

## Ported surface

- All 26 spec entries in order: 24 named CryptoAPI provider `@ stub` exports and the private stdcall exports `DllRegisterServer` and `DllUnregisterServer`.
- Export kinds and automatic ordinals, including the private status of the final two exports.
- `MODULE = sccbase.dll` and `EXTRADLLFLAGS = -Wb,--prefer-native` build metadata.
- Wine's `__wine_spec_unimplemented_stub` exception record for each of the 24 named stub exports, including the Wine-stub and noncontinuable exception codes.
- Live i386 resolution by name and ordinal for every declaration; the runtime oracle also compares all 24 stub exception records.

## Runtime scope

The 24 provider entry points are unconditional Wine stubs, so their runtime behavior is modelled as the exception record Wine raises. Wine declares the two private registration exports but provides no implementation body in this reference directory; the live oracle checks their export resolution and ordinal without invoking them. The port returns the stub exception record rather than reproducing Wine's non-returning loop. The ordinal argument path and `__cdecl` call convention of the shared C stub are not modelled because all sccbase stub declarations have names and this crate exposes the record model rather than a native ABI entry point.

## Validation

- `cargo test -p mpf-sccbase`
- `cargo clippy -p mpf-sccbase --all-targets -- -D warnings`
- `cargo fmt --check`
- `git diff --check`

The package tests compare all declarations and stub records with the pinned Wine source. The Linux live-oracle test verifies `winebuild --def` output, Makefile metadata, all i386 exports, and each live stub record against Wine 11.22.
