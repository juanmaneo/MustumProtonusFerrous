# Wine `avrt.dll` port status

Reference: Wine 11.22 (`target/wine/VERSION`, source revision `9f8c4ae`):
`dlls/avrt/{Makefile.in,avrt.spec,main.c}`, `libs/winecrt0/dll_main.c`, and Wine's shared spec-stub exception implementation.

## Coverage

| Wine behavior | Rust model |
| --- | --- |
| Four `AvSetMm*ThreadCharacteristics*` entries | ANSI/Wide wrappers, Wine ACP conversion boundary, validation order, exact error codes, fixed handle, and unchanged index out-parameter |
| `AvQuerySystemResponsiveness` | Returns `FALSE` without changing last error or the output value |
| `AvRevertMmThreadCharacteristics` and `AvSetMmThreadPriority` | Always return `TRUE` and preserve last error |
| Seven ordering-group `@ stub` exports | Exact `EXCEPTION_WINE_STUB` code, noncontinuable flag, two parameters, `avrt.dll` module name and export name |
| Complete `avrt.spec` table | All 14 names, automatic ordinals, signatures, i386 stack sizes, and private import-library policy |
| Default Wine `DllMain` | Returns `TRUE`; disables thread notifications only for process attach |
| Build metadata | `avrt.dll`, import library name `avrt`, and `user32` dependency |

`AnsiArg` represents the result of the shared `MultiByteToWideChar(CP_ACP, ...)`/allocation step so this crate does not hard-code a machine-specific ANSI code page or duplicate NLS. It distinguishes NULL, converted input and allocation failure; the A exports' wrapper ordering and error behavior are modeled. Diagnostic `FIXME` traces are omitted.

## Oracle and tests

`cargo test -p mpf-avrt` checks the pinned Wine source and build metadata, `winebuild --def` output for i386, x86_64, ARM and AArch64, and a bounded live i386 probe against installed Wine 11.22. The probe resolves all exports by name and ordinal; tests A/W argument validation, return values, last-error preservation, output preservation, and all seven stub exceptions. Generated executables, DLL copies, Wine prefixes and logs remain under `target/avrt-live-oracle/`.
