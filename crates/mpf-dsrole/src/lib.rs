//! Port of the portable logic in Wine's `dlls/dsrole/dsrole.c`.
//!
//! Ported:
//! - `DsRoleGetPrimaryDomainInformation` argument checks and dispatch
//!   (`ERROR_INVALID_PARAMETER`, the `ERROR_CALL_NOT_IMPLEMENTED` default branch):
//!   [`route`], [`InfoRoute`]
//! - Return-value and buffer flow of the basic-level path, including the
//!   `ERROR_OUTOFMEMORY` mapping for both LSA and allocation failure:
//!   [`get_primary_domain_information`], [`Query`], [`Reply`]. The typed
//!   [`get_primary_domain_information_into`] also models output preservation on invalid input.
//! - Basic-info buffer size (`sizeof(DSROLE_PRIMARY_DOMAIN_INFO_BASIC)` plus the
//!   flat name) and the `lstrlenW`/`lstrcpyW` domain copy:
//!   [`basic_struct_size`], [`basic_alloc_size`], [`wide_strlen`], [`copy_domain_name`]
//!
//! Skipped:
//! - `LsaOpenPolicy`, `LsaQueryInformationPolicy`, `LsaClose`, `LsaFreeMemory`,
//!   `LsaNtStatusToWinError`: LSA IPC, modelled only as the `policy_open` flag.
//! - `HeapAlloc`, `HeapFree`, `GetProcessHeap`: process heap; [`free_memory`]
//!   releases the Rust-owned model rather than a Wine heap allocation.
//! - `TRACE` and `FIXME` output.
//! - The Wine code does not check `LsaQueryInformationPolicy`'s status and would
//!   dereference an unset `DomainInfo` if it failed. Not modelled.

mod primary_domain;

pub use primary_domain::{
    basic_alloc_size, basic_struct_size, copy_domain_name, free_memory,
    get_primary_domain_information, get_primary_domain_information_into, route,
    try_get_primary_domain_information, try_route, wide_strlen, DsRoleError, InfoRoute,
    PrimaryDomainBasic, Query, Reply, ERROR_CALL_NOT_IMPLEMENTED, ERROR_INVALID_PARAMETER,
    ERROR_OUTOFMEMORY, ERROR_SUCCESS, PRIMARY_DOMAIN_INFO_BASIC,
    PRIMARY_DOMAIN_INFO_OPERATION_STATE, PRIMARY_DOMAIN_INFO_UPGRADE_STATUS,
    ROLE_STANDALONE_WORKSTATION,
};
