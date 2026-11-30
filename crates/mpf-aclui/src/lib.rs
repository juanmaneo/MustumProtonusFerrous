//! Port of the portable logic in Wine's `dlls/aclui/aclui_main.c`.
//!
//! Ported:
//! - `get_sid_from_ace`: [`sid_from_ace`]
//! - `compute_access_masks`: [`compute_access_masks`], returning [`AccessMasks`]
//! - The row logic of `update_access_list`, with its `SI_ACCESS_GENERAL` filter and the
//!   `(mask & bits) == mask` test behind each X/- cell: [`access_rows`]
//!
//! Skipped:
//! - `GetSecurityDescriptorDacl`, `GetAce`, `EqualSid`: OS security calls. The port takes the
//!   DACL as a slice and compares SIDs through `PartialEq`. The `GetAce` failure `break` is
//!   not modelled because a slice cannot fail.
//! - `load_formatstr`, `get_sid_name` (`LookupAccountSidW`), `add_user`, `init_users`:
//!   resource text, account lookup and listview insertion.
//! - `init_access_list`, `create_image_list`, `security_page_*`, `CreateSecurityPage`,
//!   `EditSecurity`, `DllMain`: dialog, image list, property sheet and module plumbing.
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
