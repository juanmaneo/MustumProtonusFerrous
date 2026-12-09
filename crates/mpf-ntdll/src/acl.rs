//! Safe byte-slice models of ACL helpers from Wine `dlls/ntdll/sec.c`.
//!
//! The implementations preserve Wine's ACL header and cursor behavior while
//! checking every slice access before reading or writing it.

use crate::ntstatus::{
    NtStatus, STATUS_ALLOTTED_SPACE_EXCEEDED, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_ACL,
    STATUS_INVALID_PARAMETER, STATUS_INVALID_SID, STATUS_NOT_IMPLEMENTED, STATUS_REVISION_MISMATCH,
    STATUS_SUCCESS,
};
use crate::sid::{rtl_length_sid, rtl_valid_sid};

const ACL_HEADER_SIZE: u16 = 8;
const ACL_REVISION_INFORMATION_CLASS: u32 = 1;
const ACL_SIZE_INFORMATION_CLASS: u32 = 2;
const ACL_REVISION_INFORMATION_SIZE: usize = 4;
const ACL_SIZE_INFORMATION_SIZE: usize = 12;
const ACE_HEADER_SIZE: usize = 4;
const ACE_SIZE_OFFSET: usize = 2;
const ACE_SIZE_FIELD_SIZE: usize = 2;
const ACCESS_MASK_SIZE: usize = 4;
const ACCESS_ACE_FIXED_SIZE: usize = ACE_HEADER_SIZE + ACCESS_MASK_SIZE;
const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
const ACCESS_DENIED_ACE_TYPE: u8 = 1;
const SYSTEM_AUDIT_ACE_TYPE: u8 = 2;
const SYSTEM_MANDATORY_LABEL_ACE_TYPE: u8 = 0x11;
const SYSTEM_MANDATORY_LABEL_VALID_MASK: u32 = 0x7;
const SYSTEM_PROCESS_TRUST_LABEL_ACE_TYPE: u8 = 0x14;
const SYSTEM_PROCESS_TRUST_LABEL_VALID_MASK: u32 = 0x00ff_ffff;
const SUCCESSFUL_ACCESS_ACE_FLAG: u32 = 0x40;
const FAILED_ACCESS_ACE_FLAG: u32 = 0x80;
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

/// Appends an ACE byte stream, as Wine `RtlAddAce` does.
///
/// Wine validates the destination ACL, locates its first free ACE, counts the
/// input ACEs by advancing through their `AceSize` fields, checks the requested
/// byte length against `AclSize`, then copies exactly that many bytes. The
/// `_ace_count_hint` argument is ignored. If `revision` exceeds the current ACL
/// revision, its low byte is stored, matching Wine's `DWORD`-to-byte assignment.
///
/// # Status
/// Returns `STATUS_INVALID_PARAMETER` for an invalid ACL, insufficient ACL
/// capacity, or input bytes that cannot be safely read. A zero-sized source ACE
/// is rejected with `STATUS_INVALID_PARAMETER` rather than allowing Wine's
/// cursor loop to make no progress. Returns `STATUS_ALLOTTED_SPACE_EXCEEDED` if
/// Wine's first-free-ACE result has a null pointer, and `STATUS_SUCCESS` after
/// copying the bytes and updating the ACL header.
#[must_use]
pub fn rtl_add_ace(
    acl: &mut [u8],
    revision: u32,
    _ace_count_hint: u32,
    aces: &[u8],
    byte_length: u32,
) -> NtStatus {
    if !rtl_valid_acl(acl) {
        return STATUS_INVALID_PARAMETER;
    }
    let target_offset = match rtl_first_free_ace(acl) {
        FirstFreeAceResult::Failed => return STATUS_INVALID_PARAMETER,
        FirstFreeAceResult::Succeeded {
            offset: Some(offset),
        } => offset,
        FirstFreeAceResult::Succeeded { offset: None } => {
            return STATUS_ALLOTTED_SPACE_EXCEEDED;
        }
    };
    let Some(header) = acl.get(..usize::from(ACL_HEADER_SIZE)) else {
        return STATUS_INVALID_PARAMETER;
    };
    let acl_size = usize::from(u16::from_le_bytes([header[2], header[3]]));
    let ace_count = u16::from_le_bytes([header[4], header[5]]);
    let byte_length = match usize::try_from(byte_length) {
        Ok(byte_length) => byte_length,
        Err(_) => return STATUS_INVALID_PARAMETER,
    };

    let mut source_offset = 0_usize;
    let mut added_ace_count = 0_u32;
    while source_offset < byte_length {
        let Some(size_start) = source_offset.checked_add(ACE_SIZE_OFFSET) else {
            return STATUS_INVALID_PARAMETER;
        };
        let Some(size_end) = size_start.checked_add(ACE_SIZE_FIELD_SIZE) else {
            return STATUS_INVALID_PARAMETER;
        };
        let Some(&[size_low, size_high]) = aces.get(size_start..size_end) else {
            return STATUS_INVALID_PARAMETER;
        };
        let ace_size = usize::from(u16::from_le_bytes([size_low, size_high]));
        if ace_size == 0 {
            return STATUS_INVALID_PARAMETER;
        }
        let Some(next_source_offset) = source_offset.checked_add(ace_size) else {
            return STATUS_INVALID_PARAMETER;
        };
        let Some(next_ace_count) = added_ace_count.checked_add(1) else {
            return STATUS_INVALID_PARAMETER;
        };
        source_offset = next_source_offset;
        added_ace_count = next_ace_count;
    }

    let Some(destination_end) = target_offset.checked_add(byte_length) else {
        return STATUS_INVALID_PARAMETER;
    };
    if destination_end > acl_size {
        return STATUS_INVALID_PARAMETER;
    }
    let Some(source) = aces.get(..byte_length) else {
        return STATUS_INVALID_PARAMETER;
    };
    let Some(destination) = acl.get_mut(target_offset..destination_end) else {
        return STATUS_INVALID_PARAMETER;
    };
    destination.copy_from_slice(source);

    let new_ace_count = u32::from(ace_count).wrapping_add(added_ace_count);
    let count_bytes = new_ace_count.to_le_bytes();
    acl[4..6].copy_from_slice(&count_bytes[..2]);
    if revision > u32::from(acl[0]) {
        acl[0] = revision.to_le_bytes()[0];
    }
    STATUS_SUCCESS
}

fn add_access_ace(
    acl: &mut [u8],
    ace_revision: u32,
    ace_flags: u32,
    access_mask: u32,
    sid: &[u8],
    ace_type: u8,
) -> NtStatus {
    if !rtl_valid_sid(sid) {
        return STATUS_INVALID_SID;
    }
    let Some(header) = acl.get(..usize::from(ACL_HEADER_SIZE)) else {
        return STATUS_INVALID_ACL;
    };
    let acl_revision = header[0];
    if acl_revision > MAX_ACL_REVISION || ace_revision > u32::from(MAX_ACL_REVISION) {
        return STATUS_REVISION_MISMATCH;
    }
    let ace_revision = match u8::try_from(ace_revision) {
        Ok(revision) => revision,
        Err(_) => return STATUS_REVISION_MISMATCH,
    };
    if !rtl_valid_acl(acl) {
        return STATUS_INVALID_ACL;
    }
    let target_offset = match rtl_first_free_ace(acl) {
        FirstFreeAceResult::Failed => return STATUS_INVALID_ACL,
        FirstFreeAceResult::Succeeded {
            offset: Some(offset),
        } => offset,
        FirstFreeAceResult::Succeeded { offset: None } => {
            return STATUS_ALLOTTED_SPACE_EXCEEDED;
        }
    };
    let Some(header) = acl.get(..usize::from(ACL_HEADER_SIZE)) else {
        return STATUS_INVALID_ACL;
    };
    let acl_size = usize::from(u16::from_le_bytes([header[2], header[3]]));
    let ace_count = u16::from_le_bytes([header[4], header[5]]);
    let sid_length = match rtl_length_sid(sid) {
        Ok(length) => match usize::try_from(length) {
            Ok(length) => length,
            Err(_) => return STATUS_INVALID_SID,
        },
        Err(_) => return STATUS_INVALID_SID,
    };
    let Some(ace_size) = ACCESS_ACE_FIXED_SIZE.checked_add(sid_length) else {
        return STATUS_ALLOTTED_SPACE_EXCEEDED;
    };
    let Some(destination_end) = target_offset.checked_add(ace_size) else {
        return STATUS_ALLOTTED_SPACE_EXCEEDED;
    };
    if destination_end > acl_size {
        return STATUS_ALLOTTED_SPACE_EXCEEDED;
    }
    let Ok(ace_size_field) = u16::try_from(ace_size) else {
        return STATUS_ALLOTTED_SPACE_EXCEEDED;
    };
    // RtlValidSid checks only the header; preflight RtlCopySid's read to avoid a partial ACE write.
    let Some(sid_bytes) = sid.get(..sid_length) else {
        return STATUS_INVALID_SID;
    };
    let Some(ace) = acl.get_mut(target_offset..destination_end) else {
        return STATUS_INVALID_ACL;
    };

    ace[0] = ace_type;
    ace[1] = ace_flags.to_le_bytes()[0];
    ace[ACE_SIZE_OFFSET..ACE_SIZE_OFFSET + ACE_SIZE_FIELD_SIZE]
        .copy_from_slice(&ace_size_field.to_le_bytes());
    ace[ACE_HEADER_SIZE..ACCESS_ACE_FIXED_SIZE].copy_from_slice(&access_mask.to_le_bytes());
    ace[ACCESS_ACE_FIXED_SIZE..].copy_from_slice(sid_bytes);

    acl[0] = acl_revision.max(ace_revision);
    acl[4..6].copy_from_slice(&ace_count.wrapping_add(1).to_le_bytes());
    STATUS_SUCCESS
}

/// Adds an access-allowed ACE to `acl`, as Wine `RtlAddAccessAllowedAceEx` does.
///
/// The ACE contains the low byte of `ace_flags`, the little-endian 32-bit
/// `access_mask`, and the SID bytes. Wine's validation order is preserved:
/// SID header, revision limits, ACL validity, first-free position, then space.
/// A `RtlValidSid`-accepted header whose count-declared SID bytes are missing is
/// safely rejected with `STATUS_INVALID_SID` before the ACL is modified.
///
/// # Status
/// Returns `STATUS_INVALID_SID` for an invalid or safely detected truncated
/// SID, `STATUS_REVISION_MISMATCH` when either revision exceeds 4,
/// `STATUS_INVALID_ACL` for an invalid ACL or failed first-free search,
/// `STATUS_ALLOTTED_SPACE_EXCEEDED` when the ACE does not fit, and
/// `STATUS_SUCCESS` after writing the ACE and updating the ACL header.
#[must_use]
pub fn rtl_add_access_allowed_ace_ex(
    acl: &mut [u8],
    ace_revision: u32,
    ace_flags: u32,
    access_mask: u32,
    sid: &[u8],
) -> NtStatus {
    add_access_ace(
        acl,
        ace_revision,
        ace_flags,
        access_mask,
        sid,
        ACCESS_ALLOWED_ACE_TYPE,
    )
}

/// Adds an access-allowed ACE with zero flags, as Wine `RtlAddAccessAllowedAce` does.
///
/// This is the non-extended form of [`rtl_add_access_allowed_ace_ex`]. It has
/// the same status behavior and writes the same ACE layout with `ace_flags` set
/// to zero.
#[must_use]
pub fn rtl_add_access_allowed_ace(
    acl: &mut [u8],
    ace_revision: u32,
    access_mask: u32,
    sid: &[u8],
) -> NtStatus {
    rtl_add_access_allowed_ace_ex(acl, ace_revision, 0, access_mask, sid)
}

/// Returns the result of Wine's `RtlAddAccessAllowedObjectAce` stub.
///
/// Wine declares this export but does not implement it: all inputs are ignored
/// and the ACL is left unchanged. Optional GUIDs use their 16-byte Windows
/// memory layout, with `Data1`, `Data2`, and `Data3` stored little-endian before
/// `Data4`.
///
/// # Status
/// Always returns `STATUS_NOT_IMPLEMENTED`.
#[must_use]
pub fn rtl_add_access_allowed_object_ace(
    _acl: &mut [u8],
    _ace_revision: u32,
    _ace_flags: u32,
    _access_mask: u32,
    _object_type_guid: Option<&[u8; 16]>,
    _inherited_object_type_guid: Option<&[u8; 16]>,
    _sid: &[u8],
) -> NtStatus {
    STATUS_NOT_IMPLEMENTED
}

/// Adds an access-denied ACE to `acl`, as Wine `RtlAddAccessDeniedAceEx` does.
///
/// The ACE layout and status ordering are shared with the access-allowed form;
/// its ACE type is `ACCESS_DENIED_ACE_TYPE`.
///
/// # Status
/// Returns the same statuses as [`rtl_add_access_allowed_ace_ex`]:
/// `STATUS_INVALID_SID`, `STATUS_REVISION_MISMATCH`, `STATUS_INVALID_ACL`,
/// `STATUS_ALLOTTED_SPACE_EXCEEDED`, or `STATUS_SUCCESS`.
#[must_use]
pub fn rtl_add_access_denied_ace_ex(
    acl: &mut [u8],
    ace_revision: u32,
    ace_flags: u32,
    access_mask: u32,
    sid: &[u8],
) -> NtStatus {
    add_access_ace(
        acl,
        ace_revision,
        ace_flags,
        access_mask,
        sid,
        ACCESS_DENIED_ACE_TYPE,
    )
}

/// Adds an access-denied ACE with zero flags, as Wine `RtlAddAccessDeniedAce` does.
///
/// This is the non-extended form of [`rtl_add_access_denied_ace_ex`]. It has
/// the same status behavior and writes the same ACE layout with `ace_flags` set
/// to zero.
#[must_use]
pub fn rtl_add_access_denied_ace(
    acl: &mut [u8],
    ace_revision: u32,
    access_mask: u32,
    sid: &[u8],
) -> NtStatus {
    rtl_add_access_denied_ace_ex(acl, ace_revision, 0, access_mask, sid)
}

/// Returns Wine's `RtlAddAccessDeniedObjectAce` stub behavior.
///
/// Wine declares this export but ignores all inputs and leaves the ACL
/// unchanged. Optional GUIDs use the same 16-byte Windows memory layout as
/// [`rtl_add_access_allowed_object_ace`].
///
/// # Status
/// Always returns `STATUS_NOT_IMPLEMENTED`.
#[must_use]
pub fn rtl_add_access_denied_object_ace(
    _acl: &mut [u8],
    _ace_revision: u32,
    _ace_flags: u32,
    _access_mask: u32,
    _object_type_guid: Option<&[u8; 16]>,
    _inherited_object_type_guid: Option<&[u8; 16]>,
    _sid: &[u8],
) -> NtStatus {
    STATUS_NOT_IMPLEMENTED
}

/// Adds an audit ACE, applying Wine's successful/failed access flag bits.
///
/// `audit_success` adds `SUCCESSFUL_ACCESS_ACE_FLAG` (`0x40`) and
/// `audit_failure` adds `FAILED_ACCESS_ACE_FLAG` (`0x80`) to `ace_flags` before
/// the shared ACE builder stores its low byte.
///
/// # Status
/// Returns the same statuses as [`rtl_add_access_allowed_ace_ex`]:
/// `STATUS_INVALID_SID`, `STATUS_REVISION_MISMATCH`, `STATUS_INVALID_ACL`,
/// `STATUS_ALLOTTED_SPACE_EXCEEDED`, or `STATUS_SUCCESS`.
#[must_use]
pub fn rtl_add_audit_access_ace_ex(
    acl: &mut [u8],
    ace_revision: u32,
    ace_flags: u32,
    access_mask: u32,
    sid: &[u8],
    audit_success: bool,
    audit_failure: bool,
) -> NtStatus {
    let mut ace_flags = ace_flags;
    if audit_success {
        ace_flags |= SUCCESSFUL_ACCESS_ACE_FLAG;
    }
    if audit_failure {
        ace_flags |= FAILED_ACCESS_ACE_FLAG;
    }
    add_access_ace(
        acl,
        ace_revision,
        ace_flags,
        access_mask,
        sid,
        SYSTEM_AUDIT_ACE_TYPE,
    )
}

/// Adds an audit ACE with no initial flags, as Wine `RtlAddAuditAccessAce` does.
///
/// This is the non-extended form of [`rtl_add_audit_access_ace_ex`]. The
/// successful and failed access booleans are passed through unchanged.
#[must_use]
pub fn rtl_add_audit_access_ace(
    acl: &mut [u8],
    ace_revision: u32,
    access_mask: u32,
    sid: &[u8],
    audit_success: bool,
    audit_failure: bool,
) -> NtStatus {
    rtl_add_audit_access_ace_ex(
        acl,
        ace_revision,
        0,
        access_mask,
        sid,
        audit_success,
        audit_failure,
    )
}

/// Returns Wine's `RtlAddAuditAccessObjectAce` stub behavior.
///
/// Wine declares this export but ignores all inputs and leaves the ACL
/// unchanged. Optional GUIDs use the same 16-byte Windows memory layout as
/// [`rtl_add_access_allowed_object_ace`]; audit booleans do not affect the
/// result.
///
/// # Status
/// Always returns `STATUS_NOT_IMPLEMENTED`.
// Keep the Wine export's parameter list intact rather than introducing a Rust-only options type.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn rtl_add_audit_access_object_ace(
    _acl: &mut [u8],
    _ace_revision: u32,
    _ace_flags: u32,
    _access_mask: u32,
    _object_type_guid: Option<&[u8; 16]>,
    _inherited_object_type_guid: Option<&[u8; 16]>,
    _sid: &[u8],
    _audit_success: bool,
    _audit_failure: bool,
) -> NtStatus {
    STATUS_NOT_IMPLEMENTED
}

/// Adds a mandatory-label ACE, as Wine `RtlAddMandatoryAce` does.
///
/// `ace_type` must be `SYSTEM_MANDATORY_LABEL_ACE_TYPE` (`0x11`), and
/// `mandatory_flags` may contain only the low three bits (`0x7`). The flags are
/// stored in the ACE's access-mask field; SID, ACL, revision, and capacity
/// handling use the shared access-ACE builder.
///
/// # Status
/// Returns `STATUS_INVALID_PARAMETER` for an unsupported ACE type or mandatory
/// flag bit. Otherwise it returns the statuses of
/// [`rtl_add_access_allowed_ace_ex`].
#[must_use]
pub fn rtl_add_mandatory_ace(
    acl: &mut [u8],
    ace_revision: u32,
    ace_flags: u32,
    mandatory_flags: u32,
    ace_type: u32,
    sid: &[u8],
) -> NtStatus {
    if ace_type != u32::from(SYSTEM_MANDATORY_LABEL_ACE_TYPE) {
        return STATUS_INVALID_PARAMETER;
    }
    if mandatory_flags & !SYSTEM_MANDATORY_LABEL_VALID_MASK != 0 {
        return STATUS_INVALID_PARAMETER;
    }
    add_access_ace(
        acl,
        ace_revision,
        ace_flags,
        mandatory_flags,
        sid,
        SYSTEM_MANDATORY_LABEL_ACE_TYPE,
    )
}

/// Adds a process-trust-label ACE, as Wine `RtlAddProcessTrustLabelAce` does.
///
/// `ace_type` must be `SYSTEM_PROCESS_TRUST_LABEL_ACE_TYPE` (`0x14`), and
/// `mask` may contain only the low 24 bits (`0x00ff_ffff`). The mask is stored
/// in the ACE access-mask field; the shared builder handles SID, ACL, revision,
/// and capacity validation.
///
/// # Status
/// Returns `STATUS_INVALID_PARAMETER` for an unsupported ACE type or mask bit.
/// Otherwise it returns the statuses of [`rtl_add_access_allowed_ace_ex`].
#[must_use]
pub fn rtl_add_process_trust_label_ace(
    acl: &mut [u8],
    ace_revision: u32,
    ace_flags: u32,
    sid: &[u8],
    ace_type: u32,
    mask: u32,
) -> NtStatus {
    if ace_type != u32::from(SYSTEM_PROCESS_TRUST_LABEL_ACE_TYPE) {
        return STATUS_INVALID_PARAMETER;
    }
    if mask & !SYSTEM_PROCESS_TRUST_LABEL_VALID_MASK != 0 {
        return STATUS_INVALID_PARAMETER;
    }
    add_access_ace(
        acl,
        ace_revision,
        ace_flags,
        mask,
        sid,
        SYSTEM_PROCESS_TRUST_LABEL_ACE_TYPE,
    )
}

/// Queries ACL revision or size information, as Wine `RtlQueryInformationAcl` does.
///
/// `information_class` 1 writes the ACL revision as one little-endian `u32`;
/// class 2 writes the ACE count, bytes in use, and free bytes as three
/// little-endian `u32` values. The output slice length models Wine's information
/// buffer length, and bytes beyond the selected structure remain unchanged.
/// For size information, ACE sizes are summed for `AceCount` entries without
/// validating the ACL, matching Wine. Missing bytes that Wine would read safely
/// return `STATUS_INVALID_ACL` rather than accessing outside the slices.
///
/// # Status
/// Returns `STATUS_INVALID_PARAMETER` for an unknown class or a short output
/// slice, `STATUS_INVALID_ACL` when ACL bytes required by the selected class are
/// missing, and `STATUS_SUCCESS` after writing the result.
#[must_use]
pub fn rtl_query_information_acl(
    acl: &[u8],
    information: &mut [u8],
    information_class: u32,
) -> NtStatus {
    if information_class == ACL_REVISION_INFORMATION_CLASS {
        if information.len() < ACL_REVISION_INFORMATION_SIZE {
            return STATUS_INVALID_PARAMETER;
        }
        let Some(&acl_revision) = acl.first() else {
            return STATUS_INVALID_ACL;
        };
        information[..ACL_REVISION_INFORMATION_SIZE]
            .copy_from_slice(&u32::from(acl_revision).to_le_bytes());
        return STATUS_SUCCESS;
    }
    if information_class == ACL_SIZE_INFORMATION_CLASS {
        if information.len() < ACL_SIZE_INFORMATION_SIZE {
            return STATUS_INVALID_PARAMETER;
        }
        let Some(acl_header) = acl.get(..usize::from(ACL_HEADER_SIZE)) else {
            return STATUS_INVALID_ACL;
        };
        let acl_size = u32::from(u16::from_le_bytes([acl_header[2], acl_header[3]]));
        let ace_count = u16::from_le_bytes([acl_header[4], acl_header[5]]);
        let mut ace_offset = usize::from(ACL_HEADER_SIZE);
        let mut bytes_in_use = u32::from(ACL_HEADER_SIZE);

        for _ in 0..ace_count {
            let Some(size_start) = ace_offset.checked_add(ACE_SIZE_OFFSET) else {
                return STATUS_INVALID_ACL;
            };
            let Some(size_end) = size_start.checked_add(ACE_SIZE_FIELD_SIZE) else {
                return STATUS_INVALID_ACL;
            };
            let Some(&[size_low, size_high]) = acl.get(size_start..size_end) else {
                return STATUS_INVALID_ACL;
            };
            let ace_size = u16::from_le_bytes([size_low, size_high]);
            let Some(next_bytes_in_use) = bytes_in_use.checked_add(u32::from(ace_size)) else {
                return STATUS_INVALID_ACL;
            };
            let Some(next_ace_offset) = ace_offset.checked_add(usize::from(ace_size)) else {
                return STATUS_INVALID_ACL;
            };
            bytes_in_use = next_bytes_in_use;
            ace_offset = next_ace_offset;
        }

        if acl_size < bytes_in_use {
            bytes_in_use = acl_size;
        }
        let bytes_free = acl_size - bytes_in_use;
        information[..4].copy_from_slice(&u32::from(ace_count).to_le_bytes());
        information[4..8].copy_from_slice(&bytes_in_use.to_le_bytes());
        information[8..12].copy_from_slice(&bytes_free.to_le_bytes());
        return STATUS_SUCCESS;
    }

    STATUS_INVALID_PARAMETER
}

/// Sets the default named-pipe ACL output, as Wine `RtlDefaultNpAcl` does.
///
/// Wine's stub stores a null ACL pointer and returns `STATUS_SUCCESS`. `acl`
/// models that output pointer as an optional owned ACL and is always set to
/// `None`.
///
/// # Status
/// Always returns `STATUS_SUCCESS`.
#[must_use]
pub fn rtl_default_np_acl(acl: &mut Option<Vec<u8>>) -> NtStatus {
    *acl = None;
    STATUS_SUCCESS
}

/// Returns the result of Wine's generated `RtlSetInformationAcl` stub.
///
/// The `ntdll.spec` export is a stub that ignores its inputs and does not modify
/// the ACL. `information` is the safe byte-slice equivalent of the information
/// pointer and its length; `information_class` is passed through as a raw class
/// value.
///
/// # Status
/// Always returns `STATUS_NOT_IMPLEMENTED`.
#[must_use]
pub fn rtl_set_information_acl(
    _acl: &mut [u8],
    _information: &[u8],
    _information_class: u32,
) -> NtStatus {
    STATUS_NOT_IMPLEMENTED
}
