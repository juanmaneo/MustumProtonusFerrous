//! Port of the `DllGetClassObject` and `DllGetActivationFactory` bodies in Wine's `dlls/appxdeploymentclient/main.c`,
//! and of the `DllCanUnloadNow` that the DLL links from `libs/winecrt0`.

use crate::error::DeploymentError;
use crate::factory::ActivationFactory;
use crate::hresult::{HRESULT, S_FALSE, S_OK};
use crate::query::Iid;

/// `RuntimeClass_Windows_Management_Deployment_PackageManager`.
pub const PACKAGE_MANAGER_CLASS: &str = "Windows.Management.Deployment.PackageManager";

/// `DllGetClassObject`: no class objects are provided, so the result is always `CLASS_E_CLASSNOTAVAILABLE`.
pub fn dll_get_class_object() -> HRESULT {
    DeploymentError::ClassNotAvailable.hresult()
}

/// `DllGetActivationFactory`. The class id is compared with `wcscmp`, so it ends at the first NUL.
/// On a match, the static factory is queried for `IActivationFactory`, which adds a reference, and it is
/// returned as the `factory` out parameter. Otherwise the out parameter is `NULL`.
pub fn dll_get_activation_factory<'a>(
    factory: &'a ActivationFactory,
    class_id: Option<&[u16]>,
) -> (HRESULT, Option<&'a ActivationFactory>) {
    let handed_out = class_id_is_package_manager(class_id)
        && factory.query_interface(Iid::ActivationFactory).is_ok();
    if handed_out {
        (S_OK, Some(factory))
    } else {
        (DeploymentError::ClassNotAvailable.hresult(), None)
    }
}

/// `DllCanUnloadNow`. `main.c` has no body for it. The link takes the default from `libs/winecrt0/dll_canunload.c`,
/// which returns `S_FALSE`: the DLL reports that it cannot be unloaded.
pub fn dll_can_unload_now() -> HRESULT {
    S_FALSE
}

/// `WindowsGetStringRawBuffer` followed by `wcscmp`. A NULL `HSTRING` reads as the empty string.
fn class_id_is_package_manager(class_id: Option<&[u16]>) -> bool {
    class_id.is_some_and(|buffer| {
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        buffer[..end]
            .iter()
            .copied()
            .eq(PACKAGE_MANAGER_CLASS.encode_utf16())
    })
}
