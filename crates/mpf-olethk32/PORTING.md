# `olethk32` Phase 5 port

Reference: pinned Wine 11.22 (`target/wine`, revision `9f8c4ae`). `dlls/olethk32` contains `olethk32.spec` and `Makefile.in`, but no C, IDL, resource, or type-library source.

## Ported surface

- All 14 named `@ stub` declarations, in spec order, including their explicit ordinals and gaps.
- Wine's `__wine_spec_unimplemented_stub` exception record for each export, including the Wine-stub and noncontinuable exception codes.
- Makefile metadata: `MODULE = olethk32.dll`, `ENABLE_ARCHS = i386`, `EXTRADLLFLAGS = -Wb,--prefer-native`, and `VER_PRODUCTVERSION = 5,1,2600,0`.
- Exact `winebuild --def` output and live i386 resolution by name and ordinal; the live probe compares every stub exception record.

## Runtime scope

The DLL has no implementation bodies beyond the 14 unconditional stub declarations. Their runtime behavior is represented as the exception record Wine raises. The Rust helpers return that record rather than reproduce Wine's non-returning loop. The shared C stub's native `__cdecl` ABI and ancillary `EXCEPTION_RECORD` fields are outside the record-model API.

## Validation

- `cargo test -p mpf-olethk32`
- `cargo clippy -p mpf-olethk32 --all-targets -- -D warnings`
- `cargo fmt --check`
- `git diff --check`

Tests compare the complete spec table and Makefile metadata with the pinned Wine source, validate winebuild output, and compare all named/ordinal exports and stub records against live Wine 11.22 i386.
