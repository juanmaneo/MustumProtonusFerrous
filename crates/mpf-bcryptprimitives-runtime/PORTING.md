# Native `bcryptprimitives.dll` (x86/x64)

Reference: Wine 11.22, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`:
`dlls/bcryptprimitives/{Makefile.in,main.c,bcryptprimitives.spec}` and
`libs/winecrt0/{dll_main.c,crt_dllmain.c}`. Pinned copies live under `target/wine`.

## Contract ported

- `BOOL WINAPI ProcessPrng(BYTE *data, SIZE_T size)` is exported at ordinal 1
  (stdcall, 8-byte pop on x86). It loops over chunks of at most `ULONG_MAX`
  bytes and calls advapi32's `SystemFunction036` (`RtlGenRandom`) for each.
  It returns `FALSE` at the first failing chunk, and `TRUE` when every chunk
  succeeds or when `size` is 0 (no backend call). Only the low byte of the
  `BOOLEAN` result counts. The pointer and length go to the backend unchanged,
  and the last error is never touched. Invalid buffers fault in the backend,
  as in Wine (`c0000005`).
- The nonexported entry point implements winecrt0's default `DllMain`:
  `DisableThreadLibraryCalls(inst)` on process attach (failure ignored), `TRUE`
  for every reason.
- Image header: DLL, CUI subsystem 6.0, OS version 4.0, the same COFF and DLL
  characteristics as Wine (`0x2026`/`0x0160` x64, `0x2106`/`0x0140` x86).
  Imports in Wine's order: `advapi32!SystemFunction036`, then
  `kernel32!DisableThreadLibraryCalls`. There are no resources, TLS or
  forwarders.

The source has no `TRACE`/`WARN`/`FIXME`, and the default `DllMain` does no
logging, so no Wine diagnostic is left out. The mapping label `ported` covers
this x86/x64 source-defined contract, not native-Windows validation.

## Build

```sh
cargo xtask bcryptprimitives-dll
cargo xtask bcryptprimitives-dll --target i686-pc-windows-gnu --build-std
```

Outputs: `target/bcryptprimitives-runtime/bcryptprimitives.dll` and
`target/bcryptprimitives-runtime/i686/bcryptprimitives.dll`. x86 uses
`bcryptprimitives-i686.def` for the `@8` decorated symbol. The build is
offline and `no_std`, and links only `advapi32` and `kernel32`.

## Evidence

`tests/live_runtime_oracle.rs` (see [tests/README.md](tests/README.md)) compares
three images: the Wine builtin (`=b`), an unmarked copy of the builtin loaded as
native, and a freshly built candidate (`=n`). The main, backend-hook and entry
traces are checked against traces derived from the pinned sources. Fault
outcomes must match the builtin exactly. Paired x64 and i686 runs passed on
2026-12-17, with identical builtin and candidate traces.

The portable model in [`mpf-bcryptprimitives`](../mpf-bcryptprimitives/src/lib.rs)
is neither an input to this DLL nor its expected output.
