# `odbcbcp` Phase 5 port

Reference: pinned Wine 11.22 (`target/wine`). Implementation is in `src/`; the live comparison is in `tests/live_oracle.rs`.

## Ported surface

- Complete 28-entry named export table from `dlls/odbcbcp/odbcbcp.spec`, in spec order.
- `MODULE` and `EXTRADLLFLAGS` from `dlls/odbcbcp/Makefile.in`.
- Wine unimplemented-stub exception records and per-export helper functions.
- `winebuild --def` names, order, ordinals, and `PRIVATE` attributes.

## Runtime scope

Wine's `odbcbcp` directory has no C implementation sources. All 28 exports are `@ stub`; the Rust crate models their Wine exception records, while Wine's live DLL is used to compare the actual exception details for every named export. The helper functions return records rather than reproducing Wine's non-returning exception loop.

## Validation

- `cargo test -p mpf-odbcbcp`
- `cargo clippy -p mpf-odbcbcp --all-targets -- -D warnings`
- `cargo fmt --check`
- `git diff --check`

Tests pin the source metadata and generated export definition against Wine 11.22, then compare all named stubs against the live Wine runtime.
