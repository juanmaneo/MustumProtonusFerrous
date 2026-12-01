//! Port of the portable logic in Wine's `dlls/aclui/aclui_main.c`.
//!
//! Ported:
//! - `get_sid_from_ace`: [`sid_from_ace`]
//! - `compute_access_masks`: [`compute_access_masks`], returning [`AccessMasks`]
//! - The row logic of `update_access_list`, with its `SI_ACCESS_GENERAL` filter and the
//!   `(mask & bits) == mask` test behind each X/- cell: [`access_rows`]
//! - Deterministic decision logic in `CreateSecurityPage`, `EditSecurity`,
//!   `security_page_init_dlg`, access-name loading, and `DllMain`.
//!
//! Skipped:
//! - `GetSecurityDescriptorDacl`, `GetAce`, `EqualSid`: OS security calls. The port takes the
//!   DACL as a slice and compares SIDs through `PartialEq`. The `GetAce` failure `break` is
//!   not modelled because a slice cannot fail.
//! - `load_formatstr`, `get_sid_name` (`LookupAccountSidW`), `add_user`, `init_users`:
//!   resource text, account lookup and listview insertion.
//! - `init_access_list`, `create_image_list`, dialog/control handling, property-sheet creation,
//!   and module plumbing: these require Windows UI and loader APIs. The decision logic for
//!   `CreateSecurityPage`, `EditSecurity`, page initialization, and `DllMain` is ported below.
//! - The `FIXME` and `ERR` traces.
//!
//! - The DACL presence bit and pointer are modeled separately by [`Dacl`]: a missing DACL/query
//!   failure yields zero masks, while a present null DACL grants all access bits.

/// `ACCESS_ALLOWED_ACE_TYPE` from `include/winnt.h`.
pub const ACCESS_ALLOWED_ACE_TYPE: u8 = 0x0;
/// `ACCESS_DENIED_ACE_TYPE` from `include/winnt.h`.
pub const ACCESS_DENIED_ACE_TYPE: u8 = 0x1;
/// `SI_ACCESS_GENERAL` from `include/aclui.h`.
pub const SI_ACCESS_GENERAL: u32 = 0x0002_0000;
/// `SI_PAGE_TITLE` from `include/aclui.h`.
pub const SI_PAGE_TITLE: u32 = 0x0000_0040;
/// `PSP_USETITLE` from `include/prsht.h`.
pub const PSP_USETITLE: u32 = 0x0000_0008;

/// An error returned by one of the security-information callbacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecurityCallError {
    message: String,
}

impl SecurityCallError {
    /// Creates a callback error retaining its diagnostic message.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Failure stages while `CreateSecurityPage` gathers object information and creates a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecurityPageError {
    ObjectInformation(SecurityCallError),
    PageCreation(SecurityCallError),
    SecurityDescriptor(SecurityCallError),
    AccessRights(SecurityCallError),
}

/// Failure stages reported by the `EditSecurity` wrapper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditSecurityError {
    ObjectInformation(SecurityCallError),
    PageCreation(SecurityPageError),
}

/// Whether an access-entry name is literal text or a resource identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessName<'a> {
    Literal(&'a str),
    ResourceId(u32),
}

/// A deterministic resource-loading failure useful to callers that need a typed error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessNameError {
    ResourceNotFound(u32),
}

/// Reasons passed to `DllMain`, with nonstandard values preserved for completeness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DllReason {
    ProcessAttach,
    ProcessDetach,
    ThreadAttach,
    ThreadDetach,
    Other(u32),
}

/// Portable action selected by `DllMain` for a loader notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DllMainAction {
    Noop,
    InitializeAndDisableThreadNotifications,
}

/// Models the ordered failure handling of `CreateSecurityPage`.
///
/// Object information is requested before property-page creation; if it fails, the callback
/// is not invoked, just as the native function returns before attempting page creation.
pub fn create_security_page_decision(
    object_information: Result<(), SecurityCallError>,
    page_creation: impl FnOnce() -> Result<(), SecurityCallError>,
) -> Result<(), SecurityPageError> {
    object_information.map_err(SecurityPageError::ObjectInformation)?;
    page_creation().map_err(SecurityPageError::PageCreation)
}

/// Models the ordered callbacks during `security_page_init_dlg`.
pub fn security_page_init_decision(
    security_descriptor: Result<(), SecurityCallError>,
    access_rights: impl FnOnce() -> Result<(), SecurityCallError>,
) -> Result<(), SecurityPageError> {
    security_descriptor.map_err(SecurityPageError::SecurityDescriptor)?;
    access_rights().map_err(SecurityPageError::AccessRights)
}

/// Models the ordered failure handling of `EditSecurity`.
pub fn edit_security_decision(
    object_information: Result<(), SecurityCallError>,
    page_creation: impl FnOnce() -> Result<(), SecurityPageError>,
) -> Result<(), EditSecurityError> {
    object_information.map_err(EditSecurityError::ObjectInformation)?;
    page_creation().map_err(EditSecurityError::PageCreation)
}

/// Returns the property-sheet title flag when `SI_PAGE_TITLE` is set.
pub fn page_title_flags(object_flags: u32) -> u32 {
    if object_flags & SI_PAGE_TITLE != 0 {
        PSP_USETITLE
    } else {
        0
    }
}

/// Resolves a literal access name directly, or loads a resource-backed name.
pub fn resolve_access_name(
    name: AccessName<'_>,
    load_resource: impl FnOnce(u32) -> Result<String, AccessNameError>,
) -> Result<String, AccessNameError> {
    match name {
        AccessName::Literal(text) => Ok(text.to_owned()),
        AccessName::ResourceId(id) => load_resource(id),
    }
}

/// Selects the deterministic action taken by Wine's `DllMain`.
pub fn dll_main_decision(reason: DllReason) -> DllMainAction {
    match reason {
        DllReason::ProcessAttach => DllMainAction::InitializeAndDisableThreadNotifications,
        DllReason::ProcessDetach
        | DllReason::ThreadAttach
        | DllReason::ThreadDetach
        | DllReason::Other(_) => DllMainAction::Noop,
    }
}

/// An ACE, reduced to the fields the C code reads. `sid` is the operand of `EqualSid`, so
/// SID equality is whatever `S: PartialEq` defines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ace<S> {
    pub ace_type: u8,
    pub sid: S,
    pub mask: u32,
}

/// The `allowed` and `denied` out-parameters of `compute_access_masks`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccessMasks {
    pub allowed: u32,
    pub denied: u32,
}

/// One `SI_ACCESS` entry. The name is a UI resource and is not modelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessEntry {
    pub mask: u32,
    pub flags: u32,
}

/// One access-list row. `true` shows "X" and `false` shows "-".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessRow {
    pub allowed: bool,
    pub denied: bool,
}

/// `get_sid_from_ace`: the SID of an allowed or denied ACE, `None` for any other type.
pub fn sid_from_ace<S>(ace: &Ace<S>) -> Option<&S> {
    match ace.ace_type {
        ACCESS_ALLOWED_ACE_TYPE | ACCESS_DENIED_ACE_TYPE => Some(&ace.sid),
        _ => None,
    }
}

/// Returns the distinct SIDs that `init_users` would offer to `add_user`, in DACL order.
///
/// This models the ACE-type filter and `EqualSid` duplicate check; account-name lookup and
/// list-view insertion are outside the portable logic represented here.
pub fn user_sids<S: PartialEq>(dacl: Option<&[Ace<S>]>) -> Vec<&S> {
    user_sids_from_ace_results(dacl.unwrap_or(&[]).iter().map(Ok::<_, ()>))
}

/// Like [`user_sids`], but models `GetAce` failures while walking a DACL.
///
/// Wine's `init_users` stops at the first failed `GetAce` call, so ACEs after an error are not
/// considered. Errors are otherwise ignored; the caller can retain the platform-specific error.
pub fn user_sids_from_ace_results<'a, S: PartialEq, E>(
    aces: impl IntoIterator<Item = Result<&'a Ace<S>, E>>,
) -> Vec<&'a S>
where
    S: 'a,
{
    let mut users = Vec::new();
    for ace in aces {
        let Ok(ace) = ace else {
            break;
        };
        let Some(sid) = sid_from_ace(ace) else {
            continue;
        };
        if !users.contains(&sid) {
            users.push(sid);
        }
    }
    users
}

/// Models the DACL pointer and presence bit returned by `GetSecurityDescriptorDacl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dacl<'a, S> {
    /// The descriptor has no DACL or querying it failed; no ACEs contribute masks.
    Absent,
    /// The descriptor has a DACL pointer, which may be null.
    Present(Option<&'a [Ace<S>]>),
}

/// `compute_access_masks`: ORs the masks of the allowed and denied ACEs that name `sid`.
/// A missing DACL and a failed DACL query yield zero masks. A present null DACL grants all
/// access, represented by all bits in the allowed mask.
pub fn compute_access_masks<S: PartialEq>(dacl: Option<&[Ace<S>]>, sid: &S) -> AccessMasks {
    compute_access_masks_from_ace_results(dacl.unwrap_or(&[]).iter().map(Ok::<_, ()>), sid)
}

/// Computes masks while preserving the DACL presence bit and pointer distinction.
pub fn compute_access_masks_for_dacl<S: PartialEq>(dacl: Dacl<'_, S>, sid: &S) -> AccessMasks {
    match dacl {
        Dacl::Absent => AccessMasks::default(),
        Dacl::Present(None) => AccessMasks {
            allowed: u32::MAX,
            denied: 0,
        },
        Dacl::Present(Some(aces)) => compute_access_masks(Some(aces), sid),
    }
}

/// Like [`compute_access_masks`], but models `GetAce` failures while walking a DACL.
///
/// Wine's `compute_access_masks` stops at the first failed `GetAce` call, retaining masks
/// accumulated from earlier ACEs and ignoring all later ACEs.
pub fn compute_access_masks_from_ace_results<'a, S: PartialEq, E>(
    aces: impl IntoIterator<Item = Result<&'a Ace<S>, E>>,
    sid: &S,
) -> AccessMasks
where
    S: 'a,
{
    let mut masks = AccessMasks::default();
    for ace in aces {
        let Ok(ace) = ace else {
            break;
        };
        let Some(ace_sid) = sid_from_ace(ace) else {
            continue;
        };
        if ace_sid != sid {
            continue;
        }
        if ace.ace_type == ACCESS_ALLOWED_ACE_TYPE {
            masks.allowed |= ace.mask;
        } else {
            masks.denied |= ace.mask;
        }
    }
    masks
}

/// The row logic of `update_access_list`: one row per `SI_ACCESS_GENERAL` entry, in table
/// order. A cell is "X" when every bit of the entry's mask is set in the column's mask.
pub fn access_rows(access: &[AccessEntry], masks: AccessMasks) -> Vec<AccessRow> {
    access
        .iter()
        .filter(|entry| (entry.flags & SI_ACCESS_GENERAL) != 0)
        .map(|entry| AccessRow {
            allowed: (entry.mask & masks.allowed) == entry.mask,
            denied: (entry.mask & masks.denied) == entry.mask,
        })
        .collect()
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
