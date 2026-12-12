# Wine `authz.dll` port status

Reference: Wine 11.22 (`target/wine/VERSION`, source revision `9f8c4ae`):
`dlls/authz/{Makefile.in,authz.c,authz.spec}` and Wine's shared spec-stub exception implementation.

## Coverage

| Wine behavior | Rust model |
| --- | --- |
| Seven `authz.c` exports | Always return `FALSE`, set last error to `ERROR_CALL_NOT_IMPLEMENTED` (120), and leave out-parameters unchanged |
| All 35 `@ stub` spec entries | Exact `EXCEPTION_WINE_STUB` code, noncontinuable flag, two parameters, `authz.dll` module name, and export name |
| Complete `authz.spec` table | All 42 names, spec-order ordinals, stdcall argument types/i386 byte counts, and private import-library policy |
| Name and ordinal dispatch | Implemented and stub behavior, plus explicit unknown-name/unknown-ordinal errors |
| Diagnostics | FIXME formatting is omitted; it has no return, last-error, or output effects |

The Rust model returns a record for Wine's noncontinuable exception rather than raising it. DLL
exports retain their exact Wine names and ordinals in metadata; this crate does not provide a native
Windows ABI DLL.

## Oracle and tests

`cargo test -p mpf-authz` verifies the pinned Wine source and Makefile/spec, `winebuild --def` output
for i386, x86_64, ARM and AArch64, and a bounded live i386 probe against installed Wine 11.22. The
probe resolves every export by name and ordinal, invokes all seven C stubs while checking return,
last-error and output preservation, and catches all 35 spec-stub exceptions. Generated executables,
DLL copies, Wine prefixes and logs remain under `target/authz-live-oracle/`.
