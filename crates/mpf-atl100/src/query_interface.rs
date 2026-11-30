use crate::object_map::{Guid, Hresult, S_OK};

/// `IID_IUnknown` from Wine's `include/objbase.h`.
pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};

/// An interface-map callback corresponding to `_ATL_CREATORARGFUNC`.
pub type InterfaceMapCallback = fn(usize, &Guid, &mut Option<usize>, usize) -> Hresult;

/// The meaningful parts of `_ATL_INTMAP_ENTRY::pFunc`.
#[derive(Clone, Copy)]
pub enum InterfaceMapTarget {
    /// Wine treats the function-pointer sentinel value `1` as an interface pointer at `this + dw`.
    Offset,
    /// A creator/query callback. Its `dw` argument is passed unchanged.
    Callback(InterfaceMapCallback),
}

/// The fields consumed from `_ATL_INTMAP_ENTRY`; entries are supplied without the C null sentinel.
pub struct InterfaceMapEntry {
    /// `piid == NULL` is a wildcard callback.
    pub piid: Option<Guid>,
    pub dw: usize,
    pub target: InterfaceMapTarget,
}

/// Portable model of Wine's `AtlInternalQueryInterface`.
///
/// This takes integer tokens in place of COM pointers. `add_ref` is called for the special
/// `IUnknown` result and for offset entries. A callback manages its own reference count, as the C
/// implementation does.
pub fn atl_internal_query_interface(
    this: usize,
    entries: &[InterfaceMapEntry],
    iid: &Guid,
    add_ref: fn(usize),
) -> (Hresult, Option<usize>) {
    const E_NOINTERFACE: Hresult = 0x8000_4002_u32 as Hresult;

    if *iid == IID_IUNKNOWN {
        let Some(first) = entries.first() else {
            return (E_NOINTERFACE, None);
        };
        let interface = this.wrapping_add(first.dw);
        add_ref(interface);
        return (S_OK, Some(interface));
    }

    let mut result = E_NOINTERFACE;
    for entry in entries {
        if entry.piid.is_some_and(|entry_iid| entry_iid != *iid) {
            continue;
        }

        match entry.target {
            InterfaceMapTarget::Offset => {
                let interface = this.wrapping_add(entry.dw);
                add_ref(interface);
                return (S_OK, Some(interface));
            }
            InterfaceMapTarget::Callback(callback) => {
                let (hr, interface) = {
                    let mut interface = None;
                    let hr = callback(this, iid, &mut interface, entry.dw);
                    (hr, interface)
                };
                result = hr;
                if hr == S_OK || entry.piid.is_some() {
                    return (hr, interface);
                }
            }
        }
    }
    (result, None)
}

/// `AtlComPtrAssign`: AddRef the incoming pointer, release the old pointer, then store it.
pub fn atl_com_ptr_assign(
    slot: &mut Option<usize>,
    new_value: Option<usize>,
    add_ref: fn(usize),
    release: fn(usize),
) -> Option<usize> {
    if let Some(new_value) = new_value {
        add_ref(new_value);
    }
    if let Some(old_value) = *slot {
        release(old_value);
    }
    *slot = new_value;
    new_value
}

/// `AtlComQIPtrAssign`: query the incoming object if non-null, ignore the query HRESULT, release
/// the previous value, store the queried pointer (or NULL), and return it.
pub fn atl_com_qiptr_assign(
    slot: &mut Option<usize>,
    new_value: Option<usize>,
    iid: &Guid,
    query_interface: fn(usize, &Guid) -> (Hresult, Option<usize>),
    release: fn(usize),
) -> Option<usize> {
    let queried = new_value.and_then(|value| query_interface(value, iid).1);
    if let Some(old_value) = *slot {
        release(old_value);
    }
    *slot = queried;
    queried
}
