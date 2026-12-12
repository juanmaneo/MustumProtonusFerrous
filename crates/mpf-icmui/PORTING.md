# Wine `icmui.dll` port status

Reference: Wine 11.22 sources pinned under `target/wine` (`dlls/icmui/Makefile.in`,
`icmui.spec`, `icmui.c`, `tests/icmui.c`, and `libs/winecrt0/{dll_main.c,stub.c}`).

## Coverage

| Wine behavior | Rust model |
| --- | --- |
| `SetupColorMatchingW` | Always returns `FALSE` and sets modeled last error to `ERROR_INVALID_PARAMETER` (87), independent of its pointer argument |
| `SetupColorMatchingA` | Stub record with `EXCEPTION_WINE_STUB`, `EXCEPTION_NONCONTINUABLE`, `icmui.dll`, and the export name |
| Default Wine DLL entry point | `dll_main` returns TRUE for every reason and signals `DisableThreadLibraryCalls` only for `DLL_PROCESS_ATTACH` |
| `icmui.spec` | Both exports, ordinals, kinds, signatures, i386 stack size, and Wine 11.22 stub import policy |
| `Makefile.in` | Module `icmui.dll`, import library `icmui`, and source `icmui.c`; no extra DLL flags |

This crate is a portable behavior model, not a loadable Windows DLL. It does not emit the
`FIXME` trace, update the OS thread-local last-error slot, raise a real non-continuable SEH
exception, run the loader entry point, or call `DisableThreadLibraryCalls`. The stub helper returns
exception data rather than raising and looping forever.

## Oracle and tests

Unit tests cover the C behavior vectors, export metadata, and loader-entrypoint reason boundaries.
`tests/live_oracle.rs` checks the pinned source and upstream test, compares `winebuild --def`
output for i386, x86_64, ARM and AArch64, then runs a bounded live Wine 11.22 probe. The probe
checks both exports by name and ordinal and safely calls only `SetupColorMatchingW`; it never
invokes the stub.
