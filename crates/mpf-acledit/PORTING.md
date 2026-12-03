# Wine acledit port status

Reference: Wine 11.22, `dlls/acledit` (`main.c`, `acledit.spec`, `Makefile.in`).
The reference directory has no `tests/` directory, so there are no conformance cases to seed.

The Wine DLL is almost entirely stubs. Its one C function, `FMExtensionProcW`, only traces
and returns 0. The other six exports are `stub` entries in the spec file. This crate is a
**headless model** of that behavior, not a loadable DLL.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `main.c` | `FMExtensionProcW` traces with `FIXME` and returns 0 | `fm_extension_proc_w` returns 0 for every argument; the trace is not ported |
| `acledit.spec` | Eight entries: stubs 1, 2, 3, 6, 7, 8; `FMExtensionProcW` (4); private `DllMain` (5) | `SPEC_ENTRIES`, lookups, `export_ordinal`, `resolve_export_target`, `call_export_by_ordinal` |
| `Makefile.in` | Module `acledit.dll` | `MODULE_FILE_NAME` |
| `libs/winecrt0/dll_main.c` | Default `DllMain`: returns TRUE; `DisableThreadLibraryCalls` on `DLL_PROCESS_ATTACH` | `dll_main`, which returns the decision to disable thread calls |
| `libs/winecrt0/stub.c` | `__wine_spec_unimplemented_stub` raises `EXCEPTION_WINE_STUB` (`0x80000100`), `EXCEPTION_NONCONTINUABLE`, with module and function names | `unimplemented_stub`, `export_stub`, `export_stub_by_ordinal`, `call_export_by_ordinal` |
| `tools/winebuild` | Stub call generation; `acledit.spec` becomes `acledit.dll` | Module name and stub arguments (checked against `main.c`, `set_dll_file_name`, and `import.c`) |

Nothing in the Wine source is left unported except the trace, OS calls, and the exception
mechanics listed below.

## Portable-model boundaries

- `FMExtensionProcW` ignores its arguments, as the C body does. Arguments are integers
  (`usize`, `usize`, `isize`) and are never dereferenced. The `FIXME` trace is skipped.
- `__wine_spec_unimplemented_stub` never returns in C. The port returns the exception it would
  raise. `RaiseException`, SEH and the endless `for (;;)` loop are not reproduced.
- `DisableThreadLibraryCalls` is an OS call and is not executed. `dll_main` returns only the
  decision to make it. The `inst` and `reserved` arguments of `DllMain` are unused.
- `acledit.spec` is modeled as a Rust table. No PE file, export directory, or loader is
  involved, and the spec's `stdcall` argument sizes are kept only as data.
- The `LONG` return value is an `i32`. `BOOL` is a `bool`.

## Tests and sources

| Test | Coverage |
| --- | --- |
| `src/oracle_checks.rs` | Vectors from compiling the verbatim C bodies of `main.c`, `dll_main.c` and `stub.c` (20 rows) |
| `src/edge_checks.rs` | Reason boundaries, extreme arguments, stub table and every `u16` ordinal |
| `tests/export_resolution.rs` | Public export names and their agreement with `SPEC_ENTRIES` |
| `tests/spec_table.rs` | Spec table contents, lookups, dispatch, and error messages |

The oracle harness is not kept in the repository. It was rebuilt for this port by copying
the three C bodies verbatim, shimming the Windows types, and recording `DisableThreadLibraryCalls`
and `RaiseException`. It was built with `gcc -fsanitize=address,undefined -g`, and all 20 rows
matched the oracle vectors with no sanitizer reports. To reproduce it, copy the bodies from
`target/repos/wine/dlls/acledit/main.c` and `target/repos/wine/libs/winecrt0/{dll_main,stub}.c`.

Gate used:

```
cargo test -p mpf-acledit
cargo fmt --all -- --check
cargo clippy -p mpf-acledit --all-targets -- -D warnings
cargo llvm-cov -p mpf-acledit --no-cfg-coverage --summary-only
```

Coverage is 100% for regions, functions and lines in every file of this crate.
