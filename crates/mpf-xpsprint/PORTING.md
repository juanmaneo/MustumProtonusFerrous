# Wine xpsprint port status

Reference: Wine 11.22, `dlls/xpsprint`. This directory contains only `Makefile.in` and
`xpsprint.spec`. It has no `.c` source and no `tests/` directory. Every export is a `stub`, so
Wine implements no XPS print job behavior. This Rust crate is a **headless model of the spec and
its stub contract**, not an XPS print implementation.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `xpsprint.spec` | Five exports: two ordinal-only `stub @` entries at ordinals 3 and 5, and three named `@ stub` exports (`DllMain`, `StartXpsPrintJob1`, `StartXpsPrintJob`) whose ordinals `winebuild` assigns | `EXPORTS`, `resolve_export` (names), `resolve_ordinal` (ordinals) |
| `xpsprint.spec` / `tools/winebuild` | Every stub calls `__wine_spec_unimplemented_stub(module, function)` with the module name and the export name, or the ordinal for nameless exports | `StubFunction`, `StubException`, `wine_spec_unimplemented_stub` |
| `dlls/ntdll/exception.c` | `__wine_spec_unimplemented_stub` raises `EXCEPTION_WINE_STUB` (non-continuable, two arguments) in a loop | Returns the record instead of looping |
| `Makefile.in` | `MODULE`, `VER_FILEDESCRIPTION_STR`, `VER_PRODUCTVERSION`, `EXTRADLLFLAGS` | `MODULE`, `FILE_DESCRIPTION`, `PRODUCT_VERSION`, `EXTRA_DLL_FLAGS` |

## Portable-model boundaries

- Ordinals are the values `winebuild` assigns. `assign_ordinals` in `tools/winebuild/parser.c`
  starts at the lowest explicit ordinal (3) and gives each unnumbered entry the first free slot.
  The table stores the results directly (DllMain=4, StartXpsPrintJob1=6, StartXpsPrintJob=7)
  instead of reimplementing `winebuild`. The supplied x86-64 PE32+ oracle DLL has base ordinal 3
  and five slots (3–7), with names only at ordinals 4, 6, and 7; ordinal-only entries cannot be
  queried by the name-based `stubprobe.exe`.
- A stub never returns in Wine. The port returns the `StubException` record that Wine raises,
  rather than looping. The record is the value a caller would observe, not a runtime fault.
- `resolve_export` and `resolve_ordinal` model loader lookup against the spec table only. They do
  not model `GetProcAddress`, export forwarding or DLL loading, which live outside this DLL.
- Nameless exports are reachable only by ordinal. Names are matched exactly, including case.
- The oracle DLL and probes supplied here are x86-64/PE32+. This verifies the spec exports and
  exception records for that architecture only; architecture-specific stub assembly and ABI details
  (stack adjustment, `nop` padding, CFI/SEH directives) are not modeled. Ordinals come from the
  architecture-independent spec/winebuild allocation, but other architecture DLLs were not checked.
- Not modeled: the version resource built from `VER_*` and the `-Wb,--prefer-native` link behavior.
  These are build artifacts rather than runtime behavior.
- No behavior is inferred from the export names. `StartXpsPrintJob` and its siblings have no
  Wine implementation, so the port does not model what they would do.

## Tests and sources

`tests/exports.rs` exercises the public API and was written before the
implementation. Its first run failed to compile because `EXPORTS`, the resolvers and the stub
record did not exist yet. Expectations come from `xpsprint.spec`, `Makefile.in`,
`tools/winebuild/parser.c` (`assign_ordinals`), `tools/winebuild/import.c` (`output_stubs`),
`dlls/ntdll/exception.c`, `include/winternl.h` (`EXCEPTION_WINE_STUB`) and `include/winnt.h`
(`EXCEPTION_NONCONTINUABLE`).

`tests/live_oracle.rs` runs the supplied Wine build and performs exact stdout comparisons against
all three named exports (`DllMain`, `StartXpsPrintJob1`, `StartXpsPrintJob`) using
`target/oracle/probes/stubprobe.exe`. It also runs
`target/oracle/probes/xpsprint/ordinalprobe.exe` to compare ordinal-only exports 3 and 5 and
`DllMain` by name. The direct `DllMain` call confirms the exported stub raises the recorded
exception; it does not establish the DLL loader entry-point behavior. A separate captured-vector
test keeps the expected exception fields explicit.
