//! Portable control flow of `ADsOpenObject` and `ADsGetObject` from Wine's `activeds_main.c`.
//!
//! The registry, class activation of the provider's ProgID, `OpenDSObject` and `QueryInterface`
//! belong to the platform, so they are supplied through [`ProviderBackend`]. This module keeps
//! the order of the reference's steps and the `HRESULT` each failure yields.

use crate::guid::Guid;
use crate::object_open::{find_provider, ADS_SECURE_AUTHENTICATION};
use crate::{nul_terminated, HResult, E_ADS_BAD_PATHNAME, E_FAIL};

/// Failures of the provider-opening flow, preserving provider HRESULTs verbatim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenError {
    /// Registry lookup or provider class resolution/activation failed (`E_FAIL`).
    Failed,
    /// `OpenDSObject` or `QueryInterface` returned a status other than `S_OK`.
    Provider(HResult),
}

impl OpenError {
    pub const fn hresult(self) -> HResult {
        match self {
            Self::Failed => E_FAIL,
            Self::Provider(hr) => hr,
        }
    }
}

/// The arguments of one `ADsOpenObject` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenRequest<'a> {
    pub path: &'a str,
    /// `None` is a NULL BSTR, which Wine passes to `OpenDSObject` as NULL.
    pub user: Option<&'a str>,
    /// `None` is a NULL BSTR, which Wine passes to `OpenDSObject` as NULL.
    pub password: Option<&'a str>,
    /// The `reserved` argument, which Wine passes to `OpenDSObject` as its flags.
    pub flags: u32,
    /// The interface that the returned dispatch must support.
    pub iid: Guid,
}

/// The platform side of `ADsOpenObject`: the provider registry, the class of each provider's
/// ProgID, `OpenDSObject`, and `QueryInterface` on the dispatch it returns.
pub trait ProviderBackend {
    /// The `IDispatch` pointer that `OpenDSObject` returns.
    type Dispatch;
    /// The interface pointer that `ADsOpenObject` returns.
    type Object;

    /// The names of the subkeys of `Software\Microsoft\ADs\Providers`, in enumeration order.
    /// `None` when that key cannot be opened.
    fn provider_names(&self) -> Option<Vec<String>>;

    /// The default value of a provider's subkey, which names its ProgID. `None` when it is
    /// missing or the subkey cannot be opened.
    fn provider_progid(&self, provider: &str) -> Option<String>;

    /// Resolves `progid` to a class, creates its `IADsOpenDSObject`, and calls `OpenDSObject` with
    /// the request. `None` means that the class could not be resolved or created, and
    /// `Some(Err)` carries any status other than `S_OK` (including `S_FALSE`).
    /// Raw HRESULTs are used only at this platform boundary.
    fn open_ds_object(
        &mut self,
        progid: &str,
        request: &OpenRequest<'_>,
    ) -> Option<Result<Self::Dispatch, HResult>>;

    /// `QueryInterface` on the dispatch that `OpenDSObject` returned. `Ok` represents
    /// exactly `S_OK`; all other HRESULTs belong in `Err`, even success-status codes.
    fn query_interface(
        &self,
        dispatch: Self::Dispatch,
        iid: &Guid,
    ) -> Result<Self::Object, HResult>;
}

/// `ADsOpenObject`. The first registered provider whose name matches the path prefix is used.
///
/// Each step that the reference reports as `E_FAIL` yields [`OpenError::Failed`].
/// Other statuses are preserved in [`OpenError::Provider`].
pub fn ads_open_object<B: ProviderBackend>(
    backend: &mut B,
    request: &OpenRequest<'_>,
) -> Result<B::Object, OpenError> {
    let names = backend.provider_names().ok_or(OpenError::Failed)?;
    let provider =
        find_provider(request.path, names.iter().map(String::as_str)).ok_or(OpenError::Failed)?;
    let progid = backend
        .provider_progid(&provider.name)
        .ok_or(OpenError::Failed)?;
    let copied = OpenRequest {
        path: nul_terminated(request.path),
        user: request.user.map(nul_terminated),
        password: request.password.map(nul_terminated),
        flags: request.flags,
        iid: request.iid,
    };
    let dispatch = backend
        .open_ds_object(&progid, &copied)
        .ok_or(OpenError::Failed)?;
    let dispatch = dispatch.map_err(OpenError::Provider)?;
    backend
        .query_interface(dispatch, &request.iid)
        .map_err(OpenError::Provider)
}

/// `ADsGetObject`: [`ads_open_object`] with secure authentication and no credentials, retried
/// without authentication unless the first attempt fails with `E_ADS_BAD_PATHNAME`.
pub fn ads_get_object<B: ProviderBackend>(
    backend: &mut B,
    path: &str,
    iid: Guid,
) -> Result<B::Object, OpenError> {
    let mut request = OpenRequest {
        path,
        user: None,
        password: None,
        flags: ADS_SECURE_AUTHENTICATION,
        iid,
    };
    match ads_open_object(backend, &request) {
        Err(error) if error.hresult() != E_ADS_BAD_PATHNAME => {
            request.flags = 0;
            ads_open_object(backend, &request)
        }
        result => result,
    }
}
