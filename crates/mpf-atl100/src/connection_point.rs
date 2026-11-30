use crate::object_map::{Guid, Hresult, E_INVALIDARG};

/// The COM operations used by ATL's connection-point helper exports.
///
/// Pointer values are represented by integer tokens. Successful query/find callbacks are expected
/// to return a valid token, matching the COM output-pointer contract.
pub struct ConnectionPointCallbacks {
    pub query_connection_point_container: fn(usize) -> (Hresult, usize),
    pub find_connection_point: fn(usize, &Guid) -> (Hresult, usize),
    pub advise: fn(usize, Option<usize>, &mut u32) -> Hresult,
    pub unadvise: fn(usize, u32) -> Hresult,
    pub release_container: fn(usize),
    pub release_connection_point: fn(usize),
}

fn find_connection_point(
    source: usize,
    iid: &Guid,
    callbacks: &ConnectionPointCallbacks,
) -> Result<usize, Hresult> {
    let (hr, container) = (callbacks.query_connection_point_container)(source);
    if hr < 0 {
        return Err(hr);
    }

    let (hr, connection_point) = (callbacks.find_connection_point)(container, iid);
    (callbacks.release_container)(container);
    if hr < 0 {
        return Err(hr);
    }

    Ok(connection_point)
}

/// Portable model of Wine's `AtlAdvise` connection-point sequence.
///
/// The source object must be non-null. On success, the helper queries for a connection-point
/// container, finds the requested interface, releases the container, advises the sink, then
/// releases the connection point. Failed COM HRESULTs are returned unchanged.
pub fn atl_advise(
    source: Option<usize>,
    sink: Option<usize>,
    iid: &Guid,
    cookie: &mut u32,
    callbacks: &ConnectionPointCallbacks,
) -> Hresult {
    let Some(source) = source else {
        return E_INVALIDARG;
    };

    let connection_point = match find_connection_point(source, iid, callbacks) {
        Ok(connection_point) => connection_point,
        Err(hr) => return hr,
    };
    let hr = (callbacks.advise)(connection_point, sink, cookie);
    (callbacks.release_connection_point)(connection_point);
    hr
}

/// Portable model of Wine's `AtlUnadvise` connection-point sequence.
pub fn atl_unadvise(
    source: Option<usize>,
    iid: &Guid,
    cookie: u32,
    callbacks: &ConnectionPointCallbacks,
) -> Hresult {
    let Some(source) = source else {
        return E_INVALIDARG;
    };

    let connection_point = match find_connection_point(source, iid, callbacks) {
        Ok(connection_point) => connection_point,
        Err(hr) => return hr,
    };
    let hr = (callbacks.unadvise)(connection_point, cookie);
    (callbacks.release_connection_point)(connection_point);
    hr
}
