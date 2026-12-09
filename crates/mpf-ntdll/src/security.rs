//! Safe models of pure security helpers from Wine `dlls/ntdll/sec.c`.
//!
//! Wine's ntdll test tree has no direct cases for the generic-mask and LUID
//! helpers; their behavior here follows the `sec.c` implementations.

/// `GENERIC_READ` access-mask bit.
pub const GENERIC_READ: u32 = 0x8000_0000;
/// `GENERIC_WRITE` access-mask bit.
pub const GENERIC_WRITE: u32 = 0x4000_0000;
/// `GENERIC_EXECUTE` access-mask bit.
pub const GENERIC_EXECUTE: u32 = 0x2000_0000;
/// `GENERIC_ALL` access-mask bit.
pub const GENERIC_ALL: u32 = 0x1000_0000;

/// The four access masks used by `RtlMapGenericMask`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenericMapping {
    /// Mapping for `GENERIC_READ`.
    pub generic_read: u32,
    /// Mapping for `GENERIC_WRITE`.
    pub generic_write: u32,
    /// Mapping for `GENERIC_EXECUTE`.
    pub generic_execute: u32,
    /// Mapping for `GENERIC_ALL`.
    pub generic_all: u32,
}

/// A Windows `LUID`, with a 32-bit low part and signed 32-bit high part.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Luid {
    /// Unsigned low 32 bits.
    pub low_part: u32,
    /// Signed high 32 bits.
    pub high_part: i32,
}

/// Returns whether `granted` contains every bit requested by `desired`, as
/// `RtlAreAllAccessesGranted` does.
#[must_use]
pub const fn rtl_are_all_accesses_granted(granted: u32, desired: u32) -> bool {
    (granted & desired) == desired
}

/// Returns whether `granted` contains any bit requested by `desired`, as
/// `RtlAreAnyAccessesGranted` does.
#[must_use]
pub const fn rtl_are_any_accesses_granted(granted: u32, desired: u32) -> bool {
    (granted & desired) != 0
}

/// Replaces generic access bits in `mask` using `mapping`, as
/// `RtlMapGenericMask` does. Mapping checks occur in read, write, execute, then
/// all order; all generic bits are cleared after the mappings have been ORed.
pub fn rtl_map_generic_mask(mask: &mut u32, mapping: &GenericMapping) {
    if *mask & GENERIC_READ != 0 {
        *mask |= mapping.generic_read;
    }
    if *mask & GENERIC_WRITE != 0 {
        *mask |= mapping.generic_write;
    }
    if *mask & GENERIC_EXECUTE != 0 {
        *mask |= mapping.generic_execute;
    }
    if *mask & GENERIC_ALL != 0 {
        *mask |= mapping.generic_all;
    }
    *mask &= !(GENERIC_READ | GENERIC_WRITE | GENERIC_EXECUTE | GENERIC_ALL);
}

/// Copies all fields from `source` to `destination`, as `RtlCopyLuid` does.
pub fn rtl_copy_luid(destination: &mut Luid, source: &Luid) {
    *destination = *source;
}

/// Returns whether both parts of `first` and `second` are equal, as
/// `RtlEqualLuid` does.
#[must_use]
pub const fn rtl_equal_luid(first: &Luid, second: &Luid) -> bool {
    first.low_part == second.low_part && first.high_part == second.high_part
}
