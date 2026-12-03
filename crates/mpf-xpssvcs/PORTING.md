# Wine xpssvcs port status

Reference: Wine 11.22, `dlls/xpssvcs`. This directory contains no C sources. It has only
`Makefile.in` and `xpssvcs.spec`, and every export in the spec is `@ stub`. This Rust crate is
therefore a **headless export-contract model**: it reproduces the declared exports and what
each stub does when called. It does not implement any xpssvcs functionality, because Wine
does not implement any.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `Makefile.in` | Module name `xpssvcs.dll`; no `SOURCES` (no build inputs) | `MODULE`, `BUILD_INPUTS = 0` |
| `xpssvcs.spec` | Nine `@ stub` exports, in declaration order | `STUB_EXPORTS`, `EXPORT_DECLARATIONS`, `STUB_DECLARATIONS` |
| `xpssvcs.spec` (winebuild stub generation, `tools/winebuild/import.c`) | Each stub calls `__wine_spec_unimplemented_stub(spec file name, export name)` | `invoke_export`, `unimplemented_stub`, `StubException` |
| `dlls/ntdll/exception.c`: `__wine_spec_unimplemented_stub` | Raises `EXCEPTION_WINE_STUB` (`0x80000100`), `EXCEPTION_NONCONTINUABLE`, two parameters (module, function); never returns | Returns the record instead of raising it |

No export has a body. The nine functions named in the spec are not implemented in Wine, so
none is implemented here. Behavior is not inferred from the export names.

## Portable-model boundaries

- Unknown or inexact names (case-sensitive) return `None` from `invoke_export`.
- Wine's C function loops on `RtlRaiseException` and never returns. The port returns the
  `StubException` record for the caller to inspect.
- `ExceptionRecord` (always NULL in Wine) and `ExceptionAddress` (address of the stub
  function) are not modelled.
- `FIXME` tracing and OS exception delivery are skipped; they have no state.

## Tests and sources

- `tests/export_contract.rs`: module name, export table order, and declaration counts, from
  `xpssvcs.spec` and `Makefile.in`.
- `tests/stub_exception.rs`: exception codes from `winternl.h`/`winnt.h`, the record layout
  from `ntdll/exception.c`, name pass-through, and that every declared export raises the
  stub record.

Wine's `dlls/xpssvcs/tests` directory does not exist, so there are no Wine conformance cases
to seed. The expectations come from the spec, winebuild, and ntdll sources listed above. The
tests do not execute Wine.
