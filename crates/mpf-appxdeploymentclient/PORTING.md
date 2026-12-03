# Wine appxdeploymentclient port status

Reference: Wine 11.22, `dlls/appxdeploymentclient`. The DLL has three real C sources and one
spec file: `main.c` (class entry points), `package.c` (the `Windows.Management.Deployment.PackageManager`
runtime class), `private.h`, and `appxdeploymentclient.spec` (82 exports). It has no `tests/` directory,
so there are no Wine test cases to seed from. This Rust crate is a **headless model** of the
logic, not a COM DLL replacement. Its status is `partial`; see the open items below.

## Inventory and coverage

| Wine source | Real behavior | Rust coverage |
| --- | --- | --- |
| `main.c` `DllGetClassObject` | Always `CLASS_E_CLASSNOTAVAILABLE` (the arguments are ignored) | `dll_get_class_object` |
| `main.c` `DllGetActivationFactory` | `WindowsGetStringRawBuffer` + `wcscmp` against the PackageManager class; QI on the static factory; `*factory` set to the factory or NULL | `dll_get_activation_factory`, which returns `(HRESULT, Option<&ActivationFactory>)` |
| `main.c` / winecrt0 `DllCanUnloadNow` | No body in `main.c`; winecrt0 default returns `S_FALSE` | `dll_can_unload_now` |
| `package.c` `package_manager_QueryInterface` | `IUnknown`/`IInspectable`/`IAgileObject`/`IPackageManager` select view 1; `IPackageManager2` selects view 2; anything else `E_NOINTERFACE`; a successful query AddRefs | `PackageManager::query_interface`, `View`, `Iid::from_guid` |
| `package.c` `package_manager_AddRef` / `Release` | `InterlockedIncrement`/`Decrement` on one shared `LONG`; `Release` at zero calls `free` | `PackageManager::add_ref`, `release` (zero is returned, the caller drops the object) |
| `package.c` `package_manager_FindPackagesByNamePublisher` | `E_INVALIDARG` if either `HSTRING` is NULL, else `E_NOTIMPL` | `find_packages_by_name_publisher` |
| `package.c` 31 direct `E_NOTIMPL` bodies (18 `IPackageManager`, 10 `IPackageManager2`, 3 `IActivationFactory`) | FIXME plus `E_NOTIMPL` | `StubExport` (`result()` is `E_NOTIMPL`) |
| `package.c` `IPackageManager2` `GetIids`/`GetRuntimeClassName`/`GetTrustLevel` | `DEFINE_IINSPECTABLE` delegation to the `IPackageManager` bodies, which return `E_NOTIMPL` | `StubExport` (3 entries) |
| `package.c` `factory_QueryInterface` / `AddRef` / `Release` | `IUnknown`/`IInspectable`/`IActivationFactory` accepted; AddRef/Release on the static factory; Release does not free | `ActivationFactory::query_interface`, `add_ref`, `release` |
| `package.c` `factory_ActivateInstance` | `calloc` failure gives `E_OUTOFMEMORY` and NULL; success creates a manager with `ref = 1` | `ActivationFactory::activate_instance(alloc_succeeds)` |
| `appxdeploymentclient.spec` (82 entries) | 79 `stub` entries with no Wine body; 3 `stdcall` entries (`DllCanUnloadNow`, `DllGetActivationFactory`, `DllGetClassObject`) | `EXPORTS`, `find_export`, `find_export_by_ordinal`, `Export::stub_exception` |
| `classes.idl` / IID constants | Six IIDs from the IDL `uuid` attributes | `Guid`, `IID_*` |
| `private.h` / `winerror.h` | HRESULT values used by the bodies | `hresult`, `DeploymentError` |

Behaviors not in this table are not implemented in Wine and are not invented here: the
`IPackageManager`/`IPackageManager2` method bodies are only `FIXME` + `E_NOTIMPL`, and no
`IAsyncOperation`, `IPackage`, or `IUriRuntimeClass` code exists in this directory.

## Portable-model boundaries

- **Static factory identity.** Wine has one process-wide `package_manager_factory`. The Rust
  model takes the factory as a caller-held `&ActivationFactory`. Repeated calls on one instance
  match the C refcount sequence; a separate instance stands for a separate process-wide object.
- **Handed-out references.** `dll_get_activation_factory` returns a borrow, not an owned COM
  pointer. The QI still performs the AddRef, so the count matches C, but nothing ties it to a
  Release. The caller must call `ActivationFactory::release` to balance it.
- **`free` on zero.** `PackageManager::release` returns 0 and does not free. Dropping the Rust
  value replaces `free`. `ActivationFactory` is never freed in C and is not dropped by the port.
- **Shared count.** The `IPackageManager` and `IPackageManager2` views share one count, as in C.
- **Vtables.** COM vtable dispatch (`IActivationFactory_QueryInterface`, `IInspectable_*`) and the
  `DEFINE_IINSPECTABLE` macro are not modelled. The Rust methods are called directly.
- **Stub bodies.** The `E_NOTIMPL` bodies are modelled as the `StubExport` table, not as methods.
  The 79 `stub` exports are `EXPORTS` data. `Export::stub_exception` reports the
  `EXCEPTION_WINE_STUB` code that winebuild's `__wine_spec_unimplemented_stub` raises.
- **Class id.** The `HSTRING` is a UTF-16 slice. `wcscmp` stops at the first NUL. A NULL `HSTRING`
  reads as the empty string and does not match.
- **Allocation.** The OOM outcome of `calloc` is an input (`alloc_succeeds`).
- **Skipped.** `FIXME`/`TRACE` output, `debugstr_*` helpers, the `DllGetClassObject` arguments,
  and the `HSTRING` storage itself.

## Open items (why the status is `partial`)

1. The process-wide static factory identity is replaced by a caller-held instance (see above).
2. The reference returned by `DllGetActivationFactory` has no owning release (see above).

## Tests and oracle rows

- Public-API tests: `tests/activation.rs` (factory out pointer, refcount, activation, QI),
  `tests/errors.rs`, `tests/exports.rs` (`stub_exception` for all 79 stubs and `None` for the three
  stdcall exports, `find_export`), and `tests/guid.rs` (IDL uuids, `Iid::from_guid`).
- `src/oracle_checks.rs` contains `oracle_*` tests. Their rows were derived by hand from the C
  source and checked against the IDL and headers. They are **not** a differential run against
  a captured Wine output, and no `target/canon` capture exists for this crate.
- `src/edge_checks.rs` contains edge-case tests: refcount wrap, NULL and embedded-NUL class ids,
  and repeated activation.
- Wine has no `tests/` directory for this DLL, so no conformance cases were seeded from it.
