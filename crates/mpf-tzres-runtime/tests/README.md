# tzres live oracle

`live_runtime_oracle.rs` has one host test that always runs (trace helpers,
content-control helper) and two opt-in Wine tests:

```sh
MPF_TZRES_RUNTIME_LIVE=1 MPF_CARGO=<toolchain>/bin/cargo \
  cargo test --locked --offline -p mpf-tzres-runtime --test live_runtime_oracle -- \
  --include-ignored --test-threads=1 native_tzres_matches_wine
```

For x86, set `MPF_TZRES_RUNTIME_TARGET=i686-pc-windows-gnu`.
`builtin_baseline` runs only the builtin lane. The paired test builds a fresh
candidate, so the outer sandbox needs a fresh `/proc` for the builder's nested
bubblewrap. The oracle never imports the runtime crate. Expectations come from
`data/wine_sources.rs`, which derives every leaf from `target/wine` with its
own rc, po and string-table code.

`pinned_sources.rs` is a separate opt-in check (`MPF_TZRES_RUNTIME_SOURCES=1`)
that the committed inputs regenerate from the pinned sources.

## Confinement

Every command runs through the shared `mpf-vga-runtime/tests/data/sandbox.rs`
(bounded `timeout`, bubblewrap with the host read-only except `target/`,
target-backed `/tmp` and `/dev/shm`, masked `/run`, minimal `/dev`, no
network, cleared environment, null stdin). Each lane ends with
`wineserver -k` and `wineserver -w`, even on failure. Evidence goes to
`target/tzres-runtime-live-oracle/`.

## What is checked

- **Sources:** 13 pinned hashes of the module, `wrc`, `winebuild/res32.c` and
  `makedep` sources. Also the exact `po/*.po` set with all hashes
  (`data/po.sha256`) and the exact Makefile text.
- **Images:** Wine is 11.22. The prefix builtin is byte-identical to the
  installed DLL and carries the builtin marker; the candidate does not.
- **`--main`** (twice per lane, 2,809 lines):
  - header, directories (no exports, imports, TLS, exceptions or executable or
    writable sections; resources in `.rsrc`) and loader entry (no entry point,
    image DLL)
  - inventory and all 2,795 `RT_STRING` leaves in enumeration order
  - per leaf: type, name, language, size and FNV-1a
  - repeat load, unload, reload, and a `LOAD_LIBRARY_AS_DATAFILE` lifecycle
    (tagged handle, not registered, no module handle)
- **`--fallback`** (17 lines, recorded from the builtin): `FindResourceW`
  default and `FindResourceExW` over 16 neutral, absent or regional languages
  for blocks 11, 2477, 3138 and 4027. Also `LoadStringW` for present and
  absent IDs (normal, direct-pointer and short-buffer forms), and
  absent string, version and menu resources.
- **Controls:** the unmarked builtin loaded as native reproduces the main
  trace. One altered UTF-16 unit in the German `Afghanistan Sommerzeit` string
  changes the trace first at `leaf 6:2477 0007`. A missing native path is
  rejected with `probe failure: load/path`.
