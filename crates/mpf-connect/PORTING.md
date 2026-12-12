# Wine `connect.dll` port status

Reference: Wine 11.22 sources pinned under `target/wine`: `dlls/connect/{Makefile.in,
connect.spec,main.c}`, `dlls/ntdll/exception.c`, and shared `libs/winecrt0` defaults.

## Coverage

| Wine behavior | Rust model |
| --- | --- |
| `IsInternetConnected` | Always returns `S_OK`; it does not probe network connectivity |
| `DllCanUnloadNow` | Wine CRT default always returns `S_FALSE` |
| Default `DllMain` | Returns TRUE and disables thread notifications only on `DLL_PROCESS_ATTACH` |
| Thirteen `@ stub` exports | Exact `EXCEPTION_WINE_STUB` code, noncontinuable flag, two parameters, `connect.dll` module name and export name |
| `connect.spec` | All fifteen exports, automatic ordinals and private import-library policy |
| `Makefile.in` | `connect.dll` built from `main.c` |

The portable model returns each stub's exception record rather than entering Wine's noncontinuable
`RtlRaiseException` loop. The live probe registers a vectored exception handler and verifies all
thirteen stubs against the installed Wine 11.22 DLL.

## Oracle and tests

`cargo test -p mpf-connect` checks Wine source, `winebuild --def` output for i386, x86_64, ARM and
AArch64, source-seeded runtime cases and a bounded live i386 DLL probe. The probe checks every export
by name and ordinal, ordinary return values, and every stub exception record. Temporary DLLs,
prefixes, executables and logs remain under `target/connect-live-oracle/`.
