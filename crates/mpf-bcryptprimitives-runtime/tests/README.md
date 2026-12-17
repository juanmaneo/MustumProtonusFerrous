# bcryptprimitives live oracle

`live_runtime_oracle.rs` has two host tests that always run (source-derived
trace shape and negative-control helpers) and two opt-in Wine tests:

```sh
MPF_BCRYPTPRIMITIVES_RUNTIME_LIVE=1 MPF_CARGO=<toolchain>/bin/cargo \
  cargo test --locked --offline -p mpf-bcryptprimitives-runtime -- \
  --include-ignored --test-threads=1 native_bcryptprimitives_matches_wine
```

For x86, set `MPF_BCRYPTPRIMITIVES_RUNTIME_TARGET=i686-pc-windows-gnu`; the
builder then uses `--build-std`. `builtin_baseline` runs only the builtin lane.
The paired test builds a fresh candidate, so the outer sandbox needs a fresh
`/proc` for the builder's nested bubblewrap.

## Confinement

Every command (compiler, objdump, Wine, wineserver, builder) runs through the
shared `mpf-vga-runtime/tests/data/sandbox.rs`:

- bounded `timeout`
- bubblewrap with the host read-only except `target/`
- target-backed `/tmp` and `/dev/shm`, masked `/run`, minimal `/dev`
- no network, cleared environment, null stdin

Each lane ends with `wineserver -k` and `wineserver -w`, even on failure.
Evidence goes to `target/bcryptprimitives-runtime-live-oracle/`.

## What is checked

- **Sources:** pinned hashes of the module and winecrt0 entry sources, plus the
  exact spec and Makefile text.
- **Images:** Wine is 11.22. The prefix builtin is byte-identical to the
  installed DLL and carries the builtin marker; the candidate does not.
- **`--main`** (twice per lane):
  - header facts, both imports in order and resolved, no resources/TLS
  - export directory shape, one name at ordinal 1, name and ordinal resolve to
    the same executable address, 15 absent names/ordinals
  - loader flags
  - real calls at 12 sizes (0 to 65539) checking result, preserved last error,
    guard bytes, x86 stack pop, the untouched zero-size buffer and byte spread;
    repeated output differs
  - repeat load, unload, reload call
- **`--hook`** (12 cases on x64, 8 on x86): `SystemFunction036` is replaced
  through the IAT and returns full 32-bit EAX values. The hook records each
  chunk's offset and length. Checked: low-byte `BOOLEAN` semantics, the
  injected last error, `ULONG_MAX`, and the x64 split at `ULONG_MAX` with a
  failing first or second chunk.
- **`--fault`** (NULL, `PAGE_NOACCESS`, `PAGE_READONLY`): Wine raises
  `c0000005` in all three cases. The candidate must match status and output.
- **`--entry`** (24 disposable processes): the PE entry is called for reasons
  0–4 and `0xffffffff`, with the hook result set to 0 or 1 and `reserved` set
  to 0 or 1. `DisableThreadLibraryCalls` is hooked and runs exactly once, only
  on process attach. The result is always `TRUE`, and x86 cleanup is WINAPI.
- **Controls:** the unmarked builtin loaded as native reproduces the main
  trace. An image with the export renamed and a missing native path are both
  rejected with the expected probe failure.
