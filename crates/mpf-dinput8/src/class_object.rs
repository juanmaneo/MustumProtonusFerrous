//! The class factory exposed by `DllGetClassObject` in `dlls/dinput/dinput.c`.

use crate::guid::{Guid, CLSID_DIRECT_INPUT8, IID_ICLASS_FACTORY, IID_IUNKNOWN};
use crate::hresult::{
    Hresult, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_NOINTERFACE, E_POINTER, S_OK,
};

/// Opaque identity for Wine's single static dinput8 class factory.
#[derive(Debug, PartialEq, Eq)]
pub struct ClassFactory;

/// Wine keeps one static class factory for `CLSID_DirectInput8`.
pub static DIRECT_INPUT8_CLASS_FACTORY: ClassFactory = ClassFactory;

/// Implements the behavior of `DllGetClassObject` for the dinput8 build.
///
/// The C function selects only `CLSID_DirectInput8`; the `DirectInputDevice` coclass from the IDL
/// is not selected by this function. For the recognized class, the factory's QI supports only
/// `IUnknown` and `IClassFactory`.
pub fn dll_get_class_object(
    clsid: &Guid,
    iid: &Guid,
    out: Option<&mut Option<&'static ClassFactory>>,
) -> Hresult {
    if *clsid != CLSID_DIRECT_INPUT8 {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let Some(out) = out else {
        // A NULL ppv dereferences in Wine's C implementation. E_POINTER is the safe portable
        // representation for this invalid ABI call.
        return E_POINTER;
    };

    if *iid == IID_IUNKNOWN || *iid == IID_ICLASS_FACTORY {
        *out = Some(&DIRECT_INPUT8_CLASS_FACTORY);
        S_OK
    } else {
        *out = None;
        E_NOINTERFACE
    }
}

/// Models `IClassFactory::CreateInstance` while leaving object allocation and QI injectable.
/// The C implementation rejects aggregation without touching `out`, then creates, queries, and
/// releases the temporary unknown in that order.
pub fn class_factory_create_instance<T, U>(
    outer_unknown: bool,
    out: Option<&mut Option<T>>,
    create: impl FnOnce() -> Result<U, Hresult>,
    query_interface: impl FnOnce(&U, &mut Option<T>) -> Hresult,
    release: impl FnOnce(U),
) -> Hresult {
    if outer_unknown {
        return CLASS_E_NOAGGREGATION;
    }

    let unknown = match create() {
        Ok(unknown) => unknown,
        Err(hr) => return hr,
    };
    let hr = match out {
        Some(out) => query_interface(&unknown, out),
        None => E_POINTER,
    };
    release(unknown);
    hr
}

/// `IClassFactory::LockServer` is a stub returning `S_OK` in Wine.
pub const fn class_factory_lock_server(_lock: bool) -> Hresult {
    S_OK
}
