use crate::{Guid, Hresult, E_NOINTERFACE, IID_IUNKNOWN, S_OK};

/// The decoded `pFunc` field of `_ATL_INTMAP_ENTRY`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterfaceMapFunction {
    /// `pFunc == 0`: terminates the map.
    End,
    /// `pFunc == (_ATL_CREATORARGFUNC*)1`: `data` is a byte offset from `this`.
    Offset,
    /// Any other pointer: invoked as `pFunc(this, iid, ppv, dw)`.
    Creator(usize),
}

/// Portable form of Wine's `_ATL_INTMAP_ENTRY` (`piid`, `dw`, `pFunc`).
///
/// A `None` interface ID is the wildcard `piid == NULL` case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InterfaceMapEntry {
    pub interface_id: Option<Guid>,
    pub data: usize,
    pub function: InterfaceMapFunction,
}

impl InterfaceMapEntry {
    /// Decodes a raw `pFunc` word using the sentinel values Wine's walk checks.
    pub const fn from_raw(interface_id: Option<Guid>, data: usize, p_func: usize) -> Self {
        let function = match p_func {
            0 => InterfaceMapFunction::End,
            1 => InterfaceMapFunction::Offset,
            creator => InterfaceMapFunction::Creator(creator),
        };
        Self {
            interface_id,
            data,
            function,
        }
    }

    pub const fn offset(interface_id: Option<Guid>, offset: usize) -> Self {
        Self {
            interface_id,
            data: offset,
            function: InterfaceMapFunction::Offset,
        }
    }

    /// Creates a delegated map entry. Use raw pointer decoding only through `from_raw`.
    pub const fn creator(interface_id: Option<Guid>, data: usize, creator: usize) -> Self {
        Self {
            interface_id,
            data,
            function: InterfaceMapFunction::Creator(creator),
        }
    }

    pub const fn end() -> Self {
        Self {
            interface_id: None,
            data: 0,
            function: InterfaceMapFunction::End,
        }
    }
}

/// The AddRef and creator-function calls made by Wine's ATL interface-map walk.
pub trait InterfaceMapRuntime {
    fn add_ref(&mut self, interface: usize);

    fn invoke_creator(
        &mut self,
        creator: usize,
        instance: usize,
        iid: &Guid,
        data: usize,
    ) -> (Hresult, Option<usize>);
}

/// Wine 11.22's exported `AtlInternalQueryInterface` (`dlls/atl/atl.c`, spec `atl110.spec:32`).
///
/// `IUnknown` always resolves through the first entry's offset without matching its IID. Other
/// IIDs walk the entries until `End`. An entry whose IID is `Some` and differs is skipped. An
/// `Offset` match returns `this + data` with an AddRef. A `Creator` match is invoked; a successful
/// result returns immediately, and a failed wildcard falls through to later entries. A failed
/// result from an explicit-IID creator is final. When no creator succeeds, the last creator's
/// HRESULT and output are returned, or `E_NOINTERFACE` if none was called.
///
/// The returned interface handle represents `*ppvObject`; creator callbacks are responsible for
/// any AddRef they perform, as in the native API.
pub fn atl_internal_query_interface(
    instance: usize,
    entries: &[InterfaceMapEntry],
    iid: &Guid,
    runtime: &mut impl InterfaceMapRuntime,
) -> (Hresult, Option<usize>) {
    if *iid == IID_IUNKNOWN {
        let Some(first_entry) = entries.first() else {
            return (E_NOINTERFACE, None);
        };
        return (
            S_OK,
            Some(offset_interface(instance, first_entry.data, runtime)),
        );
    }

    let mut result = E_NOINTERFACE;
    let mut interface = None;

    for entry in entries {
        if entry.function == InterfaceMapFunction::End {
            break;
        }
        if entry
            .interface_id
            .is_some_and(|entry_iid| entry_iid != *iid)
        {
            continue;
        }

        match entry.function {
            InterfaceMapFunction::Offset => {
                return (S_OK, Some(offset_interface(instance, entry.data, runtime)));
            }
            InterfaceMapFunction::Creator(0 | 1) => break,
            InterfaceMapFunction::Creator(creator) => {
                let (hr, output) = runtime.invoke_creator(creator, instance, iid, entry.data);
                result = hr;
                interface = output;
                if hr == S_OK || entry.interface_id.is_some() {
                    return (hr, interface);
                }
            }
            InterfaceMapFunction::End => break,
        }
    }

    (result, interface)
}

fn offset_interface(
    instance: usize,
    offset: usize,
    runtime: &mut impl InterfaceMapRuntime,
) -> usize {
    let interface = instance.wrapping_add(offset);
    runtime.add_ref(interface);
    interface
}
