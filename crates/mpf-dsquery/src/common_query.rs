//! The `ICommonQuery` object and the methods implemented by `main.c`.

use crate::com::{Hresult, RefCount, E_NOINTERFACE, E_NOTIMPL, S_OK};
use crate::guid::{Guid, IID_ICOMMON_QUERY, IID_IUNKNOWN};

/// Interface identity returned through COM `void **` outputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interface {
    IClassFactory,
    ICommonQuery,
}

/// Wine's `common_query` object. The initial count is zero, as with its zeroed heap allocation;
/// successful `QueryInterface` performs the first increment before the object is returned.
pub struct CommonQuery {
    refs: RefCount,
}

impl CommonQuery {
    /// Creates the zero-reference object as `CommonQuery_create` does before `QueryInterface`.
    pub fn new() -> Self {
        Self {
            refs: RefCount::new(0),
        }
    }

    /// `CommonQuery_QueryInterface`: supports only `IUnknown` and `ICommonQuery`.
    pub fn query_interface(&mut self, iid: &Guid, out: &mut Option<Interface>) -> Hresult {
        if iid.is_equal(&IID_ICOMMON_QUERY) || iid.is_equal(&IID_IUNKNOWN) {
            self.refs.add_ref();
            *out = Some(Interface::ICommonQuery);
            S_OK
        } else {
            *out = None;
            E_NOINTERFACE
        }
    }

    /// `CommonQuery_AddRef`.
    pub fn add_ref(&mut self) -> u32 {
        self.refs.add_ref()
    }

    /// `CommonQuery_Release`. A zero return corresponds to the C object being freed.
    pub fn release(&mut self) -> u32 {
        self.refs.release()
    }

    /// `CommonQuery_OpenQueryWindow`: a stub returning `E_NOTIMPL`. The C body does not write
    /// through `data_object`, so its existing value is preserved.
    pub fn open_query_window<T>(&self, _data_object: &mut Option<T>) -> Hresult {
        E_NOTIMPL
    }

    pub(crate) fn create(iid: &Guid, out: &mut Option<Interface>) -> Hresult {
        let mut query = Self::new();
        query.query_interface(iid, out)
    }
}

impl Default for CommonQuery {
    fn default() -> Self {
        Self::new()
    }
}
