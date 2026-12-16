# msvcp140_codecvt_ids live oracle

`live_runtime_oracle.rs` has two always-run host tests (source-derived trace
shape, negative-control helpers) and two opt-in Wine tests:

```sh
MPF_MSVCP140_CODECVT_IDS_RUNTIME_LIVE=1 MPF_CARGO=<toolchain>/bin/cargo \
  cargo test --locked --offline -p mpf-msvcp140_codecvt_ids-runtime -- \
  --include-ignored --test-threads=1 native_msvcp140_codecvt_ids_matches_wine
```

Set `MPF_MSVCP140_CODECVT_IDS_RUNTIME_TARGET=i686-pc-windows-gnu` for x86 (the
builder then uses `--build-std`). `builtin_baseline` runs only the builtin lane.
The paired test builds a fresh candidate, so the outer sandbox needs a fresh
`/proc` for the builder's nested bubblewrap.

## Confinement

Every command (compiler, objdump, Wine, wineserver, builder) runs through the
shared `mpf-vga-runtime/tests/data/sandbox.rs`: bounded `timeout`, bubblewrap
with the host read-only except `target/`, target-backed `/tmp` and `/dev/shm`,
masked `/run`, minimal `/dev`, no network, cleared environment and null stdin.
Each lane ends with `wineserver -k` and `wineserver -w`, even on failure.
Evidence is written to `target/msvcp140_codecvt_ids-runtime-live-oracle/`.

## What is checked

- Pinned source hashes for the module and winecrt0 entry sources; the spec and
  Makefile text exactly.
- Wine is 11.22; the prefix builtin is byte-identical to the installed DLL and
  carries the builtin marker; the candidate does not.
- `--main` (twice per lane): header facts, the single import and its resolution,
  no resources/TLS, export directory shape, exact names in ordinal order,
  name/ordinal resolve to the same address, no forwarders, 16 absent
  names/ordinals, `.bss` placement, copy-on-write protection, width,
  alignment and disjointness; zero initial values; independent full-width
  writes; repeat load keeps handle and storage; a thread sees and updates the
  same storage; loader entry flags (`LDR_NO_DLL_CALLS`, process attached);
  real unload removes the module and reload resets every object to zero.
- `--entry` (24 disposable processes): the PE entry is called directly for
  reasons 0–4 and `0xffffffff`, with `DisableThreadLibraryCalls` hooked through
  the IAT returning 0 or 1 and `reserved` 0 or 1. Result is always `TRUE`, the hook
  runs exactly once with the module handle only on process attach, storage is
  untouched, and x86 stack cleanup is WINAPI (a built-in cdecl control must
  show a 12-byte residual).
- Controls: the unmarked builtin loaded as native reproduces the trace; an
  image with one renamed export and a missing native path are both rejected
  with the expected probe failure.

Builtin and candidate traces must equal the source-derived trace and each other.
