//! Port of the portable logic in Wine's `dlls/adsldp`.
//!
//! Ported:
//! - [`map_ldap_error`] (`ldap.c`): maps an LDAP result code to a Win32 error code.
//! - [`schema::get_schema_type`] (`schema.c`): finds an attribute type by name and maps its
//!   syntax OID to an ADS type.
//! - [`path::parse_ldap_path`] (`adsldp.c`, `parse_path`): splits an `LDAP:` path into host,
//!   port and object.
//! - [`search::SearchSettings`] (`adsldp.c`, `search_SetSearchPreference`): validates and applies
//!   local search preferences and returns Wine's per-preference statuses and overall HRESULT.
//!
//! Also modeled: [`column`] decoding and ADsPath, [`open`] routing, [`property`] cache
//! behavior and GetInfoEx planning, schema table preparation, and search planning and iteration.
//! LDAP transport, paging, COM/VARIANT conversion, connection-dependent options and system
//! APIs are not implemented. See the crate's README for scope and safety differences.

use std::cmp::Ordering;

pub mod column;
pub mod open;
pub mod path;
pub mod property;
pub mod schema;
pub mod schema_parser;
pub mod search;

/// An HRESULT, as a `u32` throughout the crate.
pub type HResult = u32;

/// Converts a Win32 error using `HRESULT_FROM_WIN32` semantics.
pub fn hresult_from_win32(code: u32) -> HResult {
    if (code as i32) <= 0 {
        code
    } else {
        (code & 0xffff) | 0x8007_0000
    }
}

/// `E_ADS_BAD_PATHNAME` from `adserr.h`.
pub const E_ADS_BAD_PATHNAME: HResult = 0x8000_5000;

// LDAP result codes from winldap.h.
const LDAP_SUCCESS: u32 = 0x0;
const LDAP_OPERATIONS_ERROR: u32 = 0x1;
const LDAP_PROTOCOL_ERROR: u32 = 0x2;
const LDAP_TIMELIMIT_EXCEEDED: u32 = 0x3;
const LDAP_SIZELIMIT_EXCEEDED: u32 = 0x4;
const LDAP_COMPARE_FALSE: u32 = 0x5;
const LDAP_COMPARE_TRUE: u32 = 0x6;
const LDAP_AUTH_METHOD_NOT_SUPPORTED: u32 = 0x7;
const LDAP_STRONG_AUTH_REQUIRED: u32 = 0x8;
const LDAP_REFERRAL_V2: u32 = 0x9;
const LDAP_REFERRAL: u32 = 0xa;
const LDAP_ADMIN_LIMIT_EXCEEDED: u32 = 0xb;
const LDAP_UNAVAILABLE_CRIT_EXTENSION: u32 = 0xc;
const LDAP_CONFIDENTIALITY_REQUIRED: u32 = 0xd;
const LDAP_NO_SUCH_ATTRIBUTE: u32 = 0x10;
const LDAP_UNDEFINED_TYPE: u32 = 0x11;
const LDAP_INAPPROPRIATE_MATCHING: u32 = 0x12;
const LDAP_CONSTRAINT_VIOLATION: u32 = 0x13;
const LDAP_ATTRIBUTE_OR_VALUE_EXISTS: u32 = 0x14;
const LDAP_INVALID_SYNTAX: u32 = 0x15;
const LDAP_NO_SUCH_OBJECT: u32 = 0x20;
const LDAP_ALIAS_PROBLEM: u32 = 0x21;
const LDAP_INVALID_DN_SYNTAX: u32 = 0x22;
const LDAP_IS_LEAF: u32 = 0x23;
const LDAP_ALIAS_DEREF_PROBLEM: u32 = 0x24;
const LDAP_INAPPROPRIATE_AUTH: u32 = 0x30;
const LDAP_INVALID_CREDENTIALS: u32 = 0x31;
const LDAP_INSUFFICIENT_RIGHTS: u32 = 0x32;
const LDAP_BUSY: u32 = 0x33;
const LDAP_UNAVAILABLE: u32 = 0x34;
const LDAP_UNWILLING_TO_PERFORM: u32 = 0x35;
const LDAP_LOOP_DETECT: u32 = 0x36;
const LDAP_SORT_CONTROL_MISSING: u32 = 0x3c;
const LDAP_OFFSET_RANGE_ERROR: u32 = 0x3d;
const LDAP_NAMING_VIOLATION: u32 = 0x40;
const LDAP_OBJECT_CLASS_VIOLATION: u32 = 0x41;
const LDAP_NOT_ALLOWED_ON_NONLEAF: u32 = 0x42;
const LDAP_NOT_ALLOWED_ON_RDN: u32 = 0x43;
const LDAP_ALREADY_EXISTS: u32 = 0x44;
const LDAP_NO_OBJECT_CLASS_MODS: u32 = 0x45;
const LDAP_RESULTS_TOO_LARGE: u32 = 0x46;
const LDAP_AFFECTS_MULTIPLE_DSAS: u32 = 0x47;
const LDAP_SERVER_DOWN: u32 = 0x51;
const LDAP_LOCAL_ERROR: u32 = 0x52;
const LDAP_ENCODING_ERROR: u32 = 0x53;
const LDAP_DECODING_ERROR: u32 = 0x54;
const LDAP_TIMEOUT: u32 = 0x55;
const LDAP_AUTH_UNKNOWN: u32 = 0x56;
const LDAP_FILTER_ERROR: u32 = 0x57;
const LDAP_USER_CANCELLED: u32 = 0x58;
const LDAP_PARAM_ERROR: u32 = 0x59;
const LDAP_NO_MEMORY: u32 = 0x5a;
const LDAP_CONNECT_ERROR: u32 = 0x5b;
const LDAP_NOT_SUPPORTED: u32 = 0x5c;
const LDAP_CONTROL_NOT_FOUND: u32 = 0x5d;
const LDAP_NO_RESULTS_RETURNED: u32 = 0x5e;
const LDAP_MORE_RESULTS_TO_RETURN: u32 = 0x5f;
const LDAP_CLIENT_LOOP: u32 = 0x60;
const LDAP_REFERRAL_LIMIT_EXCEEDED: u32 = 0x61;

// Win32 error codes from winerror.h.
const ERROR_SUCCESS: u32 = 0;
const ERROR_DS_OPERATIONS_ERROR: u32 = 8224;
const ERROR_DS_PROTOCOL_ERROR: u32 = 8225;
const ERROR_DS_TIMELIMIT_EXCEEDED: u32 = 8226;
const ERROR_DS_SIZELIMIT_EXCEEDED: u32 = 8227;
const ERROR_DS_COMPARE_FALSE: u32 = 8229;
const ERROR_DS_COMPARE_TRUE: u32 = 8230;
const ERROR_DS_AUTH_METHOD_NOT_SUPPORTED: u32 = 8231;
const ERROR_DS_STRONG_AUTH_REQUIRED: u32 = 8232;
const ERROR_DS_REFERRAL: u32 = 8235;
const ERROR_DS_ADMIN_LIMIT_EXCEEDED: u32 = 8228;
const ERROR_DS_UNAVAILABLE_CRIT_EXTENSION: u32 = 8236;
const ERROR_DS_CONFIDENTIALITY_REQUIRED: u32 = 8237;
const ERROR_DS_NO_ATTRIBUTE_OR_VALUE: u32 = 8202;
const ERROR_DS_ATTRIBUTE_TYPE_UNDEFINED: u32 = 8204;
const ERROR_DS_INAPPROPRIATE_MATCHING: u32 = 8238;
const ERROR_DS_CONSTRAINT_VIOLATION: u32 = 8239;
const ERROR_DS_ATTRIBUTE_OR_VALUE_EXISTS: u32 = 8205;
const ERROR_DS_INVALID_ATTRIBUTE_SYNTAX: u32 = 8203;
const ERROR_DS_NO_SUCH_OBJECT: u32 = 8240;
const ERROR_DS_ALIAS_PROBLEM: u32 = 8241;
const ERROR_DS_INVALID_DN_SYNTAX: u32 = 8242;
const ERROR_DS_IS_LEAF: u32 = 8243;
const ERROR_DS_ALIAS_DEREF_PROBLEM: u32 = 8244;
const ERROR_DS_INAPPROPRIATE_AUTH: u32 = 8233;
const ERROR_DS_SEC_DESC_INVALID: u32 = 8354;
const ERROR_DS_INSUFF_ACCESS_RIGHTS: u32 = 8344;
const ERROR_DS_BUSY: u32 = 8206;
const ERROR_DS_UNAVAILABLE: u32 = 8207;
const ERROR_DS_UNWILLING_TO_PERFORM: u32 = 8245;
const ERROR_DS_LOOP_DETECT: u32 = 8246;
const ERROR_DS_SORT_CONTROL_MISSING: u32 = 8261;
const ERROR_DS_OFFSET_RANGE_ERROR: u32 = 8262;
const ERROR_DS_NAMING_VIOLATION: u32 = 8247;
const ERROR_DS_OBJ_CLASS_VIOLATION: u32 = 8212;
const ERROR_DS_CANT_ON_NON_LEAF: u32 = 8213;
const ERROR_DS_CANT_ON_RDN: u32 = 8214;
const ERROR_ALREADY_EXISTS: u32 = 183;
const ERROR_DS_CANT_MOD_OBJ_CLASS: u32 = 8215;
const ERROR_DS_OBJECT_RESULTS_TOO_LARGE: u32 = 8248;
const ERROR_DS_AFFECTS_MULTIPLE_DSAS: u32 = 8249;
const ERROR_DS_SERVER_DOWN: u32 = 8250;
const ERROR_DS_LOCAL_ERROR: u32 = 8251;
const ERROR_DS_ENCODING_ERROR: u32 = 8252;
const ERROR_DS_DECODING_ERROR: u32 = 8253;
const ERROR_TIMEOUT: u32 = 1460;
const ERROR_DS_AUTH_UNKNOWN: u32 = 8234;
const ERROR_DS_FILTER_UNKNOWN: u32 = 8254;
const ERROR_CANCELLED: u32 = 1223;
const ERROR_DS_PARAM_ERROR: u32 = 8255;
const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;
const ERROR_CONNECTION_UNAVAIL: u32 = 1201;
const ERROR_DS_NOT_SUPPORTED: u32 = 8256;
const ERROR_DS_CONTROL_NOT_FOUND: u32 = 8258;
const ERROR_DS_NO_RESULTS_RETURNED: u32 = 8257;
const ERROR_MORE_DATA: u32 = 234;
const ERROR_DS_CLIENT_LOOP: u32 = 8259;
const ERROR_DS_REFERRAL_LIMIT_EXCEEDED: u32 = 8260;

/// Maps an LDAP result code to a Win32 error code, as `map_ldap_error` does. A code without a
/// mapping is returned unchanged.
pub fn map_ldap_error(err: u32) -> u32 {
    match err {
        LDAP_SUCCESS => ERROR_SUCCESS,
        LDAP_OPERATIONS_ERROR => ERROR_DS_OPERATIONS_ERROR,
        LDAP_PROTOCOL_ERROR => ERROR_DS_PROTOCOL_ERROR,
        LDAP_TIMELIMIT_EXCEEDED => ERROR_DS_TIMELIMIT_EXCEEDED,
        LDAP_SIZELIMIT_EXCEEDED => ERROR_DS_SIZELIMIT_EXCEEDED,
        LDAP_COMPARE_FALSE => ERROR_DS_COMPARE_FALSE,
        LDAP_COMPARE_TRUE => ERROR_DS_COMPARE_TRUE,
        LDAP_AUTH_METHOD_NOT_SUPPORTED => ERROR_DS_AUTH_METHOD_NOT_SUPPORTED,
        LDAP_STRONG_AUTH_REQUIRED => ERROR_DS_STRONG_AUTH_REQUIRED,
        LDAP_REFERRAL_V2 => ERROR_DS_REFERRAL,
        LDAP_REFERRAL => ERROR_DS_REFERRAL,
        LDAP_ADMIN_LIMIT_EXCEEDED => ERROR_DS_ADMIN_LIMIT_EXCEEDED,
        LDAP_UNAVAILABLE_CRIT_EXTENSION => ERROR_DS_UNAVAILABLE_CRIT_EXTENSION,
        LDAP_CONFIDENTIALITY_REQUIRED => ERROR_DS_CONFIDENTIALITY_REQUIRED,
        LDAP_NO_SUCH_ATTRIBUTE => ERROR_DS_NO_ATTRIBUTE_OR_VALUE,
        LDAP_UNDEFINED_TYPE => ERROR_DS_ATTRIBUTE_TYPE_UNDEFINED,
        LDAP_INAPPROPRIATE_MATCHING => ERROR_DS_INAPPROPRIATE_MATCHING,
        LDAP_CONSTRAINT_VIOLATION => ERROR_DS_CONSTRAINT_VIOLATION,
        LDAP_ATTRIBUTE_OR_VALUE_EXISTS => ERROR_DS_ATTRIBUTE_OR_VALUE_EXISTS,
        LDAP_INVALID_SYNTAX => ERROR_DS_INVALID_ATTRIBUTE_SYNTAX,
        LDAP_NO_SUCH_OBJECT => ERROR_DS_NO_SUCH_OBJECT,
        LDAP_ALIAS_PROBLEM => ERROR_DS_ALIAS_PROBLEM,
        LDAP_INVALID_DN_SYNTAX => ERROR_DS_INVALID_DN_SYNTAX,
        LDAP_IS_LEAF => ERROR_DS_IS_LEAF,
        LDAP_ALIAS_DEREF_PROBLEM => ERROR_DS_ALIAS_DEREF_PROBLEM,
        LDAP_INAPPROPRIATE_AUTH => ERROR_DS_INAPPROPRIATE_AUTH,
        LDAP_INVALID_CREDENTIALS => ERROR_DS_SEC_DESC_INVALID,
        LDAP_INSUFFICIENT_RIGHTS => ERROR_DS_INSUFF_ACCESS_RIGHTS,
        LDAP_BUSY => ERROR_DS_BUSY,
        LDAP_UNAVAILABLE => ERROR_DS_UNAVAILABLE,
        LDAP_UNWILLING_TO_PERFORM => ERROR_DS_UNWILLING_TO_PERFORM,
        LDAP_LOOP_DETECT => ERROR_DS_LOOP_DETECT,
        LDAP_SORT_CONTROL_MISSING => ERROR_DS_SORT_CONTROL_MISSING,
        LDAP_OFFSET_RANGE_ERROR => ERROR_DS_OFFSET_RANGE_ERROR,
        LDAP_NAMING_VIOLATION => ERROR_DS_NAMING_VIOLATION,
        LDAP_OBJECT_CLASS_VIOLATION => ERROR_DS_OBJ_CLASS_VIOLATION,
        LDAP_NOT_ALLOWED_ON_NONLEAF => ERROR_DS_CANT_ON_NON_LEAF,
        LDAP_NOT_ALLOWED_ON_RDN => ERROR_DS_CANT_ON_RDN,
        LDAP_ALREADY_EXISTS => ERROR_ALREADY_EXISTS,
        LDAP_NO_OBJECT_CLASS_MODS => ERROR_DS_CANT_MOD_OBJ_CLASS,
        LDAP_RESULTS_TOO_LARGE => ERROR_DS_OBJECT_RESULTS_TOO_LARGE,
        LDAP_AFFECTS_MULTIPLE_DSAS => ERROR_DS_AFFECTS_MULTIPLE_DSAS,
        LDAP_SERVER_DOWN => ERROR_DS_SERVER_DOWN,
        LDAP_LOCAL_ERROR => ERROR_DS_LOCAL_ERROR,
        LDAP_ENCODING_ERROR => ERROR_DS_ENCODING_ERROR,
        LDAP_DECODING_ERROR => ERROR_DS_DECODING_ERROR,
        LDAP_TIMEOUT => ERROR_TIMEOUT,
        LDAP_AUTH_UNKNOWN => ERROR_DS_AUTH_UNKNOWN,
        LDAP_FILTER_ERROR => ERROR_DS_FILTER_UNKNOWN,
        LDAP_USER_CANCELLED => ERROR_CANCELLED,
        LDAP_PARAM_ERROR => ERROR_DS_PARAM_ERROR,
        LDAP_NO_MEMORY => ERROR_NOT_ENOUGH_MEMORY,
        LDAP_CONNECT_ERROR => ERROR_CONNECTION_UNAVAIL,
        LDAP_NOT_SUPPORTED => ERROR_DS_NOT_SUPPORTED,
        LDAP_CONTROL_NOT_FOUND => ERROR_DS_CONTROL_NOT_FOUND,
        LDAP_NO_RESULTS_RETURNED => ERROR_DS_NO_RESULTS_RETURNED,
        LDAP_MORE_RESULTS_TO_RETURN => ERROR_MORE_DATA,
        LDAP_CLIENT_LOOP => ERROR_DS_CLIENT_LOOP,
        LDAP_REFERRAL_LIMIT_EXCEEDED => ERROR_DS_REFERRAL_LIMIT_EXCEEDED,
        _ => err,
    }
}

/// Returns `units` up to its first NUL, as the C string functions read them.
pub(crate) fn cstr(units: &[u16]) -> &[u16] {
    let len = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    &units[..len]
}

/// Compares two NUL-terminated wide strings with ASCII case folding, as `wcsicmp` does for
/// ASCII names. Letters outside ASCII are compared as they are.
pub(crate) fn icase_cmp(a: &[u16], b: &[u16]) -> Ordering {
    folded(a).cmp(folded(b))
}

fn folded(units: &[u16]) -> impl Iterator<Item = u16> + '_ {
    cstr(units).iter().copied().map(fold)
}

fn fold(unit: u16) -> u16 {
    if matches!(unit, 0x61..=0x7a) {
        unit - 0x20
    } else {
        unit
    }
}

#[cfg(test)]
mod column_checks;
#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod open_checks;
#[cfg(test)]
mod oracle_checks;
#[cfg(test)]
mod property_checks;
#[cfg(test)]
mod schema_checks;
#[cfg(test)]
mod search_checks;
