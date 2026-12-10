//! Version-condition masks for `VerifyVersionInfo`.
//!
//! Mirrors `VerSetConditionMask` in `dlls/ntdll/version.c` of Wine 11.22.

/// Type-mask bits paired with their condition-field shift, highest priority first.
/// Only the first recognized bit in a type mask contributes to the result.
const CONDITION_FIELDS: [(u32, u32); 8] = [
    (0x80, 21), // VER_PRODUCT_TYPE
    (0x40, 18), // VER_SUITENAME
    (0x20, 15), // VER_SERVICEPACKMAJOR
    (0x10, 12), // VER_SERVICEPACKMINOR
    (0x08, 9),  // VER_PLATFORMID
    (0x04, 6),  // VER_BUILDNUMBER
    (0x02, 3),  // VER_MAJORVERSION
    (0x01, 0),  // VER_MINORVERSION
];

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
