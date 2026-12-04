# Wine AMSI port status

## Scope and available evidence

Wine version is 11.22 (`target/wine/VERSION`). The checkout includes
`target/wine/include/amsi.idl` and the referenced `target/wine/libs/winecrt0` sources, but
`target/wine/dlls/amsi/` is empty: `main.c`, `amsi.spec`, and `Makefile.in` are not available to
re-inspect here. `target/canon/amsi/` is also absent, and `target/tmp-amsi/` is empty. The
existing `src/oracle_checks.rs` contains 20 previously captured vectors, but the original oracle
harness cannot be rerun from this checkout.

Accordingly, this crate is a **partial, safe behavioral model**, not a full implementation of
Wine's AMSI DLL. The API declarations below are grounded in the checked-in `amsi.idl`; the
function-body expectations are those recorded by the existing source/oracle-derived vectors and
port notes, rather than a fresh inspection of the missing `main.c` and `amsi.spec`.

## Modeled behavior

| Export/source | Recorded behavior | Rust coverage |
| --- | --- | --- |
| `AmsiInitialize` | Stores `0xdeadbeef` through the context output and returns `S_OK`; the app-name input does not affect the result | `amsi_initialize`, `try_amsi_initialize` |
| `AmsiOpenSession` | Stores `0xdeadbeef` through the session output and returns `S_OK`; context input does not affect the result | `amsi_open_session`, `try_amsi_open_session` |
| `AmsiCloseSession` | No result or state change | `amsi_close_session` |
| `AmsiScanBuffer` | Stores `AMSI_RESULT_NOT_DETECTED` and returns `S_OK`; context, buffer, length, content name, and session do not affect the modeled result | `amsi_scan_buffer`, `try_amsi_scan_buffer` |
| `AmsiScanString` | Stores `AMSI_RESULT_NOT_DETECTED` and returns `S_OK`; context, strings, and session do not affect the modeled result | `amsi_scan_string`, `try_amsi_scan_string` |
| `AmsiUninitialize` | No result or state change | `amsi_uninitialize` |
| `include/amsi.idl` | Declares the six functions' parameter shapes and AMSI result values | Safe Rust entry points and constants in `src/api.rs` |
| `libs/winecrt0/dll_main.c` | `DllMain` returns `TRUE`, and calls `DisableThreadLibraryCalls` on process attach | `dll_main` reports the call as a flag; it does not perform it |
| `libs/winecrt0/dll_canunload.c` | `DllCanUnloadNow` returns `S_FALSE` | `dll_can_unload_now` |
| `libs/winecrt0/dll_register.c`, `register.c` | Registration uses resources and an ATL registrar, returns the last HRESULT, and stops on failure | `wine_register_resources`, `wine_unregister_resources`, and the `Registrar` abstraction |
| `libs/winecrt0/stub.c` | Raises `EXCEPTION_WINE_STUB`, noncontinuable, with two exception arguments, in a loop | `wine_spec_unimplemented_stub`, `amsi_stub_exception` return the modeled record; they do not raise it or loop |

The AMSI-specific export classification and empty resource list in `spec.rs` and
`dll_defaults.rs` are retained from the existing port, but cannot be freshly checked against the
missing `amsi.spec` and `Makefile.in` in this checkout.

## Safe-model boundaries and unported behavior

- The function signatures use safe borrowed UTF-16/byte slices for pointer inputs and
  `Option<&mut _>` for nullable output pointers. They are not ABI-compatible declarations and do
  not model arbitrary, invalid, or aliased C pointers. Input values are accepted but not read.
- The C output writes are represented safely. For a NULL output pointer, Wine's unchecked store
  faults; the `try_*` Rust functions return `NullOutPointer` instead of crashing or invoking
  undefined behavior. The stored vectors include a sanitizer fault for `AmsiInitialize(NULL)`;
  the other NULL-output checks are source-pattern-derived, not separate oracle captures.
- The crate does not reproduce Wine's `FIXME` diagnostics, loader work, or actual
  `DisableThreadLibraryCalls` side effect. It does not build or register a Windows DLL.
- Stub exports return an exception description. They do not call `RaiseException`, preserve the
  C stack/exception machinery, or reproduce the non-returning re-raise loop.
- Resource registration is an abstract helper. It does not perform resource lookup, UTF-8
  conversion, module/environment replacements, COM object creation/release, or registry script
  interpretation. The crate's empty AMSI resource list is not verifiable from the missing
  `Makefile.in`.
- `amsi.spec` and winebuild were unavailable for rechecking export ordinals, export
  classification, and i386 decoration rules. The checked-in tests for those tables are
  source-derived/hand-derived expectations, not Wine runtime oracle results.

## Tests and oracle evidence

- `src/oracle_checks.rs` records the 20 prior oracle rows: initialize/open, close/uninitialize,
  buffer/string scan, and four stub exports. Those vectors are retained and now pass the declared
  input values into the safe Rust API.
- `src/edge_checks.rs` covers out-value overwrite boundaries, NULL out-pointer modeling, result
  constants, and the retained export/signature tables. Non-oracle-derived expectations are
  identified in test comments.
- `tests/api_out_pointers.rs`, `tests/dll_default_exports.rs`, and `tests/stub_exports.rs` cover
  the public safe API, modeled winecrt0 defaults, and stub classification.
- The captured C oracle and Wine AMSI component source are unavailable in the current checkout,
  so neither was rerun or independently compared during this port update.
