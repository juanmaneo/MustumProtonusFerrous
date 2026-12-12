# Wine `mgmtapi.dll` port status

Reference: Wine 11.22 sources pinned under `target/wine` (`dlls/mgmtapi/Makefile.in`,
`mgmtapi.spec`, `mgmtapi.c`, `libs/winecrt0/dll_main.c`, and `stub.c`).

## Coverage

| Wine behavior | Rust model |
| --- | --- |
| `SnmpMgrOpen` | `snmp_mgr_open` returns `None` for every argument set, matching Wine's `NULL` result |
| `SnmpMgrTrapListen` | `snmp_mgr_trap_listen` returns `CallNotImplemented`, sets the modeled last-error slot to 120, and preserves the output value |
| Seven `@ stub` exports | Per-export helpers return `EXCEPTION_WINE_STUB` / `EXCEPTION_NONCONTINUABLE` with `mgmtapi.dll` and the exact function name |
| Default Wine DLL entry point | `dll_main` returns TRUE for every reason and signals `DisableThreadLibraryCalls` only for `DLL_PROCESS_ATTACH` |
| `mgmtapi.spec` | Nine exports with exact names, automatic ordinals 1–9, stdcall arguments and i386 stack sizes |
| Wine 11.22 `winebuild` policy | All nine exports remain in the PE table; the seven stubs are `PRIVATE` and omitted from import libraries |
| `Makefile.in` | Module `mgmtapi.dll`, source `mgmtapi.c`, and `EXTRADLLFLAGS = -Wb,--prefer-native` are represented as crate metadata |

The crate is a portable behavior model, not a loadable Windows DLL. It does not perform the
`FIXME` traces, use the OS thread-local last-error slot, raise a real SEH exception, or execute
Wine's loader entry point. Stub calls return the exception data instead of raising the
non-continuable exception and looping forever. `DisableThreadLibraryCalls` is represented as a
boolean decision.

## Oracle and tests

`tests/edge_checks.rs` covers exports, signatures, importability, ordinal lookup, stub records,
DLL entrypoint reasons, and output/last-error boundaries. `tests/oracle_checks.rs` contains
vectors for the two C function bodies and all seven stub records. `tests/live_oracle.rs` checks
pinned source/build metadata, compares `winebuild --def` output for i386, x86_64, ARM and AArch64,
then runs a bounded Wine 11.22 probe. The probe checks name and ordinal lookup for every export
without invoking any stub, then safely calls `SnmpMgrOpen` and `SnmpMgrTrapListen`.
