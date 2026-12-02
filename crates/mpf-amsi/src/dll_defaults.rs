//! Default bodies that winecrt0 links into every DLL, and which amsi.dll uses because
//! `dlls/amsi/main.c` does not define them: `DllMain` (`libs/winecrt0/dll_main.c`),
//! `DllCanUnloadNow` (`libs/winecrt0/dll_canunload.c`), and `DllRegisterServer` /
//! `DllUnregisterServer` (`libs/winecrt0/dll_register.c`), which call
//! `__wine_register_resources` / `__wine_unregister_resources` (`libs/winecrt0/register.c`).

use crate::api::{Hresult, S_OK};

/// `S_FALSE` from `include/winerror.h`.
pub const S_FALSE: Hresult = 1;
/// `E_NOINTERFACE` (0x80004002) from `include/winerror.h`.
pub const E_NOINTERFACE: Hresult = 0x8000_4002_u32 as i32;

/// `DLL_PROCESS_DETACH` from `include/winnt.h`.
pub const DLL_PROCESS_DETACH: u32 = 0;
/// `DLL_PROCESS_ATTACH` from `include/winnt.h`.
pub const DLL_PROCESS_ATTACH: u32 = 1;
/// `DLL_THREAD_ATTACH` from `include/winnt.h`.
pub const DLL_THREAD_ATTACH: u32 = 2;
/// `DLL_THREAD_DETACH` from `include/winnt.h`.
pub const DLL_THREAD_DETACH: u32 = 3;

/// `WINE_REGISTRY` resources linked into amsi.dll.
///
/// `dlls/amsi/Makefile.in` lists only `main.c`, so there are none.
pub const AMSI_REGISTRY_RESOURCES: &[&str] = &[];

/// What winecrt0's default `DllMain` does for one `reason`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DllMainOutcome {
    /// The `BOOL` that `DllMain` returns.
    pub result: bool,
    /// Whether `DllMain` calls `DisableThreadLibraryCalls(inst)`.
    pub disables_thread_library_calls: bool,
}

/// Models `DllMain` from `libs/winecrt0/dll_main.c`.
///
/// The C body disables thread notifications on `DLL_PROCESS_ATTACH` and returns `TRUE` for
/// every reason. The `__wine_init_so_dll` call that `__wine_spec_dll_entry` makes on attach
/// is Unix-side loader setup and is not modelled.
#[must_use]
pub fn dll_main(reason: u32) -> DllMainOutcome {
    DllMainOutcome {
        result: true,
        disables_thread_library_calls: reason == DLL_PROCESS_ATTACH,
    }
}

/// The `IRegistrar` methods that `register_resource` in `libs/winecrt0/register.c` calls.
pub trait Registrar {
    /// `IRegistrar_StringRegister`.
    fn string_register(&mut self, script: &str) -> Hresult;
    /// `IRegistrar_StringUnregister`.
    fn string_unregister(&mut self, script: &str) -> Hresult;
}

/// `DllCanUnloadNow` from `libs/winecrt0/dll_canunload.c`: always `S_FALSE`.
#[must_use]
pub fn dll_can_unload_now() -> Hresult {
    S_FALSE
}

fn run_resources(
    resources: &[&str],
    registrar: Option<&mut dyn Registrar>,
    register: bool,
) -> Hresult {
    // `info.result` starts as S_OK, so an empty resource list never creates a registrar.
    if resources.is_empty() {
        return S_OK;
    }
    // `create_registrar` sets E_NOINTERFACE when atl100.dll or AtlCreateRegistrar is missing.
    let Some(registrar) = registrar else {
        return E_NOINTERFACE;
    };
    let mut result = S_OK;
    for script in resources {
        result = if register {
            registrar.string_register(script)
        } else {
            registrar.string_unregister(script)
        };
        // The enumeration callback returns SUCCEEDED(result), so a failure stops it.
        if result < 0 {
            break;
        }
    }
    result
}

/// Models `__wine_register_resources`: registers each resource in order.
///
/// Returns the HRESULT of the last call and stops at the first failure. `registrar` is used
/// only when `resources` is non-empty; passing `None` then models a failed `create_registrar`.
#[must_use]
pub fn wine_register_resources(
    resources: &[&str],
    registrar: Option<&mut dyn Registrar>,
) -> Hresult {
    run_resources(resources, registrar, true)
}

/// Models `__wine_unregister_resources`: like [`wine_register_resources`] but unregisters.
#[must_use]
pub fn wine_unregister_resources(
    resources: &[&str],
    registrar: Option<&mut dyn Registrar>,
) -> Hresult {
    run_resources(resources, registrar, false)
}

/// `DllRegisterServer` for amsi.dll: registers [`AMSI_REGISTRY_RESOURCES`], which is none.
///
/// The registrar is never created, because there are no resources to register.
#[must_use]
pub fn dll_register_server() -> Hresult {
    wine_register_resources(AMSI_REGISTRY_RESOURCES, None)
}

/// `DllUnregisterServer` for amsi.dll: unregisters [`AMSI_REGISTRY_RESOURCES`], which is none.
#[must_use]
pub fn dll_unregister_server() -> Hresult {
    wine_unregister_resources(AMSI_REGISTRY_RESOURCES, None)
}
