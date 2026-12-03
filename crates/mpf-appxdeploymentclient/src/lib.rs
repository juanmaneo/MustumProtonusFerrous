//! Port of the portable logic in Wine's `dlls/appxdeploymentclient`: `main.c`, `package.c`, and the export table of
//! `appxdeploymentclient.spec`.
//!
//! Ported:
//! - `DllGetClassObject` and the class-id match in `DllGetActivationFactory`
//!   (`wcscmp` against `Windows.Management.Deployment.PackageManager`), and the `factory` out parameter:
//!   `dll_get_class_object`, `dll_get_activation_factory`
//! - `DllCanUnloadNow`: `dll_can_unload_now`. `main.c` has no body for it; the link takes winecrt0's default, which returns `S_FALSE`
//! - The 82 entries of `appxdeploymentclient.spec`: `EXPORTS`, `find_export`, `find_export_by_ordinal`
//! - `QueryInterface` IID tables of `IPackageManager`/`IPackageManager2` and `IActivationFactory`:
//!   `Guid`, the `IID_*` constants, `Iid::from_guid`, `View`, `PackageManager::query_interface`,
//!   `ActivationFactory::query_interface`
//! - `AddRef` / `Release` with the `LONG` count returned as `ULONG` and zero meaning `free`:
//!   `PackageManager::add_ref`, `PackageManager::release`, `ActivationFactory::add_ref`,
//!   `ActivationFactory::release`
//! - `factory_ActivateInstance` success and `E_OUTOFMEMORY` paths: `ActivationFactory::activate_instance`
//! - The NULL argument check in `package_manager_FindPackagesByNamePublisher`:
//!   `find_packages_by_name_publisher`
//! - The typed failures `DeploymentError`, and the `HRESULT` each one maps to
//! - `HRESULT` values from `winerror.h`, and `SUCCEEDED`: `hresult`
//!
//! Skipped:
//! - `WindowsGetStringRawBuffer` HSTRING storage: the class id is a UTF-16 slice, and `None` is a NULL HSTRING.
//! - COM vtable dispatch (`IActivationFactory_QueryInterface`, `IInspectable_*`) and the
//!   `DEFINE_IINSPECTABLE` delegation macro: the Rust methods are called directly.
//! - `calloc` and `free`: the OOM outcome is an input, and dropping the object replaces `free`.
//! - `FIXME`/`TRACE` output and `debugstr_*` helpers.
//! - `DllGetClassObject` arguments (`clsid`, `riid`, `out`): the C body ignores them.
//! - The `E_NOTIMPL` stubs of `IPackageManager`, `IPackageManager2`, and `IActivationFactory`
//!   are modelled as `StubExport` values rather than ported logic.
//! - The 79 `stub` spec entries: the Wine source has no body for them. winebuild points each one at
//!   `__wine_spec_unimplemented_stub`, which raises a non-continuable `EXCEPTION_WINE_STUB` and never returns.
//!   They are modelled as `EXPORTS` data plus `Export::stub_exception`, which reports that exception code.

mod dll;
mod error;
mod exports;
mod factory;
mod guid;
mod hresult;
mod package_manager;
mod query;
mod refcount;
mod stub;

pub use dll::{
    dll_can_unload_now, dll_get_activation_factory, dll_get_class_object, PACKAGE_MANAGER_CLASS,
};
pub use error::DeploymentError;
pub use exports::{
    find_export, find_export_by_ordinal, Export, ExportKind, EXCEPTION_WINE_STUB, EXPORTS,
};
pub use factory::ActivationFactory;
pub use guid::{
    Guid, IID_IACTIVATION_FACTORY, IID_IAGILE_OBJECT, IID_IINSPECTABLE, IID_IPACKAGE_MANAGER,
    IID_IPACKAGE_MANAGER2, IID_IUNKNOWN,
};
pub use hresult::{
    succeeded, CLASS_E_CLASSNOTAVAILABLE, E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL, E_OUTOFMEMORY,
    HRESULT, S_FALSE, S_OK,
};
pub use package_manager::{find_packages_by_name_publisher, PackageManager};
pub use query::{Iid, View};
pub use stub::StubExport;

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
