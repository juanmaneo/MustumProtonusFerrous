//! `IClassFactory` implementation and `DllGetClassObject` from Wine's `main.c`.

use crate::com::{
    Hresult, RefCount, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_NOINTERFACE, S_OK,
};
use crate::common_query::{CommonQuery, Interface};
use crate::guid::{Guid, CLSID_COMMON_QUERY, IID_ICLASSFACTORY, IID_IUNKNOWN};

/// The Wine `query_class_factory` object for the sole `CLSID_CommonQuery` class.
pub struct ClassFactory {
    refs: RefCount,
}

impl ClassFactory {
    /// Creates the one-reference factory returned for `CLSID_CommonQuery`.
    pub fn new() -> Self {
        Self {
            refs: RefCount::new(1),
        }
    }

    /// `ClassFactory_QueryInterface`: supports `IUnknown` and `IClassFactory` only.
    pub fn query_interface(&mut self, iid: &Guid, out: &mut Option<Interface>) -> Hresult {
        if iid.is_equal(&IID_ICLASSFACTORY) || iid.is_equal(&IID_IUNKNOWN) {
            self.refs.add_ref();
            *out = Some(Interface::IClassFactory);
            S_OK
        } else {
            *out = None;
            E_NOINTERFACE
        }
    }

    /// `ClassFactory_AddRef`.
    pub fn add_ref(&mut self) -> u32 {
        self.refs.add_ref()
    }

    /// `ClassFactory_Release`. A zero return corresponds to the C object being freed.
    pub fn release(&mut self) -> u32 {
        self.refs.release()
    }

    /// `ClassFactory_CreateInstance` delegates to `CommonQuery_create`. Aggregation is rejected
    /// before allocation and, matching the C implementation, does not touch `out`.
    pub fn create_instance(
        &self,
        has_outer: bool,
        iid: &Guid,
        out: &mut Option<Interface>,
    ) -> Hresult {
        if has_outer {
            return CLASS_E_NOAGGREGATION;
        }
        CommonQuery::create(iid, out)
    }

    /// `ClassFactory_LockServer`: the stub returns `S_OK` without effect.
    pub fn lock_server(_lock: bool) -> Hresult {
        S_OK
    }
}

impl Default for ClassFactory {
    fn default() -> Self {
        Self::new()
    }
}

/// `DllGetClassObject`. Wine first validates the requested factory interface, then looks up the
/// class ID. `out` is cleared for each failure path that writes it in C.
pub fn dll_get_class_object(clsid: &Guid, iid: &Guid, out: &mut Option<Interface>) -> Hresult {
    if !iid.is_equal(&IID_ICLASSFACTORY) && !iid.is_equal(&IID_IUNKNOWN) {
        *out = None;
        return E_NOINTERFACE;
    }

    if clsid.is_equal(&CLSID_COMMON_QUERY) {
        // `Interface` is the port's safe tag in place of the native COM object pointer.
        *out = Some(Interface::IClassFactory);
        return S_OK;
    }

    *out = None;
    CLASS_E_CLASSNOTAVAILABLE
}
