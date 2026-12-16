# Portable `fontsub` model

This crate is a **portable behavioral model only**, not a native DLL or an ABI
implementation. Its reference is Wine 11.22, commit
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583`, principally
`dlls/fontsub/main.c`, `dlls/fontsub/fontsub.spec` and `include/fontsub.h`.
For the separate native x86/x64 implementation, builder, pinned-source checks
and live evidence, see [`mpf-fontsub-runtime/PORTING.md`](../mpf-fontsub-runtime/PORTING.md).
That runtime does not depend on this crate.

## What the model represents

- `src/package.rs`: `create_font_package` accepts a byte slice, `u16` format,
  `FontPackageOut` and an `FnOnce(usize) -> Option<Vec<u8>>` allocator. Only format
  0 (`TTFCFP_SUBSET`) is accepted. Other formats return 1000 (`ERR_GENERIC`)
  without allocation or output changes. Allocation failure returns 1005
  (`ERR_MEM`), clearing only `dest`. Success copies the source, sets both lengths
  and returns 0. Zero length still invokes the allocator; an oversized vector's
  tail is retained.
- This is Wine's **copy-through fallback**, not real font subsetting, parsing,
  glyph selection, compression or merging. The argument diagnostic and unused
  flags, face/language/platform/encoding, keep-list, realloc/free callbacks and
  reserved argument are not modeled.
- `src/exports.rs`: case-sensitive lookup of `CreateFontPackage` (`Cdecl`) and
  `MergeFontPackage` (`Stub`) in spec order. These are metadata, not callable PE
  exports: no ordinals, `PRIVATE` import-library policy or loader is implemented.
- `src/stub.rs`: `merge_font_package` returns a `StubException` record with code
  `0x80000100`, flags 1 and two names (`fontsub.dll`, `MergeFontPackage`). It does
  **not** raise, unwind or retry. The helper accepts other static names too.

## Deliberate model limits and checks

Rust slices, owned vectors and a closure replace raw pointers and the cdecl
allocator. A too-short returned vector panics rather than reproducing C's
buffer overflow. Length comes from `src.len()` and is narrowed with `as u32`;
there is no independent `ULONG` input or check for slices larger than `u32::MAX`.
The model copies before assigning `out.dest`, unlike the native pre-copy pointer
store; safe borrowing cannot represent the native source/output aliases, null
outputs, fault timing or raw write ordering. It models neither Windows
last-error state nor callback ABI, pointer lifetime, loader behavior or SEH.

`src/oracle_checks.rs` records 16 retained rows from a C-body ASan/UBSan harness
under `target/canon/fontsub/`, not a live native DLL comparison. Of the original
17 rows, row 14 passes a null source to zero-length `memcpy`; UBSan flags it,
and it is excluded from the Rust vectors. `src/edge_checks.rs` adds explicitly
labeled non-oracle checks for constants, format boundaries, allocation behavior,
short-block panic and export/stub metadata.

Run `cargo test --locked --offline -p mpf-fontsub` with an installed toolchain and
preseeded cache; the linked native document supplies a target-only environment.
The live evidence documented there validates the separate runtime, not this
model's ABI; candidate-only checks are distinguished from Wine comparisons.
Neither these model tests nor the native evidence constitute whole-Phase-5
completion or a project coverage-status change.
