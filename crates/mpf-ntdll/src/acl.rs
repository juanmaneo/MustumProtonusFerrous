//! Safe byte-slice model of `RtlFirstFreeAce` from Wine `dlls/ntdll/sec.c`.
//!
//! The implementation follows Wine's cursor checks without validating ACE
//! types or sizes. If the input slice is too short for an ACL header or an ACE
//! size field, it returns [`FirstFreeAceResult::Failed`] instead of reading
//! outside the slice.

const ACL_HEADER_SIZE: usize = 8;
const ACE_SIZE_OFFSET: usize = 2;
const ACE_SIZE_FIELD_SIZE: usize = 2;

/// The result of `RtlFirstFreeAce`, including its optional output pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FirstFreeAceResult {
    /// Wine returned `FALSE`; its output pointer is null.
    Failed,
    /// Wine returned `TRUE`; its output pointer may still be null.
    Succeeded {
        /// Byte offset from the start of the ACL to the free ACE position.
        ///
        /// `None` means Wine left its output pointer null, or the computed
        /// offset is outside the supplied slice and cannot be represented as
        /// a valid slice position.
        offset: Option<usize>,
    },
}

/// Finds the first free ACE position in a Windows-layout ACL byte slice.
///
/// The ACL header's `AclSize` and `AceCount` fields, and each ACE's `AceSize`
/// field, are read as little-endian 16-bit values. The offset is relative to
/// the beginning of `acl` and may be one past its end.
///
/// This preserves Wine's return behavior: an undersized declared ACL with no
/// ACEs can return `Succeeded { offset: None }`, while encountering an ACE
/// cursor at or beyond `AclSize` during iteration returns `Failed`. ACE sizes
/// are not otherwise validated. Missing header bytes or an unreadable ACE size
/// field safely return `Failed` instead of performing Wine's out-of-bounds
/// reads.
#[must_use]
pub fn rtl_first_free_ace(acl: &[u8]) -> FirstFreeAceResult {
    let Some(header) = acl.get(..ACL_HEADER_SIZE) else {
        return FirstFreeAceResult::Failed;
    };
    let acl_size = usize::from(u16::from_le_bytes([header[2], header[3]]));
    let ace_count = u16::from_le_bytes([header[4], header[5]]);
    let mut ace_offset = ACL_HEADER_SIZE;

    for _ in 0..ace_count {
        if ace_offset >= acl_size {
            return FirstFreeAceResult::Failed;
        }
        let Some(size_start) = ace_offset.checked_add(ACE_SIZE_OFFSET) else {
            return FirstFreeAceResult::Failed;
        };
        let Some(size_end) = size_start.checked_add(ACE_SIZE_FIELD_SIZE) else {
            return FirstFreeAceResult::Failed;
        };
        let Some(&[size_low, size_high]) = acl.get(size_start..size_end) else {
            return FirstFreeAceResult::Failed;
        };
        let ace_size = usize::from(u16::from_le_bytes([size_low, size_high]));

        // A cursor beyond the 16-bit ACL limit remains beyond it after overflow.
        ace_offset = ace_offset.saturating_add(ace_size);
    }

    let offset = (ace_offset <= acl_size && ace_offset <= acl.len()).then_some(ace_offset);
    FirstFreeAceResult::Succeeded { offset }
}
