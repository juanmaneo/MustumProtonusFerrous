# apisetschema live oracle

`live_runtime_oracle.rs` has two always-running host tests (trace/content-control
helpers and symlink-safe output archival) and two opt-in Wine tests:

```sh
MPF_APISETSCHEMA_RUNTIME_LIVE=1 MPF_CARGO=<toolchain>/bin/cargo \
  cargo test --locked --offline -p mpf-apisetschema-runtime --test live_runtime_oracle -- \
  --include-ignored --test-threads=1
```

For x86, set `MPF_APISETSCHEMA_RUNTIME_TARGET=i686-pc-windows-gnu`.
`builtin_baseline` runs the builtin lane and its controls independently.
`native_apisetschema_matches_wine` runs builtin and fresh native lanes and
compares their complete traces. `MPF_CARGO` must name a direct installed
stable cargo, not a rustup shim; the fresh build needs an outer sandbox
with a fresh `/proc` for nested bubblewrap.

The oracle never imports either implementation crate. Its independent
`data/wine_sources.rs` derives the namespace from Wine 11.22 commit
`9f8c4ae4d35c7ff4153267aba9618c026f5f5583` under `target/wine`.
`pinned_sources.rs` separately checks the committed spec, generated section
and both COFF objects' section payloads (`MPF_APISETSCHEMA_RUNTIME_SOURCES=1`). See
[PORTING.md](../PORTING.md) for the build contract.

## Confinement and startup map

Commands use `mpf-vga-runtime/tests/data/sandbox.rs`: bounded `timeout`,
bubblewrap with the host read-only except `target/`, target-backed `/tmp`
and `/dev/shm`, masked `/run`, minimal `/dev`, no network, cleared
environment and null stdin. Evidence stays under
`target/apisetschema-runtime-live-oracle/`.

`WINEDLLOVERRIDES` selects the ordinary module lane, but does not replace
ntdll's startup map. For candidate `--map`, the oracle binds the candidate
read-only over `/usr/lib/wine/x86_64-windows/apisetschema.dll` **before
wineserver starts**. This remains the map path for x86 WoW64; ordinary x86
module checks use the i386 installed DLL and prefix `syswow64` copy.

Every overlay change first runs `wineserver -k` then `wineserver -w`;
each lane also does both on exit, including failure. Wait is attempted even
if kill fails. Repeated cleanup is recorded in `shutdown-kill.*`,
`shutdown-wait.*`, then `shutdown-N-kill.*` / `shutdown-N-wait.*`
(invocation, status, stdout, stderr).

## What is checked

- **Sources/images:** eight pinned source hashes and exact Makefile text;
  Wine version 11.22; both installed `.apiset` payloads equal the independent
  derivation. The prefix builtin is byte-identical to its installed DLL
  and marked builtin; the fresh native image is unmarked.
- **`--main`** (twice per lane, 21 lines): headers and empty non-debug
  directories; loader entry with null entry point; read-only `.apiset`
  metadata and namespace FNV-1a; repeat load, unload and reload;
  `LOAD_LIBRARY_AS_DATAFILE` and `LOAD_LIBRARY_AS_IMAGE_RESOURCE` lifecycles
  (tagged, unregistered, no module handle). No exports or version resource.
- **`--map`** (twice per lane, 697 lines): read-only `MEM_MAPPED` raw-section
  location; namespace and hash-table FNV-1a; all 672 entries with flags,
  hashed lengths, host/target values and both presence APIs. The first 677
  lines are source-derived; 10 edge-name queries and 10 loader-resolution
  cases are recorded from the builtin. Full traces must repeat exactly and
  match between builtin and native, including case, suffix, empty and
  missing-name behavior.
- **Controls:** an unmarked builtin loaded as native reproduces the main
  trace. One altered UTF-16 unit in the first entry name changes the main
  trace first at `namespace version=6` and the startup-map trace first at
  `map version=6`. A version-5 namespace is rejected before probe entry:
  UCRT api-set imports fail with loader exit **53** (`STATUS_DLL_NOT_FOUND`
  low byte), with empty stdout and stderr, **not** probe exit 90. A missing
  native path instead exits **90** with `probe failure: load/path`.

## Passing evidence

Both standalone `builtin_baseline` and `native_apisetschema_matches_wine`
passed on x64 and x86 on 2026-12-17:
`target/phase5-runner/apisetschema-live-x64-final.log` and
`target/phase5-runner/apisetschema-live-x86-final.log`.

The latest paired summaries under `target/apisetschema-runtime-live-oracle/`
confirm `2x21` main lines and `2x697` ApiSetMap lines on each architecture:

- x64: `paired-172-1797494620859692226/paired-summary.txt`
- x86: `paired-8-1797494621676771692/paired-summary.txt`

Each lane retains `lane-summary.txt`, repeated probe traces, control status
and output files, and the repeated kill/wait logs.
