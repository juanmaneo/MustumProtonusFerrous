//! Deterministic helpers from Wine's `dlls/mpr` implementation.

mod pwcache;

pub use pwcache::{ctox, decode_value_name, hex_digit, select_resource, value_name, value_prefix};

/// Computes the allocation size Wine uses for a `PASSWORD_CACHE_ENTRY` with
/// `resource_len` resource bytes and `password_len` password bytes.
///
/// Wine computes this as `offsetof(PASSWORD_CACHE_ENTRY, abResource[resource_len + password_len])`.
/// The fixed fields occupy eight bytes before `abResource`.
pub fn password_cache_entry_allocation_size(
    resource_len: usize,
    password_len: usize,
) -> Option<usize> {
    resource_len.checked_add(password_len)?.checked_add(8)
}

/// Decodes two ASCII hexadecimal digits into one byte.
pub fn decode_hex_pair(high: u8, low: u8) -> Option<u8> {
    let high = pwcache::ctox(high)?;
    let low = pwcache::ctox(low)?;
    Some((high << 4) | low)
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
