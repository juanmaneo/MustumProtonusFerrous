# mferror live oracle

`live_runtime_oracle.rs` has one host test that always runs (trace helpers,
`FormatMessageW` model, content-control helper) and two opt-in Wine tests:

```sh
MPF_MFERROR_RUNTIME_LIVE=1 MPF_CARGO=<toolchain>/bin/cargo \
  cargo test --locked --offline -p mpf-mferror-runtime --test live_runtime_oracle -- \
  --include-ignored --test-threads=1 native_mferror_matches_wine
```

For x86, set `MPF_MFERROR_RUNTIME_TARGET=i686-pc-windows-gnu`.
`builtin_baseline` runs only the builtin lane. The paired test builds a fresh
candidate, so the outer sandbox needs a fresh `/proc` for the builder's nested
bubblewrap. The oracle never imports the runtime crate; expectations come from
`data/wine_sources.rs`, which derives every table from `target/wine`.

`pinned_sources.rs` is a separate opt-in check
(`MPF_MFERROR_RUNTIME_SOURCES=1`) that the committed inputs regenerate from the
pinned sources.

## Confinement

Every command runs through the shared `mpf-vga-runtime/tests/data/sandbox.rs`
(bounded `timeout`, bubblewrap with the host read-only except `target/`,
target-backed `/tmp` and `/dev/shm`, masked `/run`, minimal `/dev`, no
network, cleared environment, null stdin). Each lane ends with
`wineserver -k` and `wineserver -w`, even on failure. Evidence goes to
`target/mferror-runtime-live-oracle/`.

## What is checked

- **Sources:** pinned hashes of the module, `wmc`, `makedep`,
  `kernelbase/locale.c` and `ntdll/rtlstr.c` sources; the exact `po/*.po` set
  and all 49 hashes (`data/po.sha256`); the exact Makefile text.
- **Images:** Wine is 11.22. The prefix builtin is byte-identical to the
  installed DLL and carries the builtin marker; the candidate does not.
- **`--main`** (twice per lane, 48 lines):
  - header, directories (no exports, imports, TLS, exceptions or executable or
    writable sections; resources in `.rsrc`) and loader entry (no entry point,
    image DLL)
  - resource inventory: one type, one name, 33 languages in ascending order
  - per language: leaf size and FNV-1a, block and entry counts, Unicode flags,
    and an FNV-1a over `FormatMessageW` output for every message
  - repeat load, unload, reload, and a `LOAD_LIBRARY_AS_DATAFILE` lifecycle
    (tagged handle, not registered, no module handle)
- **`--fallback`** (33 lines, recorded from the builtin): `FindResourceW`
  default, `FindResourceExW` and `FormatMessageW` for 14 absent or neutral
  languages, a missing ID (`ERROR_MR_MID_NOT_FOUND`), a short buffer and
  absent resources.
- **Controls:** the unmarked builtin loaded as native reproduces the main
  trace; one altered UTF-16 unit in the German `Puffer zu klein.` text changes
  the trace first at `leaf 0007`; a missing native path is rejected with
  `probe failure: load/path`.
