# Wine acledit port status

The separate [native runtime](../mpf-acledit-runtime/PORTING.md) is **source-owned
API complete on x86/x64 only**, matching 113 live Wine 11.22 observations per DLL
in `target/acledit-runtime-live-oracle/1256057/` (x64) and `1257468/` (x86).
The original 87 rows cover exports, attach behavior, native stub payloads and
controls; a dedicated Clang caller-SEH probe adds 26 rows: 25 real
catches/finally/continuations (24 stub calls plus a local control), then a sentinel.
It covers all six stubs by name and ordinal, both normally and with a hook that
returns twice before raising, and checks persistent pointers, stack restoration
and continued DLL/process usability. There are 14 module-path proofs per side
across the two probes; `PRIVATE` policy is checked separately from PE lookup.

This is Wine-stub compatibility, **not ACL UI**. Debug logging is omitted and
native `kernel32` dependencies remain external. No native Windows, ARM or global
coverage-gate completion is claimed. The sections below describe this crate's
separate portable model, not the loadable runtime.

Reference: Wine 11.22, `dlls/acledit` (`main.c`, `acledit.spec`, `Makefile.in`).
The reference directory has no `tests/` directory, so there are no conformance cases to seed.

The Wine DLL is almost entirely stubs. Its one C function, `FMExtensionProcW`, only traces
and returns 0; six entries in the spec are `stub`s. Wine 11.22's `winebuild --def` marks those
six stub exports `PRIVATE`, as well as the spec's `-private` `DllMain`. All seven are present in
the PE export table and reachable through `GetProcAddress`, but omitted from ordinary import
libraries. This crate is a **headless model** of that behavior, not a loadable DLL.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `main.c` | `FMExtensionProcW` traces with `FIXME` and returns 0 | `fm_extension_proc_w` returns 0 for every argument; the trace is not ported |
| `acledit.spec` | Eight PE exports: stubs 1, 2, 3, 6, 7, 8; `FMExtensionProcW` (4); `DllMain` (5) | `SPEC_ENTRIES` preserves exact `long`/`ptr` arguments; PE export and import ordinal lookups are distinct; ordinal dispatch models all eight entries; only `FMExtensionProcW` is importable |
| `Makefile.in` | Module `acledit.dll` | `MODULE_FILE_NAME` |
| `libs/winecrt0/dll_main.c` | Default `DllMain`: returns TRUE; `DisableThreadLibraryCalls` on `DLL_PROCESS_ATTACH` | `dll_main`, which returns the decision to disable thread calls |
| `libs/winecrt0/stub.c` | `__wine_spec_unimplemented_stub` raises `EXCEPTION_WINE_STUB` (`0x80000100`), `EXCEPTION_NONCONTINUABLE`, with module and function names | `unimplemented_stub`, `export_stub`, `export_stub_by_ordinal`, `call_export_by_ordinal` |
| `tools/winebuild` | Emits `-private` and `stub` entries in the PE export table as `PRIVATE`, omits them from import libraries; stub calls raise the Wine exception | The generated `.def` policy is modeled separately from PE export lookup; module name and stub arguments are modeled |

The callable C logic is represented as a safe Rust model, not as a complete DLL. The `FIXME`
trace, Windows loader/PE behavior, `DisableThreadLibraryCalls`, and actual SEH exception raising
are not executed; see the portable-model boundaries below.

## Portable-model boundaries

- `FMExtensionProcW` ignores its arguments, as the C body does. Arguments are integers
  (`usize`, `usize`, `isize`) and are never dereferenced. The `FIXME` trace is skipped.
- `__wine_spec_unimplemented_stub` never returns in C. The port returns the exception it would
  raise. `RaiseException`, SEH and the endless `for (;;)` loop are not reproduced.
- `DisableThreadLibraryCalls` is an OS call and is not executed. `dll_main` returns only the
  decision to make it. The `inst` and `reserved` arguments of `DllMain` are unused.
- `acledit.spec` is modeled as a Rust table. No PE file or loader is involved. Wine's generated
  `.def` marks `-private` entries and `stub` exports non-importable, not absent from the PE export
  table; ordinal 5 dispatch is modeled for direct export access. The exact `long`/`ptr` signature
  is retained, with i386 stack byte counts exposed as metadata.
- The `LONG` return value is an `i32`. `BOOL` is a `bool`.

## Tests and sources

| Test | Coverage |
| --- | --- |
| `src/oracle_checks.rs` | Vectors from compiling the verbatim C bodies of `main.c`, `dll_main.c` and `stub.c` (20 rows) |
| `src/edge_checks.rs` | Reason boundaries, extreme arguments, stub table and every `u16` ordinal |
| `tests/export_resolution.rs` | PE export names and their agreement with `SPEC_ENTRIES` |
| `tests/spec_table.rs` | Spec signatures, PE-export vs importability distinction (including Wine's `PRIVATE` stub rows), dispatch, and errors |
| `tests/live_oracle.rs` | Wine 11.22 source/build metadata, four architecture `.def` files, and bounded live export lookup/call checks |

The source-level C oracle harness is not kept in the repository. The existing `oracle_checks.rs`
records 20 vectors from that harness (the three C bodies were shimmed to record
`DisableThreadLibraryCalls` and `RaiseException`); its previous run used
`gcc -fsanitize=address,undefined -g` and reported no sanitizer findings.

Earlier static inspection with `objdump -p` of a compiled Wine oracle at
`target/oracle/wine-build/dlls/acledit/x86_64-windows/acledit.dll` showed eight PE
export names, including `DllMain` at ordinal 5, and imports for
`DisableThreadLibraryCalls` and `RaiseException`. This confirms export-table shape and the
`-private` distinction; it is not a runtime conformance run of this Rust crate. Wine's
`winebuild.man.in` documents `-private` as accessible through `GetProcAddress` but not importable.
