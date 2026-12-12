# Wine `inkobj.dll` port status

Reference: Wine 11.22 sources pinned under `target/wine` (`dlls/inkobj/Makefile.in`,
`inkobj.spec`, `inkobj.c`, `inkobj_internal.h`, and the shared `libs/winecrt0` default entrypoint,
unload and registration code).

## Coverage

| Wine behavior | Rust model |
| --- | --- |
| `DllGetClassObject` | Always returns `CLASS_E_CLASSNOTAVAILABLE` and does not modify `ppv` |
| `DllCanUnloadNow` | Wine CRT default always returns `S_FALSE` |
| `DllRegisterServer` / `DllUnregisterServer` | Wine CRT defaults return `S_OK`; `inkobj.dll` declares no `WINE_REGISTRY` resource to process |
| Default `DllMain` | Returns TRUE and disables thread notifications only on `DLL_PROCESS_ATTACH` |
| `inkobj.spec` | All four exports, ordinals, stdcall argument sizes and `PRIVATE` import policy |
| `Makefile.in` | Module `inkobj.dll` and source `inkobj.c` |

The portable model omits the diagnostic `FIXME` trace and native `WINAPI` ABI. The live probe
checks all four exports by name and ordinal, invokes every function safely, and does not modify the
registry because the DLL has no registration resources.

## Oracle and tests

Unit tests cover class/interface ID boundaries, exports and their import policy, Wine CRT default
return values, and `DllMain` reason boundaries. `tests/live_oracle.rs` verifies source and build
metadata, compares `winebuild --def` output for i386, x86_64, ARM and AArch64, and runs a bounded
Wine 11.22 runtime probe.
