//! Safe byte-slice models of ACL helpers from Wine `dlls/ntdll/sec.c`.
//!
//! The implementations preserve Wine's ACL header and cursor behavior while
//! checking every slice access before reading or writing it.

use crate::ntstatus::{
    NtStatus, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_PARAMETER, STATUS_SUCCESS,
};

const ACL_HEADER_SIZE: u16 = 8;
const ACE_SIZE_OFFSET: usize = 2;
const ACE_SIZE_FIELD_SIZE: usize = 2;
const MIN_ACL_REVISION: u8 = 2;
const MAX_ACL_REVISION: u8 = 4;

/// Initializes an ACL header in `acl`, as Wine `RtlCreateAcl` does.
///
/// `revision` must be from 2 through 4. `size` is the declared ACL size and
/// must be between the eight-byte header size and `u16::MAX`; the provided
/// slice must contain at least `size` bytes. Only the header is initialized,
/// and bytes after it remain unchanged.
///
/// # Status
/// Returns `STATUS_INVALID_PARAMETER` for an unsupported revision or a size
/// above `u16::MAX`, `STATUS_BUFFER_TOO_SMALL` when the declared size is shorter
/// than the ACL header or the slice is shorter than the declared size, and
/// `STATUS_SUCCESS` after initializing the header. Revision validation occurs
/// before size validation, matching Wine.
#[must_use]
pub fn rtl_create_acl(acl: &mut [u8], size: u32, revision: u32) -> NtStatus {
    let revision_byte = match u8::try_from(revision) {
        Ok(revision_byte) => revision_byte,
        Err(_) => return STATUS_INVALID_PARAMETER,
    };
    if !(MIN_ACL_REVISION..=MAX_ACL_REVISION).contains(&revision_byte) {
        return STATUS_INVALID_PARAMETER;
    }
    if size < u32::from(ACL_HEADER_SIZE) {
        return STATUS_BUFFER_TOO_SMALL;
    }
    let acl_size = match u16::try_from(size) {
        Ok(acl_size) => acl_size,
        Err(_) => return STATUS_INVALID_PARAMETER,
    };
    let Some(header) = acl
        .get_mut(..usize::from(acl_size))
        .and_then(|buffer| buffer.get_mut(..usize::from(ACL_HEADER_SIZE)))
    else {
        return STATUS_BUFFER_TOO_SMALL;
    };

    header.fill(0);
    header[0] = revision_byte;
    header[2..4].copy_from_slice(&acl_size.to_le_bytes());
    STATUS_SUCCESS
}

/// Returns whether the ACL is valid according to Wine `RtlValidAcl`.
///
/// The revision must be from 2 through 4, and the declared ACL size must fit
/// inside `acl`. ACE sizes are consumed as little-endian 16-bit values without
/// additional structural validation. Wine accepts a cursor exactly at
/// `AclSize`; a missing ACL header or unreadable ACE size returns `false` here
/// instead of reading outside the slice.
#[must_use]
pub fn rtl_valid_acl(acl: &[u8]) -> bool {
    let Some(header) = acl.get(..usize::from(ACL_HEADER_SIZE)) else {
        return false;
    };
    if !(MIN_ACL_REVISION..=MAX_ACL_REVISION).contains(&header[0]) {
        return false;
    }

    let acl_size = usize::from(u16::from_le_bytes([header[2], header[3]]));
    if acl_size > acl.len() {
        return false;
    }
    let ace_count = u16::from_le_bytes([header[4], header[5]]);
    let mut ace_offset = usize::from(ACL_HEADER_SIZE);

    for _ in 0..ace_count {
        if ace_offset > acl_size {
            return false;
        }
        let Some(size_start) = ace_offset.checked_add(ACE_SIZE_OFFSET) else {
            return false;
        };
        let Some(size_end) = size_start.checked_add(ACE_SIZE_FIELD_SIZE) else {
            return false;
        };
        let Some(&[size_low, size_high]) = acl.get(size_start..size_end) else {
            return false;
        };
        let ace_size = usize::from(u16::from_le_bytes([size_low, size_high]));
        ace_offset = ace_offset.saturating_add(ace_size);
    }

    ace_offset <= acl_size
}

/// The result of `RtlGetAce`, preserving its status and optional offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum GetAceResult {
    /// The index was at least `AceCount`; Wine returns `STATUS_INVALID_PARAMETER`.
    InvalidIndex,
    /// Wine returned `STATUS_SUCCESS` and set the output pointer.
    Succeeded {
        /// Byte offset of the requested ACE, if it lies within the supplied
        /// slice. `None` means the computed pointer is outside that slice.
        offset: Option<usize>,
    },
    /// The slice is missing the ACL header or an `AceSize` field Wine reads.
    TruncatedInput,
}

/// Returns the byte offset for ACE `index`, as Wine `RtlGetAce` does.
///
/// `AceCount` is checked before walking earlier ACEs. The implementation does
/// not validate `AclRevision`, `AclSize`, or ACE structure, matching Wine. A
/// missing header or preceding `AceSize` field returns
/// [`GetAceResult::TruncatedInput`] rather than reading out of bounds.
#[must_use]
pub fn rtl_get_ace(acl: &[u8], index: u32) -> GetAceResult {
    let Some(header) = acl.get(..usize::from(ACL_HEADER_SIZE)) else {
        return GetAceResult::TruncatedInput;
    };
    let ace_count = u32::from(u16::from_le_bytes([header[4], header[5]]));
    if index >= ace_count {
        return GetAceResult::InvalidIndex;
    }

    let mut ace_offset = usize::from(ACL_HEADER_SIZE);
    for _ in 0..index {
        let Some(size_start) = ace_offset.checked_add(ACE_SIZE_OFFSET) else {
            return GetAceResult::TruncatedInput;
        };
        let Some(size_end) = size_start.checked_add(ACE_SIZE_FIELD_SIZE) else {
            return GetAceResult::TruncatedInput;
        };
        let Some(&[size_low, size_high]) = acl.get(size_start..size_end) else {
            return GetAceResult::TruncatedInput;
        };
        let ace_size = usize::from(u16::from_le_bytes([size_low, size_high]));
        ace_offset = ace_offset.saturating_add(ace_size);
    }

    let offset = (ace_offset <= acl.len()).then_some(ace_offset);
    GetAceResult::Succeeded { offset }
}

/// The result of `RtlDeleteAce`, including safe-slice failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DeleteAceResult {
    /// The index was at least `AceCount`; Wine returns `STATUS_INVALID_PARAMETER`.
    InvalidIndex,
    /// Wine returned `STATUS_SUCCESS` after shifting the remaining ACE bytes.
    Deleted,
    /// Required bytes were missing from the slice; the ACL was not modified.
    TruncatedInput,
}

/// Deletes ACE `index`, as Wine `RtlDeleteAce` does.
///
/// The routine uses `AceCount` and each `AceSize` to find and move the ACEs
/// after the target. It does not validate `AclRevision`, `AclSize`, or ACE
/// structure. Missing bytes that Wine would read or move return
/// [`DeleteAceResult::TruncatedInput`] before any mutation.
#[must_use]
pub fn rtl_delete_ace(acl: &mut [u8], index: u32) -> DeleteAceResult {
    let Some(header) = acl.get(..usize::from(ACL_HEADER_SIZE)) else {
        return DeleteAceResult::TruncatedInput;
    };
    let ace_count = u16::from_le_bytes([header[4], header[5]]);
    let target_offset = match rtl_get_ace(acl, index) {
        GetAceResult::InvalidIndex => return DeleteAceResult::InvalidIndex,
        GetAceResult::Succeeded {
            offset: Some(offset),
        } => offset,
        GetAceResult::Succeeded { offset: None } | GetAceResult::TruncatedInput => {
            return DeleteAceResult::TruncatedInput;
        }
    };

    let Some(target_size_start) = target_offset.checked_add(ACE_SIZE_OFFSET) else {
        return DeleteAceResult::TruncatedInput;
    };
    let Some(target_size_end) = target_size_start.checked_add(ACE_SIZE_FIELD_SIZE) else {
        return DeleteAceResult::TruncatedInput;
    };
    let Some(&[target_size_low, target_size_high]) = acl.get(target_size_start..target_size_end)
    else {
        return DeleteAceResult::TruncatedInput;
    };
    let target_size = usize::from(u16::from_le_bytes([target_size_low, target_size_high]));
    let Some(source_start) = target_offset.checked_add(target_size) else {
        return DeleteAceResult::TruncatedInput;
    };

    let remaining_ace_count = u32::from(ace_count) - index - 1;
    let mut following_offset = source_start;
    let mut copy_len = 0_usize;
    for _ in 0..remaining_ace_count {
        let Some(size_start) = following_offset.checked_add(ACE_SIZE_OFFSET) else {
            return DeleteAceResult::TruncatedInput;
        };
        let Some(size_end) = size_start.checked_add(ACE_SIZE_FIELD_SIZE) else {
            return DeleteAceResult::TruncatedInput;
        };
        let Some(&[size_low, size_high]) = acl.get(size_start..size_end) else {
            return DeleteAceResult::TruncatedInput;
        };
        let following_size = usize::from(u16::from_le_bytes([size_low, size_high]));
        let Some(next_copy_len) = copy_len.checked_add(following_size) else {
            return DeleteAceResult::TruncatedInput;
        };
        let Some(next_following_offset) = following_offset.checked_add(following_size) else {
            return DeleteAceResult::TruncatedInput;
        };
        copy_len = next_copy_len;
        following_offset = next_following_offset;
    }

    if copy_len != 0 {
        let Some(source_end) = source_start.checked_add(copy_len) else {
            return DeleteAceResult::TruncatedInput;
        };
        let Some(destination_end) = target_offset.checked_add(copy_len) else {
            return DeleteAceResult::TruncatedInput;
        };
        if acl.get(source_start..source_end).is_none()
            || acl.get(target_offset..destination_end).is_none()
        {
            return DeleteAceResult::TruncatedInput;
        }
        acl.copy_within(source_start..source_end, target_offset);
    }

    let new_ace_count = ace_count - 1;
    acl[4..6].copy_from_slice(&new_ace_count.to_le_bytes());
    DeleteAceResult::Deleted
}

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
    let Some(header) = acl.get(..usize::from(ACL_HEADER_SIZE)) else {
        return FirstFreeAceResult::Failed;
    };
    let acl_size = usize::from(u16::from_le_bytes([header[2], header[3]]));
    let ace_count = u16::from_le_bytes([header[4], header[5]]);
    let mut ace_offset = usize::from(ACL_HEADER_SIZE);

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
