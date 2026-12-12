# `dmusic32` Phase 5 port

Reference: pinned Wine 11.22 (`target/wine`). Rust behavior and metadata are in `src/`; the i386 live oracle is in `tests/live_oracle.rs`.

## Ported surface

- Both named stdcall exports, their ordinals, implementation aliases, and `winebuild --def` output.
- `MODULE`, `IMPORTS`, version-resource values, and `SOURCES` from `dlls/dmusic32/Makefile.in`.
- Both C entry points ignore their pointer arguments and return `S_OK`; oracle-derived argument sets and the live i386 DLL confirm the result.
- Structured `FIXME` event descriptors preserve Wine's channel, function names, and message literal. The live oracle enables `WINEDEBUG=+dmusic32` and compares the Wine log payloads.

## Remaining difference

The Rust helpers return `S_OK` and expose diagnostic records separately; they do not themselves emit Wine-compatible debug-channel output or build a PE DLL/Windows ABI shim. The trace's exact live content is validated, but emission awaits the shared runtime logging/ABI layer.

## Validation

- `cargo test -p mpf-dmusic32`
- `cargo clippy -p mpf-dmusic32 --all-targets -- -D warnings`
- `cargo fmt --check`
- `git diff --check`

The live test compares source/build metadata, generated exports, i386 name/ordinal resolution, return values, and enabled debug traces against Wine 11.22.
