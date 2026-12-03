# Wine amsi port status

Reference: Wine 11.22, `dlls/amsi`. The directory has no `tests/` subdirectory, so there
are no Wine conformance tests to seed from. The Wine source is small: `main.c` (six
exported functions with bodies), `amsi.spec` (exports), and `Makefile.in` (one source file,
no resources). This crate is a **headless model** of that source, not a replacement COM DLL.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `main.c` `AmsiInitialize` | Stores `(HAMSICONTEXT)0xdeadbeef` through `context`, returns `S_OK`. `appname` only reaches `FIXME` | `amsi_initialize`, `try_amsi_initialize` |
| `main.c` `AmsiOpenSession` | Stores `(HAMSISESSION)0xdeadbeef` through `session`, returns `S_OK` | `amsi_open_session`, `try_amsi_open_session` |
| `main.c` `AmsiCloseSession` | No-op after `FIXME` | `amsi_close_session` |
| `main.c` `AmsiScanBuffer` | Stores `AMSI_RESULT_NOT_DETECTED` through `result`, returns `S_OK`. Buffer, length, and name are only traced | `amsi_scan_buffer`, `try_amsi_scan_buffer` |
| `main.c` `AmsiScanString` | Stores `AMSI_RESULT_NOT_DETECTED` through `result`, returns `S_OK`. Arguments are only traced | `amsi_scan_string`, `try_amsi_scan_string` |
| `main.c` `AmsiUninitialize` | No-op after `FIXME` | `amsi_uninitialize` |
| `main.c` NULL out pointers | Each store is unchecked, so NULL faults | `try_*` entry points return `NullOutPointer` |
| `amsi.spec` `@ stdcall` | Parameter types, argument counts, i386 stack bytes for the six implemented exports | `export_kind`, `stdcall_parameters`, `stdcall_argument_count`, `stdcall_stack_bytes_i386` |
| `amsi.spec` `@ stub` | `AmsiUacInitialize`, `AmsiUacScan`, `AmsiUacUninitialize`, `DllGetClassObject` raise `EXCEPTION_WINE_STUB` through `__wine_spec_unimplemented_stub` | `wine_spec_unimplemented_stub`, `amsi_stub_exception` |
| `amsi.spec` `-private` | `DllCanUnloadNow`, `DllRegisterServer`, `DllUnregisterServer` have no body in `main.c` and come from winecrt0 | `dll_can_unload_now`, `dll_register_server`, `dll_unregister_server` |
| `libs/winecrt0/dll_main.c` | `DllMain`: `DisableThreadLibraryCalls` on `DLL_PROCESS_ATTACH`, returns `TRUE` | `dll_main` (reports the flag) |
| `libs/winecrt0/register.c` | Resource loop for `WINE_REGISTRY` resources, stopping at the first failed HRESULT | `wine_register_resources`, `wine_unregister_resources`, `Registrar` |
| `Makefile.in` | `SOURCES = main.c` and no resources | `AMSI_REGISTRY_RESOURCES` is empty |

Every behavior of the amsi DLL's own code is ported. Inputs that `main.c` only traces are
accepted by the API and ignored, as in Wine. No behavior is inferred from export names.

## Portable-model boundaries

- `&mut` out parameters cannot be NULL. The `try_*` variants accept `Option<&mut _>` and
  return `NullOutPointer` for NULL, which models Wine's unchecked store (a crash).
- The C bodies keep no state. Context and session handles are always the fixed value
  `0xdeadbeef`, and no lifecycle is tracked.
- `DllMain`'s `DisableThreadLibraryCalls` call is reported as `disables_thread_library_calls`
  and not performed. Its effect is in the loader (`kernelbase`), not in amsi's source.
  `__wine_init_so_dll` on attach is Unix-side loader setup and is not modeled.
- Resource registration: amsi has no `WINE_REGISTRY` resources, so the registrar is never
  created. The ATL `IRegistrar` (`atl100.dll`) is the [`Registrar`] trait. Registry script
  contents and the real `create_registrar` failure codes are not modeled; a missing
  registrar maps to `E_NOINTERFACE`.
- Scan verdicts are always `AMSI_RESULT_NOT_DETECTED`. A real antimalware provider is out of
  scope, and the C body has no other verdict.
- `amsi.spec` gives no ordinals. winebuild assigns them, which was not verified here.
- The ntdll `RtlRaiseException` path is not part of the amsi DLL's code. The port models the
  winecrt0 `__wine_spec_unimplemented_stub`, which raises the same code and flags. The stub
  record is returned instead of looping forever.

## Tests and sources

- `src/oracle_checks.rs` holds vectors captured earlier by compiling the verbatim `main.c`
  and `stub.c` bodies under ASan/UBSan. The harness directory `target/canon/amsi/` is not
  present in this checkout, so those vectors were not re-run here.
- `src/edge_checks.rs` pins constants and spec tables; several expectations are
  hand-derived from `amsi.spec` and `include/winerror.h`, and are labeled as such.
- `tests/dll_default_exports.rs` covers the winecrt0 defaults, including the registration
  loop's stop-on-failure behavior.
- `tests/stub_exports.rs` covers `amsi_stub_exception` for each stub export and the
  implemented and unknown names.
- `tests/api_out_pointers.rs` covers the non-NULL and NULL out-pointer paths of the
  `try_*` entry points through the public API.

Coverage with `cargo llvm-cov -p mpf-amsi --no-cfg-coverage` is 100% of regions, lines,
and functions in every file.
