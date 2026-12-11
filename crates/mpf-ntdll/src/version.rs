//! Version helpers from `dlls/ntdll/version.c` of Wine 11.22.

use crate::ntstatus::{
    NtStatus, STATUS_INVALID_PARAMETER, STATUS_REVISION_MISMATCH, STATUS_SUCCESS,
};

/// Compare the minor version.
pub const VER_MINORVERSION: u32 = 1;
/// Compare the major version.
pub const VER_MAJORVERSION: u32 = 2;
/// Compare the build number.
pub const VER_BUILDNUMBER: u32 = 4;
/// Compare the platform identifier.
pub const VER_PLATFORMID: u32 = 8;
/// Compare the service pack minor version.
pub const VER_SERVICEPACKMINOR: u32 = 16;
/// Compare the service pack major version.
pub const VER_SERVICEPACKMAJOR: u32 = 32;
/// Compare the suite mask.
pub const VER_SUITENAME: u32 = 64;
/// Compare the product type.
pub const VER_PRODUCT_TYPE: u32 = 128;
/// Require equality.
pub const VER_EQUAL: u8 = 1;
/// Require a greater value.
pub const VER_GREATER: u8 = 2;
/// Require a greater or equal value.
pub const VER_GREATER_EQUAL: u8 = 3;
/// Require a lesser value.
pub const VER_LESS: u8 = 4;
/// Require a lesser or equal value.
pub const VER_LESS_EQUAL: u8 = 5;
/// Require all requested suite bits.
pub const VER_AND: u8 = 6;
/// Require any requested suite bit, unless none are requested.
pub const VER_OR: u8 = 7;

/// Version fields used by `rtl_verify_version_info`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OsVersionInfoEx {
    /// Major version.
    pub major: u32,
    /// Minor version.
    pub minor: u32,
    /// Build number.
    pub build: u32,
    /// Platform identifier.
    pub platform_id: u32,
    /// Service pack major version.
    pub service_pack_major: u16,
    /// Service pack minor version.
    pub service_pack_minor: u16,
    /// Product suite bits.
    pub suite_mask: u16,
    /// Product type.
    pub product_type: u8,
}

/// Current version values consumed by [`rtl_get_version`].
///
/// The CSD version is the fixed-size UTF-16 source field used by Wine's `wcscpy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtlGetVersionData {
    /// Numeric OS version fields.
    pub version: OsVersionInfoEx,
    /// Null-terminated UTF-16 service-pack description, or an empty array.
    pub csd_version: [u16; 128],
}

impl Default for RtlGetVersionData {
    fn default() -> Self {
        Self {
            version: OsVersionInfoEx::default(),
            csd_version: [0; 128],
        }
    }
}

/// Safe Rust representation of the caller's `RTL_OSVERSIONINFOEXW` buffer.
///
/// `size` models the input `dwOSVersionInfoSize` field. The Rust value always
/// contains enough storage for every field; this size controls only whether Wine
/// writes the extended fields.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtlOsVersionInfo {
    /// Caller-supplied `dwOSVersionInfoSize`.
    pub size: u32,
    /// Major version.
    pub major: u32,
    /// Minor version.
    pub minor: u32,
    /// Build number.
    pub build: u32,
    /// Platform identifier.
    pub platform_id: u32,
    /// Null-terminated UTF-16 service-pack description.
    pub csd_version: [u16; 128],
    /// Service pack major version; written only for the exact extended size.
    pub service_pack_major: u16,
    /// Service pack minor version; written only for the exact extended size.
    pub service_pack_minor: u16,
    /// Product suite bits; written only for the exact extended size.
    pub suite_mask: u16,
    /// Product type; written only for the exact extended size.
    pub product_type: u8,
    /// Reserved byte, which Wine leaves unchanged.
    pub reserved: u8,
}

impl Default for RtlOsVersionInfo {
    fn default() -> Self {
        Self {
            size: 0,
            major: 0,
            minor: 0,
            build: 0,
            platform_id: 0,
            csd_version: [0; 128],
            service_pack_major: 0,
            service_pack_minor: 0,
            suite_mask: 0,
            product_type: 0,
            reserved: 0,
        }
    }
}

/// Size of the base `RTL_OSVERSIONINFOW` structure in bytes.
pub const RTL_OSVERSIONINFOW_SIZE: u32 = 276;
/// Size of the extended `RTL_OSVERSIONINFOEXW` structure in bytes.
pub const RTL_OSVERSIONINFOEXW_SIZE: u32 = std::mem::size_of::<RtlOsVersionInfo>() as u32;

/// Reports explicitly supplied current-version values using Wine's
/// `RtlGetVersion` behavior.
///
/// Wine copies the base fields regardless of `output.size`. It copies the CSD
/// version through its first UTF-16 NUL, writes the extended fields only when
/// `size` is exactly [`RTL_OSVERSIONINFOEXW_SIZE`], leaves `size` and `reserved`
/// unchanged, and returns [`STATUS_SUCCESS`] for every valid Rust reference. The
/// fixed-size Rust output safely represents the caller buffer even when its
/// declared size is smaller than the native structure.
#[must_use]
pub fn rtl_get_version(current: &RtlGetVersionData, output: &mut RtlOsVersionInfo) -> NtStatus {
    output.major = current.version.major;
    output.minor = current.version.minor;
    output.build = current.version.build;
    output.platform_id = current.version.platform_id;
    let csd_length = current
        .csd_version
        .iter()
        .position(|&unit| unit == 0)
        .map_or(current.csd_version.len(), |terminator| terminator + 1);
    output.csd_version[..csd_length].copy_from_slice(&current.csd_version[..csd_length]);

    if output.size == RTL_OSVERSIONINFOEXW_SIZE {
        output.service_pack_major = current.version.service_pack_major;
        output.service_pack_minor = current.version.service_pack_minor;
        output.suite_mask = current.version.suite_mask;
        output.product_type = current.version.product_type;
    }

    STATUS_SUCCESS
}

/// Type-mask bits paired with their condition-field shift, highest priority first.
/// Only the first recognized bit in a type mask contributes to the result.
const CONDITION_FIELDS: [(u32, u32); 8] = [
    (VER_PRODUCT_TYPE, 21),
    (VER_SUITENAME, 18),
    (VER_SERVICEPACKMAJOR, 15),
    (VER_SERVICEPACKMINOR, 12),
    (VER_PLATFORMID, 9),
    (VER_BUILDNUMBER, 6),
    (VER_MAJORVERSION, 3),
    (VER_MINORVERSION, 0),
];

/// Reads the 3-bit condition for `field`. Each field's condition sits at three bits per
/// index of its field bit, so the shift is `3 * trailing_zeros(field)`.
fn field_condition(mask: u64, field: u32) -> u8 {
    let shift = field.trailing_zeros() * 3;
    (mask >> shift).to_le_bytes()[0] & 7
}

fn compare(left: u32, right: u32, condition: u8) -> NtStatus {
    let matches = match condition {
        VER_EQUAL => left == right,
        VER_GREATER => left > right,
        VER_GREATER_EQUAL => left >= right,
        VER_LESS => left < right,
        VER_LESS_EQUAL => left <= right,
        _ => false,
    };
    if matches {
        STATUS_SUCCESS
    } else {
        STATUS_REVISION_MISMATCH
    }
}

fn update_condition(last: &mut u8, next: u8) -> u8 {
    match *last {
        0 => *last = next,
        VER_EQUAL if (VER_EQUAL..=VER_LESS_EQUAL).contains(&next) => {
            *last = next;
            return next;
        }
        VER_GREATER | VER_GREATER_EQUAL if (VER_EQUAL..=VER_GREATER_EQUAL).contains(&next) => {
            return next;
        }
        VER_LESS | VER_LESS_EQUAL
            if next == VER_EQUAL || (VER_LESS..=VER_LESS_EQUAL).contains(&next) =>
        {
            return next;
        }
        _ => {}
    }
    if next == 0 {
        *last |= 0x10;
    }
    *last & 0xf
}

/// Compares supplied version fields using Wine's `RtlVerifyVersionInfo` rules.
///
/// The caller supplies the current version; no process or registry state is consulted.
/// Returns `STATUS_INVALID_PARAMETER` for empty masks or an invalid suite condition,
/// and `STATUS_REVISION_MISMATCH` when a selected comparison fails.
#[must_use]
pub fn rtl_verify_version_info(
    current: &OsVersionInfoEx,
    requested: &OsVersionInfoEx,
    type_mask: u32,
    condition_mask: u64,
) -> NtStatus {
    if type_mask == 0 || condition_mask == 0 {
        return STATUS_INVALID_PARAMETER;
    }
    if type_mask & VER_PRODUCT_TYPE != 0 {
        let status = compare(
            u32::from(current.product_type),
            u32::from(requested.product_type),
            field_condition(condition_mask, VER_PRODUCT_TYPE),
        );
        if status != STATUS_SUCCESS {
            return status;
        }
    }
    if type_mask & VER_SUITENAME != 0 {
        let shared = requested.suite_mask & current.suite_mask;
        match field_condition(condition_mask, VER_SUITENAME) {
            VER_AND if shared != requested.suite_mask => return STATUS_REVISION_MISMATCH,
            VER_OR if shared == 0 && requested.suite_mask != 0 => return STATUS_REVISION_MISMATCH,
            VER_AND | VER_OR => {}
            _ => return STATUS_INVALID_PARAMETER,
        }
    }
    for (field, left, right) in [
        (VER_PLATFORMID, current.platform_id, requested.platform_id),
        (VER_BUILDNUMBER, current.build, requested.build),
    ] {
        if type_mask & field != 0 {
            let status = compare(left, right, field_condition(condition_mask, field));
            if status != STATUS_SUCCESS {
                return status;
            }
        }
    }
    let mut last = 0;
    let mut status = STATUS_SUCCESS;
    for (field, left, right) in [
        (VER_MAJORVERSION, current.major, requested.major),
        (VER_MINORVERSION, current.minor, requested.minor),
        (
            VER_SERVICEPACKMAJOR,
            u32::from(current.service_pack_major),
            u32::from(requested.service_pack_major),
        ),
        (
            VER_SERVICEPACKMINOR,
            u32::from(current.service_pack_minor),
            u32::from(requested.service_pack_minor),
        ),
    ] {
        if type_mask & field != 0 {
            let active = update_condition(&mut last, field_condition(condition_mask, field));
            status = compare(left, right, active);
            // Wine only descends to the next field when this one is equal and its
            // condition is a comparison; a failed strict comparison on equal values
            // is therefore overridden by the next field's result.
            if left != right || !(VER_EQUAL..=VER_LESS_EQUAL).contains(&active) {
                break;
            }
        }
    }
    status
}

/// Reports the supplied current version in the optional output slots.
///
/// Like Wine's `RtlGetNtVersionNumbers`, the build output includes the
/// `0xf000_0000` marker. The caller supplies the current version because this
/// crate does not maintain Wine's process-wide version state.
pub fn rtl_get_nt_version_numbers(
    current_major: u32,
    current_minor: u32,
    current_build: u32,
    major: Option<&mut u32>,
    minor: Option<&mut u32>,
    build: Option<&mut u32>,
) {
    if let Some(output) = major {
        *output = current_major;
    }
    if let Some(output) = minor {
        *output = current_minor;
    }
    if let Some(output) = build {
        *output = 0xf000_0000 | current_build;
    }
}

/// Workstation product type (`VER_NT_WORKSTATION`).
pub const VER_NT_WORKSTATION: u8 = 1;
/// Server product type (`VER_NT_SERVER`).
pub const VER_NT_SERVER: u8 = 3;
/// Undefined Windows product (`PRODUCT_UNDEFINED`).
pub const PRODUCT_UNDEFINED: u32 = 0;
/// Windows Ultimate N product (`PRODUCT_ULTIMATE_N`).
pub const PRODUCT_ULTIMATE_N: u32 = 0x1c;
/// Windows Standard Server product (`PRODUCT_STANDARD_SERVER`).
pub const PRODUCT_STANDARD_SERVER: u32 = 7;

/// Models Wine 11.22 `RtlGetProductInfo` from `dlls/ntdll/version.c`.
///
/// The current product type is supplied explicitly instead of reading process state.
/// Minor and service-pack versions are omitted because Wine ignores them. A missing
/// output returns false; a major version below 6 writes `PRODUCT_UNDEFINED` and
/// returns false. Otherwise the output identifies a workstation or standard server.
#[must_use]
pub fn rtl_get_product_info(
    current_product_type: u8,
    os_major: u32,
    output: Option<&mut u32>,
) -> bool {
    let Some(output) = output else {
        return false;
    };
    if os_major < 6 {
        *output = PRODUCT_UNDEFINED;
        return false;
    }
    *output = if current_product_type == VER_NT_WORKSTATION {
        PRODUCT_ULTIMATE_N
    } else {
        PRODUCT_STANDARD_SERVER
    };
    true
}

/// Writes a 3-bit version condition into `condition_mask` for the field selected by `type_mask`.
///
/// `condition` is truncated to its low three bits. The result is ORed into the existing mask.
/// If `type_mask` has no recognized field bit, `condition_mask` is returned unchanged.
#[must_use]
pub fn ver_set_condition_mask(condition_mask: u64, type_mask: u32, condition: u8) -> u64 {
    let condition_bits = u64::from(condition & 0x7);
    CONDITION_FIELDS
        .iter()
        .find(|(field, _)| type_mask & field != 0)
        .map_or(condition_mask, |&(_, shift)| {
            condition_mask | (condition_bits << shift)
        })
}
