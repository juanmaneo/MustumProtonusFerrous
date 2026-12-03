//! Port of the portable logic in Wine's `dlls/powrprof/powrprof.c`.
//!
//! Ported:
//! - `IsPwrHibernateAllowed`, `IsPwrShutdownAllowed`, `IsPwrSuspendAllowed` over
//!   the `SYSTEM_POWER_CAPABILITIES` flags: [`is_pwr_hibernate_allowed`],
//!   [`is_pwr_shutdown_allowed`], [`is_pwr_suspend_allowed`]
//! - `GetPwrDiskSpindownRange` after its registry reads: [`disk_spindown_range`]
//! - The `wcstol(value, NULL, 10)` parse of the registry values: [`wcstol_decimal`]
//!
//! Wine's fixed stub results are exposed as safe Rust functions.
//! [`get_pwr_disk_spindown_range`] also validates missing output arguments.
//!
//! The port does not perform `NtPowerInformation` calls, registry access, or
//! semaphore and DLL lifecycle operations. `GetCurrentPowerPolicies` exposes
//! only Wine's fixed return value, not its OS queries.

#![forbid(unsafe_code)]

mod capabilities;
mod stubs;
mod wcstol;

pub use stubs::*;

pub use capabilities::{
    is_pwr_hibernate_allowed, is_pwr_shutdown_allowed, is_pwr_suspend_allowed,
    SystemPowerCapabilities,
};
pub use wcstol::wcstol_decimal;

/// `GetPwrDiskSpindownRange` defaults, used when the registry value cannot be read.
const DEFAULT_SPINDOWN_MAX: u32 = 3600;
const DEFAULT_SPINDOWN_MIN: u32 = 3;

/// Size of the `BYTE lpValue[40]` buffer. Larger values fail with `ERROR_MORE_DATA`.
const SPINDOWN_VALUE_BUFFER_BYTES: usize = 40;

/// `GetPwrDiskSpindownRange` after its registry reads, returning `(RangeMax, RangeMin)`.
///
/// `max` and `min` hold the raw `DiskSpindownMax` and `DiskSpindownMin` data, or
/// `None` when that value cannot be read. A failed key open is `None` for both,
/// because the C code then takes the same defaults as two failed queries. The C
/// function returns TRUE when both output arguments are present, so this helper
/// needs no success flag.
pub fn disk_spindown_range(max: Option<&[u8]>, min: Option<&[u8]>) -> (u32, u32) {
    (
        spindown_value(max, DEFAULT_SPINDOWN_MAX),
        spindown_value(min, DEFAULT_SPINDOWN_MIN),
    )
}

/// Writes the spindown range after validating both output arguments.
///
/// Registry values are supplied as in [`disk_spindown_range`].
///
/// # Errors
/// Returns [`PowerError::InvalidParameter`] if either output is missing, without
/// modifying either output.
pub fn get_pwr_disk_spindown_range(
    max: Option<&[u8]>,
    min: Option<&[u8]>,
    range_max: Option<&mut u32>,
    range_min: Option<&mut u32>,
) -> PowerResult {
    let (Some(range_max), Some(range_min)) = (range_max, range_min) else {
        return Err(PowerError::InvalidParameter);
    };
    (*range_max, *range_min) = disk_spindown_range(max, min);
    Ok(())
}

fn spindown_value(data: Option<&[u8]>, default: u32) -> u32 {
    match data {
        Some(bytes) if bytes.len() <= SPINDOWN_VALUE_BUFFER_BYTES => wcstol_decimal(bytes) as u32,
        _ => default,
    }
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
