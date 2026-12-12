# Wine `msctfmonitor.dll` port status

Reference: Wine 11.22 sources pinned under `target/wine`: `dlls/msctfmonitor/{Makefile.in,
msctfmonitor.spec,main.c}`, `dlls/ntdll/exception.c`, and the shared `libs/winecrt0` defaults.

## Coverage

| Wine behavior | Rust model |
| --- | --- |
| `InitLocalMsCtfMonitor` | Returns `E_FAIL` for every `DWORD` flags value |
| `DllCanUnloadNow` | Wine CRT default returns `S_FALSE` |
| `DllRegisterServer` / `DllUnregisterServer` | Wine CRT defaults return `S_OK`; the module declares no `WINE_REGISTRY` resources |
| Default `DllMain` | Returns TRUE and disables thread notifications only on `DLL_PROCESS_ATTACH` |
| `@ stub` exports | Exact `EXCEPTION_WINE_STUB` code, noncontinuable flag, two parameters, module and function names |
| `msctfmonitor.spec` | All seven exports, automatic ordinals, signature, stdcall stack size and private policy |
| `Makefile.in` | `msctfmonitor.dll` built from `main.c` |

The safe Rust model returns a `StubException` record instead of entering Wine's noncontinuable
`RtlRaiseException` loop. The live probe registers a vectored exception handler and verifies all
three stub exports raise the expected record in Wine 11.22.

## Oracle and tests

`cargo test -p mpf-msctfmonitor` runs source and `winebuild --def` comparisons for i386, x86_64,
ARM and AArch64, unit tests seeded from the Wine C bodies, and bounded runtime probes against the
installed i386 Wine DLL. The probes check every export by name and ordinal, the non-stub return
values, and all three stub exception records. Temporary DLLs, prefixes, executables and logs remain
under `target/msctfmonitor-live-oracle/`.
