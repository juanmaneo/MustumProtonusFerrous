# Wine cdosys port status

Reference: Wine 11.22, `dlls/cdosys`. The directory has three files: `main.c`, `cdosys.spec`,
and `Makefile.in`. There is no `tests/` directory. `main.c` defines one function,
`DllGetClassObject`, and that function is a `FIXME` stub. The DLL implements no COM classes.
This Rust crate is a **headless model** of the DLL's reachable behavior, not a COM DLL.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `main.c` | `DllGetClassObject` ignores its arguments, never writes `obj`, and returns `CLASS_E_CLASSNOTAVAILABLE` | `dll_get_class_object` (full) |
| `cdosys.spec` | Four private stdcall exports; `DllGetClassObject` takes 3 arguments, the others 0 | `CDOSYS_EXPORTS` metadata |
| `libs/winecrt0/dll_main.c` (default `DllMain`; cdosys defines none) | Returns `TRUE` for every reason | `dll_main` |
| `libs/winecrt0/dll_canunload.c` | `DllCanUnloadNow` returns `S_FALSE` | `dll_can_unload_now` |
| `libs/winecrt0/dll_register.c`, `register.c` | `DllRegisterServer` / `DllUnregisterServer` return the result of enumerating `WINE_REGISTRY` resources, starting from `S_OK` | Empty resource set only: `dll_register_server`, `dll_unregister_server` return `S_OK` |

Wine's default `DllMain`, `DllCanUnloadNow`, and the register/unregister wrappers come from
`libs/winecrt0`, outside `dlls/cdosys`. They are ported because the built `cdosys.dll` exports
or runs them. The `dlls/cdosys` sources contain no other behavior, and no behavior is inferred
from the export names.

## Boundaries

- **`DllGetClassObject`:** Wine never creates a class factory or writes `obj`. The port takes
  `out_present` only to record the caller's pointer state. The argument has no effect on the result.
- **Register/unregister:** cdosys has no `.rc` file and no `WINE_REGISTRY` resources. The
  headless model therefore returns the initial `S_OK` from `__wine_(un)register_resources`.
  Wine's resource callback (ATL registrar loading, `IRegistrar` calls, and the
  stop-on-failure loop) is not modelled. If a `WINE_REGISTRY` resource is ever added to
  cdosys, this model must be extended before its result is trusted.
- **`DllMain`:** the Wine default returns `TRUE`. Its attach-time `DisableThreadLibraryCalls`
  call is OS work, not modelled. `__wine_init_so_dll` (the Unix-side init in
  `libs/winecrt0/dll_entry.c`) and the PE `DllMainCRTStartup` CRT initialiser tables
  (`libs/winecrt0/crt_dllmain.c`) are also not modelled. The CRT tables depend on the linked
  objects, which the cdosys source does not show.
- **Logging:** `debugstr_guid` and the `FIXME` trace are not modelled.
- **Stubs:** `cdosys.spec` lists no `stub` entries, so `__wine_spec_unimplemented_stub` does not apply.

No Wine-side execution was done for this change. Constants (`S_OK`, `S_FALSE`,
`CLASS_E_CLASSNOTAVAILABLE`, `DLL_*`) were checked against `include/winerror.h` and
`include/winnt.h`. The oracle rows in `src/oracle_checks.rs` cite a harness under
`target/canon/cdosys/` that is not present in this checkout, so they were not re-run.

## Tests

- `src/oracle_checks.rs`: vectors for the `DllGetClassObject`, `DllCanUnloadNow`, and
  register/unregister bodies (earlier harness; see the note in that file).
- `src/edge_checks.rs`: export metadata against `cdosys.spec`, plus consistency checks.
- `tests/dll_entry.rs`: the default `DllMain` returns `TRUE` for each `DLL_*` reason and for
  an unknown reason. It was written first and failed to compile (unresolved `dll_main`)
  before the implementation was added.

Wine has no `dlls/cdosys/tests`, so no conformance cases were seeded from a Wine test.
