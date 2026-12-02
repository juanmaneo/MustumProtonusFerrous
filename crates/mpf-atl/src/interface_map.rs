//! The dispatch logic of `AtlInternalQueryInterface` in Wine's `dlls/atl/atl.c`.

use crate::{Error, Guid, IID_IUNKNOWN};

/// Creator arguments are the opaque object identity, queried IID, and entry's `dw`.
/// `Ok` represents exactly S_OK; every other HRESULT is returned as `Err(Error::Hresult)`.
/// In particular, S_FALSE must not be converted into `Ok`: wildcard entries continue on it.
/// COM output-pointer ownership and reference counting belong to the callback/caller.
pub type Creator<T> = fn(usize, &Guid, usize) -> Result<T, Error>;

/// The two non-terminating `pFunc` forms in an ATL interface map.
pub enum Target<T> {
    /// `pFunc == 1`: `dw` is an offset from the object's base address.
    Offset,
    /// Otherwise `pFunc` is a creator called with this entry's `dw`.
    Creator(Creator<T>),
}

/// One interface-map entry. The enclosing slice replaces the C `pFunc == 0` terminator.
pub struct IntMapEntry<T> {
    /// A missing IID matches every query (a wildcard/chained entry).
    pub iid: Option<Guid>,
    pub dw: usize,
    pub target: Target<T>,
}

/// A resolved interface without unsafe pointer arithmetic or implicit COM AddRef calls.
#[derive(Debug, PartialEq, Eq)]
pub enum Resolved<T> {
    /// Byte offset relative to the original object, not an absolute pointer.
    /// The caller is responsible for obtaining and retaining the interface.
    Offset(usize),
    Created(T),
}

/// Dispatches an ATL interface query in table order.
///
/// IUnknown always uses the first entry's offset without invoking its creator. Specific
/// creators stop the search on any result; wildcard creators stop only on S_OK. If no
/// entry resolves the query, the last wildcard status is preserved (or E_NOINTERFACE).
/// An empty map returns E_NOINTERFACE, including for IUnknown, rather than reading past
/// the supplied slice as the C implementation would. `this` is never dereferenced.
pub fn internal_query_interface<T>(
    this: usize,
    entries: &[IntMapEntry<T>],
    iid: &Guid,
) -> Result<Resolved<T>, Error> {
    const NO_INTERFACE: u32 = 0x8000_4002;
    if *iid == IID_IUNKNOWN {
        return entries
            .first()
            .map(|entry| Resolved::Offset(entry.dw))
            .ok_or(Error::Hresult(NO_INTERFACE));
    }

    let mut last_status = Error::Hresult(NO_INTERFACE);
    for entry in entries {
        if entry.iid.is_some_and(|entry_iid| entry_iid != *iid) {
            continue;
        }
        match &entry.target {
            Target::Offset => return Ok(Resolved::Offset(entry.dw)),
            Target::Creator(create) => match create(this, iid, entry.dw) {
                Ok(object) => return Ok(Resolved::Created(object)),
                Err(error) if entry.iid.is_some() => return Err(error),
                Err(error) => last_status = error,
            },
        }
    }
    Err(last_status)
}
