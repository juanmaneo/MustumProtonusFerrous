//! `DsRoleGetPrimaryDomainInformation` logic that does not touch the LSA or the heap.

pub const ERROR_SUCCESS: u32 = 0;
pub const ERROR_OUTOFMEMORY: u32 = 14;
pub const ERROR_INVALID_PARAMETER: u32 = 87;
pub const ERROR_CALL_NOT_IMPLEMENTED: u32 = 120;

/// `DSROLE_PRIMARY_DOMAIN_INFO_LEVEL` values from `dsrole.h`.
pub const PRIMARY_DOMAIN_INFO_BASIC: i32 = 1;
pub const PRIMARY_DOMAIN_INFO_UPGRADE_STATUS: i32 = 2;
pub const PRIMARY_DOMAIN_INFO_OPERATION_STATE: i32 = 3;

/// `DsRole_RoleStandaloneWorkstation`, the only role the Wine code reports.
pub const ROLE_STANDALONE_WORKSTATION: u32 = 0;

/// Failure of `DsRoleGetPrimaryDomainInformation`, one variant per Win32 code it returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DsRoleError {
    #[error("invalid parameter")]
    InvalidParameter,
    #[error("call not implemented for this info level")]
    CallNotImplemented,
    #[error("LSA policy open or buffer allocation failed")]
    OutOfMemory,
}

impl DsRoleError {
    /// The Win32 error code Wine returns for this failure.
    #[must_use]
    pub fn win32_code(self) -> u32 {
        match self {
            Self::InvalidParameter => ERROR_INVALID_PARAMETER,
            Self::CallNotImplemented => ERROR_CALL_NOT_IMPLEMENTED,
            Self::OutOfMemory => ERROR_OUTOFMEMORY,
        }
    }
}

/// Code path taken after the argument checks pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoRoute {
    Basic,
    NotImplemented,
}

/// Argument checks, in the order Wine applies them.
pub fn route(has_buffer: bool, info_level: i32) -> Result<InfoRoute, u32> {
    try_route(has_buffer, info_level).map_err(DsRoleError::win32_code)
}

/// Validates the output buffer and information level before dispatch.
///
/// # Errors
/// Returns [`DsRoleError::InvalidParameter`] for a missing buffer or out-of-range level.
pub fn try_route(has_buffer: bool, info_level: i32) -> Result<InfoRoute, DsRoleError> {
    if !has_buffer
        || !(PRIMARY_DOMAIN_INFO_BASIC..=PRIMARY_DOMAIN_INFO_OPERATION_STATE).contains(&info_level)
    {
        return Err(DsRoleError::InvalidParameter);
    }
    if info_level == PRIMARY_DOMAIN_INFO_BASIC {
        Ok(InfoRoute::Basic)
    } else {
        Ok(InfoRoute::NotImplemented)
    }
}

/// `sizeof(DSROLE_PRIMARY_DOMAIN_INFO_BASIC)`: `MachineRole` and `Flags` (8 bytes),
/// three `LPWSTR` pointers, and a 16-byte `GUID`.
pub fn basic_struct_size(pointer_size: usize) -> usize {
    8 + 3 * pointer_size + 16
}

/// Length up to the first NUL, or the slice length when there is none.
pub fn wide_strlen(s: &[u16]) -> usize {
    s.iter().position(|&c| c == 0).unwrap_or(s.len())
}

/// `lstrcpyW` of the domain name: the characters up to the first NUL, plus the terminator.
pub fn copy_domain_name(domain: &[u16]) -> Vec<u16> {
    let mut out = domain[..wide_strlen(domain)].to_vec();
    out.push(0);
    out
}

/// Size Wine passes to `HeapAlloc`: the fixed struct plus `(strlen + 1)` WCHARs for the flat name.
pub fn basic_alloc_size(pointer_size: usize, domain: &[u16]) -> usize {
    basic_struct_size(pointer_size) + (wide_strlen(domain) + 1) * 2
}

/// Caller inputs plus the results of `LsaOpenPolicy` and `HeapAlloc`.
#[derive(Debug, Clone, Copy)]
pub struct Query<'a> {
    pub has_buffer: bool,
    pub info_level: i32,
    pub policy_open: bool,
    pub alloc_ok: bool,
    pub pointer_size: usize,
    /// `DomainInfo->DomainName.Buffer` as returned by the LSA, NUL-terminated.
    pub domain_name: &'a [u16],
}

/// The basic-level buffer that Wine fills in on success.
///
/// Wine zero-fills the allocation, so `flags`, the DNS name, the forest name and the
/// domain GUID stay at zero or NULL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrimaryDomainBasic {
    pub machine_role: u32,
    pub flags: u32,
    pub domain_name_flat: Vec<u16>,
    pub domain_name_dns: Option<Vec<u16>>,
    pub domain_forest_name: Option<Vec<u16>>,
    pub domain_guid: [u8; 16],
    pub alloc_size: usize,
}

/// Return value and `*Buffer` after the call. `buffer` is `None` when Wine leaves `*Buffer` NULL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub ret: u32,
    pub buffer: Option<PrimaryDomainBasic>,
}

/// Typed form of [`get_primary_domain_information`].
///
/// # Errors
/// Invalid arguments, unimplemented levels, and LSA/allocation failure, as [`DsRoleError`].
pub fn try_get_primary_domain_information(q: &Query) -> Result<PrimaryDomainBasic, DsRoleError> {
    query_info(q, try_route(q.has_buffer, q.info_level)?)
}

fn query_info(q: &Query, route: InfoRoute) -> Result<PrimaryDomainBasic, DsRoleError> {
    match route {
        InfoRoute::NotImplemented => Err(DsRoleError::CallNotImplemented),
        InfoRoute::Basic if !q.policy_open || !q.alloc_ok => Err(DsRoleError::OutOfMemory),
        InfoRoute::Basic => Ok(PrimaryDomainBasic {
            machine_role: ROLE_STANDALONE_WORKSTATION,
            flags: 0,
            domain_name_flat: copy_domain_name(q.domain_name),
            domain_name_dns: None,
            domain_forest_name: None,
            domain_guid: [0; 16],
            alloc_size: basic_alloc_size(q.pointer_size, q.domain_name),
        }),
    }
}

/// Updates the output only after validating the arguments, clearing it on subsequent failure.
///
/// # Errors
/// Returns the same errors as [`try_get_primary_domain_information`].
pub fn get_primary_domain_information_into(
    q: &Query,
    output: &mut Option<PrimaryDomainBasic>,
) -> Result<(), DsRoleError> {
    let info_route = try_route(q.has_buffer, q.info_level)?;
    *output = None;
    *output = Some(query_info(q, info_route)?);
    Ok(())
}

/// Releases an owned buffer returned by the query; `None` is accepted.
/// This models ownership release, not the process heap's `HeapFree` behavior.
pub fn free_memory(buffer: Option<PrimaryDomainBasic>) {
    drop(buffer);
}

/// Win32-code form of [`try_get_primary_domain_information`].
pub fn get_primary_domain_information(q: &Query) -> Reply {
    match try_get_primary_domain_information(q) {
        Ok(basic) => Reply {
            ret: ERROR_SUCCESS,
            buffer: Some(basic),
        },
        Err(err) => Reply {
            ret: err.win32_code(),
            buffer: None,
        },
    }
}
