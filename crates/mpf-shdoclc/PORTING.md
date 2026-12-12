# `shdoclc` Phase 5 port

Reference: pinned Wine 11.22 (`target/wine`, revision `9f8c4ae`). `shdoclc` is data-only: `Makefile.in` selects `-Wb,--data-only`, and its source is `shdoclc.rc`, `shdoclc.h`, and `ERROR.HTM`. It has no C source or spec export table.

## Ported surface

- Data-only build metadata: module name, compiler flag, and resource source list.
- `LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT`, the resulting language ID, and Win32 resource-type identifiers.
- Both STRINGTABLE blocks, including all three strings present in the compiled resource. The duplicate translation-context copy that Wine emits at resource version 0 is excluded, matching `winebuild`'s resource duplicate/version selection.
- The complete `IDR_BROWSE_CONTEXT_MENU` hierarchy, all referenced `IDM_`, `IDR_`, and `_IDM_` constants, and the separator representation emitted by `wrc`.
- The complete `ERROR.HTM` resource bytes.

## Runtime scope

There are no exported functions or executable code to port. The Rust crate models the complete data payload and build metadata carried by the DLL. The live Wine 11.22 probe compares string values, HTML payload size/hash, all 12 top-level menu hierarchies, and data-only build metadata; source-seeded tests check all resource constants and menu structure.

## Validation

- `cargo test -p mpf-shdoclc`
- `cargo clippy -p mpf-shdoclc --all-targets -- -D warnings`
- `cargo fmt --check`
- `git diff --check`

The Linux live-oracle test compiles a bounded i386 resource probe and runs it under Wine 11.22, comparing the live resources with the Rust model.
